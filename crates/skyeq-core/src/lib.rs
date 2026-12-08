//! # skyeq-core — the DSP (concept cards P1-2 … P1-5)
//!
//! `no_std` with **no allocator**: nothing in this crate can allocate, so the
//! audio thread cannot allocate. `forbid(unsafe_code)`: the few lines that need
//! `unsafe` live in `skyeq-rt`. Panics and unchecked indexing are build errors
//! (workspace lints).
//!
//! | Module | Card | Holds |
//! |---|---|---|
//! | [`units`] | P1-2 | Hz, dB, dBFS, linear gain, Q, seconds, samples, percent, sample rate |
//! | [`filter`] | P1-3 | filter kinds, band specs, coefficients, matched / bilinear design |
//! | [`section`] | P1-3 | one filter section: SVF (default) and TDF2 (test reference) |
//! | [`smooth`] | P1-4 | the per-sample 20 ms glide |
//! | [`equalizer`] | P1-3 | cascade of N sections × C channels; 12 and 31 bands share one code |
//! | [`block`] | P1-4 | the host's buffer and the internal 64-bit chunk |
//! | [`stage`] | P1-3, P1-5 | the one trait every chain element implements |
//! | [`params`] | P1-4, P1-5 | the parameter snapshot sent to the audio thread |
//! | [`fade`] | P1-4 | the 50 ms crossfade for preset, layout and bypass changes |
//! | [`layers`] | R-6 | the simulation layers: virtual bass, dynamics, width, crossfeed |
//! | [`protect`] | P1-5 | the always-on output stage |
//! | [`chain`] | P1-5 | EQ (two halves, for crossfades) → Protect; cannot be built without Protect |
//! | [`processor`] | P1-4 | the real-time contract, the report and the fault codes |
//!
//! ## Signal path
//!
//! ```text
//! host block (f32) → 64-bit chunk → EQ half A ─┐
//!                                  EQ half B ─┴→ crossfade → Protect → sanitizer → host block
//! ```
//!
//! P2: every module is defined and tested.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
#![cfg_attr(
    test,
    allow(
        clippy::disallowed_methods,
        reason = "tests build their signals with std maths; product code uses libm (card R-10)"
    )
)]

pub mod bass_boost;
pub mod block;
pub mod chain;
pub mod equalizer;
pub mod fade;
pub mod filter;
pub mod layers;
pub mod lift;
pub mod params;
pub mod processor;
pub mod protect;
pub mod section;
pub mod smooth;
pub mod stage;
pub mod units;
