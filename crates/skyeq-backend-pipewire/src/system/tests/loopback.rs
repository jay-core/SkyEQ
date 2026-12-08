//! Measurement through PipeWire, by SkyEQ's own method. Run by hand:
//! `cargo test --release -p skyeq-backend-pipewire --lib -- --ignored --test-threads 1 --nocapture loopback`.
//! - **The loopback self-test** (card R-8, research C13): SkyEQ's real system
//!   path, its sink, the chain playing a known curve and a silent test
//!   output, measures as its curve. What you set is what plays.
//! - **Capture** (card R-9): a sweep played on a test output and recorded
//!   from its monitor by [`crate::record`] measures 0 dB.
//!
//! Silent: the sweeps play only into test nodes, which play nothing.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use skyeq_app::command::Editor;
use skyeq_app::listen::{self, SECTIONS};
use skyeq_app::state::State;
use skyeq_app::studio::Studio;
use skyeq_core::filter::{BandDesign, BandSpec, FilterKind, Matched, Probe};
use skyeq_core::params::Transition;
use skyeq_core::units::{Hertz, Normalize, SampleRate, Seconds, Unit};
use skyeq_engine::device::{ClassDefaults, DeviceClass, DeviceProfile};
use skyeq_engine::measure::Sweep;
use skyeq_engine::preset::Curve;
use skyeq_engine::solver::MinimaxAdaptive;

use super::easyeffects::{first_sound, once};
use super::{
    CHANNELS, RATE, TestOutput, assert_sends_only_to, player_into, skyeq_with, unique, wait,
};
use crate::{Source, Target, record};

/// The rate as a SkyEQ unit.
const SKYEQ_RATE: SampleRate = SampleRate::Hz48000;

/// The sweep's peak: −20 dBFS, clear of Protect's limiter with the curve's
/// boost.
const LEVEL: f64 = 0.1;

/// Frames kept before the first sound arrives, so the sweep's start is in.
const LEAD: usize = 2_400;

/// The known curve: a low cut, a mid boost, a narrow dip, bright highs.
fn curve() -> Vec<BandSpec> {
    use FilterKind::{Bell, HighShelf, LowShelf};
    [
        (LowShelf, 100.0, -4.0, 0.707),
        (Bell, 1_000.0, 5.0, 1.0),
        (Bell, 3_000.0, -3.0, 2.0),
        (HighShelf, 8_000.0, 3.0, 0.707),
    ]
    .map(|(kind, hz, db, q)| BandSpec::try_new(kind, hz, db, q).unwrap())
    .to_vec()
}

/// The curve's designed response at `hz`, dB.
fn truth(bells: &[BandSpec], hz: f64) -> f64 {
    let probe = Probe::new(Hertz::try_new(hz).unwrap().normalize(SKYEQ_RATE).unwrap());
    bells
        .iter()
        .map(|b| {
            Matched::design(b, SKYEQ_RATE)
                .unwrap()
                .magnitude_db_at(&probe)
        })
        .sum()
}

/// A 12th of an octave apart, 40 Hz to 16 kHz.
fn points() -> Vec<f64> {
    (0..=120)
        .map(|k| 40.0 * 2_f64.powf(f64::from(k) / 12.0))
        .take_while(|&f| f <= 16_000.0)
        .collect()
}

/// A two-second sweep, 20 Hz to 20 kHz.
fn sweep() -> Sweep {
    Sweep::new(
        SKYEQ_RATE,
        Hertz::try_new(20.0).unwrap(),
        Hertz::try_new(20_000.0).unwrap(),
        Seconds::try_new(2.0).unwrap(),
    )
    .unwrap()
}

/// `sweep` at [`LEVEL`] on both channels, then a second of silence.
fn track(sweep: &Sweep) -> Vec<f32> {
    #[expect(clippy::cast_possible_truncation, reason = "a test signal")]
    let mut track: Vec<f32> = sweep
        .signal()
        .iter()
        .flat_map(|v| [(LEVEL * v) as f32; CHANNELS])
        .collect();
    let second = usize::try_from(RATE).unwrap();
    track.resize(track.len() + second * CHANNELS, 0.0);
    track
}

