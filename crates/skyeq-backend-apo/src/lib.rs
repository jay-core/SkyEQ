//! # skyeq-backend-apo — SkyEQ's sound on Windows (cards R-16, R-17)
//!
//! Windows' audio engine runs SkyEQ's effect on every output. The window
//! hands it each new sound through the shared block the effect creates.
//!
//! | Module | Does | On |
//! |---|---|---|
//! | [`plan`] | decides what changes in an output's settings | every system |
//! | [`steps`] | names each set-up step and its failure | every system |
//! | [`kind`] | tells the kinds of output apart | every system |
//! | `setup` | sets the effect up, and takes it off | Windows |
//! | `system` | follows the outputs and tells the window | Windows |

pub mod kind;
pub mod plan;
pub mod steps;

#[cfg(windows)]
mod devices;
#[cfg(windows)]
mod registry;
#[cfg(windows)]
mod service;
#[cfg(windows)]
pub mod setup;
#[cfg(windows)]
mod shared;
#[cfg(windows)]
pub mod system;
