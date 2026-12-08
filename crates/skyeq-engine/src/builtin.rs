//! The built-in presets (card R-2): eight, named by what they do, stored as
//! filter curves so they sound the same on 12 bands, 31 bands or Parametric.
//! Every boost stays within Protect's +6 dB ceiling for an unknown device.
//!
//! And the twelve sound-system simulations (docs/04 §3, card R-4): their
//! voicing is the curve, so it plays through the EQ today. Some voicings
//! boost more than +6 dB (a club's sub, a car's cabin gain); Protect's
//! boost ceiling holds those on every device, as it does for your own curves.

use skyeq_core::filter::FilterKind::{Bell, HighPass, HighShelf, LowPass, LowShelf};
use skyeq_core::filter::{BandSpec, FilterKind};
use skyeq_core::units::{Decibels, Hertz, Percent, Unit};

use crate::preset::{
    BassExtension, Curve, Dynamics, Meta, Preset, PresetKind, SCHEMA_VERSION, SimLayers, Space,
    Stereo,
};

/// Shelves are Butterworth-wide (Q 0.707): no bump at the corner.
const SHELF_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

/// Bells are an octave and a bit wide (Q 1.0).
const BELL_Q: f64 = 1.0;

/// One filter; `None` only if a constant below were out of its unit's range.
fn filter(kind: FilterKind, hz: f64, db: f64, q: f64) -> Option<BandSpec> {
    BandSpec::try_new(kind, hz, db, q).ok()
}

/// A built-in preset from its name, what it is for and its filters.
fn preset(name: &str, description: &str, filters: &[Option<BandSpec>]) -> Preset {
    Preset {
        schema_version: SCHEMA_VERSION,
        name: name.to_owned(),
        kind: PresetKind::Standard,
        curve: Curve::Parametric(filters.iter().flatten().copied().collect()),
        preamp: Decibels::ZERO,
        sim: None,
        meta: Meta {
            author: Some("SkyEQ".to_owned()),
            description: Some(description.to_owned()),
            tags: Vec::new(),
            tuned_on: None,
        },
    }
}

/// The built-in presets, in menu order.
#[must_use]
pub fn presets() -> Vec<Preset> {
    vec![
        preset("Flat", "No change", &[]),
        preset(
            "Bass boost",
            "+5 dB below about 120 Hz",
            &[filter(LowShelf, 120.0, 5.0, SHELF_Q)],
        ),
        preset(
            "Bass cut",
            "−5 dB below about 120 Hz, for boomy rooms or speakers",
            &[filter(LowShelf, 120.0, -5.0, SHELF_Q)],
        ),
        preset(
            "Treble boost",
            "+4 dB above about 6 kHz",
            &[filter(HighShelf, 6_000.0, 4.0, SHELF_Q)],
        ),
        preset(
            "Treble cut",
            "−4 dB above about 6 kHz, for harsh recordings",
            &[filter(HighShelf, 6_000.0, -4.0, SHELF_Q)],
        ),
        preset(
            "Vocal clarity",
            "Less mud at 250 Hz, more presence at 3 kHz",
            &[
                filter(Bell, 250.0, -2.0, BELL_Q),
                filter(Bell, 3_000.0, 3.0, BELL_Q),
            ],
        ),
        preset(
            "Loudness",
            "For low volume: +6 dB below 80 Hz, +3 dB above 10 kHz",
            &[
                filter(LowShelf, 80.0, 6.0, SHELF_Q),
                filter(HighShelf, 10_000.0, 3.0, SHELF_Q),
            ],
        ),
        preset(
            "Speech",
            "Podcasts and calls: −6 dB below 100 Hz, +3 dB at 2.5 kHz",
            &[
                filter(LowShelf, 100.0, -6.0, SHELF_Q),
                filter(Bell, 2_500.0, 3.0, BELL_Q),
            ],
        ),
    ]
}

