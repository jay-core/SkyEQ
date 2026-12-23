//! Codec tests: every format round-trips, and every refusal says where.

use skyeq_core::filter::{BandSpec, FilterKind};
use skyeq_core::units::{Decibels, Hertz, Percent, Q, Unit};

use super::*;
use crate::preset::{BassExtension, Dynamics, SimLayers, Space, Stereo};
use crate::target::Point;

fn band(kind: FilterKind, hz: f64, db: f64, q: f64) -> BandSpec {
    BandSpec {
        kind,
        freq: Hertz::try_new(hz).unwrap(),
        gain: Decibels::try_new(db).unwrap(),
        q: Q::try_new(q).unwrap(),
    }
}

fn point(hz: f64, db: f64) -> Point {
    Point {
        freq: Hertz::try_new(hz).unwrap(),
        gain: Decibels::try_new(db).unwrap(),
    }
}

fn pct(v: f64) -> Percent {
    Percent::try_new(v).unwrap()
}

/// Filters of every kind, with awkward numbers.
fn every_filter() -> Vec<BandSpec> {
    vec![
        band(FilterKind::Bell, 1000.0, -6.25, 1.234_567_890_123_456_7),
        band(FilterKind::LowShelf, 105.0, 6.4, 0.7),
        band(FilterKind::HighShelf, 9_876.543_21, -3.3, 0.5),
        band(FilterKind::HighPass, 25.0, 0.0, 0.707),
        band(FilterKind::LowPass, 18_000.0, 0.0, 0.5),
        band(FilterKind::Notch, 50.0, 0.0, 30.0),
    ]
}

fn some_points() -> Vec<Point> {
    vec![point(20.0, -3.5), point(1000.0, 0.0), point(19_871.0, 2.25)]
}

fn full_preset() -> Preset {
    Preset {
        schema_version: SCHEMA_VERSION,
        name: "Test \"quoted\" ✓".to_owned(),
        kind: PresetKind::Simulation,
        curve: Curve::Parametric(every_filter()),
        preamp: Decibels::try_new(-3.5).unwrap(),
        sim: Some(SimLayers {
            voicing: Some(Curve::Points(some_points())),
            bass_extension: Some(BassExtension {
                corner: Hertz::try_new(60.0).unwrap(),
                amount: pct(40.0),
            }),
            dynamics: Some(Dynamics { amount: pct(10.0) }),
            space: Some(Space { amount: pct(25.0) }),
            stereo: Some(Stereo { width: pct(120.0) }),
        }),
        meta: Meta {
            author: Some("SkyEQ".to_owned()),
            description: Some("Line one\nline two".to_owned()),
            tags: vec!["test".to_owned(), "round trip".to_owned()],
            tuned_on: None,
        },
    }
}

#[test]
fn skyeq_toml_round_trips_everything() {
    let mut flat = full_preset();
    flat.curve = Curve::Parametric(Vec::new());
    flat.sim = Some(SimLayers {
        voicing: Some(Curve::Parametric(Vec::new())),
        bass_extension: None,
        dynamics: None,
        space: None,
        stereo: None,
    });
    let mut points = full_preset();
    points.curve = Curve::Points(some_points());
    points.sim = None;
    points.meta = Meta::default();
    points.preamp = Decibels::ZERO;
    for preset in [full_preset(), flat, points] {
        let text = SkyEqToml.encode(&preset).unwrap();
        assert_eq!(SkyEqToml.decode(&text).unwrap(), preset, "{text}");
    }
}

const GOOD: &str = r#"
schema_version = 1
name = "Vocal clarity"
kind = "standard"

[[filters]]
type = "bell"
hz = 3000
db = 3.0
q = 1.0
"#;

#[test]
fn skyeq_toml_reads_a_hand_written_file() {
    let p = SkyEqToml.decode(GOOD).unwrap();
    assert_eq!(p.name, "Vocal clarity");
    assert_eq!(p.kind, PresetKind::Standard);
    assert_eq!(p.preamp, Decibels::ZERO);
    assert_eq!(
        p.curve,
        Curve::Parametric(vec![band(FilterKind::Bell, 3000.0, 3.0, 1.0)])
    );
}

