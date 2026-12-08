//! The Rust state behind the `EqPanel` QML object.
//!
//! Thin by rule (card R-1): every method turns a QML call into a
//! `skyeq-app` command or reads the app's panel model. No sound-related
//! value is computed here.

use core::pin::Pin;
use std::time::SystemTime;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QList, QString};
use skyeq_app::command::{Command, Editor};
use skyeq_app::library::Library;
use skyeq_app::session::Apply;
use skyeq_app::state::{AbSide, State, ViewAction};
use skyeq_app::studio::{Studio, StudioError};
use skyeq_app::tray::{Notices, TrayWatch};
use skyeq_app::view::{BandRow, EqPanelModel};
use skyeq_core::params::{Seal, Transition};
use skyeq_core::units::{Decibels, SampleRate, Unit};
use skyeq_engine::device::{ClassDefaults, DeviceClass, DeviceProfile};
use skyeq_engine::layout::Region;
use skyeq_engine::solver::{GraphicSolver, MinimaxAdaptive, grid_freq};

use crate::bridge::qobject;
use crate::listen::ListenState;
use crate::measure::MeasureState;
use crate::presets;
use crate::system::SystemState;
use crate::{tray, view};

/// Sections of the chain the panel renders for (the 31-band layout).
pub(crate) const SECTIONS: usize = skyeq_app::listen::SECTIONS;

/// The solver in use (card P1-6, version 0.3); the accuracy the panel shows
/// is what it really achieves.
pub(crate) type Solver = MinimaxAdaptive;

/// What `EqPanel` holds.
#[expect(
    unreachable_pub,
    reason = "cxx-qt's generated QObject names this type in a public signature (E0446 if crate-private)"
)]
pub struct EqPanelRust {
    /// The session wired to the engine.
    pub(crate) studio: Studio<Solver>,
    /// The panel model, refreshed after every change.
    model: EqPanelModel,
    /// What the last action reported (why it was refused, or what a preset
    /// action did), shown in the status line until the next change.
    pub(crate) notice: Option<String>,
    /// The built-in presets and yours (card R-2).
    pub(crate) library: Library,
    /// The loaded preset's name, with " •" once changed.
    pub(crate) preset_name: QString,
    /// Built-in presets in the menu.
    pub(crate) builtin_count: i32,
    /// Your presets in the menu.
    pub(crate) yours_count: i32,
    /// Listen: the source and the stream.
    pub(crate) listen: ListenState,
    /// What Listen plays.
    pub(crate) source: QString,
    /// The output meters while playing.
    pub(crate) meter: QString,
    /// The analyzer's reading as JSON (card R-4); empty when nothing plays.
    pub(crate) analysis: QString,
    /// Where the reading shown comes from.
    pub(crate) reading_from: ReadingFrom,
    /// SkyEQ's output, the System-wide switch and each output's sound.
    pub(crate) system: SystemState,
    /// Where SkyEQ's sound goes.
    pub(crate) output: QString,
    /// The simulation cards as JSON (name, tags, voicing response); set
    /// once, since they never change.
    pub(crate) simulations: QString,
    /// What the tray icon follows (card UI-4).
    pub(crate) tray: TrayWatch,
    /// The tray icon: `on`, `bypassed` or `fault`.
    pub(crate) tray_state: QString,
    /// The tray icon's tooltip.
    pub(crate) tooltip: QString,
    /// One line of Protect status, for the tray panel.
    pub(crate) protect_line: QString,
    /// The Measure screen and every output's correction (card R-9).
    pub(crate) measure: MeasureState,
    /// The Measure screen's state as JSON.
    pub(crate) measurement: QString,
    /// Bumped after every change; QML re-reads the bands when it moves.
    pub(crate) revision: i32,
    /// Bands in the layout shown.
    pub(crate) band_count: i32,
    /// Selected band.
    pub(crate) selected: i32,
    /// Bypass on.
    pub(crate) bypass: bool,
    /// "A" or "B".
    pub(crate) side: QString,
    /// Worst error of the achieved curve, dB.
    pub(crate) accuracy: f64,
    /// Panel range, ± dB.
    pub(crate) range: f64,
    /// Undo is possible.
    pub(crate) can_undo: bool,
    /// Redo is possible.
    pub(crate) can_redo: bool,
    /// The status line.
    pub(crate) status: QString,
    /// Every model the window shows, as JSON (card R-4).
    pub(crate) view: QString,
}

