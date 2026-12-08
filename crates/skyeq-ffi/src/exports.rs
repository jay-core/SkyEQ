//! The six C functions of `include/skyeq.h`. The only `unsafe` in the
//! crate: each function reads raw pointers from its C caller, and its
//! `# Safety` section says what that caller guarantees.
#![allow(
    unsafe_code,
    reason = "the C boundary (cards P1-1, P1-8): raw pointers from the host, null-checked before use"
)]

use core::panic::AssertUnwindSafe;
use core::sync::atomic::Ordering;
use std::panic::catch_unwind;

use crate::{SKYEQ_ABI_VERSION, SkyeqFormat, SkyeqInstance, SkyeqParams, SkyeqStatus};

/// Runs `body`, turning a panic into [`SkyeqStatus::Panicked`]: nothing
/// unwinds into C.
pub(crate) fn guarded(body: impl FnOnce() -> SkyeqStatus) -> SkyeqStatus {
    catch_unwind(AssertUnwindSafe(body)).unwrap_or(SkyeqStatus::Panicked)
}

/// The ABI version of this library. Never fails.
#[unsafe(no_mangle)]
pub extern "C" fn skyeq_abi_version() -> u32 {
    SKYEQ_ABI_VERSION
}

/// Creates an instance for `*format` and writes it to `*out` (null on any
/// failure). The instance starts flat, with Protect at the unknown-device
/// settings.
///
/// # Safety
/// `format` is null or points to a readable, aligned [`SkyeqFormat`]; `out`
/// is null or points to a writable, aligned pointer. Neither is used after
/// the call returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skyeq_create(
    format: *const SkyeqFormat,
    out: *mut *mut SkyeqInstance,
) -> SkyeqStatus {
    guarded(|| {
        if out.is_null() {
            return SkyeqStatus::NullPointer;
        }
        unsafe { out.write(core::ptr::null_mut()) };
        let Some(format) = (unsafe { format.as_ref() }) else {
            return SkyeqStatus::NullPointer;
        };
        match SkyeqInstance::new(format) {
            Ok(instance) => {
                unsafe { out.write(Box::into_raw(Box::new(instance))) };
                SkyeqStatus::Ok
            }
            Err(status) => status,
        }
    })
}

/// Checks and seals `*params`, then hands them to the audio side. Refused
/// parameters change nothing.
///
/// # Safety
/// `instance` is null or came from [`skyeq_create`] and is not destroyed;
/// `params` is null or points to a readable, aligned [`SkyeqParams`]. At
/// most one thread calls this for an instance at a time; it may run while
/// another thread is in [`skyeq_process`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skyeq_set_params(
    instance: *mut SkyeqInstance,
    params: *const SkyeqParams,
) -> SkyeqStatus {
    guarded(|| {
        let Some(params) = (unsafe { params.as_ref() }) else {
            return SkyeqStatus::NullPointer;
        };
        if instance.is_null() {
            return SkyeqStatus::NullPointer;
        }
        let control = unsafe { &mut (*instance).control };
        control.set(params)
    })
}

/// Processes `frames` interleaved stereo `f32` frames at `samples` in place.
/// A block longer than the format's `max_frames` is refused untouched. After
/// a panic the block is given back as it came in, and every later block
/// passes through untouched with [`SkyeqStatus::Panicked`].
///
/// # Safety
/// `instance` is null or came from [`skyeq_create`] and is not destroyed;
/// `samples` is null or points to `frames × 2` readable and writable,
/// aligned `f32`s that nothing else touches during the call. Only the audio
/// thread calls this for an instance.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skyeq_process(
    instance: *mut SkyeqInstance,
    samples: *mut f32,
    frames: u32,
) -> SkyeqStatus {
    if instance.is_null() || samples.is_null() {
        return SkyeqStatus::NullPointer;
    }
    let poisoned = unsafe { &(*instance).poisoned };
    if poisoned.load(Ordering::Acquire) {
        return SkyeqStatus::Panicked;
    }
    if frames > unsafe { (*instance).max_frames } {
        return SkyeqStatus::BadFormat;
    }
    let Ok(len) = usize::try_from(frames) else {
        return SkyeqStatus::BadFormat;
    };
    let audio = unsafe { &mut (*instance).audio };
    let io = unsafe { core::slice::from_raw_parts_mut(samples, len * 2) };
    let run = catch_unwind(AssertUnwindSafe(|| audio.process(io)));
    if run.is_ok() {
        return SkyeqStatus::Ok;
    }
    audio.restore(io);
    poisoned.store(true, Ordering::Release);
    SkyeqStatus::Panicked
}

/// Writes the chain's added latency in frames (Protect's look-ahead and its
/// true-peak interpolator) to `*out`, for the host to report to its audio
/// engine.
///
/// # Safety
/// `instance` is null or came from [`skyeq_create`] and is not destroyed;
/// `out` is null or points to a writable, aligned `u32`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skyeq_latency_frames(
    instance: *const SkyeqInstance,
    out: *mut u32,
) -> SkyeqStatus {
    if instance.is_null() || out.is_null() {
        return SkyeqStatus::NullPointer;
    }
    let latency = unsafe { (*instance).control.latency.0 };
    unsafe { out.write(latency) };
    SkyeqStatus::Ok
}

/// Destroys an instance. Null is accepted and ignored.
///
/// # Safety
/// `instance` is null or came from [`skyeq_create`], is not destroyed yet,
/// and no other call on it is running or follows.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skyeq_destroy(instance: *mut SkyeqInstance) -> SkyeqStatus {
    if instance.is_null() {
        return SkyeqStatus::Ok;
    }
    guarded(|| {
        drop(unsafe { Box::from_raw(instance) });
        SkyeqStatus::Ok
    })
}