#[test]
fn skyeq_toml_refuses_with_the_place() {
    let cases = [
        (
            GOOD.replace("kind = \"standard\"", "kind = \"standard\"\ncolour = 1"),
            "colour is not a SkyEQ preset key",
        ),
        (GOOD.replace("kind", "colour"), "kind is missing"),
        (
            GOOD.replace("schema_version = 1", ""),
            "schema_version is missing",
        ),
        (
            GOOD.replace("schema_version = 1", "schema_version = 9"),
            "made by a newer SkyEQ",
        ),
        (
            GOOD.replace("q = 1.0", "q = 0"),
            "filters[0].q: 0 Q is outside",
        ),
        (
            GOOD.replace("q = 1.0", "q = \"wide\""),
            "filters[0].q must be a number",
        ),
        (
            GOOD.replace("q = 1.0", "q = 1.0\nwidth = 2"),
            "filters[0].width is not a SkyEQ",
        ),
        (GOOD.replace("db = 3.0\n", ""), "filters[0].db is missing"),
        (
            GOOD.replace("\"bell\"", "\"peak\""),
            "filters[0].type must be bell",
        ),
        (
            GOOD.replace("kind = \"standard\"", "kind = \"standard\"\npreamp_db = 2"),
            "preamp_db: 2 dB is outside",
        ),
        (
            format!("{GOOD}\n[[points]]\nhz = 20\ndb = 0\n"),
            "points must be absent",
        ),
        (GOOD.replace("name = ", "name = = "), "line 3: "),
    ];
    for (text, expected) in cases {
        let err = SkyEqToml.decode(&text).unwrap_err().to_string();
        assert!(
            err.starts_with(expected),
            "{err:?} should start with {expected:?}"
        );
    }
}

/// AutoEQ's ParametricEQ.txt, with Windows line ends and a byte-order mark.
const AUTOEQ: &str = "\u{feff}Preamp: -6.2 dB\r\n\
Filter 1: ON LSC Fc 105 Hz Gain 6.4 dB Q 0.70\r\n\
Filter 2: ON PK Fc 3000 Hz Gain -2.5 dB Q 1.41\r\n\
Filter 3: OFF PK Fc 5000 Hz Gain 9.0 dB Q 2.00\r\n\
Filter 4: ON HSC Fc 10000 Hz Gain -1.5 dB Q 0.70\r\n";

#[test]
fn apo_reads_autoeq_parametric() {
    let p = AutoEqParametric.decode(AUTOEQ).unwrap();
    assert_eq!(p.preamp, Decibels::try_new(-6.2).unwrap());
    assert_eq!(
        p.curve,
        Curve::Parametric(vec![
            band(FilterKind::LowShelf, 105.0, 6.4, 0.70),
            band(FilterKind::Bell, 3000.0, -2.5, 1.41),
            band(FilterKind::HighShelf, 10_000.0, -1.5, 0.70),
        ])
    );
    assert_eq!(EqualizerApo.decode(AUTOEQ).unwrap(), p);
}

#[test]
fn apo_reads_graphic_eq_bandwidth_and_summed_preamps() {
    let p = AutoEqGraphic
        .decode("Preamp: -2 dB\npreamp: -1.5 db\nGraphicEQ: 20 -6.3; 1000 0; 19871 2.25;")
        .unwrap();
    assert_eq!(p.preamp, Decibels::try_new(-3.5).unwrap());
    assert_eq!(
        p.curve,
        Curve::Points(vec![
            point(20.0, -6.3),
            point(1000.0, 0.0),
            point(19_871.0, 2.25)
        ])
    );
    // One octave wide: Q = √2.
    let p = EqualizerApo
        .decode("Filter: ON PEQ Fc 100 Hz Gain 1.0 dB BW Oct 1")
        .unwrap();
    let Curve::Parametric(f) = p.curve else {
        unreachable!()
    };
    assert!((f.first().unwrap().q.get() - core::f64::consts::SQRT_2).abs() < 1e-12);
}

/// Files Equalizer APO reading refuses, one per line: the file's text (`|`
/// stands for a line break), ` => `, then how the error starts.
const APO_REFUSALS: &str = "\
Channel: L|Filter: ON PK Fc 1 Hz Gain 1 dB Q 1 => line 1: `Channel` is not read
Filter: ON LSC 10.8 dB Fc 300 Hz Gain 5.0 dB => line 1: LSC with a slope
Filter: ON LS 6dB Fc 50 Hz Gain 7.2 dB => line 1: LS with a slope
Filter: ON HP Fc 30 Hz => line 1: HP without a Q is not read
Filter: ON BP Fc 1000 Hz Q 0.1 => line 1: filter type BP is not read
||Filter: ON PK Fc 100 Hz Gain 3 dB Q 0 => line 3, Q: 0 Q is outside
Preamp: 3 dB => Preamp: 3 dB is outside
GraphicEQ: 20 0; 10 1 => line 1: point 2 is not above
Filter: ON PK Fc 1 Hz Gain 1 dB Q 1|GraphicEQ: 20 0 => line 2: only one GraphicEQ
just text => line 1: not a `Command: parameters` line";

