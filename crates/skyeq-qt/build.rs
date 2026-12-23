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
const PARTS: [&str; 31] = [
    "Main",
    "Header",
    "StatusBar",
    "Dial",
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
const MORE_PARTS: [&str; 9] = [
    "Grow",
    "Hatch",
    "Nudge",
    "TrayPanel",
    "SimCard",
    "SimulateScreen",
    "MeasureScreen",
    "OutputList",
    "Trouble",
];

/// The tray icon's three states (cards UI-4, R-11), served at
/// `qrc:/qt/qml/SkyEQ/App/icons/`: the glyph for the macOS menu bar and the
/// Linux tray (the Mac's at 36 pixels, see `tools/icons`), the app icon for
/// the Windows tray. `tools/icons` makes them.
const ICONS: [&str; 9] = [
    "icons/tray-on.svg",
    "icons/tray-bypassed.svg",
    "icons/tray-fault.svg",
    "icons/mac/tray-on.svg",
    "icons/mac/tray-bypassed.svg",
    "icons/mac/tray-fault.svg",
    "icons/win/tray-on.ico",
    "icons/win/tray-bypassed.ico",
    "icons/win/tray-fault.ico",
];

/// The parts every other part reads, one instance each.
const SINGLETONS: [&str; 2] = ["Theme", "Store"];

/// The app icon every Windows build carries (card R-11).
const WINDOWS_ICON: &str = "../../packaging/windows/skyeq.ico";

/// Resource type of one icon image.
const RT_ICON: u16 = 3;
/// Resource type of an icon group.
const RT_GROUP_ICON: u16 = 14;

/// `v` as two little-endian bytes.
fn put16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// `v` as four little-endian bytes.
fn put32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// Pads `out` with zeros to a multiple of four bytes.
fn align(out: &mut Vec<u8>) {
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

/// A resource's name: a number, or a string as UTF-16.
enum Name<'a> {
    Id(u16),
    Text(&'a str),
}

/// One resource, as a `.res` file stores it.
fn resource(out: &mut Vec<u8>, kind: u16, name: &Name, data: &[u8]) -> Option<()> {
    let mut head = Vec::new();
    put16(&mut head, 0xffff);
    put16(&mut head, kind);
    match name {
        Name::Id(id) => {
            put16(&mut head, 0xffff);
            put16(&mut head, *id);
        }
        Name::Text(text) => {
            for unit in text.encode_utf16() {
                put16(&mut head, unit);
            }
            put16(&mut head, 0);
        }
    }
    align(&mut head);
    put32(&mut head, 0);
    put16(&mut head, 0x1010);
    put16(&mut head, 0);
    put32(&mut head, 0);
    put32(&mut head, 0);
    put32(out, u32::try_from(data.len()).ok()?);
    put32(out, u32::try_from(head.len() + 8).ok()?);
    out.extend_from_slice(&head);
    out.extend_from_slice(data);
    align(out);
    Some(())
}

/// The `.res` file that carries the images of the ICO file `ico` as the
/// icon group `IDI_ICON1`, the name Qt's windows take their icon from.
fn icon_resources(ico: &[u8]) -> Option<Vec<u8>> {
    let word = |at: usize| {
        ico.get(at..at + 2)
            .and_then(|b| b.try_into().ok())
            .map(u16::from_le_bytes)
    };
    let dword = |at: usize| {
        ico.get(at..at + 4)
            .and_then(|b| b.try_into().ok())
            .map(u32::from_le_bytes)
    };
    let count = word(4)?;
    let mut out = Vec::new();
    resource(&mut out, 0, &Name::Id(0), &[])?;
    let mut group = Vec::new();
    put16(&mut group, 0);
    put16(&mut group, 1);
    put16(&mut group, count);
    for i in 0..count {
        let entry = 6 + usize::from(i) * 16;
        let size = dword(entry + 8)?;
        let start = usize::try_from(dword(entry + 12)?).ok()?;
        let image = ico.get(start..start + usize::try_from(size).ok()?)?;
        let id = i + 1;
        resource(&mut out, RT_ICON, &Name::Id(id), image)?;
        group.extend_from_slice(ico.get(entry..entry + 8)?);
        put32(&mut group, size);
        put16(&mut group, id);
    }
    resource(&mut out, RT_GROUP_ICON, &Name::Text("IDI_ICON1"), &group)?;
    Some(out)
}

/// On Windows (MSVC), links the app icon into `skyeq.exe`.
fn windows_icon() {
    println!("cargo:rerun-if-changed={WINDOWS_ICON}");
    let windows = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc");
    if !(windows && msvc) {
        return;
    }
    let out_dir = std::env::var("OUT_DIR").unwrap_or_default();
    let res = std::path::Path::new(&out_dir).join("skyeq-icon.res");
    let made = std::fs::read(WINDOWS_ICON)
        .ok()
        .and_then(|ico| icon_resources(&ico))
        .and_then(|bytes| std::fs::write(&res, bytes).ok());
    if made.is_none() {
        eprintln!("cannot make the icon resource from {WINDOWS_ICON}");
        std::process::exit(1);
    }
    println!("cargo:rustc-link-arg-bins={}", res.display());
}

fn main() {
    windows_icon();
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
