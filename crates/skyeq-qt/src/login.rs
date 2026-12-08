//! Start at login, in the tray (card UI-4). On Linux this is the desktop's
//! autostart folder (XDG Autostart): one file, `skyeq.desktop`, written
//! when the setting is turned on and removed when it is turned off. Nothing
//! else on the system changes. The other systems get their own way when
//! they are ported (P6, P7).

use std::io;
use std::path::{Path, PathBuf};

/// The autostart entry's file in the settings folder `config_home`.
pub(crate) fn entry_path(config_home: &Path) -> PathBuf {
    config_home.join("autostart").join("skyeq.desktop")
}

/// `exe` as one argument of a desktop entry's `Exec` key: quoted, with the
/// reserved characters escaped as the Desktop Entry spec asks, then escaped
/// again as a string value.
fn exec_argument(exe: &Path) -> String {
    let mut quoted = String::from("\"");
    for c in exe.to_string_lossy().chars() {
        match c {
            '"' | '`' | '$' => {
                quoted.push_str("\\\\");
                quoted.push(c);
            }
            '\\' => quoted.push_str("\\\\\\\\"),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

/// The autostart entry that starts `exe` in the tray.
pub(crate) fn entry(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=SkyEQ\n\
         Comment=System-wide equalizer, started in the tray\n\
         Exec={} --tray\nIcon=skyeq\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
        exec_argument(exe)
    )
}

/// Writes the entry for `exe` under `config_home` if `on`, else removes it.
/// Removing an entry that is not there is not an error.
pub(crate) fn set(config_home: &Path, exe: &Path, on: bool) -> io::Result<()> {
    let path = entry_path(config_home);
    if !on {
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        };
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let partial = path.with_extension("desktop.partial");
    std::fs::write(&partial, entry(exe))?;
    std::fs::rename(&partial, &path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_it_on_writes_one_entry_and_off_removes_it() {
        let home = std::env::temp_dir().join(format!("skyeq-login-{}", std::process::id()));
        let exe = Path::new("/opt/Sky EQ/skyeq");
        set(&home, exe, true).unwrap();
        let text = std::fs::read_to_string(entry_path(&home)).unwrap();
        assert!(text.starts_with("[Desktop Entry]\n"));
        assert!(text.contains("\nExec=\"/opt/Sky EQ/skyeq\" --tray\n"));
        set(&home, exe, true).unwrap();
        set(&home, exe, false).unwrap();
        assert!(!entry_path(&home).exists());
        set(&home, exe, false).unwrap();
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn reserved_characters_are_escaped() {
        assert_eq!(exec_argument(Path::new("/a/b")), "\"/a/b\"");
        assert_eq!(
            exec_argument(Path::new("/a\"$`/50%")),
            "\"/a\\\\\"\\\\$\\\\`/50%%\""
        );
        assert_eq!(exec_argument(Path::new("/a\\b")), "\"/a\\\\\\\\b\"");
    }
}
