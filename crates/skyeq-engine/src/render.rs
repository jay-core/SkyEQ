//! From a preset to what the audio thread plays (cards P1-6, P1-9).
//!
//! ```text
//! preset curve ─┐
//! device correction ─┼→ target → solver (graphic) ─┐
//!               └──────────→ filters (parametric) ─┴→ Draft → seal → ParamSnapshot
//! ```
//!
//! Runs off the audio thread, after every command that changes the sound.

use skyeq_core::bass_boost::BassShelf;
use skyeq_core::filter::{BandSpec, FilterKind};
use skyeq_core::layers::{BASS_CORNER_MAX, BASS_CORNER_MIN, LayerDraft, StereoImage, VirtualBass};
use skyeq_core::params::{Draft, ParamSnapshot, Seal, Transition};
use skyeq_core::units::{Decibels, Hertz, Percent, SampleRate, Unit, UnitError};

use crate::device::{DeviceProfile, ToProtect};
use crate::layout::{Bands, Layout};
use crate::preset::{Curve, Preset, SimLayers};
use crate::solver::{GRID_POINTS, GraphicSolver, Solution, grid_freq, response};
use crate::target::{Evaluate, Point, Shape, Target, TargetError, check};

/// How the curve becomes bands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Realization {
    /// Solved onto a graphic layout.
    Graphic(Layout),
    /// The preset's filters, used as they are (Parametric editor).
    Parametric,
}

/// Why rendering failed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RenderError {
    /// A band is invalid at this sample rate (e.g. above Nyquist).
    Unit(UnitError),
    /// More bands than the chain has sections.
    TooManyBands {
        /// Bands needed.
        needed: usize,
        /// Sections available.
        available: usize,
    },
    /// A points curve is not a valid target (empty or unordered).
    Target(TargetError),
    /// Parametric realization of a curve that has no filters (a points
    /// curve): it needs a graphic layout.
    NotParametric,
}

/// The result of one render.
#[derive(Clone, Debug, PartialEq)]
pub struct Rendered<const N: usize> {
    /// The solver's answer and accuracy (graphic), or the parametric curve's
    /// response on the same grid with zero error.
    pub solution: Solution,
    /// What the audio thread receives.
    pub snapshot: ParamSnapshot<N>,
    /// How far the whole sound is turned down because the filters add up to
    /// more boost than the device allows (Parametric only, card R-18).
    pub turned_down: Decibels,
}

/// The renderer: a solver and the generation counter.
#[derive(Clone, Debug)]
pub struct Renderer<S: GraphicSolver> {
    /// The solver in use.
    pub(crate) solver: S,
    /// Last generation stamped; increases by one per render.
    pub(crate) generation: u64,
}

/// One render request.
#[derive(Clone, Copy, Debug)]
pub struct Job<'a> {
    /// The sound.
    pub preset: &'a Preset,
    /// How the curve becomes bands.
    pub how: Realization,
    /// The device playing it.
    pub device: &'a DeviceProfile,
    /// The stream rate.
    pub rate: SampleRate,
    /// How the new sound takes over from the one playing.
    pub transition: Transition,
}

/// Rendering.
pub trait Render {
    /// Renders the job's preset for its device at its rate, onto a chain of
    /// `N` sections.
    ///
    /// # Errors
    /// [`RenderError`] if a band is invalid at the rate or there are more
    /// bands than `N`.
    fn render<const N: usize>(&mut self, job: &Job<'_>) -> Result<Rendered<N>, RenderError>;
}

impl<S: GraphicSolver> Renderer<S> {
    /// A renderer using `solver`, at generation 0.
    pub const fn new(solver: S) -> Self {
        Self {
            solver,
            generation: 0,
        }
    }

