//! The one trait every element of the chain implements (cards P1-3, P1-5).

use crate::block::Chunk;
use crate::units::Samples;

/// One processing stage working on `C` channels.
///
/// Contract, the same as [`Processor`](crate::processor::Processor)'s: no
/// allocation, no lock, no system call, no panic, cost fixed per frame.
pub trait Stage<const C: usize> {
    /// Processes one chunk in place.
    fn run(&mut self, chunk: &mut Chunk<C>);

    /// Clears all internal state (filters, delay lines, envelopes).
    fn reset(&mut self);

    /// The delay this stage adds, in frames. Constant for a given sample
    /// rate, so timing never shifts.
    fn latency(&self) -> Samples;
}
