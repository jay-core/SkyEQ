//! The minimax graphic solver (card P1-6), ported from experiment E2b
//! (`research/experiments/e2b_minimax_adaptive_q.py`).
//!
//! For each of three fixed widths:
//! 1. **Start:** two least-squares passes on the band centres and midpoints
//!    (experiment E2), from every band at +17 dB.
//! 2. **Minimax:** 40 passes of reweighted least squares (Lawson) on 8 points
//!    per band. Each pass samples every band's shape at its current gain,
//!    solves the weighted fit, then raises the weight where the error is
//!    largest; this drives the fit towards the smallest worst-case error.
//!    The pass with the smallest worst-case error is kept.
//!
//! Then the width with the smallest worst-case error is kept. The widths are
//! independent, so each runs on its own thread (D29: about 10 ms for 31
//! bands instead of 37 ms one after another); the result does not depend on
//! which thread finishes first. Fixed counts, fixed widths and no randomness:
//! the same input gives the same gains, bit for bit, in a bounded time.

use skyeq_core::filter::{BandDesign, BandSpec, Coeffs, FilterKind, Matched, Probe};
use skyeq_core::units::{Decibels, Hertz, Normalize, Q, SampleRate, Unit};

use crate::layout::{Bands, Layout};
use crate::solver::{GraphicSolver, MinimaxAdaptive, Naive, Solution, finish};
use crate::target::{Evaluate, Target};

#[cfg(test)]
mod e2b;

/// Points per band in the minimax fit.
const PER_BAND: u32 = 8;

/// Reweighted passes per width.
const PASSES: u32 = 40;

/// Least-squares passes that find the starting gains.
const START_PASSES: u32 = 2;

/// The widths tried, as bell width relative to the band spacing: the bell's
/// Q is the spacing Q divided by the scale. The first three are E2b's; 1.6
/// was added in 0.3 (D29): it halves the error on smooth curves (all bands
/// +12 dB: 0.50 → 0.21 dB).
pub(crate) const SCALES: [f64; 4] = [0.8, 1.0, 1.3, 1.6];

/// Band gains are kept within ±30 dB.
const LIMIT_DB: f64 = 30.0;

/// The gain at which a band's shape is sampled when its own gain is too
/// small to divide by.
const PROTO_DB: f64 = 17.0;

/// A gain this close to 0 dB is sampled at [`PROTO_DB`] instead.
const FLAT_BELOW: f64 = 1e-3;

/// Added to each error before it scales its weight, so no weight becomes 0.
const WEIGHT_FLOOR: f64 = 1e-6;

/// Frequencies a fit is measured at: prepared for fast evaluation, with the
/// target's value at each.
pub(crate) struct Points {
    /// Each frequency, prepared.
    pub(crate) probes: Vec<Probe>,
    /// The target in dB at each frequency.
    pub(crate) target: Vec<f64>,
}

impl Points {
    /// The points at `freqs` (in Hz) that can be evaluated at `rate`.
    fn at(freqs: impl Iterator<Item = f64>, target: &Target, rate: SampleRate) -> Self {
        let (probes, target) = freqs
            .filter_map(|f| {
                let hz = Hertz::try_new(f).ok()?;
                Some((Probe::new(hz.normalize(rate).ok()?), target.db_at(hz)))
            })
            .unzip();
        Self { probes, target }
    }

    /// [`PER_BAND`] points per band, evenly spaced in log-frequency from the
    /// lowest to the highest centre.
    pub(crate) fn dense(centres: &[Hertz], target: &Target, rate: SampleRate) -> Self {
        let (Some(lo), Some(hi)) = (centres.first(), centres.last()) else {
            return Self::at(core::iter::empty(), target, rate);
        };
        let (lo, hi) = (libm::log(lo.get()), libm::log(hi.get()));
        let steps = PER_BAND * u32::try_from(centres.len().saturating_sub(1)).unwrap_or(0);
        let span = f64::from(steps.max(1));
        let freqs = (0..=steps).map(|k| {
            if k == steps {
                libm::exp(hi)
            } else {
                libm::exp(lo + (hi - lo) * f64::from(k) / span)
            }
        });
        Self::at(freqs, target, rate)
    }

    /// The band centres and the geometric midpoints between them (E2's
    /// points), in order.
    pub(crate) fn start(centres: &[Hertz], target: &Target, rate: SampleRate) -> Self {
        let mids = centres
            .windows(2)
            .filter_map(|w| match w {
                [a, b] => Some((a.get() * b.get()).sqrt()),
                _ => None,
            })
            .map(Some)
            .chain(core::iter::once(None));
        let freqs = centres
            .iter()
            .zip(mids)
            .flat_map(|(c, m)| core::iter::once(c.get()).chain(m));
        Self::at(freqs, target, rate)
    }

    /// Number of points.
    fn len(&self) -> usize {
        self.target.len()
    }
}

/// One width's fit: the bands, their width and the sample rate.
pub(crate) struct Fit<'a> {
    /// Band centres, lowest first.
    pub(crate) centres: &'a [Hertz],
    /// The width of every band.
    pub(crate) q: Q,
    /// The sample rate the bands are designed at.
    pub(crate) rate: SampleRate,
}

