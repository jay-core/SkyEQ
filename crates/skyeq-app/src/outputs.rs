//! A sound for each output (card R-3, choice B).
//!
//! The sound you last had on each output is kept as a SkyEQ preset file in
//! its own folder:
//! - the output's identity in `tuned_on`;
//! - its name in `description`;
//! - the tag `modified` if you changed the sound after applying its preset;
//! - the tag `no-preset` if the sound never came from a preset.
//!
//! Files are written atomically, like presets. A file that cannot be read is
//! reported and left alone. OS-agnostic: the backend says which output
//! plays; this only remembers sounds.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use skyeq_backend_api::DeviceKind;
use skyeq_engine::codec::{PresetCodec, SkyEqToml};
use skyeq_engine::device::DeviceClass;
use skyeq_engine::preset::Preset;

use crate::command::Module;
use crate::library::{LibraryError, read_folder, write_atomic};
use crate::state::Sound;

/// Tag: the sound was changed after its preset was applied.
const MODIFIED: &str = "modified";

/// Tag: the sound never came from a preset.
const NO_PRESET: &str = "no-preset";

/// The sounds remembered for your outputs.
#[derive(Debug)]
pub struct Outputs {
    /// Their folder.
    dir: PathBuf,
    /// The sounds, by output identity.
    sounds: HashMap<String, Sound>,
    /// Files in the folder that were not loaded, each with its reason.
    pub problems: Vec<String>,
}

impl Outputs {
    /// Reads the sounds kept in `dir`. A folder that does not exist yet is
    /// empty; it is made on the first save.
    #[must_use]
    pub fn open(dir: PathBuf) -> Self {
        let mut outputs = Self {
            dir,
            sounds: HashMap::new(),
            problems: Vec::new(),
        };
        let Ok(entries) = fs::read_dir(&outputs.dir) else {
            return outputs;
        };
        for (file, preset) in read_folder(entries) {
            match preset {
                Ok(preset) => match preset.meta.tuned_on.clone() {
                    Some(output) => {
                        let tagged = |tag: &str| preset.meta.tags.iter().any(|t| t == tag);
                        let sound = Sound {
                            curve: preset.curve.clone(),
                            preamp: preset.preamp,
                            preset: (!tagged(NO_PRESET)).then(|| preset.name.clone()),
                            modified: tagged(MODIFIED),
                            macros: Vec::new(),
                            modules: vec![Module::Eq, Module::Protect],
                            sim: preset.sim.clone(),
                        };
                        outputs.sounds.insert(output, sound);
                    }
                    None => outputs
                        .problems
                        .push(format!("{}: no output named in tuned_on", file.display())),
                },
                Err(e) => outputs.problems.push(e.to_string()),
            }
        }
        outputs
    }

    /// The sound you last had on `output`, if it has played before.
    #[must_use]
    pub fn sound(&self, output: &str) -> Option<&Sound> {
        self.sounds.get(output)
    }

    /// Keeps `sound` for `output` (called `label`), in memory and on disk.
    ///
    /// # Errors
    /// [`LibraryError`] if the file cannot be written; the sound is still
    /// kept for this session.
    pub fn keep(&mut self, output: &str, label: &str, sound: &Sound) -> Result<(), LibraryError> {
        self.sounds.insert(output.to_owned(), sound.clone());
        let mut preset = sound.to_preset(sound.preset.as_deref().unwrap_or(label));
        preset.meta.tuned_on = Some(output.to_owned());
        preset.meta.description = Some(label.to_owned());
        if sound.modified {
            preset.meta.tags.push(MODIFIED.to_owned());
        }
        if sound.preset.is_none() {
            preset.meta.tags.push(NO_PRESET.to_owned());
        }
        write_for(&self.dir, output, &preset)
    }
}

/// The file name of `output`'s preset in a folder of one file per output.
pub(crate) fn file_of(output: &str) -> String {
    format!("{:016x}.skyeq.toml", fnv1a(output))
}

/// Writes `preset` as `output`'s file in `dir`, atomically.
pub(crate) fn write_for(dir: &Path, output: &str, preset: &Preset) -> Result<(), LibraryError> {
    let file = file_of(output);
    let text = SkyEqToml
        .encode(preset)
        .map_err(|error| LibraryError::Codec {
            file: file.clone(),
            error,
        })?;
    write_atomic(&dir.join(file), &text)
}

/// The device class SkyEQ uses for a kind of output. Every class has the
/// unknown device's Protect values until it has its own measurement (P1-7).
#[must_use]
pub const fn class_of(kind: DeviceKind) -> DeviceClass {
    match kind {
        DeviceKind::BuiltIn => DeviceClass::LaptopSpeakers,
        DeviceKind::Headphones => DeviceClass::Headphones,
        DeviceKind::Bluetooth | DeviceKind::Usb | DeviceKind::Display | DeviceKind::Other => {
            DeviceClass::Unknown
        }
    }
}

/// FNV-1a: a short, stable file name for an output's identity.
pub(crate) fn fnv1a(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::TestFolder;
    use crate::state::graphic_curve;
    use skyeq_core::units::{Decibels, Unit};
    use skyeq_engine::layout::Layout;

    #[test]
    fn each_output_gets_its_sound_back_after_a_restart() {
        let folder = TestFolder::new("outputs-restart");
        let mut outputs = Outputs::open(folder.0.clone());
        let mut headphones = Sound::flat(Layout::Bands31);
        headphones.curve = graphic_curve(Layout::Bands31, &[4.0, 3.0, 2.0]);
        headphones.preamp = Decibels::try_new(-2.5).unwrap();
        headphones.preset = Some("Bass boost".to_owned());
        headphones.modified = true;
        let speakers = Sound::flat(Layout::Bands31);
        outputs
            .keep("card#[Out] Headphones", "Headphones", &headphones)
            .unwrap();
        outputs
            .keep("card#[Out] Speaker", "Speaker", &speakers)
            .unwrap();

        let again = Outputs::open(folder.0.clone());
        assert!(again.problems.is_empty(), "{:?}", again.problems);
        assert_eq!(again.sound("card#[Out] Headphones"), Some(&headphones));
        assert_eq!(again.sound("card#[Out] Speaker"), Some(&speakers));
        assert_eq!(again.sound("bluez_output.x"), None);
    }

    #[test]
    fn a_bad_file_is_reported_and_left_alone() {
        let (folder, bad) = TestFolder::with_broken("outputs-bad");
        let outputs = Outputs::open(folder.0.clone());
        assert_eq!(outputs.problems.len(), 1);
        assert!(bad.exists());
    }

    #[test]
    fn kinds_map_to_classes() {
        assert_eq!(class_of(DeviceKind::Headphones), DeviceClass::Headphones);
        assert_eq!(class_of(DeviceKind::BuiltIn), DeviceClass::LaptopSpeakers);
        assert_eq!(class_of(DeviceKind::Bluetooth), DeviceClass::Unknown);
    }
}