/// A simulation's layers beyond its voicing, as docs/04 §3 lists them: the
/// low end's −3 dB point, and how much dynamics, space and stereo width.
/// `None` where the system has none. Their DSP arrives in P9; until then
/// only the voicing plays.
struct Layers {
    /// Where the low end is 3 dB down, Hz.
    low_end: Option<f64>,
    /// Dynamics, %.
    dynamics: Option<f64>,
    /// Space, %.
    space: Option<f64>,
    /// Stereo width, % (100 = as recorded, 0 = mono).
    width: f64,
}

/// A simulation preset: its voicing as the curve, its other layers, and
/// tags for its card.
fn simulation(
    name: &str,
    description: &str,
    tags: &[&str],
    voicing: &[Option<BandSpec>],
    layers: &Layers,
) -> Preset {
    let percent = |v: f64| Percent::try_new(v).ok();
    let mut p = preset(name, description, voicing);
    p.kind = PresetKind::Simulation;
    p.meta.tags = tags.iter().map(|&t| t.to_owned()).collect();
    p.sim = Some(SimLayers {
        voicing: None,
        bass_extension: layers.low_end.and_then(|hz| {
            Some(BassExtension {
                corner: Hertz::try_new(hz).ok()?,
                amount: percent(100.0)?,
            })
        }),
        dynamics: layers
            .dynamics
            .and_then(percent)
            .map(|amount| Dynamics { amount }),
        space: layers
            .space
            .and_then(percent)
            .map(|amount| Space { amount }),
        stereo: percent(layers.width).map(|width| Stereo { width }),
    });
    p
}

/// Layers with a low end and a width only: no dynamics, no space.
const fn dry(low_end: Option<f64>, width: f64) -> Layers {
    Layers {
        low_end,
        dynamics: None,
        space: None,
        width,
    }
}

/// The twelve sound-system simulations (docs/04 §3), in card order: four to
/// a row on the Simulate screen. The curve is the voicing; `sim.voicing`
/// stays empty, so the voicing is never stored twice.
#[must_use]
pub fn simulations() -> Vec<Preset> {
    let mut all = first_row();
    all.extend(second_row());
    all.extend(third_row());
    all
}

/// Monitors, hi-fi and the club.
fn first_row() -> Vec<Preset> {
    vec![
        simulation(
            "Studio Monitor",
            "Nearfield monitors: flat and dry",
            &["NEARFIELD", "FLAT", "DRY"],
            &[],
            &dry(Some(45.0), 100.0),
        ),
        simulation(
            "Hi-Fi Floorstanders",
            "A gentle house curve: fuller low end, a soft top",
            &["LIVING ROOM", "WARM", "WIDER"],
            &[
                filter(LowShelf, 100.0, 3.0, SHELF_Q),
                filter(HighShelf, 1_000.0, -2.0, 0.4),
            ],
            &Layers {
                space: Some(15.0),
                ..dry(Some(35.0), 115.0)
            },
        ),
        simulation(
            "Bookshelf Hi-Fi",
            "Small speakers with a port bump at 100 Hz",
            &["LIVING ROOM", "PORT BUMP"],
            &[filter(Bell, 100.0, 2.0, 0.9)],
            &Layers {
                space: Some(20.0),
                ..dry(Some(55.0), 100.0)
            },
        ),
        simulation(
            "Club Sound System",
            "Big sub, scooped low mids, bright top, mono bass",
            &["CLUB", "PUNCHY", "MONO BASS"],
            &[
                filter(Bell, 50.0, 8.0, 0.8),
                filter(Bell, 100.0, 3.0, BELL_Q),
                filter(Bell, 400.0, -3.0, BELL_Q),
                filter(Bell, 3_000.0, 2.0, BELL_Q),
                filter(HighShelf, 10_000.0, 3.0, SHELF_Q),
            ],
            &Layers {
                low_end: Some(35.0),
                dynamics: Some(75.0),
                space: Some(30.0),
                width: 100.0,
            },
        ),
    ]
}

