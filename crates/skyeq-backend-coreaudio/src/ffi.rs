//! The Rust side of `coreaudio.m` (card R-13): its C functions, and safe
//! types over them. All of the crate's `unsafe` is here.
//!
//! A stream owns the closure it hands blocks to. The C side gets a pointer
//! to it and calls it on the audio thread until the stream is closed; the
//! stream is closed before the closure is dropped or given back, so the
//! pointer is never used after that. Every other pointer passed is a buffer
//! or C string that lives for the call.

#![allow(
    unsafe_code,
    reason = "the crate's only door to Core Audio (card R-13)"
)]

use core::ffi::{c_char, c_void};
use std::ffi::{CStr, CString};

/// What a stream hands each block to: interleaved stereo, processed or
/// filled in place, or read.
pub(crate) type Fill = Box<dyn FnMut(&mut [f32]) + Send>;

/// Bytes for a device's UID and name, as `coreaudio.m`'s `TEXT`.
const TEXT: usize = 256;

/// Bytes for a reason a stream could not start.
const WHY: usize = 512;

/// Most devices listed.
const MAX_DEVICES: usize = 64;

/// `skyeq_ca_device`, as `coreaudio.m` lays it out.
#[repr(C)]
#[derive(Clone, Copy)]
struct RawDevice {
    id: u32,
    transport: u32,
    source: u32,
    channels: u32,
    rate: f64,
    uid: [c_char; TEXT],
    name: [c_char; TEXT],
}

/// `skyeq_ca_stream`, only ever behind a pointer.
#[repr(C)]
struct RawStream {
    _private: [u8; 0],
}

/// `skyeq_ca_fill`.
type RawFill = unsafe extern "C" fn(ctx: *mut c_void, stereo: *mut f32, frames: u32);

unsafe extern "C" {
    fn skyeq_ca_devices(output: i32, list: *mut RawDevice, max: i32) -> i32;
    fn skyeq_ca_default(output: i32) -> u32;
    fn skyeq_ca_set_default_output(uid: *const c_char) -> i32;
    fn skyeq_ca_taps() -> i32;
    fn skyeq_ca_others_playing() -> i32;
    fn skyeq_ca_open_system(
        uid: *const c_char,
        fill: RawFill,
        ctx: *mut c_void,
        why: *mut c_char,
        len: i32,
    ) -> *mut RawStream;
    fn skyeq_ca_open_play(
        uid: *const c_char,
        rate: f64,
        fill: RawFill,
        ctx: *mut c_void,
        why: *mut c_char,
        len: i32,
    ) -> *mut RawStream;
    fn skyeq_ca_open_record(
        uid: *const c_char,
        rate: f64,
        fill: RawFill,
        ctx: *mut c_void,
        why: *mut c_char,
        len: i32,
    ) -> *mut RawStream;
    fn skyeq_ca_close(stream: *mut RawStream);
    fn skyeq_ca_overloads(stream: *mut RawStream) -> u32;
    fn skyeq_ca_heard(stream: *mut RawStream) -> u64;
}

/// An output or input.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Device {
    /// Core Audio's id for it while it is connected.
    pub(crate) id: u32,
    /// How it is connected (`kAudioDevicePropertyTransportType`).
    pub(crate) transport: u32,
    /// Its active data source, as the headphone jack; 0 if none.
    pub(crate) source: u32,
    /// Its nominal rate, Hz.
    pub(crate) rate: f64,
    /// Its UID: the same after a reboot.
    pub(crate) uid: String,
    /// Its name, as Sound settings shows it.
    pub(crate) name: String,
}

/// The text in a C buffer.
fn text(raw: &[c_char]) -> String {
    let bytes: Vec<u8> = raw
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c.to_ne_bytes()[0])
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The outputs (`output`) or inputs, SkyEQ's own left out.
pub(crate) fn devices(output: bool) -> Vec<Device> {
    let empty = RawDevice {
        id: 0,
        transport: 0,
        source: 0,
        channels: 0,
        rate: 0.0,
        uid: [0; TEXT],
        name: [0; TEXT],
    };
    let mut raw = vec![empty; MAX_DEVICES];
    let max = i32::try_from(raw.len()).unwrap_or(0);
    let n = unsafe { skyeq_ca_devices(i32::from(output), raw.as_mut_ptr(), max) };
    raw.truncate(usize::try_from(n).unwrap_or(0));
    raw.iter()
        .map(|d| Device {
            id: d.id,
            transport: d.transport,
            source: d.source,
            rate: d.rate,
            uid: text(&d.uid),
            name: text(&d.name),
        })
        .collect()
}

/// The default output (`output`) or input's id, or 0.
pub(crate) fn default_device(output: bool) -> u32 {
    unsafe { skyeq_ca_default(i32::from(output)) }
}

/// Makes the output with this UID the system's default output, as picking
/// it in Sound settings does; true if it is.
pub(crate) fn set_default_output(uid: &str) -> bool {
    let Ok(uid) = CString::new(uid) else {
        return false;
    };
    let done = unsafe { skyeq_ca_set_default_output(uid.as_ptr()) };
    done != 0
}

