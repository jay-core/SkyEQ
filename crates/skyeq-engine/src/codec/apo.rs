//! Equalizer APO's configuration lines, and AutoEQ's `ParametricEQ.txt` and
//! `GraphicEQ.txt`, which use the same lines:
//!
//! ```text
//! Preamp: -6.2 dB
//! Filter 1: ON LSC Fc 105 Hz Gain 6.4 dB Q 0.70
//! Filter 2: ON PK Fc 3000 Hz Gain -2.5 dB Q 1.41
//! GraphicEQ: 20 -6.3; 21 -6.4; 22 -6.5
//! ```
//!
//! Strict where Equalizer APO is lenient: a line SkyEQ cannot play exactly
//! (another command, a filter type it does not have, a shelf given by a slope
//! instead of a Q) refuses the file and says which line, instead of being
//! skipped. Filters are read as their analog shape: the frequency of a shelf
//! is its midpoint, as in Equalizer APO's `LS`/`LSC`/`HS`/`HSC`.

use core::fmt::{self, Write as _};

use skyeq_core::filter::{BandSpec, FilterKind};
use skyeq_core::units::Unit;

use super::{CodecError, imported, preamp, unit};
use crate::preset::{Curve, Preset};
use crate::target::{Point, TargetError, check};

/// Which curve lines a format holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Lines {
    /// `Filter` and `GraphicEQ` (Equalizer APO).
    Both,
    /// `Filter` only (AutoEQ parametric).
    Filters,
    /// `GraphicEQ` only (AutoEQ graphic).
    Graphic,
}

impl Lines {
    /// `Filter` lines are allowed.
    fn filters(self) -> bool {
        matches!(self, Self::Both | Self::Filters)
    }

    /// `GraphicEQ` lines are allowed.
    fn graphic(self) -> bool {
        matches!(self, Self::Both | Self::Graphic)
    }
}

/// A syntax error on `line`.
fn syntax(line: u32, message: impl Into<String>) -> CodecError {
    CodecError::Syntax {
        line,
        message: message.into(),
    }
}

/// Reads the lines a format allows.
pub(super) fn decode(text: &str, lines: Lines) -> Result<Preset, CodecError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut preamp_db = 0.0;
    let mut filters = Vec::new();
    let mut graphic: Option<Vec<Point>> = None;
    for (index, raw) in text.lines().enumerate() {
        let line = u32::try_from(index + 1).unwrap_or(u32::MAX);
        let s = raw.trim();
        if s.is_empty() || s.starts_with('#') {
            continue;
        }
        let Some((command, params)) = s.split_once(':') else {
            return Err(syntax(line, "not a `Command: parameters` line"));
        };
        let name = command.trim().to_ascii_lowercase();
        let is_filter = name
            .strip_prefix("filter")
            .is_some_and(|n| n.trim().chars().all(|c| c.is_ascii_digit()));
        if name == "preamp" {
            preamp_db += preamp_value(params, line)?;
        } else if is_filter && lines.filters() {
            if graphic.is_some() {
                return Err(syntax(
                    line,
                    "a file with both Filter and GraphicEQ lines is not read",
                ));
            }
            if let Some(f) = filter(params, line)? {
                filters.push(f);
            }
        } else if name == "graphiceq" && lines.graphic() {
            if graphic.is_some() || !filters.is_empty() {
                return Err(syntax(
                    line,
                    "only one GraphicEQ line, without Filter lines, is read",
                ));
            }
            graphic = Some(graphic_points(params, line)?);
        } else {
            return Err(syntax(
                line,
                format!(
                    "`{}` is not read: SkyEQ reads {}, one curve for both channels",
                    command.trim(),
                    allowed(lines)
                ),
            ));
        }
    }
    let preamp = preamp(preamp_db, "Preamp")?;
    let curve = graphic.map_or(Curve::Parametric(filters), Curve::Points);
    Ok(imported(curve, preamp))
}

/// The commands a format reads, in words.
fn allowed(lines: Lines) -> &'static str {
    match lines {
        Lines::Both => "Preamp, Filter and GraphicEQ lines",
        Lines::Filters => "Preamp and Filter lines",
        Lines::Graphic => "Preamp and GraphicEQ lines",
    }
}

