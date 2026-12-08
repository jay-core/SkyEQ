//! SkyEQ's own TOML: lossless and strict.
//!
//! ```toml
//! schema_version = 1
//! name = "Vocal clarity"
//! kind = "standard"            # standard, simulation or yours
//! preamp_db = -3.0             # optional, 0 dB or below
//!
//! [meta]                       # optional: author, description, tags, tuned_on
//! description = "Clearer voices"
//!
//! [[filters]]                  # or [[points]] with hz and db
//! type = "bell"                # bell, low_shelf, high_shelf, high_pass, low_pass, notch
//! hz = 3000.0
//! db = 3.0
//! q = 1.0
//!
//! [sim.voicing]                # optional simulation layers: voicing (a curve),
//! filters = []                 # bass_extension, dynamics, space, stereo
//! ```
//!
//! Every key is checked: a missing key, an unknown key, a value of the wrong
//! kind or a number outside its unit's range refuses the whole file.

use core::fmt::{self, Write as _};

use skyeq_core::filter::{BandSpec, FilterKind};
use skyeq_core::units::{Decibels, Percent, Unit};
use toml::{Table, Value};

use super::{CodecError, preamp, unit};
use crate::preset::{
    BassExtension, Curve, Dynamics, Meta, Preset, PresetKind, SCHEMA_VERSION, SimLayers, Space,
    Stereo,
};
use crate::target::{Point, TargetError, check};

/// Reads a SkyEQ TOML preset.
pub(super) fn decode(text: &str) -> Result<Preset, CodecError> {
    let table: Table = text.parse().map_err(|e: toml::de::Error| {
        let line = e.span().map_or(0, |s| line_of(text, s.start));
        CodecError::Syntax {
            line,
            message: e.message().trim().to_owned(),
        }
    })?;
    let mut r = Reader::new(&table, "");
    let version = r.integer("schema_version")?;
    if version > SCHEMA_VERSION {
        return Err(CodecError::TooNew {
            found: version,
            supported: SCHEMA_VERSION,
        });
    }
    if version == 0 {
        return Err(CodecError::WrongType {
            path: r.path("schema_version"),
            expected: "a version from 1",
        });
    }
    let name = r.string("name")?.to_owned();
    let kind = match r.string("kind")? {
        "standard" => PresetKind::Standard,
        "simulation" => PresetKind::Simulation,
        "yours" => PresetKind::Yours,
        _ => {
            return Err(CodecError::WrongType {
                path: r.path("kind"),
                expected: "\"standard\", \"simulation\" or \"yours\"",
            });
        }
    };
    let preamp = match r.number_opt("preamp_db")? {
        Some(db) => preamp(db, &r.path("preamp_db"))?,
        None => Decibels::ZERO,
    };
    let curve = curve(&mut r)?;
    let meta = r
        .table_opt("meta")?
        .map(meta)
        .transpose()?
        .unwrap_or_default();
    let sim = r.table_opt("sim")?.map(sim).transpose()?;
    r.done()?;
    Ok(Preset {
        schema_version: SCHEMA_VERSION,
        name,
        kind,
        curve,
        preamp,
        sim,
        meta,
    })
}

/// The 1-based line of byte `offset`.
fn line_of(text: &str, offset: usize) -> u32 {
    let before = text.get(..offset).unwrap_or(text);
    u32::try_from(before.matches('\n').count() + 1).unwrap_or(u32::MAX)
}

/// A table being read. Every key read is noted; [`Reader::done`] refuses any
/// other key.
struct Reader<'a> {
    /// The table.
    table: &'a Table,
    /// Its dotted path (empty at the top).
    at: String,
    /// Keys read so far.
    read: Vec<&'a str>,
}

impl<'a> Reader<'a> {
    /// Starts reading `table`, found at `at`.
    fn new(table: &'a Table, at: &str) -> Self {
        Self {
            table,
            at: at.to_owned(),
            read: Vec::new(),
        }
    }

    /// The dotted path of `key`.
    fn path(&self, key: &str) -> String {
        if self.at.is_empty() {
            key.to_owned()
        } else {
            format!("{}.{key}", self.at)
        }
    }

