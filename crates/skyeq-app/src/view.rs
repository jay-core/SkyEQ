//! View-models (concept card P1-9; layout in docs/07 and cards UI-1 … UI-3).
//!
//! One plain struct per part of the window. The UI displays them and nothing
//! else; it computes no sound-related value of its own. Each is projected
//! from the session plus the live inputs (solution, meters, devices).

use skyeq_backend_api::DeviceInfo;
use skyeq_core::filter::FilterKind;
use skyeq_core::processor::Report;
use skyeq_core::units::{Dbfs, Decibels, Hertz, Percent, Q, SampleRate, Unit};
use skyeq_engine::device::DeviceProfile;
use skyeq_engine::layout::Region;
use skyeq_engine::preset::{Curve, PresetKind};
use skyeq_engine::solver::{GRID_POINTS, Solution};

use crate::command::{Editor, Macro, MacroValue, Module};
use crate::state::AbSide;

/// What the projections read besides the session.
#[derive(Clone, Debug, Default)]
pub struct LiveInputs {
    /// The latest render's solution and accuracy.
    pub solution: Option<Solution>,
    /// The latest meter report (stereo).
    pub report: Option<Report<2>>,
    /// Output devices now present.
    pub devices: Vec<DeviceInfo>,
    /// The output playing, if it limits the boost (card R-18).
    pub profile: Option<DeviceProfile>,
    /// How far the whole sound is turned down for the filters' boost, dB.
    pub turned_down: f64,
}

/// One graphic band on the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandRow {
    /// Index.
    pub index: usize,
    /// Exact centre.
    pub center: Hertz,
    /// Display label.
    pub label: &'static str,
    /// Region (colour).
    pub region: Region,
    /// What you set, held to the boost the output allows there.
    pub gain: Decibels,
    /// What the solver gave the band.
    pub solved: Decibels,
    /// Selected.
    pub selected: bool,
    /// In the linked region.
    pub linked: bool,
}

/// The EQ panel.
#[derive(Clone, Debug, PartialEq)]
pub struct EqPanelModel {
    /// Editor shown.
    pub editor: Editor,
    /// Bands (graphic editors); empty otherwise.
    pub bands: Vec<BandRow>,
    /// Achieved response on the solver grid, in dB.
    pub achieved: [f64; GRID_POINTS],
    /// Worst error of the achieved curve (shown as accuracy).
    pub accuracy: Decibels,
    /// Panel range, ± this many dB (12 or 24).
    pub range: Decibels,
    /// Bypassed: the curve greys and the panel says so.
    pub bypassed: bool,
    /// How far the whole sound is turned down because the filters add up to
    /// more boost than the output allows (card R-18).
    pub turned_down: Decibels,
}

/// One label on the frequency axis (UI-1: shown when bands are ≥ 38 px wide).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisLabel {
    /// Where.
    pub at: Hertz,
    /// Text.
    pub text: &'static str,
    /// A decade line (drawn stronger).
    pub decade: bool,
}

/// The band axis under the panel.
#[derive(Clone, Debug, PartialEq)]
pub struct BandAxisModel {
    /// Labels, low to high.
    pub labels: Vec<AxisLabel>,
}

/// The readout line under the panel; follows the editor (UI-3).
#[derive(Clone, Debug, PartialEq)]
pub enum ReadoutModel {
    /// Graphic: the selected band.
    Band {
        /// The band.
        band: BandRow,
        /// Achieved minus set, at its centre.
        error: Decibels,
        /// Its width.
        width: Q,
    },
    /// Parametric: the selected filter.
    Filter {
        /// Index.
        index: usize,
        /// Filters in all.
        count: usize,
        /// Kind.
        kind: FilterKind,
        /// Frequency.
        freq: Hertz,
        /// Gain (bell and shelves).
        gain: Option<Decibels>,
        /// Width.
        q: Q,
    },
    /// Spectrum: loudness and stereo meters.
    Meters {
        /// Short-term loudness, LUFS.
        short_term: Option<f64>,
        /// Momentary loudness, LUFS.
        momentary: Option<f64>,
        /// Integrated loudness, LUFS.
        integrated: Option<f64>,
        /// Output true peak.
        true_peak: Option<Dbfs>,
        /// Stereo correlation, −1 … +1.
        correlation: Option<f64>,
    },
    /// Simple: what the macros wrote, as filters.
    Simple {
        /// Each macro and its value.
        macros: Vec<(Macro, MacroValue)>,
    },
}

/// One output in the menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputRow {
    /// The device.
    pub device: DeviceInfo,
    /// SkyEQ's output now.
    pub active: bool,
}

/// One chain stage in the menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleRow {
    /// The stage.
    pub module: Module,
    /// On.
    pub on: bool,
    /// Can be switched (false only for Protect).
    pub switchable: bool,
    /// One-line value, e.g. `"31 bands"`.
    pub value: String,
}

/// One preset in the menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresetRow {
    /// Name.
    pub name: String,
    /// Kind.
    pub kind: PresetKind,
    /// Applied now.
    pub current: bool,
}

