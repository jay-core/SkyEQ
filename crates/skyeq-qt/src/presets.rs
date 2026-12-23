//! Presets in the window (card R-2): the lists in the **Presets ▾** menu,
//! applying one, Save as…, Import… and Export…. Files and formats belong to
//! `skyeq_app::library`. This module only turns QML calls into library calls,
//! and presets into `ApplyPreset` commands, so undo covers them too.

use core::pin::Pin;
use std::path::{Path, PathBuf};

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QUrl};
use skyeq_app::command::Command;
use skyeq_app::library::{Library, LibraryError};
use skyeq_app::session::Apply;
use skyeq_app::state::Sound;
use skyeq_engine::codec;
use skyeq_engine::preset::Preset;

use crate::bridge::qobject;
use crate::panel::index;

/// SkyEQ's folder: `$XDG_CONFIG_HOME/skyeq` when that is set, else the
/// system's own place (`~/.config/skyeq` on Linux; the others in
/// [`crate::platform`]). Without a home folder it is in the folder SkyEQ was
/// started from.
pub(crate) fn config_dir() -> PathBuf {
    crate::platform::settings_dir()
}

/// Your presets' folder, in SkyEQ's folder.
pub(crate) fn presets_dir() -> PathBuf {
    config_dir().join("presets")
}

/// Your presets, and what the status line says about files that did not
/// load (`None` if all of them loaded).
pub(crate) fn open_library() -> (Library, Option<String>) {
    let library = Library::open(presets_dir());
    let note = library
        .problems
        .first()
        .map(|first| match library.problems.len() {
            1 => format!("Preset not loaded: {first}"),
            n => format!("Preset not loaded: {first} (and {} more)", n - 1),
        });
    (library, note)
}

/// The preset or simulation `sound` came from, while there is one: a preset
/// you removed leaves its sound playing, without a name.
pub(crate) fn origin<'a>(sound: &'a Sound, library: &Library) -> Option<&'a str> {
    sound.preset.as_deref().filter(|name| {
        library.named(name).is_some() || library.simulations().iter().any(|p| p.name == *name)
    })
}

/// The header's preset name: the preset's name, followed by " •" once you
/// change the sound.
pub(crate) fn preset_label(sound: &Sound, library: &Library) -> String {
    match (origin(sound, library), sound.modified) {
        (Some(name), false) => name.to_owned(),
        (Some(name), true) => format!("{name} •"),
        (None, _) => "No preset".to_owned(),
    }
}

/// The local path behind a file dialog's URL.
fn local_path(url: &QUrl) -> Result<PathBuf, String> {
    url.to_local_file()
        .map(|p| PathBuf::from(String::from(&p)))
        .ok_or_else(|| "Presets are read from and written to local files only".to_owned())
}

/// A file's name as the status line shows it.
fn shown(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The format `codec::format_of` picks for `file`, in words.
fn format_words(file: &str) -> &'static str {
    match codec::format_of(file) {
        codec::Format::SkyEq => "SkyEQ preset",
        codec::Format::Csv => "CSV",
        codec::Format::EqualizerApo
        | codec::Format::AutoEqParametric
        | codec::Format::AutoEqGraphic => "Equalizer APO",
    }
}

impl qobject::EqPanel {
    pub(crate) fn builtin_name(&self, i: i32) -> QString {
        let preset = self.rust().library.builtin().get(index(i));
        QString::from(preset.map_or("", |p| p.name.as_str()))
    }

    pub(crate) fn yours_name(&self, i: i32) -> QString {
        let saved = self.rust().library.yours().get(index(i));
        QString::from(saved.map_or("", |s| s.preset.name.as_str()))
    }

    pub(crate) fn apply_builtin(self: Pin<&mut Self>, i: i32) {
        if let Some(preset) = self.rust().library.builtin().get(index(i)).cloned() {
            self.run(Command::ApplyPreset(Box::new(preset)));
        }
    }

    /// Applies simulation `i`: its voicing plays through the EQ, through the
    /// same command as a preset, so it is logged and undoable.
    pub(crate) fn apply_simulation(self: Pin<&mut Self>, i: i32) {
        if let Some(preset) = self.rust().library.simulations().get(index(i)).cloned() {
            self.run(Command::ApplyPreset(Box::new(preset)));
        }
    }

    pub(crate) fn apply_yours(self: Pin<&mut Self>, i: i32) {
        let saved = self.rust().library.yours().get(index(i));
        if let Some(preset) = saved.map(|s| s.preset.clone()) {
            self.run(Command::ApplyPreset(Box::new(preset)));
        }
    }

