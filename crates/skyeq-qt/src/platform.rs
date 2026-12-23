//! The window's one door to the system (card R-10): its audio, its
//! settings folder and start at login.
//!
//! | System | Audio | Settings folder | Start at login |
//! |---|---|---|---|
//! | Linux | PipeWire (`skyeq-backend-pipewire`) | `~/.config/skyeq` | the autostart file |
//! | macOS | a Core Audio process tap (`skyeq-backend-coreaudio`, card R-13) | `~/Library/Application Support/SkyEQ` | not built yet (P6b stage 4) |
//! | Windows | SkyEQ's effect (`skyeq-backend-apo`, cards R-16, R-17) | `%APPDATA%\SkyEQ` | not built yet |
//!
//! Where the audio is not built, every call says so and the window shows
//! it; the handles it would return cannot be made, so nothing pretends to
//! play. `XDG_CONFIG_HOME`, when set, is SkyEQ's settings home on every
//! system, so the screenshot run never touches your settings.

use std::path::{Path, PathBuf};

pub(crate) use skyeq_backend_api::host::{OutputChoice, OutputInfo, Report, Source, Target};

#[cfg(target_os = "linux")]
pub(crate) use linux::{
    LISTEN_INTO_OUTPUT, Playback, SINK, System, graph_rate, play, record, settings_dir, start,
    start_at_login,
};
#[cfg(target_os = "macos")]
pub(crate) use macos::{
    LISTEN_INTO_OUTPUT, Playback, SINK, System, graph_rate, play, record, settings_dir, start,
    start_at_login,
};
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(crate) use unbuilt::{LISTEN_INTO_OUTPUT, Playback, SINK, play, record, start_at_login};
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub(crate) use unbuilt::{System, graph_rate, start};
#[cfg(target_os = "windows")]
pub(crate) use windows::{System, graph_rate, run_errand, settings_dir, start};

/// `$XDG_CONFIG_HOME`, when it is set to an absolute path.
pub(crate) fn xdg_config_home() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

/// The folder named by the environment variable `var`, if set.
fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

/// `dir` joined to `name`, or `name` alone when `dir` is unknown.
fn under(dir: Option<PathBuf>, name: &Path) -> PathBuf {
    dir.unwrap_or_default().join(name)
}

/// Linux: PipeWire.
#[cfg(target_os = "linux")]
mod linux {
    use std::path::{Path, PathBuf};

    use skyeq_backend_pipewire as backend;
    use skyeq_backend_pipewire::system::{self, Config};

    pub(crate) use skyeq_backend_pipewire::system::System;
    pub(crate) use skyeq_backend_pipewire::{Playback, Recording};

    use super::{Source, Target, env_dir, under, xdg_config_home};

    /// SkyEQ's output's name, which Listen plays into while it runs.
    pub(crate) const SINK: &str = system::SINK_NAME;

    /// Listen plays dry into SkyEQ's output while it runs, so its chain
    /// processes it.
    pub(crate) const LISTEN_INTO_OUTPUT: bool = true;

    /// A PipeWire error, in the status line's words.
    fn text(e: &backend::StreamError) -> String {
        format!("PipeWire: {e:?}")
    }

    /// The user's settings home: `$XDG_CONFIG_HOME`, else `~/.config`.
    fn config_home() -> PathBuf {
        xdg_config_home().unwrap_or_else(|| under(env_dir("HOME"), Path::new(".config")))
    }

    /// `~/.config/skyeq`.
    pub(crate) fn settings_dir() -> PathBuf {
        config_home().join("skyeq")
    }

    /// Writes or removes the autostart file that starts `exe` in the tray.
    pub(crate) fn start_at_login(exe: &Path, on: bool) -> Result<(), String> {
        crate::login::set(&config_home(), exe, on).map_err(|e| e.to_string())
    }

    /// Plays `fill`'s stereo samples at `rate` Hz to `target`, or to the
    /// default output.
    pub(crate) fn play<F>(
        name: &str,
        rate: u32,
        target: Option<Target>,
        fill: F,
    ) -> Result<Playback, String>
    where
        F: FnMut(&mut [f32]) + Send + 'static,
    {
        backend::play(name, rate, target, fill).map_err(|e| text(&e))
    }

