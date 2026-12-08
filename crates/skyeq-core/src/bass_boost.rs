//! Bass: a level-aware low shelf that stacks on the EQ (card R-15).

use crate::block::{CHUNK, Chunk};
use crate::filter::{BandDesign, BandSpec, Coeffs, FilterKind, Matched, UNITY};
use crate::section::{Glide, Section, Svf, flush};
use crate::smooth::Ramp;
use crate::units::{Decibels, Hertz, Q, Rate, SampleRate, Samples};

/// The most Bass there is: the slider's 10.
pub const BASS_MAX: Decibels = Decibels(10.0);

const TARGET: f64 = -10.0;
const FLOOR: f64 = -60.0;
const KNEE: f64 = 6.0;
const DETECT: f64 = 0.05;
const FALL: f64 = 0.05;
const RISE: f64 = 0.4;
const SHELF_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;
const SETTLED_DB: f64 = 1e-4;
const REDESIGN_DB: f64 = 1e-3;

/// What the engine asks of Bass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BassShelf {
    /// The shelf's corner.
    pub corner: Hertz,
    /// The slider, 0 to [`BASS_MAX`].
    pub gain: Decibels,
}

impl BassShelf {
    /// Bass off.
    pub const OFF: Self = Self {
        corner: Hertz(100.0),
        gain: Decibels(0.0),
    };
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BassBoost<const C: usize> {
    amount: f64,
    corner: f64,
    rate: SampleRate,
    detect: Svf,
    power: f64,
    alpha: f64,
    gain_db: f64,
    shelf_db: f64,
    shelves: [Svf; C],
}

fn weight(seconds: f64, frames: usize, hz: f64) -> f64 {
    let n = f64::from(u32::try_from(frames).unwrap_or(0));
    1.0 - libm::exp(-n / (seconds * hz))
}

fn wanted(amount: f64, level: f64) -> f64 {
    let fade = ((level - (FLOOR - KNEE)) / KNEE).clamp(0.0, 1.0);
    fade * (TARGET - level).clamp(0.0, amount)
}

fn design(kind: FilterKind, corner: f64, db: f64, rate: SampleRate) -> Coeffs {
    let spec = BandSpec {
        kind,
        freq: Hertz(corner),
        gain: Decibels(db),
        q: Q(SHELF_Q),
    };
    Matched::design(&spec, rate).unwrap_or(UNITY)
}

impl<const C: usize> BassBoost<C> {
    pub(crate) fn new(rate: SampleRate, shelf: BassShelf) -> Self {
        let mut bass = Self {
            amount: shelf.gain.0,
            corner: shelf.corner.0,
            rate,
            detect: Svf::UNITY,
            power: 0.0,
            alpha: weight(DETECT, 1, rate.hz()),
            gain_db: 0.0,
            shelf_db: 0.0,
            shelves: [Svf::UNITY; C],
        };
        bass.detect
            .set(&design(FilterKind::LowPass, bass.corner, 0.0, rate));
        bass
    }

    pub(crate) fn set(&mut self, next: BassShelf) {
        self.amount = next.gain.0;
        if (next.corner.0 - self.corner).abs() > f64::EPSILON {
            self.corner = next.corner.0;
            self.detect
                .set(&design(FilterKind::LowPass, self.corner, 0.0, self.rate));
            self.shelf_db = f64::NAN;
        }
    }

    fn idle(&self) -> bool {
        self.amount <= 0.0
            && self.gain_db == 0.0
            && self.shelf_db == 0.0
            && self.shelves.iter().all(|s| !s.is_gliding())
    }

    pub(crate) fn run(&mut self, chunk: &mut Chunk<C>) {
        if self.idle() {
            for shelf in &mut self.shelves {
                shelf.reset();
            }
            self.power = 0.0;
            return;
        }
        let n = chunk.len.min(CHUNK);
        let level = 10.0 * libm::log10(self.power.max(1e-20));
        let want = wanted(self.amount, level);
        let tau = if want < self.gain_db { FALL } else { RISE };
        self.gain_db += weight(tau, n, self.rate.hz()) * (want - self.gain_db);
        if self.amount <= 0.0 && self.gain_db.abs() < SETTLED_DB {
            self.gain_db = 0.0;
        }
        let moved = (self.gain_db - self.shelf_db).abs();
        if moved.is_nan() || moved > REDESIGN_DB || (self.gain_db == 0.0 && moved > 0.0) {
            let coeffs = if self.gain_db == 0.0 {
                UNITY
            } else {
                design(FilterKind::LowShelf, self.corner, self.gain_db, self.rate)
            };
            let frames = Samples(u32::try_from(n).unwrap_or(0));
            for shelf in &mut self.shelves {
                shelf.glide_to(&coeffs, Ramp::Glide(frames));
            }
            self.shelf_db = self.gain_db;
        }
        let per_lane = 1.0 / f64::from(u32::try_from(C.max(1)).unwrap_or(1));
        for i in 0..n {
            let sum: f64 = chunk
                .lanes
                .iter()
                .map(|l| l.get(i).copied().unwrap_or(0.0))
                .sum();
            let low = self.detect.tick(sum * per_lane);
            self.power += self.alpha * (low * low - self.power);
        }
        flush(&mut self.power);
        self.detect.flush();
        for (lane, shelf) in chunk.lanes.iter_mut().zip(&mut self.shelves) {
            for x in lane.iter_mut().take(n) {
                *x = shelf.tick(*x);
            }
            shelf.flush();
        }
    }

