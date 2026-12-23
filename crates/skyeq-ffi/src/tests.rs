#![allow(unsafe_code, reason = "tests call the C functions as a host would")]

use core::ptr;

use super::exports::*;
use super::*;

const SAME_BITS: u64 = 0x60d2_99d6_2920_3c0d;

const FORMAT: SkyeqFormat = SkyeqFormat {
    abi_version: SKYEQ_ABI_VERSION,
    sample_rate: 48_000,
    channels: 2,
    max_frames: 512,
};

fn create(format: &SkyeqFormat) -> (*mut SkyeqInstance, SkyeqStatus) {
    let mut out = ptr::dangling_mut::<SkyeqInstance>();
    let status = unsafe { skyeq_create(format, &raw mut out) };
    (out, status)
}

fn instance() -> *mut SkyeqInstance {
    let (made, status) = create(&FORMAT);
    assert_eq!(status, SkyeqStatus::Ok);
    made
}

fn band(kind: u32, freq_hz: f64, gain_db: f64, q: f64) -> SkyeqBand {
    SkyeqBand {
        kind,
        freq_hz,
        gain_db,
        q,
    }
}

fn club() -> SkyeqParams {
    let mut p = SkyeqParams::FLAT;
    p.bands[0] = band(1, 50.0, 8.0, 0.8);
    p.bands[1] = band(1, 400.0, -3.0, 1.0);
    p.bands[2] = band(3, 10_000.0, 3.0, 0.707);
    p.bands[30] = band(4, 25.0, 0.0, 0.707);
    p.preamp_db = -2.0;
    p.layers = SkyeqLayers {
        bass_corner_hz: 120.0,
        bass_amount_pct: 80.0,
        dynamics_pct: 50.0,
        stereo: 1,
        stereo_pct: 130.0,
    };
    p
}

fn noise(seed: u32, len: usize) -> Vec<f32> {
    let mut x = seed;
    (0..len)
        .map(|_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f32::from(u16::try_from(x >> 16).unwrap()) / 65_536.0 - 0.5
        })
        .collect()
}

#[test]
fn the_version_is_the_headers() {
    let header = include_str!("../../../include/skyeq.h");
    assert!(header.contains(&format!(
        "#define SKYEQ_ABI_VERSION {}u\n",
        skyeq_abi_version()
    )));
}

#[test]
fn create_refuses_every_bad_format_and_leaves_null() {
    let mut out = ptr::dangling_mut::<SkyeqInstance>();
    assert_eq!(
        unsafe { skyeq_create(ptr::null(), &raw mut out) },
        SkyeqStatus::NullPointer
    );
    assert!(out.is_null());
    assert_eq!(
        unsafe { skyeq_create(&FORMAT, ptr::null_mut()) },
        SkyeqStatus::NullPointer
    );
    let refused = [
        (
            SkyeqFormat {
                abi_version: SKYEQ_ABI_VERSION + 1,
                ..FORMAT
            },
            SkyeqStatus::AbiMismatch,
        ),
        (
            SkyeqFormat {
                sample_rate: 22_050,
                ..FORMAT
            },
            SkyeqStatus::BadFormat,
        ),
        (
            SkyeqFormat {
                channels: 1,
                ..FORMAT
            },
            SkyeqStatus::BadFormat,
        ),
        (
            SkyeqFormat {
                max_frames: 0,
                ..FORMAT
            },
            SkyeqStatus::BadFormat,
        ),
        (
            SkyeqFormat {
                max_frames: SKYEQ_MAX_FRAMES + 1,
                ..FORMAT
            },
            SkyeqStatus::BadFormat,
        ),
    ];
    for (format, expected) in refused {
        let (made, status) = create(&format);
        assert_eq!(status, expected, "{format:?}");
        assert!(made.is_null());
    }
    for hz in [44_100, 48_000, 88_200, 96_000, 192_000] {
        let (made, status) = create(&SkyeqFormat {
            sample_rate: hz,
            ..FORMAT
        });
        assert_eq!(status, SkyeqStatus::Ok, "{hz} Hz");
        assert_eq!(unsafe { skyeq_destroy(made) }, SkyeqStatus::Ok);
    }
    assert_eq!(unsafe { skyeq_destroy(ptr::null_mut()) }, SkyeqStatus::Ok);
}

