//! # skyeq-cli — the offline tool (concept card P1-1)
//!
//! A deterministic, scriptable harness for every later phase: print a
//! preset's response and accuracy, compare solvers, run a WAV file through
//! the chain. A library in P1 (declarations); the `skyeq` binary arrives in
//! P3.
//!
//! ```text
//! skyeq response  <preset> [--layout 12|31|parametric] [--rate 48000] [--csv]
//! skyeq accuracy  <preset> [--layout 12|31] [--rate 48000] [--solver minimax|ramo2020|naive]
//! skyeq compare   [--rate 48000]            # every solver on the fixed E2 cases
//! skyeq render    <preset> <in.wav> <out.wav> [--device <profile>]
//! ```
#![forbid(unsafe_code)]

use std::path::PathBuf;

use skyeq_core::units::SampleRate;
use skyeq_engine::codec::CodecError;
use skyeq_engine::render::{Realization, RenderError};

/// Which solver to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SolverChoice {
    /// SkyEQ's (default).
    Minimax,
    /// Rämö, Liski and Välimäki (2020).
    Ramo2020,
    /// Slider = band gain.
    Naive,
}

/// How results are printed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OutputFormat {
    /// Aligned columns for reading.
    Table,
    /// Comma-separated, for plotting.
    Csv,
}

/// One command line, parsed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CliCommand {
    /// Prints the achieved response on the fixed grid.
    Response {
        /// Preset file.
        preset: PathBuf,
        /// Layout or parametric.
        how: Realization,
        /// Sample rate.
        rate: SampleRate,
        /// Output format.
        format: OutputFormat,
    },
    /// Prints per-band gains, widths and the worst error.
    Accuracy {
        /// Preset file.
        preset: PathBuf,
        /// Layout.
        how: Realization,
        /// Sample rate.
        rate: SampleRate,
        /// Solver.
        solver: SolverChoice,
    },
    /// Runs every solver on the fixed E2 cases and prints their errors.
    Compare {
        /// Sample rate.
        rate: SampleRate,
    },
    /// Runs a WAV file through the full chain (EQ and Protect).
    Render {
        /// Preset file.
        preset: PathBuf,
        /// Input WAV.
        input: PathBuf,
        /// Output WAV.
        output: PathBuf,
        /// Device profile file; unknown-device defaults if absent.
        device: Option<PathBuf>,
    },
}

/// Why a command failed. The exit code is the variant's number + 1.
#[derive(Clone, Debug, PartialEq)]
pub enum CliError {
    /// Bad command line; the usage text says why.
    Usage(String),
    /// A file could not be read or written.
    Io {
        /// Which file.
        path: PathBuf,
        /// The OS message.
        message: String,
    },
    /// A preset or profile was refused.
    Codec(CodecError),
    /// Rendering failed.
    Render(RenderError),
}

/// Parsing a command line.
pub trait Parse: Sized {
    /// Parses the arguments after the program name.
    ///
    /// # Errors
    /// [`CliError::Usage`] for anything unrecognised.
    fn parse(args: &[String]) -> Result<Self, CliError>;
}

/// Running a command.
pub trait Run {
    /// Runs and prints results to `out`. The same command and files always
    /// print the same bytes.
    ///
    /// # Errors
    /// [`CliError`] for the first failure.
    fn run(&self, out: &mut dyn std::io::Write) -> Result<(), CliError>;
}
