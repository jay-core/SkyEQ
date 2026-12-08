//! Commands (concept card P1-9).
//!
//! Every user action that changes the sound or the output is one
//! [`Command`]. There is no other way to change them, so there is one place
//! to validate, log and undo, and a recorded list of commands replays to the
//! same state and the same sound.

use skyeq_backend_api::DeviceId;
use skyeq_core::filter::{BandSpec, FilterKind};
use skyeq_core::params::Transition;
use skyeq_core::units::{Decibels, Hertz, Percent, Q, Unit};
use skyeq_engine::layout::Layout;
use skyeq_engine::preset::Preset;
use skyeq_engine::render::Realization;

use crate::log::EntryId;
use crate::state::Sound;

/// The five editors (title-row tabs).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Editor {
    /// Five macros.
    Simple,
    /// 12-band graphic.
    Graphic12,
    /// 31-band graphic.
    Graphic31,
    /// Filters you place.
    Parametric,
    /// Analyzer view over the curve (edits as Graphic 31).
    Spectrum,
}

/// The stages of the sound chain, in signal order (menu → Sound chain).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Module {
    /// Gain before the EQ.
    Preamp,
    /// The equalizer.
    Eq,
    /// Bass extension.
    Bass,
    /// Dynamics.
    Dynamics,
    /// Space.
    Space,
    /// Stereo width.
    Stereo,
    /// Protect. Always on: a command to turn it off is refused.
    Protect,
}

/// The five Simple macros.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Macro {
    /// Low shelf, 40–160 Hz.
    Bass,
    /// Body, 200–500 Hz.
    Warmth,
    /// Voices, 2–4 kHz.
    Clarity,
    /// High shelf above 10 kHz.
    Air,
    /// Room size and stage width.
    Space,
}

/// A macro's value: a gain for the four EQ macros, an amount for Space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MacroValue {
    /// Bass, Warmth, Clarity, Air.
    Gain(Decibels),
    /// Space.
    Amount(Percent),
}

/// One user action.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Sets one graphic band.
    SetGain {
        /// Band index in the current layout.
        band: usize,
        /// New gain.
        gain: Decibels,
    },
    /// Moves one graphic band by a step (keys, wheel, readout buttons).
    Nudge {
        /// Band index.
        band: usize,
        /// Step.
        by: Decibels,
    },
    /// Sets several graphic bands at once (drawing across the panel, or a
    /// linked region drag). One entry in the log.
    Draw {
        /// `(band, gain)` pairs.
        gains: Vec<(usize, Decibels)>,
    },
    /// Every band to 0 dB.
    Flatten,
    /// Changes one parametric filter.
    SetFilter {
        /// Filter index.
        index: usize,
        /// New filter.
        spec: BandSpec,
    },
    /// Adds a parametric filter.
    AddFilter(BandSpec),
    /// Removes a parametric filter.
    RemoveFilter {
        /// Filter index.
        index: usize,
    },
    /// Sets a Simple macro.
    SetMacro {
        /// Which.
        which: Macro,
        /// Value.
        value: MacroValue,
    },
    /// Loads a preset. The whole preset is kept in the command, so replay
    /// does not depend on files.
    ApplyPreset(Box<Preset>),
    /// The output playing changed, and the sound you last had on it comes
    /// back: its curve, preamp and preset name (card R-3). Your chain stages
    /// stay as they are.
    OutputSound {
        /// The output's identity.
        output: String,
        /// The sound remembered for it.
        sound: Box<Sound>,
    },
    /// Switches editor. The curve is kept as it is and the new layout reads
    /// it at its own centres, so switching 31 → 12 → 31 loses nothing; the
    /// curve is re-sampled at the centres only when you then move a band.
    /// A graphic curve cannot enter Parametric as it is: the studio sends
    /// [`Command::ToParametric`] instead.
    SetEditor(Editor),
    /// Switches to Parametric with `filters` in place of a graphic curve:
    /// the bells the solver gave its bands, so the sound does not change.
    ToParametric(Vec<BandSpec>),
    /// Sets the sound's preamp, −12 to 0 dB (card R-14: the Preamp dial's
    /// lower half; its upper half, Lift, is the output's).
    SetPreamp(Decibels),
    /// Turns a chain stage on or off.
    ToggleModule(Module),
    /// Chooses the output device.
    SetOutput(DeviceId),
    /// Bypass on or off (a click-free crossfade; Protect stays on).
    Bypass(bool),
    /// Swaps A and B.
    SwitchAb,
    /// Returns to the state after a log entry (clicking a line in the log).
    /// Itself logged, so no history is lost.
    Restore {
        /// The entry to return to.
        entry: EntryId,
    },
    /// Returns to the state before the last change still in effect. Logged.
    Undo,
    /// Puts back the last change undone. Logged.
    Redo,
}

