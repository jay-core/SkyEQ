//! Filter kinds, band specs and coefficient design (concept card P1-3).
//!
//! Design runs **off the audio thread**, when a [`ParamSnapshot`] is sealed:
//! the audio thread receives finished coefficients and never calls a
//! trigonometric function.
//!
//! Every shape starts from one analog prototype ([`Analog`], the "true"
//! curve). Two digital designs approximate it:
//!
//! - [`Matched`] (default): the poles are the analog poles mapped exactly
//!   (`z = e^{sT}`); the zeros are solved so the magnitude equals the analog
//!   magnitude at DC, at the band's frequency and at Nyquist (after Vicanek,
//!   *Matched Second Order Digital Filters*, 2016). No cramping near Nyquist.
//! - [`Bilinear`] (test reference): the RBJ cookbook, i.e. the bilinear
//!   transform pre-warped at the band's frequency.
//!
//! [`ParamSnapshot`]: crate::params::ParamSnapshot

use core::f64::consts::PI;

use crate::units::{Decibels, Hertz, Normalize, Normalized, Q, SampleRate, Unit, UnitError};

/// The six filter shapes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FilterKind {
    /// Peaking bell: boost or cut around the frequency.
    Bell,
    /// Shelf below the frequency.
    LowShelf,
    /// Shelf above the frequency.
    HighShelf,
    /// 12 dB/octave high-pass (gain ignored).
    HighPass,
    /// 12 dB/octave low-pass (gain ignored).
    LowPass,
    /// Narrow cut to silence at the frequency (gain ignored).
    Notch,
}

impl FilterKind {
    /// Every shape, in the order the editors list them.
    pub const ALL: [Self; 6] = [
        Self::Bell,
        Self::LowShelf,
        Self::HighShelf,
        Self::HighPass,
        Self::LowPass,
        Self::Notch,
    ];
}

/// One filter, fully specified in valid units. The fields are public: every
/// value is already valid by its type; the frequency is checked against
/// Nyquist when the band is designed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandSpec {
    /// Shape.
    pub kind: FilterKind,
    /// Centre or corner frequency.
    pub freq: Hertz,
    /// Gain at the centre (Bell) or of the shelf. Ignored by pass and notch.
    pub gain: Decibels,
    /// Width.
    pub q: Q,
}

impl BandSpec {
    /// A band from plain numbers: its frequency in hertz, its gain in
    /// decibels and its Q.
    ///
    /// # Errors
    /// [`UnitError`] if a number is outside its unit's range.
    pub fn try_new(kind: FilterKind, hz: f64, db: f64, q: f64) -> Result<Self, UnitError> {
        Ok(Self {
            kind,
            freq: Hertz::try_new(hz)?,
            gain: Decibels::try_new(db)?,
            q: Q::try_new(q)?,
        })
    }
}

/// Normalized second-order coefficients (a0 = 1):
/// `H(z) = (b0 + b1·z⁻¹ + b2·z⁻²) / (1 + a1·z⁻¹ + a2·z⁻²)`.
///
/// The fields are `pub(crate)`: a `Coeffs` only comes out of a [`BandDesign`],
/// so it is stable by construction, and no other crate can hand the audio
/// thread an unstable filter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coeffs {
    pub(crate) b0: f64,
    pub(crate) b1: f64,
    pub(crate) b2: f64,
    pub(crate) a1: f64,
    pub(crate) a2: f64,
}

/// The filter that does nothing: output equals input. Unused sections hold it.
pub const UNITY: Coeffs = Coeffs {
    b0: 1.0,
    b1: 0.0,
    b2: 0.0,
    a1: 0.0,
    a2: 0.0,
};

/// A design method: band spec + sample rate → coefficients. Closed form,
/// deterministic, no iteration.
pub trait BandDesign {
    /// Short name used in reports and tests: `"matched"`, `"bilinear"`.
    const NAME: &'static str;

