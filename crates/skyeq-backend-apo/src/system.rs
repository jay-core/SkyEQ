//! SkyEQ's system-wide sound on Windows (cards R-16, R-17).
//!
//! Windows' audio engine runs SkyEQ's effect on each output. A worker looks
//! at the outputs five times a second and tells the window where the sound
//! goes, whether SkyEQ's effect is on it, and if not, why. Nothing is
//! guessed: an output counts as SkyEQ's only once its registry settings say
//! so, and a sound that plays without passing through the effect is
//! reported.

use core::sync::atomic::AtomicU32;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use skyeq_backend_api::host::{Link, OutputChoice, OutputInfo, Report, Request};
use skyeq_core::params::ParamSnapshot;
use skyeq_core::units::{Rate, SampleRate};
use skyeq_ffi::{EffectState, SkyeqParams, params_of};

use crate::devices::{self, Device};
use crate::kind::kind_of;
use crate::service;
use crate::setup::{self, Errand};
use crate::shared::View;

/// How often the worker looks at the outputs.
const TICK: Duration = Duration::from_millis(200);

/// How long sound may play without reaching the effect before it is said.
const UNHEARD_FOR: Duration = Duration::from_secs(3);

/// Windows lists no output while its audio service is stopped.
const STOPPED: &str = "the Windows Audio service is not running";

/// The quietest peak that counts as sound playing.
const AUDIBLE: f32 = 0.000_1;

/// The sound and the switch, as the effect should have them.
struct Door {
    view: Option<View>,
    params: SkyeqParams,
    on: bool,
    /// What the effect was last given.
    given: Option<(SkyeqParams, bool)>,
}

impl Door {
    /// Hands the sound and the switch to the effect, if it runs and does
    /// not have them yet.
    fn push(&mut self) {
        if self.view.is_none() {
            self.view = View::open();
            self.given = None;
        }
        let now = (self.params, self.on);
        if let Some(view) = &self.view {
            view.beat();
            if self.given != Some(now) {
                view.write(&self.params, self.on);
                self.given = Some(now);
            }
        }
    }
}

type SharedDoor = Arc<Mutex<Door>>;

fn with<T>(door: &SharedDoor, body: impl FnOnce(&mut Door) -> T) -> T {
    body(&mut door.lock().unwrap_or_else(PoisonError::into_inner))
}

/// SkyEQ's running system-wide sound on Windows: the link every system has,
/// and the way to the effect.
pub struct System {
    link: Link,
    door: SharedDoor,
}

impl core::ops::Deref for System {
    type Target = Link;

    fn deref(&self) -> &Link {
        &self.link
    }
}

impl System {
    /// Hands `snap`'s sound to the effect.
    pub fn send<const N: usize>(&self, snap: &ParamSnapshot<N>) {
        let params = params_of(snap.draft(), snap.protect_numbers());
        with(&self.door, |d| {
            d.params = params;
            d.push();
        });
    }

    /// Gives the sound back untouched and ends the worker.
    pub fn stop(self) {
        self.link.stop();
    }

    /// What the effect does now, in words.
    #[must_use]
    pub fn meter(&self) -> String {
        with(&self.door, |d| match d.view.as_ref().map(View::status) {
            None => "Windows has not started SkyEQ's effect yet".to_owned(),
            Some(s) => format!(
                "SkyEQ's effect: {} · {} Hz · {} channels · {} buffers",
                state_words(s.state),
                s.rate,
                s.channels,
                s.heard
            ),
        })
    }
}

/// The effect's own state, in words.
const fn state_words(state: EffectState) -> &'static str {
    match state {
        EffectState::Idle => "waiting for sound",
        EffectState::Ready => "running",
        EffectState::Format => "cannot process this output's format",
        EffectState::Failed => "could not start its sound chain",
        EffectState::Refused => "refused the last sound sent to it",
    }
}

/// The rate `hz`, if SkyEQ plays at it.
fn supported(hz: u32) -> Option<u32> {
    SampleRate::from_hz(hz).ok().map(|_| hz)
}

/// The rate the default output runs at, if SkyEQ plays at it.
#[must_use]
pub fn graph_rate() -> Option<u32> {
    let outputs = devices::outputs().ok()?;
    outputs
        .iter()
        .find(|d| d.is_default)
        .and_then(|d| supported(d.rate))
}

