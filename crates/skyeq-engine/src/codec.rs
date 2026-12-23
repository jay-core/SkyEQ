//! Reading and writing presets (concept card P1-7).
//!
//! One [`PresetCodec`] per format. Parsing is **strict**: a required key
//! missing, an unknown key, or a number outside its unit's range fails the
//! whole file at load time, with the place and the reason. A bad file never
//! reaches the audio. Every codec has round-trip tests: read → write → read
//! gives an equal preset (SkyEQ TOML keeps everything; the other formats keep
//! the curve and the preamp, which is all they can hold).
//!
//! Imported filters are read as what they mean (the analog shape their
//! frequency, gain and Q describe), which SkyEQ's matched design plays without
//! the high-frequency cramping of the textbook design (E1).

use core::fmt;

use skyeq_core::units::{Decibels, Unit, UnitError};

use crate::preset::{Curve, Meta, Preset, PresetKind, SCHEMA_VERSION};

mod apo;
mod csv;
mod native;
#[cfg(test)]
mod tests;

/// The formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    /// SkyEQ's own TOML (`.skyeq.toml`). Lossless.
    SkyEq,
    /// Equalizer APO configuration (`Filter:` and `GraphicEQ:` lines).
    EqualizerApo,
    /// AutoEQ parametric (`ParametricEQ.txt`).
    AutoEqParametric,
    /// AutoEQ graphic (`GraphicEQ.txt`).
    AutoEqGraphic,
    /// Two columns: Hz, dB (or AutoEQ's full CSV, by its column names).
    Csv,
}

/// Why a file was refused. Every variant says where.
#[derive(Clone, Debug, PartialEq)]
pub enum CodecError {
    /// Not valid syntax for the format.
    Syntax {
        /// 1-based line.
        line: u32,
        /// What is wrong.
        message: String,
    },
    /// A required key is missing.
    Missing {
        /// Dotted path, e.g. `curve.points`.
        path: String,
    },
    /// A key the schema does not have.
    Unknown {
        /// Dotted path.
        path: String,
    },
    /// A value of the wrong kind, e.g. text where a number belongs (added in
    /// 0.3).
    WrongType {
        /// Dotted path.
        path: String,
        /// What belongs there.
        expected: &'static str,
    },
    /// A number outside its unit's range.
    Unit {
        /// Dotted path.
        path: String,
        /// The unit's own error, with its limits.
        error: UnitError,
    },
    /// A schema version newer than this build reads.
    TooNew {
        /// Version in the file.
        found: u32,
        /// Newest version this build reads.
        supported: u32,
    },
    /// The preset uses something this format cannot express (e.g. a
    /// simulation layer in an Equalizer APO file).
    CannotExpress {
        /// What.
        what: String,
    },
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax { line, message } => write!(f, "line {line}: {message}"),
            Self::Missing { path } => write!(f, "{path} is missing"),
            Self::Unknown { path } => write!(f, "{path} is not a SkyEQ preset key"),
            Self::WrongType { path, expected } => write!(f, "{path} must be {expected}"),
            Self::Unit { path, error } => write!(f, "{path}: {}", unit_text(error)),
            Self::TooNew { found, supported } => write!(
                f,
                "made by a newer SkyEQ (schema {found}); this one reads up to {supported}"
            ),
            Self::CannotExpress { what } => write!(f, "this format cannot hold {what}"),
        }
    }
}

/// A unit error in plain words.
fn unit_text(error: &UnitError) -> String {
    match *error {
        UnitError::NotFinite { unit } => format!("not a finite number of {unit}"),
        UnitError::OutOfRange {
            unit,
            value,
            min,
            max,
        } => format!("{value} {unit} is outside {min} … {max} {unit}"),
        UnitError::AboveNyquist { hz, limit } => {
            format!("{hz} Hz is above the {limit} Hz this sample rate allows")
        }
    }
}

/// One format's reader and writer.
pub trait PresetCodec {
    /// The format.
    const FORMAT: Format;

    /// Reads a preset. Formats without a name give an empty name; the
    /// caller names it (see [`import`]).
    ///
    /// # Errors
    /// [`CodecError`] for any problem; nothing is partly read.
    fn decode(&self, text: &str) -> Result<Preset, CodecError>;

    /// Writes a preset.
    ///
    /// # Errors
    /// [`CodecError::CannotExpress`] if the format cannot hold part of it.
    fn encode(&self, preset: &Preset) -> Result<String, CodecError>;
}

/// SkyEQ TOML.
#[derive(Clone, Copy, Debug, Default)]
pub struct SkyEqToml;

/// Equalizer APO.
#[derive(Clone, Copy, Debug, Default)]
pub struct EqualizerApo;

/// AutoEQ parametric.
#[derive(Clone, Copy, Debug, Default)]
pub struct AutoEqParametric;

/// AutoEQ graphic.
#[derive(Clone, Copy, Debug, Default)]
pub struct AutoEqGraphic;