    /// Designs one band.
    ///
    /// # Errors
    /// [`UnitError::AboveNyquist`] if the frequency is too close to Nyquist for
    /// `rate`.
    fn design(spec: &BandSpec, rate: SampleRate) -> Result<Coeffs, UnitError>;
}

/// Vicanek's matched second-order design (the default). Matches the analog
/// prototype's magnitude at DC, the centre and Nyquist, so bands near 20 kHz
/// keep their gain and width (E1: 0.47 dB error at 16 kHz, 0.97 dB at 20 kHz,
/// 48 kHz rate).
#[derive(Clone, Copy, Debug, Default)]
pub struct Matched;

/// The RBJ "Audio EQ Cookbook" bilinear design. Test reference only
/// (E1: 4.74 dB error at 16 kHz, 7.04 dB at 20 kHz).
#[derive(Clone, Copy, Debug, Default)]
pub struct Bilinear;

/// The analog prototype every design approximates: the "true" curve that
/// accuracy is measured against.
#[derive(Clone, Copy, Debug, Default)]
pub struct Analog;

/// The ideal (analog) magnitude of a band.
pub trait Prototype {
    /// Magnitude in dB of `spec` at frequency `at`. May be −∞ for a notch at
    /// its centre.
    fn magnitude_db(spec: &BandSpec, at: Hertz) -> f64;
}

/// The magnitude of designed coefficients, for accuracy checks and for the
/// boost ceiling. Runs off the audio thread.
pub trait Response {
    /// Magnitude in dB at normalized frequency `at`. May be −∞ at a notch.
    fn magnitude_db(&self, at: Normalized) -> f64;
}

// ---------------------------------------------------------------------------
// Definitions
// ---------------------------------------------------------------------------

/// Highest digital pole angle the matched design uses, in radians per sample.
/// A high shelf with a large boost has analog poles above its centre
/// (at `f0·√A`), which can lie beyond Nyquist; such poles are held here and
/// the three-point match still sets the magnitude at DC, centre and Nyquist.
const POLE_LIMIT: f64 = PI * 0.98;

/// An analog second-order section with `s` normalised to the band frequency:
/// `(n2·s² + n1·s + n0) / (d2·s² + d1·s + d0)`, stored `[x0, x1, x2]`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Analog2 {
    num: [f64; 3],
    den: [f64; 3],
}

impl Analog2 {
    /// The RBJ-family analog prototype of each shape. `A = 10^(dB/40)`.
    fn of(spec: &BandSpec) -> Self {
        let q = spec.q.0;
        let a = libm::pow(10.0, spec.gain.0 / 40.0);
        let sa = libm::sqrt(a);
        match spec.kind {
            // (s² + (A/Q)s + 1) / (s² + s/(A·Q) + 1): gain A² at the centre.
            FilterKind::Bell => Self {
                num: [1.0, a / q, 1.0],
                den: [1.0, 1.0 / (a * q), 1.0],
            },
            // A·(s² + (√A/Q)s + A) / (A·s² + (√A/Q)s + 1): A² at DC, 1 at ∞.
            FilterKind::LowShelf => Self {
                num: [a * a, a * sa / q, a],
                den: [1.0, sa / q, a],
            },
            // A·(A·s² + (√A/Q)s + 1) / (s² + (√A/Q)s + A): 1 at DC, A² at ∞.
            FilterKind::HighShelf => Self {
                num: [a, a * sa / q, a * a],
                den: [a, sa / q, 1.0],
            },
            FilterKind::HighPass => Self {
                num: [0.0, 0.0, 1.0],
                den: [1.0, 1.0 / q, 1.0],
            },
            FilterKind::LowPass => Self {
                num: [1.0, 0.0, 0.0],
                den: [1.0, 1.0 / q, 1.0],
            },
            FilterKind::Notch => Self {
                num: [1.0, 0.0, 1.0],
                den: [1.0, 1.0 / q, 1.0],
            },
        }
    }

