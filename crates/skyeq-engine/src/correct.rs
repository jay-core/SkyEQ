//! A device's correction from its measurement (concept card R-8, research
//! C10).
//!
//! The measurement is levelled so that its mean from 200 Hz to 2 kHz matches
//! the target's, then subtracted from the target. The difference is held
//! within the device's limits (boost at most its maximum boost, cut at most
//! 12 dB) and faded out below its floor and above 16 kHz, over a third of an
//! octave, so it never chases what the speaker cannot play.
//!
//! It becomes a few bells, not points, so the correction works in every
//! editor, Parametric included. A greedy pass places each bell at the largest
//! remaining difference, as wide as that difference is; a pattern search then
//! moves every bell's frequency, gain and Q while the error falls, and a
//! last check scales the gains back if the bells together pass a limit.

use skyeq_core::filter::{Analog, BandSpec, FilterKind, Prototype};
use skyeq_core::units::{Decibels, Hertz, Q, Unit};

use crate::device::{DeviceProfile, SPARED_BOOST};
use crate::preset::Curve;
use crate::target::Evaluate;

#[cfg(test)]
mod tests;

/// The most bells a correction uses.
pub const MAX_BELLS: usize = 8;
/// The deepest cut.
pub const MAX_CUT_DB: f64 = 12.0;
/// The levelling band, Hz.
const LEVEL_BAND: (f64, f64) = (200.0, 2_000.0);
/// The lowest corrected frequency when the floor is not known.
const LOWEST_HZ: f64 = 40.0;
/// The highest corrected frequency.
const HIGHEST_HZ: f64 = 16_000.0;
/// The fade at each end, in octaves.
const FADE_OCTAVES: f64 = 1.0 / 3.0;
/// Grid points per octave for the fit.
const PER_OCTAVE: f64 = 24.0;
/// The last grid index: ten octaves, more than 40 Hz to 16 kHz with its fades.
const GRID_MAX: u32 = 240;
/// A difference smaller than this needs no bell.
const ENOUGH_DB: f64 = 0.3;
/// The narrowest and widest bell.
const Q_RANGE: (f64, f64) = (0.4, 6.0);
/// The pattern search's first steps: frequency (octaves), gain (dB), Q (ratio).
const FIRST_STEPS: (f64, f64, f64) = (1.0 / 6.0, 1.0, 1.5);
/// The pattern search stops when its gain step is below this, dB.
const LAST_STEP_DB: f64 = 0.01;
/// The most sweeps of the pattern search.
const SWEEPS: usize = 400;
/// How much a dB past a limit costs against a dB of error.
const PAST_LIMIT: f64 = 100.0;

/// Why a correction could not be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CorrectError {
    /// Fewer than two measured points, or none in the levelling band.
    TooFew,
    /// A measured frequency is not positive, or a value is not finite.
    NotFinite,
}

impl core::fmt::Display for CorrectError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::TooFew => "too little was measured",
            Self::NotFinite => "the measurement holds invalid numbers",
        })
    }
}

/// What a correction may do on one device.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// The most boost, dB.
    pub max_boost: f64,
    /// The lowest corrected frequency, Hz.
    pub low: f64,
    /// The highest corrected frequency, Hz.
    pub high: f64,
}

impl Limits {
    /// The limits for `device`: at most [`SPARED_BOOST`] of boost, which a
    /// correction rarely needs more than, and its floor to 16 kHz.
    /// The floor is the measured one, else its class's typical floor, else
    /// 40 Hz.
    #[must_use]
    pub fn of(device: &DeviceProfile) -> Self {
        let floor = device
            .floor
            .map(Unit::get)
            .or_else(|| device.class.typical_floor());
        Self {
            max_boost: device.max_boost.get().min(SPARED_BOOST.get()),
            low: floor.map_or(LOWEST_HZ, |f| f.max(LOWEST_HZ)),
            high: HIGHEST_HZ,
        }
    }

    /// `db` within the limits.
    fn hold(&self, db: f64) -> f64 {
        db.clamp(-MAX_CUT_DB, self.max_boost)
    }

    /// How far `db` is past a limit.
    fn past(&self, db: f64) -> f64 {
        (db - self.max_boost).max(0.0) + (-MAX_CUT_DB - db).max(0.0)
    }
}

/// `measured` (Hz, dB; increasing frequencies) read at `hz`, linear in
/// log-frequency, held flat beyond its ends.
fn read(measured: &[(f64, f64)], hz: f64) -> f64 {
    let after = measured.partition_point(|&(f, _)| f < hz);
    match (measured.get(after.wrapping_sub(1)), measured.get(after)) {
        (Some(&(f0, d0)), Some(&(f1, d1))) => {
            let t = libm::log(hz / f0) / libm::log(f1 / f0);
            d0 + t * (d1 - d0)
        }
        (Some(&(_, d)), None) | (None, Some(&(_, d))) => d,
        (None, None) => 0.0,
    }
}

