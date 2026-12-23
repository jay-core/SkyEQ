//! SkyEQ's own set-up on Windows (card R-17): no installer and no script.
//!
//! The first time System-wide is turned on, SkyEQ starts itself once more
//! with administrator rights, which Windows asks you about. That second
//! SkyEQ copies the effect to Program Files, registers it, puts it on every
//! output, restarts Windows' audio service and ends. Each step that fails
//! says which it was and what Windows answered ([`Failure`]).
#![allow(unsafe_code, reason = "calls Windows to elevate, load and copy")]

use core::ptr::{null, null_mut};
use std::io;
use std::path::{Path, PathBuf};
use std::{env, fs};

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_FILE_NOT_FOUND, FreeLibrary, GetLastError, WAIT_OBJECT_0,
};
use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_DELAY_UNTIL_REBOOT, MoveFileExW};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
use windows_sys::Win32::UI::Shell::{
    FOLDERID_ProgramFiles, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, SHGetKnownFolderPath,
    ShellExecuteExW, ShellExecuteW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};

use crate::plan::{self, EFFECT, Edit, Value, Values};
pub use crate::registry::permit;
use crate::registry::{Key, delete_key, wide};
use crate::service;
use crate::steps::{Failure, Step, from_exit, to_exit};

const FILE: &str = "SkyEqApo.dll";
const SET_UP: &str = "--set-up-effect";
const REMOVE: &str = "--remove-effect";

const RENDER: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render";
const AUDIO: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Audio";
const UNSIGNED: &str = "disableprotectedaudiodg";
const SKYEQ: &str = r"SOFTWARE\SkyEQ";
const BEFORE: &str = r"SOFTWARE\SkyEQ\Apo";
const NOT_SET: u32 = u32::MAX;

/// What Windows calls error `code`.
pub(crate) fn explain(code: u32) -> String {
    io::Error::from_raw_os_error(i32::from_ne_bytes(code.to_ne_bytes())).to_string()
}

fn code_of(e: &io::Error) -> u32 {
    e.raw_os_error().map_or(ERROR_FILE_NOT_FOUND, |n| {
        u32::from_ne_bytes(n.to_ne_bytes())
    })
}

fn at(step: Step) -> impl Fn(u32) -> Failure {
    move |code| Failure { step, code }
}

fn shipped() -> io::Result<PathBuf> {
    Ok(env::current_exe()?.with_file_name(FILE))
}

fn program_files() -> PathBuf {
    let folder = FOLDERID_ProgramFiles;
    let mut path = null_mut();
    let hr = unsafe { SHGetKnownFolderPath(&raw const folder, 0, null_mut(), &raw mut path) };
    let mut units = Vec::new();
    if hr >= 0 {
        let mut next = path.cast_const();
        while unsafe { next.read() } != 0 {
            units.push(unsafe { next.read() });
            next = unsafe { next.add(1) };
        }
    }
    unsafe { CoTaskMemFree(path.cast_const().cast()) };
    if units.is_empty() {
        PathBuf::from(r"C:\Program Files")
    } else {
        PathBuf::from(String::from_utf16_lossy(&units))
    }
}

fn home() -> PathBuf {
    program_files().join("SkyEQ")
}

fn path_units(path: &Path) -> Vec<u16> {
    wide(&path.to_string_lossy())
}

/// Moves a file Windows still holds out of the way, to be deleted at the
/// next restart.
fn set_aside(file: &Path) -> io::Result<()> {
    let old = (0..100)
        .map(|n| file.with_extension(format!("old{n}")))
        .find(|p| fs::remove_file(p).is_ok() || !p.exists())
        .ok_or_else(|| io::Error::from(io::ErrorKind::AlreadyExists))?;
    fs::rename(file, &old)?;
    if fs::remove_file(&old).is_err() {
        unsafe {
            MoveFileExW(
                path_units(&old).as_ptr(),
                null(),
                MOVEFILE_DELAY_UNTIL_REBOOT,
            )
        };
    }
    Ok(())
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    if to.exists() && fs::remove_file(to).is_err() {
        set_aside(to)?;
    }
    fs::write(to, fs::read(from)?)
}

fn load(file: &Path) -> Result<(), u32> {
    let library = unsafe { LoadLibraryW(path_units(file).as_ptr()) };
    if library.is_null() {
        return Err(unsafe { GetLastError() });
    }
    unsafe { FreeLibrary(library) };
    Ok(())
}

fn class_key() -> String {
    format!(r"SOFTWARE\Classes\CLSID\{EFFECT}")
}

fn server_key() -> String {
    format!(r"{}\InprocServer32", class_key())
}

fn effect_key() -> String {
    format!(r"SOFTWARE\Classes\AudioEngine\AudioProcessingObjects\{EFFECT}")
}

