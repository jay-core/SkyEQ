//! What the whole window shows beyond the EQ panel (card R-4): the
//! parametric filters, the Simple faders, the title row and the activity
//! log, each line in plain words.
//!
//! Like every model it is built from the session after each change and
//! never stored, so the window always shows the state you hear.

use std::time::SystemTime;

use skyeq_core::filter::{BandSpec, FilterKind};
use skyeq_core::units::{Decibels, Unit};
use skyeq_engine::layout::{Bands, Layout, Region};
use skyeq_engine::preset::Curve;
use skyeq_engine::render::RenderError;

use crate::command::{Command, CommandError, Editor, MAX_FILTERS, Macro, MacroValue, Module};
use crate::log::{Change, EntryId, History, Record};
use crate::session::{Apply, Navigate, Session};
use crate::state::{AbSide, State};
use crate::studio::StudioError;

/// One Simple fader.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MacroRow {
    /// Which macro.
    pub which: Macro,
    /// Its value: dB for the four EQ macros, percent for Space.
    pub value: f64,
    /// Whether this build does it: Space's room and width come with room
    /// space, in v2 (card R-6).
    pub ready: bool,
}

/// One line of the activity log.
#[derive(Clone, Debug, PartialEq)]
pub struct LogLine {
    /// Its identity, to return to it.
    pub id: EntryId,
    /// When.
    pub at: SystemTime,
    /// What happened, in plain words.
    pub text: String,
    /// The line whose state you hear now.
    pub current: bool,
    /// A change undo took back.
    pub undone: bool,
}

/// What the window shows beyond the EQ panel.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowModel {
    /// The editor open.
    pub editor: Editor,
    /// Parametric filters (empty in the graphic editors).
    pub filters: Vec<BandSpec>,
    /// The five Simple faders, in order.
    pub macros: Vec<MacroRow>,
    /// Selected band or filter.
    pub selected: usize,
    /// The region whose bands move together, if any.
    pub linked: Option<Region>,
    /// The preset loaded, if any.
    pub preset: Option<String>,
    /// Changed since it was loaded or saved.
    pub modified: bool,
    /// Gain before the curve.
    pub preamp: Decibels,
    /// A or B.
    pub side: AbSide,
    /// Undo is possible.
    pub can_undo: bool,
    /// Redo is possible.
    pub can_redo: bool,
    /// The newest [`LOG_SHOWN`] lines of the activity log, newest first.
    pub log: Vec<LogLine>,
}

/// Log lines the window shows. The log keeps
/// [`LOG_CAP`](crate::log::LOG_CAP) for undo; the window's model holds only
/// these, so it costs the same however long the session has run.
pub const LOG_SHOWN: usize = 60;

impl Session {
    /// The window's model for the current state.
    #[must_use]
    pub fn window(&self) -> WindowModel {
        let state = self.state();
        let view = self.view_state();
        let log = self.log();
        let undone = &log.undone;
        let current = log.current();
        let lines = log
            .entries()
            .iter()
            .rev()
            .take(LOG_SHOWN)
            .map(|entry| LogLine {
                id: entry.id,
                at: entry.at,
                text: describe_record(&entry.record),
                current: current == Some(entry.id),
                undone: undone.contains(&entry.id),
            })
            .collect();
        WindowModel {
            editor: state.editor,
            filters: match &state.sound.curve {
                Curve::Parametric(list) => list.clone(),
                Curve::Points(_) => Vec::new(),
            },
            macros: macro_rows(state),
            selected: view.selected,
            linked: view.linked,
            preset: state.sound.preset.clone(),
            modified: state.sound.modified,
            preamp: state.sound.preamp,
            side: state.side,
            can_undo: self.can_undo(),
            can_redo: self.can_redo(),
            log: lines,
        }
    }
}