#[test]
fn apo_refuses_what_it_cannot_play_exactly() {
    assert_eq!(APO_REFUSALS.lines().count(), 10);
    for case in APO_REFUSALS.lines() {
        let (text, expected) = case.split_once(" => ").unwrap();
        let text = text.replace('|', "\n");
        let err = EqualizerApo.decode(&text).unwrap_err().to_string();
        assert!(
            err.starts_with(expected),
            "{err:?} should start with {expected:?}"
        );
    }
    let err = AutoEqParametric.decode("GraphicEQ: 20 0").unwrap_err();
    assert!(
        err.to_string().contains("reads Preamp and Filter lines"),
        "{err}"
    );
    let err = AutoEqGraphic.decode(AUTOEQ).unwrap_err();
    assert!(
        err.to_string().contains("reads Preamp and GraphicEQ lines"),
        "{err}"
    );
}

#[test]
fn apo_and_csv_round_trip_curve_and_preamp() {
    let mut filters = full_preset();
    filters.sim = None;
    let mut points = filters.clone();
    points.curve = Curve::Points(some_points());
    for (codec_name, preset, text) in [
        ("apo filters", &filters, EqualizerApo.encode(&filters)),
        ("apo points", &points, EqualizerApo.encode(&points)),
        (
            "autoeq parametric",
            &filters,
            AutoEqParametric.encode(&filters),
        ),
        ("autoeq graphic", &points, AutoEqGraphic.encode(&points)),
    ] {
        let text = text.unwrap();
        let back = EqualizerApo.decode(&text).unwrap();
        assert_eq!(back.curve, preset.curve, "{codec_name}: {text}");
        assert_eq!(back.preamp, preset.preamp, "{codec_name}");
    }
    let mut csv_points = points.clone();
    csv_points.preamp = Decibels::ZERO;
    let text = Csv.encode(&csv_points).unwrap();
    assert_eq!(Csv.decode(&text).unwrap().curve, csv_points.curve, "{text}");
    // What a format cannot hold is refused, not dropped.
    assert!(AutoEqGraphic.encode(&filters).is_err());
    assert!(AutoEqParametric.encode(&points).is_err());
    assert!(Csv.encode(&filters).is_err());
    assert!(EqualizerApo.encode(&full_preset()).is_err());
}

#[test]
fn csv_reads_plain_and_autoeq_files() {
    let plain = Csv.decode("20, -3.5\n1000,0\n").unwrap();
    assert_eq!(
        plain.curve,
        Curve::Points(vec![point(20.0, -3.5), point(1000.0, 0.0)])
    );
    let autoeq = "frequency,raw,error,smoothed,error_smoothed,equalization,parametric_eq\n\
                  20.0,1.0,2.0,3.0,4.0,-5.5,6.0\n\
                  25.0,1.0,2.0,3.0,4.0,-4.0,6.0\n";
    assert_eq!(
        Csv.decode(autoeq).unwrap().curve,
        Curve::Points(vec![point(20.0, -5.5), point(25.0, -4.0)])
    );
    let err = Csv.decode("hz,db\n100,1\n50,2\n").unwrap_err().to_string();
    assert!(
        err.starts_with("line 3: the frequency is not above"),
        "{err}"
    );
    let err = Csv.decode("a,b,c\n1,2,3\n").unwrap_err().to_string();
    assert!(err.starts_with("line 1: the header must"), "{err}");
}

#[test]
fn import_picks_the_format_and_names_the_preset() {
    let p = import("/home/me/Sennheiser HD 650 ParametricEQ.txt", AUTOEQ).unwrap();
    assert_eq!(p.name, "Sennheiser HD 650 ParametricEQ");
    assert_eq!(p.kind, PresetKind::Yours);
    let p = import("C:\\presets\\vocal.skyeq.toml", GOOD).unwrap();
    assert_eq!(
        (p.name.as_str(), p.kind),
        ("Vocal clarity", PresetKind::Yours)
    );
    assert_eq!(format_of("x.CSV"), Format::Csv);
    assert!(import("x.csv", AUTOEQ).is_err());
}

#[test]
fn a_dot_in_a_name_stays() {
    for (file, name) in [
        ("Night 2.0.txt", "Night 2.0"),
        ("HD 6XX v1.1.skyeq.toml", "HD 6XX v1.1"),
        ("/a/b/Room.CSV", "Room"),
        ("no ending", "no ending"),
    ] {
        assert_eq!(super::name_of(file), name);
    }
}