/// Places: a hall, a jazz club, a festival, a car.
fn second_row() -> Vec<Preset> {
    vec![
        simulation(
            "Concert Hall",
            "Warmth and distance: the air takes the top off",
            &["HALL", "2.0 S", "WIDE"],
            &[
                filter(LowShelf, 150.0, 2.0, SHELF_Q),
                filter(HighShelf, 8_000.0, -3.0, SHELF_Q),
            ],
            &Layers {
                space: Some(40.0),
                ..dry(Some(40.0), 140.0)
            },
        ),
        simulation(
            "Jazz Club",
            "A warm, small room",
            &["SMALL ROOM", "0.6 S", "WARM"],
            &[
                filter(Bell, 250.0, 2.0, 0.7),
                filter(HighShelf, 9_000.0, -2.0, SHELF_Q),
            ],
            &Layers {
                low_end: Some(50.0),
                dynamics: Some(25.0),
                space: Some(25.0),
                width: 105.0,
            },
        ),
        simulation(
            "Open-Air Festival",
            "Huge sub and presence, the top lost to distance",
            &["OUTDOORS", "SUB", "NARROWER"],
            &[
                filter(Bell, 50.0, 6.0, BELL_Q),
                filter(Bell, 2_000.0, 2.0, BELL_Q),
                filter(HighShelf, 10_000.0, -3.0, SHELF_Q),
            ],
            &Layers {
                dynamics: Some(50.0),
                ..dry(Some(40.0), 85.0)
            },
        ),
        simulation(
            "Car Audio",
            "Cabin gain below 60 Hz, a close image",
            &["CABIN", "BASS", "CLOSE"],
            &[
                filter(LowShelf, 60.0, 10.0, SHELF_Q),
                filter(Bell, 250.0, -2.0, BELL_Q),
                filter(HighShelf, 8_000.0, 2.0, SHELF_Q),
            ],
            &Layers {
                low_end: Some(30.0),
                dynamics: Some(50.0),
                space: Some(10.0),
                width: 80.0,
            },
        ),
    ]
}