/// The five faders: the value each macro was last set to, 0 if never.
fn macro_rows(state: &State) -> Vec<MacroRow> {
    let all = [
        Macro::Bass,
        Macro::Warmth,
        Macro::Clarity,
        Macro::Air,
        Macro::Space,
    ];
    all.into_iter()
        .map(|which| {
            let value = state.sound.macros.iter().find(|(m, _)| *m == which).map_or(
                0.0,
                |(_, v)| match v {
                    MacroValue::Gain(db) => db.get(),
                    MacroValue::Amount(p) => p.get(),
                },
            );
            MacroRow {
                which,
                value,
                ready: which != Macro::Space,
            }
        })
        .collect()
}

/// A gain as the window writes it: a sign, then the value (−3.0, +1.5, 0.0).
#[must_use]
pub fn db_text(db: f64, digits: usize) -> String {
    let text = format!("{:.*}", digits, db.abs());
    let zero = text.chars().all(|c| c == '0' || c == '.');
    let sign = if zero {
        ""
    } else if db < 0.0 {
        "−"
    } else {
        "+"
    };
    format!("{sign}{text}")
}

/// A frequency as the window writes it (63 Hz, 1 kHz, 12.5 kHz).
#[must_use]
pub fn hz_text(hz: f64) -> String {
    if hz >= 1_000.0 {
        let k = hz / 1_000.0;
        let text = if k >= 10.0 {
            format!("{k:.1}")
        } else {
            format!("{k:.2}")
        };
        let text = text.trim_end_matches('0').trim_end_matches('.');
        format!("{text} kHz")
    } else {
        format!("{hz:.0} Hz")
    }
}

/// One choice the window offers: its key, which the window's code uses,
/// and its name, which you read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Named<T> {
    /// The choice.
    pub value: T,
    /// Its key in the window's code.
    pub key: &'static str,
    /// Its name on screen.
    pub name: &'static str,
}

impl<T: Copy + PartialEq + 'static> Named<T> {
    /// The row of `table` for `value`.
    #[must_use]
    pub fn of(table: &'static [Self], value: T) -> Option<&'static Self> {
        table.iter().find(|row| row.value == value)
    }

    /// The choice `key` names in `table`.
    #[must_use]
    pub fn keyed(table: &'static [Self], key: &str) -> Option<T> {
        table.iter().find(|row| row.key == key).map(|row| row.value)
    }
}

/// The editors, in the order of their tabs.
pub const EDITORS: [Named<Editor>; 5] = [
    Named {
        value: Editor::Simple,
        key: "simple",
        name: "Simple",
    },
    Named {
        value: Editor::Graphic12,
        key: "g12",
        name: "Graphic 12",
    },
    Named {
        value: Editor::Graphic31,
        key: "g31",
        name: "Graphic 31",
    },
    Named {
        value: Editor::Parametric,
        key: "param",
        name: "Parametric",
    },
    Named {
        value: Editor::Spectrum,
        key: "spectrum",
        name: "Spectrum",
    },
];

/// The filter kinds, in the order the Parametric editor lists them.
pub const KINDS: [Named<FilterKind>; 6] = [
    Named {
        value: FilterKind::Bell,
        key: "pk",
        name: "Bell",
    },
    Named {
        value: FilterKind::LowShelf,
        key: "ls",
        name: "Low shelf",
    },
    Named {
        value: FilterKind::HighShelf,
        key: "hs",
        name: "High shelf",
    },
    Named {
        value: FilterKind::HighPass,
        key: "hp",
        name: "High-pass",
    },
    Named {
        value: FilterKind::LowPass,
        key: "lp",
        name: "Low-pass",
    },
    Named {
        value: FilterKind::Notch,
        key: "nt",
        name: "Notch",
    },
];

/// An editor's name on its tab.
#[must_use]
pub fn editor_name(editor: Editor) -> &'static str {
    Named::of(&EDITORS, editor).map_or("", |row| row.name)
}

/// A macro's name on its fader.
#[must_use]
pub const fn macro_name(which: Macro) -> &'static str {
    match which {
        Macro::Bass => "Bass",
        Macro::Warmth => "Warmth",
        Macro::Clarity => "Clarity",
        Macro::Air => "Air",
        Macro::Space => "Space",
    }
}

