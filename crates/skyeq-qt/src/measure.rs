//! The Measure screen (card R-9): one measurement of the output SkyEQ plays
//! to, with your microphone, and the correction it proposes. The sweep plays
//! straight to that output, around SkyEQ's chain, so it measures the
//! speaker. Corrections are kept per output, and every render plays the
//! current output's.

use core::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use serde_json::json;
use skyeq_app::corrections::Corrections;
use skyeq_app::measuring::{MIN_MARGIN_DB, Plan, ReadError, Reading};
use skyeq_backend_api::DeviceKind;
use skyeq_backend_pipewire::system::OutputInfo;
use skyeq_backend_pipewire::{self as backend, Source, Target};
use skyeq_core::filter::{BandSpec, FilterKind};
use skyeq_core::units::{Decibels, Hertz, Q, SampleRate, Unit};
use skyeq_engine::correct::correction;
use skyeq_engine::device::DeviceProfile;
use skyeq_engine::measure::MeasureError;
use skyeq_engine::preset::Curve;
use skyeq_engine::target::Evaluate;

use crate::bridge::qobject;
use crate::listen::pipewire;
use crate::presets::config_dir;

/// The measurement's rate.
const RATE: SampleRate = SampleRate::Hz48000;
/// The same, in Hz.
const RATE_HZ: u32 = 48_000;
/// Interleaved channels of the streams.
const CHANNELS: usize = 2;
/// How long the microphone may take to start.
const MIC_START: Duration = Duration::from_secs(3);

/// A measurement playing and recording.
struct Run {
    /// Asks the worker to stop.
    stop: Arc<AtomicBool>,
    /// The worker's recording, or why there is none.
    done: mpsc::Receiver<Result<Vec<f64>, String>>,
    /// The worker.
    thread: Option<JoinHandle<()>>,
    /// When it started.
    started: Instant,
    /// How long it records.
    seconds: f64,
    /// What it plays and how it is read.
    plan: Plan,
    /// The output's profile, without its correction.
    device: DeviceProfile,
    /// The output measured.
    output: OutputInfo,
}

/// A finished reading and the correction it proposes.
struct Proposal {
    /// The output measured.
    output: OutputInfo,
    /// What was read.
    reading: Reading,
    /// The correction.
    correction: Curve,
}

/// The Measure screen's state, and every output's correction.
pub(crate) struct MeasureState {
    /// A measurement in progress.
    run: Option<Run>,
    /// The last reading, until applied or discarded.
    proposal: Option<Proposal>,
    /// What the screen says now.
    message: String,
    /// The corrections kept for your outputs.
    pub(crate) corrections: Corrections,
}

impl MeasureState {
    /// Reads the corrections kept. The note says which file did not load.
    pub(crate) fn open() -> (Self, Option<String>) {
        let corrections = Corrections::open(config_dir().join("corrections"));
        let note = corrections
            .problems
            .first()
            .map(|p| format!("Correction not loaded: {p}"));
        let state = Self {
            run: None,
            proposal: None,
            message: String::new(),
            corrections,
        };
        (state, note)
    }
}