/// Largest graphic band gain, ± this many dB (the widest panel range). Gains
/// beyond it are clamped, never refused, so a drag past the edge stays put.
pub const GAIN_LIMIT: f64 = 24.0;

/// Most parametric filters: the chain's sections.
pub const MAX_FILTERS: usize = 31;

impl Editor {
    /// The graphic layout this editor edits, or `None` (Parametric). Simple
    /// writes its macros onto the 31 bands, so switching to Graphic 31 shows
    /// exactly what it did.
    #[must_use]
    pub const fn layout(self) -> Option<Layout> {
        match self {
            Self::Graphic12 => Some(Layout::Bands12),
            Self::Graphic31 | Self::Spectrum | Self::Simple => Some(Layout::Bands31),
            Self::Parametric => None,
        }
    }

    /// How this editor's curve becomes bands.
    #[must_use]
    pub const fn realization(self) -> Realization {
        match self.layout() {
            Some(layout) => Realization::Graphic(layout),
            None => Realization::Parametric,
        }
    }
}

impl Macro {
    /// The four EQ macros, in fader order.
    pub const EQ: [Self; 4] = [Self::Bass, Self::Warmth, Self::Clarity, Self::Air];

    /// The filter this macro sets at `gain`; `None` for Space, which is not
    /// an EQ shape.
    #[must_use]
    pub fn filter(self, gain: Decibels) -> Option<BandSpec> {
        let (kind, hz, q) = match self {
            Self::Bass => (FilterKind::LowShelf, 100.0, 0.7),
            Self::Warmth => (FilterKind::Bell, 300.0, 0.8),
            Self::Clarity => (FilterKind::Bell, 3_000.0, 0.9),
            Self::Air => (FilterKind::HighShelf, 10_000.0, 0.7),
            Self::Space => return None,
        };
        Some(BandSpec {
            kind,
            freq: Hertz::try_new(hz).ok()?,
            gain,
            q: Q::try_new(q).ok()?,
        })
    }
}

impl Command {
    /// How the sound moves to the new state: a glide for a band moving, a
    /// crossfade for anything that swaps the whole curve.
    #[must_use]
    pub const fn transition(&self) -> Transition {
        match self {
            Self::SetGain { .. }
            | Self::Nudge { .. }
            | Self::Draw { .. }
            | Self::SetFilter { .. }
            | Self::SetMacro { .. } => Transition::Glide,
            _ => Transition::Crossfade,
        }
    }
}

/// Why a command was refused. The state is unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandError {
    /// No such band in the current layout.
    NoSuchBand(usize),
    /// No such parametric filter.
    NoSuchFilter(usize),
    /// Parametric already has the most filters the chain holds.
    TooManyFilters,
    /// Protect cannot be turned off.
    ProtectAlwaysOn,
    /// No such log entry (or it was trimmed).
    NoSuchEntry(EntryId),
    /// Nothing to undo or redo.
    NothingToUndo,
    /// The command does not apply to the current editor (e.g. `SetFilter`
    /// in Graphic 31).
    WrongEditor(Editor),
    /// This build does not do this yet (its concept card is not
    /// implemented). Refused rather than faked.
    Unsupported,
}
