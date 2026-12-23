//! The window's side of the block SkyEQ's effect shares (card R-16).
#![allow(
    unsafe_code,
    reason = "the window's only door to the effect's shared block (card R-16)"
)]

use core::ptr::addr_of_mut;
use core::sync::atomic::{AtomicU32, Ordering, fence};

use skyeq_ffi::{EffectState, SKYEQ_SHARED_NAME, SkyeqParams, SkyeqShared};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::Memory::{
    FILE_MAP_READ, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, OpenFileMappingW,
    UnmapViewOfFile,
};

use crate::registry::wide;

/// What the effect says of itself.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Status {
    /// Buffers of sound passed so far.
    pub(crate) heard: u32,
    /// The channels of the output it last started on.
    pub(crate) channels: u32,
    /// The rate of the output it last started on, Hz.
    pub(crate) rate: u32,
    /// How it is.
    pub(crate) state: EffectState,
}

/// The shared block, open.
pub(crate) struct View {
    handle: HANDLE,
    block: *mut SkyeqShared,
}

impl View {
    /// Opens the block; `None` until Windows has started the effect.
    pub(crate) fn open() -> Option<Self> {
        let name = wide(SKYEQ_SHARED_NAME);
        let access = FILE_MAP_READ | FILE_MAP_WRITE;
        let handle = unsafe { OpenFileMappingW(access, 0, name.as_ptr()) };
        if handle.is_null() {
            return None;
        }
        let view = unsafe { MapViewOfFile(handle, access, 0, 0, size_of::<SkyeqShared>()) };
        if view.Value.is_null() {
            unsafe { CloseHandle(handle) };
            return None;
        }
        Some(Self {
            handle,
            block: view.Value.cast(),
        })
    }

    fn word(&self, at: *mut u32) -> &AtomicU32 {
        let _ = self;
        unsafe { AtomicU32::from_ptr(at) }
    }

    /// Hands over the sound and the switch.
    pub(crate) fn write(&self, params: &SkyeqParams, on: bool) {
        let sequence = self.word(unsafe { addr_of_mut!((*self.block).sequence) });
        let odd = sequence.load(Ordering::Relaxed) | 1;
        sequence.store(odd, Ordering::Relaxed);
        fence(Ordering::Release);
        unsafe { addr_of_mut!((*self.block).params).write_volatile(*params) };
        self.word(unsafe { addr_of_mut!((*self.block).enabled) })
            .store(u32::from(on), Ordering::Relaxed);
        sequence.store(odd.wrapping_add(1), Ordering::Release);
    }

    /// Says the window still runs.
    pub(crate) fn beat(&self) {
        self.word(unsafe { addr_of_mut!((*self.block).beat) })
            .fetch_add(1, Ordering::Relaxed);
    }

    /// What the effect says of itself.
    pub(crate) fn status(&self) -> Status {
        let read = |at: *mut u32| self.word(at).load(Ordering::Relaxed);
        unsafe {
            Status {
                heard: read(addr_of_mut!((*self.block).heard)),
                channels: read(addr_of_mut!((*self.block).channels)),
                rate: read(addr_of_mut!((*self.block).rate)),
                state: EffectState::of(read(addr_of_mut!((*self.block).state))),
            }
        }
    }
}

impl Drop for View {
    fn drop(&mut self) {
        unsafe {
            UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                Value: self.block.cast(),
            });
            CloseHandle(self.handle);
        }
    }
}

/// The view is plain shared memory, written only through atomics and
/// volatile stores; the handle is a kernel object any thread may close.
unsafe impl Send for View {}
