//! What the audio thread is told (concept cards P1-4, P1-5).
//!
//! The engine fills a [`Draft`] in plain units. [`Seal::seal`] turns it, **off
//! the audio thread**, into a [`ParamSnapshot`]: it designs every band, works
//! out the boost ceiling, and stamps a generation number. The audio thread
//! only copies coefficients and starts glides.
//!
//! A snapshot's fields are `pub(crate)`: no other crate can build one except
//! through `seal`, so every snapshot the audio thread sees has designed,
//! stable coefficients and a boost ceiling that respects the device.

use crate::bass_boost::{BASS_MAX, BassShelf};
use crate::filter::{BandDesign, BandSpec, Coeffs, Matched, UNITY};
use crate::layers::{BASS_CORNER_MAX, BASS_CORNER_MIN, LayerDraft, LayerSettings};
use crate::lift::LIFT_MAX;
use crate::protect::{ProtectSettings, high_pass_pair};
use crate::units::{
    Decibels, Hertz, LinearGain, Rate, SampleRate, ToLinear, Unit, UnitError, validate,
};

/// How a new snapshot takes over from the one playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transition {
    /// Each band and the preamp glide over 20 ms (dragging a handle, a nudge).
    Glide,
    /// The two halves of the chain crossfade over 50 ms (a preset, a layout,
    /// bypass on or off).
    Crossfade,
}

/// The engine's request, in valid units. Unused bands are `None`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draft<const N: usize> {
    /// Gain applied before the bands.
    pub preamp: Decibels,
    /// The bands; `None` = unity.
    pub bands: [Option<BandSpec>; N],
    /// The simulation layers after the bands (card R-6).
    pub layers: LayerDraft,
    /// Bass, a shelf after the layers that stacks on the EQ (card R-15).
    pub bass_shelf: BassShelf,
    /// Lift, 0 to [`LIFT_MAX`], just before Protect (card R-14).
    pub lift: Decibels,
    /// Bypass the EQ, the layers, Bass and Lift (Protect stays on: it is always on).
    pub bypass: bool,
    /// How to change over. A change of layers always crossfades.
    pub transition: Transition,
}

impl<const N: usize> Draft<N> {
    /// No bands, 0 dB preamp, no layers: a flat curve, reached with a glide.
    pub const FLAT: Self = Self {
        preamp: Decibels::ZERO,
        bands: [None; N],
        layers: LayerDraft::OFF,
        bass_shelf: BassShelf::OFF,
        lift: Decibels::ZERO,
        bypass: false,
        transition: Transition::Glide,
    };
}

/// What the audio thread receives through the latest-value cell. `Copy`, fixed
/// size (about 1.4 KB at 31 bands).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamSnapshot<const N: usize> {
    /// Increases by one per seal. Echoed in the meter
    /// [`Report`](crate::processor::Report), so the UI knows when a change is
    /// audible.
    pub(crate) generation: u64,
    /// The rate the coefficients were designed for. A mismatch with the
    /// stream raises [`Fault::RateMismatch`](crate::processor::Fault) and the
    /// snapshot is ignored.
    pub(crate) rate: SampleRate,
    /// Designed bands, unused ones unity (all unity when bypassed).
    pub(crate) coeffs: [Coeffs; N],
    /// Preamp (1 when bypassed).
    pub(crate) gain: LinearGain,
    /// Extra gain (≤ 1) that holds the curve's highest point at or below the
    /// device's maximum boost (Protect step 3).
    pub(crate) ceiling: LinearGain,
    /// Protect's settings, from the device profile.
    pub(crate) protect: ProtectSettings,
    /// Protect step 2, designed: the floor guard's two sections (unity when
    /// the floor is off).
    pub(crate) floor: [Coeffs; 2],
    /// The simulation layers, designed (all off when bypassed).
    pub(crate) layers: LayerSettings,
    /// Bass (off when bypassed).
    pub(crate) bass_shelf: BassShelf,
    /// Lift (0 when bypassed).
    pub(crate) lift: Decibels,
    /// Bypass.
    pub(crate) bypass: bool,
    /// How to change over.
    pub(crate) transition: Transition,
    /// The draft it was sealed from, for hosts in another process (card R-16).
    pub(crate) draft: Draft<N>,
}

/// Points per octave on which [`Seal::seal`] finds the curve's highest point
/// for the boost ceiling (20 Hz to Nyquist). A peak between two points can
/// exceed the ceiling by a few thousandths of a dB at most; the true-peak
/// limiter still holds the output.
pub const CEILING_POINTS_PER_OCTAVE: u32 = 48;

/// Making a snapshot. Runs off the audio thread.
pub trait Seal<const N: usize>: Sized {
    /// Designs every band of `draft` with the matched design, computes the
    /// boost ceiling against `protect`, and stamps `generation`.
    ///
    /// # Errors
    /// [`UnitError::AboveNyquist`] if a band is too close to Nyquist for
    /// `rate`.
    fn seal(
        draft: &Draft<N>,
        rate: SampleRate,
        protect: &ProtectSettings,
        generation: u64,
    ) -> Result<Self, UnitError>;

    /// The generation stamped by `seal`.
    fn generation(&self) -> u64;
}