    /// Saves the sound as the preset called `name`, then loads it, so the
    /// header shows its name. A new name makes a preset of yours; the name
    /// of a built-in preset or one of yours overwrites it, and its original
    /// is kept to restore (card R-12). Returns false if it was refused; the
    /// reason is in the status line.
    pub(crate) fn save_preset(mut self: Pin<&mut Self>, name: &QString) -> bool {
        let sound = Apply::state(self.rust().studio.session())
            .sound
            .to_preset("");
        let name = String::from(name);
        let library = &mut self.as_mut().rust_mut().library;
        let saved = match library.named(&name).map(str::to_owned) {
            Some(existing) => library.overwrite(&sound, &existing).map(|p| {
                (
                    format!("Saved over \"{}\"; its original is kept", p.name),
                    p,
                )
            }),
            None => library.save_as(&sound, &name).map(|s| {
                (
                    format!("Saved \"{}\" as {}", s.preset.name, shown(&s.file)),
                    s.preset.clone(),
                )
            }),
        };
        match saved {
            Ok((note, preset)) => {
                self.load(preset, note);
                true
            }
            Err(e) => {
                self.tell(&e);
                false
            }
        }
    }

    /// The exact name of the preset called `name` (case ignored), or empty
    /// if there is none: saving under it overwrites that one.
    pub(crate) fn preset_named(&self, name: &QString) -> QString {
        QString::from(
            self.rust()
                .library
                .named(&String::from(name))
                .unwrap_or_default(),
        )
    }

    /// Brings back the original of the preset called `name` and loads it.
    pub(crate) fn restore_preset(mut self: Pin<&mut Self>, name: &QString) {
        let restored = self
            .as_mut()
            .rust_mut()
            .library
            .restore(&String::from(name));
        match restored {
            Ok(preset) => {
                let note = format!("Restored the original \"{}\"", preset.name);
                self.load(preset, note);
            }
            Err(e) => self.tell(&e),
        }
    }

    /// Removes your preset called `name` for good. Its sound goes on playing
    /// if it is the one you hear, without a name.
    pub(crate) fn remove_preset(mut self: Pin<&mut Self>, name: &QString) {
        let removed = self.as_mut().rust_mut().library.remove(&String::from(name));
        match removed {
            Ok(preset) => self.note(format!("Removed \"{}\"", preset.name)),
            Err(e) => self.tell(&e),
        }
    }

    /// Reads a preset file, keeps it as one of yours, and loads it.
    pub(crate) fn import_preset(mut self: Pin<&mut Self>, url: &QUrl) {
        let path = match local_path(url) {
            Ok(path) => path,
            Err(why) => return self.note(why),
        };
        let imported = self
            .as_mut()
            .rust_mut()
            .library
            .import(&path)
            .map(|s| s.preset.clone());
        match imported {
            Ok(preset) => {
                let note = format!(
                    "Imported \"{}\" from {} ({})",
                    preset.name,
                    shown(&path),
                    format_words(&shown(&path))
                );
                self.load(preset, note);
            }
            Err(e) => self.tell(&e),
        }
    }

    /// Writes the sound to a file, in the format the file's name says. The
    /// preset inside is named after the file.
    pub(crate) fn export_preset(self: Pin<&mut Self>, url: &QUrl) {
        let path = match local_path(url) {
            Ok(path) => path,
            Err(why) => return self.note(why),
        };
        let file = shown(&path);
        let name = codec::name_of(&file);
        let preset = Apply::state(self.rust().studio.session())
            .sound
            .to_preset(&name);
        match Library::export(&preset, &path) {
            Ok(()) => self.note(format!(
                "Exported \"{name}\" to {file} ({})",
                format_words(&file)
            )),
            Err(e) => self.tell(&e),
        }
    }

    /// Applies `preset` and, if the sound took it, shows `note`.
    fn load(mut self: Pin<&mut Self>, preset: Preset, note: String) {
        if self.as_mut().run(Command::ApplyPreset(Box::new(preset))) {
            self.note(note);
        }
    }

    /// Shows a library refusal in the status line. Nothing changed.
    fn tell(self: Pin<&mut Self>, e: &LibraryError) {
        self.note(e.to_string());
    }

    /// Shows `note` in the status line until the next change.
    fn note(mut self: Pin<&mut Self>, note: String) {
        self.as_mut().rust_mut().notice = Some(note);
        self.refresh();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skyeq_engine::layout::Layout;

    #[test]
    fn the_header_marks_a_changed_preset() {
        let library = Library::open(PathBuf::from("no-such-folder"));
        let label = |sound: &Sound| preset_label(sound, &library);
        let mut sound = Sound::flat(Layout::Bands31);
        assert_eq!(label(&sound), "No preset");
        sound.preset = Some("Loudness".to_owned());
        assert_eq!(label(&sound), "Loudness");
        sound.modified = true;
        assert_eq!(label(&sound), "Loudness •");
        sound.preset = Some("One I removed".to_owned());
        assert_eq!(label(&sound), "No preset");
    }

    #[test]
    fn formats_are_named_by_the_file() {
        assert_eq!(format_words("Mine.skyeq.toml"), "SkyEQ preset");
        assert_eq!(format_words("ParametricEQ.txt"), "Equalizer APO");
        assert_eq!(format_words("curve.CSV"), "CSV");
    }
}