    /// The value of `key`, if present.
    fn opt(&mut self, key: &'a str) -> Option<&'a Value> {
        self.read.push(key);
        self.table.get(key)
    }

    /// The value of `key`, which must be present.
    fn req(&mut self, key: &'a str) -> Result<&'a Value, CodecError> {
        self.opt(key).ok_or_else(|| CodecError::Missing {
            path: self.path(key),
        })
    }

    /// A number (integer or float).
    fn number(&mut self, key: &'a str) -> Result<f64, CodecError> {
        let value = self.req(key)?;
        as_number(value, &self.path(key))
    }

    /// A number, if present.
    fn number_opt(&mut self, key: &'a str) -> Result<Option<f64>, CodecError> {
        self.opt(key)
            .map(|v| as_number(v, &self.path(key)))
            .transpose()
    }

    /// A non-negative integer.
    fn integer(&mut self, key: &'a str) -> Result<u32, CodecError> {
        match self.req(key)? {
            Value::Integer(i) => u32::try_from(*i).map_err(|_| self.wrong(key, "a whole number")),
            _ => Err(self.wrong(key, "a whole number")),
        }
    }

    /// Text.
    fn string(&mut self, key: &'a str) -> Result<&'a str, CodecError> {
        match self.req(key)? {
            Value::String(s) => Ok(s),
            _ => Err(self.wrong(key, "text in quotes")),
        }
    }

    /// Text, if present.
    fn string_opt(&mut self, key: &'a str) -> Result<Option<String>, CodecError> {
        match self.opt(key) {
            None => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.clone())),
            Some(_) => Err(self.wrong(key, "text in quotes")),
        }
    }

    /// A table, if present.
    fn table_opt(&mut self, key: &'a str) -> Result<Option<Reader<'a>>, CodecError> {
        match self.opt(key) {
            None => Ok(None),
            Some(Value::Table(t)) => Ok(Some(Reader::new(t, &self.path(key)))),
            Some(_) => Err(self.wrong(key, "a table")),
        }
    }

    /// An array of tables (`[[key]]` or `key = []`), if present.
    fn tables_opt(&mut self, key: &'a str) -> Result<Option<Vec<Reader<'a>>>, CodecError> {
        let Some(value) = self.opt(key) else {
            return Ok(None);
        };
        let Value::Array(items) = value else {
            return Err(self.wrong(key, "a list of tables"));
        };
        let path = self.path(key);
        items
            .iter()
            .enumerate()
            .map(|(i, item)| match item {
                Value::Table(t) => Ok(Reader::new(t, &format!("{path}[{i}]"))),
                _ => Err(CodecError::WrongType {
                    path: format!("{path}[{i}]"),
                    expected: "a table",
                }),
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Some)
    }

    /// A wrong-kind error for `key`.
    fn wrong(&self, key: &str, expected: &'static str) -> CodecError {
        CodecError::WrongType {
            path: self.path(key),
            expected,
        }
    }

    /// Refuses any key that was not read.
    fn done(self) -> Result<(), CodecError> {
        match self.table.keys().find(|k| !self.read.contains(&k.as_str())) {
            Some(k) => Err(CodecError::Unknown { path: self.path(k) }),
            None => Ok(()),
        }
    }
}

/// A TOML number as `f64`.
fn as_number(value: &Value, path: &str) -> Result<f64, CodecError> {
    match value {
        Value::Float(f) => Ok(*f),
        Value::Integer(i) => i32::try_from(*i)
            .map(f64::from)
            .map_err(|_| CodecError::WrongType {
                path: path.to_owned(),
                expected: "a number",
            }),
        _ => Err(CodecError::WrongType {
            path: path.to_owned(),
            expected: "a number",
        }),
    }
}

/// The curve in `r`: `filters` or `points`, exactly one of them.
fn curve(r: &mut Reader<'_>) -> Result<Curve, CodecError> {
    let filters = r.tables_opt("filters")?;
    let points = r.tables_opt("points")?;
    match (filters, points) {
        (Some(filters), None) => filters
            .into_iter()
            .map(filter)
            .collect::<Result<_, _>>()
            .map(Curve::Parametric),
        (None, Some(points)) => {
            let at = r.path("points");
            let points = points
                .into_iter()
                .map(point)
                .collect::<Result<Vec<_>, _>>()?;
            check(&points).map_err(|e| match e {
                TargetError::Empty => CodecError::WrongType {
                    path: at.clone(),
                    expected: "at least one point",
                },
                TargetError::NotIncreasing { index } => CodecError::WrongType {
                    path: format!("{at}[{index}].hz"),
                    expected: "above the frequency of the point before it",
                },
            })?;
            Ok(Curve::Points(points))
        }
        (None, None) => Err(CodecError::Missing {
            path: r.path("filters (or points)"),
        }),
        (Some(_), Some(_)) => Err(CodecError::WrongType {
            path: r.path("points"),
            expected: "absent when filters are given (a curve is one or the other)",
        }),
    }
}

/// One filter.
fn filter(mut r: Reader<'_>) -> Result<BandSpec, CodecError> {
    let kind = match r.string("type")? {
        "bell" => FilterKind::Bell,
        "low_shelf" => FilterKind::LowShelf,
        "high_shelf" => FilterKind::HighShelf,
        "high_pass" => FilterKind::HighPass,
        "low_pass" => FilterKind::LowPass,
        "notch" => FilterKind::Notch,
        _ => {
            return Err(r.wrong(
                "type",
                "bell, low_shelf, high_shelf, high_pass, low_pass or notch",
            ));
        }
    };
    let freq = unit(r.number("hz")?, &r.path("hz"))?;
    // Bells and shelves need a gain; the others ignore it.
    let db = match kind {
        FilterKind::Bell | FilterKind::LowShelf | FilterKind::HighShelf => r.number("db")?,
        FilterKind::HighPass | FilterKind::LowPass | FilterKind::Notch => {
            r.number_opt("db")?.unwrap_or(0.0)
        }
    };
    let gain = unit(db, &r.path("db"))?;
    let q = unit(r.number("q")?, &r.path("q"))?;
    r.done()?;
    Ok(BandSpec {
        kind,
        freq,
        gain,
        q,
    })
}

/// One point.
fn point(mut r: Reader<'_>) -> Result<Point, CodecError> {
    let freq = unit(r.number("hz")?, &r.path("hz"))?;
    let gain = unit(r.number("db")?, &r.path("db"))?;
    r.done()?;
    Ok(Point { freq, gain })
}

/// The `[meta]` table.
fn meta(mut r: Reader<'_>) -> Result<Meta, CodecError> {
    let author = r.string_opt("author")?;
    let description = r.string_opt("description")?;
    let tuned_on = r.string_opt("tuned_on")?;
    let tags = match r.opt("tags") {
        None => Vec::new(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|t| match t {
                Value::String(s) => Ok(s.clone()),
                _ => Err(r.wrong("tags", "a list of text")),
            })
            .collect::<Result<_, _>>()?,
        Some(_) => return Err(r.wrong("tags", "a list of text")),
    };
    r.done()?;
    Ok(Meta {
        author,
        description,
        tags,
        tuned_on,
    })
}

/// The `[sim]` table.
fn sim(mut r: Reader<'_>) -> Result<SimLayers, CodecError> {
    let voicing = match r.table_opt("voicing")? {
        Some(mut v) => {
            let c = curve(&mut v)?;
            v.done()?;
            Some(c)
        }
        None => None,
    };
    let bass_extension = match r.table_opt("bass_extension")? {
        Some(mut t) => {
            let corner = unit(t.number("hz")?, &t.path("hz"))?;
            let amount = percent(&mut t, "percent")?;
            t.done()?;
            Some(BassExtension { corner, amount })
        }
        None => None,
    };
    let dynamics = match r.table_opt("dynamics")? {
        Some(mut t) => {
            let amount = percent(&mut t, "percent")?;
            t.done()?;
            Some(Dynamics { amount })
        }
        None => None,
    };
    let space = match r.table_opt("space")? {
        Some(mut t) => {
            let amount = percent(&mut t, "percent")?;
            t.done()?;
            Some(Space { amount })
        }
        None => None,
    };
    let stereo = match r.table_opt("stereo")? {
        Some(mut t) => {
            let width = percent(&mut t, "width_percent")?;
            t.done()?;
            Some(Stereo { width })
        }
        None => None,
    };
    r.done()?;
    Ok(SimLayers {
        voicing,
        bass_extension,
        dynamics,
        space,
        stereo,
    })
}

/// A percentage at `key`.
fn percent(r: &mut Reader<'_>, key: &'static str) -> Result<Percent, CodecError> {
    unit(r.number(key)?, &r.path(key))
}

/// Writes a SkyEQ TOML preset.
pub(super) fn encode(preset: &Preset) -> Result<String, CodecError> {
    if preset.preamp.get() > 0.0 {
        return Err(CodecError::CannotExpress {
            what: "a preamp above 0 dB".to_owned(),
        });
    }
    let mut out = String::new();
    write_preset(&mut out, preset).map_err(|_| CodecError::CannotExpress {
        what: "this preset as text".to_owned(),
    })?;
    Ok(out)
}

/// A TOML value as text (quoted and escaped where needed).
fn v(value: impl Into<Value>) -> Value {
    value.into()
}

/// The whole file, in a fixed order: keys, `[meta]`, the curve, `[sim]`.
fn write_preset(out: &mut String, p: &Preset) -> fmt::Result {
    let kind = match p.kind {
        PresetKind::Standard => "standard",
        PresetKind::Simulation => "simulation",
        PresetKind::Yours => "yours",
    };
    writeln!(out, "schema_version = {}", v(i64::from(p.schema_version)))?;
    writeln!(out, "name = {}", v(p.name.as_str()))?;
    writeln!(out, "kind = {}", v(kind))?;
    if p.preamp.get() != 0.0 {
        writeln!(out, "preamp_db = {}", v(p.preamp.get()))?;
    }
    if is_flat(&p.curve) {
        writeln!(out, "filters = []")?;
    }
    write_meta(out, &p.meta)?;
    write_curve(out, "", &p.curve)?;
    if let Some(sim) = &p.sim {
        write_sim(out, sim)?;
    }
    Ok(())
}

/// A curve with no filters, written as `filters = []`.
fn is_flat(curve: &Curve) -> bool {
    matches!(curve, Curve::Parametric(f) if f.is_empty())
}

/// `[meta]`, if any field is set.
fn write_meta(out: &mut String, m: &Meta) -> fmt::Result {
    if *m == Meta::default() {
        return Ok(());
    }
    writeln!(out, "\n[meta]")?;
    for (key, value) in [
        ("author", &m.author),
        ("description", &m.description),
        ("tuned_on", &m.tuned_on),
    ] {
        if let Some(text) = value {
            writeln!(out, "{key} = {}", v(text.as_str()))?;
        }
    }
    if !m.tags.is_empty() {
        let tags: Vec<Value> = m.tags.iter().map(|t| v(t.as_str())).collect();
        writeln!(out, "tags = {}", Value::Array(tags))?;
    }
    Ok(())
}

/// The curve's `[[filters]]` or `[[points]]`, under `prefix`.
fn write_curve(out: &mut String, prefix: &str, curve: &Curve) -> fmt::Result {
    match curve {
        Curve::Parametric(filters) => {
            for f in filters {
                let kind = match f.kind {
                    FilterKind::Bell => "bell",
                    FilterKind::LowShelf => "low_shelf",
                    FilterKind::HighShelf => "high_shelf",
                    FilterKind::HighPass => "high_pass",
                    FilterKind::LowPass => "low_pass",
                    FilterKind::Notch => "notch",
                };
                writeln!(out, "\n[[{prefix}filters]]")?;
                writeln!(out, "type = {}", v(kind))?;
                writeln!(out, "hz = {}", v(f.freq.get()))?;
                writeln!(out, "db = {}", v(f.gain.get()))?;
                writeln!(out, "q = {}", v(f.q.get()))?;
            }
        }
        Curve::Points(points) => {
            for p in points {
                writeln!(out, "\n[[{prefix}points]]")?;
                writeln!(out, "hz = {}", v(p.freq.get()))?;
                writeln!(out, "db = {}", v(p.gain.get()))?;
            }
        }
    }
    Ok(())
}

/// `[sim]` and its layers.
fn write_sim(out: &mut String, s: &SimLayers) -> fmt::Result {
    writeln!(out, "\n[sim]")?;
    if let Some(b) = &s.bass_extension {
        writeln!(out, "\n[sim.bass_extension]")?;
        writeln!(out, "hz = {}", v(b.corner.get()))?;
        writeln!(out, "percent = {}", v(b.amount.get()))?;
    }
    for (name, key, layer) in [
        ("dynamics", "percent", s.dynamics.map(|d| d.amount.get())),
        ("space", "percent", s.space.map(|d| d.amount.get())),
        ("stereo", "width_percent", s.stereo.map(|d| d.width.get())),
    ] {
        if let Some(value) = layer {
            writeln!(out, "\n[sim.{name}]")?;
            writeln!(out, "{key} = {}", v(value))?;
        }
    }
    if let Some(voicing) = &s.voicing {
        writeln!(out, "\n[sim.voicing]")?;
        if is_flat(voicing) {
            writeln!(out, "filters = []")?;
        }
        write_curve(out, "sim.voicing.", voicing)?;
    }
    Ok(())
}
