//! # skyeq — the SkyEQ desktop app (card R-1)
//!
//! Qt Quick UI over the product code. The UI layer only shows numbers that
//! the Rust side computed and sends user actions back; it never computes
//! sound itself (thin-UI rule, card P1-9).

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod bridge;
mod editors;
mod listen;
#[cfg(target_os = "linux")]
mod login;
mod measure;
mod panel;
mod platform;
mod presets;
mod system;
mod tray;
mod view;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};

/// Exit status when the window cannot be made: Qt has printed why.
const LOAD_FAILED: i32 = 1;

fn main() {
    #[cfg(target_os = "windows")]
    if let Some(code) = platform::run_errand() {
        std::process::exit(code);
    }
    let mut app = QGuiApplication::new();
    bridge::qobject::watch_quit_event();
    let mut engine = QQmlApplicationEngine::new();
    let _failed = engine.as_mut().map(|mut engine| {
        let failed = engine
            .as_mut()
            .on_object_creation_failed(|_, _| std::process::exit(LOAD_FAILED));
        engine.load(&QUrl::from("qrc:/qt/qml/SkyEQ/App/qml/Main.qml"));
        failed
    });
    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
