//! Single-producer, single-consumer ring for rare events (concept card P1-4).
//!
//! Fixed capacity, no allocation. Used for events the audio thread must report
//! and that must not be overwritten: faults caught by the sanitizer. If the
//! ring is full the newest event is dropped and counted, so the audio thread
//! never waits.
//!
//! Like [`LatestCell`](crate::cell::LatestCell), the ring is shared through any
//! pointer `P` and split into its two sides exactly once.
//!
//! ## Why it is sound
//!
//! `head` is written only by the producer, `tail` only by the consumer. The
//! slots `tail..head` belong to the consumer, the rest to the producer. The
//! producer writes a slot, then publishes it by storing `head` (release); the
//! consumer loads `head` (acquire) before reading. The consumer frees a slot by
//! storing `tail` (release) after reading it; the producer loads `tail`
//! (acquire) before reusing it.
#![allow(
    unsafe_code,
    reason = "a lock-free ring needs UnsafeCell access; each block states its proof"
)]

use core::cell::UnsafeCell;
use core::ops::Deref;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

/// A ring of `N` slots of `T`. `N` must be a power of two; [`Ring::new`]
/// checks it at compile time.
#[derive(Debug)]
pub struct SpscRing<T: Copy, const N: usize> {
    /// The slots.
    pub(crate) slots: [UnsafeCell<T>; N],
    /// Next slot to write (written by the producer, read by the consumer).
    pub(crate) head: AtomicUsize,
    /// Next slot to read (written by the consumer, read by the producer).
    pub(crate) tail: AtomicUsize,
    /// Events dropped because the ring was full.
    pub(crate) dropped: AtomicU32,
    /// Set by the first [`Ring::split`].
    pub(crate) split: AtomicBool,
}

// SAFETY: one producer and one consumer (enforced by `split`); every slot is
// accessed only by its owner as described in the module docs, and ownership
// moves only through release stores / acquire loads of `head` and `tail`.
unsafe impl<T: Copy + Send, const N: usize> Sync for SpscRing<T, N> {}

/// The producing side (the audio thread). At most one exists per ring.
#[derive(Debug)]
pub struct RingWriter<P> {
    /// The shared ring.
    pub(crate) ring: P,
}

/// The consuming side (the engine's watchdog). At most one exists per ring.
#[derive(Debug)]
pub struct RingReader<P> {
    /// The shared ring.
    pub(crate) ring: P,
}

/// Creating a ring and splitting it into its two sides.
pub trait Ring<T: Copy>: Sized {
    /// An empty ring. `fill` initialises the slots and is never read back.
    fn new(fill: T) -> Self;

    /// The one producer and the one consumer, or `None` if already split.
    fn split<P>(shared: P) -> Option<(RingWriter<P>, RingReader<P>)>
    where
        P: Deref<Target = Self> + Clone;
}

/// Adding events (the producer's side).
pub trait Push<T: Copy> {
    /// Adds `value`. Returns `false`, and counts a drop, if the ring is full.
    /// Wait-free.
    fn push(&mut self, value: T) -> bool;
}

/// Taking events (the consumer's side).
pub trait Pop<T: Copy> {
    /// Takes the oldest event, if any.
    fn pop(&mut self) -> Option<T>;

    /// Events dropped since the ring was created.
    fn dropped(&self) -> u32;
}

impl<T: Copy, const N: usize> Ring<T> for SpscRing<T, N> {
    fn new(fill: T) -> Self {
        const { assert!(N.is_power_of_two(), "SpscRing size must be a power of two") };
        Self {
            slots: core::array::from_fn(|_| UnsafeCell::new(fill)),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            dropped: AtomicU32::new(0),
            split: AtomicBool::new(false),
        }
    }

    fn split<P>(shared: P) -> Option<(RingWriter<P>, RingReader<P>)>
    where
        P: Deref<Target = Self> + Clone,
    {
        if shared.split.swap(true, Ordering::AcqRel) {
            return None;
        }
        let writer = RingWriter {
            ring: shared.clone(),
        };
        Some((writer, RingReader { ring: shared }))
    }
}

impl<T: Copy, const N: usize, P: Deref<Target = SpscRing<T, N>>> Push<T> for RingWriter<P> {
    fn push(&mut self, value: T) -> bool {
        let ring = &*self.ring;
        let head = ring.head.load(Ordering::Relaxed);
        let tail = ring.tail.load(Ordering::Acquire);
        let free = head.wrapping_sub(tail) < N;
        if let (true, Some(slot)) = (free, ring.slots.get(head & (N - 1))) {
            // SAFETY: slot `head` is outside `tail..head`, so the consumer
            // does not read it until the release store below publishes it.
            unsafe { *slot.get() = value };
            ring.head.store(head.wrapping_add(1), Ordering::Release);
            true
        } else {
            ring.dropped.fetch_add(1, Ordering::Relaxed);
            false
        }
    }
}

impl<T: Copy, const N: usize, P: Deref<Target = SpscRing<T, N>>> Pop<T> for RingReader<P> {
    fn pop(&mut self) -> Option<T> {
        let ring = &*self.ring;
        let tail = ring.tail.load(Ordering::Relaxed);
        let head = ring.head.load(Ordering::Acquire);
        if tail == head {
            return None;
        }
        // SAFETY: slot `tail` is inside `tail..head`: the producer published it
        // (acquire above) and will not reuse it until the release store below.
        let value = ring.slots.get(tail & (N - 1)).map(|s| unsafe { *s.get() });
        ring.tail.store(tail.wrapping_add(1), Ordering::Release);
        value
    }

    fn dropped(&self) -> u32 {
        self.ring.dropped.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn keeps_order_and_counts_drops_when_full() {
        let ring = SpscRing::<u32, 4>::new(0);
        let (mut tx, mut rx) = SpscRing::split(&ring).unwrap();
        for i in 0..6 {
            let ok = tx.push(i);
            assert_eq!(ok, i < 4);
        }
        assert_eq!(rx.dropped(), 2);
        assert_eq!(
            (0..5).map(|_| rx.pop()).collect::<Vec<_>>(),
            [Some(0), Some(1), Some(2), Some(3), None]
        );
        assert!(
            SpscRing::split(&ring).is_none(),
            "a second producer must be impossible"
        );
    }

    #[test]
    fn every_event_arrives_once_in_order_across_threads() {
        let ring = Arc::new(SpscRing::<u64, 64>::new(0));
        let (mut tx, mut rx) = SpscRing::split(Arc::clone(&ring)).unwrap();
        let n = 200_000_u64;
        let producer = std::thread::spawn(move || {
            let mut i = 0;
            while i < n {
                if tx.push(i) {
                    i += 1;
                }
            }
        });
        let mut expected = 0;
        while expected < n {
            if let Some(v) = rx.pop() {
                assert_eq!(v, expected);
                expected += 1;
            }
        }
        producer.join().unwrap();
        assert_eq!(rx.pop(), None);
    }
}