/// CSV.
#[derive(Clone, Copy, Debug, Default)]
pub struct Csv;

impl PresetCodec for SkyEqToml {
    const FORMAT: Format = Format::SkyEq;

    fn decode(&self, text: &str) -> Result<Preset, CodecError> {
        native::decode(text)
    }

    fn encode(&self, preset: &Preset) -> Result<String, CodecError> {
        native::encode(preset)
    }
}

impl PresetCodec for EqualizerApo {
    const FORMAT: Format = Format::EqualizerApo;

    fn decode(&self, text: &str) -> Result<Preset, CodecError> {
        apo::decode(text, apo::Lines::Both)
    }

    fn encode(&self, preset: &Preset) -> Result<String, CodecError> {
        apo::encode(preset, apo::Lines::Both)
    }
}

impl PresetCodec for AutoEqParametric {
    const FORMAT: Format = Format::AutoEqParametric;

    fn decode(&self, text: &str) -> Result<Preset, CodecError> {
        apo::decode(text, apo::Lines::Filters)
    }

    fn encode(&self, preset: &Preset) -> Result<String, CodecError> {
        apo::encode(preset, apo::Lines::Filters)
    }
}

impl PresetCodec for AutoEqGraphic {
    const FORMAT: Format = Format::AutoEqGraphic;

    fn decode(&self, text: &str) -> Result<Preset, CodecError> {
        apo::decode(text, apo::Lines::Graphic)
    }

    fn encode(&self, preset: &Preset) -> Result<String, CodecError> {
        apo::encode(preset, apo::Lines::Graphic)
    }
}

impl PresetCodec for Csv {
    const FORMAT: Format = Format::Csv;

    fn decode(&self, text: &str) -> Result<Preset, CodecError> {
        csv::decode(text)
    }

    fn encode(&self, preset: &Preset) -> Result<String, CodecError> {
        csv::encode(preset)
    }
}

/// The format a file is read as, from its name: `.toml` is SkyEQ's own,
/// `.csv` is CSV, anything else Equalizer APO, which also reads AutoEQ's
/// `ParametricEQ.txt` and `GraphicEQ.txt`.
#[must_use]
pub fn format_of(file_name: &str) -> Format {
    let extension = file_name.rsplit_once('.').map_or("", |(_, e)| e);
    if extension.eq_ignore_ascii_case("toml") {
        Format::SkyEq
    } else if extension.eq_ignore_ascii_case("csv") {
        Format::Csv
    } else {
        Format::EqualizerApo
    }
}

/// The endings preset files have.
const ENDINGS: [&str; 4] = [".skyeq.toml", ".toml", ".txt", ".csv"];

/// A file's display name: its name without folders and a preset's ending.
#[must_use]
pub fn name_of(file_name: &str) -> String {
    let base = file_name.rsplit(['/', '\\']).next().unwrap_or(file_name);
    let lower = base.to_ascii_lowercase();
    let ending = ENDINGS.iter().find(|e| lower.ends_with(**e));
    let stem = ending.and_then(|e| base.get(..base.len() - e.len()));
    stem.unwrap_or(base).trim().to_owned()
}

/// Reads a file chosen by the user, in the format its name says. A preset
/// without a name is named after the file; anything imported becomes yours.
///
/// # Errors
/// [`CodecError`] for any problem; nothing is partly read.
pub fn import(file_name: &str, text: &str) -> Result<Preset, CodecError> {
    let mut preset = match format_of(file_name) {
        Format::SkyEq => SkyEqToml.decode(text),
        Format::Csv => Csv.decode(text),
        Format::EqualizerApo | Format::AutoEqParametric | Format::AutoEqGraphic => {
            EqualizerApo.decode(text)
        }
    }?;
    if preset.name.trim().is_empty() {
        preset.name = name_of(file_name);
    }
    preset.kind = PresetKind::Yours;
    Ok(preset)
}

/// Reads `value` as unit `T`; `path` names it in an error.
fn unit<T: Unit>(value: f64, path: &str) -> Result<T, CodecError> {
    T::try_new(value).map_err(|error| CodecError::Unit {
        path: path.to_owned(),
        error,
    })
}

/// A preamp: a gain of 0 dB or below.
fn preamp(db: f64, path: &str) -> Result<Decibels, CodecError> {
    if db > 0.0 {
        return Err(CodecError::Unit {
            path: path.to_owned(),
            error: UnitError::OutOfRange {
                unit: Decibels::NAME,
                value: db,
                min: Decibels::MIN,
                max: 0.0,
            },
        });
    }
    unit(db, path)
}

/// A preset read from a format that holds only a curve and a preamp.
fn imported(curve: Curve, preamp: Decibels) -> Preset {
    Preset {
        schema_version: SCHEMA_VERSION,
        name: String::new(),
        kind: PresetKind::Yours,
        curve,
        preamp,
        sim: None,
        meta: Meta::default(),
    }
}
