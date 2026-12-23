//! System-wide sound in the window (card R-3). SkyEQ's output runs while the
//! window is open; the System-wide switch makes it the default output, so
//! every app plays through it. Each output keeps its own sound (choice B):
//! when the sound moves to another output, the old one's sound is kept and
//! the new one's comes back. Closing the window stops it all (choice A).

use core::pin::Pin;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use skyeq_app::command::Command;
use skyeq_app::instance::Instance;
use skyeq_app::listen;
use skyeq_app::outputs::{OutputSettings, Outputs, class_of};
use skyeq_app::session::{Apply, PREAMP_RANGE};
use skyeq_app::settings::Settings;
use skyeq_app::studio::{Studio, StudioError};
use skyeq_backend_api::DeviceKind;
use skyeq_core::lift::LIFT_MAX;
use skyeq_core::params::{Seal, Transition};
use skyeq_core::processor::{Fault, Report};
use skyeq_core::units::{Decibels, Rate, SampleRate, Unit};
use skyeq_engine::device::{ClassDefaults, DeviceProfile};

use crate::bridge::qobject;
use crate::listen::Chain;
use crate::panel::ReadingFrom;
use crate::panel::{SECTIONS, Solver};
use crate::platform::{self, OutputChoice, OutputInfo, Report as SystemReport, System};
use crate::presets::config_dir;

/// SkyEQ's output, running.
struct Running {
    /// The output and its loop.
    system: System,
    /// The window's side of its chain.
    chain: Chain,
}

/// The system-wide sound, the switch, and the sounds kept for each output.
pub(crate) struct SystemState {
    /// SkyEQ's output; `None` if it could not start.
    running: Option<Running>,
    /// Why it could not start.
    problem: Option<String>,
    /// The System-wide switch, kept between launches.
    settings: Settings,
    /// Where the switch is kept.
    settings_path: PathBuf,
    /// The sound kept for each output.
    outputs: Outputs,
    /// Where SkyEQ's sound goes now.
    output: Option<OutputInfo>,
    /// SkyEQ is the default output now.
    is_default: bool,
    /// The outputs you can pick.
    choices: Vec<OutputChoice>,
    /// You have just turned System-wide on: a set-up it needs may ask you
    /// for rights now, and never later by surprise (card R-17).
    asked: bool,
    /// What keeps SkyEQ from the output, shown above the window until it is
    /// solved or dismissed (card R-17).
    trouble: Option<String>,
    /// When to start the system-wide sound again, while it does not run.
    retry: Option<Instant>,
    /// When to keep the changed sound for its output.
    keep_at: Option<Instant>,
}

/// How long SkyEQ waits before it starts a system-wide sound again that did
/// not start or ended by itself.
const RETRY: Duration = Duration::from_secs(5);

/// How long after the last change the sound is kept for its output, so a
/// crash or a power cut loses no more than this.
const KEEP_AFTER: Duration = Duration::from_secs(2);

/// The kind of output, in words.
const fn kind_name(kind: DeviceKind) -> &'static str {
    match kind {
        DeviceKind::BuiltIn => "Built-in speakers",
        DeviceKind::Headphones => "Headphones",
        DeviceKind::Bluetooth => "Bluetooth",
        DeviceKind::Usb => "USB",
        DeviceKind::Display => "HDMI or DisplayPort",
        DeviceKind::Other => "Output",
    }
}

/// Starts SkyEQ's output at the graph's rate (48 kHz if it has none SkyEQ
/// renders for), with the studio's sound.
fn start(studio: &mut Studio<Solver>) -> Result<Running, String> {
    let rate = platform::graph_rate()
        .and_then(|hz| SampleRate::from_hz(hz).ok())
        .unwrap_or(SampleRate::Hz48000);
    let snap = studio
        .snapshot::<SECTIONS>(rate, Transition::Crossfade)
        .map_err(|e| crate::panel::refusal_text(&StudioError::Render(e)))?;
    let (feed, mut effect) =
        listen::open_effect(snap, rate).ok_or_else(|| "the chain could not set up".to_owned())?;
    let chain = Chain::new(feed, effect.latency());
    let system = platform::start(rate as u32, move |io| effect.process(io))?;
    #[cfg(target_os = "windows")]
    system.send(&snap);
    Ok(Running { system, chain })
}

