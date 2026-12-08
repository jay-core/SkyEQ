//! # skyeq-rt — real-time primitives (concept cards P1-1, P1-4)
//!
//! The only crate whose *definitions* may use `unsafe` on the audio path, so
//! that `skyeq-core` can be `forbid(unsafe_code)`. Every `unsafe` block is
//! allowed module by module and carries a `// SAFETY:` comment.
//!
//! Two parts, both `no_std`, allocation-free and wait-free on the audio side:
//!
//! | Module | Part | Used for |
//! |---|---|---|
//! | [`cell`] | [`LatestCell`](cell::LatestCell) | settings in (UI → audio), meters out (audio → UI) |
//! | [`ring`] | [`SpscRing`](ring::SpscRing) | rare events out of the audio thread (faults) |
//!
//! Denormal protection is not here: changing the CPU's denormal mode from
//! Rust code is undefined behaviour, so `skyeq-core` flushes tiny filter
//! states itself, once per chunk (card P1-4b).
#![cfg_attr(not(test), no_std)]
// Every `unsafe` block must carry a `// SAFETY:` comment (card P1-1).
#![deny(clippy::undocumented_unsafe_blocks)]

pub mod cell;
pub mod ring;
