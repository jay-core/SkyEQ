//! One second-order filter section (concept card P1-3).
//!
//! Two realizations of the same [`Coeffs`]: [`Svf`] runs in the product;
//! [`Tdf2`] stays in the test suite to cross-check it.

use crate::filter::Coeffs;
use crate::smooth::{Ramp, Smooth, Smoother};

/// Denormal protection (card P1-4b): once per chunk, every filter state and
/// level detector smaller than this is set to exactly 0. It is −3000 dB, far
/// below hearing and far above the denormal range (below 2.2e-308), so a
/// decaying value is cleared long before it can slow the CPU.
pub const FLUSH_BELOW: f64 = 1e-150;

/// Sets `x` to exactly 0 if it is smaller than [`FLUSH_BELOW`].
pub(crate) fn flush(x: &mut f64) {
    if x.abs() < FLUSH_BELOW {
        *x = 0.0;
    }
}

/// A filter section: coefficients in, one sample at a time.
///
/// Contract for every implementation: no allocation, no panic, fixed cost per
/// sample, all arithmetic in `f64`.
pub trait Section: Copy {
    /// A section set to [`UNITY`](crate::filter::UNITY) with cleared state.
    /// Arrays of sections are built from it.
    const UNITY: Self;

    /// Takes new coefficients at once, keeping the state (no click for small
    /// changes; large ones use a glide or a crossfade).
    fn set(&mut self, coeffs: &Coeffs);

    /// Filters one sample.
    fn tick(&mut self, x: f64) -> f64;

    /// Clears the state (used after a fault, and for silent halves).
    fn reset(&mut self);

    /// Sets state values below [`FLUSH_BELOW`] to exactly 0. Called once per
    /// chunk, never per sample.
    fn flush(&mut self);
}

/// A section that can glide between coefficient sets, per sample, and stay
/// stable throughout.
pub trait Glide: Section {
    /// Moves to `coeffs` with the given ramp.
    fn glide_to(&mut self, coeffs: &Coeffs, ramp: Ramp);

    /// True while a glide is in progress.
    fn is_gliding(&self) -> bool;
}

/// Simper's trapezoidal state-variable filter (the default).
///
/// Lowest error of every structure tested in E3 (−287 dB, against −225 dB for
/// TDF2). It glides its own parameters — `g`, `k` and the three output weights
/// `m0`, `m1`, `m2` — which stays stable when interpolated, unlike direct-form
/// coefficients: every point on the way is a valid SVF with `g, k > 0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Svf {
    /// First integrator state.
    pub(crate) ic1eq: f64,
    /// Second integrator state.
    pub(crate) ic2eq: f64,
    /// `[g, k, m0, m1, m2]`, gliding.
    pub(crate) native: Smoother<5>,
    /// `[a1, a2, a3]` derived from `g` and `k`; recomputed only while gliding.
    pub(crate) a: [f64; 3],
}

/// Transposed direct form II. Test reference only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tdf2 {
    /// Current coefficients (no glide).
    pub(crate) coeffs: Coeffs,
    /// First state.
    pub(crate) s1: f64,
    /// Second state.
    pub(crate) s2: f64,
}

/// The SVF's native parameters `[g, k, m0, m1, m2]` that realize exactly the
/// transfer function of `c`.
///
/// The SVF's denominator is the bilinear image of `s² + k·s + 1` with
/// `s = (1/g)·(1 − z⁻¹)/(1 + z⁻¹)`; its outputs are input (`m0`), band (`m1`)
/// and low (`m2`). Matching both sides gives, with `D± = 1 ± a1 + a2`:
/// `g = √(D+/D−)`, `k = 2(1 − a2)/(g·D−)`, `m0 = H(Nyquist)`,
/// `m2 = H(DC) − m0`, `m1 = 2[(b0 − b2) − m0(1 − a2)]/(g·D−)`.
/// Both `D±` are positive for every stable filter.
fn native(c: &Coeffs) -> [f64; 5] {
    let d_plus = 1.0 + c.a1 + c.a2;
    let d_minus = 1.0 - c.a1 + c.a2;
    let g = libm::sqrt(d_plus / d_minus);
    let k = 2.0 * (1.0 - c.a2) / (g * d_minus);
    let m0 = (c.b0 - c.b1 + c.b2) / d_minus;
    let m2 = (c.b0 + c.b1 + c.b2) / d_plus - m0;
    let m1 = 2.0 * ((c.b0 - c.b2) - m0 * (1.0 - c.a2)) / (g * d_minus);
    [g, k, m0, m1, m2]
}

