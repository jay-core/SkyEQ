//! The presets you can pick: the built-in ones and yours (card R-2).
//!
//! Yours are SkyEQ TOML files in one folder; the platform shell says which
//! (Linux: `$XDG_CONFIG_HOME/skyeq/presets`). Every write goes to a temporary
//! file that is flushed to disk and then renamed over the target, so a crash
//! leaves the old file or the new one, never half of one. A file in the folder
//! that cannot be read is listed with its reason and skipped; the rest load.
//!
//! Any preset can be overwritten, as often as you like, and each keeps one
//! original to go back to (card R-12): a built-in preset as SkyEQ ships it,
//! one of yours as it was before its first overwrite. Never the versions in
//! between. Your edit of a built-in preset is a file in `built-in/`; the
//! original of one of yours is a copy in `originals/`, under the same file
//! name. Restoring removes the edit, or moves the original back.
//!
//! One of yours can be removed, its original with it (card R-18). A built-in
//! preset cannot.

use core::fmt;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use skyeq_engine::builtin;
use skyeq_engine::codec::{self, CodecError, Csv, EqualizerApo, Format, PresetCodec, SkyEqToml};
use skyeq_engine::preset::{Preset, PresetKind};

/// The extension of your preset files.
const EXTENSION: &str = ".skyeq.toml";

/// The longest preset name, in characters.
const MAX_NAME: usize = 80;

/// Most copies of one name (" 2" … " 999") an import or a file name tries.
const MAX_COPIES: u32 = 999;

/// The folder, in yours, of your edits of built-in presets.
const EDITS: &str = "built-in";

/// The folder, in yours, of the originals of your overwritten presets.
const ORIGINALS: &str = "originals";

/// Why a library action failed.
#[derive(Debug)]
pub enum LibraryError {
    /// The name is empty, too long, or already taken.
    Name(String),
    /// A file could not be read or written.
    Io {
        /// The file.
        file: PathBuf,
        /// What the system said.
        error: std::io::Error,
    },
    /// A file's content was refused.
    Codec {
        /// The file's name.
        file: String,
        /// Why.
        error: CodecError,
    },
}

impl fmt::Display for LibraryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name(why) => f.write_str(why),
            Self::Io { file, error } => write!(f, "{}: {error}", file.display()),
            Self::Codec { file, error } => write!(f, "{file}: {error}"),
        }
    }
}

/// One of your presets and its file.
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    /// The preset.
    pub preset: Preset,
    /// Its file.
    pub file: PathBuf,
    /// The copy of it from before its first overwrite, if it was
    /// overwritten.
    pub original: Option<PathBuf>,
}

/// The presets you can pick.
#[derive(Debug)]
pub struct Library {
    /// Your presets' folder.
    dir: PathBuf,
    /// The built-in presets, in menu order, with your edits in place.
    builtin: Vec<Preset>,
    /// The built-in presets as SkyEQ ships them.
    shipped: Vec<Preset>,
    /// Which built-in presets you edited.
    edited: Vec<bool>,
    /// The sound-system simulations, in card order.
    simulations: Vec<Preset>,
    /// Yours, by name.
    yours: Vec<Saved>,
    /// Files in the folder that were not loaded, each with its reason.
    pub problems: Vec<String>,
}

impl Library {
    /// Reads your presets from `dir`. A folder that does not exist yet is
    /// empty; it is made on the first save.
    #[must_use]
    pub fn open(dir: PathBuf) -> Self {
        let shipped = builtin::presets();
        let mut library = Self {
            dir,
            builtin: shipped.clone(),
            edited: vec![false; shipped.len()],
            shipped,
            simulations: builtin::simulations(),
            yours: Vec::new(),
            problems: Vec::new(),
        };
        for (file, preset) in read_folder(&library.dir, &mut library.problems) {
            match preset {
                Ok(mut preset) => {
                    preset.kind = PresetKind::Yours;
                    let original = library.original_of(&file).filter(|o| o.is_file());
                    library.yours.push(Saved {
                        preset,
                        file,
                        original,
                    });
                }
                Err(e) => library.problems.push(e.to_string()),
            }
        }
        library.read_edits();
        library.sort();
        library
    }

