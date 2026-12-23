//! State (concept card P1-9).
//!
//! [`State`] is what commands change: the sound and the output. It is small
//! and cloned whole into each log entry, which makes undo exact.
//! [`ViewState`] is what the UI only looks at (selection, menu open, focus
//! mode): it changes through [`ViewAction`]s, is not logged, and never
//! changes the sound.

use skyeq_backend_api::DeviceId;
use skyeq_core::filter::BandSpec;
use skyeq_core::units::{Decibels, Unit};
use skyeq_engine::device::DeviceProfile;
use skyeq_engine::layout::{Bands, Layout, Region};
use skyeq_engine::preset::{Curve, Meta, Preset, PresetKind, SCHEMA_VERSION, SimLayers};
use skyeq_engine::target::{Evaluate, Point};

use crate::command::{Editor, GAIN_LIMIT, Macro, MacroValue, Module};

/// Which side of A/B is playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AbSide {
    /// A.
    A,
    /// B.
    B,
}

/// One complete sound: what A and B each hold.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    /// The working curve.
    pub curve: Curve,
    /// Gain before the curve, 0 dB or below (an imported preset's preamp).
    pub preamp: Decibels,
    /// Name of the preset it started from, if any.
    pub preset: Option<String>,
    /// True once changed since the preset was applied.
    pub modified: bool,
    /// Simple macro values.
    pub macros: Vec<(Macro, MacroValue)>,
    /// Chain stages that are on. Protect is always in this list.
    pub modules: Vec<Module>,
    /// The simulation layers of the preset it started from (card R-6). They
    /// stay while the curve is edited, and go when it is flattened.
    pub sim: Option<SimLayers>,
}

/// Everything commands change.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// The sound playing.
    pub sound: Sound,
    /// The other A/B side, once there is one.
    pub other: Option<Box<Sound>>,
    /// Which side is playing.
    pub side: AbSide,
    /// The editor shown (it decides 12 / 31 / parametric rendering).
    pub editor: Editor,
    /// Output device; `None` = the system default.
    pub output: Option<DeviceId>,
    /// Bypass.
    pub bypass: bool,
    /// The graphic curve Parametric's filters were fitted to, if it was
    /// opened on one.
    pub fitted: Option<Fitted>,
}

/// A graphic curve and the filters fitted to it when Parametric opened.
/// While the filters are unchanged, a graphic editor opened again shows the
/// curve itself, not the fit read back at the band centres, which can land a
/// little off (+12.2 dB for +12) and double the scale.
#[derive(Clone, Debug, PartialEq)]
pub struct Fitted {
    /// The graphic curve.
    pub graphic: Curve,
    /// The filters fitted to it.
    pub filters: Vec<BandSpec>,
}

impl Sound {
    /// Flat on `layout`: 0 dB at every centre, no preset, EQ and Protect on.
    #[must_use]
    pub fn flat(layout: Layout) -> Self {
        Self {
            curve: graphic_curve(layout, &[]),
            preamp: Decibels::ZERO,
            preset: None,
            modified: false,
            macros: Vec::new(),
            modules: vec![Module::Eq, Module::Protect],
            sim: None,
        }
    }

    /// This sound as one of your presets, called `name`.
    #[must_use]
    pub fn to_preset(&self, name: &str) -> Preset {
        Preset {
            schema_version: SCHEMA_VERSION,
            name: name.to_owned(),
            kind: PresetKind::Yours,
            curve: self.curve.clone(),
            preamp: self.preamp,
            sim: self.sim.clone(),
            meta: Meta::default(),
        }
    }

    /// The gain of each band of `layout` that this sound's curve asks for:
    /// the curve read at the band centres.
    #[must_use]
    pub fn graphic_gains(&self, layout: Layout) -> Vec<f64> {
        (0..layout.count())
            .filter_map(|i| layout.band(i))
            .map(|b| self.curve.db_at(b.center))
            .collect()
    }

    /// The gain of each band of `layout` as `device` plays it: what the
    /// curve asks for, held to the boost the device allows there with this
    /// sound's preamp (card R-18). The sound keeps its own values, for an
    /// output that allows them.
    #[must_use]
    pub fn played_gains(&self, layout: Layout, device: &DeviceProfile) -> Vec<f64> {
        (0..layout.count())
            .filter_map(|i| layout.band(i))
            .map(|b| {
                let most = device.most_at(b.center) - self.preamp.get();
                self.curve.db_at(b.center).min(most)
            })
            .collect()
    }
}

/// A points curve with `gains` at the centres of `layout` (missing gains are
/// 0 dB; each is clamped to ±[`GAIN_LIMIT`]).
#[must_use]
pub fn graphic_curve(layout: Layout, gains: &[f64]) -> Curve {
    let points = (0..layout.count())
        .filter_map(|i| layout.band(i))
        .map(|b| {
            let g = gains.get(b.index).copied().unwrap_or(0.0);
            Point {
                freq: b.center,
                gain: Decibels::try_new(g.clamp(-GAIN_LIMIT, GAIN_LIMIT)).unwrap_or(Decibels::ZERO),
            }
        })
        .collect();
    Curve::Points(points)
}

impl State {
    /// Where a session starts: flat on Graphic 31, side A, system output,
    /// not bypassed.
    #[must_use]
    pub fn start() -> Self {
        Self {
            sound: Sound::flat(Layout::Bands31),
            other: None,
            side: AbSide::A,
            editor: Editor::Graphic31,
            output: None,
            bypass: false,
            fitted: None,
        }
    }
}

/// What only the UI looks at.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ViewState {
    /// Selected band (graphic) or filter (parametric).
    pub selected: usize,
    /// Linked region, if a region chip is on.
    pub linked: Option<Region>,
    /// Fine mode (Shift held): 0.01 dB steps.
    pub fine: bool,
    /// The menu is open.
    pub menu_open: bool,
    /// Focus mode: title row and readout hidden.
    pub focus: bool,
}

/// Changes to the view state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewAction {
    /// Select a band or filter.
    Select(usize),
    /// Link a region, or unlink.
    Link(Option<Region>),
    /// Fine mode on or off.
    Fine(bool),
    /// Open or close the menu.
    Menu(bool),
    /// Focus mode on or off.
    Focus(bool),
}
