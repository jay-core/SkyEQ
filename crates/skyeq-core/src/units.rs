//! Units and numbers (concept card P1-2).
//!
//! Every physical quantity has its own type, so mixing dB with linear gain, or
//! a gain with a level, is a compile error. Values enter only through
//! [`Unit::try_new`], which rejects NaN, infinities and out-of-range values and
//! names the unit and its limits. After construction an invalid value cannot
//! exist, so the DSP never checks again. All types are plain `f64` underneath
//! and cost nothing at run time.
//!
//! The fields are `pub(crate)`: this crate defines its constants directly;
//! every other crate must go through [`Unit::try_new`].

/// Why a raw number was refused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UnitError {
    /// NaN or ±infinity.
    NotFinite {
        /// The unit's name, e.g. `"Hz"`.
        unit: &'static str,
    },
    /// Outside the unit's range.
    OutOfRange {
        /// The unit's name, e.g. `"dB"`.
        unit: &'static str,
        /// The value given.
        value: f64,
        /// Smallest value allowed.
        min: f64,
        /// Largest value allowed.
        max: f64,
    },
    /// A frequency at or above the Nyquist limit for the sample rate in use
    /// (with the design margin of [`NYQUIST_MARGIN`]).
    AboveNyquist {
        /// The frequency given, in Hz.
        hz: f64,
        /// The highest frequency allowed at this sample rate, in Hz.
        limit: f64,
    },
}

/// The one way into every scalar unit: validated construction.
///
/// Generic over all units, so validation, error messages and tests are written
/// once.
pub trait Unit: Copy + PartialOrd + Sized {
    /// Short unit name used in messages: `"Hz"`, `"dB"`, `"dBFS"`, …
    const NAME: &'static str;
    /// Smallest valid value (inclusive).
    const MIN: f64;
    /// Largest valid value (inclusive).
    const MAX: f64;

    /// Validates `raw` and wraps it.
    ///
    /// # Errors
    /// [`UnitError::NotFinite`] for NaN or ±∞; [`UnitError::OutOfRange`] outside
    /// `MIN..=MAX`.
    fn try_new(raw: f64) -> Result<Self, UnitError>;

    /// The raw value.
    fn get(self) -> f64;
}

/// The single validation rule shared by every unit (and by settings that
/// narrow a unit's range, such as Protect's).
pub(crate) fn validate(raw: f64, unit: &'static str, min: f64, max: f64) -> Result<f64, UnitError> {
    if !raw.is_finite() {
        return Err(UnitError::NotFinite { unit });
    }
    if raw < min || raw > max {
        return Err(UnitError::OutOfRange {
            unit,
            value: raw,
            min,
            max,
        });
    }
    Ok(raw)
}

/// Implements [`Unit`] for a `f64` newtype: one definition for all of them.
macro_rules! unit {
    ($ty:ident, $name:literal, $min:expr, $max:expr) => {
        impl Unit for $ty {
            const NAME: &'static str = $name;
            const MIN: f64 = $min;
            const MAX: f64 = $max;

            fn try_new(raw: f64) -> Result<Self, UnitError> {
                validate(raw, Self::NAME, Self::MIN, Self::MAX).map(Self)
            }

            fn get(self) -> f64 {
                self.0
            }
        }
    };
}

/// Frequency in hertz. Range 1 Hz … 192 kHz; a filter also needs
/// [`Normalize::normalize`] against its sample rate.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Hertz(pub(crate) f64);
unit!(Hertz, "Hz", 1.0, 192_000.0);

impl Hertz {
    /// 1 kHz: the reference frequency (a flat curve's one point).
    pub const ONE_KHZ: Self = Self(1000.0);
}

/// A **gain** in decibels (a change of level). Range −60 … +30 dB. The UI uses
/// ±12 or ±24 dB of it.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Decibels(pub(crate) f64);
unit!(Decibels, "dB", -60.0, 30.0);

impl Decibels {
    /// 0 dB: no change.
    pub const ZERO: Self = Self(0.0);
}

/// A **level** relative to digital full scale, in dBFS (or dBTP for true peak).
/// Range −200 … +24 dBFS: floating point can exceed 0 dBFS before Protect.
/// A distinct type from [`Decibels`], so a level is never used as a gain.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Dbfs(pub(crate) f64);
unit!(Dbfs, "dBFS", -200.0, 24.0);

