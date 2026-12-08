//! The presets you can pick: the built-in ones and yours (card R-2).
//!
//! Yours are SkyEQ TOML files in one folder; the platform shell says which
//! (Linux: `$XDG_CONFIG_HOME/skyeq/presets`). Every write goes to a temporary
//! file that is flushed to disk and then renamed over the target, so a crash
//! leaves the old file or the new one, never half of one. A file in the folder
//! that cannot be read is listed with its reason and skipped; the rest load.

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
}

/// The presets you can pick.
#[derive(Debug)]
pub struct Library {
    /// Your presets' folder.
    dir: PathBuf,
    /// The built-in presets, in menu order.
    builtin: Vec<Preset>,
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
        let mut library = Self {
            dir,
            builtin: builtin::presets(),
            simulations: builtin::simulations(),
            yours: Vec::new(),
            problems: Vec::new(),
        };
        let entries = match fs::read_dir(&library.dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return library,
            Err(e) => {
                library
                    .problems
                    .push(format!("{}: {e}", library.dir.display()));
                return library;
            }
        };
        for (file, preset) in read_folder(entries) {
            match preset {
                Ok(mut preset) => {
                    preset.kind = PresetKind::Yours;
                    library.yours.push(Saved { preset, file });
                }
                Err(e) => library.problems.push(e.to_string()),
            }
        }
        library.sort();
        library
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
        let same = |other: &str| other.trim().eq_ignore_ascii_case(name.trim());
        self.builtin.iter().any(|p| same(&p.name))
            || self.yours.iter().any(|s| same(&s.preset.name))
    }

    /// Writes `preset` as yours, called `name`, into a file of its own.
    fn store(&mut self, preset: &Preset, name: &str) -> Result<&Saved, LibraryError> {
        let mut preset = preset.clone();
        name.clone_into(&mut preset.name);
        preset.kind = PresetKind::Yours;
        let text = SkyEqToml
            .encode(&preset)
            .map_err(|error| LibraryError::Codec {
                file: name.to_owned(),
                error,
            })?;
        let file = self.free_file(name)?;
        write_atomic(&file, &text)?;
        self.yours.push(Saved {
            preset,
            file: file.clone(),
        });
        self.sort();
        self.yours
            .iter()
            .find(|s| s.file == file)
            .ok_or_else(|| LibraryError::Name("the saved preset went missing".to_owned()))
    }

    /// A file in the folder for `name` that does not exist yet.
    fn free_file(&self, name: &str) -> Result<PathBuf, LibraryError> {
        let stem: String = name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || " -_()".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let stem = stem.trim();
        (1..=MAX_COPIES)
            .map(|n| {
                let numbered = if n == 1 {
                    format!("{stem}{EXTENSION}")
                } else {
                    format!("{stem} {n}{EXTENSION}")
                };
                self.dir.join(numbered)
            })
            .find(|p| !p.exists())
            .ok_or_else(|| LibraryError::Name(format!("no free file name for \"{name}\"")))
    }

    /// Keeps yours in name order.
    fn sort(&mut self) {
        self.yours.sort_by_key(|s| s.preset.name.to_lowercase());
    }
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

/// Every preset file listed in `entries`, in name order, each read and
/// decoded as SkyEQ TOML.
pub(crate) fn read_folder(entries: fs::ReadDir) -> Vec<(PathBuf, Result<Preset, LibraryError>)> {
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| is_preset_file(p))
        .collect();
    files.sort();
    files
        .into_iter()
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
    use skyeq_core::units::Unit;
    use skyeq_engine::preset::Curve;

    fn vocal() -> Preset {
        builtin::presets().into_iter().nth(5).unwrap()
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
