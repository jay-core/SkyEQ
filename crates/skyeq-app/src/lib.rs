//! # skyeq-app — commands, session, activity log, view-models (card P1-9)
//!
//! Everything the UI does goes through here, as plain Rust with **no Qt**, so
//! every behaviour can be tested without a window. The Qt binding
//! (`skyeq-qt`, CXX-Qt, card R-1) only displays these models and sends
//! these commands.
//!
//! ```text
//! UI ── Command ──→ Session ──→ new State ──→ engine render ──→ ParamSnapshot ──→ audio
//!          │            └──→ ActivityLog (time, command, before, after) = undo history
//! UI ←── view-models ←── State + Solution + Report (meters) + devices
//! ```
//!
//! | Module | Holds |
//! |---|---|
//! | [`command`] | every user action that changes the sound or the output |
//! | [`state`] | the state commands change, and the view state they do not |
//! | [`log`] | the activity log, which is also undo and redo |
//! | [`session`] | applying commands, undo, redo, replay |
//! | [`view`] | the models the UI displays (docs/07 parts) |
//! | [`tray`] | the menu-bar / tray icon and its panel (card UI-4) |
//! | [`window`] | what the window shows beyond the EQ panel, the log in words (card R-4) |
//! | [`measuring`] | one measurement of an output with a microphone (card R-9) |
//! | [`corrections`] | each output's measured correction, kept on disk (card R-9) |
//!
//! | [`studio`] | the session wired to the engine: command → render → commit |
//!
//! Version 0.2 implements the session, the log and undo, the studio and the
//! EQ panel's model; the other models follow with their parts of the window.
#![forbid(unsafe_code)]
#![cfg_attr(
    test,
    allow(
        clippy::disallowed_methods,
        reason = "tests build their signals with std maths; product code uses libm (card R-10)"
    )
)]

pub mod command;
pub mod corrections;
pub mod instance;
pub mod library;
pub mod listen;
pub mod log;
pub mod measuring;
pub mod outputs;
pub mod session;
pub mod settings;
pub mod state;
pub mod studio;
pub mod tray;
pub mod view;
pub mod window;
