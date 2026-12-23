//! The steps of SkyEQ's set-up on Windows, and how a failed one reaches the
//! window (card R-17). The set-up runs in a second, elevated SkyEQ, which
//! can only answer with an exit code: it carries the step and Windows' own
//! error number.

/// A step of the set-up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Finding the effect's file beside SkyEQ.
    Find,
    /// Getting the right to change audio settings.
    Permit,
    /// Stopping Windows' audio service.
    Stop,
    /// Copying the effect to Program Files.
    Copy,
    /// Loading the effect once, as Windows will.
    Load,
    /// Writing the effect's registration.
    Register,
    /// Letting Windows load an effect Microsoft has not signed.
    Allow,
    /// Putting the effect on the outputs.
    Attach,
    /// Starting Windows' audio service again.
    Start,
    /// Taking the effect off Windows.
    Remove,
}

/// Every step, in the order of its number.
const STEPS: [Step; 10] = [
    Step::Find,
    Step::Permit,
    Step::Stop,
    Step::Copy,
    Step::Load,
    Step::Register,
    Step::Allow,
    Step::Attach,
    Step::Start,
    Step::Remove,
];

impl Step {
    /// What SkyEQ could not do.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Find => "find SkyEqApo.dll beside SkyEQ (unpack the whole zip first)",
            Self::Permit => "get permission to change Windows' audio settings",
            Self::Stop => "stop the Windows Audio service",
            Self::Copy => "copy its audio effect to Program Files",
            Self::Load => "load its audio effect",
            Self::Register => "register its audio effect in the registry",
            Self::Allow => "write the registry setting that lets Windows load its effect",
            Self::Attach => "write its effect into an output's registry settings",
            Self::Start => "start the Windows Audio service again",
            Self::Remove => "remove its audio effect",
        }
    }
}

/// A step that failed, with Windows' error number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failure {
    /// The step.
    pub step: Step,
    /// Windows' error number.
    pub code: u32,
}

/// Marks an exit code as the set-up's own.
const MARK: u32 = 0x5E00_0000;

/// The exit code that carries `outcome`.
#[must_use]
pub fn to_exit(outcome: Result<(), Failure>) -> u32 {
    let Err(failure) = outcome else {
        return 0;
    };
    let step = STEPS.iter().position(|s| *s == failure.step).unwrap_or(0);
    MARK | (u32::try_from(step).unwrap_or(0) << 16) | (failure.code & 0xffff)
}

/// What an exit code says.
///
/// # Errors
/// The failed step in words, with what `explain` says of Windows' number.
pub fn from_exit(exit: u32, explain: impl Fn(u32) -> String) -> Result<(), String> {
    if exit == 0 {
        return Ok(());
    }
    let step = usize::try_from((exit >> 16) & 0xff)
        .ok()
        .and_then(|at| STEPS.get(at))
        .filter(|_| exit & 0xff00_0000 == MARK);
    Err(match step {
        Some(step) => format!(
            "SkyEQ could not {}. Windows says: {}",
            step.words(),
            explain(exit & 0xffff)
        ),
        None => format!("SkyEQ's set-up ended early (exit code {exit:#010x})"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_failure_survives_the_exit_code() {
        for step in STEPS {
            for code in [0, 2, 5, 1223, 65_535] {
                let exit = to_exit(Err(Failure { step, code }));
                let said = from_exit(exit, |n| format!("error {n}")).unwrap_err();
                assert_eq!(
                    said,
                    format!(
                        "SkyEQ could not {}. Windows says: error {code}",
                        step.words()
                    )
                );
            }
        }
        assert_eq!(to_exit(Ok(())), 0);
        assert_eq!(from_exit(0, |_| String::new()), Ok(()));
    }

    #[test]
    fn a_crash_is_not_taken_for_a_step() {
        for exit in [1, 0xC000_0005, 0x5EFF_0005] {
            let said = from_exit(exit, |_| String::new()).unwrap_err();
            assert!(said.contains("ended early"), "{said}");
        }
    }
}
