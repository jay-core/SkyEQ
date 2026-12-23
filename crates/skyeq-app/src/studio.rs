//! The session wired to the engine (card R-1).
//!
//! ```text
//! command ─→ plan (checked, nothing changed) ─→ render ─→ commit + snapshot
//! ```
//!
//! A command is committed only after its sound has rendered, so the state
//! you see and the sound you hear never disagree: if either step refuses,
//! nothing changes. The UI hands each returned snapshot to the audio thread.

use std::time::SystemTime;

use skyeq_core::filter::{BandSpec, FilterKind};
use skyeq_core::params::{Draft, ParamSnapshot, Transition};
use skyeq_core::units::{Decibels, Hertz, SampleRate, Unit};
use skyeq_engine::device::DeviceProfile;
use skyeq_engine::layout::Bands;
use skyeq_engine::preset::Curve;
use skyeq_engine::render::{Job, Render, RenderError, Rendered, Renderer};
use skyeq_engine::solver::{GraphicSolver, Solution};

use crate::command::{Command, CommandError, Editor};
use crate::log::EntryId;
use crate::session::{Apply, Navigate, Session};
use crate::state::{State, ViewAction};
use crate::view::{EqPanelModel, LiveInputs, Project};

/// Why a command did not take effect. Nothing changed.
#[derive(Clone, Debug, PartialEq)]
pub enum StudioError {
    /// The session refused it.
    Command(CommandError),
    /// Its sound could not be rendered.
    Render(RenderError),
}

/// A session, a renderer, the output device's profile and the stream rate.
#[derive(Debug)]
pub struct Studio<S: GraphicSolver> {
    /// The session.
    session: Session,
    /// The renderer.
    renderer: Renderer<S>,
    /// The device playing.
    device: DeviceProfile,
    /// The stream rate.
    rate: SampleRate,
    /// The latest render's solution.
    solution: Option<Solution>,
    /// How far the latest render turns the whole sound down, dB.
    turned_down: f64,
}

impl<S: GraphicSolver> Studio<S> {
    /// A studio at `start`, rendering with `solver` for `device` at `rate`.
    /// Call [`Self::snapshot`] once to get the first sound.
    pub fn new(start: State, solver: S, device: DeviceProfile, rate: SampleRate) -> Self {
        Self {
            session: Session::new(start),
            renderer: Renderer::new(solver),
            device,
            rate,
            solution: None,
            turned_down: 0.0,
        }
    }

    /// The output device changed (card R-3): its profile sets Protect from
    /// the next render on. Call [`Self::snapshot`] to hear it at once.
    pub fn set_device(&mut self, device: DeviceProfile) {
        self.device = device;
    }

    /// Renders the current state: the first sound, or the same sound at a
    /// new stream `rate`.
    ///
    /// # Errors
    /// [`RenderError`]; the previous sound and rate stay.
    pub fn snapshot<const N: usize>(
        &mut self,
        rate: SampleRate,
        transition: Transition,
    ) -> Result<ParamSnapshot<N>, RenderError> {
        let state = self.session.state.clone();
        let out = self.render(&state, rate, transition)?;
        self.rate = rate;
        Ok(self.show(out))
    }

    /// Applies `command` and returns what the audio thread plays now.
    ///
    /// # Errors
    /// [`StudioError`]; state, log and sound are unchanged.
    pub fn command<const N: usize>(
        &mut self,
        command: Command,
        at: SystemTime,
    ) -> Result<(EntryId, ParamSnapshot<N>), StudioError> {
        let command = self.exact::<N>(self.held(command));
        let plan = self.session.plan(command).map_err(StudioError::Command)?;
        let transition = plan.command.transition();
        let out = self
            .render(&plan.after, self.rate, transition)
            .map_err(StudioError::Render)?;
        let id = self.session.commit(plan, at);
        Ok((id, self.show(out)))
    }

    /// Keeps what the panel shows of a render, and returns its sound.
    fn show<const N: usize>(&mut self, out: Rendered<N>) -> ParamSnapshot<N> {
        self.turned_down = out.turned_down.get();
        self.solution = Some(out.solution);
        out.snapshot
    }