fn register(file: &Path) -> Result<(), u32> {
    let text = |t: &str| Value::Text(t.to_owned());
    Key::write(&class_key())?.set("", &text("SkyEQ"))?;
    let server = Key::write(&server_key())?;
    server.set("", &text(&file.to_string_lossy()))?;
    server.set("ThreadingModel", &text("Both"))?;
    let effect = Key::write(&effect_key())?;
    for (name, value) in [
        ("FriendlyName", text("SkyEQ")),
        ("Copyright", text("SkyEQ contributors")),
        ("MajorVersion", Value::Number(1)),
        ("MinorVersion", Value::Number(2)),
        ("Flags", Value::Number(0xe)),
        ("MinInputConnections", Value::Number(1)),
        ("MaxInputConnections", Value::Number(1)),
        ("MinOutputConnections", Value::Number(1)),
        ("MaxOutputConnections", Value::Number(1)),
        ("MaxInstances", Value::Number(u32::MAX)),
        ("NumAPOInterfaces", Value::Number(1)),
        (
            "APOInterface0",
            text("{FD7F2B29-24D0-4B5C-B177-592C39F9CA10}"),
        ),
    ] {
        effect.set(name, &value)?;
    }
    Ok(())
}

fn number(values: &Values, name: &str) -> Option<u32> {
    match values.get(name) {
        Some(Value::Number(n)) => Some(*n),
        _ => None,
    }
}

fn allow_unsigned() -> Result<(), u32> {
    let audio = Key::write(AUDIO)?;
    let kept = Key::write(BEFORE)?;
    if number(&kept.values()?, UNSIGNED).is_none() {
        let before = number(&audio.values()?, UNSIGNED).unwrap_or(NOT_SET);
        kept.set(UNSIGNED, &Value::Number(before))?;
    }
    audio.set(UNSIGNED, &Value::Number(1))
}

fn restore_unsigned() -> Result<(), u32> {
    let before = Key::read(BEFORE)
        .and_then(|k| k.values())
        .ok()
        .and_then(|v| number(&v, UNSIGNED));
    let audio = Key::write(AUDIO)?;
    match before {
        Some(NOT_SET) => audio.delete(UNSIGNED)?,
        Some(n) => audio.set(UNSIGNED, &Value::Number(n))?,
        None => {}
    }
    delete_key(SKYEQ)
}

fn settings_key(output: &str) -> String {
    format!(r"{RENDER}\{output}\FxProperties")
}

/// Changes every output's effect settings by `plan`.
///
/// # Errors
/// Windows' first error number; the other outputs are changed anyway.
pub fn change_outputs(plan: impl Fn(&Values) -> Values) -> Result<(), u32> {
    let mut outcome = Ok(());
    for output in Key::read(RENDER)?.keys()? {
        let change = || -> Result<(), u32> {
            let key = Key::write(&settings_key(&output))?;
            let before = key.values()?;
            for edit in plan::edits(&before, &plan(&before)) {
                match edit {
                    Edit::Set(name, value) => key.set(&name, &value)?,
                    Edit::Delete(name) => key.delete(&name)?,
                }
            }
            Ok(())
        };
        outcome = outcome.and(change());
    }
    outcome
}

/// Sets SkyEQ's effect up. Needs administrator rights.
///
/// # Errors
/// The step that failed. Windows' audio service is started again whatever
/// happens.
pub fn set_up() -> Result<(), Failure> {
    let from = shipped()
        .and_then(|p| fs::metadata(&p).map(|_| p))
        .map_err(|e| at(Step::Find)(code_of(&e)))?;
    let to = home().join(FILE);
    permit().map_err(at(Step::Permit))?;
    let stopped = service::stop().map_err(at(Step::Stop))?;
    let work = || -> Result<(), Failure> {
        copy(&from, &to).map_err(|e| at(Step::Copy)(code_of(&e)))?;
        load(&to).map_err(at(Step::Load))?;
        register(&to).map_err(at(Step::Register))?;
        allow_unsigned().map_err(at(Step::Allow))?;
        change_outputs(plan::attached).map_err(at(Step::Attach))
    };
    let outcome = work();
    outcome.and(stopped.start().map_err(at(Step::Start)))
}

/// Takes SkyEQ's effect off Windows and gives every output its own settings
/// back. Needs administrator rights.
///
/// # Errors
/// The step that failed. Windows' audio service is started again whatever
/// happens.
pub fn remove() -> Result<(), Failure> {
    permit().map_err(at(Step::Permit))?;
    let stopped = service::stop().map_err(at(Step::Stop))?;
    let work = || -> Result<(), u32> {
        change_outputs(plan::detached)?;
        restore_unsigned()?;
        delete_key(&effect_key())?;
        delete_key(&class_key())?;
        let file = home().join(FILE);
        if file.exists() && fs::remove_file(&file).is_err() {
            set_aside(&file).map_err(|e| code_of(&e))?;
        }
        let _ = fs::remove_dir(home());
        Ok(())
    };
    let outcome = work().map_err(at(Step::Remove));
    outcome.and(stopped.start().map_err(at(Step::Start)))
}