/// `[a1, a2, a3]` of the SVF update from `g` and `k`.
fn update_gains(n: &[f64; 5]) -> [f64; 3] {
    let [g, k, ..] = *n;
    let a1 = 1.0 / (1.0 + g * (g + k));
    let a2 = g * a1;
    [a1, a2, g * a2]
}

impl Section for Svf {
    // Unity: g = 1, k = 2, m = [1, 0, 0]; a = 1/(1 + 1·3) = 0.25 for all three.
    const UNITY: Self = Self {
        ic1eq: 0.0,
        ic2eq: 0.0,
        native: Smoother::at([1.0, 2.0, 1.0, 0.0, 0.0]),
        a: [0.25, 0.25, 0.25],
    };

    fn set(&mut self, coeffs: &Coeffs) {
        self.glide_to(coeffs, Ramp::Jump);
    }

    fn tick(&mut self, x: f64) -> f64 {
        if !self.native.is_settled() {
            let n = self.native.advance();
            self.a = update_gains(&n);
        }
        let [a1, a2, a3] = self.a;
        let [_, _, m0, m1, m2] = self.native.value;
        let v3 = x - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = 2.0 * v1 - self.ic1eq;
        self.ic2eq = 2.0 * v2 - self.ic2eq;
        m0 * x + m1 * v1 + m2 * v2
    }

    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    fn flush(&mut self) {
        flush(&mut self.ic1eq);
        flush(&mut self.ic2eq);
    }
}

impl Glide for Svf {
    fn glide_to(&mut self, coeffs: &Coeffs, ramp: Ramp) {
        self.native.retarget(native(coeffs), ramp);
        if self.native.is_settled() {
            self.a = update_gains(&self.native.value);
        }
    }

    fn is_gliding(&self) -> bool {
        !self.native.is_settled()
    }
}

impl Section for Tdf2 {
    const UNITY: Self = Self {
        coeffs: crate::filter::UNITY,
        s1: 0.0,
        s2: 0.0,
    };

    fn set(&mut self, coeffs: &Coeffs) {
        self.coeffs = *coeffs;
    }

    fn tick(&mut self, x: f64) -> f64 {
        let Coeffs { b0, b1, b2, a1, a2 } = self.coeffs;
        let y = b0 * x + self.s1;
        self.s1 = b1 * x - a1 * y + self.s2;
        self.s2 = b2 * x - a2 * y;
        y
    }

    fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }

    fn flush(&mut self) {
        flush(&mut self.s1);
        flush(&mut self.s2);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::filter::{BandDesign, BandSpec, FilterKind, Matched};
    use crate::units::{Decibels, Hertz, Q, Rate, SampleRate, Unit};

    /// Deterministic test noise in −1 … 1 (64-bit LCG, no dependency).
    pub(crate) struct Lcg(pub(crate) u64);
    impl Lcg {
        pub(crate) fn next(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            #[expect(
                clippy::cast_precision_loss,
                reason = "test noise: 53 of 64 bits is plenty"
            )]
            let u = (self.0 >> 11) as f64 / (1_u64 << 53) as f64;
            2.0 * u - 1.0
        }
    }

    pub(crate) fn band(kind: FilterKind, hz: f64, db: f64, q: f64) -> BandSpec {
        BandSpec {
            kind,
            freq: Hertz::try_new(hz).unwrap(),
            gain: Decibels::try_new(db).unwrap(),
            q: Q::try_new(q).unwrap(),
        }
    }

    fn rel_error_db(a: &[f64], b: &[f64]) -> f64 {
        let err: f64 = a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum();
        let sig: f64 = b.iter().map(|y| y * y).sum();
        10.0 * libm::log10(err / sig)
    }

    #[test]
    fn e3_svf_and_tdf2_realize_the_same_filter_within_200_db() {
        // E3's stress case: a 25 Hz bell, +12 dB, Q 4.33 at 96 kHz — poles very
        // close to z = 1, where rounding hurts most.
        let rate = SampleRate::Hz96000;
        let c = Matched::design(&band(FilterKind::Bell, 25.0, 12.0, 4.33), rate).unwrap();
        let (mut svf, mut tdf2) = (Svf::UNITY, Tdf2::UNITY);
        svf.set(&c);
        tdf2.set(&c);
        let mut noise = Lcg(7);
        let (mut ys, mut yt) = (Vec::new(), Vec::new());
        for n in 0..48_000 {
            let t = f64::from(n) / rate.hz();
            let x = 0.25 * libm::sin(2.0 * core::f64::consts::PI * 30.0 * t)
                + 0.25 * libm::sin(2.0 * core::f64::consts::PI * 1000.0 * t)
                + 1e-3 * noise.next();
            ys.push(svf.tick(x));
            yt.push(tdf2.tick(x));
        }
        let e = rel_error_db(&ys, &yt);
        eprintln!("E3: SVF vs TDF2 = {e:.1} dB");
        assert!(e < -200.0, "SVF vs TDF2: {e:.1} dB (must be below −200 dB)");
    }

    #[test]
    fn svf_steady_state_matches_the_designed_response() {
        let rate = SampleRate::Hz48000;
        for (kind, f0, db, q, probe) in [
            (FilterKind::Bell, 1_000.0, 6.0, 1.4, 1_000.0),
            (FilterKind::LowShelf, 100.0, -9.0, 0.7, 30.0),
            (FilterKind::HighShelf, 8_000.0, 4.5, 0.7, 15_000.0),
            (FilterKind::HighPass, 80.0, 0.0, 0.707, 80.0),
        ] {
            let c = Matched::design(&band(kind, f0, db, q), rate).unwrap();
            let mut svf = Svf::UNITY;
            svf.set(&c);
            let omega = 2.0 * core::f64::consts::PI * probe / rate.hz();
            // Run 2 s, measure the last 1 s by correlation with sin and cos.
            let (mut in_phase, mut quadrature, mut ref_pow) = (0.0, 0.0, 0.0);
            for frame in 0..96_000 {
                let input = libm::sin(omega * f64::from(frame));
                let output = svf.tick(input);
                if frame >= 48_000 {
                    in_phase += output * input;
                    quadrature += output * libm::cos(omega * f64::from(frame));
                    ref_pow += input * input;
                }
            }
            let measured = 10.0
                * libm::log10(
                    (in_phase * in_phase + quadrature * quadrature) / (ref_pow * ref_pow),
                );
            let designed = 10.0 * libm::log10(c.mag2(omega));
            assert!(
                (measured - designed).abs() < 0.001,
                "{kind:?}: measured {measured:.4} dB, designed {designed:.4} dB"
            );
        }
    }

    #[test]
    fn unity_svf_is_bit_transparent() {
        let mut svf = Svf::UNITY;
        let mut noise = Lcg(3);
        for _ in 0..10_000 {
            let x = noise.next();
            assert_eq!(svf.tick(x).to_bits(), x.to_bits());
        }
    }

    #[test]
    fn glide_between_extreme_settings_stays_bounded_and_finite() {
        let rate = SampleRate::Hz48000;
        let cut = Matched::design(&band(FilterKind::Bell, 60.0, -30.0, 10.0), rate).unwrap();
        let boost = Matched::design(&band(FilterKind::Bell, 15_000.0, 30.0, 0.1), rate).unwrap();
        let mut svf = Svf::UNITY;
        svf.set(&cut);
        let mut noise = Lcg(11);
        let frames = rate.frames(crate::smooth::GLIDE);
        for round in 0..20 {
            let target = if round % 2 == 0 { &boost } else { &cut };
            svf.glide_to(target, Ramp::Glide(frames));
            for _ in 0..frames.0 {
                let y = svf.tick(0.5 * noise.next());
                // +30 dB at most, plus the transient of a moving filter.
                assert!(y.is_finite() && y.abs() < 1_000.0, "round {round}: {y}");
            }
            assert!(!svf.is_gliding());
        }
    }
}