/// The fade at the ends of the corrected band: 1 inside, 0 beyond.
fn fade(limits: &Limits, hz: f64) -> f64 {
    let inside = libm::log2(hz / limits.low).min(libm::log2(limits.high / hz));
    let x = (inside / FADE_OCTAVES).clamp(0.0, 1.0);
    0.5 - 0.5 * libm::cos(core::f64::consts::PI * x)
}

/// The Q of a bell whose half-gain points are `octaves` apart.
fn q_of(octaves: f64) -> f64 {
    let x = libm::sinh(core::f64::consts::LN_2 / 2.0 * octaves.max(0.1));
    1.0 / (2.0 * x)
}

/// The run around `peak` where `rest` keeps its sign and at least half its
/// value at `peak`, in octaves.
fn width(rest: &[f64], peak: usize) -> f64 {
    let Some(&top) = rest.get(peak) else {
        return 1.0;
    };
    let holds = |i: usize| {
        rest.get(i)
            .is_some_and(|v| v * top > 0.0 && v.abs() >= 0.5 * top.abs())
    };
    let mut lo = peak;
    while lo > 0 && holds(lo - 1) {
        lo -= 1;
    }
    let mut hi = peak;
    while holds(hi + 1) {
        hi += 1;
    }
    f64::from(u32::try_from(hi - lo + 1).unwrap_or(u32::MAX)) / PER_OCTAVE
}

/// The frequency grid of the fit and what the bells must make on it.
struct Goal<'a> {
    grid: Vec<f64>,
    want: Vec<f64>,
    limits: &'a Limits,
}

/// One bell while it is fitted: ln of its frequency, its gain, ln of its Q.
#[derive(Clone, Copy, Debug)]
struct Knobs {
    ln_hz: f64,
    gain: f64,
    ln_q: f64,
}

impl Knobs {
    /// The bell, or `None` if a value is out of range.
    fn band(&self) -> Option<BandSpec> {
        Some(BandSpec {
            kind: FilterKind::Bell,
            freq: Hertz::try_new(libm::exp(self.ln_hz)).ok()?,
            gain: Decibels::try_new(self.gain).ok()?,
            q: Q::try_new(libm::exp(self.ln_q)).ok()?,
        })
    }

    /// These knobs with knob `which` (0 frequency, 1 gain, 2 Q) moved `by`,
    /// held within the grid and the limits.
    fn moved(self, which: usize, by: f64, goal: &Goal<'_>) -> Self {
        let low = libm::log(goal.grid.first().map_or(LOWEST_HZ, |hz| *hz));
        let high = libm::log(goal.grid.last().map_or(HIGHEST_HZ, |hz| *hz));
        let mut k = self;
        match which {
            0 => k.ln_hz = (k.ln_hz + by).clamp(low, high),
            1 => k.gain = goal.limits.hold(k.gain + by),
            _ => k.ln_q = (k.ln_q + by).clamp(libm::log(Q_RANGE.0), libm::log(Q_RANGE.1)),
        }
        k
    }

    /// This bell's dB at every grid point.
    fn column(&self, goal: &Goal<'_>) -> Vec<f64> {
        let band = self.band();
        goal.grid
            .iter()
            .map(|&hz| match (&band, Hertz::try_new(hz)) {
                (Some(b), Ok(h)) => Analog::magnitude_db(b, h),
                _ => 0.0,
            })
            .collect()
    }
}

/// The squared error of `total` against the goal, with what is past a limit
/// costing [`PAST_LIMIT`] times more.
fn cost(goal: &Goal<'_>, total: &[f64]) -> f64 {
    goal.want
        .iter()
        .zip(total)
        .map(|(w, t)| (w - t).powi(2) + PAST_LIMIT * goal.limits.past(*t).powi(2))
        .sum()
}

