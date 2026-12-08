//! The measurement closes its loop (card R-8): a simulated speaker is
//! measured with the sweep, and its correction is fitted and put in its
//! device profile. The sweep then plays through SkyEQ's real effect and the
//! same speaker, and is measured again: the speaker with its correction is
//! flat within 1 dB from 60 Hz to 12 kHz, in the graphic editor and in
//! Parametric.
#![allow(
    clippy::disallowed_methods,
    reason = "tests build their signals with std maths; product code uses libm (card R-10)"
)]

use std::time::SystemTime;

use skyeq_app::command::{Command, Editor};
use skyeq_app::listen::{self, CHANNELS, Effect, SECTIONS};
use skyeq_app::state::State;
use skyeq_app::studio::Studio;
use skyeq_core::filter::{BandDesign, BandSpec, FilterKind, Matched};
use skyeq_core::params::Transition;
use skyeq_core::section::{Section, Svf};
use skyeq_core::units::{Decibels, Hertz, Q, SampleRate, Seconds, Unit};
use skyeq_engine::correct::{Limits, correction};
use skyeq_engine::device::{ClassDefaults, DeviceClass, DeviceProfile};
use skyeq_engine::measure::Sweep;
use skyeq_engine::preset::Curve;
use skyeq_engine::solver::MinimaxAdaptive;

/// The stream rate.
const RATE: SampleRate = SampleRate::Hz48000;
/// Frames per buffer, as SkyEQ asks PipeWire for.
const BUFFER: usize = 512;
/// The sweep's peak: −20 dBFS, well clear of Protect's limiter.
const LEVEL: f64 = 0.1;

/// The simulated speaker: a peak at 180 Hz, a dip at 2.5 kHz, dull highs.
fn speaker() -> Option<Vec<Svf>> {
    use FilterKind::{Bell, HighShelf};
    [
        (Bell, 180.0, 6.0, 1.5),
        (Bell, 2_500.0, -5.0, 2.0),
        (HighShelf, 8_000.0, -3.0, 0.707),
    ]
    .iter()
    .map(|&(kind, hz, db, q)| {
        let spec = BandSpec {
            kind,
            freq: Hertz::try_new(hz).ok()?,
            gain: Decibels::try_new(db).ok()?,
            q: Q::try_new(q).ok()?,
        };
        let mut section = Svf::UNITY;
        section.set(&Matched::design(&spec, RATE).ok()?);
        Some(section)
    })
    .collect()
}

/// `x` played by the speaker.
fn through_speaker(x: &[f64]) -> Option<Vec<f64>> {
    let mut sections = speaker()?;
    Some(
        x.iter()
            .map(|&v| sections.iter_mut().fold(v, |acc, s| s.tick(acc)))
            .collect(),
    )
}

/// A two-second sweep, 20 Hz to 20 kHz.
fn sweep() -> Option<Sweep> {
    Sweep::new(
        RATE,
        Hertz::try_new(20.0).ok()?,
        Hertz::try_new(20_000.0).ok()?,
        Seconds::try_new(2.0).ok()?,
    )
    .ok()
}

/// The sweep at [`LEVEL`], with half a second of silence for its tail.
fn played(s: &Sweep) -> Vec<f64> {
    let mut x: Vec<f64> = s.signal().iter().map(|v| LEVEL * v).collect();
    x.resize(x.len() + 24_000, 0.0);
    x
}

/// A 24th of an octave apart, 20 Hz to 20 kHz.
fn points() -> Vec<f64> {
    (0..=240)
        .map(|k| 20.0 * 2_f64.powf(f64::from(k) / 24.0))
        .take_while(|&f| f <= 20_000.0)
        .collect()
}

/// The response of `recorded`, (Hz, dB), smoothed over a 24th of an octave.
fn measure(s: &Sweep, recorded: &[f64]) -> Option<Vec<(f64, f64)>> {
    let points = points();
    let db = s.response(recorded, &points, 24.0).ok()?;
    Some(points.into_iter().zip(db).collect())
}

/// The farthest point from flat, 60 Hz to 12 kHz, against the level from
/// 200 Hz to 2 kHz: (Hz, dB).
fn worst_from_flat(measured: &[(f64, f64)]) -> Option<(f64, f64)> {
    let band: Vec<f64> = measured
        .iter()
        .filter(|(f, _)| (200.0..=2_000.0).contains(f))
        .map(|(_, d)| *d)
        .collect();
    let level = band.iter().sum::<f64>() / f64::from(u32::try_from(band.len()).ok()?);
    Some(
        measured
            .iter()
            .filter(|(f, _)| (60.0..=12_000.0).contains(f))
            .map(|&(f, d)| (f, d - level))
            .fold((0.0, 0.0), |worst, (f, miss)| {
                if miss.abs() > worst.1.abs() {
                    (f, miss)
                } else {
                    worst
                }
            }),
    )
}

/// `x` through SkyEQ's system-wide effect: both channels in, the left one
/// out.
#[expect(clippy::cast_possible_truncation, reason = "a test signal")]
fn through_effect(effect: &mut Effect, x: &[f64]) -> Vec<f64> {
    let mut out = Vec::with_capacity(x.len());
    for part in x.chunks(BUFFER) {
        let mut io: Vec<f32> = part.iter().flat_map(|&v| [v as f32; CHANNELS]).collect();
        effect.process(&mut io);
        out.extend(
            io.as_chunks::<CHANNELS>()
                .0
                .iter()
                .map(|[l, _]| f64::from(*l)),
        );
    }
    out
}

/// The loop's two measurements: the speaker alone, then with SkyEQ.
struct Loop {
    /// The speaker alone: (Hz, dB) farthest from flat.
    before: (f64, f64),
    /// The speaker with its correction.
    after: (f64, f64),
}

/// Measures, corrects with `editor`, and measures again.
fn corrected(editor: Editor) -> Option<Loop> {
    let s = sweep()?;
    let first = measure(&s, &through_speaker(&played(&s))?)?;
    let mut device = DeviceProfile::defaults(DeviceClass::Unknown, "speaker");
    let flat = Curve::Parametric(Vec::new());
    device.correction = Some(correction(&first, &flat, &Limits::of(&device)).ok()?);
    let mut studio = Studio::new(State::start(), MinimaxAdaptive, device, RATE);
    let mut sound = studio
        .snapshot::<SECTIONS>(RATE, Transition::Crossfade)
        .ok()?;
    if editor != Editor::Graphic31 {
        sound = studio
            .command::<SECTIONS>(Command::SetEditor(editor), SystemTime::UNIX_EPOCH)
            .ok()?
            .1;
    }
    let (_feed, mut effect) = listen::open_effect(sound, RATE)?;
    let heard = through_speaker(&through_effect(&mut effect, &played(&s)))?;
    Some(Loop {
        before: worst_from_flat(&first)?,
        after: worst_from_flat(&measure(&s, &heard)?)?,
    })
}

/// Asserts the loop closed: the speaker was not flat, and now is.
fn assert_flat(got: &Loop) {
    let ((was_at, was), (at, miss)) = (got.before, got.after);
    assert!(
        was.abs() > 3.0,
        "the speaker is {was:.2} dB at {was_at:.0} Hz"
    );
    assert!(miss.abs() <= 1.0, "{miss:.2} dB at {at:.0} Hz");
}

#[test]
fn the_corrected_speaker_measures_flat_in_the_graphic_editor() {
    assert_flat(&corrected(Editor::Graphic31).unwrap());
}

#[test]
fn the_corrected_speaker_measures_flat_in_parametric() {
    assert_flat(&corrected(Editor::Parametric).unwrap());
}
