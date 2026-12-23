//! The session (concept card P1-9).
//!
//! The only owner of [`State`]. Time is passed in, never read inside, so a
//! recorded session replays to exactly the same states.

use std::time::SystemTime;

use skyeq_core::filter::{Analog, BandSpec, Prototype};
use skyeq_core::units::{Decibels, Unit};
use skyeq_engine::layout::{Bands, Layout};
use skyeq_engine::preset::Curve;

use crate::command::{Command, CommandError, Editor, MAX_FILTERS, Macro, MacroValue, Module};
use crate::log::{ActivityLog, Change, EntryId, LOG_CAP};
use crate::state::{AbSide, Fitted, State, ViewAction, ViewState, graphic_curve};

/// The preamp's lowest setting, dB below 0 (card R-14).
pub const PREAMP_RANGE: f64 = 12.0;

/// State, view state and log.
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    /// What commands change.
    pub(crate) state: State,
    /// What only the UI looks at.
    pub(crate) view: ViewState,
    /// The activity log.
    pub(crate) log: ActivityLog,
    /// The gesture in progress, if any.
    pub(crate) gesture: Gesture,
}

/// A gesture in progress (a drag on the panel). Its band edits share one
/// log line, so one undo takes back the whole drag.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Gesture {
    /// A gesture is open.
    pub(crate) open: bool,
    /// Its line, once it has one.
    pub(crate) line: Option<EntryId>,
}

/// Changing the state.
pub trait Apply {
    /// Validates and applies `command`, logs it, and returns its line.
    ///
    /// # Errors
    /// [`CommandError`] if the command does not apply; state and log are
    /// unchanged.
    fn apply(&mut self, command: Command, at: SystemTime) -> Result<EntryId, CommandError>;

    /// Returns to the state before the last change in effect (a logged
    /// [`Command::Undo`]).
    ///
    /// # Errors
    /// [`CommandError::NothingToUndo`] at the start of the history.
    fn undo(&mut self, at: SystemTime) -> Result<EntryId, CommandError>;

    /// Moves forward again after an undo (a logged [`Command::Redo`]).
    ///
    /// # Errors
    /// [`CommandError::NothingToUndo`] if there is nothing to redo.
    fn redo(&mut self, at: SystemTime) -> Result<EntryId, CommandError>;

    /// The current state.
    fn state(&self) -> &State;

    /// The log.
    fn log(&self) -> &ActivityLog;
}

/// Changing what the UI looks at. Never logged, never changes the sound.
pub trait Navigate {
    /// Applies a view action. Out-of-range selections are clamped.
    fn view(&mut self, action: ViewAction);

    /// The view state.
    fn view_state(&self) -> &ViewState;
}

/// Rebuilding a session from commands.
pub trait Replay: Sized {
    /// A session that starts at `start` and applies `commands` in order,
    /// each stamped with its time.
    ///
    /// # Errors
    /// The first [`CommandError`], with nothing applied after it.
    fn replay(start: State, commands: &[(SystemTime, Command)]) -> Result<Self, CommandError>;
}

/// How a planned command moves the undo history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// A new change: undoable; clears what could be redone.
    Change,
    /// Takes back this change.
    Undo(EntryId),
    /// Puts back this change.
    Redo(EntryId),
}

/// A command checked against the current state, not applied yet. Only the
/// crate makes and commits one, straight after planning, so it is never
/// stale.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Plan {
    /// The command.
    pub(crate) command: Command,
    /// The state it leads to.
    pub(crate) after: State,
    /// Its effect on the history.
    pub(crate) step: Step,
}

impl Session {
    /// A session at `start`, with an empty log.
    #[must_use]
    pub fn new(start: State) -> Self {
        Self {
            state: start,
            view: ViewState::default(),
            log: ActivityLog::default(),
            gesture: Gesture::default(),
        }
    }

    /// Starts a gesture: until [`Self::end_gesture`], band edits amend one
    /// log line (a `Draw` of every band touched) instead of adding lines.
    pub const fn begin_gesture(&mut self) {
        self.gesture = Gesture {
            open: true,
            line: None,
        };
    }