/// Starts following Windows' outputs for a window whose chain runs at
/// `rate` Hz. System-wide starts off.
///
/// # Errors
/// Why the worker could not start.
pub fn start(rate: u32) -> Result<System, String> {
    let door = Arc::new(Mutex::new(Door {
        view: None,
        params: SkyeqParams::FLAT,
        on: false,
        given: None,
    }));
    let (requests, requests_rx) = mpsc::channel::<Request>();
    let (reports_tx, reports) = mpsc::channel();
    let mut worker = Worker::new(rate, reports_tx, Arc::clone(&door));
    let handle = thread::Builder::new()
        .name("skyeq-system".to_owned())
        .spawn(move || worker.run(&requests_rx))
        .map_err(|e| format!("cannot start: {e}"))?;
    let post = move |r| {
        let _ = requests.send(r);
    };
    let wait = move || {
        let _ = handle.join();
    };
    let link = Link::new(post, reports, Arc::new(AtomicU32::new(0)), wait);
    Ok(System { link, door })
}

/// Whether the default output plays through SkyEQ.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Verdict {
    /// It does.
    Ready,
    /// It cannot, for this reason.
    Held(String),
    /// It would after a set-up, needed for this reason.
    NeedsSetUp(String),
}

/// A set-up running in an elevated SkyEQ.
struct Running {
    errand: Errand,
    outcome: Receiver<Result<(), String>>,
}

/// The worker's state.
struct Worker {
    rate: u32,
    want: bool,
    reports: Sender<Report>,
    door: SharedDoor,
    setup: Option<Running>,
    /// The verdict last reported, and for which output.
    verdict: Option<(String, Verdict)>,
    shown: Option<OutputInfo>,
    /// An output was reported at all.
    reported: bool,
    shown_choices: Option<Vec<OutputChoice>>,
    shown_on: Option<bool>,
    shown_held: Option<String>,
    rate_told: bool,
    /// The effect's buffer count last seen, and for how long sound has
    /// played since without it moving.
    heard: u32,
    unheard: Duration,
}

impl Worker {
    fn new(rate: u32, reports: Sender<Report>, door: SharedDoor) -> Self {
        Self {
            rate,
            want: false,
            reports,
            door,
            setup: None,
            verdict: None,
            shown: None,
            reported: false,
            shown_choices: None,
            shown_on: None,
            shown_held: None,
            rate_told: false,
            heard: 0,
            unheard: Duration::ZERO,
        }
    }