    /// Puts your edits of built-in presets in place of the shipped ones.
    fn read_edits(&mut self) {
        for (file, preset) in read_folder(&self.dir.join(EDITS), &mut self.problems) {
            let at = self
                .shipped
                .iter()
                .position(|p| self.edit_file(&p.name) == file);
            match (preset, at) {
                (Ok(preset), Some(i)) => {
                    self.put_edit(i, &preset);
                }
                (Ok(_), None) => self.problems.push(format!(
                    "{}: not one of the built-in presets",
                    file_name(&file)
                )),
                (Err(e), _) => self.problems.push(e.to_string()),
            }
        }
    }

    /// Puts `preset`'s sound in place of built-in preset `i`, under its own
    /// name and kind, and returns it.
    fn put_edit(&mut self, i: usize, preset: &Preset) -> Option<Preset> {
        let shipped = self.shipped.get(i)?;
        let edit = Preset {
            name: shipped.name.clone(),
            kind: shipped.kind,
            ..preset.clone()
        };
        *self.builtin.get_mut(i)? = edit.clone();
        *self.edited.get_mut(i)? = true;
        Some(edit)
    }

    /// The built-in presets, in menu order.
    #[must_use]
    pub fn builtin(&self) -> &[Preset] {
        &self.builtin
    }

    /// The sound-system simulations, in card order (the Simulate screen).
    #[must_use]
    pub fn simulations(&self) -> &[Preset] {
        &self.simulations
    }

    /// Your presets, by name.
    #[must_use]
    pub fn yours(&self) -> &[Saved] {
        &self.yours
    }