/// Why SkyEQ's effect must be set up before the output `key` can play
/// through it; `None` when it is ready. Reads only, so it needs no rights.
pub(crate) fn missing(key: &str, name: &str) -> Option<String> {
    let server = Key::read(&server_key())
        .and_then(|k| k.values())
        .unwrap_or_default();
    let Some(Value::Text(file)) = server.get("") else {
        return Some("SkyEQ's audio effect is not in Windows yet".to_owned());
    };
    let Ok(installed) = fs::read(file) else {
        return Some(format!("SkyEQ's audio effect is missing: {file}"));
    };
    let newest = shipped().and_then(fs::read);
    if newest.is_ok_and(|n| n != installed) {
        return Some("Windows has another version of SkyEQ's audio effect".to_owned());
    }
    let audio = Key::read(AUDIO)
        .and_then(|k| k.values())
        .unwrap_or_default();
    if number(&audio, UNSIGNED) != Some(1) {
        return Some("Windows is set to refuse SkyEQ's audio effect".to_owned());
    }
    match Key::read(&settings_key(key)).and_then(|k| k.values()) {
        Ok(values) if plan::is_attached(&values) => None,
        Ok(_) | Err(ERROR_FILE_NOT_FOUND) => {
            Some(format!("SkyEQ's audio effect is not on {name} yet"))
        }
        Err(code) => Some(format!(
            "SkyEQ could not read the settings of {name}. Windows says: {}",
            explain(code)
        )),
    }
}

/// What the elevated SkyEQ is asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Errand {
    /// [`set_up`].
    SetUp,
    /// [`remove`].
    Remove,
}

/// Runs `errand` in a second SkyEQ with administrator rights, which Windows
/// asks the user about, and waits for it.
///
/// # Errors
/// Why it was not done, in words.
pub(crate) fn elevated(errand: Errand) -> Result<(), String> {
    let exe = env::current_exe().map_err(|e| format!("SkyEQ cannot find itself: {e}"))?;
    let (verb, file) = (wide("runas"), path_units(&exe));
    let parameters = wide(match errand {
        Errand::SetUp => SET_UP,
        Errand::Remove => REMOVE,
    });
    let mut run = SHELLEXECUTEINFOW {
        cbSize: u32::try_from(size_of::<SHELLEXECUTEINFOW>()).unwrap_or(0),
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: verb.as_ptr(),
        lpFile: file.as_ptr(),
        lpParameters: parameters.as_ptr(),
        nShow: SW_HIDE,
        ..Default::default()
    };
    if unsafe { ShellExecuteExW(&raw mut run) } == 0 {
        return Err(refused(unsafe { GetLastError() }));
    }
    if run.hProcess.is_null() {
        return Err("Windows did not start SkyEQ's set-up".to_owned());
    }
    let mut exit = u32::MAX;
    let ended = unsafe { WaitForSingleObject(run.hProcess, INFINITE) } == WAIT_OBJECT_0
        && unsafe { GetExitCodeProcess(run.hProcess, &raw mut exit) } != 0;
    unsafe { CloseHandle(run.hProcess) };
    if ended {
        from_exit(exit, explain)
    } else {
        Err("SkyEQ lost track of its set-up".to_owned())
    }
}

/// Why Windows did not start the elevated SkyEQ.
fn refused(code: u32) -> String {
    const CANCELLED: u32 = 1223;
    if code == CANCELLED {
        "Windows' question was answered No. SkyEQ needs a Yes once, from an administrator, to add its audio effect".to_owned()
    } else {
        format!(
            "Windows did not let SkyEQ ask for administrator rights: {}",
            explain(code)
        )
    }
}

/// Does what `args` ask of an elevated SkyEQ; `None` when they ask for
/// nothing and the window should open. The number is the exit code.
#[must_use]
pub fn run_errand(args: impl IntoIterator<Item = String>) -> Option<i32> {
    let outcome = args.into_iter().find_map(|arg| match arg.as_str() {
        SET_UP => Some(set_up()),
        REMOVE => Some(remove()),
        _ => None,
    })?;
    Some(i32::from_ne_bytes(to_exit(outcome).to_ne_bytes()))
}

/// Opens Windows' Sound settings, where the default output is chosen.
pub(crate) fn open_sound_settings() {
    let (verb, page) = (wide("open"), wide("ms-settings:sound"));
    unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            page.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
}