/// Home cinema, and the characters: valve radio, jukebox, telephone.
fn third_row() -> Vec<Preset> {
    vec![
        simulation(
            "Home Cinema",
            "Clear dialogue, a gentle top",
            &["LIVING ROOM", "DIALOGUE", "WIDE"],
            &[
                filter(Bell, 2_500.0, 2.0, BELL_Q),
                filter(HighShelf, 6_000.0, -1.5, 0.5),
            ],
            &Layers {
                low_end: Some(30.0),
                dynamics: Some(25.0),
                space: Some(20.0),
                width: 130.0,
            },
        ),
        simulation(
            "Vintage Valve Radio",
            "A small cabinet: no deep bass, no top, a forward middle",
            &["CABINET", "VALVE", "MONO"],
            &[
                filter(HighPass, 120.0, 0.0, SHELF_Q),
                filter(Bell, 1_000.0, 3.0, 0.7),
                filter(LowPass, 5_000.0, 0.0, SHELF_Q),
            ],
            &Layers {
                low_end: None,
                dynamics: Some(40.0),
                space: Some(10.0),
                width: 0.0,
            },
        ),
        simulation(
            "Jukebox Diner",
            "Round bass, a soft top, nearly mono",
            &["SMALL ROOM", "ROUND", "MONO-ISH"],
            &[
                filter(Bell, 100.0, 4.0, BELL_Q),
                filter(Bell, 800.0, -2.0, BELL_Q),
                filter(LowPass, 8_000.0, 0.0, SHELF_Q),
            ],
            &Layers {
                low_end: Some(70.0),
                dynamics: Some(25.0),
                space: Some(25.0),
                width: 30.0,
            },
        ),
        simulation(
            "Telephone",
            "300 Hz to 3.4 kHz, for fun",
            &["NARROW BAND", "MONO", "FUN"],
            &[
                filter(HighPass, 300.0, 0.0, SHELF_Q),
                filter(LowPass, 3_400.0, 0.0, SHELF_Q),
            ],
            &Layers {
                dynamics: Some(40.0),
                ..dry(None, 0.0)
            },
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{PresetCodec, SkyEqToml};
    use crate::layout::{Bands, Layout};
    use crate::solver::{GraphicSolver, MinimaxAdaptive, grid_freq};
    use crate::target::{Evaluate, Point, Shape, Target};
    use skyeq_core::units::SampleRate;

    #[test]
    fn eight_presets_every_filter_valid_and_round_tripping() {
        let all = presets();
        assert_eq!(all.len(), 8);
        let expected = [0, 1, 1, 1, 1, 2, 2, 2];
        for (p, n) in all.iter().zip(expected) {
            let Curve::Parametric(f) = &p.curve else {
                unreachable!()
            };
            assert_eq!(f.len(), n, "{}: a filter constant is out of range", p.name);
            let text = SkyEqToml.encode(p).unwrap();
            assert_eq!(&SkyEqToml.decode(&text).unwrap(), p);
        }
    }

    #[test]
    fn boosts_stay_within_protects_ceiling() {
        for p in presets() {
            let peak = (0..241)
                .map(|i| p.curve.db_at(Hertz::try_new(grid_freq(i)).unwrap()))
                .fold(f64::MIN, f64::max);
            assert!(peak <= 6.0 + 1e-9, "{}: peaks at {peak:.2} dB", p.name);
        }
    }

    #[test]
    fn graphic_layouts_play_them_accurately() {
        // A preset on a graphic layout: its curve sampled as a target, then
        // solved (the panel's accuracy figure for it).
        for p in presets() {
            for layout in [Layout::Bands31, Layout::Bands12] {
                let points = (0..241)
                    .map(|i| {
                        let freq = Hertz::try_new(grid_freq(i)).unwrap();
                        Point {
                            freq,
                            gain: Decibels::try_new(p.curve.db_at(freq)).unwrap(),
                        }
                    })
                    .collect();
                let target = Target::try_new(points).unwrap();
                let s = MinimaxAdaptive.solve(&target, &layout, SampleRate::Hz48000);
                let e = s.max_error.get();
                println!("{:<14} {:>2} bands: {e:.3} dB", p.name, layout.count());
                assert!(e <= 0.5, "{} on {layout:?}: {e:.3} dB", p.name);
            }
        }
    }

    #[test]
    fn twelve_simulations_valid_and_round_tripping() {
        let all = simulations();
        assert_eq!(all.len(), 12);
        let filters = [0, 2, 1, 5, 2, 2, 3, 3, 2, 3, 3, 2];
        let low_end = [
            45.0, 35.0, 55.0, 35.0, 40.0, 50.0, 40.0, 30.0, 30.0, 0.0, 70.0, 0.0,
        ];
        for ((p, n), hz) in all.iter().zip(filters).zip(low_end) {
            let Curve::Parametric(f) = &p.curve else {
                unreachable!()
            };
            assert_eq!(f.len(), n, "{}: a filter constant is out of range", p.name);
            assert_eq!(p.kind, PresetKind::Simulation);
            assert!(!p.meta.tags.is_empty() && p.meta.tags.len() <= 3);
            let sim = p.sim.as_ref().unwrap();
            assert!(
                sim.voicing.is_none(),
                "{}: the curve is the voicing",
                p.name
            );
            assert!(
                sim.stereo.is_some(),
                "{}: the width is out of range",
                p.name
            );
            let corner = sim.bass_extension.map_or(0.0, |b| b.corner.get());
            assert!((corner - hz).abs() < 1e-9, "{}", p.name);
            let text = SkyEqToml.encode(p).unwrap();
            assert_eq!(&SkyEqToml.decode(&text).unwrap(), p);
        }
        let names: std::collections::HashSet<_> = all.iter().map(|p| &p.name).collect();
        assert_eq!(names.len(), 12);
    }

    #[test]
    fn the_telephone_passes_only_the_voice_band() {
        let phone = &simulations()[11];
        let at = |hz: f64| phone.curve.db_at(Hertz::try_new(hz).unwrap());
        assert!(at(1_000.0).abs() < 0.5);
        assert!(at(100.0) < -15.0 && at(10_000.0) < -15.0);
    }
}
