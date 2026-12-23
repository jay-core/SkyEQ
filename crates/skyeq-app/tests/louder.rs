//! A slider raised never makes the music quieter (card R-18): loud music
//! through the whole chain, Protect included, on a small speaker and on
//! headphones, with each slider group at 0, +6, +9 and +12 dB.
#![allow(
    clippy::disallowed_methods,
    reason = "tests build their signals with std maths; product code uses libm (card R-10)"
)]

use std::time::SystemTime;

use skyeq_app::command::Command;
use skyeq_app::listen::{self, CHANNELS, PinkNoise, SECTIONS};
use skyeq_app::state::State;
use skyeq_app::studio::Studio;
use skyeq_core::units::{Decibels, SampleRate, Unit};
use skyeq_engine::device::{ClassDefaults, DeviceClass, DeviceProfile};
use skyeq_engine::solver::MinimaxAdaptive;

/// The stream's rate.
const RATE: SampleRate = SampleRate::Hz48000;

/// Frames per buffer.
const BUFFER: usize = 512;

/// Buffers of music: 4 seconds.
const BUFFERS: usize = 375;

/// Buffers before the level is read: the chain settles.
const SETTLE: usize = 60;

/// Peaks no sound may pass: Protect's −1 dBTP ceiling.
const CEILING: f64 = 0.891_3;

/// The level of `x`, dBFS.
fn level(x: &[f64]) -> f64 {
    let count = f64::from(u32::try_from(x.len()).unwrap_or(1));
    10.0 * (x.iter().map(|v| v * v).sum::<f64>() / count).log10()
}

/// Pink noise pressed to about −9 dBFS with its peaks at 0, as loud masters
/// are.
fn loud_music() -> Vec<f64> {
    let mut noise = PinkNoise::new();
    let raw: Vec<f64> = (0..BUFFERS * BUFFER)
        .map(|_| f64::from(noise.next_sample()))
        .collect();
    let gain = 10.0_f64.powf((-8.5 - level(&raw)) / 20.0);
    raw.iter().map(|v| (v * gain).tanh()).collect()
}

/// `music` with `bands` at `db` on an output of `class`: its level and its
/// highest sample; `None` if the chain could not be set up.
#[expect(clippy::cast_possible_truncation, reason = "a test signal")]
fn played(
    music: &[f64],
    class: DeviceClass,
    bands: core::ops::Range<usize>,
    db: f64,
) -> Option<(f64, f64)> {
    let device = DeviceProfile::defaults(class, "test");
    let mut studio = Studio::new(State::start(), MinimaxAdaptive, device, RATE);
    let gain = Decibels::try_new(db).ok()?;
    let gains = bands.map(|band| (band, gain)).collect();
    let (_, sound) = studio
        .command::<SECTIONS>(Command::Draw { gains }, SystemTime::UNIX_EPOCH)
        .ok()?;
    let (_feed, mut effect) = listen::open_effect(sound, RATE)?;
    let mut out = Vec::with_capacity(music.len());
    for part in music.as_chunks::<BUFFER>().0 {
        let mut io: Vec<f32> = part.iter().flat_map(|&v| [v as f32; CHANNELS]).collect();
        effect.process(&mut io);
        out.extend(io.as_chunks::<CHANNELS>().0.iter().map(|f| f64::from(f[0])));
    }
    let peak = out.iter().fold(0.0_f64, |top, v| top.max(v.abs()));
    Some((level(out.get(SETTLE * BUFFER..)?), peak))
}

#[test]
fn a_slider_raised_never_makes_loud_music_quieter() {
    let music = loud_music();
    for class in [DeviceClass::LaptopSpeakers, DeviceClass::Headphones] {
        for bands in [5..6, 3..10, 17..24, 0..31] {
            let flat = played(&music, class, bands.clone(), 0.0).unwrap().0;
            for db in [6.0, 9.0, 12.0] {
                let (now, peak) = played(&music, class, bands.clone(), db).unwrap();
                println!(
                    "{class:?} bands {bands:?} +{db}: {:+.2} dB, peak {peak:.3}",
                    now - flat
                );
                assert!(now > flat - 0.1, "{class:?} {bands:?} +{db}: quieter");
                assert!(peak <= CEILING, "{class:?} {bands:?} +{db}: peak {peak}");
            }
        }
    }
}