/// The correction that brings `measured` to `target` on a device with
/// `limits`, as at most [`MAX_BELLS`] bells.
///
/// # Errors
/// [`CorrectError::TooFew`] with fewer than two points or none from 200 Hz to
/// 2 kHz; [`CorrectError::NotFinite`] for a frequency that is not positive or
/// a value that is not finite.
pub fn correction(
    measured: &[(f64, f64)],
    target: &Curve,
    limits: &Limits,
) -> Result<Curve, CorrectError> {
    if measured.len() < 2 {
        return Err(CorrectError::TooFew);
    }
    if measured
        .iter()
        .any(|(f, d)| !f.is_finite() || !d.is_finite() || *f <= 0.0)
    {
        return Err(CorrectError::NotFinite);
    }
    let at = |hz: f64| Hertz::try_new(hz).map_or(0.0, |h| target.db_at(h));
    let level: Vec<f64> = measured
        .iter()
        .filter(|(f, _)| (LEVEL_BAND.0..=LEVEL_BAND.1).contains(f))
        .map(|&(f, d)| d - at(f))
        .collect();
    if level.is_empty() {
        return Err(CorrectError::TooFew);
    }
    let offset = level.iter().sum::<f64>() / f64::from(u32::try_from(level.len()).unwrap_or(1));
    let lowest = limits.low * libm::pow(2.0, -FADE_OCTAVES);
    let highest = limits.high * libm::pow(2.0, FADE_OCTAVES);
    let grid: Vec<f64> = (0..=GRID_MAX)
        .map(|k| lowest * libm::pow(2.0, f64::from(k) / PER_OCTAVE))
        .take_while(|&hz| hz <= highest)
        .collect();
    let want = grid
        .iter()
        .map(|&hz| fade(limits, hz) * limits.hold(at(hz) - (read(measured, hz) - offset)))
        .collect();
    let goal = Goal { grid, want, limits };
    let mut knobs = place(&goal);
    polish(&goal, &mut knobs);
    Ok(Curve::Parametric(within(&goal, &knobs)))
}

/// The greedy pass: each bell at the largest difference left, as wide as it.
fn place(goal: &Goal<'_>) -> Vec<Knobs> {
    let mut knobs: Vec<Knobs> = Vec::new();
    let mut rest = goal.want.clone();
    while knobs.len() < MAX_BELLS {
        let Some((peak, &top)) = rest
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        else {
            break;
        };
        let Some(&hz) = goal.grid.get(peak) else {
            break;
        };
        if top.abs() < ENOUGH_DB {
            break;
        }
        let k = Knobs {
            ln_hz: libm::log(hz),
            gain: goal.limits.hold(top),
            ln_q: libm::log(q_of(width(&rest, peak)).clamp(Q_RANGE.0, Q_RANGE.1)),
        };
        for (r, c) in rest.iter_mut().zip(k.column(goal)) {
            *r -= c;
        }
        knobs.push(k);
    }
    knobs
}

/// The pattern search: every knob of every bell moves by its step while the
/// cost falls; when no move helps, the steps halve.
fn polish(goal: &Goal<'_>, knobs: &mut [Knobs]) {
    let mut columns: Vec<Vec<f64>> = knobs.iter().map(|k| k.column(goal)).collect();
    let mut total = vec![0.0; goal.grid.len()];
    for column in &columns {
        for (t, c) in total.iter_mut().zip(column) {
            *t += c;
        }
    }
    let mut best = cost(goal, &total);
    let (hz, db, q) = FIRST_STEPS;
    let mut steps = [hz * core::f64::consts::LN_2, db, libm::log(q)];
    for _ in 0..SWEEPS {
        let mut better = false;
        for (k, column) in knobs.iter_mut().zip(columns.iter_mut()) {
            for (which, step) in steps.iter().enumerate() {
                for by in [*step, -*step] {
                    let moved = k.moved(which, by, goal);
                    let new = moved.column(goal);
                    let trial: Vec<f64> = total
                        .iter()
                        .zip(column.iter())
                        .zip(&new)
                        .map(|((t, old), n)| t - old + n)
                        .collect();
                    let c = cost(goal, &trial);
                    if c < best {
                        best = c;
                        total = trial;
                        *k = moved;
                        *column = new;
                        better = true;
                        break;
                    }
                }
            }
        }
        if !better {
            for s in &mut steps {
                *s /= 2.0;
            }
            if steps[1] < LAST_STEP_DB {
                break;
            }
        }
    }
}

/// The bells, gains scaled back until together they stay within the limits
/// at every grid point and every bell's centre; bells too small to matter
/// are dropped.
fn within(goal: &Goal<'_>, knobs: &[Knobs]) -> Vec<BandSpec> {
    let mut bands: Vec<BandSpec> = knobs
        .iter()
        .filter(|k| k.gain.abs() >= ENOUGH_DB / 2.0)
        .filter_map(Knobs::band)
        .collect();
    let probes: Vec<Hertz> = goal
        .grid
        .iter()
        .filter_map(|&hz| Hertz::try_new(hz).ok())
        .chain(bands.iter().map(|b| b.freq))
        .collect();
    for _ in 0..100 {
        let worst = probes
            .iter()
            .map(|&h| {
                goal.limits
                    .past(bands.iter().map(|b| Analog::magnitude_db(b, h)).sum())
            })
            .fold(0.0, f64::max);
        if worst <= 0.0 {
            break;
        }
        for b in &mut bands {
            if let Ok(g) = Decibels::try_new(b.gain.get() * 0.98) {
                b.gain = g;
            }
        }
    }
    bands
}