/// Polls `ok` every 20 ms until it holds, `stop` is set or `limit` passes.
fn wait(limit: Duration, stop: &AtomicBool, ok: impl Fn() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit && !stop.load(Ordering::Relaxed) {
        if ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// Records the default input while `signal` plays (mono, on both channels)
/// to the output `node`, until `frames` frames are recorded from the moment
/// it started; returns the left channel from that moment.
fn capture(
    signal: Vec<f32>,
    frames: usize,
    node: String,
    stop: &AtomicBool,
) -> Result<Vec<f64>, String> {
    let room = (frames + 10 * usize::try_from(RATE_HZ).unwrap_or(0)) * CHANNELS;
    let kept: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::with_capacity(room)));
    let store = Arc::clone(&kept);
    let recording = backend::record(
        "SkyEQ measurement microphone",
        RATE_HZ,
        Source::DefaultInput,
        move |s| {
            if let Ok(mut all) = store.lock() {
                all.extend_from_slice(s);
            }
        },
    )
    .map_err(|e| pipewire(&e))?;
    let len = || kept.lock().map_or(0, |k| k.len() / CHANNELS);
    if !wait(MIC_START, stop, || len() > 0) {
        recording.stop();
        return Err(
            "Nothing came from the microphone: check that it is plugged in and chosen as the input"
                .to_owned(),
        );
    }
    let from = len();
    let mut at = 0;
    let target = Target {
        name: node,
        only: true,
        unity: true,
    };
    let player = backend::play("SkyEQ measurement", RATE_HZ, Some(target), move |out| {
        for frame in out.as_chunks_mut::<CHANNELS>().0 {
            *frame = [signal.get(at).copied().unwrap_or(0.0); CHANNELS];
            at += 1;
        }
    });
    let player = match player {
        Ok(p) => p,
        Err(e) => {
            recording.stop();
            return Err(pipewire(&e));
        }
    };
    let seconds = Duration::from_secs(u64::try_from(frames).unwrap_or(0) / u64::from(RATE_HZ));
    let finished = wait(seconds + Duration::from_secs(10), stop, || {
        len() >= from + frames
    });
    player.stop();
    recording.stop();
    if stop.load(Ordering::Relaxed) {
        return Err("Stopped".to_owned());
    }
    if !finished {
        return Err("The recording stopped before the end".to_owned());
    }
    let all = kept
        .lock()
        .map_err(|_| "The recording was lost".to_owned())?;
    Ok(all
        .get(from * CHANNELS..)
        .unwrap_or_default()
        .as_chunks::<CHANNELS>()
        .0
        .iter()
        .map(|[l, _]| f64::from(*l))
        .collect())
}

/// Why a recording was refused, in words.
fn refusal(e: ReadError) -> String {
    match e {
        ReadError::Measure(MeasureError::Silent) => {
            "Nothing was heard: check the microphone, the output and the volume".to_owned()
        }
        ReadError::Measure(_) => "The recording was too short: measure again".to_owned(),
        ReadError::TooQuiet { margin_db } => format!(
            "Too quiet: the sweep was {margin_db:.0} dB above the room's noise, {MIN_MARGIN_DB:.0} dB is needed. Turn the volume up or bring the microphone closer"
        ),
        ReadError::TooLoud => "Too loud: the microphone clipped. Turn the volume down".to_owned(),
        ReadError::NotRepeatable { spread_db, at_hz } => format!(
            "The sweeps differed by {spread_db:.1} dB at {at_hz:.0} Hz: keep the microphone still and the volume unchanged, then measure again"
        ),
    }
}

/// The output's playback node: its identity before the route.
fn node_of(output: &OutputInfo) -> String {
    output.id.split('#').next().unwrap_or_default().to_owned()
}

/// A built-in speaker's typical response, for the offline demonstration:
/// little below 150 Hz, a boxy peak, a dip in the presence, dull highs.
fn demo_speaker() -> Vec<BandSpec> {
    use FilterKind::{Bell, HighPass, HighShelf};
    [
        (HighPass, 160.0, 0.0, 0.9),
        (Bell, 450.0, 4.0, 1.4),
        (Bell, 3_200.0, -5.0, 2.0),
        (HighShelf, 9_000.0, -4.0, 0.7),
    ]
    .iter()
    .filter_map(|&(kind, hz, db, q)| {
        Some(BandSpec {
            kind,
            freq: Hertz::try_new(hz).ok()?,
            gain: Decibels::try_new(db).ok()?,
            q: Q::try_new(q).ok()?,
        })
    })
    .collect()
}

