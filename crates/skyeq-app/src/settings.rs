//! What SkyEQ remembers between launches: the System-wide switch (card R-3)
//! and the tray's settings (card UI-4).
//!
//! ```toml
//! schema_version = 2
//! system_wide = true
//! show_icon = true
//! close_keeps_running = true
//! start_at_login = false
//! close_notice_shown = false
//! ```
//!
//! Read strictly, like presets: an unknown key or a wrong value is reported,
//! and the defaults are used instead. A missing key keeps its default, so a
//! schema 1 file (the switch only) still reads. Written atomically.

use std::path::Path;

use crate::library::{LibraryError, write_atomic};
use crate::tray::TraySettings;

/// The settings file's schema.
const SCHEMA_VERSION: i64 = 2;

/// The schemas this SkyEQ reads: 1 holds only the switch.
const READS: [i64; 2] = [1, SCHEMA_VERSION];

/// The settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// System-wide is on: SkyEQ is the default output while it runs.
    pub system_wide: bool,
    /// The tray icon and what closing the window does.
    pub tray: TraySettings,
    /// The one-time "SkyEQ is still running" notice was shown.
    pub close_notice_shown: bool,
}

impl Settings {
    /// Reads `path`. A missing file gives the defaults; a bad one, or one
    /// that cannot be read, gives the defaults and the reason.
    #[must_use]
    pub fn load(path: &Path) -> (Self, Option<String>) {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Self::default(), None),
            Err(e) => return (Self::default(), Some(format!("{}: {e}", path.display()))),
        };
        match parse(&text) {
            Ok(settings) => (settings, None),
            Err(why) => (Self::default(), Some(format!("{}: {why}", path.display()))),
        }
    }

    /// Writes the settings to `path`.
    ///
    /// # Errors
    /// [`LibraryError::Io`] if the file cannot be written.
    pub fn save(&self, path: &Path) -> Result<(), LibraryError> {
        let text = format!(
            "# SkyEQ settings\nschema_version = {SCHEMA_VERSION}\nsystem_wide = {}\n\
             show_icon = {}\nclose_keeps_running = {}\nstart_at_login = {}\n\
             close_notice_shown = {}\n",
            self.system_wide,
            self.tray.show_icon,
            self.tray.close_keeps_running,
            self.tray.start_at_login,
            self.close_notice_shown,
        );
        write_atomic(path, &text)
    }
}

/// The setting `key` in `settings`, if it is an on/off one.
fn switch<'a>(settings: &'a mut Settings, key: &str) -> Option<&'a mut bool> {
    match key {
        "system_wide" => Some(&mut settings.system_wide),
        "show_icon" => Some(&mut settings.tray.show_icon),
        "close_keeps_running" => Some(&mut settings.tray.close_keeps_running),
        "start_at_login" => Some(&mut settings.tray.start_at_login),
        "close_notice_shown" => Some(&mut settings.close_notice_shown),
        _ => None,
    }
}

/// The settings in `text`, or why they cannot be read.
fn parse(text: &str) -> Result<Settings, String> {
    let table = text
        .parse::<toml::Table>()
        .map_err(|e| e.message().to_owned())?;
    let mut settings = Settings::default();
    let mut version = None;
    for (key, value) in &table {
        if key == "schema_version" {
            let toml::Value::Integer(v) = value else {
                return Err(format!("{key} has the wrong kind of value"));
            };
            version = Some(*v);
            continue;
        }
        let Some(slot) = switch(&mut settings, key) else {
            return Err(format!("{key} is not a setting"));
        };
        let toml::Value::Boolean(on) = value else {
            return Err(format!("{key} has the wrong kind of value"));
        };
        *slot = *on;
    }
    match version {
        Some(v) if READS.contains(&v) => Ok(settings),
        Some(v) => Err(format!("schema_version {v} is not one this SkyEQ reads")),
        None => Err("schema_version is missing".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_cannot_be_read_is_said() {
        let made = crate::library::TestFolder::new("settings-folder");
        let folder = made.0.clone();
        std::fs::create_dir_all(&folder).unwrap();
        let (settings, why) = Settings::load(&folder);
        assert_eq!(settings, Settings::default());
        assert!(why.is_some_and(|w| w.starts_with(&folder.display().to_string())));
        let (_, why) = Settings::load(&folder.join("skyeq-no-such-file.toml"));
        assert_eq!(why, None);
    }

    #[test]
    fn settings_round_trip_and_bad_ones_are_refused() {
        let path = std::env::temp_dir().join(format!("skyeq-settings-{}.toml", std::process::id()));
        let on = Settings {
            system_wide: true,
            tray: TraySettings {
                show_icon: false,
                close_keeps_running: true,
                start_at_login: true,
            },
            close_notice_shown: true,
        };
        on.save(&path).unwrap();
        assert_eq!(Settings::load(&path), (on, None));
        let _ = std::fs::remove_file(&path);
        assert_eq!(Settings::load(&path), (Settings::default(), None));
        assert!(parse("schema_version = 1\nsystem_wide = \"yes\"").is_err());
        assert!(parse("schema_version = 1\ncolour = 1").is_err());
        assert!(parse("system_wide = true").is_err());
        assert!(parse("schema_version = 3\nsystem_wide = true").is_err());
        assert!(parse("schema_version = \"2\"").is_err());
    }

    #[test]
    fn a_schema_1_file_still_reads_with_the_tray_defaults() {
        let old = parse("schema_version = 1\nsystem_wide = true").unwrap();
        assert!(old.system_wide);
        assert_eq!(old.tray, TraySettings::default());
        assert!(old.tray.show_icon && old.tray.close_keeps_running);
        assert!(!old.tray.start_at_login && !old.close_notice_shown);
    }
}