/// Waits until `frames` frames have arrived after the first sound in what
/// `recorded` returns.
fn wait_for(frames: usize, recorded: impl Fn() -> Vec<f32>) {
    let arrived = |r: &[f32]| first_sound(r).is_some_and(|s| r.len() / CHANNELS >= s + frames);
    assert!(
        wait(Duration::from_secs(15), || arrived(&recorded())).is_some(),
        "the sweep did not arrive"
    );
}

/// The left channel of interleaved `recorded`, from [`LEAD`] frames before
/// its first sound.
fn left_from_first_sound(recorded: &[f32]) -> Vec<f64> {
    let start = first_sound(recorded).unwrap().saturating_sub(LEAD);
    recorded[start * CHANNELS..]
        .as_chunks::<CHANNELS>()
        .0
        .iter()
        .map(|[l, _]| f64::from(*l))
        .collect()
}

/// The farthest the measurement of `left` is from `expected` (dB at Hz)
/// plus the played level: (Hz, dB).
fn worst_miss(sweep: &Sweep, left: &[f64], expected: impl Fn(f64) -> f64) -> (f64, f64) {
    let points = points();
    let got = sweep.response(left, &points, 24.0).unwrap();
    let level = 20.0 * LEVEL.log10();
    points
        .iter()
        .zip(&got)
        .map(|(&hz, db)| (hz, db - level - expected(hz)))
        .fold(
            (0.0, 0.0),
            |w: (f64, f64), m| {
                if m.1.abs() > w.1.abs() { m } else { w }
            },
        )
}

#[test]
#[ignore = "needs PipeWire; run by hand (silent)"]
fn the_system_path_measures_as_its_curve() {
    let bells = curve();
    let mut state = State::start();
    state.editor = Editor::Parametric;
    state.sound.curve = Curve::Parametric(bells.clone());
    let profile = DeviceProfile::defaults(DeviceClass::Unknown, "loopback");
    let mut studio = Studio::new(state, MinimaxAdaptive, profile, SKYEQ_RATE);
    let sound = studio
        .snapshot::<SECTIONS>(SKYEQ_RATE, Transition::Crossfade)
        .unwrap();
    let (_feed, mut effect) = listen::open_effect(sound, SKYEQ_RATE).unwrap();
    let device = TestOutput::new("loopback_device");
    let (_system, sink) = skyeq_with("loopback_skyeq", &device.name, move |io: &mut [f32]| {
        effect.process(io);
    });
    assert_sends_only_to(&sink, &device.name);

    let sweep = sweep();
    let track = track(&sweep);
    let frames = track.len() / CHANNELS;
    let player = player_into("loopback_player", &sink, once(track));
    wait_for(frames, || device.recorded());
    player.stop();

    let left = left_from_first_sound(&device.recorded());
    let (at, worst) = worst_miss(&sweep, &left, |hz| truth(&bells, hz));
    println!("loopback, 40 Hz to 16 kHz: worst {worst:+.3} dB at {at:.0} Hz");
    assert!(
        worst.abs() <= 0.1,
        "the system path differs from its curve by {worst:+.2} dB at {at:.0} Hz"
    );
}

#[test]
#[ignore = "needs PipeWire; run by hand (silent)"]
fn a_recording_measures_what_played() {
    let speaker = TestOutput::new("loopback_speaker");
    let kept: Arc<Mutex<Vec<f32>>> = Arc::default();
    let store = Arc::clone(&kept);
    let source = Source::Monitor(Target {
        name: speaker.name.clone(),
        only: true,
        unity: true,
    });
    let recording = record(&unique("loopback_recorder"), RATE, source, move |s| {
        if let Ok(mut all) = store.lock() {
            all.extend_from_slice(s);
        }
    })
    .unwrap();

    let sweep = sweep();
    let track = track(&sweep);
    let frames = track.len() / CHANNELS;
    let player = player_into("loopback_speaker_player", &speaker.name, once(track));
    wait_for(frames, || kept.lock().unwrap().clone());
    player.stop();
    recording.stop();

    let left = left_from_first_sound(&kept.lock().unwrap());
    let (at, worst) = worst_miss(&sweep, &left, |_| 0.0);
    println!("capture, 40 Hz to 16 kHz: worst {worst:+.3} dB at {at:.0} Hz");
    assert!(
        worst.abs() <= 0.1,
        "the recording differs from what played by {worst:+.2} dB at {at:.0} Hz"
    );
}