impl qobject::EqPanel {
    /// Starts a measurement of the output SkyEQ plays to. Listen stops.
    pub(crate) fn measure_start(mut self: Pin<&mut Self>) {
        if self.rust().measure.run.is_some() {
            return;
        }
        let Some(output) = self.rust().system.output().cloned() else {
            "SkyEQ is not playing to an output, so there is nothing to measure"
                .clone_into(&mut self.as_mut().rust_mut().measure.message);
            self.publish_measure();
            return;
        };
        let device = DeviceProfile {
            correction: None,
            ..self.rust().studio.device().clone()
        };
        let plan = match Plan::for_device(&device, RATE) {
            Ok(plan) => plan,
            Err(e) => {
                self.as_mut().rust_mut().measure.message = format!("Cannot measure: {e:?}");
                self.publish_measure();
                return;
            }
        };
        self.as_mut().rust_mut().listen.running = None;
        let (signal, frames, node) = (plan.signal(), plan.record_len(), node_of(&output));
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let worker = {
            let stop = Arc::clone(&stop);
            std::thread::Builder::new()
                .name("skyeq-measure".to_owned())
                .spawn(move || {
                    let _ = tx.send(capture(signal, frames, node, &stop));
                })
        };
        {
            let mut panel = self.as_mut().rust_mut();
            match worker {
                Ok(thread) => {
                    panel.measure.proposal = None;
                    panel.measure.message =
                        format!("Measuring {}: keep the room quiet", output.label);
                    panel.measure.run = Some(Run {
                        stop,
                        done: rx,
                        thread: Some(thread),
                        started: Instant::now(),
                        seconds: f64::from(u32::try_from(frames).unwrap_or(0)) / f64::from(RATE_HZ),
                        plan,
                        device,
                        output,
                    });
                }
                Err(e) => panel.measure.message = format!("Cannot measure: {e}"),
            }
        }
        self.as_mut().refresh();
        self.publish_measure();
    }

    /// Stops the measurement: the sound ends at once.
    pub(crate) fn measure_stop(self: Pin<&mut Self>) {
        if let Some(run) = &self.rust().measure.run {
            run.stop.store(true, Ordering::Relaxed);
        }
    }

    /// Follows a measurement in progress; reads it when it ends.
    pub(crate) fn poll_measure(mut self: Pin<&mut Self>) {
        let Some(run) = self.rust().measure.run.as_ref() else {
            return;
        };
        let result = match run.done.try_recv() {
            Err(TryRecvError::Empty) => {
                self.publish_measure();
                return;
            }
            Err(TryRecvError::Disconnected) => Err("The measurement ended unexpectedly".to_owned()),
            Ok(result) => result,
        };
        let Some(mut run) = self.as_mut().rust_mut().measure.run.take() else {
            return;
        };
        if let Some(thread) = run.thread.take() {
            let _ = thread.join();
        }
        match result {
            Ok(left) => self
                .as_mut()
                .read_measurement(&run.plan, &run.device, run.output, &left),
            Err(why) => self.as_mut().rust_mut().measure.message = why,
        }
        self.publish_measure();
    }

    /// Reads `left` as a measurement of `output` and proposes its correction.
    fn read_measurement(
        self: Pin<&mut Self>,
        plan: &Plan,
        device: &DeviceProfile,
        output: OutputInfo,
        left: &[f64],
    ) {
        let mut panel = self.rust_mut();
        let reading = match plan.read(left) {
            Ok(reading) => reading,
            Err(e) => {
                panel.measure.message = refusal(e);
                return;
            }
        };
        let flat = Curve::Parametric(Vec::new());
        match correction(&reading.response, &flat, &plan.limits(device)) {
            Ok(fix) => {
                panel.measure.message = format!(
                    "Measured {}: {:.0} dB above the room's noise, the sweeps agree within {:.1} dB, latency {:.0} ms",
                    output.label,
                    reading.margin_db,
                    reading.spread_db,
                    reading.latency_s * 1_000.0
                );
                panel.measure.proposal = Some(Proposal {
                    output,
                    reading,
                    correction: fix,
                });
            }
            Err(e) => panel.measure.message = format!("No correction: {e:?}"),
        }
    }

    /// Shows a measurement of a typical built-in speaker, simulated in
    /// memory with no audio device (the screenshots use it).
    pub(crate) fn measure_offline(mut self: Pin<&mut Self>) {
        let device = DeviceProfile {
            correction: None,
            ..self.rust().studio.device().clone()
        };
        let output = self.rust().system.output().cloned().unwrap_or(OutputInfo {
            id: "demonstration".to_owned(),
            label: "Built-in speakers (simulated)".to_owned(),
            kind: DeviceKind::BuiltIn,
        });
        let Ok(plan) = Plan::for_device(&device, RATE) else {
            return;
        };
        let Ok(left) = plan.rehearse(&demo_speaker(), 9_600) else {
            return;
        };
        self.as_mut()
            .read_measurement(&plan, &device, output, &left);
        self.publish_measure();
    }

