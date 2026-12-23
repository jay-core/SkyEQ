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
//! - **A tap has heard nothing while apps play for 3 seconds:** it was
//!   opened before macOS allowed SkyEQ to hear them (the apps stay muted,
//!   and a tap never starts hearing once allowed), so it is opened again. If
//!   the new tap hears nothing either, macOS has not allowed it: System-wide
//!   turns off and says where to allow it.
//! - **You pick an output in SkyEQ:** it becomes the default output, as in
//!   Sound settings.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use skyeq_backend_api::DeviceKind;
use skyeq_backend_api::host::{Link, OutputChoice, OutputInfo, Report, Request};
use skyeq_core::units::{Rate, SampleRate};

use crate::ffi::{self, Device, Fill, Stream};

/// How often the worker looks at the outputs.
const TICK: Duration = Duration::from_millis(200);

/// How long a tap may hear nothing while apps play.
const SILENT_FOR: Duration = Duration::from_secs(3);

/// How many times in a row the output may refuse SkyEQ before it gives up:
/// 5 s of ticks, since an output that is just being changed refuses too.
const REFUSALS: u32 = 25;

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

/// SkyEQ's system-wide sound on macOS, running on its own thread until
/// stopped or dropped.
pub type System = Link;

/// Starts SkyEQ's system-wide sound at `rate` Hz, running `effect` on each
/// block of interleaved stereo. It starts off; [`Link::set_default`]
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
    let (requests, requests_rx) = mpsc::channel::<Request>();
    let (reports_tx, reports) = mpsc::channel();
    let gaps = Arc::new(AtomicU32::new(0));
    let mut worker = Worker::new(rate, Box::new(effect), reports_tx, Arc::clone(&gaps));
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
    Ok(Link::new(post, reports, gaps, wait))
}

/// The tap that runs now.
struct Running {
    /// The output it is on.
    uid: String,
    /// The stream.
    stream: Stream,
    /// How long other apps have played while it heard nothing.
    silent: Duration,
    /// It was opened again because the tap before it heard nothing.
    retried: bool,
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
    /// Shared with [`Link::gaps`].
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
    /// What keeps SkyEQ from the output, as last told.
    held: Option<String>,
    /// How many times in a row the output refused SkyEQ.
    refused: u32,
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
            held: None,
            refused: 0,
        }
    }

    /// Acts on requests and looks at the outputs until asked to quit.
    fn run(&mut self, requests: &Receiver<Request>) {
        loop {
            match requests.recv_timeout(TICK) {
                Ok(Request::Default(on)) => {
                    self.want = on;
                    self.refused = 0;
                    if !on {
                        self.hold(None);
                    }
                }
                Ok(Request::Choose(id)) => {
                    let _ = ffi::set_default_output(&id);
                }
                Ok(Request::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(Request::SetUp | Request::Remove) | Err(RecvTimeoutError::Timeout) => {}
            }
            self.tick();
        }
        self.end_tap();
    }

    /// Says what keeps SkyEQ from the output, once; `None` when nothing
    /// does any more.
    fn hold(&mut self, why: Option<String>) {
        if self.held != why {
            self.tell(Report::Held(why.clone()));
            self.held = why;
        }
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
        self.check_silence(target.as_ref());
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
                self.hold(Some(format!(
                    "{} runs at {:.0} Hz, which SkyEQ does not play at: a call on a Bluetooth headset does this until it ends. Otherwise choose 44.1 kHz or 48 kHz in Audio MIDI Setup",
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
                self.refused = 0;
                self.hold(None);
                self.running = Some(Running {
                    uid: target.uid.clone(),
                    stream,
                    silent: Duration::ZERO,
                    retried: false,
                });
            }
            Err((why, effect)) => {
                self.effect = Some(effect);
                self.refused += 1;
                if self.refused >= REFUSALS {
                    self.refused = 0;
                    self.want = false;
                    self.tell(Report::GaveUp(why));
                }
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

    /// Opens a tap again if it has heard nothing while apps played for
    /// [`SILENT_FOR`]; turns System-wide off if the new one hears nothing
    /// either: macOS has not allowed SkyEQ to hear the apps.
    fn check_silence(&mut self, target: Option<&Device>) {
        let Some(r) = self.running.as_mut() else {
            return;
        };
        if r.stream.heard() > 0 {
            return;
        }
        if ffi::others_playing() {
            r.silent += TICK;
        }
        if r.silent < SILENT_FOR {
            return;
        }
        let retried = r.retried;
        self.end_tap();
        if !retried && let Some(t) = target {
            self.open_tap(t);
            if let Some(again) = self.running.as_mut() {
                again.retried = true;
            }
            return;
        }
        self.want = false;
        self.tell(Report::GaveUp(
            "macOS gave SkyEQ only silence. Allow SkyEQ in System Settings › Privacy & Security › System Audio Recording, then turn System-wide on again".to_owned(),
        ));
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
