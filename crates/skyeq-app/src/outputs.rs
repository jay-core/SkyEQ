//! A sound for each output (card R-3, choice B).
//!
//! The sound you last had on each output is kept as a SkyEQ preset file in
//! its own folder:
//! - the output's identity in `tuned_on`;
//! - its name in `description`;
//! - the tag `modified` if you changed the sound after applying its preset;
//! - the tag `no-preset` if the sound never came from a preset.
//!
//! Beside it, `<hash>.output-settings` (TOML, not read as a preset) keeps
//! what you set for the output
//! itself (cards R-14, R-15): its Lift, Max boost and Bass.
//!
//! ```toml
//! schema_version = 1
//! output = "BuiltInSpeakerDevice"
//! lift_db = 6.0
//! max_boost_db = 9.0
//! bass_db = 5.0
//! ```
//!
//! Files are written atomically, like presets. A file that cannot be read is
//! reported and left alone. OS-agnostic: the backend says which output
//! plays; this only remembers sounds.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use skyeq_backend_api::DeviceKind;
use skyeq_core::bass_boost::BASS_MAX;
use skyeq_core::lift::LIFT_MAX;
use skyeq_core::protect::{MAX_BOOST_LIMIT, UNKNOWN_MAX_BOOST};
use skyeq_core::units::{Decibels, Unit};
use skyeq_engine::codec::{PresetCodec, SkyEqToml};
use skyeq_engine::device::{DeviceClass, DeviceProfile};
use skyeq_engine::preset::Preset;

use crate::command::Module;
use crate::library::{LibraryError, read_folder, write_atomic};
use crate::state::Sound;

/// Tag: the sound was changed after its preset was applied.
const MODIFIED: &str = "modified";

/// Tag: the sound never came from a preset.
const NO_PRESET: &str = "no-preset";

/// The end of an output's own settings file.
const SETTINGS_FILE: &str = ".output-settings";

/// The schema of an output's own settings file.
const SETTINGS_SCHEMA: i64 = 1;
const LEGACY_BASS_ON: f64 = 5.0;

/// What you set for one output (card R-14).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutputSettings {
    /// Lift, the Preamp dial's upper half: 0 to +12 dB.
    pub lift: Decibels,
    /// The most boost Protect allows: +6 to +12 dB.
    pub max_boost: Decibels,
    /// Bass, 0 to 10 dB (card R-15).
    pub bass: Decibels,
}

impl Default for OutputSettings {
    fn default() -> Self {
        Self {
            lift: Decibels::ZERO,
            max_boost: UNKNOWN_MAX_BOOST,
            bass: Decibels::ZERO,
        }
    }
}

impl OutputSettings {
    /// These settings, each held to its range.
    #[must_use]
    pub fn held(self) -> Self {
        let hold = |d: Decibels, lo: f64, hi: f64| {
            Decibels::try_new(d.get().clamp(lo, hi)).unwrap_or(Decibels::ZERO)
        };
        Self {
            lift: hold(self.lift, 0.0, LIFT_MAX.get()),
            max_boost: hold(
                self.max_boost,
                UNKNOWN_MAX_BOOST.get(),
                MAX_BOOST_LIMIT.get(),
            ),
            bass: hold(self.bass, 0.0, BASS_MAX.get()),
        }
    }

    /// Puts these settings on `device`.
    pub const fn apply(self, device: &mut DeviceProfile) {
        device.lift = self.lift;
        device.max_boost = self.max_boost;
        device.bass = self.bass;
    }
}