/// Device health in the menu (D11).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HealthModel {
    /// Speaker floor in use.
    pub floor: Option<Hertz>,
    /// Maximum boost allowed.
    pub max_boost: Decibels,
    /// How much of the allowed boost the curve uses.
    pub boost_used: Percent,
    /// Long-term guard level.
    pub long_term: Dbfs,
}

/// The menu (UI-3).
#[derive(Clone, Debug, PartialEq)]
pub struct MenuModel {
    /// Outputs.
    pub outputs: Vec<OutputRow>,
    /// Sound chain, in signal order.
    pub chain: Vec<ModuleRow>,
    /// Presets.
    pub presets: Vec<PresetRow>,
    /// Device health.
    pub health: HealthModel,
}

/// What Protect is doing, for the status bar (always on screen).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProtectStatus {
    /// Nothing acting.
    Idle,
    /// The boost ceiling is lowering the gain.
    Ceiling,
    /// The true-peak limiter is acting.
    Limiting,
    /// The long-term guard is acting.
    LongTerm,
    /// A fault: blocks are passing through unprocessed.
    Fault,
}

impl ProtectStatus {
    /// The deepest of Protect's three gains in `report`, or `Fault` if the
    /// block was passed through. A stage counts as acting below −0.1 dB.
    #[must_use]
    pub fn of<const C: usize>(report: &Report<C>) -> Self {
        if report.passthrough {
            return Self::Fault;
        }
        [
            (report.limiter.get(), Self::Limiting),
            (report.ceiling.get(), Self::Ceiling),
            (report.long_term.get(), Self::LongTerm),
        ]
        .into_iter()
        .filter(|(gain, _)| *gain < ACTING)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(Self::Idle, |(_, status)| status)
    }

    /// One line, as the tray panel and its tooltip show it.
    #[must_use]
    pub const fn line(self) -> &'static str {
        match self {
            Self::Idle => "Protect idle",
            Self::Ceiling => "Protect: boost ceiling",
            Self::Limiting => "Protect limiting",
            Self::LongTerm => "Protect: long-term guard",
            Self::Fault => "Protect: passing sound through",
        }
    }
}

/// −0.1 dB as a gain: below it a Protect stage counts as acting.
const ACTING: f64 = 0.988_553_094_656_938_9;

/// The status bar.
#[derive(Clone, Debug, PartialEq)]
pub struct StatusModel {
    /// Protect.
    pub protect: ProtectStatus,
    /// Output name.
    pub output: String,
    /// Stream rate, once a stream runs.
    pub rate: Option<SampleRate>,
    /// Added latency in milliseconds.
    pub latency_ms: f64,
    /// A or B.
    pub side: AbSide,
    /// True once the audio thread plays the latest change.
    pub in_sync: bool,
}

/// Projecting a session into a model.
pub trait Project<M> {
    /// The model for the current state and `live` inputs.
    fn project(&self, live: &LiveInputs) -> M;
}

/// Panel range below which ±12 dB is shown; above it, ±24 dB.
const NARROW_RANGE: f64 = 12.0;

impl Project<EqPanelModel> for crate::session::Session {
    fn project(&self, live: &LiveInputs) -> EqPanelModel {
        use crate::session::{Apply, Navigate};
        use skyeq_core::units::Unit;
        use skyeq_engine::layout::Bands;

        let state = self.state();
        let view = self.view_state();
        let solution = live.solution.as_ref();
        let bands: Vec<BandRow> = state.editor.layout().map_or_else(Vec::new, |layout| {
            let gains = live.profile.as_ref().map_or_else(
                || state.sound.graphic_gains(layout),
                |device| state.sound.played_gains(layout, device),
            );
            (0..layout.count())
                .filter_map(|i| layout.band(i))
                .map(|b| {
                    let set = gains.get(b.index).copied().unwrap_or(0.0);
                    let gain = Decibels::try_new(set).unwrap_or(Decibels::ZERO);
                    BandRow {
                        index: b.index,
                        center: b.center,
                        label: b.label,
                        region: b.region,
                        gain,
                        solved: solution
                            .and_then(|s| s.gains.get(b.index).copied())
                            .unwrap_or(gain),
                        selected: view.selected == b.index,
                        linked: view.linked == Some(b.region),
                    }
                })
                .collect()
        });
        let filters = match (&state.sound.curve, state.editor.layout()) {
            (Curve::Parametric(list), None) => list.as_slice(),
            _ => &[],
        };
        let wide = bands
            .iter()
            .map(|b| b.gain)
            .chain(filters.iter().map(|f| f.gain))
            .any(|gain| gain.get().abs() > NARROW_RANGE);
        let range = if wide {
            2.0 * NARROW_RANGE
        } else {
            NARROW_RANGE
        };
        EqPanelModel {
            editor: state.editor,
            bands,
            achieved: solution.map_or([0.0; GRID_POINTS], |s| s.achieved),
            accuracy: solution.map_or(Decibels::ZERO, |s| s.max_error),
            range: Decibels::try_new(range).unwrap_or(Decibels::ZERO),
            bypassed: state.bypass,
            turned_down: Decibels::try_new(live.turned_down).unwrap_or(Decibels::ZERO),
        }
    }
}
