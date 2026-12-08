//! Graphic solvers (concept card P1-6).
//!
//! Neighbouring bands overlap, so setting each band to its slider's value
//! misses the curve (E2: 8.95 dB off with all bands at +12 dB). A solver finds
//! the band gains that land the **achieved** response on the target, then
//! reports how close it got, so what you set is what you get, and the screen
//! says so.
//!
//! Every solver runs a fixed number of iterations over fixed candidate
//! widths, with no randomness: the same input gives the same output, in a
//! bounded time. One harness runs all of them on the E2 cases; the product
//! uses the one with the lowest measured worst-case error.

use skyeq_core::filter::{BandDesign, BandSpec, FilterKind, Matched, Response};
use skyeq_core::units::{Decibels, Hertz, Normalize, Q, SampleRate, Unit};

use crate::layout::{Bands, Layout};
use crate::target::{Evaluate, Target};

/// Points of the fixed grid on which the achieved response is computed and
/// accuracy is measured: 1/24 octave from 20 Hz to 20 kHz.
pub const GRID_POINTS: usize = 241;

/// A solver's answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Solution {
    /// Gain per band, lowest band first (12 or 31 values).
    pub gains: Vec<Decibels>,
    /// Width per band.
    pub widths: Vec<Q>,
    /// Achieved response in dB on the fixed grid.
    pub achieved: [f64; GRID_POINTS],
    /// Largest difference between achieved and target on the grid. Shown on
    /// screen as the curve's accuracy.
    pub max_error: Decibels,
    /// Iterations run (always the solver's fixed count).
    pub iterations: u32,
}

/// A graphic solver.
pub trait GraphicSolver {
    /// Name used in reports and the comparison harness.
    const NAME: &'static str;

    /// The fixed number of iterations.
    const ITERATIONS: u32;

    /// Finds band gains and widths for `target` on `layout` at `rate`.
    /// Gains are kept within ±30 dB; the error then says how close they got.
    fn solve(&self, target: &Target, layout: &Layout, rate: SampleRate) -> Solution;
}

/// SkyEQ's solver: minimax error with adaptive widths (E2b: 0.50 dB with all
/// bands at +12 dB; 0.66–1.55 dB on random ±12 dB curves; 31 bands, 48 kHz).
#[derive(Clone, Copy, Debug, Default)]
pub struct MinimaxAdaptive;

/// The published design of Rämö, Liski and Välimäki (2020), 0.81 dB worst-case
/// error as cited in card P1-6. A comparison only; built in P9 (card R-2).
#[derive(Clone, Copy, Debug, Default)]
pub struct Ramo2020;

/// Slider value = band gain, as most EQs do. The baseline every result is
/// compared with.
#[derive(Clone, Copy, Debug, Default)]
pub struct Naive;

/// Frequency of grid point `index` (0 … 240): 20 Hz × 1000^(index/240), so
/// the grid runs exactly from 20 Hz to 20 kHz.
#[must_use]
pub fn grid_freq(index: usize) -> f64 {
    let i = f64::from(u32::try_from(index).unwrap_or(0));
    20.0 * libm::pow(1000.0, i / 240.0)
}

/// Grid point `index` as a frequency (`None` only if out of `Hertz` range,
/// which no index of the grid is).
pub(crate) fn grid_hz(index: usize) -> Option<Hertz> {
    Hertz::try_new(grid_freq(index)).ok()
}

/// The response in dB, on the grid, of `bands` designed at `rate` with the
/// matched design. A band that cannot be designed at `rate` counts as flat.
#[must_use]
pub fn response(bands: &[BandSpec], rate: SampleRate) -> [f64; GRID_POINTS] {
    let coeffs: Vec<_> = bands
        .iter()
        .filter_map(|b| Matched::design(b, rate).ok())
        .collect();
    let mut out = [0.0; GRID_POINTS];
    for (i, db) in out.iter_mut().enumerate() {
        if let Some(at) = grid_hz(i).and_then(|f| f.normalize(rate).ok()) {
            *db = coeffs.iter().map(|c| c.magnitude_db(at)).sum();
        }
    }
    out
}

/// The largest |achieved − target| on the grid points between the layout's
/// lowest and highest band centre: the range where the sliders define the
/// curve. Outside it (only the 12-band layout has much: 20–27 Hz and
/// 15–20 kHz) the panel still draws the achieved curve.
fn max_error(achieved: &[f64; GRID_POINTS], target: &Target, layout: Layout) -> f64 {
    let centre = |i| layout.band(i).map(|b| b.center.get());
    let (lo, hi) = (
        centre(0).unwrap_or(0.0),
        centre(layout.count().saturating_sub(1)).unwrap_or(f64::INFINITY),
    );
    achieved
        .iter()
        .enumerate()
        .filter(|&(i, _)| (lo..=hi).contains(&grid_freq(i)))
        .filter_map(|(i, a)| Some((a - target.db_at(grid_hz(i)?)).abs()))
        .fold(0.0, f64::max)
}

/// A solver's answer for `bands`: their response on the grid and its
/// accuracy against `target`.
pub(crate) fn finish(
    bands: &[BandSpec],
    target: &Target,
    layout: Layout,
    rate: SampleRate,
    iterations: u32,
) -> Solution {
    let achieved = response(bands, rate);
    let error = max_error(&achieved, target, layout).min(Decibels::MAX);
    Solution {
        gains: bands.iter().map(|b| b.gain).collect(),
        widths: bands.iter().map(|b| b.q).collect(),
        achieved,
        max_error: Decibels::try_new(error).unwrap_or(Decibels::ZERO),
        iterations,
    }
}

impl GraphicSolver for Naive {
    const NAME: &'static str = "naive";
    const ITERATIONS: u32 = 0;

    fn solve(&self, target: &Target, layout: &Layout, rate: SampleRate) -> Solution {
        let q = Q::try_new(layout.spacing_q()).unwrap_or(Q::BUTTERWORTH);
        let bands: Vec<BandSpec> = (0..layout.count())
            .filter_map(|i| layout.band(i))
            .map(|b| BandSpec {
                kind: FilterKind::Bell,
                freq: b.center,
                gain: Decibels::try_new(target.db_at(b.center).clamp(-30.0, 30.0))
                    .unwrap_or(Decibels::ZERO),
                q,
            })
            .collect();
        finish(&bands, target, *layout, rate, Self::ITERATIONS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::target::{Point, Shape};

    #[test]
    fn grid_runs_from_20_hz_to_20_khz() {
        assert!((grid_freq(0) - 20.0).abs() < 1e-12);
        assert!((grid_freq(GRID_POINTS - 1) - 20_000.0).abs() < 1e-6);
    }

    #[test]
    fn naive_reproduces_e2_overlap_error() {
        // Every band at +12 dB: neighbouring bells add up, as E2 measured.
        let target = Target::try_new(vec![Point {
            freq: Hertz::ONE_KHZ,
            gain: Decibels::try_new(12.0).unwrap(),
        }])
        .unwrap();
        let s = Naive.solve(&target, &Layout::Bands31, SampleRate::Hz48000);
        assert_eq!(s.gains.len(), 31);
        let err = s.max_error.get();
        assert!(err > 5.0, "naive overlap error {err:.2} dB");
        let flat = Naive.solve(&Target::flat(), &Layout::Bands12, SampleRate::Hz48000);
        assert!(flat.max_error.get() < 1e-6 && flat.achieved.iter().all(|a| a.abs() < 1e-6));
    }
}
