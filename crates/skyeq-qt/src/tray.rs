//! The tray icon in the window (card UI-4). Its state, tooltip and panel
//! rows come from `skyeq_app::tray`; Qt's tray icon (QML, Qt Labs Platform)
//! shows them. The three tray settings, the close rule and the panel's ‹ ›
//! live here; the panel's on/off is the window's own bypass.

use core::pin::Pin;
use std::time::SystemTime;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use skyeq_app::session::Apply;
use skyeq_app::tray::{
    CloseRule, Notice, Resolve, Route, Step, TrayAction, TrayContext, TrayModel, TraySettings,
};

use crate::bridge::qobject;
use crate::panel::EqPanelRust;
use crate::platform;
use crate::presets::origin;

/// What the tray shows at `now`.
pub(crate) fn shown(panel: &EqPanelRust, now: SystemTime) -> TrayModel {
    let state = Apply::state(panel.studio.session());
    TrayModel::new(
        panel.tray.icon(panel.system.live(), now),
        !state.bypass,
        origin(&state.sound, &panel.library).map(str::to_owned),
        panel.system.output_text(),
        panel.tray.protect(),
    )
}

/// Turns start at login on or off for this SkyEQ, the system's own way.
fn start_at_login(on: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    platform::start_at_login(&exe, on)
}

impl qobject::EqPanel {
    /// The tray icon is shown (the `showIcon` property).
    pub(crate) fn shows_icon(&self) -> bool {
        self.rust().system.settings().tray.show_icon
    }

    /// Closing the window keeps SkyEQ running (the `keepRunning` property).
    pub(crate) fn keeps_running(&self) -> bool {
        self.rust().system.settings().tray.close_keeps_running
    }

    /// SkyEQ starts at login, in the tray (the `startAtLogin` property).
    pub(crate) fn starts_at_login(&self) -> bool {
        self.rust().system.settings().tray.start_at_login
    }

    /// Turns `showIcon`, `keepRunning` or `startAtLogin` on or off, and
    /// keeps it. Start at login changes the setting only once its
    /// autostart entry is written or removed.
    pub(crate) fn set_setting(mut self: Pin<&mut Self>, key: &QString, on: bool) {
        let key = String::from(key);
        let system = &mut self.as_mut().rust_mut().system;
        let note = match key.as_str() {
            "showIcon" => system.change_settings(|s| s.tray.show_icon = on),
            "keepRunning" => system.change_settings(|s| s.tray.close_keeps_running = on),
            "startAtLogin" => match start_at_login(on) {
                Ok(()) => system.change_settings(|s| s.tray.start_at_login = on),
                Err(e) => Some(format!("Start at login is not changed: {e}")),
            },
            _ => return,
        };
        self.as_mut().rust_mut().notice = note;
        self.as_mut().show_icon_changed();
        self.as_mut().keep_running_changed();
        self.as_mut().start_at_login_changed();
        self.refresh();
    }

    /// What the close button does: `tray`, `minimise` or `quit`; always
    /// `quit` once the system asked SkyEQ to quit.
    pub(crate) fn close_outcome(&self, tray_available: bool) -> QString {
        if qobject::quit_event_seen() {
            return QString::from("quit");
        }
        let settings = self.rust().system.settings().tray;
        QString::from(TraySettings::on_close(&settings, tray_available).key())
    }

    /// The window was closed to the tray: the one-time notice, kept as
    /// shown for next time.
    pub(crate) fn closed_to_tray(mut self: Pin<&mut Self>) {
        let Some(notice) = self
            .as_mut()
            .rust_mut()
            .tray
            .closed_to_tray(SystemTime::now())
        else {
            return;
        };
        let note = self
            .as_mut()
            .rust_mut()
            .system
            .change_settings(|s| s.close_notice_shown = true);
        if note.is_some() {
            self.as_mut().rust_mut().notice = note;
        }
        self.tell_tray(&notice);
    }

    /// Applies the preset `by` steps away (‹ is −1, › is +1), through the
    /// same command as the menu, so it is logged and undoable.
    pub(crate) fn step_preset(self: Pin<&mut Self>, by: i32) {
        let step = if by < 0 { Step::Previous } else { Step::Next };
        let route = {
            let panel = self.rust();
            let state = Apply::state(panel.studio.session());
            let yours = panel.library.yours().iter().map(|s| &s.preset);
            let context = TrayContext {
                presets: panel.library.builtin().iter().chain(yours).collect(),
                current: state.sound.preset.as_deref(),
                bypassed: state.bypass,
            };
            context.resolve(TrayAction::StepPreset(step))
        };
        if let Route::Sound(command) = route {
            self.run(command);
        }
    }

    /// Follows SkyEQ's output for the icon (reading the audio thread's
    /// side first if `fresh`), and raises the notices that are due.
    pub(crate) fn watch_tray(mut self: Pin<&mut Self>, fresh: bool) {
        let now = SystemTime::now();
        let heard = self.as_mut().rust_mut().system.heard(fresh);
        let present = self.rust().system.has_output();
        let mut panel = self.as_mut().rust_mut();
        let mut due: Vec<Notice> = Vec::new();
        if let Some((report, fault)) = heard {
            due.extend(panel.tray.heard(&report, fault, now));
        }
        if panel.system.live() {
            due.extend(panel.tray.output(present, now));
        }
        if due.is_empty() {
            self.show_tray();
            return;
        }
        for notice in &due {
            self.as_mut().rust_mut().notice = Some(notice.body.clone());
            self.as_mut().tell_tray(notice);
        }
        self.refresh();
    }

    /// Shows the tray's state; Qt redraws the icon only when it changes.
    pub(crate) fn show_tray(mut self: Pin<&mut Self>) {
        let shown = shown(self.rust(), SystemTime::now());
        self.as_mut()
            .set_tray_state(QString::from(shown.icon.key()));
        self.as_mut()
            .set_tooltip(QString::from(shown.tooltip.as_str()));
        self.set_protect_line(QString::from(shown.protect.line()));
    }

    /// Hands `notice` to the tray icon.
    fn tell_tray(self: Pin<&mut Self>, notice: &Notice) {
        self.alert(
            QString::from(notice.title.as_str()),
            QString::from(notice.body.as_str()),
        );
    }
}
