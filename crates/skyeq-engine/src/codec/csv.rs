//! CSV: frequency and gain, one point per line.
//!
//! ```text
//! frequency,gain_db
//! 20,-3.5
//! 1000,0
//! ```
//!
//! The header is optional. A header with more columns is read when it names
//! `frequency` and `equalization`: that is AutoEQ's full result file, whose
//! `equalization` column is the correction to apply.

use core::fmt::{self, Write as _};

use skyeq_core::units::{Decibels, Unit};

use super::{CodecError, imported, unit};
use crate::preset::{Curve, Preset};
use crate::target::{Point, TargetError, check};

/// A syntax error on `line`.
fn syntax(line: u32, message: impl Into<String>) -> CodecError {
    CodecError::Syntax {
        line,
        message: message.into(),
    }
}

/// Reads the points.
pub(super) fn decode(text: &str) -> Result<Preset, CodecError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut columns: Option<(usize, usize)> = None;
    let mut points = Vec::new();
    let mut lines = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = u32::try_from(index + 1).unwrap_or(u32::MAX);
        let s = raw.trim();
        if s.is_empty() || s.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = s.split(',').map(str::trim).collect();
        let numeric = fields.iter().all(|f| f.parse::<f64>().is_ok());
        let (hz_col, db_col) = match columns {
            Some(c) => c,
            None if !numeric && points.is_empty() => {
                columns = Some(header(&fields, line)?);
                continue;
            }
            None if fields.len() == 2 => *columns.insert((0, 1)),
            None => {
                return Err(syntax(line, "a CSV point has two columns: Hz, dB"));
            }
        };
        let field = |col: usize, what: &str| {
            fields
                .get(col)
                .and_then(|f| f.parse::<f64>().ok())
                .ok_or_else(|| syntax(line, format!("{what} needs a number")))
        };
        let (hz, db) = (field(hz_col, "frequency")?, field(db_col, "gain")?);
        points.push(Point {
            freq: unit(hz, &format!("line {line}, frequency"))?,
            gain: unit(db, &format!("line {line}, gain"))?,
        });
        lines.push(line);
    }
    check(&points).map_err(|e| match e {
        TargetError::Empty => CodecError::Missing {
            path: "points".to_owned(),
        },
        TargetError::NotIncreasing { index } => syntax(
            lines.get(index).copied().unwrap_or(0),
            "the frequency is not above the line before",
        ),
    })?;
    Ok(imported(Curve::Points(points), Decibels::ZERO))
}

/// The frequency and gain columns a header names.
fn header(fields: &[&str], line: u32) -> Result<(usize, usize), CodecError> {
    let find = |name: &str| fields.iter().position(|f| f.eq_ignore_ascii_case(name));
    match (find("frequency"), find("equalization")) {
        (Some(hz), Some(db)) => Ok((hz, db)),
        _ if fields.len() == 2 => Ok((0, 1)),
        _ => Err(syntax(
            line,
            "the header must have two columns, or name `frequency` and `equalization`",
        )),
    }
}

/// Writes the points with a header.
pub(super) fn encode(preset: &Preset) -> Result<String, CodecError> {
    let cannot = |what: &str| CodecError::CannotExpress {
        what: what.to_owned(),
    };
    if preset.sim.is_some() {
        return Err(cannot("a simulation's layers"));
    }
    if preset.preamp.get() != 0.0 {
        return Err(cannot("a preamp"));
    }
    let Curve::Points(points) = &preset.curve else {
        return Err(cannot("filters (only points)"));
    };
    let mut out = String::new();
    write_points(&mut out, points).map_err(|_| cannot("this preset as text"))?;
    Ok(out)
}

/// The header and one line per point.
fn write_points(out: &mut String, points: &[Point]) -> fmt::Result {
    writeln!(out, "frequency,gain_db")?;
    for p in points {
        writeln!(out, "{},{}", p.freq.get(), p.gain.get())?;
    }
    Ok(())
}