/// `Preamp: -6.5 dB`.
fn preamp_value(params: &str, line: u32) -> Result<f64, CodecError> {
    let mut t = params.split_whitespace();
    let db = number(t.next(), line, "Preamp")?;
    match t.next().map(str::to_ascii_lowercase).as_deref() {
        None | Some("db") if t.next().is_none() => Ok(db),
        _ => Err(syntax(line, "Preamp takes one number in dB")),
    }
}

/// A number token, or a syntax error naming `what`.
fn number(token: Option<&str>, line: u32, what: &str) -> Result<f64, CodecError> {
    token
        .and_then(|t| t.parse::<f64>().ok())
        .ok_or_else(|| syntax(line, format!("{what} needs a number")))
}

/// One `Filter` line; `None` for a filter that is switched off.
fn filter(params: &str, line: u32) -> Result<Option<BandSpec>, CodecError> {
    let mut t = params.split_whitespace().peekable();
    match t.next().map(str::to_ascii_uppercase).as_deref() {
        Some("ON") => {}
        Some("OFF") => return Ok(None),
        _ => return Err(syntax(line, "a filter starts with ON or OFF")),
    }
    let Some(kind_token) = t.next() else {
        return Err(syntax(line, "the filter type is missing"));
    };
    let kind_name = kind_token.to_ascii_uppercase();
    let kind = match kind_name.as_str() {
        "PK" | "PEQ" => FilterKind::Bell,
        "LS" | "LSC" => FilterKind::LowShelf,
        "HS" | "HSC" => FilterKind::HighShelf,
        "HP" | "HPQ" => FilterKind::HighPass,
        "LP" | "LPQ" => FilterKind::LowPass,
        "NO" => FilterKind::Notch,
        other => {
            return Err(syntax(
                line,
                format!(
                    "filter type {other} is not read (SkyEQ reads PK, PEQ, LS, LSC, HS, HSC, \
                     HP, HPQ, LP, LPQ and NO)"
                ),
            ));
        }
    };
    let (mut fc, mut gain, mut q, mut bw) = (None, None, None, None);
    while let Some(token) = t.next() {
        let key = token.to_ascii_lowercase();
        match key.as_str() {
            "fc" => {
                fc = Some(number(t.next(), line, "Fc")?);
                t.next_if(|u| u.eq_ignore_ascii_case("hz"));
            }
            "gain" => {
                gain = Some(number(t.next(), line, "Gain")?);
                t.next_if(|u| u.eq_ignore_ascii_case("db"));
            }
            "q" => q = Some(number(t.next(), line, "Q")?),
            "bw" => {
                if !t.next().is_some_and(|u| u.eq_ignore_ascii_case("oct")) {
                    return Err(syntax(line, "BW is read in octaves: `BW Oct <number>`"));
                }
                bw = Some(number(t.next(), line, "BW Oct")?);
            }
            _ if key.parse::<f64>().is_ok() || key.ends_with("db") => {
                return Err(syntax(
                    line,
                    format!(
                        "{kind_name} with a slope in dB per octave is not read; give the \
                         shelf a Q instead"
                    ),
                ));
            }
            _ => {
                return Err(syntax(line, format!("`{token}` is not a filter parameter")));
            }
        }
    }
    spec(kind, &kind_name, fc, gain, q, bw, line).map(Some)
}

/// Checks a filter's parameters against its type and builds it.
fn spec(
    kind: FilterKind,
    name: &str,
    fc: Option<f64>,
    gain: Option<f64>,
    q: Option<f64>,
    bw: Option<f64>,
    line: u32,
) -> Result<BandSpec, CodecError> {
    let at = |what: &str| format!("line {line}, {what}");
    let fc = fc.ok_or_else(|| syntax(line, format!("{name} needs Fc")))?;
    let q = match (q, bw) {
        (Some(q), None) => q,
        (None, Some(octaves)) if kind == FilterKind::Bell => q_of_octaves(octaves),
        (None, Some(_)) => return Err(syntax(line, format!("{name} is read with a Q, not BW"))),
        (Some(_), Some(_)) => return Err(syntax(line, "give Q or BW, not both")),
        (None, None) => {
            return Err(syntax(
                line,
                format!("{name} without a Q is not read; give it a Q (e.g. `Q 0.707`)"),
            ));
        }
    };
    let gain = match kind {
        FilterKind::Bell | FilterKind::LowShelf | FilterKind::HighShelf => {
            gain.ok_or_else(|| syntax(line, format!("{name} needs Gain")))?
        }
        FilterKind::HighPass | FilterKind::LowPass | FilterKind::Notch => {
            if gain.is_some() {
                return Err(syntax(line, format!("{name} has no Gain")));
            }
            0.0
        }
    };
    Ok(BandSpec {
        kind,
        freq: unit(fc, &at("Fc"))?,
        gain: unit(gain, &at("Gain"))?,
        q: unit(q, &at("Q"))?,
    })
}