impl Fit<'_> {
    /// The bell at `centre` with gain `db` (held within the unit's range),
    /// or `None` if it cannot be designed at this rate (then it counts as
    /// flat).
    pub(crate) fn bell(&self, centre: Hertz, db: f64) -> Option<Coeffs> {
        let gain = Decibels::try_new(db.clamp(Decibels::MIN, Decibels::MAX)).ok()?;
        let spec = BandSpec {
            kind: FilterKind::Bell,
            freq: centre,
            gain,
            q: self.q,
        };
        Matched::design(&spec, self.rate).ok()
    }

    /// The interaction matrix at `gains`, column by column: column `n` is
    /// band `n`'s dB response at the points, designed at its gain and
    /// divided by it (or at [`PROTO_DB`] when the gain is near 0 dB).
    fn columns(&self, gains: &[f64], points: &Points) -> Vec<f64> {
        let mut cols = vec![0.0; gains.len() * points.len()];
        let bands = cols.chunks_exact_mut(points.len());
        for ((col, &g), &centre) in bands.zip(gains).zip(self.centres) {
            let at = if g.abs() > FLAT_BELOW {
                g.clamp(Decibels::MIN, Decibels::MAX)
            } else {
                PROTO_DB
            };
            if let Some(c) = self.bell(centre, at) {
                for (v, p) in col.iter_mut().zip(&points.probes) {
                    *v = c.magnitude_db_at(p) / at;
                }
            }
        }
        cols
    }

    /// The cascade's dB response at the points for `gains`, given the
    /// columns at those gains.
    fn cascade(&self, gains: &[f64], cols: &[f64], points: &Points) -> Vec<f64> {
        let mut out = vec![0.0; points.len()];
        let bands = cols.chunks_exact(points.len());
        for ((col, &g), &centre) in bands.zip(gains).zip(self.centres) {
            if g.abs() > FLAT_BELOW {
                for (o, v) in out.iter_mut().zip(col) {
                    *o += v * g;
                }
            } else if let Some(c) = self.bell(centre, g) {
                for (o, p) in out.iter_mut().zip(&points.probes) {
                    *o += c.magnitude_db_at(p);
                }
            }
        }
        out
    }

    /// Minimax gains for this width, and their worst error on `dense`.
    pub(crate) fn solve(&self, dense: &Points, start: &Points) -> (Vec<f64>, f64) {
        let mut gains = vec![PROTO_DB; self.centres.len()];
        let ones = vec![1.0; start.len()];
        for _ in 0..START_PASSES {
            let cols = self.columns(&gains, start);
            match weighted_fit(&cols, start.len(), &ones, &start.target) {
                Some(next) => gains = next,
                None => break,
            }
        }
        clip(&mut gains);
        let mut weights = vec![1.0; dense.len()];
        let mut cols = self.columns(&gains, dense);
        let mut best = (gains, f64::INFINITY);
        for _ in 0..PASSES {
            let Some(mut next) = weighted_fit(&cols, dense.len(), &weights, &dense.target) else {
                break;
            };
            clip(&mut next);
            cols = self.columns(&next, dense);
            let errors: Vec<f64> = self
                .cascade(&next, &cols, dense)
                .iter()
                .zip(&dense.target)
                .map(|(a, t)| (a - t).abs())
                .collect();
            let worst = worst(&errors);
            if worst < best.1 {
                best = (next, worst);
            }
            reweight(&mut weights, &errors);
        }
        best
    }
}

/// Holds every gain within ±[`LIMIT_DB`].
fn clip(gains: &mut [f64]) {
    for g in gains {
        *g = g.clamp(-LIMIT_DB, LIMIT_DB);
    }
}

/// The largest error; a NaN anywhere makes it infinite, so a broken pass is
/// never kept.
fn worst(errors: &[f64]) -> f64 {
    errors.iter().fold(
        0.0,
        |w: f64, &e| {
            if e.is_nan() { f64::INFINITY } else { w.max(e) }
        },
    )
}

/// Lawson's step: each weight grows with the square root of its error, then
/// the weights are scaled to a mean of 1.
fn reweight(weights: &mut [f64], errors: &[f64]) {
    for (w, e) in weights.iter_mut().zip(errors) {
        *w *= (e + WEIGHT_FLOOR).sqrt();
    }
    let count = f64::from(u32::try_from(weights.len()).unwrap_or(u32::MAX));
    let mean = weights.iter().sum::<f64>() / count;
    for w in weights {
        *w /= mean;
    }
}

