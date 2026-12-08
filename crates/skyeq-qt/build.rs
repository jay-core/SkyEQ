//! Builds the Rust ↔ Qt bridge and the QML module (card R-1).
//!
//! Qt is found through the `QMAKE` environment variable (set in
//! `.cargo/config.toml` for the Linux PC; `tools/run.sh` and `tools/check.sh`
//! set the Mac's). On Linux the Qt library folder is written into the binary
//! as its run path, so `skyeq` starts without any environment set; on the Mac
//! the Qt build tools write it themselves, and Windows has no run path.

use std::process::Command;

use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};

/// The window's parts (card R-4), each a file in `qml/`.
const PARTS: [&str; 30] = [
    "Main",
    "Header",
    "StatusBar",
    "PresetTitle",
    "EqScreen",
    "PanelFrame",
    "GraphicEditor",
    "ParamEditor",
    "SimpleEditor",
    "MacroFader",
    "BandAxis",
    "DbScale",
    "FreqAxis",
    "ReadoutBar",
    "MenuDrawer",
    "ThemeDrawer",
    "KeysSheet",
    "Btn",
    "BoxBtn",
    "Txt",
    "Mono",
    "Cap",
    "Ctl",
    "Rule",
    "Tag",
    "Ul",
    "Swatch",
    "Wordmark",
    "ToolTipLite",
    "Field",
];

/// More parts.
const MORE_PARTS: [&str; 7] = [
    "Grow",
    "Hatch",
    "Nudge",
    "TrayPanel",
    "SimCard",
    "SimulateScreen",
    "MeasureScreen",
];

/// The tray icon's three states (card UI-4), served at
/// `qrc:/qt/qml/SkyEQ/App/icons/`.
const ICONS: [&str; 3] = [
    "icons/tray-on.svg",
    "icons/tray-bypassed.svg",
    "icons/tray-fault.svg",
];

/// The parts every other part reads, one instance each.
const SINGLETONS: [&str; 2] = ["Theme", "Store"];

fn main() {
    let qmake = std::env::var("QMAKE").unwrap_or_else(|_| String::from("qmake6"));
    let linux = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux");
    if linux
        && let Ok(out) = Command::new(&qmake)
            .args(["-query", "QT_INSTALL_LIBS"])
            .output()
    {
        let libs = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if !libs.is_empty() {
            println!("cargo:rustc-link-arg-bins=-Wl,-rpath,{libs}");
        }
    }
    println!("cargo:rerun-if-env-changed=QMAKE");
    let parts = PARTS
        .iter()
        .chain(MORE_PARTS.iter())
        .map(|name| QmlFile::from(format!("qml/{name}.qml")));
    let singletons = SINGLETONS
        .iter()
        .map(|name| QmlFile::from(format!("qml/{name}.qml")).singleton(true));
    CxxQtBuilder::new_qml_module(QmlModule::new("SkyEQ.App").qml_files(parts.chain(singletons)))
        .qt_module("Quick")
        .qrc_resources(ICONS)
        .files(["src/bridge.rs"])
        .build();
}