    /// `|H(jΩ)|²` at `Ω = f / f0`.
    fn mag2(&self, omega: f64) -> f64 {
        let [n0, n1, n2] = self.num;
        let [d0, d1, d2] = self.den;
        let w2 = omega * omega;
        let (nr, ni) = (n0 - n2 * w2, n1 * omega);
        let (dr, di) = (d0 - d2 * w2, d1 * omega);
        (nr * nr + ni * ni) / (dr * dr + di * di)
    }
}

/// The basis `(φ0, φ1, φ2)` in which `|c0 + c1·z⁻¹ + c2·z⁻²|²` at angle `w`
/// is `(c0+c1+c2)²·φ0 + (c0−c1+c2)²·φ1 − 4·c0·c2·φ2`. Written with
/// `sin²(w/2)` so it stays accurate at very low frequencies.
fn phi(w: f64) -> (f64, f64, f64) {
    let s = libm::sin(w * 0.5);
    let s2 = s * s;
    (1.0 - s2, s2, 4.0 * (1.0 - s2) * s2)
}

/// A frequency prepared once, for evaluating many responses at it. The graphic
/// solver evaluates every band at the same few hundred frequencies 40 times
/// over; a probe computes the angle's sine once instead of every time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Probe {
    /// `φ0` of [`phi`].
    p0: f64,
    /// `φ1` of [`phi`].
    p1: f64,
    /// `φ2` of [`phi`].
    p2: f64,
}

impl Probe {
    /// Prepares normalized frequency `at`.
    #[must_use]
    pub fn new(at: Normalized) -> Self {
        Self::angle(2.0 * PI * at.0)
    }

    /// Prepares angle `w` (radians per sample).
    fn angle(w: f64) -> Self {
        let (p0, p1, p2) = phi(w);
        Self { p0, p1, p2 }
    }
}

impl Coeffs {
    /// Magnitude in dB at a prepared frequency. Equal to
    /// [`Response::magnitude_db`] at the probe's frequency.
    #[must_use]
    pub fn magnitude_db_at(&self, probe: &Probe) -> f64 {
        10.0 * libm::log10(self.mag2_at(probe))
    }

    /// `|H(e^{jw})|²` at angle `w` (radians per sample).
    pub(crate) fn mag2(&self, w: f64) -> f64 {
        self.mag2_at(&Probe::angle(w))
    }

    /// `|H|²` at a prepared frequency.
    fn mag2_at(&self, probe: &Probe) -> f64 {
        let Probe { p0, p1, p2 } = *probe;
        let Self { b0, b1, b2, a1, a2 } = *self;
        let sum = b0 + b1 + b2;
        let alt = b0 - b1 + b2;
        // A magnitude squared is never negative; rounding can make an exact
        // zero (a notch at its centre) come out as −1e−20, so clamp it.
        let num = (sum * sum * p0 + alt * alt * p1 - 4.0 * b0 * b2 * p2).max(0.0);
        let dsum = 1.0 + a1 + a2;
        let dalt = 1.0 - a1 + a2;
        let den = dsum * dsum * p0 + dalt * dalt * p1 - 4.0 * a2 * p2;
        num / den
    }

    /// True if both poles lie strictly inside the unit circle. Used by the
    /// stability tests; every design is stable by construction.
    #[cfg(test)]
    pub(crate) fn is_stable(&self) -> bool {
        self.a2.abs() < 1.0 && self.a1.abs() < 1.0 + self.a2
    }
}

impl Response for Coeffs {
    fn magnitude_db(&self, at: Normalized) -> f64 {
        10.0 * libm::log10(self.mag2(2.0 * PI * at.0))
    }
}

impl Prototype for Analog {
    fn magnitude_db(spec: &BandSpec, at: Hertz) -> f64 {
        10.0 * libm::log10(Analog2::of(spec).mag2(at.0 / spec.freq.0))
    }
}

/// The band's angle in radians per sample, checked against Nyquist.
fn angle(spec: &BandSpec, rate: SampleRate) -> Result<f64, UnitError> {
    Ok(2.0 * PI * spec.freq.normalize(rate)?.0)
}