    /// Saves `preset` as one of yours, called `name`. Refuses a name that is
    /// empty, too long, or already used by a built-in preset or one of yours
    /// (nothing is overwritten).
    ///
    /// # Errors
    /// [`LibraryError::Name`] for the name, [`LibraryError::Io`] if the file
    /// cannot be written.
    pub fn save_as(&mut self, preset: &Preset, name: &str) -> Result<&Saved, LibraryError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(LibraryError::Name("Give the preset a name".to_owned()));
        }
        if name.chars().count() > MAX_NAME || name.chars().any(char::is_control) {
            return Err(LibraryError::Name(format!(
                "A name is one line of at most {MAX_NAME} characters"
            )));
        }
        if self.taken(name) {
            return Err(LibraryError::Name(format!(
                "\"{name}\" is already a preset; choose another name"
            )));
        }
        self.store(preset, name)
    }

    /// Reads a preset file chosen by you (SkyEQ TOML, Equalizer APO, AutoEQ
    /// or CSV, by its name) and keeps it as one of yours. A name already
    /// taken gets " 2", " 3" … added.
    ///
    /// # Errors
    /// [`LibraryError::Io`] or [`LibraryError::Codec`]; nothing is kept.
    pub fn import(&mut self, path: &Path) -> Result<&Saved, LibraryError> {
        let shown = file_name(path);
        let preset = read(path, |text| codec::import(&shown, text))?;
        let base = preset.name.chars().take(MAX_NAME).collect::<String>();
        let name = (1..=MAX_COPIES)
            .map(|n| {
                if n == 1 {
                    base.clone()
                } else {
                    format!("{base} {n}")
                }
            })
            .find(|n| !self.taken(n))
            .ok_or_else(|| LibraryError::Name(format!("\"{base}\" is imported too often")))?;
        self.store(&preset, &name)
    }

    /// Writes `preset` to `path` in the format its name says: `.toml` SkyEQ,
    /// `.csv` CSV, anything else Equalizer APO.
    ///
    /// # Errors
    /// [`LibraryError::Codec`] if the format cannot hold the preset,
    /// [`LibraryError::Io`] if the file cannot be written.
    pub fn export(preset: &Preset, path: &Path) -> Result<(), LibraryError> {
        let shown = file_name(path);
        let text = match codec::format_of(&shown) {
            Format::SkyEq => SkyEqToml.encode(preset),
            Format::Csv => Csv.encode(preset),
            Format::EqualizerApo | Format::AutoEqParametric | Format::AutoEqGraphic => {
                EqualizerApo.encode(preset)
            }
        }
        .map_err(|error| LibraryError::Codec { file: shown, error })?;
        write_atomic(path, &text)
    }

    /// True if a built-in preset or one of yours is called `name` (case
    /// ignored).
    fn taken(&self, name: &str) -> bool {
        self.named(name).is_some()
    }

    /// The exact name of the built-in preset or one of yours called `name`
    /// (case and spaces around it ignored), if there is one.
    #[must_use]
    pub fn named(&self, name: &str) -> Option<&str> {
        self.builtin
            .iter()
            .map(|p| p.name.as_str())
            .chain(self.yours.iter().map(|s| s.preset.name.as_str()))
            .find(|other| same_name(other, name))
    }

    /// True if the preset called `name` was overwritten and its original is
    /// kept, so [`Library::restore`] can bring it back.
    #[must_use]
    pub fn edited(&self, name: &str) -> bool {
        let built_in = self
            .builtin
            .iter()
            .zip(&self.edited)
            .any(|(p, e)| *e && same_name(&p.name, name));
        built_in
            || self
                .yours
                .iter()
                .any(|s| s.original.is_some() && same_name(&s.preset.name, name))
    }

    /// Writes `preset`'s sound over the built-in preset or one of yours
    /// called `name`, which keeps its name and kind. The first overwrite
    /// keeps the original; later ones only replace your version.
    ///
    /// # Errors
    /// [`LibraryError::Name`] if there is no such preset,
    /// [`LibraryError::Io`] if a file cannot be read or written (the
    /// preset is then as it was).
    pub fn overwrite(&mut self, preset: &Preset, name: &str) -> Result<Preset, LibraryError> {
        let missing =
            || LibraryError::Name(format!("There is no preset called \"{}\"", name.trim()));
        if let Some(i) = self.builtin.iter().position(|p| same_name(&p.name, name)) {
            let shipped = self.shipped.get(i).ok_or_else(missing)?;
            let edit = Preset {
                name: shipped.name.clone(),
                kind: shipped.kind,
                ..preset.clone()
            };
            write_atomic(&self.edit_file(&shipped.name), &encode(&edit)?)?;
            return self.put_edit(i, &edit).ok_or_else(missing);
        }
        let i = self
            .yours
            .iter()
            .position(|s| same_name(&s.preset.name, name))
            .ok_or_else(missing)?;
        let saved = self.yours.get(i).ok_or_else(missing)?;
        let file = saved.file.clone();
        let mut original = saved.original.clone();
        let edit = Preset {
            name: saved.preset.name.clone(),
            kind: PresetKind::Yours,
            ..preset.clone()
        };
        if original.is_none() {
            let keep = self.original_of(&file).ok_or_else(missing)?;
            let text = fs::read_to_string(&file).map_err(|error| LibraryError::Io {
                file: file.clone(),
                error,
            })?;
            write_atomic(&keep, &text)?;
            original = Some(keep);
        }
        write_atomic(&file, &encode(&edit)?)?;
        if let Some(slot) = self.yours.get_mut(i) {
            slot.preset = edit.clone();
            slot.original = original;
        }
        Ok(edit)
    }

    /// Brings back the original of the preset called `name`: the built-in
    /// one as SkyEQ ships it, or yours as it was before its first
    /// overwrite. The original is not kept after that: it is the preset
    /// again.
    ///
    /// # Errors
    /// [`LibraryError::Name`] if there is no such preset or it has no
    /// original, [`LibraryError::Io`] or [`LibraryError::Codec`] if the
    /// original cannot be read or put back (the preset is then as it was).
    pub fn restore(&mut self, name: &str) -> Result<Preset, LibraryError> {
        let none = || LibraryError::Name(format!("\"{}\" has no original to restore", name.trim()));
        if let Some(i) = self.builtin.iter().position(|p| same_name(&p.name, name)) {
            if !self.edited.get(i).copied().unwrap_or(false) {
                return Err(none());
            }
            let shipped = self.shipped.get(i).cloned().ok_or_else(none)?;
            let edit = self.edit_file(&shipped.name);
            remove_file(&edit)?;
            if let Some(slot) = self.builtin.get_mut(i) {
                *slot = shipped.clone();
            }
            if let Some(edited) = self.edited.get_mut(i) {
                *edited = false;
            }
            return Ok(shipped);
        }
        let i = self
            .yours
            .iter()
            .position(|s| same_name(&s.preset.name, name))
            .ok_or_else(none)?;
        let saved = self.yours.get(i).ok_or_else(none)?;
        let original = saved.original.clone().ok_or_else(none)?;
        let file = saved.file.clone();
        let mut preset = read(&original, |text| SkyEqToml.decode(text))?;
        preset.kind = PresetKind::Yours;
        fs::rename(&original, &file).map_err(|error| LibraryError::Io {
            file: original.clone(),
            error,
        })?;
        if let Some(slot) = self.yours.get_mut(i) {
            slot.preset = preset.clone();
            slot.original = None;
        }
        self.sort();
        Ok(preset)
    }

    /// Removes your preset called `name` and its original for good.
    ///
    /// # Errors
    /// [`LibraryError::Name`] if none of yours is called so (a built-in
    /// preset stays), [`LibraryError::Io`] if a file cannot be removed (the
    /// preset then stays).
    pub fn remove(&mut self, name: &str) -> Result<Preset, LibraryError> {
        let refuse = || {
            LibraryError::Name(format!(
                "\"{}\" is not one of your presets; only those can be removed",
                name.trim()
            ))
        };
        let i = self
            .yours
            .iter()
            .position(|s| same_name(&s.preset.name, name))
            .ok_or_else(refuse)?;
        let slot = self.yours.get_mut(i).ok_or_else(refuse)?;
        if let Some(original) = &slot.original {
            remove_file(original)?;
            slot.original = None;
        }
        remove_file(&slot.file)?;
        Ok(self.yours.remove(i).preset)
    }

    /// The file of your edit of the built-in preset `name`.
    fn edit_file(&self, name: &str) -> PathBuf {
        self.dir
            .join(EDITS)
            .join(format!("{}{EXTENSION}", stem(name)))
    }

    /// Where the original of your preset file `file` is kept.
    fn original_of(&self, file: &Path) -> Option<PathBuf> {
        file.file_name().map(|n| self.dir.join(ORIGINALS).join(n))
    }

    /// Writes `preset` as yours, called `name`, into a file of its own.
    fn store(&mut self, preset: &Preset, name: &str) -> Result<&Saved, LibraryError> {
        let mut preset = preset.clone();
        name.clone_into(&mut preset.name);
        preset.kind = PresetKind::Yours;
        let text = encode(&preset)?;
        let file = self.free_file(name)?;
        write_atomic(&file, &text)?;
        self.yours.push(Saved {
            preset,
            file: file.clone(),
            original: None,
        });
        self.sort();
        self.yours
            .iter()
            .find(|s| s.file == file)
            .ok_or_else(|| LibraryError::Name("the saved preset went missing".to_owned()))
    }

    /// A file in the folder for `name` that does not exist yet.
    fn free_file(&self, name: &str) -> Result<PathBuf, LibraryError> {
        let stem = stem(name);
        (1..=MAX_COPIES)
            .map(|n| {
                let numbered = if n == 1 {
                    format!("{stem}{EXTENSION}")
                } else {
                    format!("{stem} {n}{EXTENSION}")
                };
                self.dir.join(numbered)
            })
            .find(|p| !p.exists() && self.original_of(p).is_none_or(|o| !o.exists()))
            .ok_or_else(|| LibraryError::Name(format!("no free file name for \"{name}\"")))
    }

    /// Keeps yours in name order.
    fn sort(&mut self) {
        self.yours.sort_by_key(|s| s.preset.name.to_lowercase());
    }
}

