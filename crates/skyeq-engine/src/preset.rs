//! Presets (concept card P1-7).
//!
//! A preset is a **sound**, stored as a curve, never as slider positions. The
//! same preset therefore renders on 12 bands, 31 bands or Parametric, on every
//! platform, and survives a change of layout without re-tuning.

use skyeq_core::filter::{Analog, BandSpec, Prototype};
use skyeq_core::units::{Decibels, Hertz, Percent};

use crate::target::{Evaluate, Point, interpolate};

/// The schema version this build writes, and the newest it reads. Each later
/// version ships with an explicit, tested migration from the one before.
pub const SCHEMA_VERSION: u32 = 1;

/// One preset.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    /// Schema version of the file it came from. Required.
    pub schema_version: u32,
    /// Display name.
    pub name: String,
    /// Where it comes from.
    pub kind: PresetKind,
    /// The sound.
    pub curve: Curve,
    /// Gain before the curve, 0 dB or below: Equalizer APO's `Preamp`, kept
    /// so an imported file sounds as it did there. SkyEQ's own presets leave
    /// it at 0 dB, because Protect's boost ceiling already keeps boosts from
    /// clipping (added in 0.3, card R-2).
    pub preamp: Decibels,
    /// Extra layers of a sound-system simulation (D2).
    pub sim: Option<SimLayers>,
    /// Author, description, tags.
    pub meta: Meta,
}

/// Where a preset comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PresetKind {
    /// Shipped with SkyEQ (Flat, Club, Vocal …). Read-only.
    Standard,
    /// Shipped with SkyEQ: a simulated sound system. Read-only.
    Simulation,
    /// Made or imported by you.
    Yours,
}

/// The two ways to write down a curve.
#[derive(Clone, Debug, PartialEq)]
pub enum Curve {
    /// Filters: kind, frequency, gain, Q. Exact on every layout.
    Parametric(Vec<BandSpec>),
    /// Gain at frequencies, interpolated on log-frequency (graphic EQ files,
    /// AutoEQ graphic, CSV).
    Points(Vec<Point>),
}

/// The layers of a sound-system simulation. Each one is optional. Only the
/// voicing is an EQ curve; the DSP for the other four gets its own concept
/// card before it is implemented (D18).
#[derive(Clone, Debug, PartialEq)]
pub struct SimLayers {
    /// The system's tonal balance.
    pub voicing: Option<Curve>,
    /// Perceived bass below what the speaker can play.
    pub bass_extension: Option<BassExtension>,
    /// The system's dynamics.
    pub dynamics: Option<Dynamics>,
    /// Room and distance.
    pub space: Option<Space>,
    /// Stereo width.
    pub stereo: Option<Stereo>,
}

/// Bass extension layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BassExtension {
    /// Frequency below which bass is extended.
    pub corner: Hertz,
    /// How much.
    pub amount: Percent,
}

/// Dynamics layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dynamics {
    /// How much.
    pub amount: Percent,
}

/// Space layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    /// How much.
    pub amount: Percent,
}

/// Stereo layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stereo {
    /// Width: 100 % = unchanged.
    pub width: Percent,
}

/// Descriptive fields. None of them affects the sound.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Meta {
    /// Who made it.
    pub author: Option<String>,
    /// What it is for.
    pub description: Option<String>,
    /// Free tags for search.
    pub tags: Vec<String>,
    /// The device it was tuned on, if any.
    pub tuned_on: Option<String>,
}

impl Evaluate for Curve {
    /// Points: interpolated as a target. Filters: the sum of their analog
    /// responses, the same at every sample rate.
    fn db_at(&self, freq: Hertz) -> f64 {
        match self {
            Self::Points(points) => interpolate(points, freq),
            Self::Parametric(bands) => bands.iter().map(|b| Analog::magnitude_db(b, freq)).sum(),
        }
    }
}