/// True on macOS 14.2 and later, which have process taps.
pub(crate) fn taps() -> bool {
    let taps = unsafe { skyeq_ca_taps() };
    taps != 0
}

/// True while another app plays sound.
pub(crate) fn others_playing() -> bool {
    let playing = unsafe { skyeq_ca_others_playing() };
    playing != 0
}

/// Hands a block from the audio thread to the stream's closure.
///
/// # Safety
/// `ctx` points to the [`Fill`] of a live [`Stream`], and `stereo` to
/// `frames` frames of interleaved stereo that only this call uses.
unsafe extern "C" fn trampoline(ctx: *mut c_void, stereo: *mut f32, frames: u32) {
    let len = usize::try_from(frames).unwrap_or(0) * 2;
    if ctx.is_null() || stereo.is_null() || len == 0 {
        return;
    }
    let fill = unsafe { &mut *ctx.cast::<Fill>() };
    let block = unsafe { core::slice::from_raw_parts_mut(stereo, len) };
    fill(block);
}

/// A running Core Audio stream and the closure it hands blocks to.
pub(crate) struct Stream {
    /// The C stream; never null.
    raw: *mut RawStream,
    /// The closure the C stream calls; taken back once it is closed.
    fill: Option<Box<Fill>>,
}

impl Stream {
    /// Opens a stream with `open`, which gets the closure's pointer and a
    /// buffer for its reason; gives the closure back if it failed.
    fn open(
        fill: Fill,
        open: impl FnOnce(*mut c_void, *mut c_char, i32) -> *mut RawStream,
    ) -> Result<Self, (String, Fill)> {
        let mut boxed = Box::new(fill);
        let ctx = (&raw mut *boxed).cast::<c_void>();
        let mut why = vec![0 as c_char; WHY];
        let len = i32::try_from(why.len()).unwrap_or(0);
        let raw = open(ctx, why.as_mut_ptr(), len);
        if raw.is_null() {
            let reason = text(&why);
            let reason = if reason.is_empty() {
                "Core Audio refused the stream".to_owned()
            } else {
                reason
            };
            return Err((reason, *boxed));
        }
        Ok(Self {
            raw,
            fill: Some(boxed),
        })
    }

    /// The system-wide stream on the output `uid`: every other app's sound to
    /// it, through `fill`, back to it. The reason and `fill` if it fails.
    pub(crate) fn system(uid: &str, fill: Fill) -> Result<Self, (String, Fill)> {
        let Ok(uid) = CString::new(uid) else {
            return Err(("the output's name is not valid".to_owned(), fill));
        };
        Self::open(fill, |ctx, why, len| unsafe {
            skyeq_ca_open_system(uid.as_ptr(), trampoline, ctx, why, len)
        })
    }

    /// Plays what `fill` writes at `rate` Hz to the output `uid`, or to the
    /// default output.
    pub(crate) fn play(uid: Option<&str>, rate: f64, fill: Fill) -> Result<Self, String> {
        let uid = uid
            .map(CString::new)
            .transpose()
            .map_err(|_| "the output's name is not valid")?;
        let ptr = uid.as_deref().map_or(core::ptr::null(), CStr::as_ptr);
        Self::open(fill, |ctx, why, len| unsafe {
            skyeq_ca_open_play(ptr, rate, trampoline, ctx, why, len)
        })
        .map_err(|(why, _)| why)
    }

    /// Records the input `uid`, or the default input, at `rate` Hz.
    pub(crate) fn record(uid: Option<&str>, rate: f64, fill: Fill) -> Result<Self, String> {
        let uid = uid
            .map(CString::new)
            .transpose()
            .map_err(|_| "the input's name is not valid")?;
        let ptr = uid.as_deref().map_or(core::ptr::null(), CStr::as_ptr);
        Self::open(fill, |ctx, why, len| unsafe {
            skyeq_ca_open_record(ptr, rate, trampoline, ctx, why, len)
        })
        .map_err(|(why, _)| why)
    }

    /// Blocks the output dropped since the stream started.
    pub(crate) fn overloads(&self) -> u32 {
        unsafe { skyeq_ca_overloads(self.raw) }
    }

    /// Blocks with any sound in them since the stream started.
    pub(crate) fn heard(&self) -> u64 {
        unsafe { skyeq_ca_heard(self.raw) }
    }

    /// Stops the stream and gives its closure back.
    pub(crate) fn close(mut self) -> Option<Fill> {
        self.stop();
        self.fill.take().map(|boxed| *boxed)
    }

    /// Stops the C stream: its closure is not called after this.
    fn stop(&mut self) {
        if !self.raw.is_null() {
            unsafe {
                skyeq_ca_close(self.raw);
            }
            self.raw = core::ptr::null_mut();
        }
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The C stream is driven by Core Audio's own threads, whichever thread
/// holds it, and its closure is `Send`.
unsafe impl Send for Stream {}