    /// There is a change to undo.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.log
            .done
            .last()
            .is_some_and(|&id| self.log.change(id).is_some())
    }

    /// There is a change to redo.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.log
            .undone
            .last()
            .is_some_and(|&id| self.log.change(id).is_some())
    }

    /// Ends the gesture.
    pub const fn end_gesture(&mut self) {
        self.gesture = Gesture {
            open: false,
            line: None,
        };
    }

    /// Folds a band edit into the open gesture's line, if there is one and
    /// it is still the latest change. Returns the line, or `None` if the plan
    /// needs a line of its own.
    fn amend(&mut self, plan: &Plan) -> Option<EntryId> {
        let Gesture {
            open: true,
            line: Some(line),
        } = self.gesture
        else {
            return None;
        };
        let latest = self.log.current == Some(line) && self.log.done.last() == Some(&line);
        let change = self.log.change_mut(line).filter(|_| latest)?;
        change.command = merge(&change.command, &plan.command, &plan.after)?;
        change.after = plan.after.clone();
        self.state = plan.after.clone();
        Some(line)
    }

    /// Checks `command` and works out the state it leads to. Changes nothing.
    pub(crate) fn plan(&self, command: Command) -> Result<Plan, CommandError> {
        let now = &self.state;
        let mut after = now.clone();
        let mut step = Step::Change;
        match &command {
            Command::SetGain { band, gain } => set_bands(&mut after, &[(*band, gain.get())])?,
            Command::Nudge { band, by } => {
                let layout = graphic(now)?;
                let gains = now.sound.graphic_gains(layout);
                let was = gains.get(*band).ok_or(CommandError::NoSuchBand(*band))?;
                set_bands(&mut after, &[(*band, was + by.get())])?;
            }
            Command::Draw { gains } => {
                let pairs: Vec<_> = gains.iter().map(|(b, g)| (*b, g.get())).collect();
                set_bands(&mut after, &pairs)?;
            }
            Command::Flatten => {
                after.sound.curve = match (now.editor, now.editor.layout()) {
                    (_, Some(layout)) => graphic_curve(layout, &[]),
                    (Editor::Parametric, None) => Curve::Parametric(Vec::new()),
                    (_, None) => return Err(CommandError::Unsupported),
                };
                // Flat is no change at all, so an imported preamp goes too.
                after.sound.preamp = Decibels::ZERO;
                after.sound.modified = true;
                after.sound.macros.clear();
                after.sound.sim = None;
            }
            Command::SetFilter { .. } | Command::AddFilter(_) | Command::RemoveFilter { .. } => {
                edit_filters(&mut after, &command)?;
            }
            Command::ToggleModule(Module::Protect) => return Err(CommandError::ProtectAlwaysOn),
            Command::SetMacro { which, value } => set_macro(&mut after, *which, *value)?,
            Command::ToggleModule(_) | Command::SetOutput(_) => {
                return Err(CommandError::Unsupported);
            }
            Command::ApplyPreset(preset) => {
                let name = Some(preset.name.clone());
                take(&mut after, &preset.curve, preset.preamp, name, false);
                after.sound.macros.clear();
                after.sound.sim.clone_from(&preset.sim);
            }
            Command::OutputSound { sound, .. } => {
                let name = sound.preset.clone();
                take(&mut after, &sound.curve, sound.preamp, name, sound.modified);
                after.sound.macros.clone_from(&sound.macros);
                after.sound.sim.clone_from(&sound.sim);
            }
            Command::SetEditor(editor) => set_editor(&mut after, *editor)?,
            Command::ToParametric(list) => {
                if list.len() > MAX_FILTERS {
                    return Err(CommandError::TooManyFilters);
                }
                after.editor = Editor::Parametric;
                after.fitted = matches!(now.sound.curve, Curve::Points(_)).then(|| Fitted {
                    graphic: now.sound.curve.clone(),
                    filters: list.clone(),
                });
                after.sound.curve = Curve::Parametric(list.clone());
            }
            Command::SetPreamp(db) => {
                let held = db.get().clamp(-PREAMP_RANGE, 0.0);
                after.sound.preamp = Decibels::try_new(held).unwrap_or(Decibels::ZERO);
                after.sound.modified = true;
            }
            Command::Bypass(on) => after.bypass = *on,
            Command::SwitchAb => {
                let other = now.other.as_deref().unwrap_or(&now.sound).clone();
                after.other = Some(Box::new(now.sound.clone()));
                after.sound = other;
                after.side = match now.side {
                    AbSide::A => AbSide::B,
                    AbSide::B => AbSide::A,
                };
            }
            Command::Restore { entry } => {
                let change = self.log.change(*entry);
                after = change
                    .ok_or(CommandError::NoSuchEntry(*entry))?
                    .after
                    .clone();
            }
            Command::Undo => {
                let id = *self.log.done.last().ok_or(CommandError::NothingToUndo)?;
                let change = self.log.change(id).ok_or(CommandError::NothingToUndo)?;
                after = change.before.clone();
                step = Step::Undo(id);
            }
            Command::Redo => {
                let id = *self.log.undone.last().ok_or(CommandError::NothingToUndo)?;
                let change = self.log.change(id).ok_or(CommandError::NothingToUndo)?;
                after = change.after.clone();
                step = Step::Redo(id);
            }
        }
        Ok(Plan {
            command,
            after,
            step,
        })
    }

    /// Makes a plan's state current and logs it. The selection stays on the
    /// same part of the spectrum: when the layout changes (an editor tab,
    /// undo, A/B, a preset) it moves to the new layout's nearest band.
    pub(crate) fn commit(&mut self, plan: Plan, at: SystemTime) -> EntryId {
        let from = self.state.editor.layout();
        let id = self.record(plan, at);
        let to = self.state.editor.layout();
        if let (Some(from), Some(to)) = (from, to) {
            self.view.selected = to.carry_selection(from, self.view.selected);
        }
        self.view(ViewAction::Select(self.view.selected));
        id
    }

    /// Makes a plan's state current and logs it, folding a drag's edits
    /// into one line.
    fn record(&mut self, plan: Plan, at: SystemTime) -> EntryId {
        if let Some(line) = self.amend(&plan) {
            return line;
        }
        let gesture = self.gesture.open && drag_edit(&plan.command);
        let before = core::mem::replace(&mut self.state, plan.after.clone());
        let change = Change {
            command: plan.command,
            before,
            after: plan.after,
        };
        let id = self.log.push_change(at, change);
        match plan.step {
            Step::Change => {
                self.log.done.push(id);
                self.log.undone.clear();
                if let Some(excess) = self.log.done.len().checked_sub(LOG_CAP) {
                    self.log.done.drain(..excess);
                }
            }
            Step::Undo(undone) => {
                self.log.done.pop();
                self.log.undone.push(undone);
            }
            Step::Redo(redone) => {
                self.log.undone.pop();
                self.log.done.push(redone);
            }
        }
        if gesture {
            self.gesture.line = Some(id);
        }
        id
    }
}

