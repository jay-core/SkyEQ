//! Each output's measured correction (card R-9).
//!
//! A correction is kept as a SkyEQ preset file in its own folder, one per
//! output: its bells as the curve, the output's identity in `tuned_on`, its
//! name in `description` and the tag `correction`. Files are written
//! atomically; one that cannot be read is reported and left alone, like the
//! outputs' sounds. OS-agnostic.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use skyeq_core::units::Decibels;
use skyeq_engine::preset::{Curve, Meta, Preset, PresetKind, SCHEMA_VERSION};

use crate::library::{LibraryError, read_folder};
use crate::outputs::{file_of, write_for};

/// The tag on every correction file.
const TAG: &str = "correction";

/// The corrections measured for your outputs.
#[derive(Debug)]
pub struct Corrections {
    /// Their folder.
    dir: PathBuf,
    /// The corrections, by output identity.
    curves: HashMap<String, Curve>,
    /// Files in the folder that were not loaded, each with its reason.
    pub problems: Vec<String>,
}

impl Corrections {
    /// Reads the corrections kept in `dir`. A folder that does not exist yet
    /// is empty; it is made on the first save.
    #[must_use]
    pub fn open(dir: PathBuf) -> Self {
        let mut corrections = Self {
            dir,
            curves: HashMap::new(),
            problems: Vec::new(),
        };
        for (file, preset) in read_folder(&corrections.dir, &mut corrections.problems) {
            match preset {
                Ok(Preset {
                    curve,
                    meta:
                        Meta {
                            tuned_on: Some(output),
                            ..
                        },
                    ..
                }) => {
                    corrections.curves.insert(output, curve);
                }
                Ok(_) => corrections
                    .problems
                    .push(format!("{}: no output named in tuned_on", file.display())),
                Err(e) => corrections.problems.push(e.to_string()),
            }
        }
        corrections
    }

    /// The correction measured for `output`, if any.
    #[must_use]
    pub fn get(&self, output: &str) -> Option<&Curve> {
        self.curves.get(output)
    }

    /// Keeps `curve` as the correction of `output` (called `label`), in
    /// memory and on disk.
    ///
    /// # Errors
    /// [`LibraryError`] if the file cannot be written; the correction is
    /// still kept for this session.
    pub fn keep(&mut self, output: &str, label: &str, curve: &Curve) -> Result<(), LibraryError> {
        self.curves.insert(output.to_owned(), curve.clone());
        let preset = Preset {
            schema_version: SCHEMA_VERSION,
            name: format!("{label} correction"),
            kind: PresetKind::Yours,
            curve: curve.clone(),
            preamp: Decibels::ZERO,
            sim: None,
            meta: Meta {
                description: Some(label.to_owned()),
                tags: vec![TAG.to_owned()],
                tuned_on: Some(output.to_owned()),
                ..Meta::default()
            },
        };
        write_for(&self.dir, output, &preset)
    }

    /// Removes the correction of `output`.
    ///
    /// # Errors
    /// [`LibraryError::Io`] if its file exists and cannot be removed; it is
    /// still gone for this session.
    pub fn forget(&mut self, output: &str) -> Result<(), LibraryError> {
        self.curves.remove(output);
        let path = self.dir.join(file_of(output));
        match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(LibraryError::Io { file: path, error }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::TestFolder;
    use skyeq_core::filter::{BandSpec, FilterKind};
    use skyeq_core::units::{Hertz, Q, Unit};

    fn bells() -> Curve {
        Curve::Parametric(vec![BandSpec {
            kind: FilterKind::Bell,
            freq: Hertz::try_new(180.0).unwrap(),
            gain: Decibels::try_new(-5.5).unwrap(),
            q: Q::try_new(2.25).unwrap(),
        }])
    }

    #[test]
    fn a_folder_that_cannot_be_read_is_said() {
        let folder = TestFolder::new("corrections-file");
        assert_eq!(Corrections::open(folder.0.clone()).problems.len(), 0);
        std::fs::write(&folder.0, "a file, not a folder").unwrap();
        let problems = Corrections::open(folder.0.clone()).problems;
        std::fs::remove_file(&folder.0).unwrap();
        assert_eq!(problems.len(), 1);
    }

    #[test]
    fn a_correction_comes_back_after_a_restart_and_goes_when_removed() {
        let folder = TestFolder::new("corrections-restart");
        let mut corrections = Corrections::open(folder.0.clone());
        corrections
            .keep("card#[Out] Speaker", "Speaker", &bells())
            .unwrap();
        let again = Corrections::open(folder.0.clone());
        assert!(again.problems.is_empty(), "{:?}", again.problems);
        assert_eq!(again.get("card#[Out] Speaker"), Some(&bells()));
        assert_eq!(again.get("card#[Out] Headphones"), None);

        corrections.forget("card#[Out] Speaker").unwrap();
        corrections.forget("card#[Out] Speaker").unwrap();
        assert_eq!(corrections.get("card#[Out] Speaker"), None);
        let after = Corrections::open(folder.0.clone());
        assert_eq!(after.get("card#[Out] Speaker"), None);
    }

    #[test]
    fn a_bad_file_is_reported_and_left_alone() {
        let (folder, bad) = TestFolder::with_broken("corrections-bad");
        let corrections = Corrections::open(folder.0.clone());
        assert_eq!(corrections.problems.len(), 1);
        assert!(bad.exists());
    }
}