impl Default for EqPanelRust {
    fn default() -> Self {
        let device = DeviceProfile::defaults(DeviceClass::Unknown, "This computer");
        let mut studio = Studio::new(
            State::start(),
            Solver::default(),
            device,
            SampleRate::Hz48000,
        );
        // The first render of a flat curve; if it were refused the panel
        // would still show the session, with the refusal in the status line.
        // Preset files that did not load are reported after that.
        let (library, problems) = presets::open_library();
        let simulations = view::simulations(&library);
        let notice = studio
            .snapshot::<SECTIONS>(SampleRate::Hz48000, Transition::Crossfade)
            .err()
            .map(|e| format!("{e:?}"))
            .or(problems);
        let (system, system_note) = SystemState::open(&mut studio);
        let (measure, measure_note) = MeasureState::open();
        let notice = notice.or(system_note).or(measure_note);
        let model = studio.panel();
        let listen = ListenState::default();
        let status = status_line(&studio, &listen, &system, notice.as_deref());
        let preset_name = presets::preset_label(&Apply::state(studio.session()).sound);
        let mut panel = Self {
            preset_name: QString::from(preset_name.as_str()),
            builtin_count: count(library.builtin().len()),
            yours_count: count(library.yours().len()),
            library,
            source: QString::from(listen.source_name().as_str()),
            listen,
            meter: QString::default(),
            analysis: QString::default(),
            reading_from: ReadingFrom::Live,
            output: QString::from(system.output_text().as_str()),
            simulations: QString::from(simulations.as_str()),
            tray: TrayWatch::new(Notices::new(system.settings().close_notice_shown)),
            tray_state: QString::default(),
            tooltip: QString::default(),
            protect_line: QString::default(),
            measure,
            measurement: QString::from(
                r#"{"phase":"idle","progress":0,"text":"","output":"","has":false}"#,
            ),
            system,
            band_count: i32::try_from(model.bands.len()).unwrap_or(0),
            accuracy: model.accuracy.get(),
            range: model.range.get(),
            bypass: model.bypassed,
            studio,
            model,
            notice,
            revision: 0,
            selected: 0,
            side: QString::from("A"),
            can_undo: false,
            can_redo: false,
            status: QString::from(status.as_str()),
            view: QString::default(),
        };
        panel.view = QString::from(view::view(&panel, &panel.model).as_str());
        let shown = tray::shown(&panel, SystemTime::now());
        panel.tray_state = QString::from(shown.icon.key());
        panel.tooltip = QString::from(shown.tooltip.as_str());
        panel.protect_line = QString::from(shown.protect.line());
        panel
    }
}

/// The status line: the system-wide sound, what plays, an imported preset's
/// preamp, what protects the sound and how it is rendered; or the last
/// action's notice.
fn status_line(
    studio: &Studio<Solver>,
    listen: &ListenState,
    system: &SystemState,
    notice: Option<&str>,
) -> String {
    notice.map_or_else(
        || {
            let playing = listen
                .describe()
                .unwrap_or_else(|| "Stopped: press Play to hear it".to_owned());
            let preamp = Apply::state(studio.session()).sound.preamp.get();
            let preamp = if preamp == 0.0 {
                String::new()
            } else {
                format!(" · preamp {preamp:.1} dB")
            };
            format!(
                "{} · {playing}{preamp} · Protect on · boost ceiling +{:.0} dB · {} solver",
                system.describe(),
                studio.max_boost().get(),
                Solver::NAME,
            )
        },
        str::to_owned,
    )
}

