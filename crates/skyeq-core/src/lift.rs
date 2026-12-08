//! Lift: quiet music louder, with nothing for Protect to squash (card R-14).
//!
//! The Preamp dial's upper half, run after the EQ and the layers and just
//! before [`Protect`](crate::protect). It is not plain gain:
//!
//! 1. It measures the music's level: the mean square of both channels
//!    together, over [`DETECT`].
//! 2. Quiet music is raised by the whole Lift; louder music by less, so its
//!    level after Lift stays at or below [`LIFT_TARGET`]. The true-peak
//!    limiter is left almost nothing to do: no bursting, no squashing.
//! 3. Below [`LIFT_FLOOR`] nothing is raised, and the Lift fades in over the
//!    [`FLOOR_KNEE`] above it: hiss, room noise and the silence between
//!    tracks stay where they were.
//! 4. The gain falls within [`FALL`] and rises over [`RISE`], and glides
//!    across each chunk, so it never clicks or pumps.
//!
//! The gain for a chunk comes from the level measured before it:
//! feed-forward, as Protect's long-term guard. Lift at 0 dB, once settled,
//! is the identity: not one sample changes.

use crate::block::{CHUNK, Chunk};
use crate::section::flush;
use crate::smooth::{Ramp, Smooth, Smoother};
use crate::units::{Decibels, Rate, SampleRate, Samples};

/// The most Lift there is.
pub const LIFT_MAX: Decibels = Decibels(12.0);

/// The level Lift raises music to at most, in dBFS (mean square). It sits
/// below Protect's long-term guard and leaves the peaks of most music under
/// the true-peak ceiling.
pub const LIFT_TARGET: f64 = -14.0;

/// Below this level, in dBFS, nothing is raised.
pub const LIFT_FLOOR: f64 = -55.0;

/// Above [`LIFT_FLOOR`], the Lift fades in over this many dB.
pub const FLOOR_KNEE: f64 = 6.0;

/// The level detector's time constant, in seconds.
pub const DETECT: f64 = 0.05;

/// How fast the gain falls when the music gets louder, in seconds.
pub const FALL: f64 = 0.02;

/// How slowly the gain rises when the music gets quieter, in seconds.
pub const RISE: f64 = 0.4;

/// A gain this close to 0 dB, with the dial at 0, is 0 dB exactly.
const SETTLED_DB: f64 = 1e-4;

/// The Lift stage for `C` channels.
#[derive(Clone, Copy, Debug)]
pub struct Lift<const C: usize> {
    /// The dial, dB (0 to [`LIFT_MAX`]).
    pub(crate) amount: f64,
    /// Running mean square, both channels together.
    pub(crate) power: f64,
    /// Per-frame weight of the newest sample in the running mean.
    pub(crate) alpha: f64,
    /// The gain now, dB, moved once per chunk.
    pub(crate) gain_db: f64,
    /// The gain applied, linear, gliding across each chunk.
    pub(crate) gain: Smoother<1>,
    /// The stream's rate, Hz.
    pub(crate) hz: f64,
}

/// Weight per step for a time constant of `seconds`, `frames` frames a
/// step, at `hz`.
fn weight(seconds: f64, frames: usize, hz: f64) -> f64 {
    let n = f64::from(u32::try_from(frames).unwrap_or(0));
    1.0 - libm::exp(-n / (seconds * hz))
}

/// The Lift, in dB, that music at `level` dBFS should get from a dial at
/// `amount` dB.
#[must_use]
pub fn wanted(amount: f64, level: f64) -> f64 {
    let fade = ((level - (LIFT_FLOOR - FLOOR_KNEE)) / FLOOR_KNEE).clamp(0.0, 1.0);
    let room = (LIFT_TARGET - level).clamp(0.0, amount);
    fade * room
}

impl<const C: usize> Lift<C> {
    /// Lift at `amount` dB for a stream at `rate`, at rest.
    pub(crate) fn new(rate: SampleRate, amount: Decibels) -> Self {
        let hz = rate.hz();
        Self {
            amount: amount.0,
            power: 0.0,
            alpha: weight(DETECT, 1, hz),
            gain_db: 0.0,
            gain: Smoother::at([1.0]),
            hz,
        }
    }

    /// Takes a new dial setting; the gain moves to it at its own pace.
    pub(crate) const fn set(&mut self, amount: Decibels) {
        self.amount = amount.0;
    }

