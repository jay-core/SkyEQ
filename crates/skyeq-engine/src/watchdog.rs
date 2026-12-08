//! The watchdog (concept card P1-4).
//!
//! Drains the audio thread's fault ring, off the audio thread, and turns each
//! fault into a timestamped event for the activity log. If the ring ever
//! overflowed, that is reported too, with the count.

use std::time::SystemTime;

use skyeq_core::processor::Fault;

/// One fault, as the activity log records it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FaultEvent {
    /// When the watchdog saw it.
    pub at: SystemTime,
    /// What happened.
    pub fault: Fault,
}

/// The watchdog, holding the consumer side `R` of the fault ring
/// (`skyeq_rt::ring::Pop`).
#[derive(Debug)]
pub struct Watchdog<R> {
    /// The fault ring's consumer.
    pub(crate) faults: R,
    /// Ring drops already reported.
    pub(crate) dropped_seen: u32,
}

/// Collecting faults.
pub trait Watch {
    /// Moves every pending fault into `out`, stamped `now`. Returns how many
    /// faults were lost to a full ring since the last call.
    fn drain(&mut self, now: SystemTime, out: &mut Vec<FaultEvent>) -> u32;
}