/// A QML index as a list index (negative → none).
pub(crate) fn index(i: i32) -> usize {
    usize::try_from(i).unwrap_or(usize::MAX)
}

/// Where the analyzer's reading on screen comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReadingFrom {
    /// What SkyEQ's output or Listen plays now.
    Live,
    /// Pink noise run through the sound in memory; kept until something
    /// is heard.
    Offline,
}

/// A list's length as a QML count.
fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// A QML number as a gain (clamped into the unit's range; NaN → 0 dB).
fn decibels(db: f64) -> Decibels {
    let db = if db.is_finite() { db } else { 0.0 };
    Decibels::try_new(db.clamp(Decibels::MIN, Decibels::MAX)).unwrap_or(Decibels::ZERO)
}

/// Plain words for a refusal.
pub(crate) fn refusal_text(e: &StudioError) -> String {
    skyeq_app::window::refusal(e)
}

/// A region's name, as the theme's colour table spells it.
pub(crate) const fn region_name(region: Region) -> &'static str {
    match region {
        Region::Low => "Low",
        Region::Body => "Body",
        Region::Presence => "Presence",
        Region::Air => "Air",
    }
}

impl qobject::EqPanel {
    /// The row of band `i`, if there is one.
    fn row(&self, i: i32) -> Option<&BandRow> {
        self.rust().model.bands.get(index(i))
    }

    pub(crate) fn band_freq(&self, i: i32) -> f64 {
        self.row(i).map_or(0.0, |b| b.center.get())
    }

    pub(crate) fn band_label(&self, i: i32) -> QString {
        QString::from(self.row(i).map_or("", |b| b.label))
    }

    pub(crate) fn band_gain(&self, i: i32) -> f64 {
        self.row(i).map_or(0.0, |b| b.gain.get())
    }

    pub(crate) fn band_solved(&self, i: i32) -> f64 {
        self.row(i).map_or(0.0, |b| b.solved.get())
    }

    pub(crate) fn band_region(&self, i: i32) -> QString {
        QString::from(self.row(i).map_or("", |b| region_name(b.region)))
    }

    /// The frequency of each point of [`Self::curve_db`].
    pub(crate) fn curve_hz(&self) -> QList<f64> {
        let points = self.rust().model.achieved.len();
        let hz: Vec<f64> = (0..points).map(grid_freq).collect();
        QList::from(hz.as_slice())
    }

    pub(crate) fn curve_db(&self) -> QList<f64> {
        QList::from(self.rust().model.achieved.as_slice())
    }

    pub(crate) fn set_gain(self: Pin<&mut Self>, i: i32, db: f64) {
        let command = self
            .rust()
            .studio
            .session()
            .band_command(index(i), decibels(db));
        self.run(command);
    }

    pub(crate) fn nudge(self: Pin<&mut Self>, i: i32, by: f64) {
        let by = decibels(by);
        self.run(Command::Nudge { band: index(i), by });
    }

    pub(crate) fn draw(self: Pin<&mut Self>, from: i32, to: i32, db: f64) {
        let gain = decibels(db);
        let (lo, hi) = (from.min(to), from.max(to));
        let gains = (lo..=hi).map(|b| (index(b), gain)).collect();
        self.run(Command::Draw { gains });
    }

    pub(crate) fn begin_drag(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().studio.begin_gesture();
    }

    pub(crate) fn end_drag(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().studio.end_gesture();
        self.refresh();
    }

    pub(crate) fn select(mut self: Pin<&mut Self>, i: i32) {
        self.as_mut()
            .rust_mut()
            .studio
            .view(ViewAction::Select(index(i)));
        self.refresh();
    }

    pub(crate) fn flatten(self: Pin<&mut Self>) {
        self.run(Command::Flatten);
    }