    /// The gains the bands stand at on this device.
    fn played_gains(&self) -> Vec<f64> {
        let state = Apply::state(&self.session);
        state.editor.layout().map_or_else(Vec::new, |layout| {
            state.sound.played_gains(layout, &self.device)
        })
    }

    /// The command for setting `band` to `gain`, as
    /// [`Session::band_command`], from where the bands stand on this device.
    #[must_use]
    pub fn band_command(&self, band: usize, gain: Decibels) -> Command {
        self.session
            .band_command_from(&self.played_gains(), band, gain)
    }

    /// `command` with every boost held to what this device allows at that
    /// frequency (card R-18), so no edit makes the rest of the sound
    /// quieter. A boost already past it (an imported curve) is not raised.
    fn held(&self, command: Command) -> Command {
        let state = Apply::state(&self.session);
        let gains = self.played_gains();
        let layout = state.editor.layout();
        let hold = |freq: Hertz, now: f64, want: f64| want.min(self.device.most_at(freq).max(now));
        let band_to = |band: usize, want: f64| {
            let now = gains.get(band).copied().unwrap_or(0.0);
            layout
                .and_then(|l| l.band(band))
                .map_or(want, |b| hold(b.center, now, want))
        };
        let db = |gain: f64, was: Decibels| Decibels::try_new(gain).unwrap_or(was);
        match command {
            Command::SetGain { band, gain } => Command::SetGain {
                band,
                gain: db(band_to(band, gain.get()), gain),
            },
            Command::Nudge { band, by } => {
                let (Some(layout), Some(&now)) = (layout, gains.get(band)) else {
                    return Command::Nudge { band, by };
                };
                let to = band_to(band, now + by.get());
                let set = state.sound.graphic_gains(layout);
                let from = set.get(band).copied().unwrap_or(now);
                Command::Nudge {
                    band,
                    by: db(to - from, by),
                }
            }
            Command::Draw { gains } => Command::Draw {
                gains: gains
                    .into_iter()
                    .map(|(band, gain)| (band, db(band_to(band, gain.get()), gain)))
                    .collect(),
            },
            Command::SetFilter { index, spec } => {
                let now = match &state.sound.curve {
                    Curve::Parametric(list) => list.get(index).map_or(0.0, |f| f.gain.get()),
                    Curve::Points(_) => 0.0,
                };
                let gain = db(hold(spec.freq, now, spec.gain.get()), spec.gain);
                Command::SetFilter {
                    index,
                    spec: BandSpec { gain, ..spec },
                }
            }
            Command::AddFilter(spec) => {
                let gain = db(hold(spec.freq, 0.0, spec.gain.get()), spec.gain);
                Command::AddFilter(BandSpec { gain, ..spec })
            }
            other => other,
        }
    }

    /// `command`, or for a graphic curve entering Parametric, the bells the
    /// solver gives its bands (the same sound, now as filters you can move).
    /// They are solved for the curve alone: the device's correction stays
    /// the device's, added once by every render.
    fn exact<const N: usize>(&mut self, command: Command) -> Command {
        let state = Apply::state(&self.session).clone();
        let (Command::SetEditor(Editor::Parametric), Curve::Points(_), Some(layout)) =
            (&command, &state.sound.curve, state.editor.layout())
        else {
            return command;
        };
        let alone = DeviceProfile {
            correction: None,
            ..self.device.clone()
        };
        let Ok(Rendered { solution: s, .. }) = Self::render_on::<N>(
            &mut self.renderer,
            &alone,
            &state,
            self.rate,
            Transition::Crossfade,
        ) else {
            return command;
        };
        let bells = (0..layout.count())
            .filter_map(|i| layout.band(i))
            .zip(s.gains.iter().zip(&s.widths))
            .filter(|(_, (gain, _))| gain.get().abs() > 0.0)
            .map(|(b, (&gain, &q))| BandSpec {
                kind: FilterKind::Bell,
                freq: b.center,
                gain,
                q,
            })
            .collect();
        Command::ToParametric(bells)
    }

    /// The session.
    pub const fn session(&self) -> &Session {
        &self.session
    }

