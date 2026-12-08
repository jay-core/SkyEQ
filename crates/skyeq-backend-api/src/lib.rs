//! # skyeq-backend-api — the one door to the OS (concept card P1-8)
//!
//! An OS backend moves samples and reports device events; it makes no
//! decisions about sound. Each backend (PipeWire, Core Audio, Windows) is
//! its own crate and arrives in its own phase. This crate itself has no OS
//! code. [`host`] holds what the window hands every stream host and what
//! they report back (card R-10).
//!
//! ## Two host shapes, one core
//!
//! | Shape | Who runs the audio loop | Used by | Talks to SkyEQ through |
//! |---|---|---|---|
//! | **Stream host** | SkyEQ's own process | Linux (L1, PipeWire virtual sink), macOS (M2, HAL loopback, card R-7) | [`host`], [`AudioBackend`] |
//! | **In-process host** | the OS audio process | Windows (W1, APO) | the C ABI in `skyeq-ffi` |
//!
//! Both end in the same [`Processor`], so the same settings give the same
//! samples on every OS.
//!
//! Phase 1 holds declarations only.
#![forbid(unsafe_code)]

pub mod host;

use skyeq_core::processor::Processor;
use skyeq_core::units::{SampleRate, Samples};

/// A backend's stable name for a device (survives reboots where the OS
/// allows).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DeviceId(pub String);

/// What kind of output a device is, as far as the OS says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeviceKind {
    /// Built-in speakers.
    BuiltIn,
    /// Wired headphones.
    Headphones,
    /// Bluetooth.
    Bluetooth,
    /// USB.
    Usb,
    /// HDMI or DisplayPort.
    Display,
    /// Not known.
    Other,
}

/// A stream format SkyEQ can run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamFormat {
    /// Sample rate.
    pub rate: SampleRate,
    /// Channels.
    pub channels: u8,
    /// Largest block the host will deliver.
    pub max_block: Samples,
}

/// One output device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceInfo {
    /// Identity.
    pub id: DeviceId,
    /// Name as the OS shows it.
    pub name: String,
    /// Kind.
    pub kind: DeviceKind,
    /// Formats it accepts.
    pub formats: Vec<StreamFormat>,
    /// True for the system's default output.
    pub is_default: bool,
}

/// Handle to an open stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StreamId(pub u64);

/// Something that happened to a device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeviceEvent {
    /// A device appeared.
    Added(DeviceId),
    /// A device went away. Its stream, if any, is closed by the backend.
    Removed(DeviceId),
    /// The system's default output changed.
    DefaultChanged(DeviceId),
    /// A device's format changed; its stream needs a new processor.
    FormatChanged {
        /// The device.
        id: DeviceId,
        /// The new format.
        format: StreamFormat,
    },
    /// The host missed deadlines (dropouts).
    Overrun {
        /// The stream.
        stream: StreamId,
        /// Missed deadlines since the last event.
        count: u32,
    },
}

/// Why a backend call failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackendError {
    /// No such device.
    NotFound(DeviceId),
    /// The device does not accept this format.
    Unsupported(StreamFormat),
    /// The stream is already closed.
    Closed(StreamId),
    /// The OS refused; its own code and message.
    Os {
        /// OS error code.
        code: i64,
        /// OS message.
        message: String,
    },
}

/// The processor a stream runs: any [`Processor`] that can move to the audio
/// thread.
pub type BoxedProcessor = Box<dyn Processor + Send>;

/// The one door to the OS for stream hosts.
pub trait AudioBackend {
    /// Short name for logs: `"pipewire"`, `"ios"`, `"offline"`.
    fn name(&self) -> &'static str;

    /// The output devices now present.
    ///
    /// # Errors
    /// [`BackendError::Os`] if the OS cannot be asked.
    fn devices(&mut self) -> Result<Vec<DeviceInfo>, BackendError>;

    /// Opens a stream on `device` that runs `processor` on every block.
    ///
    /// # Errors
    /// [`BackendError::NotFound`], [`BackendError::Unsupported`], or
    /// [`BackendError::Os`].
    fn open(
        &mut self,
        device: &DeviceId,
        format: StreamFormat,
        processor: BoxedProcessor,
    ) -> Result<StreamId, BackendError>;

    /// Closes a stream. When this returns, the processor has stopped and been
    /// dropped off the audio thread.
    ///
    /// # Errors
    /// [`BackendError::Closed`] if it was already closed.
    fn close(&mut self, stream: StreamId) -> Result<(), BackendError>;

    /// Moves every pending device event into `out`, oldest first.
    fn drain_events(&mut self, out: &mut Vec<DeviceEvent>);
}

/// A backend with no OS behind it: runs a processor over buffers in memory.
/// Used by tests and by `skyeq-cli` to render files.
/// Its fields (the open streams and their buffers) arrive with its definition.
#[derive(Debug, Default)]
pub struct OfflineBackend;