    pub(crate) fn set_layout(self: Pin<&mut Self>, bands: i32) {
        let editor = if bands == 12 {
            Editor::Graphic12
        } else {
            Editor::Graphic31
        };
        self.run(Command::SetEditor(editor));
    }

    pub(crate) fn toggle_bypass(self: Pin<&mut Self>) {
        let on = !self.rust().bypass;
        self.run(Command::Bypass(on));
    }

    pub(crate) fn switch_ab(self: Pin<&mut Self>) {
        self.run(Command::SwitchAb);
    }

    pub(crate) fn undo(self: Pin<&mut Self>) {
        self.run(Command::Undo);
    }

    pub(crate) fn redo(self: Pin<&mut Self>) {
        self.run(Command::Redo);
    }

    /// Sends `command` through the studio and shows the result. Returns
    /// true if it took effect.
    pub(crate) fn run(mut self: Pin<&mut Self>, command: Command) -> bool {
        let result = self
            .as_mut()
            .rust_mut()
            .studio
            .command::<SECTIONS>(command, SystemTime::now());
        let done = result.is_ok();
        match result {
            // The new sound goes to the audio thread if Listen is playing.
            Ok((_, snapshot)) => {
                let bypassed = Apply::state(self.rust().studio.session()).bypass;
                let mut panel = self.as_mut().rust_mut();
                panel.listen.send(&snapshot);
                panel.system.send(&snapshot);
                panel.tray.sent(Seal::generation(&snapshot), bypassed);
                panel.notice = None;
            }
            Err(e) => self.as_mut().rust_mut().notice = Some(refusal_text(&e)),
        }
        self.refresh();
        done
    }

    /// Copies the app's model into the QML properties.
    pub(crate) fn refresh(mut self: Pin<&mut Self>) {
        let model = self.rust().studio.panel();
        let session = self.rust().studio.session();
        let state = Apply::state(session);
        let selected = skyeq_app::session::Navigate::view_state(session).selected;
        let side = match state.side {
            AbSide::A => "A",
            AbSide::B => "B",
        };
        let preset_name = presets::preset_label(&state.sound);
        let (can_undo, can_redo) = (session.can_undo(), session.can_redo());
        let panel = self.rust();
        let status = status_line(
            &panel.studio,
            &panel.listen,
            &panel.system,
            panel.notice.as_deref(),
        );
        let (playing, source) = (panel.listen.running.is_some(), panel.listen.source_name());
        let (live, output) = (panel.system.live(), panel.system.output_text());
        let builtin_count = count(panel.library.builtin().len());
        let yours_count = count(panel.library.yours().len());
        let bands = count(model.bands.len());
        let mut this = self.as_mut();
        this.as_mut()
            .set_preset_name(QString::from(preset_name.as_str()));
        this.as_mut().set_builtin_count(builtin_count);
        this.as_mut().set_yours_count(yours_count);
        this.as_mut().playing_changed();
        this.as_mut().set_source(QString::from(source.as_str()));
        this.as_mut().system_wide_changed();
        this.as_mut().live_changed();
        this.as_mut().set_output(QString::from(output.as_str()));
        if !playing && !live {
            this.as_mut().set_meter(QString::default());
        }
        this.as_mut().set_band_count(bands);
        this.as_mut()
            .set_selected(i32::try_from(selected).unwrap_or(0));
        this.as_mut().set_bypass(model.bypassed);
        this.as_mut().set_side(QString::from(side));
        this.as_mut().set_accuracy(model.accuracy.get());
        this.as_mut().set_range(model.range.get());
        this.as_mut().set_can_undo(can_undo);
        this.as_mut().set_can_redo(can_redo);
        this.as_mut().set_status(QString::from(status.as_str()));
        let json = view::view(this.rust(), &model);
        this.as_mut().set_view(QString::from(json.as_str()));
        this.as_mut().rust_mut().model = model;
        let next = this.rust().revision.wrapping_add(1);
        this.as_mut().set_revision(next);
        this.show_tray();
    }
}