/// A filter kind's name in the Parametric editor.
#[must_use]
pub fn kind_name(kind: FilterKind) -> &'static str {
    Named::of(&KINDS, kind).map_or("", |row| row.name)
}

/// A chain stage's name in the menu.
#[must_use]
pub const fn module_name(module: Module) -> &'static str {
    match module {
        Module::Preamp => "Preamp",
        Module::Eq => "EQ",
        Module::Bass => "Bass",
        Module::Dynamics => "Dynamics",
        Module::Space => "Space",
        Module::Stereo => "Stereo",
        Module::Protect => "Protect",
    }
}

/// One log line in plain words.
fn describe_record(record: &Record) -> String {
    match record {
        Record::Change(change) => describe(change),
        Record::Fault(fault) => format!("Fault caught on the audio thread: {fault:?}"),
        Record::Device(event) => format!("Output event: {event:?}"),
    }
}

/// A change in plain words, read against the state it started from.
#[must_use]
pub fn describe(change: &Change) -> String {
    let label = |band: usize| {
        change
            .before
            .editor
            .layout()
            .and_then(|layout: Layout| layout.band(band))
            .map_or_else(|| format!("band {}", band + 1), |b| hz_text(b.center.get()))
    };
    let filter = |spec: &BandSpec| {
        format!(
            "{} at {}, {} dB, Q {:.2}",
            kind_name(spec.kind),
            hz_text(spec.freq.get()),
            db_text(spec.gain.get(), 1),
            spec.q.get()
        )
    };
    match &change.command {
        Command::SetGain { band, gain } => {
            format!("{} set to {} dB", label(*band), db_text(gain.get(), 1))
        }
        Command::Nudge { band, by } => {
            format!("{} moved {} dB", label(*band), db_text(by.get(), 2))
        }
        Command::Draw { gains } => match gains.as_slice() {
            [(band, gain)] => format!("{} set to {} dB", label(*band), db_text(gain.get(), 1)),
            _ => format!("{} bands drawn", gains.len()),
        },
        Command::Flatten => "Flattened".to_owned(),
        Command::SetFilter { index, spec } => format!("Filter {}: {}", index + 1, filter(spec)),
        Command::AddFilter(spec) => format!("Filter added: {}", filter(spec)),
        Command::RemoveFilter { index } => format!("Filter {} removed", index + 1),
        Command::SetMacro { which, value } => match value {
            MacroValue::Gain(db) => format!("{} {} dB", macro_name(*which), db_text(db.get(), 1)),
            MacroValue::Amount(p) => format!("{} {:.0}%", macro_name(*which), p.get()),
        },
        Command::ApplyPreset(preset) => format!("Preset {}", preset.name),
        Command::OutputSound { output, .. } => format!("Output {output}: its own sound is back"),
        Command::SetEditor(editor) => format!("Editor {}", editor_name(*editor)),
        Command::ToParametric(list) => format!(
            "Editor Parametric: {} filters, the same sound as the bands",
            list.len()
        ),
        Command::SetPreamp(db) => format!("Preamp {:+.1} dB", db.get()),
        Command::ToggleModule(module) => format!("{} switched", module_name(*module)),
        Command::SetOutput(id) => format!("Output {}", id.0),
        Command::Bypass(on) => if *on { "Bypass on" } else { "Bypass off" }.to_owned(),
        Command::SwitchAb => match change.after.side {
            AbSide::A => "Switched to A".to_owned(),
            AbSide::B => "Switched to B".to_owned(),
        },
        Command::Restore { entry } => format!("Went back to line {}", entry.0),
        Command::Undo => "Undo".to_owned(),
        Command::Redo => "Redo".to_owned(),
    }
}

