#![allow(
    unsafe_code,
    reason = "the window's only door to the APO's shared block (card R-16)"
)]

use core::cell::{Cell, RefCell};
use core::ptr::addr_of_mut;
use core::sync::atomic::{AtomicU32, Ordering, fence};

use skyeq_backend_api::host::Report;
use skyeq_core::params::ParamSnapshot;
use skyeq_ffi::{SKYEQ_SHARED_NAME, SkyeqParams, SkyeqShared, params_of};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE};
use windows_sys::Win32::System::Memory::{
    FILE_MAP_READ, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, OpenFileMappingW,
    UnmapViewOfFile,
};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CLASSES_ROOT, KEY_READ, RegCloseKey, RegOpenKeyExW,
};

/// SkyEQ's APO, as Windows registers it (card R-16).
pub const APO_CLSID: &str = "{9E60E31F-EDD7-4A10-859C-3B87590FA892}";

const NOT_INSTALLED: &str = "SkyEQ's audio effect is not installed: run install-apo.cmd in SkyEQ's folder, then start SkyEQ again";

const NOT_STARTED: &str = "Windows has not started SkyEQ's audio effect: play a sound; if this stays, run install-apo.cmd again and restart Windows";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn installed() -> bool {
    let path = wide(&format!("CLSID\\{APO_CLSID}\\InprocServer32"));
    let mut key: HKEY = core::ptr::null_mut();
    let found =
        unsafe { RegOpenKeyExW(HKEY_CLASSES_ROOT, path.as_ptr(), 0, KEY_READ, &raw mut key) };
    if found == ERROR_SUCCESS {
        unsafe { RegCloseKey(key) };
    }
    found == ERROR_SUCCESS
}

struct View {
    handle: HANDLE,
    block: *mut SkyeqShared,
}

impl View {
    fn open() -> Option<Self> {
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

    fn write(&self, params: &SkyeqParams, on: bool) {
        let sequence = self.word(unsafe { addr_of_mut!((*self.block).sequence) });
        let odd = sequence.load(Ordering::Relaxed) | 1;
        sequence.store(odd, Ordering::Relaxed);
        fence(Ordering::Release);
        unsafe { addr_of_mut!((*self.block).params).write_volatile(*params) };
        self.word(unsafe { addr_of_mut!((*self.block).enabled) })
            .store(u32::from(on), Ordering::Relaxed);
        sequence.store(odd.wrapping_add(1), Ordering::Release);
    }

    fn status(&self) -> (u32, u32) {
        let heard = self
            .word(unsafe { addr_of_mut!((*self.block).heard) })
            .load(Ordering::Relaxed);
        let channels = unsafe { addr_of_mut!((*self.block).channels).read_volatile() };
        (heard, channels)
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

/// SkyEQ's link to its APO. The APO makes the shared block once Windows
/// first plays through it; until then the link keeps the newest sound and
/// hands it over then.
pub struct System {
    view: RefCell<Option<View>>,
    params: Cell<SkyeqParams>,
    on: Cell<bool>,
    heard: Cell<Option<u32>>,
}

/// The view is plain shared memory, written only through atomics and
/// volatile stores; the handle is a kernel object any thread may close.
unsafe impl Send for System {}

impl System {
    /// SkyEQ's link to its APO, System-wide off.
    ///
    /// # Errors
    /// What to do when the APO is not installed.
    pub fn start() -> Result<Self, String> {
        if !installed() {
            return Err(NOT_INSTALLED.to_owned());
        }
        let system = Self {
            view: RefCell::new(None),
            params: Cell::new(SkyeqParams::FLAT),
            on: Cell::new(false),
            heard: Cell::new(None),
        };
        system.push();
        Ok(system)
    }

    fn push(&self) {
        let mut view = self.view.borrow_mut();
        if view.is_none() {
            *view = View::open();
        }
        if let Some(v) = view.as_ref() {
            v.write(&self.params.get(), self.on.get());
        }
    }

    /// Hands `snap`'s sound to every APO.
    pub fn send<const N: usize>(&self, snap: &ParamSnapshot<N>) {
        self.params
            .set(params_of(snap.draft(), snap.protect_numbers()));
        self.push();
    }

    /// On: the APOs process; off: they pass the sound through untouched.
    pub fn set_default(&self, on: bool) {
        self.on.set(on);
        self.push();
    }

    /// Outputs are picked in Windows' Sound settings.
    pub const fn choose(&self, _id: &str) {}

    /// Nothing is reported on Windows yet.
    #[must_use]
    pub const fn reports(&self) -> Vec<Report> {
        Vec::new()
    }

    /// The APOs count no dropouts here; called often, it also reaches an
    /// APO that has just started.
    #[must_use]
    pub fn gaps(&self) -> u32 {
        if self.view.borrow().is_none() {
            self.push();
        }
        0
    }

    /// What Windows does with SkyEQ's effect, in words; empty while no
    /// sound passes through it.
    #[must_use]
    pub fn meter(&self) -> String {
        if self.view.borrow().is_none() {
            self.push();
        }
        let Some((heard, channels)) = self.view.borrow().as_ref().map(View::status) else {
            return NOT_STARTED.to_owned();
        };
        if self
            .heard
            .replace(Some(heard))
            .is_none_or(|before| before == heard)
        {
            return String::new();
        }
        if channels != 2 {
            return format!(
                "This output has {channels} channels: SkyEQ processes stereo outputs only"
            );
        }
        if self.on.get() {
            "SkyEQ is processing Windows' sound".to_owned()
        } else {
            "Sound is playing; System-wide is off".to_owned()
        }
    }

    /// Gives the sound back untouched.
    pub fn stop(self) {
        self.set_default(false);
    }
}
