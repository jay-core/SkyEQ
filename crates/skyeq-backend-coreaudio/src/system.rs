//! System-wide sound on macOS (card R-13).
//!
//! SkyEQ follows the system's default output. With System-wide on, a process
//! tap takes every other app's sound to that output, muted while SkyEQ reads
//! it; SkyEQ runs it through its chain and plays it there. Nothing is
//! installed and the default output is never changed behind your back: off,
//! quitting or a crash end the tap, and the apps play as before at once.
//!
//! A worker thread looks at the outputs five times a second and acts on what
//! changed:
//!
//! - **The default output changes:** the tap moves to it.
//! - **It runs at another rate than the chain:** the window is told
//!   ([`Report::Rate`]) and starts SkyEQ again at that rate.
//! - **The tap gives only silence while apps play** (in its first seconds):
//!   macOS has not allowed SkyEQ to hear them. System-wide turns off and
//!   says where to allow it.
//! - **You pick an output in SkyEQ:** it becomes the default output, as in
//!   Sound settings.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use skyeq_backend_api::DeviceKind;
use skyeq_backend_api::host::{OutputChoice, OutputInfo, Report};
use skyeq_core::units::{Rate, SampleRate};

use crate::ffi::{self, Device, Fill, Stream};

/// How often the worker looks at the outputs.
const TICK: Duration = Duration::from_millis(200);

/// How long the tap may give only silence while apps play.
const SILENT_FOR: Duration = Duration::from_secs(3);

/// After this long the silence check stops: the tap has been heard.
const CHECK_FOR: Duration = Duration::from_secs(12);

/// What a device's four-letter code is.
const fn code(c: [u8; 4]) -> u32 {
    u32::from_be_bytes(c)
}

/// What kind of output `d` is, from how it is connected and what it plays
/// through now.
pub(crate) fn kind_of(d: &Device) -> DeviceKind {
    let headphones = d.source == code(*b"hdpn") || d.name.contains("Headphones");
    match d.transport {
        t if t == code(*b"blue") || t == code(*b"blea") => DeviceKind::Bluetooth,
        t if t == code(*b"usb ") => DeviceKind::Usb,
        t if t == code(*b"hdmi") || t == code(*b"dprt") => DeviceKind::Display,
        t if t == code(*b"bltn") && headphones => DeviceKind::Headphones,
        t if t == code(*b"bltn") => DeviceKind::BuiltIn,
        _ => DeviceKind::Other,
    }
}

/// The supported rate `hz` is, within half a hertz.
pub(crate) fn supported(hz: f64) -> Option<u32> {
    SampleRate::ALL
        .iter()
        .find(|r| (r.hz() - hz).abs() < 0.5)
        .map(|&r| r as u32)
}

/// The default output, if there is one.
pub(crate) fn default_output(outputs: &[Device]) -> Option<&Device> {
    let id = ffi::default_device(true);
    outputs.iter().find(|d| d.id == id)
}

/// What the window asks of the worker.
enum Request {
    /// System-wide on or off.
    Default(bool),
    /// Make this output the default.
    Choose(String),
    /// End the tap and stop.
    Quit,
}

/// SkyEQ's system-wide sound on macOS, running on its own thread until
/// stopped or dropped.
pub struct System {
    /// To the worker.
    requests: Sender<Request>,
    /// From the worker.
    reports: Receiver<Report>,
    /// Blocks the output dropped.
    gaps: Arc<AtomicU32>,
    /// The worker.
    worker: Option<JoinHandle<()>>,
}

impl System {
    /// System-wide on (the tap runs) or off (apps play straight to the
    /// output).
    pub fn set_default(&self, on: bool) {
        let _ = self.requests.send(Request::Default(on));
    }

    /// Makes the output `id` (an [`OutputChoice::id`]) the default output,
    /// as picking it in Sound settings does.
    pub fn choose(&self, id: &str) {
        let _ = self.requests.send(Request::Choose(id.to_owned()));
    }

    /// Reports since the last call, oldest first.
    #[must_use]
    pub fn reports(&self) -> Vec<Report> {
        self.reports.try_iter().collect()
    }

    /// Blocks the output dropped while SkyEQ played.
    #[must_use]
    pub fn gaps(&self) -> u32 {
        self.gaps.load(Ordering::Relaxed)
    }

    /// Ends the tap, so the apps play straight to the output again, and
    /// waits for the worker.
    pub fn stop(mut self) {
        self.end();
    }