/// Why an action was refused, in plain words for the status line.
#[must_use]
pub fn refusal(error: &StudioError) -> String {
    match error {
        StudioError::Command(e) => match e {
            CommandError::NoSuchBand(i) => format!("There is no band {} here", i + 1),
            CommandError::NoSuchFilter(i) => format!("There is no filter {}", i + 1),
            CommandError::TooManyFilters => {
                format!("Parametric holds {MAX_FILTERS} filters at most: remove one first")
            }
            CommandError::ProtectAlwaysOn => {
                "Protect stays on: it keeps your speakers safe".to_owned()
            }
            CommandError::NoSuchEntry(_) => "That activity line is no longer kept".to_owned(),
            CommandError::NothingToUndo => "Nothing to undo or redo".to_owned(),
            CommandError::WrongEditor(editor) => {
                format!("That does not apply in {}", editor_name(*editor))
            }
            CommandError::Unsupported => "Not in this version yet".to_owned(),
        },
        StudioError::Render(e) => match e {
            RenderError::Unit(_) => "A band is beyond what this sample rate can play".to_owned(),
            RenderError::TooManyBands { needed, available } => {
                format!("{needed} bands are needed; the chain has {available}")
            }
            RenderError::Target(_) => "The curve could not be read".to_owned(),
            RenderError::NotParametric => {
                "A drawn curve has no filters to edit; use a graphic editor".to_owned()
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: SystemTime = SystemTime::UNIX_EPOCH;

    fn db(x: f64) -> Decibels {
        Decibels::try_new(x).unwrap()
    }

    #[test]
    fn every_editor_and_filter_kind_has_one_key_and_a_name() {
        for kind in FilterKind::ALL {
            let row = Named::of(&KINDS, kind).unwrap();
            assert_eq!(Named::keyed(&KINDS, row.key), Some(kind));
            assert_eq!(kind_name(kind), row.name);
        }
        for row in EDITORS {
            assert_eq!(Named::keyed(&EDITORS, row.key), Some(row.value));
            assert_eq!(editor_name(row.value), row.name);
        }
        assert_eq!(Named::keyed(&KINDS, "xx"), None);
    }

    #[test]
    fn numbers_read_the_way_the_window_writes_them() {
        assert_eq!(db_text(-3.0, 1), "−3.0");
        assert_eq!(db_text(1.25, 2), "+1.25");
        assert_eq!(db_text(-0.04, 1), "0.0");
        assert_eq!(hz_text(63.0), "63 Hz");
        assert_eq!(hz_text(1_000.0), "1 kHz");
        assert_eq!(hz_text(1_250.0), "1.25 kHz");
        assert_eq!(hz_text(12_500.0), "12.5 kHz");
        assert_eq!(hz_text(20_000.0), "20 kHz");
    }

    #[test]
    fn the_log_reads_newest_first_and_marks_undo() {
        let mut s = Session::new(State::start());
        s.apply(
            Command::SetGain {
                band: 17,
                gain: db(-3.0),
            },
            T,
        )
        .unwrap();
        s.apply(Command::Bypass(true), T).unwrap();
        s.apply(Command::Undo, T).unwrap();
        let w = s.window();
        let text: Vec<&str> = w.log.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(text, ["Undo", "Bypass on", "1 kHz set to −3.0 dB"]);
        assert!(w.log[1].undone, "the bypass was taken back");
        assert!(!w.log[2].undone);
        assert!(w.can_redo);
        assert_eq!(w.macros.len(), 5);
        assert!(!w.macros[4].ready, "Space is v2");
    }

    #[test]
    fn refusals_read_as_plain_words() {
        let full = refusal(&StudioError::Command(CommandError::TooManyFilters));
        assert_eq!(
            full,
            "Parametric holds 31 filters at most: remove one first"
        );
        let band = refusal(&StudioError::Command(CommandError::NoSuchBand(31)));
        assert_eq!(band, "There is no band 32 here");
        let render = refusal(&StudioError::Render(RenderError::TooManyBands {
            needed: 40,
            available: 31,
        }));
        assert!(!render.contains('{') && !render.contains("Render"));
    }
}