    /// Changes what the UI looks at (selection, …). Never changes the sound.
    pub fn view(&mut self, action: ViewAction) {
        self.session.view(action);
    }

    /// Starts a drag: its band edits become one log line.
    pub const fn begin_gesture(&mut self) {
        self.session.begin_gesture();
    }

    /// Ends the drag.
    pub const fn end_gesture(&mut self) {
        self.session.end_gesture();
    }

    /// The stream rate rendered for.
    pub const fn rate(&self) -> SampleRate {
        self.rate
    }

    /// The device playing.
    #[must_use]
    pub const fn device(&self) -> &DeviceProfile {
        &self.device
    }

    /// The EQ panel's model.
    #[must_use]
    pub fn panel(&self) -> EqPanelModel {
        let live = LiveInputs {
            solution: self.solution.clone(),
            profile: Some(self.device.clone()),
            turned_down: self.turned_down,
            ..LiveInputs::default()
        };
        self.session.project(&live)
    }

    /// `state`'s sound: the curve rendered on its editor's layout, or unity
    /// when bypassed (Protect stays on either way).
    fn render<const N: usize>(
        &mut self,
        state: &State,
        rate: SampleRate,
        transition: Transition,
    ) -> Result<Rendered<N>, RenderError> {
        Self::render_on::<N>(&mut self.renderer, &self.device, state, rate, transition)
    }