#[test]
fn bad_params_are_refused_and_the_sound_stays() {
    let made = instance();
    let good = club();
    assert_eq!(
        unsafe { skyeq_set_params(made, &raw const good) },
        SkyeqStatus::Ok
    );
    let mut bad = Vec::new();
    let mut p = good;
    p.abi_version = 0;
    bad.push((p, SkyeqStatus::AbiMismatch));
    let mut p = good;
    p.bands[3] = band(1, f64::NAN, 1.0, 1.0);
    bad.push((p, SkyeqStatus::BadParams));
    let mut p = good;
    p.bands[3] = band(9, 1_000.0, 1.0, 1.0);
    bad.push((p, SkyeqStatus::BadParams));
    let mut p = good;
    p.bands[3] = band(1, 1_000.0, 99.0, 1.0);
    bad.push((p, SkyeqStatus::BadParams));
    let mut p = good;
    p.bands[3] = band(1, 30_000.0, 3.0, 1.0);
    bad.push((p, SkyeqStatus::BadParams));
    let mut p = good;
    p.transition = 2;
    bad.push((p, SkyeqStatus::BadParams));
    let mut p = good;
    p.floor_hz = 5.0;
    bad.push((p, SkyeqStatus::BadParams));
    let mut p = good;
    p.max_boost_db = 40.0;
    bad.push((p, SkyeqStatus::BadParams));
    let mut p = good;
    p.preamp_db = f64::INFINITY;
    bad.push((p, SkyeqStatus::BadParams));
    let mut p = good;
    p.layers.bass_corner_hz = 10.0;
    bad.push((p, SkyeqStatus::BadParams));
    let mut p = good;
    p.layers.bass_amount_pct = f64::NAN;
    bad.push((p, SkyeqStatus::BadParams));
    let mut p = good;
    p.layers.dynamics_pct = 300.0;
    bad.push((p, SkyeqStatus::BadParams));
    let mut p = good;
    p.layers.stereo = 3;
    bad.push((p, SkyeqStatus::BadParams));
    let mut p = good;
    p.layers.stereo_pct = -1.0;
    bad.push((p, SkyeqStatus::BadParams));
    for (params, expected) in &bad {
        assert_eq!(unsafe { skyeq_set_params(made, params) }, *expected);
    }
    assert_eq!(
        unsafe { skyeq_set_params(made, ptr::null()) },
        SkyeqStatus::NullPointer
    );
    assert_eq!(
        unsafe { skyeq_set_params(ptr::null_mut(), &raw const good) },
        SkyeqStatus::NullPointer
    );
    let generation = unsafe { (*made).control.generation };
    assert_eq!(generation, 1, "only the good parameters were sealed");
    assert_eq!(unsafe { skyeq_destroy(made) }, SkyeqStatus::Ok);
}

#[test]
fn the_abi_plays_the_same_samples_as_live() {
    let made = instance();
    let params = club();
    assert_eq!(
        unsafe { skyeq_set_params(made, &raw const params) },
        SkyeqStatus::Ok
    );

    let rate = SampleRate::Hz48000;
    let first = Snap::seal(&Draft::FLAT, rate, &ProtectSettings::unknown_device(), 0).unwrap();
    let (mut settings, reader) = LatestCell::split(Arc::new(LatestCell::new(first))).unwrap();
    let (meters, _) = LatestCell::split(Arc::new(LatestCell::new(QUIET))).unwrap();
    let (faults, _) = SpscRing::split(Arc::new(SpscRing::<Fault, FAULT_SLOTS>::new(
        Fault::NonFinite,
    )))
    .unwrap();
    let mut reference = Chain::assemble(reader, meters, faults, rate);
    let (draft, protect) = params.to_core().unwrap();
    settings.publish(Snap::seal(&draft, rate, &protect, 1).unwrap());

    let mut changed = false;
    for seed in 0..40 {
        let input = noise(seed, 480 * 2);
        let mut through_abi = input.clone();
        let status = unsafe { skyeq_process(made, through_abi.as_mut_ptr(), 480) };
        assert_eq!(status, SkyeqStatus::Ok);
        let mut direct = input.clone();
        let mut block = Block {
            frames: Frames::Interleaved(&mut direct),
            channels: 2,
            len: Samples(480),
        };
        reference.process(&mut block);
        let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        assert_eq!(bits(&through_abi), bits(&direct), "block {seed}");
        changed |= through_abi != input;
    }
    assert!(changed, "the chain did something");
    assert_eq!(unsafe { skyeq_destroy(made) }, SkyeqStatus::Ok);
}

fn fnv1a(bits: impl Iterator<Item = u32>) -> u64 {
    bits.flat_map(u32::to_le_bytes)
        .fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        })
}