/// True if `a` and `b` name the same preset: case and spaces around them
/// ignored.
fn same_name(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// The longest file name made from a preset's name, in bytes: every system
/// takes 255, and SkyEQ adds a number and an extension.
const MAX_STEM: usize = 200;

/// Names Windows keeps for devices: it saves no file called so, whatever
/// the extension.
fn is_device(stem: &str) -> bool {
    let name = stem.to_ascii_uppercase();
    let port = name
        .strip_prefix("COM")
        .or_else(|| name.strip_prefix("LPT"));
    ["CON", "PRN", "AUX", "NUL"].contains(&name.as_str())
        || port.is_some_and(|n| n.chars().count() == 1 && n.chars().all(char::is_numeric))
}

/// `name` as a file name every system takes: letters, digits, spaces and
/// `-_()` kept, the rest `_`.
fn stem(name: &str) -> String {
    let mut stem = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_()".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim()
        .to_owned();
    while stem.len() > MAX_STEM {
        stem.pop();
    }
    if is_device(&stem) {
        stem.push('_');
    }
    stem
}

/// Removes `file`; one that is already gone is fine.
fn remove_file(file: &Path) -> Result<(), LibraryError> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(LibraryError::Io {
            file: file.to_owned(),
            error,
        }),
        _ => Ok(()),
    }
}

