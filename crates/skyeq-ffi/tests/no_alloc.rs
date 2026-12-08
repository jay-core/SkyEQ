//! `skyeq_process` and `skyeq_set_params` allocate nothing (card R-5, the
//! P1-4 rule). A counting allocator wraps the system one in this test binary
//! only, which holds this one test so nothing else allocates beside it.
#![allow(unsafe_code, reason = "a global allocator, and the C functions")]

use core::ptr;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use skyeq_ffi::exports::{skyeq_create, skyeq_destroy, skyeq_process, skyeq_set_params};
use skyeq_ffi::{SKYEQ_ABI_VERSION, SkyeqBand, SkyeqFormat, SkyeqLayers, SkyeqParams, SkyeqStatus};

/// The system allocator, counting every allocation.
struct Counting;

/// Allocations so far.
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::SeqCst);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

#[test]
fn processing_and_new_settings_allocate_nothing() {
    let format = SkyeqFormat {
        abi_version: SKYEQ_ABI_VERSION,
        sample_rate: 48_000,
        channels: 2,
        max_frames: 1_024,
    };
    let mut made = ptr::null_mut();
    assert_eq!(
        unsafe { skyeq_create(&raw const format, &raw mut made) },
        SkyeqStatus::Ok
    );
    let mut params = SkyeqParams::FLAT;
    params.bands[0] = SkyeqBand {
        kind: 1,
        freq_hz: 1_000.0,
        gain_db: 6.0,
        q: 1.0,
    };
    params.layers = SkyeqLayers {
        bass_corner_hz: 150.0,
        bass_amount_pct: 100.0,
        dynamics_pct: 75.0,
        stereo: 2,
        stereo_pct: 100.0,
    };
    let mut io = vec![0.25_f32; 1_024 * 2];
    let before = ALLOCATIONS.load(Ordering::SeqCst);
    for i in 0..2_000_u32 {
        if i % 100 == 0 {
            params.bands[0].gain_db = f64::from(i % 700) / 100.0;
            assert_eq!(
                unsafe { skyeq_set_params(made, &raw const params) },
                SkyeqStatus::Ok
            );
        }
        let frames = 64 + i % 961;
        assert_eq!(
            unsafe { skyeq_process(made, io.as_mut_ptr(), frames) },
            SkyeqStatus::Ok
        );
    }
    let during = ALLOCATIONS.load(Ordering::SeqCst) - before;
    assert_eq!(unsafe { skyeq_destroy(made) }, SkyeqStatus::Ok);
    assert_eq!(
        during, 0,
        "allocations while processing and sending settings"
    );
}