/// The bands a graphic edit touches, or `None` for any other command.
fn band_edit(command: &Command) -> Option<Vec<usize>> {
    match command {
        Command::SetGain { band, .. } | Command::Nudge { band, .. } => Some(vec![*band]),
        Command::Draw { gains } => Some(gains.iter().map(|(b, _)| *b).collect()),
        _ => None,
    }
}

/// Whether `command` is one a drag repeats: a band edit, one filter moved,
/// or one fader slid. A drag's repeats fold into one log line.
fn drag_edit(command: &Command) -> bool {
    band_edit(command).is_some()
        || matches!(
            command,
            Command::SetFilter { .. } | Command::SetMacro { .. }
        )
}

/// One command that leads from the first edit's `before` to `after`: for
/// band edits, one `Draw` of every band either touched, at its value in
/// `after`; for the same filter or the same fader moved again, the latest.
fn merge(first: &Command, next: &Command, after: &State) -> Option<Command> {
    match (first, next) {
        (Command::SetFilter { index: a, .. }, Command::SetFilter { index: b, .. }) => {
            return (a == b).then(|| next.clone());
        }
        (Command::SetMacro { which: a, .. }, Command::SetMacro { which: b, .. }) => {
            return (a == b).then(|| next.clone());
        }
        (Command::SetPreamp(_), Command::SetPreamp(_)) => return Some(next.clone()),
        _ => {}
    }
    let mut bands = band_edit(first)?;
    bands.extend(band_edit(next)?);
    bands.sort_unstable();
    bands.dedup();
    let gains = after.sound.graphic_gains(after.editor.layout()?);
    let gains = bands
        .into_iter()
        .map(|b| Some((b, Decibels::try_new(*gains.get(b)?).ok()?)))
        .collect::<Option<Vec<_>>>()?;
    Some(Command::Draw { gains })
}

/// Sets, adds or removes a parametric filter; any other command is ignored.
fn edit_filters(state: &mut State, command: &Command) -> Result<(), CommandError> {
    let list = filters(state)?;
    match command {
        Command::SetFilter { index, spec } => {
            *list
                .get_mut(*index)
                .ok_or(CommandError::NoSuchFilter(*index))? = *spec;
        }
        Command::AddFilter(spec) => {
            if list.len() >= MAX_FILTERS {
                return Err(CommandError::TooManyFilters);
            }
            list.push(*spec);
        }
        Command::RemoveFilter { index } => {
            if *index >= list.len() {
                return Err(CommandError::NoSuchFilter(*index));
            }
            list.remove(*index);
        }
        _ => return Ok(()),
    }
    state.sound.modified = true;
    Ok(())
}

/// Switches editor. A graphic curve enters Parametric only when flat: the
/// studio turns any other into [`Command::ToParametric`] first. Leaving
/// Parametric with the filters it was fitted unchanged gives the graphic
/// curve back.
fn set_editor(state: &mut State, editor: Editor) -> Result<(), CommandError> {
    if editor != Editor::Parametric
        && let Some(fitted) = state.fitted.take()
        && state.sound.curve == Curve::Parametric(fitted.filters)
    {
        state.sound.curve = fitted.graphic;
    }
    if editor == Editor::Parametric && matches!(state.sound.curve, Curve::Points(_)) {
        let gains = state.sound.graphic_gains(graphic(state)?);
        if gains.iter().any(|g| g.abs() > 0.0) {
            return Err(CommandError::WrongEditor(editor));
        }
        state.sound.curve = Curve::Parametric(Vec::new());
    }
    state.editor = editor;
    Ok(())
}

