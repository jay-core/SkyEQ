//! One SkyEQ at a time (card R-17).
//!
//! Two would process the sound twice, or fight over it. The first holds a
//! lock on a file in the settings folder, which the system frees when it
//! ends, however it ends. A second finds it held, leaves a call beside it
//! and ends; the first sees the call and shows its window.

use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};

const LOCK: &str = ".running";
const CALL: &str = ".show-window";

/// What a starting SkyEQ finds.
#[derive(Debug)]
pub enum Claim {
    /// It is the only one: keep the [`Instance`] while it runs.
    Only(Instance),
    /// Another one runs and has been called: end.
    Running,
}

/// The one SkyEQ that runs.
#[derive(Debug)]
pub struct Instance {
    _lock: Option<File>,
    call: PathBuf,
}

impl Instance {
    /// Another SkyEQ was started since the last look: show the window.
    #[must_use]
    pub fn called(&self) -> bool {
        fs::remove_file(&self.call).is_ok()
    }
}

/// Claims `dir`, SkyEQ's settings folder. A folder that cannot be locked
/// never keeps SkyEQ from starting.
#[must_use]
pub fn claim(dir: &Path) -> Claim {
    let call = dir.join(CALL);
    let lock = fs::create_dir_all(dir)
        .and_then(|()| {
            File::options()
                .create(true)
                .truncate(false)
                .write(true)
                .open(dir.join(LOCK))
        })
        .ok();
    if let Some(file) = &lock
        && matches!(file.try_lock(), Err(TryLockError::WouldBlock))
        && fs::write(&call, "").is_ok()
    {
        return Claim::Running;
    }
    let _ = fs::remove_file(&call);
    Claim::Only(Instance { _lock: lock, call })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::TestFolder;

    #[test]
    fn a_second_one_calls_the_first_and_ends() {
        let folder = TestFolder::new("instance");
        let Claim::Only(first) = claim(&folder.0) else {
            panic!("nothing runs yet");
        };
        assert!(!first.called());
        assert!(matches!(claim(&folder.0), Claim::Running));
        assert!(first.called());
        assert!(!first.called(), "one call shows the window once");
        drop(first);
        assert!(matches!(claim(&folder.0), Claim::Only(_)));
    }

    #[test]
    fn a_folder_that_cannot_be_made_does_not_keep_skyeq_from_starting() {
        let folder = TestFolder::new("instance-file");
        fs::write(&folder.0, "a file, not a folder").unwrap();
        let claimed = claim(&folder.0.join("skyeq"));
        fs::remove_file(&folder.0).unwrap();
        assert!(matches!(claimed, Claim::Only(_)));
    }
}