impl SystemState {
    /// Starts SkyEQ's output, and turns System-wide on if it was on when
    /// SkyEQ last closed. The note says which saved files did not load.
    pub(crate) fn open(studio: &mut Studio<Solver>) -> (Self, Option<String>) {
        let dir = config_dir();
        let settings_path = dir.join("settings.toml");
        let (settings, bad) = Settings::load(&settings_path);
        let outputs = Outputs::open(dir.join("outputs"));
        let note = bad
            .map(|why| format!("Settings not loaded: {why}"))
            .or_else(|| {
                outputs
                    .problems
                    .first()
                    .map(|p| format!("Output sound not loaded: {p}"))
            });
        let (running, problem) = match start(studio) {
            Ok(running) => (Some(running), None),
            Err(why) => (None, Some(why)),
        };
        if let Some(r) = running.as_ref().filter(|_| settings.system_wide) {
            r.system.set_default(true);
        }
        let trouble = problem
            .as_ref()
            .map(|why| format!("System-wide sound cannot start: {why}"));
        let state = Self {
            asked: settings.system_wide && !std::env::args().any(|a| a == "--tray"),
            retry: running.is_none().then(|| Instant::now() + RETRY),
            keep_at: None,
            running,
            trouble,
            problem,
            settings,
            settings_path,
            outputs,
            output: None,
            is_default: false,
            choices: Vec::new(),
        };
        (state, note)
    }

    /// SkyEQ's output runs.
    pub(crate) const fn live(&self) -> bool {
        self.running.is_some()
    }

    /// The System-wide switch.
    pub(crate) const fn switch(&self) -> bool {
        self.settings.system_wide
    }

    /// Hands a new sound to SkyEQ's output.
    pub(crate) fn send(&mut self, snap: &listen::Snap) {
        if let Some(r) = self.running.as_mut() {
            r.chain.send(snap);
            #[cfg(target_os = "windows")]
            r.system.send(snap);
        }
    }

    /// Sets the System-wide switch and keeps it; says so if it could not
    /// be kept.
    fn set_switch(&mut self, on: bool) -> Option<String> {
        self.settings.system_wide = on;
        if let Some(r) = &self.running {
            r.system.set_default(on);
        }
        self.settings
            .save(&self.settings_path)
            .err()
            .map(|e| format!("The switch is not kept for next time: {e}"))
    }

    /// The status line's part: the switch, the rate and the added latency.
    pub(crate) fn describe(&self) -> String {
        let Some(r) = &self.running else {
            let why = self.problem.as_deref().unwrap_or_default();
            return format!("System-wide unavailable ({why})");
        };
        let state = match (self.is_default, self.settings.system_wide) {
            (true, _) => "System-wide on",
            (false, true) => "System-wide waiting",
            (false, false) => "System-wide off",
        };
        format!(
            "{state} · {:.1} kHz · chain latency {:.1} ms",
            r.chain.rate().hz() / 1000.0,
            r.chain.latency_ms()
        )
    }

    /// Where SkyEQ's sound goes, for the window.
    pub(crate) fn output_text(&self) -> String {
        match (&self.running, &self.output) {
            (None, _) => String::new(),
            (Some(_), None) => "No output".to_owned(),
            (Some(_), Some(o)) => format!("{} · {}", kind_name(o.kind), o.label),
        }
    }

    /// The sound changed: it is kept for its output soon.
    pub(crate) fn edited(&mut self) {
        self.keep_at = Some(Instant::now() + KEEP_AFTER);
    }

    /// What keeps SkyEQ from the output, in full, for the window.
    pub(crate) fn trouble(&self) -> &str {
        self.trouble.as_deref().unwrap_or_default()
    }

    /// The outputs you can pick, for the window: id, port, device, kind in
    /// words, whether something is connected, whether it plays now.
    pub(crate) fn outputs_json(&self) -> serde_json::Value {
        self.choices
            .iter()
            .map(|c| {
                serde_json::json!({
                    "id": c.id,
                    "label": c.label,
                    "device": c.device,
                    "kind": kind_name(c.kind),
                    "usable": c.usable,
                    "current": c.current,
                })
            })
            .collect()
    }

    /// The meter line of SkyEQ's output, with the dropouts it caused.
    fn meter(&mut self) -> Option<String> {
        let r = self.running.as_mut()?;
        #[cfg(target_os = "windows")]
        let line = r.system.meter();
        #[cfg(not(target_os = "windows"))]
        let line = format!("dropouts {} · {}", r.system.gaps(), r.chain.meter());
        Some(line)
    }