    fn run(&mut self, requests: &Receiver<Request>) {
        loop {
            match requests.recv_timeout(TICK) {
                Ok(Request::Default(on)) => {
                    self.want = on;
                    self.verdict = None;
                    self.unheard = Duration::ZERO;
                }
                Ok(Request::Choose(_)) => setup::open_sound_settings(),
                Ok(Request::SetUp) => self.begin(Errand::SetUp),
                Ok(Request::Remove) => self.begin(Errand::Remove),
                Ok(Request::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.tick();
        }
        self.switch(false);
    }

    fn tell(&self, report: Report) {
        let _ = self.reports.send(report);
    }

    fn switch(&self, on: bool) {
        with(&self.door, |d| {
            d.on = on;
            d.push();
        });
    }

    /// Starts `errand` on its own thread: Windows' question may stay open
    /// for minutes, and SkyEQ must still quit.
    fn begin(&mut self, errand: Errand) {
        if self.setup.is_some() {
            return;
        }
        let (tx, outcome) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("skyeq-setup".to_owned())
            .spawn(move || {
                let _ = tx.send(setup::elevated(errand));
            });
        match spawned {
            Ok(_) => self.setup = Some(Running { errand, outcome }),
            Err(e) => self.give_up(format!("SkyEQ's set-up cannot start: {e}")),
        }
    }

    fn give_up(&mut self, why: String) {
        self.want = false;
        self.verdict = None;
        self.tell(Report::GaveUp(why));
    }

    /// Takes the outcome of a set-up that has ended.
    fn end_setup(&mut self) {
        let Some(running) = &self.setup else {
            return;
        };
        let outcome = match running.outcome.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("SkyEQ lost track of its set-up".to_owned()),
            Ok(outcome) => outcome,
        };
        let errand = running.errand;
        self.setup = None;
        self.verdict = None;
        self.unheard = Duration::ZERO;
        with(&self.door, |d| d.view = None);
        match (errand, outcome) {
            (_, Err(why)) => self.give_up(why),
            (Errand::Remove, Ok(())) => {
                self.give_up("SkyEQ's audio effect is removed from Windows".to_owned());
            }
            (Errand::SetUp, Ok(())) => {}
        }
    }

    fn tick(&mut self) {
        self.end_setup();
        let outputs = devices::outputs();
        let known = outputs.as_deref().unwrap_or_default();
        let target = known.iter().find(|d| d.is_default);
        self.report_outputs(known, target);
        let verdict = match (&outputs, target) {
            _ if !self.want => None,
            _ if self.setup.is_some() => Some(Verdict::Held(
                "Windows is asking whether SkyEQ may add its audio effect: answer Yes".to_owned(),
            )),
            (Err(code), _) => Some(Verdict::Held(no_audio(*code))),
            (Ok(_), None) if service::runs() => {
                Some(Verdict::Held("Windows has no output to play to".to_owned()))
            }
            (Ok(_), None) => Some(Verdict::Held(STOPPED.to_owned())),
            (Ok(_), Some(t)) => Some(self.judge(t)),
        };
        let on = verdict == Some(Verdict::Ready);
        self.switch(on);
        let held = match &verdict {
            Some(Verdict::Held(why)) => Some(why.clone()),
            _ => None,
        };
        if self.shown_held != held {
            self.tell(Report::Held(held.clone()));
            self.shown_held = held;
        }
        let key = target.map_or_default(|t| t.id.clone());
        if let Some(Verdict::NeedsSetUp(why)) = &verdict
            && self.verdict.as_ref() != Some(&(key.clone(), Verdict::NeedsSetUp(why.clone())))
        {
            self.tell(Report::NeedsSetUp(why.clone()));
        }
        self.verdict = verdict.map(|v| (key, v));
        if self.shown_on != Some(on) {
            self.tell(Report::Default(on));
            self.shown_on = Some(on);
        }
        if let Some(hz) = target.and_then(|t| supported(t.rate))
            && hz != self.rate
            && !self.rate_told
        {
            self.tell(Report::Rate(hz));
            self.rate_told = true;
        }
    }

    /// Whether the default output `t` plays through SkyEQ, and if not, why.
    fn judge(&mut self, t: &Device) -> Verdict {
        let name = t.name();
        if t.channels != 2 {
            return Verdict::Held(format!(
                "{name} is set to {} channels, and SkyEQ plays stereo. Set it to stereo in Windows' Sound settings",
                t.channels
            ));
        }
        if supported(t.rate).is_none() {
            return Verdict::Held(format!(
                "{name} is set to {} Hz, which SkyEQ does not play at. Set it to 48000 Hz in Windows' Sound settings",
                t.rate
            ));
        }
        if let Some(why) = setup::missing(t.key(), &name) {
            return Verdict::NeedsSetUp(why);
        }
        self.listen(t, &name)
    }

    /// Whether what plays on `t` reaches the effect.
    fn listen(&mut self, t: &Device, name: &str) -> Verdict {
        let status = with(&self.door, |d| {
            d.push();
            d.view.as_ref().map(View::status)
        });
        let heard = status.map_or(0, |s| s.heard);
        if heard != self.heard {
            self.heard = heard;
            self.unheard = Duration::ZERO;
        } else if devices::peak(&t.id) > AUDIBLE {
            self.unheard += TICK;
        }
        match status {
            Some(s) if matches!(s.state, EffectState::Failed | EffectState::Refused) => {
                Verdict::Held(format!("SkyEQ's effect {}", state_words(s.state)))
            }
            _ if self.unheard < UNHEARD_FOR => Verdict::Ready,
            None => Verdict::Held(format!(
                "{name} is playing, but Windows has not started SkyEQ's effect. Restart Windows once; if this stays, an antivirus or a Windows policy is blocking SkyEqApo.dll"
            )),
            Some(_) => Verdict::Held(format!(
                "{name} is playing, but its sound does not pass through SkyEQ's effect. An app may be using the output alone (exclusive mode)"
            )),
        }
    }

    /// Reports the outputs and where the sound goes, when they change.
    fn report_outputs(&mut self, outputs: &[Device], target: Option<&Device>) {
        let choices: Vec<OutputChoice> = outputs
            .iter()
            .map(|d| OutputChoice {
                id: d.id.clone(),
                label: d.label.clone(),
                device: d.maker.clone(),
                kind: kind_of(d.form, &d.bus),
                usable: true,
                current: d.is_default,
            })
            .collect();
        if self.shown_choices.as_ref() != Some(&choices) {
            self.tell(Report::Outputs(choices.clone()));
            self.shown_choices = Some(choices);
        }
        let info = target.map(|t| OutputInfo {
            id: t.id.clone(),
            label: t.name(),
            kind: kind_of(t.form, &t.bus),
        });
        if !self.reported || self.shown != info {
            self.tell(Report::Output(info.clone()));
            self.shown = info;
            self.reported = true;
        }
    }
}

/// Why Windows does not list its outputs.
fn no_audio(code: i32) -> String {
    if service::runs() {
        let code = u32::from_ne_bytes(code.to_ne_bytes());
        format!(
            "Windows does not list its outputs: {}",
            setup::explain(code)
        )
    } else {
        STOPPED.to_owned()
    }
}