/// The Q of a bell `octaves` wide: `Q = 2^(N/2) / (2^N − 1)`, the analog
/// relation (Equalizer APO's digital formula aims at the same analog width).
fn q_of_octaves(octaves: f64) -> f64 {
    let p = libm::exp2(octaves);
    p.sqrt() / (p - 1.0)
}

/// `GraphicEQ: 20 -6.3; 21 -6.4; …`.
fn graphic_points(params: &str, line: u32) -> Result<Vec<Point>, CodecError> {
    let mut points = Vec::new();
    for pair in params.split(';').map(str::trim).filter(|p| !p.is_empty()) {
        let mut t = pair.split_whitespace();
        let (hz, db) = (number(t.next(), line, "a GraphicEQ point")?, t.next());
        let db = number(db, line, "a GraphicEQ point")?;
        if t.next().is_some() {
            return Err(syntax(line, format!("`{pair}` is not a `Hz dB` pair")));
        }
        let n = points.len() + 1;
        points.push(Point {
            freq: unit(hz, &format!("line {line}, point {n} Hz"))?,
            gain: unit(db, &format!("line {line}, point {n} dB"))?,
        });
    }
    check(&points).map_err(|e| match e {
        TargetError::Empty => syntax(line, "GraphicEQ has no points"),
        TargetError::NotIncreasing { index } => syntax(
            line,
            format!(
                "point {} is not above the frequency of the one before",
                index + 1
            ),
        ),
    })?;
    Ok(points)
}

/// Writes the lines a format allows.
pub(super) fn encode(preset: &Preset, lines: Lines) -> Result<String, CodecError> {
    let cannot = |what: &str| CodecError::CannotExpress {
        what: what.to_owned(),
    };
    if preset.sim.is_some() {
        return Err(cannot("a simulation's layers"));
    }
    if preset.preamp.get() > 0.0 {
        return Err(cannot("a preamp above 0 dB"));
    }
    match (&preset.curve, lines) {
        (Curve::Parametric(_), Lines::Graphic) => return Err(cannot("filters (only points)")),
        (Curve::Points(_), Lines::Filters) => return Err(cannot("points (only filters)")),
        _ => {}
    }
    let mut out = String::new();
    write_lines(&mut out, preset).map_err(|_| cannot("this preset as text"))?;
    Ok(out)
}

/// The file: a comment with the name, the preamp, then the curve.
fn write_lines(out: &mut String, p: &Preset) -> fmt::Result {
    let name: String = p.name.chars().filter(|c| !c.is_control()).collect();
    writeln!(out, "# SkyEQ preset: {name}")?;
    if p.preamp.get() != 0.0 {
        writeln!(out, "Preamp: {} dB", p.preamp.get())?;
    }
    match &p.curve {
        Curve::Parametric(filters) => {
            for (n, f) in filters.iter().enumerate() {
                let (fc, q) = (f.freq.get(), f.q.get());
                let n = n + 1;
                match f.kind {
                    FilterKind::Bell | FilterKind::LowShelf | FilterKind::HighShelf => {
                        let kind = match f.kind {
                            FilterKind::LowShelf => "LSC",
                            FilterKind::HighShelf => "HSC",
                            _ => "PK",
                        };
                        let gain = f.gain.get();
                        writeln!(out, "Filter {n}: ON {kind} Fc {fc} Hz Gain {gain} dB Q {q}")?;
                    }
                    FilterKind::HighPass | FilterKind::LowPass | FilterKind::Notch => {
                        let kind = match f.kind {
                            FilterKind::HighPass => "HPQ",
                            FilterKind::LowPass => "LPQ",
                            _ => "NO",
                        };
                        writeln!(out, "Filter {n}: ON {kind} Fc {fc} Hz Q {q}")?;
                    }
                }
            }
        }
        Curve::Points(points) => {
            let pairs: Vec<String> = points
                .iter()
                .map(|p| format!("{} {}", p.freq.get(), p.gain.get()))
                .collect();
            writeln!(out, "GraphicEQ: {}", pairs.join("; "))?;
        }
    }
    Ok(())
}