    /// The analyzer of SkyEQ's output, and whether anything was heard.
    fn analysis(&mut self) -> Option<(String, bool)> {
        Some(self.running.as_mut()?.chain.analysis())
    }

    /// For the tray: SkyEQ's output's latest report and newest fault.
    pub(crate) fn heard(
        &mut self,
        fresh: bool,
    ) -> Option<(Report<{ listen::CHANNELS }>, Option<Fault>)> {
        self.running.as_mut()?.chain.heard(fresh)
    }

    /// An output plays SkyEQ's sound now.
    pub(crate) const fn has_output(&self) -> bool {
        self.output.is_some()
    }

    /// The output SkyEQ's sound goes to now.
    pub(crate) const fn output(&self) -> Option<&OutputInfo> {
        self.output.as_ref()
    }

    /// What SkyEQ remembers between launches.
    pub(crate) const fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Changes the settings with `change` and keeps them; says so if they
    /// could not be kept.
    pub(crate) fn change_settings(&mut self, change: impl FnOnce(&mut Settings)) -> Option<String> {
        change(&mut self.settings);
        self.settings
            .save(&self.settings_path)
            .err()
            .map(|e| format!("Settings are not kept for next time: {e}"))
    }
}

impl qobject::EqPanel {
    /// System-wide is on (the `systemWide` property).
    pub(crate) fn is_system_wide(&self) -> bool {
        self.rust().system.switch()
    }

    /// SkyEQ's output runs (the `live` property).
    pub(crate) fn is_live(&self) -> bool {
        self.rust().system.live()
    }

    /// Turns System-wide on or off, and keeps the choice for next time.
    pub(crate) fn toggle_system_wide(mut self: Pin<&mut Self>) {
        let on = !self.rust().system.switch();
        let mut panel = self.as_mut().rust_mut();
        panel.system.asked = on;
        if panel.system.running.is_some() {
            panel.system.trouble = None;
        }
        let note = panel.system.set_switch(on);
        panel.notice = note;
        if on && self.rust().system.running.is_none() {
            self.as_mut().restart_output();
        }
        self.refresh();
    }

    /// Takes SkyEQ's audio effect off Windows (card R-17).
    pub(crate) fn remove_effect(mut self: Pin<&mut Self>) {
        let note = self.as_mut().rust_mut().system.set_switch(false);
        self.as_mut().rust_mut().notice = note;
        if let Some(r) = self.rust().system.running.as_ref() {
            r.system.remove();
        }
        self.refresh();
    }

    /// Hides what keeps SkyEQ from the output until it changes.
    pub(crate) fn dismiss_trouble(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().system.trouble = None;
        self.refresh();
    }

    /// Sends SkyEQ's sound to the output `id`, switching its port as
    /// Settings does.
    pub(crate) fn choose_output(self: Pin<&mut Self>, id: &QString) {
        if let Some(r) = self.rust().system.running.as_ref() {
            r.system.choose(&id.to_string());
        }
    }

    /// Reads what SkyEQ's output and Listen report (20 times a second while
    /// the window is `shown`; then only what the tray icon needs).
    pub(crate) fn poll(mut self: Pin<&mut Self>, shown: bool) {
        let reports = self
            .rust()
            .system
            .running
            .as_ref()
            .map_or_else(Vec::new, |r| r.system.reports());
        let changed = !reports.is_empty();
        for report in reports {
            self.as_mut().on_report(report);
        }
        self.as_mut().poll_measure();
        self.as_mut().tend();
        if !shown {
            self.as_mut().watch_tray(true);
            if changed {
                self.refresh();
            }
            return;
        }
        let (meter, analysis) = {
            let mut panel = self.as_mut().rust_mut();
            let meter = panel.system.meter().or_else(|| panel.listen.meter());
            let analysis = panel.system.analysis().or_else(|| panel.listen.analysis());
            (meter, analysis)
        };
        if let Some(line) = meter {
            self.as_mut().set_meter(QString::from(line.as_str()));
        }
        let (reading, heard) = analysis.unwrap_or_default();
        if heard || self.rust().reading_from == ReadingFrom::Live {
            self.as_mut().rust_mut().reading_from = ReadingFrom::Live;
            self.as_mut().set_analysis(QString::from(reading.as_str()));
        }
        self.as_mut().watch_tray(false);
        if changed {
            self.refresh();
        }
    }

