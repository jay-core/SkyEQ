//! # skyeq-backend-coreaudio — SkyEQ's sound on macOS (card R-13)
//!
//! The same doors as the PipeWire backend on Linux, so the window's code is
//! the same on both (card R-10):
//!
//! - [`system::start`]: the system-wide sound, through a Core Audio process
//!   tap (macOS 14.2 and later): nothing to install, and the apps play as
//!   before the moment SkyEQ stops;
//! - [`play`]: Listen and Measure's sound, to the default output or one
//!   output, at any rate;
//! - [`record`]: the microphone, for Measure;
//! - [`graph_rate`]: the default output's rate, which the chain is rendered
//!   for.
//!
//! The Core Audio calls are in `src/coreaudio.m`, compiled by the command-line
//! tools' clang (D37); `ffi` is the only module with `unsafe`. On other
//! systems this crate is empty.

#[cfg(target_os = "macos")]
mod ffi;
#[cfg(target_os = "macos")]
pub mod system;

#[cfg(target_os = "macos")]
pub use mac::{Playback, Recording, graph_rate, play, record};

/// Listen, Measure and the default output's rate.
#[cfg(target_os = "macos")]
mod mac {
    use skyeq_backend_api::host::{Source, Target};

    use crate::ffi::{self, Stream};
    use crate::system::{default_output, supported};

    /// A running playback stream. Dropping it stops the stream.
    pub struct Playback(Stream);

    impl Playback {
        /// Stops the stream.
        pub fn stop(self) {
            drop(self.0.close());
        }
    }

    /// A running capture stream. Dropping it stops the stream.
    pub struct Recording(Stream);

    impl Recording {
        /// Stops the stream.
        pub fn stop(self) {
            drop(self.0.close());
        }
    }

    /// The rate the default output runs at, if SkyEQ can play at it.
    #[must_use]
    pub fn graph_rate() -> Option<u32> {
        let outputs = ffi::devices(true);
        default_output(&outputs).and_then(|d| supported(d.rate))
    }

    /// Plays `fill`'s interleaved stereo at `rate` Hz to `target`, or to the
    /// default output, following it when it changes. Apple's output unit
    /// converts the rate. `target`'s `only` always holds here: a missing
    /// output is refused, never replaced; its `unity` too, as nothing on
    /// macOS sets a stream's own volume.
    ///
    /// # Errors
    /// Why the stream could not start.
    pub fn play<F>(rate: u32, target: Option<Target>, fill: F) -> Result<Playback, String>
    where
        F: FnMut(&mut [f32]) + Send + 'static,
    {
        let uid = target.map(|t| t.name);
        Stream::unit(false, uid.as_deref(), f64::from(rate), Box::new(fill)).map(Playback)
    }

    /// Records `source` at `rate` Hz as interleaved stereo, handing each
    /// block to `take`. A microphone must run at `rate`; an output's
    /// monitor is not recorded on macOS.
    ///
    /// # Errors
    /// Why the stream could not start.
    pub fn record<F>(rate: u32, source: Source, mut take: F) -> Result<Recording, String>
    where
        F: FnMut(&[f32]) + Send + 'static,
    {
        let uid = match source {
            Source::DefaultInput => None,
            Source::Input(t) => Some(t.name),
            Source::Monitor(_) => {
                return Err("macOS cannot record an output: measure with the microphone".to_owned());
            }
        };
        let fill = move |block: &mut [f32]| take(block);
        Stream::unit(true, uid.as_deref(), f64::from(rate), Box::new(fill)).map(Recording)
    }
}
