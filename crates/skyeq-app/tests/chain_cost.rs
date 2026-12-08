//! What SkyEQ's chain costs on the audio thread (card R-3): 31 bands with
//! Protect, at 48 kHz, in 512-frame buffers, on pink noise at two levels:
//! as loud as typical modern music, and loud enough to keep the limiter busy
//! (its peak check then runs on nearly every sample). A measurement, run by
//! hand in release:
//! `cargo test --release -p skyeq-app --test chain_cost -- --ignored --nocapture`.
#![allow(
    clippy::disallowed_methods,
    reason = "tests build their signals with std maths; product code uses libm (card R-10)"
)]

use std::time::{Duration, Instant, SystemTime};

use skyeq_app::command::Command;
use skyeq_app::listen::{self, CHANNELS, PinkNoise, SECTIONS};
use skyeq_app::state::State;
use skyeq_app::studio::Studio;
use skyeq_core::params::Transition;
use skyeq_core::units::{Decibels, SampleRate, Unit};
use skyeq_engine::device::{ClassDefaults, DeviceClass, DeviceProfile};
use skyeq_engine::solver::MinimaxAdaptive;

/// Audio processed per level.
const SECONDS: u64 = 60;

/// Frames per buffer, as SkyEQ asks PipeWire for.
const BUFFER: usize = 512;

/// What one level cost.
struct Cost {
    /// Share of one core, %.
    share: f64,
    /// The limiter's lowest gain, dB.
    limiter_db: f64,
}

/// `SECONDS` of pink noise at `rms_dbfs`, mono.
fn pink(rms_dbfs: f64) -> Vec<f32> {
    let mut noise = PinkNoise::new();
    let raw: Vec<f32> = (0..SECONDS * 48_000).map(|_| noise.next_sample()).collect();
    let power = raw.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / 2_880_000.0;
    let scale = 10.0_f64.powf(rms_dbfs / 20.0) / power.sqrt();
    #[expect(clippy::cast_possible_truncation, reason = "a test signal")]
    raw.iter().map(|x| (f64::from(*x) * scale) as f32).collect()
}

/// Runs `signal` through a fresh chain set to a boosted curve and times
/// it; `None` if the chain could not be set up.
fn cost(signal: &[f32]) -> Option<Cost> {
    let rate = SampleRate::Hz48000;
    let device = DeviceProfile::defaults(DeviceClass::Unknown, "measurement");
    let mut studio = Studio::new(State::start(), MinimaxAdaptive, device, rate);
    let mut sound = studio
        .snapshot::<SECTIONS>(rate, Transition::Crossfade)
        .ok()?;
    for (band, db) in [
        (0, 6.0),
        (4, 4.0),
        (12, -3.0),
        (17, -3.0),
        (25, 3.0),
        (30, 5.0),
    ] {
        let gain = Decibels::try_new(db).ok()?;
        sound = studio
            .command::<SECTIONS>(Command::SetGain { band, gain }, SystemTime::now())
            .ok()?
            .1;
    }
    let (mut feed, mut effect) = listen::open_effect(sound, rate)?;
    let mut buffer = vec![0.0_f32; BUFFER * CHANNELS];
    let mut busy = Duration::ZERO;
    let mut lowest = 1.0_f64;
    for part in signal.as_chunks::<BUFFER>().0 {
        for (frame, x) in buffer.as_chunks_mut::<CHANNELS>().0.iter_mut().zip(part) {
            *frame = [*x; CHANNELS];
        }
        let began = Instant::now();
        effect.process(&mut buffer);
        busy += began.elapsed();
        lowest = lowest.min(feed.report().limiter.get());
    }
    assert!(feed.fault().is_none(), "the chain reported a fault");
    Some(Cost {
        share: busy.as_secs_f64() / Duration::from_secs(SECONDS).as_secs_f64() * 100.0,
        limiter_db: 20.0 * lowest.log10(),
    })
}

/// Runs: the CPU's clock changes with load, so one run is not enough.
const RUNS: usize = 5;

/// [`RUNS`] measurements of `signal`, sorted by cost.
fn costs(signal: &[f32]) -> Vec<Cost> {
    let mut all: Vec<Cost> = (0..RUNS).filter_map(|_| cost(signal)).collect();
    all.sort_by(|a, b| a.share.total_cmp(&b.share));
    all
}

/// The middle, lowest and highest cost, as text.
fn spread(all: &[Cost]) -> String {
    let share = |i: usize| all.get(i).map_or(f64::NAN, |c| c.share);
    format!(
        "{:.3} (from {:.3} to {:.3})",
        share(all.len() / 2),
        share(0),
        share(all.len().saturating_sub(1))
    )
}

#[test]
#[ignore = "a measurement: run by hand in release"]
fn the_chain_costs_under_two_percent_of_a_core() {
    let (music, loud) = (pink(-14.0), pink(-6.0));
    let _warm_up = cost(&loud);
    let typical = costs(&music);
    let busy = costs(&loud);
    let limiter = |all: &[Cost]| all.first().map_or(f64::NAN, |c| c.limiter_db);
    println!(
        "% of one core, {SECONDS} s of audio per run, median of {RUNS}: \
         music-loud (−14 dBFS RMS) {}, limiter down to {:.1} dB; \
         limiter busy (−6 dBFS RMS) {}, limiter down to {:.1} dB",
        spread(&typical),
        limiter(&typical),
        spread(&busy),
        limiter(&busy)
    );
    assert_eq!(typical.len(), RUNS, "every run set up");
    assert!(
        limiter(&busy) < -3.0,
        "the loud level kept the limiter busy"
    );
    let median = typical.get(RUNS / 2).map_or(f64::NAN, |c| c.share);
    assert!(median < 2.0, "the chain costs {median:.3} % of one core");
}
