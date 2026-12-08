//! The menu-bar / tray icon and its compact panel (concept card UI-4, D20).
//!
//! Plain Rust, no Qt and no OS code. `skyeq-qt` (P5) shows [`TrayModel`]
//! with Qt's tray icon and a small Qt Quick panel, and sends back
//! [`TrayAction`]s. Sound changes from the tray become ordinary
//! [`Command`]s, so they are validated, logged and undoable like any other.
//!
//! [`TrayWatch`] follows the audio thread's meter reports, so the icon shows
//! what is really playing: a bypass only once the bypassed sound is heard,
//! and a pass-through or a lost output even when the window never saw it.

use std::time::{Duration, SystemTime};

use skyeq_backend_api::DeviceId;
use skyeq_core::processor::{Fault, Report};
use skyeq_engine::preset::Preset;

use crate::command::Command;
use crate::view::ProtectStatus;

/// The icon's three states. Monochrome; redrawn only when the state changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TrayIcon {
    /// The glyph, filled: SkyEQ is processing.
    On,
    /// The glyph, outline only: bypassed.
    Bypassed,
    /// The glyph with a dot: audio was passed through unprocessed, or the
    /// output was lost.
    Fault,
}

impl TrayIcon {
    /// The state in one word, as the tooltip says it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::On => "On",
            Self::Bypassed => "Bypassed",
            Self::Fault => "Fault",
        }
    }

    /// The icon's key: `on`, `bypassed` or `fault` (its file is
    /// `tray-<key>.svg`).
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Bypassed => "bypassed",
            Self::Fault => "fault",
        }
    }
}

/// What the icon and its panel show.
///
/// The icon state comes from the audio thread's meter report, not from the
/// UI's intention: a pass-through the window never saw still shows here.
#[derive(Clone, Debug, PartialEq)]
pub struct TrayModel {
    /// Icon state.
    pub icon: TrayIcon,
    /// Tooltip, e.g. `"SkyEQ · Club · On · Protect idle"`.
    pub tooltip: String,
    /// The on/off switch (on = not bypassed).
    pub on: bool,
    /// Preset name shown between ‹ ›; `None` = unsaved curve.
    pub preset: Option<String>,
    /// Output device name.
    pub output: String,
    /// One line of Protect status.
    pub protect: ProtectStatus,
}

impl TrayModel {
    /// The model for `icon`, with the tooltip made from the other parts.
    #[must_use]
    pub fn new(
        icon: TrayIcon,
        on: bool,
        preset: Option<String>,
        output: String,
        protect: ProtectStatus,
    ) -> Self {
        let tooltip = format!(
            "SkyEQ · {} · {} · {}",
            preset.as_deref().unwrap_or("No preset"),
            icon.word(),
            protect.line()
        );
        Self {
            icon,
            tooltip,
            on,
            preset,
            output,
            protect,
        }
    }
}

/// Previous or next preset (the panel's ‹ ›).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    /// ‹
    Previous,
    /// ›
    Next,
}

/// Actions that never change the sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AppAction {
    /// Show the main window.
    OpenWindow,
    /// Quit SkyEQ. On every OS sound keeps playing, unprocessed.
    Quit,
}

/// What the panel or the icon's menu sends.
#[derive(Clone, Debug, PartialEq)]
pub enum TrayAction {
    /// The on/off switch: becomes [`Command::Bypass`].
    Toggle,
    /// ‹ or ›: becomes [`Command::ApplyPreset`] with the neighbouring preset.
    StepPreset(Step),
    /// An output chosen from the panel: becomes [`Command::SetOutput`].
    SetOutput(DeviceId),
    /// Open the window or quit.
    App(AppAction),
}

/// Where a tray action goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Route {
    /// A command for the session: logged and undoable.
    Sound(Command),
    /// An app action: never changes the sound.
    App(AppAction),
    /// Nothing to do (‹ › with no preset to step to).
    Nothing,
}

/// Turning a tray action into what the session runs.
pub trait Resolve {
    /// The route for `action`.
    fn resolve(&self, action: TrayAction) -> Route;
}

/// What resolving needs: the presets in the panel's order, the current
/// one's name, and whether the sound is bypassed now.
#[derive(Clone, Debug)]
pub struct TrayContext<'a> {
    /// Every preset, built-in first, then yours.
    pub presets: Vec<&'a Preset>,
    /// The current preset's name, if the sound came from one.
    pub current: Option<&'a str>,
    /// The sound is bypassed now.
    pub bypassed: bool,
}