    /// As [`Self::render`], for `device`.
    fn render_on<const N: usize>(
        renderer: &mut Renderer<S>,
        device: &DeviceProfile,
        state: &State,
        rate: SampleRate,
        transition: Transition,
    ) -> Result<Rendered<N>, RenderError> {
        let preset = state
            .sound
            .to_preset(state.sound.preset.as_deref().unwrap_or_default());
        let job = Job {
            preset: &preset,
            how: state.editor.realization(),
            device,
            rate,
            transition,
        };
        let mut out = renderer.render::<N>(&job)?;
        if state.bypass {
            let draft = Draft {
                bypass: true,
                transition,
                ..Draft::<N>::FLAT
            };
            out.snapshot = renderer.stamp(&draft, device, rate)?;
            out.turned_down = Decibels::ZERO;
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skyeq_core::params::Seal;
    use skyeq_engine::device::{ClassDefaults, DeviceClass};
    use skyeq_engine::layout::Layout;
    use skyeq_engine::solver::Naive;

    const T: SystemTime = SystemTime::UNIX_EPOCH;

    fn studio() -> Studio<Naive> {
        let device = DeviceProfile::defaults(DeviceClass::Unknown, "test");
        Studio::new(State::start(), Naive, device, SampleRate::Hz48000)
    }

    #[test]
    fn a_command_renders_then_commits() {
        let mut s = studio();
        let first: ParamSnapshot<31> = s
            .snapshot(SampleRate::Hz48000, Transition::Crossfade)
            .unwrap();
        let gain = Decibels::try_new(6.0).unwrap();
        let (_, next) = s
            .command::<31>(Command::SetGain { band: 17, gain }, T)
            .unwrap();
        assert!(next.generation() > first.generation());
        let panel = s.panel();
        assert_eq!(panel.bands.len(), 31);
        let peak = panel.achieved.iter().copied().fold(f64::MIN, f64::max);
        assert!(
            (peak - 6.0).abs() < 0.5,
            "the drawn curve is the rendered one: {peak:.2} dB"
        );
    }

    #[test]
    fn a_simulation_plays_its_layers_until_flattened_or_bypassed() {
        let laptop = DeviceProfile::defaults(DeviceClass::LaptopSpeakers, "laptop");
        let mut s = Studio::new(State::start(), Naive, laptop, SampleRate::Hz48000);
        let club = skyeq_engine::builtin::simulations()
            .into_iter()
            .find(|p| p.name == "Club Sound System")
            .unwrap();
        let (_, played) = s
            .command::<31>(Command::ApplyPreset(Box::new(club)), T)
            .unwrap();
        assert!(!played.layers().is_off(), "the club's layers play");
        let gain = Decibels::try_new(2.0).unwrap();
        let (_, edited) = s
            .command::<31>(Command::SetGain { band: 10, gain }, T)
            .unwrap();
        assert_eq!(edited.layers(), played.layers(), "an edit keeps them");
        let (_, bypassed) = s.command::<31>(Command::Bypass(true), T).unwrap();
        assert!(bypassed.layers().is_off(), "bypass passes them by");
        s.command::<31>(Command::Bypass(false), T).unwrap();
        let (_, flat) = s.command::<31>(Command::Flatten, T).unwrap();
        assert!(flat.layers().is_off(), "flat is no change at all");
        let (_, back) = s.command::<31>(Command::Undo, T).unwrap();
        assert_eq!(back.layers(), played.layers(), "undo brings them back");
    }

    #[test]
    fn entering_parametric_leaves_the_correction_to_the_device() {
        let mut device = DeviceProfile::defaults(DeviceClass::Unknown, "test");
        let dip = BandSpec {
            kind: FilterKind::Bell,
            freq: skyeq_core::units::Hertz::try_new(2_000.0).unwrap(),
            gain: Decibels::try_new(4.0).unwrap(),
            q: skyeq_core::units::Q::try_new(1.0).unwrap(),
        };
        device.correction = Some(Curve::Parametric(vec![dip]));
        let mut s = Studio::new(State::start(), Naive, device, SampleRate::Hz48000);
        s.snapshot::<31>(SampleRate::Hz48000, Transition::Crossfade)
            .unwrap();
        s.command::<31>(Command::SetEditor(Editor::Parametric), T)
            .unwrap();
        let state = Apply::state(s.session());
        assert_eq!(state.sound.curve, Curve::Parametric(Vec::new()));
        assert_eq!(
            s.solution.as_ref().map(|x| x.gains.len()),
            Some(1),
            "the correction plays once"
        );
    }

    #[test]
    fn nothing_changes_when_the_sound_cannot_render() {
        let mut s = studio();
        let before = s.session().clone();
        let gain = Decibels::try_new(3.0).unwrap();
        // 31 bands do not fit a 12-section chain.
        let refused = s.command::<12>(Command::SetGain { band: 0, gain }, T);
        assert!(matches!(
            refused,
            Err(StudioError::Render(RenderError::TooManyBands { .. }))
        ));
        assert_eq!(s.session(), &before);
    }

    #[test]
    fn a_graphic_curve_enters_parametric_with_the_same_sound() {
        let mut s = studio();
        s.snapshot::<31>(SampleRate::Hz48000, Transition::Crossfade)
            .unwrap();
        for (band, db) in [(3, 6.0), (12, -4.0), (17, 3.0), (28, 5.0)] {
            let gain = Decibels::try_new(db).unwrap();
            s.command::<31>(Command::SetGain { band, gain }, T).unwrap();
        }
        let graphic = s.panel().achieved;
        let solved = s.solution.clone().unwrap();
        s.command::<31>(Command::SetEditor(Editor::Parametric), T)
            .unwrap();
        let state = Apply::state(s.session());
        assert_eq!(state.editor, Editor::Parametric);
        let Curve::Parametric(filters) = &state.sound.curve else {
            panic!("Parametric holds filters");
        };
        let layout = Layout::Bands31;
        let played: Vec<(f64, f64, f64)> = (0..layout.count())
            .filter_map(|i| layout.band(i))
            .zip(solved.gains.iter().zip(&solved.widths))
            .filter(|(_, (gain, _))| gain.get() != 0.0)
            .map(|(b, (gain, q))| (b.center.get(), gain.get(), q.get()))
            .collect();
        let kept: Vec<(f64, f64, f64)> = filters
            .iter()
            .map(|f| (f.freq.get(), f.gain.get(), f.q.get()))
            .collect();
        assert_eq!(kept, played, "the same bells, so the same sound");
        let parametric = s.panel().achieved;
        let worst = graphic
            .iter()
            .zip(&parametric)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        assert!(worst < 1e-6, "the drawn curve moved by {worst:e} dB");
    }

    #[test]
    fn graphic_to_parametric_and_back_keeps_the_bands_and_the_scale() {
        let mut s = studio();
        s.snapshot::<31>(SampleRate::Hz48000, Transition::Crossfade)
            .unwrap();
        for band in 0..12 {
            let gain = Decibels::try_new(12.0).unwrap();
            s.command::<31>(Command::SetGain { band, gain }, T).unwrap();
        }
        let before = s.panel();
        s.command::<31>(Command::SetEditor(Editor::Parametric), T)
            .unwrap();
        s.command::<31>(Command::SetEditor(Editor::Graphic31), T)
            .unwrap();
        let after = s.panel();
        let gains = |p: &crate::view::EqPanelModel| -> Vec<f64> {
            p.bands.iter().map(|b| b.gain.get()).collect()
        };
        assert_eq!(gains(&after), gains(&before), "the bands come back as set");
        assert_eq!(after.range, before.range, "and the scale stays ±12 dB");
    }

    #[test]
    fn a_filter_changed_in_parametric_is_what_graphic_shows() {
        let mut s = studio();
        s.snapshot::<31>(SampleRate::Hz48000, Transition::Crossfade)
            .unwrap();
        let gain = Decibels::try_new(6.0).unwrap();
        s.command::<31>(Command::SetGain { band: 10, gain }, T)
            .unwrap();
        s.command::<31>(Command::SetEditor(Editor::Parametric), T)
            .unwrap();
        s.command::<31>(Command::Flatten, T).unwrap();
        s.command::<31>(Command::SetEditor(Editor::Graphic31), T)
            .unwrap();
        assert!(s.panel().bands.iter().all(|b| b.gain.get() == 0.0));
    }

    #[test]
    fn a_slider_goes_as_far_as_it_works_on_the_output() {
        let twenty = Decibels::try_new(20.0).unwrap();
        for (class, bass) in [
            (DeviceClass::LaptopSpeakers, 6.0),
            (DeviceClass::Unknown, 6.0),
            (DeviceClass::Headphones, 12.0),
        ] {
            let device = DeviceProfile::defaults(class, "test");
            let mut s = Studio::new(State::start(), Naive, device, SampleRate::Hz48000);
            for band in 0..31 {
                s.command::<31>(s.band_command(band, twenty), T).unwrap();
                s.command::<31>(Command::Nudge { band, by: twenty }, T)
                    .unwrap();
            }
            let panel = s.panel();
            let gain = |band: usize| panel.bands[band].gain.get();
            assert_eq!((gain(5), gain(17), gain(30)), (bass, 12.0, 12.0));
            assert_eq!(panel.range.get(), 12.0);
            let by = Decibels::try_new(-1.0).unwrap();
            s.command::<31>(Command::Nudge { band: 5, by }, T).unwrap();
            assert_eq!(s.panel().bands[5].gain.get(), bass - 1.0);
        }
    }

    #[test]
    fn a_boost_never_turns_the_rest_of_the_sound_down() {
        use skyeq_engine::solver::MinimaxAdaptive;
        for class in [DeviceClass::LaptopSpeakers, DeviceClass::Headphones] {
            let device = DeviceProfile::defaults(class, "test");
            let mut s = Studio::new(State::start(), MinimaxAdaptive, device, SampleRate::Hz48000);
            for gain in [6.0, 9.0, 12.0] {
                let gain = Decibels::try_new(gain).unwrap();
                s.command::<31>(Command::Flatten, T).unwrap();
                let gains = (0..10).map(|band| (band, gain)).collect();
                let (_, sound) = s.command::<31>(Command::Draw { gains }, T).unwrap();
                let held = 20.0 * sound.ceiling().get().log10();
                assert!(held > -0.5, "the whole sound is turned down {held:.2} dB");
                let (far, off) = (s.panel().achieved[200], s.panel().accuracy.get());
                assert!(
                    far.abs() <= off + 1e-9 && off < 1.0,
                    "{far:.2} dB of {off:.2}"
                );
            }
        }
    }

    #[test]
    fn a_preset_past_the_limit_is_held_here_and_whole_elsewhere() {
        let boom = |db: f64| {
            let mut sound = crate::state::Sound::flat(Layout::Bands31);
            let mut gains = vec![0.0; 31];
            gains[5] = db;
            sound.curve = crate::state::graphic_curve(Layout::Bands31, &gains);
            Command::ApplyPreset(Box::new(sound.to_preset("Boom")))
        };
        let laptop = DeviceProfile::defaults(DeviceClass::LaptopSpeakers, "laptop");
        let mut s = Studio::new(State::start(), Naive, laptop, SampleRate::Hz48000);
        s.command::<31>(boom(10.3), T).unwrap();
        assert_eq!(s.panel().bands[5].gain.get(), 6.0);
        assert_eq!(s.panel().turned_down, Decibels::ZERO);
        s.set_device(DeviceProfile::defaults(DeviceClass::Headphones, "ears"));
        assert!((s.panel().bands[5].gain.get() - 10.3).abs() < 1e-9);
        s.command::<31>(Command::SetPreamp(Decibels::try_new(-6.0).unwrap()), T)
            .unwrap();
        s.command::<31>(boom(14.0), T).unwrap();
        assert_eq!(s.panel().bands[5].gain.get(), 12.0);
    }

    #[test]
    fn filters_that_add_up_past_the_limit_turn_the_sound_down_and_say_so() {
        let device = DeviceProfile::defaults(DeviceClass::Headphones, "test");
        let mut s = Studio::new(State::start(), Naive, device, SampleRate::Hz48000);
        s.command::<31>(Command::SetEditor(Editor::Parametric), T)
            .unwrap();
        let bell = Command::AddFilter(BandSpec {
            kind: FilterKind::Bell,
            freq: Hertz::try_new(1_000.0).unwrap(),
            gain: Decibels::try_new(20.0).unwrap(),
            q: skyeq_core::units::Q::try_new(1.0).unwrap(),
        });
        s.command::<31>(bell.clone(), T).unwrap();
        assert_eq!(s.panel().turned_down, Decibels::ZERO, "one is held to +12");
        s.command::<31>(bell, T).unwrap();
        let down = s.panel().turned_down.get();
        assert!((down - 12.0).abs() < 0.1, "two make +24: {down:.2} dB");
    }

    /// Card R-4's exit number: after an edit, every model the window reads
    /// takes under 2 ms (31 bands, a log of 1 500 lines). The render (the
    /// solver, card P1-6's own 16 ms target) is timed and printed beside it.
    /// Run with `--release --ignored`; a debug build is many times slower.
    #[test]
    #[ignore = "a timing: run in a release build"]
    fn the_window_side_takes_under_2_ms_an_edit() {
        use skyeq_engine::solver::MinimaxAdaptive;
        let device = DeviceProfile::defaults(DeviceClass::Unknown, "test");
        let mut s = Studio::new(State::start(), MinimaxAdaptive, device, SampleRate::Hz48000);
        let edit = |i: u32| Command::SetGain {
            band: usize::try_from((i * 7) % 31).unwrap(),
            gain: Decibels::try_new(f64::from((i * 13) % 25) - 12.0).unwrap(),
        };
        for i in 0..1_000 {
            s.command::<31>(edit(i), T).unwrap();
        }
        let ms = |start: std::time::Instant| start.elapsed().as_secs_f64() * 1_000.0;
        let mut parts: Vec<[f64; 3]> = (1_000..1_500)
            .map(|i| {
                let start = std::time::Instant::now();
                s.command::<31>(edit(i), T).unwrap();
                let render = ms(start);
                let start = std::time::Instant::now();
                std::hint::black_box(s.panel());
                let panel = ms(start);
                let start = std::time::Instant::now();
                std::hint::black_box(s.session().window());
                [render, panel, ms(start)]
            })
            .collect();
        let mut column = |k: usize| {
            parts.sort_by(|a, b| a[k].total_cmp(&b[k]));
            (parts[250][k], parts[495][k])
        };
        let (render, panel, window) = (column(0), column(1), column(2));
        println!(
            "ms, median / 99th percentile: render {:.3} / {:.3}, panel model {:.3} / {:.3}, window model {:.3} / {:.3}",
            render.0, render.1, panel.0, panel.1, window.0, window.1
        );
        assert!(
            panel.1 + window.1 < 2.0,
            "the models take {:.3} ms",
            panel.1 + window.1
        );
    }
}