/// A linear amplitude factor. Range 0 … 32 (≈ +30 dB).
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct LinearGain(pub(crate) f64);
unit!(LinearGain, "linear gain", 0.0, 32.0);

impl LinearGain {
    /// ×1: no change.
    pub const UNITY: Self = Self(1.0);
    /// ×0: silence.
    pub const ZERO: Self = Self(0.0);
}

/// Filter quality factor (bandwidth). Range 0.1 … 40.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Q(pub(crate) f64);
unit!(Q, "Q", 0.1, 40.0);

impl Q {
    /// 1/√2: the Butterworth (maximally flat) value.
    pub const BUTTERWORTH: Self = Self(core::f64::consts::FRAC_1_SQRT_2);
}

/// A duration in seconds. Range 0 … 3600 s.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Seconds(pub(crate) f64);
unit!(Seconds, "s", 0.0, 3600.0);

/// A proportion in percent. Range 0 … 200 % (e.g. stereo width, macro amounts).
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Percent(pub(crate) f64);
unit!(Percent, "%", 0.0, 200.0);

impl Percent {
    /// 0 %: none.
    pub const ZERO: Self = Self(0.0);
    /// 100 %: all, or unchanged.
    pub const HUNDRED: Self = Self(100.0);
}

/// A frequency as a fraction of the sample rate, `f / fs`, strictly between 0
/// and 0.5 × [`NYQUIST_MARGIN`]. Made by [`Normalize::normalize`].
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Normalized(pub(crate) f64);
unit!(Normalized, "f/fs", f64::MIN_POSITIVE, 0.5 * NYQUIST_MARGIN);

/// A count of audio frames (one frame = one sample per channel). Always valid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Samples(pub u32);

/// The sample rates SkyEQ runs at: a closed list, so every rate is tested.
/// The discriminant is the rate in Hz.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum SampleRate {
    /// 44.1 kHz.
    Hz44100 = 44_100,
    /// 48 kHz (the iOS route's fixed rate).
    Hz48000 = 48_000,
    /// 88.2 kHz.
    Hz88200 = 88_200,
    /// 96 kHz.
    Hz96000 = 96_000,
    /// 176.4 kHz.
    Hz176400 = 176_400,
    /// 192 kHz.
    Hz192000 = 192_000,
    /// 352.8 kHz.
    Hz352800 = 352_800,
    /// 384 kHz.
    Hz384000 = 384_000,
}

impl SampleRate {
    /// Every supported rate, lowest first.
    pub const ALL: [Self; 8] = [
        Self::Hz44100,
        Self::Hz48000,
        Self::Hz88200,
        Self::Hz96000,
        Self::Hz176400,
        Self::Hz192000,
        Self::Hz352800,
        Self::Hz384000,
    ];
}

/// Highest usable fraction of Nyquist for a filter's centre frequency.
/// A band at 20 kHz is allowed at 44.1 kHz (0.907 of Nyquist).
pub const NYQUIST_MARGIN: f64 = 0.98;

/// Facts about a sample rate.
pub trait Rate: Copy {
    /// The rate in Hz as `f64`.
    fn hz(self) -> f64;
    /// Half the rate, in Hz.
    fn nyquist(self) -> f64;
    /// The whole number of frames closest to `duration` at this rate.
    fn frames(self, duration: Seconds) -> Samples;
    /// The rate for a raw value in Hz, if it is one of the supported rates.
    ///
    /// # Errors
    /// [`UnitError::OutOfRange`] if `hz` is not in the closed list.
    fn from_hz(hz: u32) -> Result<Self, UnitError>;
}

impl Rate for SampleRate {
    fn hz(self) -> f64 {
        f64::from(self as u32)
    }

    fn nyquist(self) -> f64 {
        self.hz() * 0.5
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "0 ≤ duration ≤ 3600 s and rate ≤ 384 kHz, so the product fits in u32"
    )]
    fn frames(self, duration: Seconds) -> Samples {
        Samples(libm::round(duration.0 * self.hz()) as u32)
    }

    fn from_hz(hz: u32) -> Result<Self, UnitError> {
        Self::ALL
            .iter()
            .copied()
            .find(|r| *r as u32 == hz)
            .ok_or(UnitError::OutOfRange {
                unit: "sample rate",
                value: f64::from(hz),
                min: 44_100.0,
                max: 384_000.0,
            })
    }
}

/// Decibel gain → linear factor. Exact formula `10^(dB/20)`.
pub trait ToLinear {
    /// The linear factor for this gain.
    fn to_linear(self) -> LinearGain;
}