/// Protect step 2's sections for `floor` (unity when off).
fn floor_coeffs(floor: Option<crate::units::Hertz>, rate: SampleRate) -> [Coeffs; 2] {
    floor.map_or([UNITY; 2], |f| high_pass_pair(f, rate))
}

/// The gain (≤ 1) that brings the curve's highest point down to `max_boost`.
///
/// The curve is `gain² · Π |H_k|²`, scanned from 20 Hz to Nyquist on a
/// [`CEILING_POINTS_PER_OCTAVE`] grid.
fn boost_ceiling<const N: usize>(
    coeffs: &[Coeffs; N],
    gain: LinearGain,
    rate: SampleRate,
    max_boost: Decibels,
) -> LinearGain {
    let nyquist = rate.nyquist();
    let step = libm::pow(2.0, 1.0 / f64::from(CEILING_POINTS_PER_OCTAVE));
    let curve = |hz: f64| {
        let w = core::f64::consts::PI * hz.min(nyquist) / nyquist;
        coeffs.iter().map(|c| c.mag2(w)).product::<f64>()
    };
    let mut peak2 = curve(nyquist);
    let mut hz = 20.0;
    while hz < nyquist {
        peak2 = peak2.max(curve(hz));
        hz *= step;
    }
    let peak = gain.0 * libm::sqrt(peak2);
    let allowed = max_boost.to_linear().0;
    if peak > allowed {
        LinearGain(allowed / peak)
    } else {
        LinearGain::UNITY
    }
}

impl<const N: usize> ParamSnapshot<N> {
    /// The simulation layers this snapshot plays.
    #[must_use]
    pub const fn layers(&self) -> &LayerSettings {
        &self.layers
    }

    /// A flat snapshot for a stream at `rate`: what a processor plays when it
    /// has been given nothing usable yet. Generation 0.
    pub(crate) fn flat(rate: SampleRate, protect: &ProtectSettings) -> Self {
        Self {
            generation: 0,
            rate,
            coeffs: [UNITY; N],
            gain: LinearGain::UNITY,
            ceiling: LinearGain::UNITY,
            protect: *protect,
            floor: floor_coeffs(protect.floor, rate),
            layers: LayerSettings::OFF,
            bass_shelf: BassShelf::OFF,
            lift: Decibels::ZERO,
            bypass: false,
            transition: Transition::Crossfade,
            draft: Draft::FLAT,
        }
    }
}

impl<const N: usize> ParamSnapshot<N> {
    /// The gain (≤ 1) that holds the curve's highest point at the device's
    /// maximum boost: 1 where nothing is turned down for it.
    #[must_use]
    pub const fn ceiling(&self) -> LinearGain {
        self.ceiling
    }

    /// The draft this snapshot was sealed from.
    #[must_use]
    pub const fn draft(&self) -> &Draft<N> {
        &self.draft
    }

    /// Protect's floor (Hz, 0 = off), maximum boost (dB), long-term level
    /// (dBFS) and window (s).
    #[must_use]
    pub fn protect_numbers(&self) -> [f64; 4] {
        let p = &self.protect;
        [
            p.floor.map_or(0.0, |f| f.0),
            p.max_boost.0,
            p.long_term.level.0,
            p.long_term.window.0,
        ]
    }
}

impl<const N: usize> Seal<N> for ParamSnapshot<N> {
    fn seal(
        draft: &Draft<N>,
        rate: SampleRate,
        protect: &ProtectSettings,
        generation: u64,
    ) -> Result<Self, UnitError> {
        // Every band is designed, even when bypassed, so a bad band is
        // reported at once rather than when bypass is switched off.
        let mut coeffs = [UNITY; N];
        for (c, band) in coeffs.iter_mut().zip(&draft.bands) {
            if let Some(spec) = band {
                *c = Matched::design(spec, rate)?;
            }
        }
        let mut gain = draft.preamp.to_linear();
        let mut layers = LayerSettings::design(&draft.layers, rate)?;
        let mut lift = Decibels(validate(draft.lift.0, Decibels::NAME, 0.0, LIFT_MAX.0)?);
        let mut bass_shelf = BassShelf {
            corner: Hertz(validate(
                draft.bass_shelf.corner.0,
                Hertz::NAME,
                BASS_CORNER_MIN,
                BASS_CORNER_MAX,
            )?),
            gain: Decibels(validate(
                draft.bass_shelf.gain.0,
                Decibels::NAME,
                0.0,
                BASS_MAX.0,
            )?),
        };
        if draft.bypass {
            coeffs = [UNITY; N];
            gain = LinearGain::UNITY;
            layers = LayerSettings::OFF;
            lift = Decibels::ZERO;
            bass_shelf.gain = Decibels::ZERO;
        }
        Ok(Self {
            generation,
            rate,
            coeffs,
            gain,
            ceiling: boost_ceiling(&coeffs, gain, rate, protect.max_boost),
            protect: *protect,
            floor: floor_coeffs(protect.floor, rate),
            layers,
            bass_shelf,
            lift,
            bypass: draft.bypass,
            transition: draft.transition,
            draft: *draft,
        })
    }

    fn generation(&self) -> u64 {
        self.generation
    }
}