#[test]
fn the_48_khz_path_has_the_same_bits_on_every_system() {
    let made = instance();
    let params = club();
    assert_eq!(
        unsafe { skyeq_set_params(made, &raw const params) },
        SkyeqStatus::Ok
    );
    let mut output = Vec::new();
    for seed in 0..100 {
        let mut io = noise(seed, 480 * 2);
        assert_eq!(
            unsafe { skyeq_process(made, io.as_mut_ptr(), 480) },
            SkyeqStatus::Ok
        );
        output.extend(io.iter().map(|x| x.to_bits()));
    }
    assert_eq!(unsafe { skyeq_destroy(made) }, SkyeqStatus::Ok);
    assert_eq!(
        fnv1a(output.into_iter()),
        SAME_BITS,
        "the same input and settings at 48 kHz give these bits on Linux; \
         a Mac, an iPhone or Windows must give the same (card R-7)"
    );
}

#[test]
fn oversized_blocks_and_nulls_are_refused_untouched() {
    let made = instance();
    let input = noise(7, 513 * 2);
    let mut io = input.clone();
    assert_eq!(
        unsafe { skyeq_process(made, io.as_mut_ptr(), 513) },
        SkyeqStatus::BadFormat
    );
    assert_eq!(io, input);
    assert_eq!(
        unsafe { skyeq_process(made, ptr::null_mut(), 1) },
        SkyeqStatus::NullPointer
    );
    assert_eq!(
        unsafe { skyeq_process(ptr::null_mut(), io.as_mut_ptr(), 1) },
        SkyeqStatus::NullPointer
    );
    assert_eq!(
        unsafe { skyeq_process(made, io.as_mut_ptr(), 0) },
        SkyeqStatus::Ok
    );
    assert_eq!(unsafe { skyeq_destroy(made) }, SkyeqStatus::Ok);
}

#[test]
fn after_a_panic_audio_passes_through_untouched() {
    let unwound = super::exports::guarded(|| std::panic::resume_unwind(Box::new(())));
    assert_eq!(
        unwound,
        SkyeqStatus::Panicked,
        "the unwind stopped at the boundary"
    );
    let made = instance();
    let params = club();
    assert_eq!(
        unsafe { skyeq_set_params(made, &raw const params) },
        SkyeqStatus::Ok
    );
    unsafe { (*made).poisoned.store(true, Ordering::Release) };
    let input = noise(3, 256 * 2);
    let mut io = input.clone();
    assert_eq!(
        unsafe { skyeq_process(made, io.as_mut_ptr(), 256) },
        SkyeqStatus::Panicked
    );
    assert_eq!(io, input);
    let audio = unsafe { &mut (*made).audio };
    let mut again = input.clone();
    audio.process(&mut again);
    audio.restore(&mut again);
    assert_eq!(again, input, "a block is given back as it came in");
    assert_eq!(unsafe { skyeq_destroy(made) }, SkyeqStatus::Ok);
}

#[test]
fn latency_is_protects_look_ahead_and_interpolator() {
    let made = instance();
    let mut frames = 0;
    assert_eq!(
        unsafe { skyeq_latency_frames(made, &raw mut frames) },
        SkyeqStatus::Ok
    );
    assert_eq!(
        frames, 111,
        "the 2 ms look-ahead (96) and the true-peak interpolator (15): 2.3 ms, as on Linux"
    );
    assert_eq!(
        unsafe { skyeq_latency_frames(made, ptr::null_mut()) },
        SkyeqStatus::NullPointer
    );
    assert_eq!(unsafe { skyeq_destroy(made) }, SkyeqStatus::Ok);
}

#[test]
fn params_of_gives_back_what_to_core_read() {
    let mut p = club();
    p.lift_db = 4.0;
    p.bass_db = 6.0;
    p.bass_corner_hz = 225.0;
    let (draft, _) = p.to_core().unwrap();
    let back = params_of(
        &draft,
        [
            p.floor_hz,
            p.max_boost_db,
            p.long_term_dbfs,
            p.long_term_seconds,
        ],
    );
    assert_eq!(back, p);
}

#[test]
fn the_effects_states_read_back() {
    for state in [
        EffectState::Idle,
        EffectState::Ready,
        EffectState::Format,
        EffectState::Failed,
        EffectState::Refused,
    ] {
        assert_eq!(EffectState::of(state as u32), state);
    }
    assert_eq!(EffectState::of(99), EffectState::Failed);
}