/// Puts a whole curve, its preamp and its preset name in place of the
/// sound's own (a preset, or an output's remembered sound). A graphic curve
/// arriving in Parametric opens Graphic 31, where it can be edited.
fn take(
    state: &mut State,
    curve: &Curve,
    preamp: Decibels,
    preset: Option<String>,
    modified: bool,
) {
    if state.editor == Editor::Parametric && matches!(curve, Curve::Points(_)) {
        state.editor = Editor::Graphic31;
    }
    state.sound.curve = curve.clone();
    state.sound.preamp = preamp;
    state.sound.preset = preset;
    state.sound.modified = modified;
}

/// Moves Simple macro `which` to `value`: every one of the 31 bands moves by
/// the difference between the macro's filter at the new gain and at the old
/// one, so the macros add to whatever curve is there.
fn set_macro(state: &mut State, which: Macro, value: MacroValue) -> Result<(), CommandError> {
    if state.editor != Editor::Simple {
        return Err(CommandError::WrongEditor(state.editor));
    }
    let MacroValue::Gain(gain) = value else {
        return Err(CommandError::Unsupported);
    };
    let old = state
        .sound
        .macros
        .iter()
        .find_map(|(m, v)| match (*m == which, v) {
            (true, MacroValue::Gain(g)) => Some(*g),
            _ => None,
        })
        .unwrap_or(Decibels::ZERO);
    let (Some(from), Some(to)) = (which.filter(old), which.filter(gain)) else {
        return Err(CommandError::Unsupported);
    };
    let layout = graphic(state)?;
    let mut gains = state.sound.graphic_gains(layout);
    let centres = (0..layout.count()).filter_map(|i| layout.band(i));
    for (g, band) in gains.iter_mut().zip(centres) {
        *g += Analog::magnitude_db(&to, band.center) - Analog::magnitude_db(&from, band.center);
    }
    state.sound.curve = graphic_curve(layout, &gains);
    state.sound.macros.retain(|(m, _)| *m != which);
    state.sound.macros.push((which, value));
    state.sound.modified = true;
    Ok(())
}

/// The graphic layout being edited, or why there is none.
fn graphic(state: &State) -> Result<Layout, CommandError> {
    state
        .editor
        .layout()
        .ok_or(CommandError::WrongEditor(state.editor))
}

/// Sets `(band, dB)` pairs on the graphic curve (clamped to
/// ±[`GAIN_LIMIT`](crate::command::GAIN_LIMIT)).
/// The curve becomes points at the layout's centres.
fn set_bands(state: &mut State, pairs: &[(usize, f64)]) -> Result<(), CommandError> {
    let layout = graphic(state)?;
    let mut gains = state.sound.graphic_gains(layout);
    for &(band, db) in pairs {
        *gains.get_mut(band).ok_or(CommandError::NoSuchBand(band))? = db;
    }
    state.sound.curve = graphic_curve(layout, &gains);
    state.sound.modified = true;
    Ok(())
}

/// The parametric filters, if the Parametric editor is shown.
fn filters(state: &mut State) -> Result<&mut Vec<BandSpec>, CommandError> {
    match (state.editor, &mut state.sound.curve) {
        (Editor::Parametric, Curve::Parametric(list)) => Ok(list),
        (editor, _) => Err(CommandError::WrongEditor(editor)),
    }
}

impl Apply for Session {
    fn apply(&mut self, command: Command, at: SystemTime) -> Result<EntryId, CommandError> {
        let plan = self.plan(command)?;
        Ok(self.commit(plan, at))
    }

    fn undo(&mut self, at: SystemTime) -> Result<EntryId, CommandError> {
        self.apply(Command::Undo, at)
    }

    fn redo(&mut self, at: SystemTime) -> Result<EntryId, CommandError> {
        self.apply(Command::Redo, at)
    }

    fn state(&self) -> &State {
        &self.state
    }

    fn log(&self) -> &ActivityLog {
        &self.log
    }
}

impl Navigate for Session {
    fn view(&mut self, action: ViewAction) {
        match action {
            ViewAction::Select(index) => {
                let count = match (&self.state.editor.layout(), &self.state.sound.curve) {
                    (Some(layout), _) => layout.count(),
                    (None, Curve::Parametric(list)) => list.len(),
                    (None, Curve::Points(_)) => 0,
                };
                self.view.selected = index.min(count.saturating_sub(1));
            }
            ViewAction::Link(region) => self.view.linked = region,
            ViewAction::Fine(on) => self.view.fine = on,
            ViewAction::Menu(open) => self.view.menu_open = open,
            ViewAction::Focus(on) => self.view.focus = on,
        }
    }