    /// Lifts one chunk.
    pub(crate) fn run(&mut self, chunk: &mut Chunk<C>) {
        let n = chunk.len.min(CHUNK);
        let level = 10.0 * libm::log10(self.power.max(1e-20));
        let want = wanted(self.amount, level);
        let tau = if want < self.gain_db { FALL } else { RISE };
        self.gain_db += weight(tau, n, self.hz) * (want - self.gain_db);
        if self.amount <= 0.0 && self.gain_db.abs() < SETTLED_DB {
            self.gain_db = 0.0;
        }
        let target = libm::pow(10.0, self.gain_db / 20.0);
        let frames = Samples(u32::try_from(n).unwrap_or(0));
        self.gain.retarget([target], Ramp::Glide(frames));
        let mut gains = [1.0; CHUNK];
        for g in gains.iter_mut().take(n) {
            [*g] = self.gain.advance();
        }
        let per_lane = 1.0 / f64::from(u32::try_from(C.max(1)).unwrap_or(1));
        for i in 0..n {
            let mut sum = 0.0;
            for lane in &chunk.lanes {
                let x = lane.get(i).copied().unwrap_or(0.0);
                sum += x * x;
            }
            self.power += self.alpha * (sum * per_lane - self.power);
        }
        flush(&mut self.power);
        if self.gain_db == 0.0 && self.gain.is_settled() {
            return;
        }
        for lane in &mut chunk.lanes {
            for (x, g) in lane.iter_mut().zip(&gains).take(n) {
                *x *= g;
            }
        }
    }

    /// Clears the level and the gain.
    pub(crate) fn reset(&mut self) {
        self.power = 0.0;
        self.gain_db = 0.0;
        self.gain = Smoother::at([1.0]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(amp: f64) -> Chunk<2> {
        let mut c = Chunk::<2>::SILENT;
        c.len = CHUNK;
        for (i, x) in c.lanes[0].iter_mut().enumerate() {
            *x = amp * (f64::from(u16::try_from(i).unwrap()) * 0.3).sin();
        }
        c.lanes[1] = c.lanes[0];
        c
    }

    fn settle(lift: &mut Lift<2>, amp: f64, chunks: usize) -> f64 {
        let mut gain = 0.0;
        for _ in 0..chunks {
            let input = chunk(amp);
            let mut c = input;
            lift.run(&mut c);
            gain = c.lanes[0][64] / input.lanes[0][64];
        }
        20.0 * gain.abs().log10()
    }

    #[test]
    fn quiet_music_gets_the_whole_lift() {
        let mut lift = Lift::<2>::new(SampleRate::Hz48000, Decibels(6.0));
        let db = settle(&mut lift, 0.01, 2000);
        assert!((db - 6.0).abs() < 0.05, "lifted by {db:.2} dB");
    }

    #[test]
    fn loud_music_is_lifted_only_up_to_the_target() {
        let mut lift = Lift::<2>::new(SampleRate::Hz48000, Decibels(12.0));
        let db = settle(&mut lift, 0.5, 2000);
        assert!(db.abs() < 0.05, "a loud sine is left alone: {db:.2} dB");
        let mut lift = Lift::<2>::new(SampleRate::Hz48000, Decibels(12.0));
        let db = settle(&mut lift, 0.1, 2000);
        let level = 20.0 * (0.1_f64 / 2.0_f64.sqrt()).log10();
        let expected = LIFT_TARGET - level;
        assert!((db - expected).abs() < 0.1, "{db:.2} dB, not {expected:.2}");
    }

    #[test]
    fn noise_below_the_floor_is_not_raised() {
        let mut lift = Lift::<2>::new(SampleRate::Hz48000, Decibels(12.0));
        let db = settle(&mut lift, 0.0005, 2000);
        assert!(db.abs() < 1e-9, "hiss raised by {db:.2e} dB");
    }

    #[test]
    fn at_zero_not_one_sample_changes() {
        let mut lift = Lift::<2>::new(SampleRate::Hz48000, Decibels::ZERO);
        for _ in 0..100 {
            let input = chunk(0.3);
            let mut c = input;
            lift.run(&mut c);
            assert_eq!(c.lanes, input.lanes);
        }
    }

    #[test]
    fn the_gain_moves_smoothly_between_frames() {
        let mut lift = Lift::<2>::new(SampleRate::Hz48000, Decibels(12.0));
        settle(&mut lift, 0.003, 500);
        let mut worst = 0.0_f64;
        let mut last = None;
        for _ in 0..200 {
            let input = chunk(0.4);
            let mut c = input;
            lift.run(&mut c);
            for i in 0..CHUNK {
                if input.lanes[0][i].abs() > 0.05 {
                    let g: f64 = c.lanes[0][i] / input.lanes[0][i];
                    if let Some(prev) = last {
                        let prev: f64 = prev;
                        worst = worst.max(20.0 * (g / prev).abs().log10().abs());
                    }
                    last = Some(g);
                }
            }
        }
        assert!(worst < 0.2, "the gain stepped by {worst:.3} dB");
    }

    #[test]
    fn wanted_follows_the_level() {
        assert_eq!(wanted(12.0, -70.0), 0.0);
        assert_eq!(wanted(12.0, -40.0), 12.0);
        assert!((wanted(12.0, -20.0) - 6.0).abs() < 1e-12);
        assert_eq!(wanted(12.0, -10.0), 0.0);
        assert!((wanted(12.0, -58.0) - 6.0).abs() < 1e-12);
    }
}