    /// Asks the worker to stop and waits for it.
    fn end(&mut self) {
        let _ = self.requests.send(Request::Quit);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for System {
    fn drop(&mut self) {
        self.end();
    }
}

/// Starts SkyEQ's system-wide sound at `rate` Hz, running `effect` on each
/// block of interleaved stereo. It starts off; [`System::set_default`]
/// turns it on.
///
/// # Errors
/// The reason, if this macOS has no process taps (before 14.2).
pub fn start<F>(rate: u32, effect: F) -> Result<System, String>
where
    F: FnMut(&mut [f32]) + Send + 'static,
{
    if !ffi::taps() {
        return Err("system-wide sound needs macOS 14.2 or later".to_owned());
    }
    let (requests, requests_rx) = mpsc::channel();
    let (reports_tx, reports) = mpsc::channel();
    let gaps = Arc::new(AtomicU32::new(0));
    let mut worker = Worker::new(rate, Box::new(effect), reports_tx, Arc::clone(&gaps));
    let handle = thread::Builder::new()
        .name("skyeq-system".to_owned())
        .spawn(move || worker.run(&requests_rx))
        .map_err(|e| format!("cannot start: {e}"))?;
    Ok(System {
        requests,
        reports,
        gaps,
        worker: Some(handle),
    })
}

/// The tap that runs now.
struct Running {
    /// The output it is on.
    uid: String,
    /// The stream.
    stream: Stream,
    /// When it started.
    since: Instant,
    /// How long other apps have played while it heard only silence.
    silent: Duration,
}

/// The worker's state.
struct Worker {
    /// The chain's rate, Hz.
    rate: u32,
    /// System-wide is on.
    want: bool,
    /// The chain, while no stream holds it.
    effect: Option<Fill>,
    /// The tap, while it runs.
    running: Option<Running>,
    /// Overloads of the taps that ended.
    gaps_before: u32,
    /// Shared with [`System::gaps`].
    gaps: Arc<AtomicU32>,
    /// To the window.
    reports: Sender<Report>,
    /// The output last reported.
    shown: Option<OutputInfo>,
    /// An output was reported at all.
    reported: bool,
    /// The on state last reported.
    shown_on: Option<bool>,
    /// The outputs last reported.
    shown_choices: Option<Vec<OutputChoice>>,
    /// The window was told to start again at another rate.
    rate_told: bool,
}

impl Worker {
    /// A worker running `effect` at `rate` Hz.
    fn new(rate: u32, effect: Fill, reports: Sender<Report>, gaps: Arc<AtomicU32>) -> Self {
        Self {
            rate,
            want: false,
            effect: Some(effect),
            running: None,
            gaps_before: 0,
            gaps,
            reports,
            shown: None,
            reported: false,
            shown_on: None,
            shown_choices: None,
            rate_told: false,
        }
    }

    /// Acts on requests and looks at the outputs until asked to quit.
    fn run(&mut self, requests: &Receiver<Request>) {
        loop {
            match requests.recv_timeout(TICK) {
                Ok(Request::Default(on)) => self.want = on,
                Ok(Request::Choose(id)) => {
                    let _ = ffi::set_default_output(&id);
                }
                Ok(Request::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.tick();
        }
        self.end_tap();
    }

    /// Sends `report`.
    fn tell(&self, report: Report) {
        let _ = self.reports.send(report);
    }

    /// Looks at the outputs and acts on what changed.
    fn tick(&mut self) {
        let outputs = ffi::devices(true);
        let target = default_output(&outputs).cloned();
        self.report_outputs(&outputs, target.as_ref());
        let wrong = self.running.as_ref().is_some_and(|r| {
            !self.want
                || target
                    .as_ref()
                    .is_none_or(|t| t.uid != r.uid || supported(t.rate) != Some(self.rate))
        });
        if wrong {
            self.end_tap();
        }
        if self.want
            && self.running.is_none()
            && let Some(t) = &target
        {
            self.open_tap(t);
        }
        self.check_silence();
        let on = self.running.is_some();
        if self.shown_on != Some(on) {
            self.tell(Report::Default(on));
            self.shown_on = Some(on);
        }
        let now = self.running.as_ref().map_or(0, |r| r.stream.overloads());
        self.gaps
            .store(self.gaps_before.saturating_add(now), Ordering::Relaxed);
    }

    /// Reports the outputs and where SkyEQ's sound goes, when they change.
    fn report_outputs(&mut self, outputs: &[Device], target: Option<&Device>) {
        let choices: Vec<OutputChoice> = outputs
            .iter()
            .map(|d| OutputChoice {
                id: d.uid.clone(),
                label: d.name.clone(),
                device: String::new(),
                kind: kind_of(d),
                usable: true,
                current: target.is_some_and(|t| t.uid == d.uid),
            })
            .collect();
        if self.shown_choices.as_ref() != Some(&choices) {
            self.tell(Report::Outputs(choices.clone()));
            self.shown_choices = Some(choices);
        }
        let info = target.map(|t| OutputInfo {
            id: t.uid.clone(),
            label: t.name.clone(),
            kind: kind_of(t),
        });
        if !self.reported || self.shown != info {
            self.tell(Report::Output(info.clone()));
            self.shown = info;
            self.reported = true;
        }
    }

    /// Starts the tap on `target`, or says why it cannot.
    fn open_tap(&mut self, target: &Device) {
        match supported(target.rate) {
            Some(hz) if hz == self.rate => {}
            Some(hz) => {
                if !self.rate_told {
                    self.tell(Report::Rate(hz));
                    self.rate_told = true;
                }
                return;
            }
            None => {
                self.want = false;
                self.tell(Report::GaveUp(format!(
                    "{} runs at {:.0} Hz, which SkyEQ does not play at; choose 44.1 kHz or 48 kHz in Audio MIDI Setup",
                    target.name, target.rate
                )));
                return;
            }
        }
        let Some(effect) = self.effect.take() else {
            return;
        };
        match Stream::system(&target.uid, effect) {
            Ok(stream) => {
                self.running = Some(Running {
                    uid: target.uid.clone(),
                    stream,
                    since: Instant::now(),
                    silent: Duration::ZERO,
                });
            }
            Err((why, effect)) => {
                self.effect = Some(effect);
                self.want = false;
                self.tell(Report::GaveUp(why));
            }
        }
    }

    /// Ends the tap, so the apps play straight to the output, and takes the
    /// chain back.
    fn end_tap(&mut self) {
        if let Some(r) = self.running.take() {
            self.gaps_before = self.gaps_before.saturating_add(r.stream.overloads());
            self.effect = r.stream.close();
        }
    }

    /// Turns System-wide off if, in its first seconds, the tap gives only
    /// silence while apps play: macOS has not allowed SkyEQ to hear them.
    fn check_silence(&mut self) {
        let Some(r) = self.running.as_mut() else {
            return;
        };
        if r.since.elapsed() > CHECK_FOR || r.stream.heard() > 0 {
            return;
        }
        if ffi::others_playing() {
            r.silent += TICK;
        }
        if r.silent >= SILENT_FOR {
            self.end_tap();
            self.want = false;
            self.tell(Report::GaveUp(
                "macOS gave SkyEQ only silence. Allow SkyEQ in System Settings › Privacy & Security › System Audio Recording, then turn System-wide on again".to_owned(),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(transport: [u8; 4], source: [u8; 4], name: &str) -> Device {
        Device {
            id: 1,
            transport: code(transport),
            source: code(source),
            rate: 48_000.0,
            uid: "uid".to_owned(),
            name: name.to_owned(),
        }
    }

    #[test]
    fn kinds_follow_how_the_output_is_connected() {
        let cases = [
            (
                device(*b"bltn", *b"ispk", "MacBook Air Speakers"),
                DeviceKind::BuiltIn,
            ),
            (
                device(*b"bltn", *b"hdpn", "Built-in Output"),
                DeviceKind::Headphones,
            ),
            (
                device(*b"bltn", *b"\0\0\0\0", "External Headphones"),
                DeviceKind::Headphones,
            ),
            (
                device(*b"blue", *b"\0\0\0\0", "AirPods"),
                DeviceKind::Bluetooth,
            ),
            (device(*b"usb ", *b"\0\0\0\0", "DAC"), DeviceKind::Usb),
            (device(*b"hdmi", *b"\0\0\0\0", "LG"), DeviceKind::Display),
            (
                device(*b"dprt", *b"\0\0\0\0", "Studio Display"),
                DeviceKind::Display,
            ),
            (
                device(*b"virt", *b"\0\0\0\0", "BlackHole"),
                DeviceKind::Other,
            ),
        ];
        for (d, kind) in cases {
            assert_eq!(kind_of(&d), kind, "{}", d.name);
        }
    }

    #[test]
    fn the_outputs_read_back_whole() {
        let outputs = ffi::devices(true);
        for d in &outputs {
            assert!(
                d.id != 0 && !d.uid.is_empty() && !d.name.is_empty(),
                "{d:?}"
            );
            assert!(d.rate > 0.0, "{d:?}");
            assert!(
                !d.uid.starts_with("skyeq."),
                "SkyEQ's own device listed: {d:?}"
            );
        }
        if let Some(d) = default_output(&outputs) {
            assert!(outputs.contains(d));
        }
    }

    #[test]
    fn only_rates_the_chain_plays_at_are_supported() {
        assert_eq!(supported(48_000.0), Some(48_000));
        assert_eq!(supported(44_100.2), Some(44_100));
        assert_eq!(supported(24_000.0), None);
        assert_eq!(supported(f64::NAN), None);
    }
}