    fn view_state(&self) -> &ViewState {
        &self.view
    }
}

impl Session {
    /// The command for setting `band` to `gain`: that band alone, or, when
    /// its region is linked, every band of the region moved by the same
    /// amount (one log line, one undo).
    #[must_use]
    pub fn band_command(&self, band: usize, gain: Decibels) -> Command {
        let gains = self
            .state
            .editor
            .layout()
            .map_or_else(Vec::new, |layout| self.state.sound.graphic_gains(layout));
        self.band_command_from(&gains, band, gain)
    }

    /// As [`Self::band_command`], for bands that stand at `gains`.
    pub(crate) fn band_command_from(&self, gains: &[f64], band: usize, gain: Decibels) -> Command {
        let alone = Command::SetGain { band, gain };
        let Some(layout) = self.state.editor.layout() else {
            return alone;
        };
        let (Some(region), Some(moved), Some(&was)) =
            (self.view.linked, layout.band(band), gains.get(band))
        else {
            return alone;
        };
        if moved.region != region {
            return alone;
        }
        let by = gain.get() - was;
        let together = (0..layout.count())
            .filter_map(|i| layout.band(i))
            .filter(|b| b.region == region)
            .filter_map(|b| {
                let to = gains.get(b.index)? + by;
                let to = to.clamp(-crate::command::GAIN_LIMIT, crate::command::GAIN_LIMIT);
                Some((b.index, Decibels::try_new(to).ok()?))
            })
            .collect();
        Command::Draw { gains: together }
    }
}