impl TrayContext<'_> {
    /// The preset one `step` away from the current one, wrapping round.
    /// With no current preset, › gives the first and ‹ the last.
    #[must_use]
    pub fn neighbour(&self, step: Step) -> Option<&Preset> {
        let count = self.presets.len();
        let at = self
            .current
            .and_then(|name| self.presets.iter().position(|p| p.name == name));
        let next = match (at, step) {
            (_, _) if count == 0 => return None,
            (Some(i), Step::Next) => (i + 1) % count,
            (Some(i), Step::Previous) => (i + count - 1) % count,
            (None, Step::Next) => 0,
            (None, Step::Previous) => count - 1,
        };
        self.presets.get(next).copied()
    }
}

impl Resolve for TrayContext<'_> {
    fn resolve(&self, action: TrayAction) -> Route {
        match action {
            TrayAction::Toggle => Route::Sound(Command::Bypass(!self.bypassed)),
            TrayAction::StepPreset(step) => self.neighbour(step).map_or(Route::Nothing, |p| {
                Route::Sound(Command::ApplyPreset(Box::new(p.clone())))
            }),
            TrayAction::SetOutput(id) => Route::Sound(Command::SetOutput(id)),
            TrayAction::App(app) => Route::App(app),
        }
    }
}

/// The three tray settings (menu → Settings).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TraySettings {
    /// Show the icon in the menu bar or tray. Default on.
    pub show_icon: bool,
    /// Closing the window keeps SkyEQ running. Default on.
    pub close_keeps_running: bool,
    /// Start at login, in the tray, window closed. Default off.
    pub start_at_login: bool,
}

impl Default for TraySettings {
    fn default() -> Self {
        Self {
            show_icon: true,
            close_keeps_running: true,
            start_at_login: false,
        }
    }
}

/// What the window's close button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CloseOutcome {
    /// Hide the window; the icon stays.
    HideToTray,
    /// Minimise to the taskbar or dock: used when there is no tray (or the
    /// icon is turned off), so a running SkyEQ is never invisible.
    Minimise,
    /// Quit.
    Quit,
}

impl CloseOutcome {
    /// The outcome's key, as the window reads it: `tray`, `minimise` or
    /// `quit`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::HideToTray => "tray",
            Self::Minimise => "minimise",
            Self::Quit => "quit",
        }
    }
}

/// The close rule, in one place.
pub trait CloseRule {
    /// `HideToTray` if the tray exists, the icon is shown and closing keeps
    /// SkyEQ running; `Minimise` if closing keeps it running but there is no
    /// icon to reach it by; `Quit` otherwise.
    fn on_close(settings: &TraySettings, tray_available: bool) -> CloseOutcome;
}

impl CloseRule for TraySettings {
    fn on_close(settings: &TraySettings, tray_available: bool) -> CloseOutcome {
        match (
            settings.close_keeps_running,
            settings.show_icon && tray_available,
        ) {
            (false, _) => CloseOutcome::Quit,
            (true, true) => CloseOutcome::HideToTray,
            (true, false) => CloseOutcome::Minimise,
        }
    }
}

/// Fault notifications from the tray are at most one per this interval.
pub const FAULT_NOTICE_INTERVAL: Duration = Duration::from_secs(60);

/// How long the icon keeps its fault dot after the last pass-through.
pub const FAULT_SHOWN: Duration = Duration::from_secs(60);

/// Why a notification might be shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeEvent {
    /// The window was closed for the first time with the icon showing.
    FirstClose,
    /// A fault was caught on the audio thread.
    Fault(Fault),
    /// The output device went away.
    OutputLost,
}

/// A notification to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    /// Title.
    pub title: String,
    /// One line of text.
    pub body: String,
}

/// Which notifications have been shown, for the one-time and rate rules.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Notices {
    /// The first-close notice was shown (it never shows again).
    pub(crate) first_close_shown: bool,
    /// When the last fault notice was shown.
    pub(crate) last_fault: Option<SystemTime>,
}

impl Notices {
    /// The notices, with the first-close one already shown in an earlier
    /// run if `first_close_shown`.
    #[must_use]
    pub const fn new(first_close_shown: bool) -> Self {
        Self {
            first_close_shown,
            last_fault: None,
        }
    }

    /// The first-close notice was shown, now or in an earlier run.
    #[must_use]
    pub const fn first_close_shown(&self) -> bool {
        self.first_close_shown
    }
}

/// Deciding whether to notify.
pub trait Notify {
    /// The notice for `event` at `now`, or `None` if the one-time or rate
    /// rule holds it back.
    fn notice(&mut self, event: NoticeEvent, now: SystemTime) -> Option<Notice>;
}

/// A fault, in plain words.
const fn fault_words(fault: Fault) -> &'static str {
    match fault {
        Fault::NonFinite => "the output held invalid numbers",
        Fault::Denormal => "the output held denormal numbers",
        Fault::BlockShape => "a block had the wrong shape",
        Fault::ChannelMismatch => "a block had the wrong number of channels",
        Fault::RateMismatch => "a sound was made for another sample rate",
    }
}