impl ToLinear for Decibels {
    fn to_linear(self) -> LinearGain {
        // −60 … +30 dB maps to 0.001 … 31.6, inside LinearGain's range.
        LinearGain(libm::pow(10.0, self.0 / 20.0))
    }
}

/// Linear factor → decibel gain.
pub trait ToDecibels {
    /// The gain in dB for this factor.
    ///
    /// # Errors
    /// [`UnitError::OutOfRange`] when the factor is 0 or the result lies outside
    /// the [`Decibels`] range.
    fn to_decibels(self) -> Result<Decibels, UnitError>;
}

impl ToDecibels for LinearGain {
    fn to_decibels(self) -> Result<Decibels, UnitError> {
        // log10(0) = −∞, which `try_new` refuses as not finite; report it as
        // out of range instead, with the limits.
        let db = 20.0 * libm::log10(self.0);
        if db.is_finite() {
            Decibels::try_new(db)
        } else {
            Err(UnitError::OutOfRange {
                unit: Decibels::NAME,
                value: db,
                min: Decibels::MIN,
                max: Decibels::MAX,
            })
        }
    }
}

/// Frequency → fraction of the sample rate, checked against Nyquist.
pub trait Normalize {
    /// `f / fs`.
    ///
    /// # Errors
    /// [`UnitError::AboveNyquist`] when `f ≥ fs/2 × NYQUIST_MARGIN`.
    fn normalize(self, rate: SampleRate) -> Result<Normalized, UnitError>;
}

impl Normalize for Hertz {
    fn normalize(self, rate: SampleRate) -> Result<Normalized, UnitError> {
        let limit = rate.nyquist() * NYQUIST_MARGIN;
        if self.0 >= limit {
            return Err(UnitError::AboveNyquist { hz: self.0, limit });
        }
        Ok(Normalized(self.0 / rate.hz()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_unit_rejects_nan_infinity_and_out_of_range() {
        fn check<U: Unit + core::fmt::Debug>() {
            assert!(matches!(
                U::try_new(f64::NAN),
                Err(UnitError::NotFinite { .. })
            ));
            assert!(matches!(
                U::try_new(f64::INFINITY),
                Err(UnitError::NotFinite { .. })
            ));
            assert!(matches!(
                U::try_new(U::MAX * 1.5 + 1.0),
                Err(UnitError::OutOfRange { .. })
            ));
            assert!(U::try_new(U::MIN).is_ok());
            assert!(U::try_new(U::MAX).is_ok());
        }
        check::<Hertz>();
        check::<Decibels>();
        check::<Dbfs>();
        check::<LinearGain>();
        check::<Q>();
        check::<Seconds>();
        check::<Percent>();
        check::<Normalized>();
    }

    #[test]
    fn decibels_round_trip_through_linear() {
        for db in [-60.0, -12.0, -0.01, 0.0, 0.01, 6.0, 12.0, 30.0] {
            let back = Decibels(db).to_linear().to_decibels().unwrap().get();
            assert!((back - db).abs() < 1e-12, "{db} dB came back as {back}");
        }
        assert!((Decibels(6.0).to_linear().get() - 1.995_262_314_968_88).abs() < 1e-12);
        assert!(LinearGain::ZERO.to_decibels().is_err());
    }

    #[test]
    fn normalize_respects_nyquist_margin() {
        // 20 kHz is allowed at 44.1 kHz (0.907 of Nyquist) …
        assert!(Hertz(20_000.0).normalize(SampleRate::Hz44100).is_ok());
        // … 21.8 kHz is not (above 0.98 of Nyquist).
        assert!(matches!(
            Hertz(21_800.0).normalize(SampleRate::Hz44100),
            Err(UnitError::AboveNyquist { .. })
        ));
        let n = Hertz(1000.0).normalize(SampleRate::Hz48000).unwrap();
        assert!((n.get() - 1000.0 / 48_000.0).abs() < 1e-15);
    }

    #[test]
    fn rates_and_frames() {
        assert_eq!(SampleRate::from_hz(96_000), Ok(SampleRate::Hz96000));
        assert!(SampleRate::from_hz(22_050).is_err());
        assert_eq!(SampleRate::Hz48000.frames(Seconds(0.020)), Samples(960));
        assert_eq!(SampleRate::Hz44100.frames(Seconds(0.050)), Samples(2205));
    }
}
