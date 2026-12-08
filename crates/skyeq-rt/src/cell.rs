//! Latest-value cell: one writer, one reader, never blocks (concept card P1-4).
//!
//! A triple buffer. The writer always has a free slot to write into; the reader
//! always gets the newest complete value. Neither side waits, allocates or
//! fails. Older values are overwritten, never queued: the audio thread needs
//! the current setting, not a backlog.
//!
//! Used twice: settings in (`ParamSnapshot`, UI side → audio) and meters out
//! (`Report`, audio → UI side).
//!
//! The two sides hold the cell through any shared pointer `P` (a plain
//! reference in tests, an `Arc` in the engine), so this crate needs no
//! allocator. [`Latest::split`] hands out the two sides **once**; a second call
//! returns `None`, so there can never be two writers or two readers.
//!
//! ## Why it is sound
//!
//! Each of the three slots is owned by exactly one party at any time: the
//! writer, the reader, or "published" (owned by neither). The `state` byte
//! holds the published slot's index and a "new" flag. Publishing swaps the
//! writer's slot into `state` (release) and takes the old published slot;
//! fetching swaps the reader's slot in (acquire) and takes the published one.
//! A slot therefore changes owner only through one atomic swap, and nobody
//! touches a slot it does not own.
#![allow(
    unsafe_code,
    reason = "a lock-free triple buffer needs UnsafeCell access; each block states its proof"
)]

use core::cell::UnsafeCell;
use core::ops::Deref;
use core::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// Low two bits of `state`: the published slot (0, 1 or 2).
const INDEX: u8 = 0b011;
/// Bit 2 of `state`: the published slot is newer than the reader's.
const NEW: u8 = 0b100;

/// A triple-buffered cell holding values of type `T`.
///
/// `T: Copy` keeps the cell free of destructors on the audio thread.
#[derive(Debug)]
pub struct LatestCell<T: Copy> {
    /// Three slots: one being written, one published, one being read.
    pub(crate) slots: [UnsafeCell<T>; 3],
    /// Which slot is published, and whether it is newer than the last read.
    /// Packed into one byte so a single atomic swap moves a value across.
    pub(crate) state: AtomicU8,
    /// Set by the first [`Latest::split`]; later calls see it and refuse.
    pub(crate) split: AtomicBool,
}

// SAFETY: the cell is shared between exactly one writer and one reader thread
// (enforced by `split`). Each slot is accessed only by its current owner, and
// ownership moves only through an AcqRel swap of `state`, which orders the
// slot's write before the other side's read. `T: Send` lets values cross.
unsafe impl<T: Copy + Send> Sync for LatestCell<T> {}

/// The writing side of a [`LatestCell`]. At most one exists per cell.
#[derive(Debug)]
pub struct Writer<P> {
    /// The shared cell.
    pub(crate) cell: P,
    /// The slot this side owns.
    pub(crate) slot: u8,
}

/// The reading side of a [`LatestCell`]. At most one exists per cell.
#[derive(Debug)]
pub struct Reader<P> {
    /// The shared cell.
    pub(crate) cell: P,
    /// The slot this side owns.
    pub(crate) slot: u8,
}

/// Creating a cell and splitting it into its two sides.
pub trait Latest<T: Copy>: Sized {
    /// A cell whose three slots all hold `initial`. Not yet split.
    fn new(initial: T) -> Self;

    /// The one writer and the one reader, each holding a clone of `shared`.
    ///
    /// Returns `None` if this cell was split before: uniqueness of each side
    /// is checked once here, so `publish` and `latest` never check again.
    fn split<P>(shared: P) -> Option<(Writer<P>, Reader<P>)>
    where
        P: Deref<Target = Self> + Clone;
}

/// Publishing values (the writer's side).
pub trait Publish<T: Copy> {
    /// Makes `value` the newest. Wait-free: one copy and one atomic swap.
    fn publish(&mut self, value: T);
}

/// Taking values (the reader's side).
pub trait Fetch<T: Copy> {
    /// The newest published value, and whether it is new since the last call.
    /// Wait-free: one atomic swap when there is something new, a load otherwise.
    fn latest(&mut self) -> (&T, bool);
}