impl Notify for Notices {
    fn notice(&mut self, event: NoticeEvent, now: SystemTime) -> Option<Notice> {
        let (title, body) = match event {
            NoticeEvent::FirstClose => {
                if self.first_close_shown {
                    return None;
                }
                self.first_close_shown = true;
                return Some(Notice {
                    title: "SkyEQ is still running".to_owned(),
                    body: "It keeps your sound from the tray icon. Quit stops it.".to_owned(),
                });
            }
            NoticeEvent::Fault(fault) => (
                "SkyEQ passed sound through",
                format!(
                    "Sound played unprocessed for a moment: {}.",
                    fault_words(fault)
                ),
            ),
            NoticeEvent::OutputLost => (
                "SkyEQ lost its output",
                "No output device is playing SkyEQ's sound.".to_owned(),
            ),
        };
        let recent = self.last_fault.is_some_and(|last| {
            now.duration_since(last)
                .map_or(true, |d| d < FAULT_NOTICE_INTERVAL)
        });
        if recent {
            return None;
        }
        self.last_fault = Some(now);
        Some(Notice {
            title: title.to_owned(),
            body,
        })
    }
}

/// Follows the audio thread's reports for the icon: what is playing, what
/// Protect does, and when a fault or a lost output was last seen.
#[derive(Clone, Debug)]
pub struct TrayWatch {
    /// The newest sound sent and not heard yet: its generation, and whether
    /// it is bypassed.
    sent: Option<(u64, bool)>,
    /// The sound playing is bypassed.
    bypassed: bool,
    /// An output played SkyEQ's sound at least once.
    had_output: bool,
    /// The output was lost and has not come back.
    lost: bool,
    /// When a pass-through was last seen.
    fault_at: Option<SystemTime>,
    /// What Protect does now.
    protect: ProtectStatus,
    /// The notification rules.
    notices: Notices,
}

impl TrayWatch {
    /// A watch with nothing heard yet; `notices` carries the one-time rule
    /// from earlier runs.
    #[must_use]
    pub const fn new(notices: Notices) -> Self {
        Self {
            sent: None,
            bypassed: false,
            had_output: false,
            lost: false,
            fault_at: None,
            protect: ProtectStatus::Idle,
            notices,
        }
    }

    /// A sound with `generation` was sent to the audio thread.
    pub const fn sent(&mut self, generation: u64, bypassed: bool) {
        self.sent = Some((generation, bypassed));
    }

    /// Takes the newest report and the newest fault caught since the last
    /// call. Returns a notice if one is due.
    pub fn heard<const C: usize>(
        &mut self,
        report: &Report<C>,
        fault: Option<Fault>,
        now: SystemTime,
    ) -> Option<Notice> {
        if let Some((generation, bypassed)) = self.sent
            && report.generation >= generation
        {
            self.bypassed = bypassed;
            self.sent = None;
        }
        self.protect = ProtectStatus::of(report);
        if report.passthrough || fault.is_some() {
            self.fault_at = Some(now);
        }
        fault.and_then(|f| self.notices.notice(NoticeEvent::Fault(f), now))
    }

    /// Whether an output plays SkyEQ's sound now. Losing one it had raises
    /// a notice (within the rate rule).
    pub fn output(&mut self, present: bool, now: SystemTime) -> Option<Notice> {
        if present {
            self.had_output = true;
            self.lost = false;
            return None;
        }
        if !self.had_output || self.lost {
            return None;
        }
        self.lost = true;
        self.notices.notice(NoticeEvent::OutputLost, now)
    }

    /// The window was closed to the tray: the one-time notice, the first
    /// time ever.
    pub fn closed_to_tray(&mut self, now: SystemTime) -> Option<Notice> {
        self.notices.notice(NoticeEvent::FirstClose, now)
    }

    /// The notification rules' state, to keep between runs.
    #[must_use]
    pub const fn notices(&self) -> Notices {
        self.notices
    }

    /// What Protect does now.
    #[must_use]
    pub const fn protect(&self) -> ProtectStatus {
        self.protect
    }

    /// The icon at `now`. `live` is false when SkyEQ's output is not
    /// running at all, which shows as a fault too.
    #[must_use]
    pub fn icon(&self, live: bool, now: SystemTime) -> TrayIcon {
        let recent = self
            .fault_at
            .is_some_and(|at| now.duration_since(at).map_or(true, |d| d < FAULT_SHOWN));
        if !live || self.lost || recent {
            TrayIcon::Fault
        } else if self.bypassed {
            TrayIcon::Bypassed
        } else {
            TrayIcon::On
        }
    }
}

#[cfg(test)]
mod tests;
