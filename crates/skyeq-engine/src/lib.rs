//! # skyeq-engine — layouts, solver, presets (concept cards P1-6, P1-7)
//!
//! Everything that runs **off the audio thread** and decides what the audio
//! thread is told: which bands exist, what gains they need for the curve you
//! asked for, how presets are read and written, and what each device may
//! safely take. `std`, `forbid(unsafe_code)`, no OS code.
//!
//! | Module | Card | Holds |
//! |---|---|---|
//! | [`layout`] | P1-6 | the 12- and 31-band layouts, regions, labels |
//! | [`target`] | P1-6 | the curve you want, at any frequency |
//! | [`solver`] | P1-6 | graphic solvers and their measured accuracy |
//! | [`preset`] | P1-7 | presets stored as curves, simulation layers |
//! | [`device`] | P1-7 | device profiles: floor, boost limit, long-term limit, correction |
//! | [`codec`] | P1-7 | strict readers and writers: SkyEQ TOML, Equalizer APO, AutoEQ, CSV |
//! | [`render`] | P1-6, P1-9 | preset + layout + device → solution and sealed snapshot |
//! | [`watchdog`] | P1-4 | collects faults from the audio thread for the activity log |
//! | [`analyzer`] | R-4 | band levels, loudness, true peak and correlation of what plays |
//! | [`measure`] | R-6 | the exponential sine sweep: impulse response and smoothed response |
//! | [`correct`] | R-8 | a device's correction, fitted as bells from its measurement |
//!
//! Phase 1 holds declarations only.
#![forbid(unsafe_code)]
#![cfg_attr(
    test,
    allow(
        clippy::disallowed_methods,
        reason = "tests build their signals with std maths; product code uses libm (card R-10)"
    )
)]
#![expect(
    dead_code,
    reason = "Phase 1 declares fields only; the P2 definitions read every one, and this line then fails the build until removed"
)]

pub mod analyzer;
pub mod builtin;
pub mod codec;
pub mod correct;
pub mod device;
pub mod layout;
pub mod measure;
mod minimax;
mod num;
pub mod preset;
pub mod render;
pub mod solver;
pub mod target;
pub mod watchdog;