    pub(crate) fn reset(&mut self) {
        self.power = 0.0;
        self.gain_db = 0.0;
        self.shelf_db = 0.0;
        self.detect.reset();
        self.shelves = [Svf::UNITY; C];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: SampleRate = SampleRate::Hz48000;

    fn tone(hz: f64, amp: f64, at: &mut u32) -> Chunk<2> {
        let mut c = Chunk::<2>::SILENT;
        c.len = CHUNK;
        for x in &mut c.lanes[0] {
            let t = f64::from(*at) / RATE.hz();
            *x = amp * libm::sin(2.0 * core::f64::consts::PI * hz * t);
            *at += 1;
        }
        c.lanes[1] = c.lanes[0];
        c
    }

    fn rms(c: &Chunk<2>) -> f64 {
        let sum: f64 = c.lanes[0].iter().map(|x| x * x).sum();
        libm::sqrt(sum / f64::from(u32::try_from(CHUNK).unwrap()))
    }

    fn gain_db(bass: &mut BassBoost<2>, hz: f64, amp: f64) -> f64 {
        let mut at = 0;
        let (mut inp, mut out) = (0.0, 0.0);
        for k in 0..3000 {
            let input = tone(hz, amp, &mut at);
            let mut c = input;
            bass.run(&mut c);
            if k >= 2500 {
                inp += rms(&input);
                out += rms(&c);
            }
        }
        20.0 * libm::log10(out / inp)
    }

    fn shelf(db: f64) -> BassShelf {
        BassShelf {
            corner: Hertz(100.0),
            gain: Decibels(db),
        }
    }

    #[test]
    fn quiet_bass_gets_the_whole_boost() {
        let db = gain_db(&mut BassBoost::<2>::new(RATE, shelf(8.0)), 40.0, 0.03);
        assert!((db - 8.0).abs() < 0.3, "boosted by {db:.2} dB");
    }

    #[test]
    fn loud_bass_is_boosted_only_up_to_the_target() {
        let db = gain_db(&mut BassBoost::<2>::new(RATE, shelf(10.0)), 40.0, 0.5);
        assert!(db.abs() < 0.3, "loud bass boosted by {db:.2} dB");
    }

    #[test]
    fn the_treble_is_left_alone() {
        let db = gain_db(&mut BassBoost::<2>::new(RATE, shelf(10.0)), 4000.0, 0.03);
        assert!(db.abs() < 0.05, "treble moved by {db:.3} dB");
    }

    #[test]
    fn rumble_below_the_floor_is_not_raised() {
        let db = gain_db(&mut BassBoost::<2>::new(RATE, shelf(10.0)), 40.0, 0.0002);
        assert!(db.abs() < 0.05, "rumble raised by {db:.3} dB");
    }

    #[test]
    fn at_zero_not_one_sample_changes() {
        let mut bass = BassBoost::<2>::new(RATE, BassShelf::OFF);
        let mut at = 0;
        for _ in 0..100 {
            let input = tone(60.0, 0.3, &mut at);
            let mut c = input;
            bass.run(&mut c);
            assert_eq!(c.lanes, input.lanes);
        }
    }

    #[test]
    fn back_to_zero_is_the_identity_again() {
        let mut bass = BassBoost::<2>::new(RATE, shelf(10.0));
        gain_db(&mut bass, 40.0, 0.03);
        bass.set(BassShelf::OFF);
        let mut at = 0;
        for _ in 0..2000 {
            let mut c = tone(60.0, 0.03, &mut at);
            bass.run(&mut c);
        }
        let input = tone(60.0, 0.03, &mut at);
        let mut c = input;
        bass.run(&mut c);
        assert_eq!(c.lanes, input.lanes);
    }

    #[test]
    fn wanted_follows_the_level() {
        assert_eq!(wanted(10.0, -70.0), 0.0);
        assert_eq!(wanted(10.0, -30.0), 10.0);
        assert!((wanted(10.0, -15.0) - 5.0).abs() < 1e-12);
        assert_eq!(wanted(10.0, -5.0), 0.0);
    }
}