    /// Records `source` at `rate` Hz, handing each buffer to `take`.
    pub(crate) fn record<F>(
        name: &str,
        rate: u32,
        source: Source,
        take: F,
    ) -> Result<Recording, String>
    where
        F: FnMut(&[f32]) + Send + 'static,
    {
        backend::record(name, rate, source, take).map_err(|e| text(&e))
    }

    /// The rate the system's audio runs at, if it says.
    pub(crate) fn graph_rate() -> Option<u32> {
        system::graph_rate().ok().flatten()
    }

    /// Starts SkyEQ's output at `rate` Hz, running `effect` on every buffer.
    pub(crate) fn start<F>(rate: u32, effect: F) -> Result<System, String>
    where
        F: FnMut(&mut [f32]) + Send + 'static,
    {
        system::start(Config::new(rate), effect).map_err(|e| text(&e))
    }
}

/// macOS: a Core Audio process tap (card R-13).
#[cfg(target_os = "macos")]
mod macos {
    use std::path::{Path, PathBuf};

    use skyeq_backend_coreaudio as backend;

    pub(crate) use backend::system::System;
    pub(crate) use backend::{Playback, Recording};

    use super::{Source, Target, env_dir, under, xdg_config_home};

    /// Never used: Listen plays through its own chain (see below).
    pub(crate) const SINK: &str = "";

    /// SkyEQ's own sound is left out of the tap, so it never hears itself:
    /// Listen plays through its own chain to the output instead.
    pub(crate) const LISTEN_INTO_OUTPUT: bool = false;

    /// Start at login is P6b stage 4.
    pub(crate) fn start_at_login(_exe: &Path, _on: bool) -> Result<(), String> {
        Err("not built for macOS yet".to_owned())
    }

    /// Plays `fill`'s stereo samples at `rate` Hz to `target`, or to the
    /// default output.
    pub(crate) fn play<F>(
        _name: &str,
        rate: u32,
        target: Option<Target>,
        fill: F,
    ) -> Result<Playback, String>
    where
        F: FnMut(&mut [f32]) + Send + 'static,
    {
        backend::play(rate, target, fill)
    }

    /// Records `source` at `rate` Hz, handing each buffer to `take`.
    pub(crate) fn record<F>(
        _name: &str,
        rate: u32,
        source: Source,
        take: F,
    ) -> Result<Recording, String>
    where
        F: FnMut(&[f32]) + Send + 'static,
    {
        backend::record(rate, source, take)
    }

    /// The rate the default output runs at, if SkyEQ plays at it.
    pub(crate) fn graph_rate() -> Option<u32> {
        backend::graph_rate()
    }

    /// Starts SkyEQ's output at `rate` Hz, running `effect` on every buffer.
    pub(crate) fn start<F>(rate: u32, effect: F) -> Result<System, String>
    where
        F: FnMut(&mut [f32]) + Send + 'static,
    {
        backend::system::start(rate, effect)
    }

    /// `~/Library/Application Support/SkyEQ`.
    pub(crate) fn settings_dir() -> PathBuf {
        xdg_config_home().map_or_else(
            || {
                under(
                    env_dir("HOME"),
                    Path::new("Library/Application Support/SkyEQ"),
                )
            },
            |home| home.join("skyeq"),
        )
    }
}

/// Windows' own places.
#[cfg(target_os = "windows")]
mod windows {
    use std::path::{Path, PathBuf};

    use super::{env_dir, under, xdg_config_home};

    pub(crate) use skyeq_backend_apo::system::{System, graph_rate};

    /// Sets SkyEQ's effect up or takes it off, when Windows started this
    /// SkyEQ for that; the exit code says how it went.
    pub(crate) fn run_errand() -> Option<i32> {
        skyeq_backend_apo::setup::run_errand(std::env::args().skip(1))
    }