/// `preset` as a SkyEQ TOML file.
fn encode(preset: &Preset) -> Result<String, LibraryError> {
    SkyEqToml
        .encode(preset)
        .map_err(|error| LibraryError::Codec {
            file: preset.name.clone(),
            error,
        })
}

/// A preset file: ends in `.toml`, not hidden (temporary files are).
pub(crate) fn is_preset_file(path: &Path) -> bool {
    let name = file_name(path);
    !name.starts_with('.')
        && path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("toml"))
}

/// The last part of `path`, as text.
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Reads `path` and decodes it with `decode`.
pub(crate) fn read(
    path: &Path,
    decode: impl FnOnce(&str) -> Result<Preset, CodecError>,
) -> Result<Preset, LibraryError> {
    let text = fs::read_to_string(path).map_err(|error| LibraryError::Io {
        file: path.to_owned(),
        error,
    })?;
    decode(&text).map_err(|error| LibraryError::Codec {
        file: file_name(path),
        error,
    })
}

/// What `dir` holds, in name order. A folder not made yet holds nothing; one
/// that cannot be read is said in `problems`.
pub(crate) fn files_in(dir: &Path, problems: &mut Vec<String>) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = match fs::read_dir(dir) {
        Ok(entries) => entries.filter_map(Result::ok).map(|e| e.path()).collect(),
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                problems.push(format!("{}: {e}", dir.display()));
            }
            Vec::new()
        }
    };
    files.sort();
    files
}

/// Every preset file in `dir`, as [`files_in`] lists them, each read and
/// decoded as SkyEQ TOML.
pub(crate) fn read_folder(
    dir: &Path,
    problems: &mut Vec<String>,
) -> Vec<(PathBuf, Result<Preset, LibraryError>)> {
    files_in(dir, problems)
        .into_iter()
        .filter(|p| is_preset_file(p))
        .map(|file| {
            let preset = read(&file, |text| SkyEqToml.decode(text));
            (file, preset)
        })
        .collect()
}

/// A fresh folder for one test, removed when dropped.
#[cfg(test)]
pub(crate) struct TestFolder(pub(crate) PathBuf);

#[cfg(test)]
impl TestFolder {
    /// An empty folder named after `test`, which must be unique in the crate.
    pub(crate) fn new(test: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("skyeq-app-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Self(dir)
    }

    /// A folder named after `test` holding one file that is not a preset,
    /// and that file.
    pub(crate) fn with_broken(test: &str) -> (Self, PathBuf) {
        let folder = Self::new(test);
        fs::create_dir_all(&folder.0).unwrap();
        let bad = folder.0.join("broken.skyeq.toml");
        fs::write(&bad, "schema_version = 1\n").unwrap();
        (folder, bad)
    }
}

#[cfg(test)]
impl Drop for TestFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Writes `text` to `path` through a flushed temporary file and a rename.
pub(crate) fn write_atomic(path: &Path, text: &str) -> Result<(), LibraryError> {
    let io = |error| LibraryError::Io {
        file: path.to_owned(),
        error,
    };
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(dir).map_err(io)?;
    let temp = dir.join(format!(".{}.tmp", file_name(path)));
    let written = fs::File::create(&temp).and_then(|mut f| {
        f.write_all(text.as_bytes())?;
        f.sync_all()
    });
    let result = written.and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        // Best effort: the temporary file is hidden and ignored anyway.
        let _ = fs::remove_file(&temp);
    }
    result.map_err(io)
}

#[cfg(test)]
mod tests {
    use super::*;
    use skyeq_core::units::{Decibels, Unit};
    use skyeq_engine::preset::Curve;

    fn vocal() -> Preset {
        builtin::presets().into_iter().nth(5).unwrap()
    }

    #[test]
    fn every_system_takes_the_file_names() {
        for (name, file) in [
            ("Late night", "Late night"),
            ("AC/DC: live?", "AC_DC_ live_"),
            ("aux", "aux_"),
            ("Com1", "Com1_"),
            ("LPT9", "LPT9_"),
            ("Company", "Company"),
            ("Auxiliary", "Auxiliary"),
        ] {
            assert_eq!(stem(name), file);
        }
        let long = stem(&"語".repeat(MAX_NAME));
        assert!(long.len() <= MAX_STEM && long.chars().all(|c| c == '語'));
    }