    /// Keeps the current output's sound, then stops Listen and SkyEQ's
    /// output; your default output comes back.
    pub(crate) fn shutdown(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().listen.running = None;
        if let Some(output) = self.rust().system.output.clone() {
            self.as_mut().keep_sound(&output);
        }
        if let Some(r) = self.as_mut().rust_mut().system.running.take() {
            r.system.stop();
        }
    }

    /// Starts the system-wide sound again when it is due, keeps a changed
    /// sound, and shows the window when SkyEQ was started a second time.
    fn tend(mut self: Pin<&mut Self>) {
        let due = |at: Option<Instant>| at.is_some_and(|t| Instant::now() >= t);
        if crate::INSTANCE.get().is_some_and(Instance::called) {
            self.as_mut().called();
        }
        if due(self.rust().system.retry) {
            self.as_mut().restart_output();
        }
        if due(self.rust().system.keep_at)
            && let Some(output) = self.rust().system.output.clone()
        {
            self.keep_sound(&output);
        }
    }

    /// Acts on one report of SkyEQ's output.
    fn on_report(mut self: Pin<&mut Self>, report: SystemReport) {
        match report {
            SystemReport::Output(info) => self.moved_to(info),
            SystemReport::Default(on) => {
                let mut panel = self.as_mut().rust_mut();
                panel.system.is_default = on;
                if on {
                    panel.system.asked = false;
                    panel.system.trouble = None;
                }
            }
            SystemReport::Outputs(list) => self.as_mut().rust_mut().system.choices = list,
            SystemReport::Rate(_) => self.restart_output(),
            SystemReport::Stopped(why) => {
                let system = &mut self.as_mut().rust_mut().system;
                if let Some(r) = system.running.take() {
                    r.system.stop();
                }
                system.is_default = false;
                system.trouble = Some(format!(
                    "System-wide sound stopped: {why}. SkyEQ is starting it again"
                ));
                system.problem = Some(why);
                system.retry = Some(Instant::now() + RETRY);
            }
            SystemReport::GaveUp(why) => {
                let mut panel = self.as_mut().rust_mut();
                panel.system.trouble = Some(format!("System-wide is off. {why}"));
                let note = panel.system.set_switch(false);
                panel.notice = note;
            }
            SystemReport::Held(why) => {
                self.as_mut().rust_mut().system.trouble =
                    why.map(|why| format!("System-wide is waiting. {why}"));
            }
            SystemReport::NeedsSetUp(why) => {
                let system = &mut self.as_mut().rust_mut().system;
                if let Some(r) = system.running.as_ref().filter(|_| system.asked) {
                    r.system.set_up();
                } else {
                    system.trouble = Some(format!(
                        "System-wide is waiting. {why}. Turn System-wide off and on to add it"
                    ));
                }
                system.asked = false;
            }
        }
    }

    /// The output now runs at another rate: SkyEQ's output starts again,
    /// rendered for it, with the System-wide switch as it was (card R-13).
    fn restart_output(mut self: Pin<&mut Self>) {
        if let Some(r) = self.as_mut().rust_mut().system.running.take() {
            r.system.stop();
        }
        let started = start(&mut self.as_mut().rust_mut().studio);
        let state = &mut self.as_mut().rust_mut().system;
        match started {
            Ok(running) => {
                if state.settings.system_wide {
                    running.system.set_default(true);
                }
                state.running = Some(running);
                state.problem = None;
                state.trouble = None;
                state.retry = None;
            }
            Err(why) => {
                state.trouble = Some(format!("System-wide sound cannot start: {why}"));
                state.problem = Some(why);
                state.is_default = false;
                state.retry = Some(Instant::now() + RETRY);
            }
        }
        self.refresh();
    }

    /// The sound moved to `info`: the old output's sound is kept, the new
    /// one's Protect values apply, and its own sound comes back if it has
    /// played before.
    fn moved_to(mut self: Pin<&mut Self>, info: Option<OutputInfo>) {
        let old = self.rust().system.output.clone();
        let same = old.as_ref().map(|o| &o.id) == info.as_ref().map(|o| &o.id);
        self.as_mut().rust_mut().system.output.clone_from(&info);
        if same {
            return;
        }
        if let Some(old) = &old {
            self.as_mut().keep_sound(old);
        }
        let Some(new) = info else {
            return;
        };
        let mut device = DeviceProfile::defaults(class_of(new.kind), &new.label);
        device.correction = self.rust().measure.corrections.get(&new.id).cloned();
        self.rust()
            .system
            .outputs
            .settings(&new.id)
            .apply(&mut device);
        self.as_mut().rust_mut().studio.set_device(device);
        match self.rust().system.outputs.sound(&new.id).cloned() {
            Some(sound) => {
                self.run(Command::OutputSound {
                    output: new.id,
                    sound: Box::new(sound),
                });
            }
            None => self.rerender(),
        }
    }