impl<T: Copy> LatestCell<T> {
    /// Slot `i` (0, 1 or 2; any other value means 2, and never occurs).
    fn slot(&self, i: u8) -> &UnsafeCell<T> {
        match i {
            0 => &self.slots[0],
            1 => &self.slots[1],
            _ => &self.slots[2],
        }
    }
}

impl<T: Copy> Latest<T> for LatestCell<T> {
    fn new(initial: T) -> Self {
        Self {
            slots: [
                UnsafeCell::new(initial),
                UnsafeCell::new(initial),
                UnsafeCell::new(initial),
            ],
            // Writer owns 0, slot 1 is published (not new), reader owns 2.
            state: AtomicU8::new(1),
            split: AtomicBool::new(false),
        }
    }

    fn split<P>(shared: P) -> Option<(Writer<P>, Reader<P>)>
    where
        P: Deref<Target = Self> + Clone,
    {
        if shared.split.swap(true, Ordering::AcqRel) {
            return None;
        }
        let writer = Writer {
            cell: shared.clone(),
            slot: 0,
        };
        Some((
            writer,
            Reader {
                cell: shared,
                slot: 2,
            },
        ))
    }
}

impl<T: Copy, P: Deref<Target = LatestCell<T>>> Publish<T> for Writer<P> {
    fn publish(&mut self, value: T) {
        let cell = &*self.cell;
        // SAFETY: `self.slot` is owned by this writer alone (see module docs):
        // the reader owns a different slot and the published slot is not ours.
        unsafe { *cell.slot(self.slot).get() = value };
        // Release: the write above happens-before the reader's acquire swap.
        let old = cell.state.swap(self.slot | NEW, Ordering::AcqRel);
        self.slot = old & INDEX;
    }
}

impl<T: Copy, P: Deref<Target = LatestCell<T>>> Fetch<T> for Reader<P> {
    fn latest(&mut self) -> (&T, bool) {
        let cell = &*self.cell;
        let fresh = cell.state.load(Ordering::Relaxed) & NEW != 0;
        if fresh {
            // Acquire: sees the writer's complete value in the slot we take.
            let old = cell.state.swap(self.slot, Ordering::AcqRel);
            self.slot = old & INDEX;
        }
        // SAFETY: `self.slot` is owned by this reader alone; the writer never
        // writes a slot it has not received through a swap, and the returned
        // reference borrows `self` mutably, so no swap can happen while it lives.
        let value = unsafe { &*cell.slot(self.slot).get() };
        (value, fresh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn newest_value_wins_and_freshness_is_reported() {
        let cell = LatestCell::new(0_u32);
        let (mut w, mut r) = LatestCell::split(&cell).unwrap();
        assert_eq!(r.latest(), (&0, false));
        w.publish(1);
        w.publish(2);
        w.publish(3);
        assert_eq!(
            r.latest(),
            (&3, true),
            "older values are overwritten, not queued"
        );
        assert_eq!(r.latest(), (&3, false));
    }

    #[test]
    fn splits_only_once() {
        let cell = LatestCell::new(0_u8);
        assert!(LatestCell::split(&cell).is_some());
        assert!(
            LatestCell::split(&cell).is_none(),
            "a second writer must be impossible"
        );
    }

    #[test]
    fn no_torn_or_stale_values_across_threads() {
        // Every value is 16 equal words; a torn read would mix two values.
        let cell = Arc::new(LatestCell::new([0_u64; 16]));
        let (mut w, mut r) = LatestCell::split(Arc::clone(&cell)).unwrap();
        let n = 200_000_u64;
        let writer = std::thread::spawn(move || {
            for i in 1..=n {
                w.publish([i; 16]);
            }
        });
        let mut last = 0;
        loop {
            let (v, _) = r.latest();
            let first = v[0];
            assert!(v.iter().all(|&x| x == first), "torn read: {v:?}");
            assert!(first >= last, "went backwards: {last} → {first}");
            last = first;
            if first == n {
                break;
            }
        }
        writer.join().unwrap();
    }
}