impl Replay for Session {
    fn replay(start: State, commands: &[(SystemTime, Command)]) -> Result<Self, CommandError> {
        let mut session = Self::new(start);
        for (at, command) in commands {
            session.apply(command.clone(), *at)?;
        }
        Ok(session)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::GAIN_LIMIT;
    use crate::log::{History, Record};
    use skyeq_core::units::{Decibels, Percent};

    const T: SystemTime = SystemTime::UNIX_EPOCH;

    fn db(x: f64) -> Decibels {
        Decibels::try_new(x).unwrap()
    }

    fn gain(s: &Session, band: usize) -> f64 {
        s.state().sound.graphic_gains(Layout::Bands31)[band]
    }

    #[test]
    fn edits_land_on_the_band_and_are_clamped_or_refused() {
        let mut s = Session::new(State::start());
        s.apply(
            Command::SetGain {
                band: 17,
                gain: db(6.0),
            },
            T,
        )
        .unwrap();
        assert!((gain(&s, 17) - 6.0).abs() < 1e-12 && gain(&s, 16).abs() < 1e-12);
        s.apply(
            Command::Nudge {
                band: 17,
                by: db(25.0),
            },
            T,
        )
        .unwrap();
        assert!(
            (gain(&s, 17) - GAIN_LIMIT).abs() < 1e-12,
            "clamped, not refused"
        );
        let before = s.clone();
        let bad = Command::SetGain {
            band: 31,
            gain: db(1.0),
        };
        assert_eq!(s.apply(bad, T), Err(CommandError::NoSuchBand(31)));
        assert_eq!(
            s.apply(Command::ToggleModule(Module::Protect), T),
            Err(CommandError::ProtectAlwaysOn)
        );
        assert_eq!(
            s.apply(Command::ToggleModule(Module::Space), T),
            Err(CommandError::Unsupported)
        );
        let space = Command::SetMacro {
            which: Macro::Bass,
            value: MacroValue::Gain(db(3.0)),
        };
        assert_eq!(
            s.apply(space, T),
            Err(CommandError::WrongEditor(Editor::Graphic31))
        );
        assert_eq!(s, before, "a refused command changes nothing");
    }

    #[test]
    fn undo_and_redo_are_exact_and_logged() {
        let mut s = Session::new(State::start());
        let start = s.state().clone();
        s.apply(
            Command::SetGain {
                band: 3,
                gain: db(-4.0),
            },
            T,
        )
        .unwrap();
        let one = s.state().clone();
        s.apply(
            Command::Draw {
                gains: vec![(4, db(2.0)), (5, db(3.0))],
            },
            T,
        )
        .unwrap();
        let two = s.state().clone();
        s.undo(T).unwrap();
        assert_eq!(s.state(), &one);
        s.undo(T).unwrap();
        assert_eq!(s.state(), &start);
        assert_eq!(s.undo(T), Err(CommandError::NothingToUndo));
        s.redo(T).unwrap();
        s.redo(T).unwrap();
        assert_eq!(s.state(), &two);
        assert_eq!(
            s.log().entries().len(),
            6,
            "two edits, two undos, two redos"
        );
        s.undo(T).unwrap();
        s.apply(Command::Flatten, T).unwrap();
        assert_eq!(
            s.redo(T),
            Err(CommandError::NothingToUndo),
            "a new change clears redo"
        );
    }

    #[test]
    fn a_drag_is_one_line_and_one_undo() {
        let mut s = Session::new(State::start());
        let start = s.state().clone();
        s.begin_gesture();
        for (band, g) in [(10, 1.0), (10, 2.5), (11, -1.0), (12, 4.0)] {
            s.apply(Command::SetGain { band, gain: db(g) }, T).unwrap();
        }
        s.end_gesture();
        assert_eq!(s.log().entries().len(), 1);
        let dragged = s.state().clone();
        let line = &s.log().entries()[0];
        let Record::Change(change) = &line.record else {
            panic!("a change line")
        };
        let replayed = Session::replay(start.clone(), &[(T, change.command.clone())]).unwrap();
        assert_eq!(
            replayed.state(),
            &dragged,
            "the merged line replays to the same state"
        );
        s.undo(T).unwrap();
        assert_eq!(s.state(), &start);
        s.apply(
            Command::SetGain {
                band: 0,
                gain: db(1.0),
            },
            T,
        )
        .unwrap();
        assert_eq!(
            s.log().entries().len(),
            3,
            "after the gesture, edits log apart again"
        );
    }

    #[test]
    fn ab_bypass_editor_switch_and_replay() {
        let mut s = Session::new(State::start());
        s.apply(
            Command::SetGain {
                band: 0,
                gain: db(3.0),
            },
            T,
        )
        .unwrap();
        s.apply(Command::SwitchAb, T).unwrap();
        assert_eq!(s.state().side, AbSide::B);
        s.apply(
            Command::SetGain {
                band: 0,
                gain: db(-3.0),
            },
            T,
        )
        .unwrap();
        s.apply(Command::SwitchAb, T).unwrap();
        assert!((gain(&s, 0) - 3.0).abs() < 1e-12, "A kept its sound");
        s.apply(Command::SetEditor(Editor::Graphic12), T).unwrap();
        s.apply(Command::SetEditor(Editor::Graphic31), T).unwrap();
        assert!(
            (gain(&s, 0) - 3.0).abs() < 1e-12,
            "31 → 12 → 31 loses nothing"
        );
        s.apply(Command::Bypass(true), T).unwrap();
        let commands: Vec<_> = s
            .log()
            .entries()
            .iter()
            .filter_map(|e| match &e.record {
                Record::Change(c) => Some((e.at, c.command.clone())),
                _ => None,
            })
            .collect();
        let again = Session::replay(State::start(), &commands).unwrap();
        assert_eq!(again.state(), s.state());
    }

    #[test]
    fn macros_add_their_filter_to_the_bands_and_take_it_back() {
        let mut s = Session::new(State::start());
        s.apply(
            Command::SetGain {
                band: 17,
                gain: db(2.0),
            },
            T,
        )
        .unwrap();
        s.apply(Command::SetEditor(Editor::Simple), T).unwrap();
        let start: Vec<f64> = (0..31).map(|b| gain(&s, b)).collect();
        let bass = |g| Command::SetMacro {
            which: Macro::Bass,
            value: MacroValue::Gain(db(g)),
        };
        s.apply(bass(6.0), T).unwrap();
        assert!(gain(&s, 0) > 5.5, "20 Hz lifted: {}", gain(&s, 0));
        assert!(gain(&s, 30).abs() < 0.01, "20 kHz untouched");
        assert!((gain(&s, 17) - 2.0).abs() < 0.2, "your band stays");
        s.apply(bass(0.0), T).unwrap();
        for (b, was) in start.iter().enumerate() {
            assert!((gain(&s, b) - was).abs() < 1e-9, "band {b} back");
        }
        let space = Command::SetMacro {
            which: Macro::Space,
            value: MacroValue::Amount(Percent::try_new(20.0).unwrap()),
        };
        assert_eq!(s.apply(space, T), Err(CommandError::Unsupported));
        s.apply(Command::Flatten, T).unwrap();
        assert!(s.state().sound.macros.is_empty(), "flat resets the macros");
    }

    #[test]
    fn parametric_starts_empty_from_flat_and_graphic_reads_filters() {
        let mut s = Session::new(State::start());
        s.apply(Command::SetEditor(Editor::Parametric), T).unwrap();
        assert_eq!(s.state().sound.curve, Curve::Parametric(Vec::new()));
        let bell = BandSpec {
            kind: skyeq_core::filter::FilterKind::Bell,
            freq: skyeq_core::units::Hertz::try_new(1_000.0).unwrap(),
            gain: db(6.0),
            q: skyeq_core::units::Q::try_new(1.0).unwrap(),
        };
        s.apply(Command::AddFilter(bell), T).unwrap();
        s.apply(Command::SetEditor(Editor::Graphic31), T).unwrap();
        assert!((gain(&s, 17) - 6.0).abs() < 1e-9, "1 kHz reads the bell");
        s.apply(Command::SetEditor(Editor::Parametric), T).unwrap();
        s.apply(Command::SetEditor(Editor::Graphic31), T).unwrap();
        s.apply(
            Command::SetGain {
                band: 0,
                gain: db(1.0),
            },
            T,
        )
        .unwrap();
        let graphic = s.state().clone();
        assert_eq!(
            s.apply(Command::SetEditor(Editor::Parametric), T),
            Err(CommandError::WrongEditor(Editor::Parametric)),
            "a graphic curve needs the studio's bells"
        );
        assert_eq!(s.state(), &graphic);
    }

    #[test]
    fn the_selection_follows_the_layout() {
        let mut s = Session::new(State::start());
        s.view(ViewAction::Select(17));
        s.apply(Command::SetEditor(Editor::Graphic12), T).unwrap();
        assert_eq!(
            s.view_state().selected,
            6,
            "1 kHz → the 12-band 843 Hz band"
        );
        s.apply(Command::SetEditor(Editor::Graphic31), T).unwrap();
        assert_eq!(s.view_state().selected, 16, "843 Hz → its nearest, 800 Hz");
        s.apply(Command::Undo, T).unwrap();
        assert_eq!(s.view_state().selected, 6, "undo moves it too");
        s.apply(Command::SetEditor(Editor::Parametric), T).unwrap();
        assert_eq!(s.view_state().selected, 0, "no filters yet");
    }

    #[test]
    fn a_linked_region_moves_together() {
        use skyeq_engine::layout::Region;
        let mut s = Session::new(State::start());
        s.apply(
            Command::SetGain {
                band: 0,
                gain: db(2.0),
            },
            T,
        )
        .unwrap();
        assert_eq!(
            s.band_command(1, db(3.0)),
            Command::SetGain {
                band: 1,
                gain: db(3.0)
            },
            "unlinked: one band"
        );
        s.view(ViewAction::Link(Some(Region::Low)));
        let command = s.band_command(1, db(3.0));
        s.apply(command, T).unwrap();
        let low: Vec<usize> = (0..31)
            .filter_map(|i| Layout::Bands31.band(i))
            .filter(|b| b.region == Region::Low)
            .map(|b| b.index)
            .collect();
        assert!(low.len() > 2);
        assert!((gain(&s, 0) - 5.0).abs() < 1e-9, "moved by +3 from +2");
        for &b in low.iter().skip(1) {
            assert!((gain(&s, b) - 3.0).abs() < 1e-9, "band {b} moved by +3");
        }
        let outside = low.len();
        assert!(gain(&s, outside).abs() < 1e-9, "the next region stays");
        assert_eq!(s.log().entries().len(), 2, "one line for the region");
        assert_eq!(
            s.band_command(outside, db(1.0)),
            Command::SetGain {
                band: outside,
                gain: db(1.0)
            },
            "a band outside the linked region moves alone"
        );
    }

    #[test]
    fn a_filter_drag_and_a_fader_slide_are_one_line_each() {
        use skyeq_core::filter::FilterKind;
        use skyeq_core::units::{Hertz, Q};
        let bell = |hz: f64, g: f64| BandSpec {
            kind: FilterKind::Bell,
            freq: Hertz::try_new(hz).unwrap(),
            gain: db(g),
            q: Q::try_new(1.0).unwrap(),
        };
        let mut s = Session::new(State::start());
        s.apply(Command::SetEditor(Editor::Parametric), T).unwrap();
        s.apply(Command::AddFilter(bell(1_000.0, 3.0)), T).unwrap();
        let before = s.state().clone();
        s.begin_gesture();
        for step in 1..=20 {
            let spec = bell(
                1_000.0 + f64::from(step) * 10.0,
                3.0 + f64::from(step) * 0.1,
            );
            s.apply(Command::SetFilter { index: 0, spec }, T).unwrap();
        }
        s.end_gesture();
        assert_eq!(s.log().entries().len(), 3, "the drag is one line");
        assert_eq!(
            s.state().sound.curve,
            Curve::Parametric(vec![bell(1_200.0, 5.0)])
        );
        s.undo(T).unwrap();
        assert_eq!(s.state(), &before, "one undo takes the whole drag back");

        let mut s = Session::new(State::start());
        s.apply(Command::SetEditor(Editor::Simple), T).unwrap();
        let start = s.state().clone();
        s.begin_gesture();
        for step in 1..=10 {
            let value = MacroValue::Gain(db(f64::from(step) * 0.5));
            s.apply(
                Command::SetMacro {
                    which: Macro::Bass,
                    value,
                },
                T,
            )
            .unwrap();
        }
        s.end_gesture();
        let slid = s.state().clone();
        assert_eq!(s.log().entries().len(), 2, "the slide is one line");
        let replayed = Session::replay(
            start.clone(),
            &[(
                T,
                Command::SetMacro {
                    which: Macro::Bass,
                    value: MacroValue::Gain(db(5.0)),
                },
            )],
        )
        .unwrap();
        assert_eq!(
            replayed.state(),
            &slid,
            "the line replays to the same state"
        );
        s.undo(T).unwrap();
        assert_eq!(s.state(), &start);
    }

    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self, n: usize) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            usize::try_from((self.0 >> 33) % u64::try_from(n).unwrap()).unwrap()
        }

        fn real(&mut self, lo: f64, hi: f64) -> f64 {
            let step = f64::from(u32::try_from(self.next(1 << 20)).unwrap());
            lo + (hi - lo) * step / f64::from(1_u32 << 20)
        }

        fn command(&mut self) -> Command {
            use skyeq_core::filter::FilterKind;
            use skyeq_core::units::{Hertz, Q};
            let kinds = FilterKind::ALL;
            let editors = crate::window::EDITORS.map(|row| row.value);
            let macros = [Macro::Bass, Macro::Warmth, Macro::Clarity, Macro::Air];
            let spec = |r: &mut Self| BandSpec {
                kind: kinds[r.next(6)],
                freq: Hertz::try_new(r.real(20.0, 20_000.0)).unwrap(),
                gain: db(r.real(-12.0, 12.0)),
                q: Q::try_new(r.real(0.3, 12.0)).unwrap(),
            };
            match self.next(12) {
                0 | 1 => Command::SetGain {
                    band: self.next(33),
                    gain: db(self.real(-15.0, 15.0)),
                },
                2 => Command::Nudge {
                    band: self.next(31),
                    by: db(self.real(-1.0, 1.0)),
                },
                3 => Command::Draw {
                    gains: (0..=self.next(8))
                        .map(|_| (self.next(31), db(self.real(-12.0, 12.0))))
                        .collect(),
                },
                4 => Command::SetEditor(editors[self.next(5)]),
                5 => Command::AddFilter(spec(self)),
                6 => Command::SetFilter {
                    index: self.next(6),
                    spec: spec(self),
                },
                7 => Command::RemoveFilter {
                    index: self.next(6),
                },
                8 => Command::SetMacro {
                    which: macros[self.next(4)],
                    value: MacroValue::Gain(db(self.real(-12.0, 12.0))),
                },
                9 => Command::Bypass(self.next(2) == 0),
                10 => Command::SwitchAb,
                _ => Command::Flatten,
            }
        }
    }

    #[test]
    fn undo_is_exact_over_1000_random_edits() {
        let mut s = Session::new(State::start());
        let start = s.state().clone();
        let mut random = Lcg(2026);
        let mut taken = 0;
        while taken < 1_000 {
            if s.apply(random.command(), T).is_ok() {
                taken += 1;
            }
        }
        let end = s.state().clone();
        assert_ne!(end, start);
        let mut undone = 0;
        while s.undo(T).is_ok() {
            undone += 1;
        }
        assert_eq!(undone, 1_000, "every edit can be undone");
        assert_eq!(s.state(), &start, "undone to the start, field by field");
        let mut redone = 0;
        while s.apply(Command::Redo, T).is_ok() {
            redone += 1;
        }
        assert_eq!(redone, 1_000);
        assert_eq!(s.state(), &end, "redone to the end, field by field");
    }

    #[test]
    fn a_log_line_returns_exactly_and_the_return_undoes() {
        let mut s = Session::new(State::start());
        let mut random = Lcg(7);
        let mut after = Vec::new();
        while after.len() < 300 {
            if let Ok(id) = s.apply(random.command(), T) {
                after.push((id, s.state().clone()));
            }
        }
        for _ in 0..200 {
            let Some((id, expected)) = after.get(random.next(after.len())).cloned() else {
                continue;
            };
            let before = s.state().clone();
            s.apply(Command::Restore { entry: id }, T).unwrap();
            assert_eq!(s.state(), &expected, "the state right after that line");
            s.undo(T).unwrap();
            assert_eq!(s.state(), &before, "the return is one undo");
            s.apply(Command::Redo, T).unwrap();
            assert_eq!(s.state(), &expected);
        }
    }
}
