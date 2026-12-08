//! The editors' calls (card R-4): switching editor, the region link,
//! Parametric's filters, Simple's macros and returning to a log line. Each
//! turns one QML call into one `skyeq-app` command; nothing is computed here.

use core::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use skyeq_app::command::{Command, Editor, Macro, MacroValue};
use skyeq_app::log::EntryId;
use skyeq_app::state::ViewAction;
use skyeq_app::window::{EDITORS, KINDS, Named};
use skyeq_core::filter::{BandSpec, FilterKind};
use skyeq_core::units::{Decibels, Hertz, Percent, Q, Unit};
use skyeq_engine::layout::Region;

use crate::bridge::qobject;
use crate::panel::index;

/// The editor a tab's key names.
pub(crate) fn editor_of(key: &str) -> Option<Editor> {
    Named::keyed(&EDITORS, key)
}

/// A tab's key.
pub(crate) fn editor_key(editor: Editor) -> &'static str {
    Named::of(&EDITORS, editor).map_or("", |row| row.key)
}

/// The filter kind a key names.
fn kind_of(key: &str) -> Option<FilterKind> {
    Named::keyed(&KINDS, key)
}

/// A filter kind's key.
pub(crate) fn kind_key(kind: FilterKind) -> &'static str {
    Named::of(&KINDS, kind).map_or("", |row| row.key)
}

/// The region a chip names; "All" and anything else unlink.
fn region_of(name: &str) -> Option<Region> {
    match name {
        "Low" => Some(Region::Low),
        "Body" => Some(Region::Body),
        "Presence" => Some(Region::Presence),
        "Air" => Some(Region::Air),
        _ => None,
    }
}

/// Parametric's limits: the audible band, the panel's widest range, and
/// widths from very broad to a narrow notch.
const FILTER_HZ: (f64, f64) = (16.0, 22_000.0);
/// Gain limits, dB.
const FILTER_DB: (f64, f64) = (-24.0, 24.0);
/// Width limits.
const FILTER_Q: (f64, f64) = (0.3, 12.0);

/// `value` inside `limits`; NaN takes the lower limit.
fn within(value: f64, limits: (f64, f64)) -> f64 {
    if value.is_nan() {
        limits.0
    } else {
        value.clamp(limits.0, limits.1)
    }
}

/// A filter from QML's numbers, held inside Parametric's limits.
fn filter(kind: &QString, hz: f64, db: f64, q: f64) -> Option<BandSpec> {
    Some(BandSpec {
        kind: kind_of(&String::from(kind))?,
        freq: Hertz::try_new(within(hz, FILTER_HZ)).ok()?,
        gain: Decibels::try_new(within(db, FILTER_DB)).ok()?,
        q: Q::try_new(within(q, FILTER_Q)).ok()?,
    })
}

/// The five faders, in order.
const MACROS: [Macro; 5] = [
    Macro::Bass,
    Macro::Warmth,
    Macro::Clarity,
    Macro::Air,
    Macro::Space,
];

/// Simple's EQ faders reach ± this many dB.
const MACRO_DB: f64 = 12.0;

impl qobject::EqPanel {
    pub(crate) fn set_editor(self: Pin<&mut Self>, key: &QString) {
        if let Some(editor) = editor_of(&String::from(key)) {
            self.run(Command::SetEditor(editor));
        }
    }

    pub(crate) fn link(mut self: Pin<&mut Self>, region: &QString) {
        let region = region_of(&String::from(region));
        self.as_mut()
            .rust_mut()
            .studio
            .view(ViewAction::Link(region));
        self.refresh();
    }

    pub(crate) fn set_filter(
        self: Pin<&mut Self>,
        i: i32,
        kind: &QString,
        hz: f64,
        db: f64,
        q: f64,
    ) {
        if let Some(spec) = filter(kind, hz, db, q) {
            self.run(Command::SetFilter {
                index: index(i),
                spec,
            });
        }
    }

    pub(crate) fn add_filter(mut self: Pin<&mut Self>, kind: &QString, hz: f64, db: f64, q: f64) {
        let Some(spec) = filter(kind, hz, db, q) else {
            return;
        };
        if self.as_mut().run(Command::AddFilter(spec)) {
            let last = self.rust().studio.session().window().filters.len();
            self.as_mut()
                .rust_mut()
                .studio
                .view(ViewAction::Select(last.saturating_sub(1)));
            self.refresh();
        }
    }

    pub(crate) fn remove_filter(self: Pin<&mut Self>, i: i32) {
        self.run(Command::RemoveFilter { index: index(i) });
    }

    pub(crate) fn set_macro(self: Pin<&mut Self>, i: i32, value: f64) {
        let Some(&which) = MACROS.get(index(i)) else {
            return;
        };
        let value = if which == Macro::Space {
            Percent::try_new(within(value, (0.0, 100.0))).map(MacroValue::Amount)
        } else {
            Decibels::try_new(within(value, (-MACRO_DB, MACRO_DB))).map(MacroValue::Gain)
        };
        if let Ok(value) = value {
            self.run(Command::SetMacro { which, value });
        }
    }

    pub(crate) fn restore(self: Pin<&mut Self>, entry: i32) {
        if let Ok(id) = u64::try_from(entry) {
            self.run(Command::Restore { entry: EntryId(id) });
        }
    }
}