    /// Keeps the proposed correction for its output, and plays it there now.
    pub(crate) fn measure_apply(mut self: Pin<&mut Self>) {
        let Some(p) = self.as_mut().rust_mut().measure.proposal.take() else {
            return;
        };
        let kept = self.as_mut().rust_mut().measure.corrections.keep(
            &p.output.id,
            &p.output.label,
            &p.correction,
        );
        self.as_mut().rust_mut().measure.message = match kept {
            Ok(()) => format!("Correction applied to {}", p.output.label),
            Err(e) => format!(
                "Correction applied to {}, but not kept for next time: {e}",
                p.output.label
            ),
        };
        self.as_mut().use_correction(&p.output.id);
        self.publish_measure();
    }

    /// Discards the proposed correction.
    pub(crate) fn measure_discard(mut self: Pin<&mut Self>) {
        {
            let mut panel = self.as_mut().rust_mut();
            panel.measure.proposal = None;
            "Discarded".clone_into(&mut panel.measure.message);
        }
        self.publish_measure();
    }

    /// Removes the current output's correction.
    pub(crate) fn correction_remove(mut self: Pin<&mut Self>) {
        let Some(output) = self.rust().system.output().cloned() else {
            return;
        };
        let removed = self
            .as_mut()
            .rust_mut()
            .measure
            .corrections
            .forget(&output.id);
        self.as_mut().rust_mut().measure.message = match removed {
            Ok(()) => format!("Correction removed from {}", output.label),
            Err(e) => format!(
                "Correction removed from {}, but its file remains: {e}",
                output.label
            ),
        };
        self.as_mut().use_correction(&output.id);
        self.publish_measure();
    }

    /// Plays `output`'s kept correction (or none) if it is the output now.
    fn use_correction(mut self: Pin<&mut Self>, output: &str) {
        let current = self.rust().system.output().map(|o| o.id.clone());
        if current.as_deref() != Some(output) {
            return;
        }
        let mut device = self.rust().studio.device().clone();
        device.correction = self.rust().measure.corrections.get(output).cloned();
        self.as_mut().rust_mut().studio.set_device(device);
        self.as_mut().rerender();
        self.refresh();
    }

    /// Copies the Measure screen's state into the `measure` property, as
    /// JSON.
    pub(crate) fn publish_measure(mut self: Pin<&mut Self>) {
        let panel = self.rust();
        let state = &panel.measure;
        let current = panel.system.output();
        let has = current.is_some_and(|o| state.corrections.get(&o.id).is_some());
        let (phase, progress) = match (&state.run, &state.proposal) {
            (Some(run), _) => (
                "running",
                (run.started.elapsed().as_secs_f64() / run.seconds).clamp(0.0, 1.0),
            ),
            (None, Some(_)) => ("result", 1.0),
            (None, None) => ("idle", 0.0),
        };
        let result = state.proposal.as_ref().map(|p| {
            let inside: Vec<&(f64, f64)> = p
                .reading
                .response
                .iter()
                .filter(|(f, _)| (200.0..=2_000.0).contains(f))
                .collect();
            let count = f64::from(u32::try_from(inside.len()).unwrap_or(1).max(1));
            let level = inside.iter().map(|(_, d)| d).sum::<f64>() / count;
            let hz: Vec<f64> = p.reading.response.iter().map(|(f, _)| *f).collect();
            let measured: Vec<f64> = p.reading.response.iter().map(|(_, d)| d - level).collect();
            let fix: Vec<f64> = hz
                .iter()
                .map(|&f| Hertz::try_new(f).map_or(0.0, |h| p.correction.db_at(h)))
                .collect();
            let predicted: Vec<f64> = measured.iter().zip(&fix).map(|(m, c)| m + c).collect();
            let bells = match &p.correction {
                Curve::Parametric(b) => b.len(),
                Curve::Points(_) => 0,
            };
            json!({
                "hz": hz,
                "measured": measured,
                "correction": fix,
                "predicted": predicted,
                "bells": bells,
                "for": p.output.label,
            })
        });
        let value = json!({
            "phase": phase,
            "progress": progress,
            "text": state.message,
            "output": current.map_or("", |o| o.label.as_str()),
            "has": has,
            "result": result,
        });
        let text = value.to_string();
        self.as_mut().set_measurement(QString::from(text.as_str()));
    }
}
