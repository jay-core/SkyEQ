//! # skyeq-backend-apo — SkyEQ's sound on Windows (card R-16)
//!
//! Windows' audio engine runs SkyEQ's APO on every output. The window hands
//! it each new sound through the shared block the APO creates. On other
//! systems this crate is empty.

#[cfg(windows)]
mod shared;

#[cfg(windows)]
pub use shared::{APO_CLSID, System};