    #[test]
    fn saves_reopens_and_refuses_taken_names() {
        let folder = TestFolder::new("library-save");
        let mut lib = Library::open(folder.0.join("presets"));
        assert!(lib.yours().is_empty() && lib.problems.is_empty());
        let saved = lib.save_as(&vocal(), "  My voice ").unwrap().clone();
        assert_eq!(saved.preset.name, "My voice");
        assert_eq!(saved.preset.kind, PresetKind::Yours);
        assert_eq!(saved.preset.curve, vocal().curve);
        for taken in ["my VOICE", "Flat", "   "] {
            assert!(matches!(
                lib.save_as(&vocal(), taken),
                Err(LibraryError::Name(_))
            ));
        }
        let reopened = Library::open(folder.0.join("presets"));
        assert_eq!(reopened.yours(), &[saved]);
        // No temporary file is left behind.
        let left: Vec<_> = fs::read_dir(folder.0.join("presets")).unwrap().collect();
        assert_eq!(left.len(), 1);
    }

    fn bass() -> Preset {
        builtin::presets().into_iter().nth(1).unwrap()
    }

    fn sound_of(lib: &Library, name: &str) -> Preset {
        lib.builtin()
            .iter()
            .chain(lib.yours().iter().map(|s| &s.preset))
            .find(|p| p.name == name)
            .unwrap()
            .clone()
    }

    #[test]
    fn yours_overwrites_often_and_restores_once_to_its_first_version() {
        let folder = TestFolder::new("library-overwrite");
        let dir = folder.0.join("presets");
        let mut lib = Library::open(dir.clone());
        lib.save_as(&vocal(), "Mine").unwrap();
        assert!(!lib.edited("Mine"));
        let first = lib.overwrite(&bass(), " mine ").unwrap();
        assert_eq!(
            (first.name.as_str(), first.kind),
            ("Mine", PresetKind::Yours)
        );
        assert_eq!(first.curve, bass().curve);
        lib.overwrite(
            &Preset {
                preamp: Decibels::try_new(-2.0).unwrap(),
                ..bass()
            },
            "Mine",
        )
        .unwrap();
        assert!(lib.edited("MINE"));
        let reopened = Library::open(dir.clone());
        assert!(reopened.edited("Mine"));
        assert_eq!(sound_of(&reopened, "Mine").preamp.get(), -2.0);
        let back = lib.restore("Mine").unwrap();
        assert_eq!((back.curve, back.preamp), (vocal().curve, vocal().preamp));
        assert!(!lib.edited("Mine"));
        assert!(matches!(lib.restore("Mine"), Err(LibraryError::Name(_))));
        let reopened = Library::open(dir.clone());
        assert_eq!(sound_of(&reopened, "Mine").curve, vocal().curve);
        assert!(!reopened.edited("Mine") && reopened.problems.is_empty());
        assert_eq!(fs::read_dir(dir.join(ORIGINALS)).unwrap().count(), 0);
        // Overwriting again keeps the restored sound as the original.
        lib.overwrite(&bass(), "Mine").unwrap();
        assert_eq!(lib.restore("Mine").unwrap().curve, vocal().curve);
    }

    #[test]
    fn only_yours_can_be_removed_and_for_good() {
        let folder = TestFolder::new("library-remove");
        let dir = folder.0.join("presets");
        let mut lib = Library::open(dir.clone());
        lib.save_as(&vocal(), "Mine").unwrap();
        lib.save_as(&vocal(), "Other").unwrap();
        lib.overwrite(&bass(), "Mine").unwrap();
        lib.overwrite(&bass(), "Flat").unwrap();
        for not_yours in ["Flat", "Loudness", "Nothing"] {
            assert!(matches!(lib.remove(not_yours), Err(LibraryError::Name(_))));
        }
        assert!(lib.edited("Flat"), "your edit of a built-in one stays");
        assert_eq!(lib.remove(" mine ").unwrap().name, "Mine");
        let names = |lib: &Library| -> Vec<String> {
            lib.yours().iter().map(|s| s.preset.name.clone()).collect()
        };
        assert_eq!(names(&lib), ["Other"]);
        let reopened = Library::open(dir.clone());
        assert_eq!(names(&reopened), ["Other"]);
        assert_eq!(reopened.problems, Vec::<String>::new());
        assert_eq!(fs::read_dir(dir.join(ORIGINALS)).unwrap().count(), 0);
        let again = lib.save_as(&vocal(), "Mine").unwrap();
        assert!(again.original.is_none(), "the name is free again");
    }