/// `Σ aᵢ·bᵢ`.
fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Solves the weighted least-squares fit `min Σ w·(B·g − t)²` through the
/// normal equations `(BᵀWB)·g = BᵀW·t`, factored by Cholesky. `cols` holds B
/// column by column, `points` values each. `None` if the equations are
/// singular; the caller then keeps its best pass so far.
fn weighted_fit(cols: &[f64], points: usize, weights: &[f64], target: &[f64]) -> Option<Vec<f64>> {
    let bands = cols.len().checked_div(points)?;
    let mut normal = vec![0.0; bands * bands];
    let mut gains = vec![0.0; bands];
    let columns = || cols.chunks_exact(points);
    for ((row, ci), gain) in columns().enumerate().zip(gains.iter_mut()) {
        *gain = dot3(ci, weights, target);
        // The factorization reads only the lower triangle.
        let lower = normal.get_mut(row * bands..=row * bands + row)?;
        for (v, cj) in lower.iter_mut().zip(columns()) {
            *v = dot3(ci, cj, weights);
        }
    }
    cholesky(&mut normal, bands)?;
    substitute(&normal, bands, &mut gains)?;
    Some(gains)
}

/// `Σ aᵢ·bᵢ·cᵢ`.
fn dot3(a: &[f64], b: &[f64], c: &[f64]) -> f64 {
    a.iter().zip(b).zip(c).map(|((x, y), z)| x * y * z).sum()
}

/// Overwrites the lower triangle of `a` (`n`×`n`, row by row) with `L`,
/// where `A = L·Lᵀ`. `None` unless `A` is positive definite.
fn cholesky(a: &mut [f64], n: usize) -> Option<()> {
    for j in 0..n {
        let (_, rest) = a.split_at_mut_checked(j * n)?;
        let (row_j, below) = rest.split_at_mut_checked(n)?;
        let (lj, tail) = row_j.split_at_mut_checked(j)?;
        let diag = tail.first_mut()?;
        let d = *diag - dot(lj, lj);
        if d.is_nan() || d <= 0.0 {
            return None;
        }
        let d = d.sqrt();
        *diag = d;
        for row_i in below.chunks_exact_mut(n) {
            let (li, rest_i) = row_i.split_at_mut_checked(j)?;
            let v = rest_i.first_mut()?;
            *v = (*v - dot(li, lj)) / d;
        }
    }
    Some(())
}

/// Solves `L·Lᵀ·x = b` in place, `L` from [`cholesky`].
fn substitute(l: &[f64], n: usize, b: &mut [f64]) -> Option<()> {
    for (i, row) in l.chunks_exact(n).enumerate() {
        let (done, rest) = b.split_at_mut_checked(i)?;
        let bi = rest.first_mut()?;
        *bi = (*bi - dot(row.get(..i)?, done)) / row.get(i)?;
    }
    for i in (0..n).rev() {
        let (head, later) = b.split_at_mut_checked(i + 1)?;
        let rows = l.chunks_exact(n).skip(i + 1);
        let s: f64 = later
            .iter()
            .zip(rows)
            .map(|(x, row)| row.get(i).map_or(0.0, |v| v * x))
            .sum();
        let bi = head.last_mut()?;
        *bi = (*bi - s) / l.get(i * n + i)?;
    }
    Some(())
}

impl GraphicSolver for MinimaxAdaptive {
    const NAME: &'static str = "minimax";
    /// 4 widths × (2 starting passes + 40 reweighted passes).
    const ITERATIONS: u32 = 4 * (START_PASSES + PASSES);

    fn solve(&self, target: &Target, layout: &Layout, rate: SampleRate) -> Solution {
        let centres: Vec<Hertz> = (0..layout.count())
            .filter_map(|i| layout.band(i))
            .map(|b| b.center)
            .collect();
        let dense = Points::dense(&centres, target, rate);
        let start = Points::start(&centres, target, rate);
        let spacing = layout.spacing_q();
        let widths = SCALES.map(|scale| Q::try_new(spacing / scale).ok());
        let fits = std::thread::scope(|scope| {
            let (centres, dense, start) = (&centres, &dense, &start);
            let run = move |q| Fit { centres, q, rate }.solve(dense, start);
            // One thread per width; a width whose thread cannot start runs here.
            let jobs = widths.map(|q| {
                let q = q?;
                let spawned = std::thread::Builder::new()
                    .name("skyeq-solver".to_owned())
                    .spawn_scoped(scope, move || run(q));
                Some((q, spawned.map_err(|_| run(q))))
            });
            jobs.map(|job| {
                let (q, spawned) = job?;
                let (gains, worst) = match spawned {
                    Ok(handle) => handle.join().ok()?,
                    Err(done) => done,
                };
                Some((q, gains, worst))
            })
        });
        // In width order, so equal errors always keep the same width.
        let mut best: Option<(Q, Vec<f64>, f64)> = None;
        for (q, gains, worst) in fits.into_iter().flatten() {
            if best.as_ref().is_none_or(|b| worst < b.2) {
                best = Some((q, gains, worst));
            }
        }
        let Some((q, gains, _)) = best else {
            return Naive.solve(target, layout, rate);
        };
        let bands: Vec<BandSpec> = centres
            .iter()
            .zip(&gains)
            .map(|(&freq, &g)| BandSpec {
                kind: FilterKind::Bell,
                freq,
                gain: Decibels::try_new(g).unwrap_or(Decibels::ZERO),
                q,
            })
            .collect();
        finish(&bands, target, *layout, rate, Self::ITERATIONS)
    }
}