    /// Seals `draft` for `device` at `rate` with the next generation. Every
    /// snapshot the audio thread receives goes through here, so generations
    /// always increase (the processor ignores a repeated one).
    ///
    /// # Errors
    /// [`RenderError::Unit`] if the device profile is out of bounds or a band
    /// is invalid at `rate`.
    pub fn stamp<const N: usize>(
        &mut self,
        draft: &Draft<N>,
        device: &DeviceProfile,
        rate: SampleRate,
    ) -> Result<ParamSnapshot<N>, RenderError> {
        let protect = device.protect().map_err(RenderError::Unit)?;
        self.generation = self.generation.wrapping_add(1);
        ParamSnapshot::seal(draft, rate, &protect, self.generation).map_err(RenderError::Unit)
    }
}

/// The layers a simulation plays on `device` (card R-6, research C11).
///
/// - **Virtual bass** where the simulated system reaches lower than the
///   device: its corner is the device's floor (measured, or its class's
///   typical one), and only if that is above the system's own extension.
/// - **Dynamics** as the simulation sets it.
/// - **Stereo:** on headphones and earbuds a simulation of speakers becomes
///   crossfeed, unless it narrows the image (a mono system stays mono); on
///   anything else it is the simulation's width.
/// - **Space** waits for v2: stored, not played.
///
/// The device's Bass (card R-15) adds 10 % of virtual bass a step at its
/// floor, where that is 60 Hz or more and no simulation already does.
#[must_use]
pub fn layers_for(sim: Option<&SimLayers>, device: &DeviceProfile) -> LayerDraft {
    let own = bass_floor(device)
        .filter(|f| f.get() >= HARMONICS_FROM && device.bass.get() > 0.0)
        .and_then(|corner| {
            let amount = Percent::try_new(device.bass.get() * 10.0).ok()?;
            Some(VirtualBass { corner, amount })
        });
    let Some(sim) = sim else {
        return LayerDraft {
            bass: own,
            ..LayerDraft::OFF
        };
    };
    let bass = sim
        .bass_extension
        .and_then(|b| {
            let corner = bass_floor(device)?;
            (corner > b.corner).then_some(VirtualBass {
                corner,
                amount: b.amount,
            })
        })
        .or(own);
    let width = sim.stereo.map_or(Percent::HUNDRED, |s| s.width);
    let stereo = if device.class.on_the_ears() && width >= Percent::HUNDRED {
        StereoImage::Crossfeed(Percent::HUNDRED)
    } else {
        StereoImage::Width(width)
    };
    LayerDraft {
        bass,
        dynamics: sim.dynamics.map_or(Percent::ZERO, |d| d.amount),
        stereo,
    }
}

const HARMONICS_FROM: f64 = 60.0;
const SHELF_FROM: f64 = 100.0;

/// Bass's shelf on `device` (card R-15).
#[must_use]
pub fn bass_shelf_for(device: &DeviceProfile) -> BassShelf {
    let corner = bass_floor(device).map_or(SHELF_FROM, |f| (f.get() * 1.5).max(SHELF_FROM));
    BassShelf {
        corner: Hertz::try_new(corner.min(BASS_CORNER_MAX)).unwrap_or(BassShelf::OFF.corner),
        gain: device.bass,
    }
}

/// Where virtual bass starts on `device`: its measured floor, or its class's
/// typical one, if virtual bass can start there.
#[must_use]
pub fn bass_floor(device: &DeviceProfile) -> Option<Hertz> {
    let hz = device
        .floor
        .map(Unit::get)
        .or_else(|| device.class.typical_floor())
        .filter(|hz| (BASS_CORNER_MIN..=BASS_CORNER_MAX).contains(hz))?;
    Hertz::try_new(hz).ok()
}

/// The frequencies where `curve` has points of its own (none for filters),
/// after checking that a points curve is a valid target.
fn knots(curve: &Curve) -> Result<Vec<f64>, RenderError> {
    match curve {
        Curve::Points(points) => {
            check(points).map_err(RenderError::Target)?;
            Ok(points.iter().map(|p| p.freq.get()).collect())
        }
        Curve::Parametric(_) => Ok(Vec::new()),
    }
}

/// The preset's curve plus the device's correction, as a target. It is
/// sampled on the grid, at every band centre of `layout` and at each curve's
/// own points, so it is exact wherever the solver or the accuracy reads it
/// (filters are evaluated on their analog prototype, independent of rate).
/// It is held to the boost the device allows at each frequency, so the rest
/// of the sound never has to be turned down for it (card R-18).
fn target_of(
    preset: &Preset,
    device: &DeviceProfile,
    layout: Layout,
) -> Result<Target, RenderError> {
    let mut freqs: Vec<f64> = (0..GRID_POINTS).map(grid_freq).collect();
    freqs.extend(
        (0..layout.count())
            .filter_map(|i| layout.band(i))
            .map(|b| b.center.get()),
    );
    freqs.extend(knots(&preset.curve)?);
    if let Some(correction) = &device.correction {
        freqs.extend(knots(correction)?);
    }
    freqs.sort_by(f64::total_cmp);
    freqs.dedup_by(|a, b| (*a / *b - 1.0).abs() < 1e-12);
    let points = freqs
        .into_iter()
        .filter_map(|f| {
            let freq = Hertz::try_new(f).ok()?;
            let correction = device.correction.as_ref().map_or(0.0, |c| c.db_at(freq));
            let most = device.most_at(freq) - preset.preamp.get();
            let db = (preset.curve.db_at(freq) + correction).min(most);
            Some(Point {
                freq,
                gain: Decibels::try_new(db.clamp(Decibels::MIN, Decibels::MAX)).ok()?,
            })
        })
        .collect();
    Target::try_new(points).map_err(RenderError::Target)
}

/// Boost past the device's limit that is let through: the solver's own error.
const EASE_DB: f64 = 0.5;

/// How far `bands`, played with `preamp`, go past the boost `device` allows,
/// in dB (0 if they do not).
fn excess(solution: &Solution, preamp: Decibels, device: &DeviceProfile) -> f64 {
    let past = solution
        .achieved
        .iter()
        .enumerate()
        .filter_map(|(i, db)| {
            let freq = Hertz::try_new(grid_freq(i)).ok()?;
            Some(db + preamp.get() - device.most_at(freq))
        })
        .fold(0.0, f64::max);
    if past > EASE_DB { past } else { 0.0 }
}

/// The filters of a parametric curve.
fn filters(curve: &Curve) -> Result<&[BandSpec], RenderError> {
    match curve {
        Curve::Parametric(bands) => Ok(bands),
        Curve::Points(_) => Err(RenderError::NotParametric),
    }
}

impl<S: GraphicSolver> Render for Renderer<S> {
    fn render<const N: usize>(&mut self, job: &Job<'_>) -> Result<Rendered<N>, RenderError> {
        let Job {
            preset,
            how,
            device,
            rate,
            transition,
        } = *job;
        let (solution, bands) = match how {
            Realization::Graphic(layout) => {
                let solution =
                    self.solver
                        .solve(&target_of(preset, device, layout)?, &layout, rate);
                let bands: Vec<BandSpec> = (0..layout.count())
                    .filter_map(|i| layout.band(i))
                    .zip(solution.gains.iter().zip(&solution.widths))
                    .map(|(b, (&gain, &q))| BandSpec {
                        kind: FilterKind::Bell,
                        freq: b.center,
                        gain,
                        q,
                    })
                    .collect();
                (solution, bands)
            }
            Realization::Parametric => {
                let mut bands = filters(&preset.curve)?.to_vec();
                if let Some(correction) = &device.correction {
                    bands.extend_from_slice(filters(correction)?);
                }
                let solution = Solution {
                    gains: bands.iter().map(|b| b.gain).collect(),
                    widths: bands.iter().map(|b| b.q).collect(),
                    achieved: response(&bands, rate),
                    max_error: Decibels::ZERO,
                    iterations: 0,
                };
                (solution, bands)
            }
        };
        if bands.len() > N {
            return Err(RenderError::TooManyBands {
                needed: bands.len(),
                available: N,
            });
        }
        let mut draft = Draft::<N>::FLAT;
        let past = match how {
            Realization::Graphic(_) => 0.0,
            Realization::Parametric => excess(&solution, preset.preamp, device),
        };
        let turned_down = Decibels::try_new(past).unwrap_or(Decibels::ZERO);
        draft.preamp =
            Decibels::try_new(preset.preamp.get() - turned_down.get()).unwrap_or(preset.preamp);
        draft.lift = device.lift;
        draft.bass_shelf = bass_shelf_for(device);
        draft.layers = layers_for(preset.sim.as_ref(), device);
        draft.transition = transition;
        for (slot, band) in draft.bands.iter_mut().zip(bands) {
            *slot = Some(band);
        }
        let snapshot = self.stamp(&draft, device, rate)?;
        Ok(Rendered {
            solution,
            snapshot,
            turned_down,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{ClassDefaults, DeviceClass};
    use crate::preset::{Meta, PresetKind, SCHEMA_VERSION};
    use crate::solver::Naive;
    use skyeq_core::units::{Hertz, Q};

    fn preset(curve: Curve) -> Preset {
        Preset {
            schema_version: SCHEMA_VERSION,
            name: "test".to_owned(),
            kind: PresetKind::Yours,
            curve,
            preamp: Decibels::ZERO,
            sim: None,
            meta: Meta::default(),
        }
    }

    /// A job at 48 kHz with a glide.
    fn job<'a>(preset: &'a Preset, how: Realization, device: &'a DeviceProfile) -> Job<'a> {
        Job {
            preset,
            how,
            device,
            rate: SampleRate::Hz48000,
            transition: Transition::Glide,
        }
    }

    #[test]
    fn a_simulation_plays_the_layers_its_device_can_use() {
        let all = crate::builtin::simulations();
        let named = |n: &str| all.iter().find(|p| p.name == n).unwrap().sim.as_ref();
        let laptop = DeviceProfile::defaults(DeviceClass::LaptopSpeakers, "laptop");
        let phones = DeviceProfile::defaults(DeviceClass::Headphones, "phones");
        let shelf = DeviceProfile::defaults(DeviceClass::Speakers, "shelf");

        let club = named("Club Sound System");
        let on_laptop = layers_for(club, &laptop);
        assert_eq!(on_laptop.bass.map(|b| b.corner.get()), Some(150.0));
        assert!((on_laptop.dynamics.get() - 75.0).abs() < 1e-9);
        assert_eq!(on_laptop.stereo, StereoImage::Width(Percent::HUNDRED));
        let on_phones = layers_for(club, &phones);
        assert_eq!(on_phones.bass, None, "headphones play the bass itself");
        assert_eq!(on_phones.stereo, StereoImage::Crossfeed(Percent::HUNDRED));

        let jukebox = named("Jukebox Diner");
        assert!(layers_for(jukebox, &laptop).bass.is_some());
        assert_eq!(
            layers_for(jukebox, &shelf).bass,
            None,
            "the shelf reaches 50 Hz, lower than the jukebox's 70"
        );
        let telephone = named("Telephone");
        assert_eq!(
            layers_for(telephone, &phones).stereo,
            StereoImage::Width(Percent::ZERO),
            "a mono system stays mono on headphones"
        );
        assert_eq!(layers_for(None, &laptop), LayerDraft::OFF);

        let mut renderer = Renderer::new(Naive);
        let club_preset = all.iter().find(|p| p.name == "Club Sound System").unwrap();
        let played = renderer
            .render::<31>(&job(
                club_preset,
                Realization::Graphic(Layout::Bands31),
                &laptop,
            ))
            .unwrap();
        let flat = renderer
            .render::<31>(&job(
                &preset(club_preset.curve.clone()),
                Realization::Graphic(Layout::Bands31),
                &laptop,
            ))
            .unwrap();
        assert!(
            !played.snapshot.layers().is_off(),
            "the simulation's layers reach the snapshot"
        );
        assert!(flat.snapshot.layers().is_off(), "a plain preset has none");
    }

    #[test]
    fn renders_graphic_and_parametric_with_rising_generations() {
        let device = DeviceProfile::defaults(DeviceClass::Unknown, "test");
        let mut r = Renderer::new(Naive);
        let flat = preset(Curve::Points(vec![Point {
            freq: Hertz::ONE_KHZ,
            gain: Decibels::ZERO,
        }]));
        let graphic = Realization::Graphic(Layout::Bands31);
        let g: Rendered<31> = r.render(&job(&flat, graphic, &device)).unwrap();
        assert_eq!(g.solution.gains.len(), 31);
        assert_eq!(g.snapshot.generation(), 1);
        let bell = BandSpec {
            kind: FilterKind::Bell,
            freq: Hertz::ONE_KHZ,
            gain: Decibels::try_new(6.0).unwrap(),
            q: Q::BUTTERWORTH,
        };
        let filters = preset(Curve::Parametric(vec![bell]));
        let crossfade = Job {
            transition: Transition::Crossfade,
            ..job(&filters, Realization::Parametric, &device)
        };
        let p: Rendered<31> = r.render(&crossfade).unwrap();
        assert_eq!(p.snapshot.generation(), 2);
        let peak = p.solution.achieved.iter().copied().fold(f64::MIN, f64::max);
        assert!((peak - 6.0).abs() < 0.1, "peak {peak:.2} dB");
    }

    #[test]
    fn the_target_is_exact_at_band_centres() {
        // 1 kHz is not on the 241-point grid; the band must still get
        // exactly the gain that was set there.
        let device = DeviceProfile::defaults(DeviceClass::Unknown, "test");
        let mut r = Renderer::new(Naive);
        let set = preset(Curve::Points(vec![
            Point {
                freq: Hertz::try_new(800.0).unwrap(),
                gain: Decibels::ZERO,
            },
            Point {
                freq: Hertz::ONE_KHZ,
                gain: Decibels::try_new(-6.0).unwrap(),
            },
            Point {
                freq: Hertz::try_new(1250.0).unwrap(),
                gain: Decibels::ZERO,
            },
        ]));
        let graphic = Realization::Graphic(Layout::Bands31);
        let g: Rendered<31> = r.render(&job(&set, graphic, &device)).unwrap();
        let at_1k = g.solution.gains.get(17).unwrap().get();
        assert!((at_1k + 6.0).abs() < 1e-12, "band 1k got {at_1k}");
    }

    #[test]
    fn refuses_what_it_cannot_render() {
        let device = DeviceProfile::defaults(DeviceClass::Unknown, "test");
        let mut r = Renderer::new(Naive);
        let points = preset(Curve::Points(vec![]));
        let as_filters: Result<Rendered<12>, _> =
            r.render(&job(&points, Realization::Parametric, &device));
        assert_eq!(as_filters.err(), Some(RenderError::NotParametric));
        let twelve = Realization::Graphic(Layout::Bands12);
        let graphic: Result<Rendered<12>, _> = r.render(&job(&points, twelve, &device));
        assert_eq!(graphic.err(), Some(RenderError::Target(TargetError::Empty)));
        let flat = preset(Curve::Parametric(vec![]));
        let thirty_one = Realization::Graphic(Layout::Bands31);
        let small: Result<Rendered<12>, _> = r.render(&job(&flat, thirty_one, &device));
        assert_eq!(
            small.err(),
            Some(RenderError::TooManyBands {
                needed: 31,
                available: 12
            })
        );
    }
}
