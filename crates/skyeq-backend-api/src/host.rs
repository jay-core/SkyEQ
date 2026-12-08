//! What every stream host and the window share (card R-10).
//!
//! The window plays, records and runs the system-wide sound through one
//! backend per system: PipeWire on Linux, CoreAudio on the Mac. These types
//! are what it hands them and what they report back, so the window's code
//! is the same on every system. They moved here unchanged from the PipeWire
//! crate, which uses them from here.

use crate::DeviceKind;

/// Where a stream plays, or which output or input a capture records, if
/// not the system's default.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// The output's stable name in its audio system: PipeWire's
    /// `node.name`, CoreAudio's device UID.
    pub name: String,
    /// Never play anywhere else: if the output is missing or goes away, the
    /// stream ends instead of moving to the default output. Tests use this,
    /// so a test signal can never reach your speakers.
    pub only: bool,
    /// Plays at exactly its own level: any volume or mute the system sets on
    /// the stream is put back to unity at once, without changing the volume
    /// the system keeps for other apps. Tests and the measurement sweep use
    /// this, so a volume you set for other apps never changes their signal.
    pub unity: bool,
}

/// What a capture stream records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// The system's default input.
    DefaultInput,
    /// The input (a microphone) with this name.
    Input(Target),
    /// What plays on the output with this name: its monitor. Needs no
    /// microphone.
    Monitor(Target),
}

/// Where SkyEQ's sound goes, as the window shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputInfo {
    /// Identity: the output's name, and its route if it has one. The same
    /// headphones on the same jack give the same identity after a reboot.
    pub id: String,
    /// Words for the status line, as `Headphones`.
    pub label: String,
    /// What kind of output it is, as far as the system says.
    pub kind: DeviceKind,
}

/// An output you can pick: a real output, on one of its ports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputChoice {
    /// The same identity as [`OutputInfo::id`] once SkyEQ plays there.
    pub id: String,
    /// The port, as `Speaker`; the output's name when it has no ports.
    pub label: String,
    /// The device, as `Tiger Lake-LP … Audio Controller`; empty if unknown.
    pub device: String,
    /// What kind of output it is, as far as the system says.
    pub kind: DeviceKind,
    /// False when nothing is connected to it, as an HDMI output with no
    /// screen.
    pub usable: bool,
    /// SkyEQ's sound plays here now.
    pub current: bool,
}

/// What the system-wide sound tells the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Report {
    /// Where SkyEQ's sound goes now; `None` while it goes nowhere.
    Output(Option<OutputInfo>),
    /// Whether SkyEQ is the default output now.
    Default(bool),
    /// SkyEQ stopped asking to be the default, for this reason.
    GaveUp(String),
    /// The outputs you can pick, as they are now.
    Outputs(Vec<OutputChoice>),
    /// The output runs at this rate (Hz) now, not the one the chain was
    /// started for: the window starts SkyEQ's output again at this rate.
    /// Only macOS sends it (card R-13); PipeWire converts the rate itself.
    Rate(u32),
}