    /// Starts following Windows' outputs; the sound is processed in Windows'
    /// audio engine, not here.
    pub(crate) fn start<F>(rate: u32, effect: F) -> Result<System, String>
    where
        F: FnMut(&mut [f32]) + Send + 'static,
    {
        drop(effect);
        skyeq_backend_apo::system::start(rate)
    }

    /// `%APPDATA%\SkyEQ`.
    pub(crate) fn settings_dir() -> PathBuf {
        xdg_config_home().map_or_else(
            || under(env_dir("APPDATA"), Path::new("SkyEQ")),
            |home| home.join("skyeq"),
        )
    }
}

/// A system whose audio is not built yet: every call says so.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod unbuilt {
    use std::path::Path;

    #[cfg(not(target_os = "windows"))]
    use super::Report;
    use super::{Source, Target};

    /// This system's name, as the window says it.
    #[cfg(target_os = "windows")]
    const SYSTEM: &str = "Windows";
    /// This system's name, as the window says it.
    #[cfg(not(target_os = "windows"))]
    const SYSTEM: &str = "this system";

    /// What the window shows in place of sound.
    fn unbuilt() -> String {
        format!("No audio on {SYSTEM} yet")
    }

    /// Never used: nothing plays here yet.
    pub(crate) const SINK: &str = "";

    /// Never used: nothing plays here yet.
    pub(crate) const LISTEN_INTO_OUTPUT: bool = false;

    /// A playback stream; none can start here yet.
    pub(crate) enum Playback {}

    impl Playback {
        /// Stops the stream.
        pub(crate) fn stop(self) {
            match self {}
        }
    }

    /// A capture stream; none can start here yet.
    pub(crate) enum Recording {}

    impl Recording {
        /// Stops the stream.
        pub(crate) fn stop(self) {
            match self {}
        }
    }

    #[cfg(not(target_os = "windows"))]
    /// SkyEQ's output; it cannot start here yet.
    pub(crate) enum System {}

    #[cfg(not(target_os = "windows"))]
    impl System {
        /// System-wide on or off.
        pub(crate) fn set_default(&self, _on: bool) {
            match *self {}
        }

        /// Sends SkyEQ's sound to an output.
        pub(crate) fn choose(&self, _id: &str) {
            match *self {}
        }

        /// Sets the system up for SkyEQ.
        pub(crate) fn set_up(&self) {
            match *self {}
        }

        /// Takes away what the set-up added.
        pub(crate) fn remove(&self) {
            match *self {}
        }

        /// Reports since the last call.
        pub(crate) fn reports(&self) -> Vec<Report> {
            match *self {}
        }

        /// Dropouts so far.
        pub(crate) fn gaps(&self) -> u32 {
            match *self {}
        }

        /// Gives the default output back and stops.
        pub(crate) fn stop(self) {
            match self {}
        }
    }

    /// Start at login is not built here yet.
    pub(crate) fn start_at_login(_exe: &Path, _on: bool) -> Result<(), String> {
        Err(format!("not built for {SYSTEM} yet"))
    }

    /// Playback is not built here yet.
    pub(crate) fn play<F>(
        _name: &str,
        _rate: u32,
        _target: Option<Target>,
        fill: F,
    ) -> Result<Playback, String>
    where
        F: FnMut(&mut [f32]) + Send + 'static,
    {
        drop(fill);
        Err(unbuilt())
    }

    /// Capture is not built here yet.
    pub(crate) fn record<F>(
        _name: &str,
        _rate: u32,
        _source: Source,
        take: F,
    ) -> Result<Recording, String>
    where
        F: FnMut(&[f32]) + Send + 'static,
    {
        drop(take);
        Err(unbuilt())
    }

    #[cfg(not(target_os = "windows"))]
    /// No rate to follow here.
    pub(crate) const fn graph_rate() -> Option<u32> {
        None
    }

    #[cfg(not(target_os = "windows"))]
    /// SkyEQ's output is not built here yet.
    pub(crate) fn start<F>(_rate: u32, effect: F) -> Result<System, String>
    where
        F: FnMut(&mut [f32]) + Send + 'static,
    {
        drop(effect);
        Err(unbuilt())
    }
}