/// Digital denominator `(a1, a2)` whose poles are `e^{s·T}` of the analog
/// poles (impulse invariance of the poles only).
fn matched_poles(proto: &Analog2, w0: f64) -> (f64, f64) {
    let [d0, d1, d2] = proto.den;
    let wp = libm::sqrt(d0 / d2);
    let zeta = (d1 / d2) / (2.0 * wp);
    let w = (wp * w0).min(POLE_LIMIT);
    let r = libm::exp(-zeta * w);
    let a1 = if zeta <= 1.0 {
        -2.0 * r * libm::cos(w * libm::sqrt(1.0 - zeta * zeta))
    } else {
        -2.0 * r * libm::cosh(w * libm::sqrt(zeta * zeta - 1.0))
    };
    (a1, r * r)
}

/// Zeros solved from three magnitude conditions (DC, centre, Nyquist), for
/// shapes whose magnitude is non-zero at all three (bell, shelves).
fn three_point(proto: &Analog2, w0: f64, a1: f64, a2: f64) -> (f64, f64, f64) {
    let den_dc = (1.0 + a1 + a2) * (1.0 + a1 + a2);
    let den_ny = (1.0 - a1 + a2) * (1.0 - a1 + a2);
    let den_x = -4.0 * a2;
    let (p0, p1, p2) = phi(w0);
    let den_w0 = den_dc * p0 + den_ny * p1 + den_x * p2;
    let big_b0 = proto.mag2(0.0) * den_dc;
    let big_b1 = proto.mag2(PI / w0) * den_ny;
    let big_b2 = (proto.mag2(1.0) * den_w0 - p0 * big_b0 - p1 * big_b1) / p2;
    // (b0+b1+b2)² = B0, (b0−b1+b2)² = B1, −4·b0·b2 = B2; the larger root is b0,
    // which keeps both zeros inside the unit circle (minimum phase).
    let w = libm::sqrt(big_b0.max(0.0));
    let v = libm::sqrt(big_b1.max(0.0));
    let b1 = 0.5 * (w - v);
    let s = f64::midpoint(w, v);
    let disc = libm::sqrt((s * s + big_b2).max(0.0));
    (f64::midpoint(s, disc), b1, 0.5 * (s - disc))
}

impl BandDesign for Matched {
    const NAME: &'static str = "matched";

    fn design(spec: &BandSpec, rate: SampleRate) -> Result<Coeffs, UnitError> {
        let w0 = angle(spec, rate)?;
        let proto = Analog2::of(spec);
        let (a1, a2) = matched_poles(&proto, w0);
        let r0 = 1.0 + a1 + a2;
        let r1 = 1.0 - a1 + a2;
        let at_nyquist = libm::sqrt(proto.mag2(PI / w0));
        let (b0, b1, b2) = match spec.kind {
            // One zero: unity at DC, analog magnitude at Nyquist.
            FilterKind::LowPass => {
                let b0 = f64::midpoint(r0, r1 * at_nyquist);
                (b0, r0 - b0, 0.0)
            }
            // Double zero at DC; analog magnitude at Nyquist.
            FilterKind::HighPass => {
                let b0 = 0.25 * r1 * at_nyquist;
                (b0, -2.0 * b0, b0)
            }
            // Zeros exactly on the unit circle at the centre; unity at DC.
            FilterKind::Notch => {
                let c = libm::cos(w0);
                let k = r0 / (2.0 - 2.0 * c);
                (k, -2.0 * c * k, k)
            }
            FilterKind::Bell | FilterKind::LowShelf | FilterKind::HighShelf => {
                three_point(&proto, w0, a1, a2)
            }
        };
        Ok(Coeffs { b0, b1, b2, a1, a2 })
    }
}

impl BandDesign for Bilinear {
    const NAME: &'static str = "bilinear";