    /// The Preamp dial (card R-14): below 0 the sound's preamp, above 0 the
    /// output's Lift. Held to ±12 dB.
    pub(crate) fn set_preamp(mut self: Pin<&mut Self>, db: f64) {
        let db = db.clamp(-PREAMP_RANGE, LIFT_MAX.get());
        let preamp = db.min(0.0);
        let now = Apply::state(self.rust().studio.session())
            .sound
            .preamp
            .get();
        if (now - preamp).abs() > f64::EPSILON
            && let Ok(preamp) = Decibels::try_new(preamp)
        {
            self.as_mut().run(Command::SetPreamp(preamp));
        }
        let lift = Decibels::try_new(db.max(0.0)).unwrap_or(Decibels::ZERO);
        self.change_output(|s| s.lift = lift);
    }

    /// The output's Max boost, +6 to +12 dB (card R-14).
    pub(crate) fn set_max_boost(self: Pin<&mut Self>, db: f64) {
        let max = Decibels::try_new(db.round()).unwrap_or(Decibels::ZERO);
        self.change_output(|s| s.max_boost = max);
    }

    /// The output's Bass switch (card R-14).
    pub(crate) fn set_bass(self: Pin<&mut Self>, level: f64) {
        let level = Decibels::try_new(level.round()).unwrap_or(Decibels::ZERO);
        self.change_output(|s| s.bass = level);
    }

    /// Changes what is set for the output playing, keeps it, and plays it.
    /// With no output known yet, it plays it until the output is known.
    fn change_output(mut self: Pin<&mut Self>, change: impl FnOnce(&mut OutputSettings)) {
        let id = self.rust().system.output().map(|o| o.id.clone());
        let mut device = self.rust().studio.device().clone();
        let before = id.as_ref().map_or_else(
            || OutputSettings {
                lift: device.lift,
                max_boost: device.max_boost,
                bass: device.bass,
            },
            |id| self.rust().system.outputs.settings(id),
        );
        let mut settings = before;
        change(&mut settings);
        let settings = settings.held();
        if settings == before {
            return;
        }
        let saved = id.map_or(Ok(()), |id| {
            self.as_mut()
                .rust_mut()
                .system
                .outputs
                .set_settings(&id, settings)
        });
        settings.apply(&mut device);
        self.as_mut().rust_mut().studio.set_device(device);
        if let Err(e) = saved {
            self.as_mut().rust_mut().notice = Some(format!("Not kept for next time: {e}"));
        }
        self.as_mut().rerender();
        self.refresh();
    }

    /// Keeps the current sound for `output`.
    fn keep_sound(mut self: Pin<&mut Self>, output: &OutputInfo) {
        let sound = Apply::state(self.rust().studio.session()).sound.clone();
        self.as_mut().rust_mut().system.keep_at = None;
        let kept = self
            .as_mut()
            .rust_mut()
            .system
            .outputs
            .keep(&output.id, &output.label, &sound);
        if let Err(e) = kept {
            let note = format!("The sound for {} is not kept: {e}", output.label);
            self.as_mut().rust_mut().notice = Some(note);
        }
    }

    /// Renders the same sound again for SkyEQ's output, after its device
    /// changed.
    pub(crate) fn rerender(mut self: Pin<&mut Self>) {
        let Some(rate) = self.rust().system.running.as_ref().map(|r| r.chain.rate()) else {
            return;
        };
        let rendered = self
            .as_mut()
            .rust_mut()
            .studio
            .snapshot::<SECTIONS>(rate, Transition::Crossfade);
        let bypassed = Apply::state(self.rust().studio.session()).bypass;
        match rendered {
            Ok(snap) => {
                let mut panel = self.as_mut().rust_mut();
                panel.system.send(&snap);
                panel.tray.sent(Seal::generation(&snap), bypassed);
            }
            Err(e) => {
                self.as_mut().rust_mut().notice =
                    Some(crate::panel::refusal_text(&StudioError::Render(e)));
            }
        }
    }
}
