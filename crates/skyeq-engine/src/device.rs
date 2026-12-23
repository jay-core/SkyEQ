//! Device profiles (concept cards P1-5, P1-7).
//!
//! What one output device can safely take. Protect's settings come **only**
//! from here, through [`ToProtect`], which bounds every value (D11: keep the
//! device healthy).

use skyeq_core::protect::{
    Configure, MAX_BOOST_LIMIT, ProtectSettings, UNKNOWN_LONG_TERM_LEVEL, UNKNOWN_LONG_TERM_WINDOW,
    UNKNOWN_MAX_BOOST,
};
use skyeq_core::units::{Dbfs, Decibels, Hertz, Seconds, Unit, UnitError};

use crate::preset::Curve;

/// Broad device classes, each with safe defaults when nothing more is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeviceClass {
    /// Built-in laptop or tablet speakers (small drivers: floor ~150 Hz).
    LaptopSpeakers,
    /// Over-ear or on-ear headphones.
    Headphones,
    /// In-ear headphones.
    Earbuds,
    /// Desktop or bookshelf speakers.
    Speakers,
    /// Sound bar or TV.
    SoundBar,
    /// Not known.
    Unknown,
}

impl DeviceClass {
    /// The lowest frequency a typical device of this class plays, in Hz, or
    /// `None` if it plays the whole bass (headphones) or is not known.
    ///
    /// Used only to place virtual bass (card R-6), which adds harmonics and
    /// removes nothing. Protect's floor guard, which does remove sound, waits
    /// for the device's own measurement (P1-7).
    #[must_use]
    pub const fn typical_floor(self) -> Option<f64> {
        match self {
            Self::LaptopSpeakers => Some(150.0),
            Self::SoundBar => Some(80.0),
            Self::Speakers => Some(50.0),
            Self::Headphones | Self::Earbuds | Self::Unknown => None,
        }
    }

    /// Where the bass is spared: below this, in Hz, a speaker of this class
    /// plays little and its cone moves far, so a boost there strains it for
    /// no sound (card R-18). An output that is not known counts as a small
    /// one; headphones need none.
    const fn spared_below(self) -> Option<f64> {
        match self {
            Self::Unknown => Some(80.0),
            _ => self.typical_floor(),
        }
    }

    /// True for headphones and earbuds, where the stereo layer becomes
    /// crossfeed.
    #[must_use]
    pub const fn on_the_ears(self) -> bool {
        matches!(self, Self::Headphones | Self::Earbuds)
    }
}

/// One device's profile.
#[derive(Clone, Debug, PartialEq)]
pub struct DeviceProfile {
    /// Display name.
    pub name: String,
    /// Class.
    pub class: DeviceClass,
    /// Lowest frequency the device plays; `None` = no floor guard.
    pub floor: Option<Hertz>,
    /// Most total boost allowed.
    pub max_boost: Decibels,
    /// Long-term guard level.
    pub long_term_level: Dbfs,
    /// Long-term guard window.
    pub long_term_window: Seconds,
    /// Measured correction for this device, applied before the preset.
    pub correction: Option<Curve>,
    /// Lift, the Preamp dial's upper half: 0 to +12 dB (card R-14).
    pub lift: Decibels,
    /// Bass, the slider: 0 to 10 dB (card R-15).
    pub bass: Decibels,
}

/// The most boost where the bass is spared (card R-18).
pub const SPARED_BOOST: Decibels = UNKNOWN_MAX_BOOST;

impl DeviceProfile {
    /// Where the bass is spared: below this, in Hz, the most boost is
    /// [`SPARED_BOOST`]. The measured floor, else the class's.
    #[must_use]
    pub fn spared_below(&self) -> Option<f64> {
        self.floor
            .map(Unit::get)
            .or_else(|| self.class.spared_below())
    }

    /// The most boost a curve may have at `freq` on this device, in dB
    /// (card R-18): [`SPARED_BOOST`] up to the last third-octave centre where
    /// the bass is spared, all of it from the next centre on, and a straight
    /// line between them, so the limit is a curve that bands can follow.
    #[must_use]
    pub fn most_at(&self, freq: Hertz) -> f64 {
        let most = self.max_boost.get();
        let thirds = |hz: f64| 10.0 * libm::log10(hz / 1_000.0);
        self.spared_below().map_or(most, |below| {
            let low = most.min(SPARED_BOOST.get());
            let up = (thirds(freq.get()) - libm::floor(thirds(below))).clamp(0.0, 1.0);
            low + (most - low) * up
        })
    }
}

/// Turning a profile into Protect's settings.
pub trait ToProtect {
    /// The bounded settings.
    ///
    /// # Errors
    /// [`UnitError::OutOfRange`] if a value is outside Protect's bounds
    /// (see `skyeq_core::protect`).
    fn protect(&self) -> Result<ProtectSettings, UnitError>;
}

/// The safe defaults for a class.
pub trait ClassDefaults {
    /// A profile with this class's defaults and no correction.
    fn defaults(class: DeviceClass, name: &str) -> DeviceProfile;
}

impl ToProtect for DeviceProfile {
    fn protect(&self) -> Result<ProtectSettings, UnitError> {
        ProtectSettings::try_new(
            self.floor,
            self.max_boost,
            self.long_term_level,
            self.long_term_window,
        )
    }
}

impl ClassDefaults for DeviceProfile {
    /// Every class gets no floor guard, up to +12 dB of boost (+6 dB where
    /// [`DeviceProfile::spared_below`] says, card R-18) and −10 dBFS over
    /// 60 s. Class-specific values arrive with the device database (phase
    /// P4), each with its own measurement.
    fn defaults(class: DeviceClass, name: &str) -> DeviceProfile {
        DeviceProfile {
            name: name.to_owned(),
            class,
            floor: None,
            max_boost: MAX_BOOST_LIMIT,
            long_term_level: UNKNOWN_LONG_TERM_LEVEL,
            long_term_window: UNKNOWN_LONG_TERM_WINDOW,
            correction: None,
            lift: Decibels::ZERO,
            bass: Decibels::ZERO,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_out_of_range_values_are_refused() {
        let mut p = DeviceProfile::defaults(DeviceClass::Unknown, "test");
        assert!(p.protect().is_ok());
        p.max_boost = Decibels::try_new(20.0).unwrap();
        assert!(p.protect().is_err());
    }

    #[test]
    fn only_the_bass_of_a_speaker_is_spared() {
        let most = |class, hz: f64| {
            DeviceProfile::defaults(class, "test").most_at(Hertz::try_new(hz).unwrap())
        };
        assert_eq!(most(DeviceClass::LaptopSpeakers, 100.0), 6.0);
        assert_eq!(most(DeviceClass::LaptopSpeakers, 160.0), 12.0);
        assert_eq!(most(DeviceClass::Unknown, 63.0), 6.0);
        assert_eq!(most(DeviceClass::Unknown, 100.0), 12.0);
        assert_eq!(most(DeviceClass::Headphones, 20.0), 12.0);
        let mut measured = DeviceProfile::defaults(DeviceClass::Headphones, "test");
        measured.floor = Some(Hertz::try_new(200.0).unwrap());
        assert_eq!(measured.most_at(Hertz::try_new(180.0).unwrap()), 6.0);
    }
}