    fn design(spec: &BandSpec, rate: SampleRate) -> Result<Coeffs, UnitError> {
        let w0 = angle(spec, rate)?;
        let proto = Analog2::of(spec);
        // s → (1/K)·(1 − z⁻¹)/(1 + z⁻¹), K = tan(w0/2): pre-warped at the centre.
        let k = libm::tan(0.5 * w0);
        let map = |[x0, x1, x2]: [f64; 3]| {
            [
                x2 + x1 * k + x0 * k * k,
                2.0 * (x0 * k * k - x2),
                x2 - x1 * k + x0 * k * k,
            ]
        };
        let [n0, n1, n2] = map(proto.num);
        let [d0, d1, d2] = map(proto.den);
        Ok(Coeffs {
            b0: n0 / d0,
            b1: n1 / d0,
            b2: n2 / d0,
            a1: d1 / d0,
            a2: d2 / d0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::Rate;

    fn spec(kind: FilterKind, hz: f64, db: f64, q: f64) -> BandSpec {
        BandSpec::try_new(kind, hz, db, q).unwrap()
    }

    /// E1's metric: worst |digital − analog| in dB over 4000 log-spaced
    /// points from 20 Hz to min(20 kHz, 0.999·Nyquist).
    fn worst_error<D: BandDesign>(s: &BandSpec, rate: SampleRate) -> f64 {
        let c = D::design(s, rate).unwrap();
        let top = (0.999 * rate.nyquist()).min(20_000.0);
        let n = 4000;
        (0..n)
            .map(|i| {
                let f = 20.0 * libm::pow(top / 20.0, f64::from(i) / f64::from(n - 1));
                let digital = 10.0 * libm::log10(c.mag2(2.0 * PI * f / rate.hz()));
                let analog = Analog::magnitude_db(s, Hertz(f));
                (digital - analog).abs()
            })
            .fold(0.0, f64::max)
    }

    /// Q of a bell whose −3 dB width equals a band spacing ratio (E1).
    fn q_for(ratio: f64) -> f64 {
        libm::sqrt(ratio) / (ratio - 1.0)
    }

    #[test]
    fn e1_matched_bells_hold_their_shape_near_nyquist() {
        let q = q_for(libm::cbrt(2.0)); // 4.318: one third-octave band
        // (rate, centre, E1 matched error, E1 bilinear error), +12 dB bells.
        let cases = [
            (SampleRate::Hz48000, 8_000.0, 0.095, 1.112),
            (SampleRate::Hz48000, 15_849.0, 0.468, 4.738),
            (SampleRate::Hz48000, 19_953.0, 0.970, 7.036),
            (SampleRate::Hz44100, 15_849.0, 0.584, 5.726),
            (SampleRate::Hz96000, 19_953.0, 0.106, 1.421),
        ];
        for (rate, f0, e1_matched, e1_bilinear) in cases {
            let s = spec(FilterKind::Bell, f0, 12.0, q);
            let m = worst_error::<Matched>(&s, rate);
            let b = worst_error::<Bilinear>(&s, rate);
            // Same numbers as the Python reference, to within 0.01 dB.
            assert!(
                (m - e1_matched).abs() < 0.01,
                "{f0} Hz @ {rate:?}: matched {m:.3} vs E1 {e1_matched}"
            );
            assert!(
                (b - e1_bilinear).abs() < 0.01,
                "{f0} Hz @ {rate:?}: bilinear {b:.3} vs E1 {e1_bilinear}"
            );
        }
    }

    #[test]
    fn matched_meets_card_p1_3_claims_at_48k() {
        let q = q_for(libm::cbrt(2.0));
        for f0 in [1_000.0, 4_000.0, 8_000.0, 12_589.0, 15_849.0] {
            let e =
                worst_error::<Matched>(&spec(FilterKind::Bell, f0, 12.0, q), SampleRate::Hz48000);
            assert!(e <= 0.5, "{f0} Hz: {e:.3} dB > 0.5 dB");
        }
        let e = worst_error::<Matched>(
            &spec(FilterKind::Bell, 19_953.0, 12.0, q),
            SampleRate::Hz48000,
        );
        assert!(e <= 1.0, "20 kHz: {e:.3} dB > 1.0 dB");
    }

    #[test]
    fn bell_and_shelves_are_exact_at_dc_centre_and_nyquist() {
        for kind in [
            FilterKind::Bell,
            FilterKind::LowShelf,
            FilterKind::HighShelf,
        ] {
            for rate in SampleRate::ALL {
                for (f0, db, q) in [
                    (25.0, 12.0, 4.3),
                    (1_000.0, -9.0, 0.7),
                    (12_000.0, 6.0, 1.4),
                ] {
                    let s = spec(kind, f0, db, q);
                    let c = Matched::design(&s, rate).unwrap();
                    let w0 = 2.0 * PI * f0 / rate.hz();
                    let proto = Analog2::of(&s);
                    for (w, omega) in [(1e-9, 0.0), (w0, 1.0), (PI, rate.nyquist() / f0)] {
                        let digital = 10.0 * libm::log10(c.mag2(w));
                        let analog = 10.0 * libm::log10(proto.mag2(omega));
                        assert!(
                            (digital - analog).abs() < 1e-6,
                            "{kind:?} {f0} Hz {db} dB @ {rate:?}: {digital} vs {analog} at w={w}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn every_design_is_stable_across_the_whole_range() {
        for kind in FilterKind::ALL {
            for rate in SampleRate::ALL {
                for f0 in [1.0, 15.0, 100.0, 1_000.0, 10_000.0, 21_000.0] {
                    for db in [-30.0, -12.0, 0.0, 12.0, 30.0] {
                        for q in [0.1, 0.5, 0.707, 4.3, 40.0] {
                            let s = spec(kind, f0, db, q);
                            if let Ok(c) = Matched::design(&s, rate) {
                                assert!(c.is_stable(), "unstable: {s:?} @ {rate:?}: {c:?}");
                                assert!(
                                    [c.b0, c.b1, c.b2, c.a1, c.a2].iter().all(|x| x.is_finite()),
                                    "not finite: {s:?} @ {rate:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn pass_and_notch_shapes() {
        let rate = SampleRate::Hz48000;
        let at = |c: &Coeffs, f: f64| 10.0 * libm::log10(c.mag2(2.0 * PI * f / 48_000.0));
        let hp = Matched::design(&spec(FilterKind::HighPass, 100.0, 0.0, 0.707), rate).unwrap();
        assert!(at(&hp, 10_000.0).abs() < 0.01, "high-pass passband");
        assert!(
            (at(&hp, 100.0) + 3.01).abs() < 0.05,
            "high-pass corner: {}",
            at(&hp, 100.0)
        );
        assert!(
            at(&hp, 10.0) < -39.0,
            "high-pass stopband: {}",
            at(&hp, 10.0)
        );
        let lp = Matched::design(&spec(FilterKind::LowPass, 1_000.0, 0.0, 0.707), rate).unwrap();
        assert!(at(&lp, 20.0).abs() < 0.01, "low-pass passband");
        assert!(
            (at(&lp, 1_000.0) + 3.01).abs() < 0.05,
            "low-pass corner: {}",
            at(&lp, 1_000.0)
        );
        let notch = Matched::design(&spec(FilterKind::Notch, 1_000.0, 0.0, 4.0), rate).unwrap();
        assert!(
            at(&notch, 1_000.0) < -100.0,
            "notch depth: {}",
            at(&notch, 1_000.0)
        );
        assert!(at(&notch, 20.0).abs() < 0.01, "notch passband");
    }

    #[test]
    fn unity_is_flat_and_design_refuses_above_nyquist() {
        assert!((10.0 * libm::log10(UNITY.mag2(1.0))).abs() < 1e-12);
        let s = spec(FilterKind::Bell, 21_800.0, 6.0, 1.0);
        assert!(Matched::design(&s, SampleRate::Hz44100).is_err());
    }
}