    #[test]
    fn a_built_in_preset_overwrites_and_restores_as_shipped() {
        let folder = TestFolder::new("library-builtin");
        let dir = folder.0.join("presets");
        let mut lib = Library::open(dir.clone());
        let flat = sound_of(&lib, "Flat");
        let edit = lib.overwrite(&vocal(), "flat").unwrap();
        assert_eq!((edit.name.as_str(), edit.kind), ("Flat", flat.kind));
        lib.overwrite(&bass(), "Flat").unwrap();
        assert_eq!(sound_of(&lib, "Flat").curve, bass().curve);
        assert!(lib.yours().is_empty() && lib.problems.is_empty());
        let reopened = Library::open(dir.clone());
        assert!(reopened.edited("Flat") && reopened.problems.is_empty());
        assert_eq!(sound_of(&reopened, "Flat").curve, bass().curve);
        assert_eq!(lib.restore("Flat").unwrap(), flat);
        assert!(matches!(lib.restore("Flat"), Err(LibraryError::Name(_))));
        let reopened = Library::open(dir.clone());
        assert_eq!(sound_of(&reopened, "Flat"), flat);
        assert!(!reopened.edited("Flat"));
        // Save as still never overwrites, and only presets that exist can be.
        assert!(matches!(
            lib.save_as(&vocal(), "Flat"),
            Err(LibraryError::Name(_))
        ));
        assert!(matches!(
            lib.overwrite(&vocal(), "Nope"),
            Err(LibraryError::Name(_))
        ));
        assert_eq!(lib.named(" FLAT "), Some("Flat"));
        assert_eq!(lib.named("Nope"), None);
    }

    #[test]
    fn a_bad_file_is_reported_and_the_rest_load() {
        let folder = TestFolder::new("library-bad");
        let mut lib = Library::open(folder.0.clone());
        lib.save_as(&vocal(), "Good").unwrap();
        fs::write(folder.0.join("broken.skyeq.toml"), "name = 1").unwrap();
        let lib = Library::open(folder.0.clone());
        assert_eq!(lib.yours().len(), 1);
        assert_eq!(lib.problems.len(), 1);
        assert!(
            lib.problems
                .first()
                .unwrap()
                .starts_with("broken.skyeq.toml: ")
        );
    }

    #[test]
    fn imports_with_a_free_name_and_exports_by_extension() {
        let folder = TestFolder::new("library-import");
        let mut lib = Library::open(folder.0.join("presets"));
        let apo = folder.0.join("HD 650 ParametricEQ.txt");
        fs::create_dir_all(&folder.0).unwrap();
        fs::write(
            &apo,
            "Preamp: -3 dB\nFilter 1: ON PK Fc 100 Hz Gain 3 dB Q 1\n",
        )
        .unwrap();
        let first = lib.import(&apo).unwrap().preset.name.clone();
        let second = lib.import(&apo).unwrap().preset.name.clone();
        assert_eq!(
            (first.as_str(), second.as_str()),
            ("HD 650 ParametricEQ", "HD 650 ParametricEQ 2")
        );
        let imported = lib.yours().first().unwrap().preset.clone();
        assert_eq!(imported.preamp.get(), -3.0);
        for name in ["out.skyeq.toml", "out.txt"] {
            let path = folder.0.join(name);
            Library::export(&imported, &path).unwrap();
            let back = read(&path, |t| codec::import(name, t)).unwrap();
            assert_eq!(
                (back.curve, back.preamp),
                (imported.curve.clone(), imported.preamp)
            );
        }
        // CSV holds points only: refused, and no file is written.
        let csv = folder.0.join("out.csv");
        assert!(matches!(
            Library::export(&imported, &csv),
            Err(LibraryError::Codec { .. })
        ));
        assert!(!csv.exists());
        let bad = folder.0.join("bad.txt");
        fs::write(&bad, "Channel: L\n").unwrap();
        let err = lib.import(&bad).unwrap_err().to_string();
        assert!(err.starts_with("bad.txt: line 1:"), "{err}");
        assert!(matches!(imported.curve, Curve::Parametric(_)));
    }
}