/// The sounds remembered for your outputs.
#[derive(Debug)]
pub struct Outputs {
    /// Their folder.
    dir: PathBuf,
    /// The sounds, by output identity.
    sounds: HashMap<String, Sound>,
    /// What you set for each output, by output identity.
    settings: HashMap<String, OutputSettings>,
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
            settings: HashMap::new(),
            problems: Vec::new(),
        };
        outputs.read_settings();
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

    /// Reads every output's own settings file in the folder.
    fn read_settings(&mut self) {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return;
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.to_string_lossy().ends_with(SETTINGS_FILE))
            .collect();
        files.sort();
        for file in files {
            let read = fs::read_to_string(&file)
                .map_err(|e| e.to_string())
                .and_then(|text| parse_settings(&text));
            match read {
                Ok((output, settings)) => {
                    self.settings.insert(output, settings);
                }
                Err(why) => self.problems.push(format!("{}: {why}", file.display())),
            }
        }
    }

    /// What you set for `output`; the defaults if nothing yet.
    #[must_use]
    pub fn settings(&self, output: &str) -> OutputSettings {
        self.settings.get(output).copied().unwrap_or_default()
    }

    /// Keeps `settings` for `output`, held to their ranges, in memory and on
    /// disk.
    ///
    /// # Errors
    /// [`LibraryError`] if the file cannot be written; the settings are
    /// still kept for this session.
    pub fn set_settings(
        &mut self,
        output: &str,
        settings: OutputSettings,
    ) -> Result<(), LibraryError> {
        let settings = settings.held();
        self.settings.insert(output.to_owned(), settings);
        let name = format!("{:016x}{SETTINGS_FILE}", fnv1a(output));
        let text = format!(
            "# SkyEQ: what you set for one output\nschema_version = {SETTINGS_SCHEMA}\n\
             output = {output:?}\nlift_db = {:?}\nmax_boost_db = {:?}\nbass_db = {:?}\n",
            settings.lift.get(),
            settings.max_boost.get(),
            settings.bass.get(),
        );
        write_atomic(&self.dir.join(name), &text)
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

/// An output's own settings and its identity, from `text`, or why not.
fn parse_settings(text: &str) -> Result<(String, OutputSettings), String> {
    let table = text
        .parse::<toml::Table>()
        .map_err(|e| e.message().to_owned())?;
    let mut settings = OutputSettings::default();
    let mut output = None;
    let mut version = None;
    let decibels = |key: &str, value: &toml::Value, lo: f64, hi: f64| {
        let raw = match value {
            toml::Value::Float(f) => Some(*f),
            toml::Value::Integer(i) => i32::try_from(*i).ok().map(f64::from),
            _ => None,
        };
        raw.filter(|d| (lo..=hi).contains(d))
            .and_then(|d| Decibels::try_new(d).ok())
            .ok_or_else(|| format!("{key} must be from {lo} to {hi} dB"))
    };
    for (key, value) in &table {
        match (key.as_str(), value) {
            ("schema_version", toml::Value::Integer(v)) => version = Some(*v),
            ("output", toml::Value::String(id)) => output = Some(id.clone()),
            ("lift_db", v) => settings.lift = decibels(key, v, 0.0, LIFT_MAX.get())?,
            ("max_boost_db", v) => {
                settings.max_boost =
                    decibels(key, v, UNKNOWN_MAX_BOOST.get(), MAX_BOOST_LIMIT.get())?;
            }
            ("bass_db", v) => settings.bass = decibels(key, v, 0.0, BASS_MAX.get())?,
            ("bass", toml::Value::Boolean(on)) => {
                settings.bass = Decibels::try_new(if *on { LEGACY_BASS_ON } else { 0.0 })
                    .unwrap_or(Decibels::ZERO);
            }
            ("schema_version" | "output" | "bass", _) => {
                return Err(format!("{key} has the wrong kind of value"));
            }
            _ => return Err(format!("{key} is not a setting")),
        }
    }
    match (version, output) {
        (Some(SETTINGS_SCHEMA), Some(output)) => Ok((output, settings)),
        (Some(SETTINGS_SCHEMA), None) => Err("output is missing".to_owned()),
        (Some(v), _) => Err(format!("schema_version {v} is not one this SkyEQ reads")),
        (None, _) => Err("schema_version is missing".to_owned()),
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
    fn each_output_keeps_its_lift_boost_and_bass() {
        let dir = std::env::temp_dir().join(format!("skyeq-out-set-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mut outputs = Outputs::open(dir.clone());
        assert_eq!(outputs.settings("speakers"), OutputSettings::default());
        let mine = OutputSettings {
            lift: Decibels::try_new(6.5).unwrap(),
            max_boost: Decibels::try_new(20.0).unwrap(),
            bass: Decibels::try_new(7.0).unwrap(),
        };
        outputs.set_settings("speakers", mine).unwrap();
        let reopened = Outputs::open(dir.clone());
        let back = reopened.settings("speakers");
        assert_eq!(back.lift.get(), 6.5);
        assert_eq!(back.max_boost.get(), 12.0, "held to Protect's limit");
        assert_eq!(back.bass.get(), 7.0);
        assert_eq!(reopened.settings("headphones"), OutputSettings::default());
        assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
        let mut device = <DeviceProfile as skyeq_engine::device::ClassDefaults>::defaults(
            DeviceClass::LaptopSpeakers,
            "x",
        );
        back.apply(&mut device);
        assert_eq!(
            (device.lift, device.max_boost, device.bass),
            (back.lift, back.max_boost, back.bass)
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_bad_settings_file_is_reported() {
        assert!(parse_settings("schema_version = 1\noutput = \"x\"\nlift_db = 30.0").is_err());
        assert!(parse_settings("schema_version = 1\noutput = \"x\"\nloud = true").is_err());
        assert!(parse_settings("schema_version = 2\noutput = \"x\"").is_err());
        assert!(parse_settings("schema_version = 1").is_err());
        let (id, s) =
            parse_settings("schema_version = 1\noutput = \"x\"\nmax_boost_db = 9").unwrap();
        assert_eq!((id.as_str(), s.max_boost.get()), ("x", 9.0));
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
