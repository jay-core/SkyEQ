//! # skyeq-ffi — the C ABI for in-process hosts (cards P1-8, R-5)
//!
//! For hosts that run **inside another process's audio**: the Windows APO
//! (W1, inside `audiodg`) and the iOS Media Device Extension (I1). They call
//! six plain C functions, declared in `include/skyeq.h` and exported by
//! [`exports`]. On macOS the app runs the chain itself behind a loopback
//! driver (card R-7), as on Linux; the ABI is built for Apple too.
//!
//! ## Boundary rules
//!
//! - Every function returns a [`SkyeqStatus`] code (or a plain value) and
//!   **never unwinds** into C: each body runs inside `catch_unwind` and turns
//!   a panic into [`SkyeqStatus::Panicked`]. After a panic in
//!   `skyeq_process` the block is given back as it came in, and the instance
//!   passes audio through untouched until it is destroyed. (The release
//!   profile keeps `panic = "unwind"` for exactly this reason.)
//! - Every pointer is null-checked; every number goes through the unit types
//!   of `skyeq-core`, so a bad value is refused with
//!   [`SkyeqStatus::BadParams`] and the sound playing stays.
//! - Every struct starts with `abi_version`; a mismatch is refused with
//!   [`SkyeqStatus::AbiMismatch`].
//! - `unsafe` lives in [`exports`] only. Each function states what its C
//!   caller guarantees in its `# Safety` section, which is the whole safety
//!   argument for the raw pointers it reads (D32: no `//` comments).
//!
//! ## Threads
//!
//! | Function | Called from |
//! |---|---|
//! | `skyeq_abi_version` | anywhere |
//! | `skyeq_create`, `skyeq_destroy` | the host's setup thread, never during `skyeq_process` |
//! | `skyeq_set_params` | one control thread; wait-free with respect to the audio thread |
//! | `skyeq_latency_frames` | the setup or control thread |
//! | `skyeq_process` | the audio thread only; real-time safe |
//!
//! The instance holds the same `Live` processor that stream hosts run, so the
//! sound is identical on every OS. `skyeq_set_params` and `skyeq_process`
//! touch separate halves of the instance, joined only by the same wait-free
//! latest-value cell the Linux host uses (`skyeq-rt`).

use core::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use skyeq_core::bass_boost::BassShelf;
use skyeq_core::block::{Block, Frames};
use skyeq_core::filter::{BandSpec, FilterKind};
use skyeq_core::layers::{LayerDraft, StereoImage, VirtualBass};
use skyeq_core::params::{Draft, ParamSnapshot, Seal, Transition};
use skyeq_core::processor::{Assemble, Fault, Live, Processor, Report};
use skyeq_core::protect::{Configure, ProtectSettings};
use skyeq_core::units::{
    Dbfs, Decibels, Hertz, Percent, Q, Rate, SampleRate, Samples, Seconds, Unit, UnitError,
};
use skyeq_rt::cell::{Latest, LatestCell, Publish, Reader, Writer};
use skyeq_rt::ring::{Ring, RingWriter, SpscRing};

pub mod exports;

/// The ABI version. Raised on any change to a struct or function once it is
/// released; version 1 is not released yet.
pub const SKYEQ_ABI_VERSION: u32 = 3;

/// Bands in [`SkyeqParams`]: the largest chain SkyEQ runs.
pub const SKYEQ_MAX_BANDS: usize = 31;

/// Channels an instance processes (version 1: stereo).
pub const SKYEQ_CHANNELS: u32 = 2;

/// The largest `max_frames` `skyeq_create` accepts: 341 ms at 48 kHz, far
/// above any audio engine's block.
pub const SKYEQ_MAX_FRAMES: u32 = 16_384;

const _: () = assert!(SKYEQ_MAX_BANDS == skyeq_core::equalizer::MAX_BANDS);

/// Channels, as the chain's type takes them.
const CHANNELS: usize = 2;

/// Faults held for a reader that version 1 does not have yet.
const FAULT_SLOTS: usize = 16;

/// What the audio side receives.
type Snap = ParamSnapshot<SKYEQ_MAX_BANDS>;

/// The settings cell.
type Settings = Arc<LatestCell<Snap>>;

/// The meters cell.
type Meters = Arc<LatestCell<Report<CHANNELS>>>;

/// The fault ring.
type Faults = Arc<SpscRing<Fault, FAULT_SLOTS>>;

/// The chain on the audio side.
type Chain = Live<Reader<Settings>, Writer<Meters>, RingWriter<Faults>, SKYEQ_MAX_BANDS, CHANNELS>;

/// Result of every call that can fail.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SkyeqStatus {
    /// Done.
    Ok = 0,
    /// A required pointer was null.
    NullPointer = -1,
    /// The struct's `abi_version` is not [`SKYEQ_ABI_VERSION`].
    AbiMismatch = -2,
    /// Unsupported sample rate, channel count or block size.
    BadFormat = -3,
    /// A parameter is out of range; nothing was changed.
    BadParams = -4,
    /// A panic was caught; the instance passes audio through until destroyed.
    Panicked = -5,
}

/// The stream format, given once to `skyeq_create`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkyeqFormat {
    /// Must be [`SKYEQ_ABI_VERSION`].
    pub abi_version: u32,
    /// Hz; one of the supported rates (44 100 … 384 000).
    pub sample_rate: u32,
    /// Channels; [`SKYEQ_CHANNELS`] in version 1.
    pub channels: u32,
    /// Largest block `skyeq_process` will be given, 1 … [`SKYEQ_MAX_FRAMES`].
    pub max_frames: u32,
}

/// One band. `kind` 0 means unused.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyeqBand {
    /// 0 unused, 1 bell, 2 low shelf, 3 high shelf, 4 high-pass, 5 low-pass,
    /// 6 notch.
    pub kind: u32,
    /// Centre or corner, Hz.
    pub freq_hz: f64,
    /// Gain, dB.
    pub gain_db: f64,
    /// Q.
    pub q: f64,
}

impl SkyeqBand {
    /// An unused band.
    pub const UNUSED: Self = Self {
        kind: 0,
        freq_hz: 1_000.0,
        gain_db: 0.0,
        q: 1.0,
    };
}

/// The simulation layers (card R-7, after R-6). All zero is every layer off.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyeqLayers {
    /// Virtual bass below this, Hz (20 … 500); 0 = off.
    pub bass_corner_hz: f64,
    /// Virtual bass amount, % (0 … 200; above 100 is held at 100).
    pub bass_amount_pct: f64,
    /// Dynamics amount, % (0 = off … 200; above 100 is held at 100).
    pub dynamics_pct: f64,
    /// 0 unchanged, 1 width, 2 crossfeed.
    pub stereo: u32,
    /// Width (100 = unchanged) or crossfeed (0 = off), % (0 … 200).
    pub stereo_pct: f64,
}

impl SkyeqLayers {
    /// Every layer off.
    pub const OFF: Self = Self {
        bass_corner_hz: 0.0,
        bass_amount_pct: 0.0,
        dynamics_pct: 0.0,
        stereo: 0,
        stereo_pct: 0.0,
    };

    /// The layers in core units.
    fn to_core(self) -> Result<LayerDraft, UnitError> {
        let bass = if self.bass_corner_hz.abs() < f64::MIN_POSITIVE {
            None
        } else {
            Some(VirtualBass {
                corner: Hertz::try_new(self.bass_corner_hz)?,
                amount: Percent::try_new(self.bass_amount_pct)?,
            })
        };
        let stereo = match self.stereo {
            0 => StereoImage::Unchanged,
            1 => StereoImage::Width(Percent::try_new(self.stereo_pct)?),
            2 => StereoImage::Crossfeed(Percent::try_new(self.stereo_pct)?),
            other => return Err(out_of_range("stereo mode", other, 2)),
        };
        Ok(LayerDraft {
            bass,
            dynamics: Percent::try_new(self.dynamics_pct)?,
            stereo,
        })
    }
}

/// Everything the audio side needs, sent whole by `skyeq_set_params`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyeqParams {
    /// Must be [`SKYEQ_ABI_VERSION`].
    pub abi_version: u32,
    /// Bands, unused ones with `kind` 0.
    pub bands: [SkyeqBand; SKYEQ_MAX_BANDS],
    /// Preamp, dB.
    pub preamp_db: f64,
    /// Non-zero = bypass the EQ (Protect stays on).
    pub bypass: u32,
    /// 0 = glide (20 ms), 1 = crossfade (50 ms).
    pub transition: u32,
    /// Speaker floor, Hz; 0 = off.
    pub floor_hz: f64,
    /// Maximum total boost, dB.
    pub max_boost_db: f64,
    /// Long-term guard level, dBFS.
    pub long_term_dbfs: f64,
    /// Long-term guard window, seconds.
    pub long_term_seconds: f64,
    /// The simulation layers, after the bands.
    pub layers: SkyeqLayers,
    /// Lift, dB (0 … 12, card R-14).
    pub lift_db: f64,
    /// Bass, dB (0 … 10, card R-15); 0 = off.
    pub bass_db: f64,
    /// Bass's shelf corner, Hz (20 … 500); read only when Bass is on.
    pub bass_corner_hz: f64,
}

/// The block the Windows APO shares with the window (card R-16), named
/// [`SKYEQ_SHARED_NAME`].
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyeqShared {
    /// Odd while the window writes, even once it is done.
    pub sequence: u32,
    /// Non-zero: process; zero: pass the sound through untouched.
    pub enabled: u32,
    /// The sound.
    pub params: SkyeqParams,
    /// The APO adds one for every buffer of sound it passes.
    pub heard: u32,
    /// The channels of the output the APO last started on.
    pub channels: u32,
    /// The rate of the output the APO last started on, Hz.
    pub rate: u32,
    /// How the APO is, an [`EffectState`].
    pub state: u32,
    /// How many of the driver's own effects the APO runs before SkyEQ.
    pub hosted: u32,
    /// The window adds one several times a second while it runs. Once this
    /// stands still the APO passes the sound through untouched, so a SkyEQ
    /// that ended without a word leaves nothing behind (card R-17).
    pub beat: u32,
}

/// How the Windows APO is, as it says in the shared block (card R-17).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EffectState {
    /// It has not started on an output yet.
    Idle = 0,
    /// It runs.
    Ready = 1,
    /// The output's format is not 32-bit float stereo at a supported rate.
    Format = 2,
    /// The chain could not be made.
    Failed = 3,
    /// The last sound was refused; the output plays untouched.
    Refused = 4,
}

impl EffectState {
    /// The state numbered `n`; a number this version does not know is
    /// [`EffectState::Failed`].
    #[must_use]
    pub const fn of(n: u32) -> Self {
        match n {
            0 => Self::Idle,
            1 => Self::Ready,
            2 => Self::Format,
            4 => Self::Refused,
            _ => Self::Failed,
        }
    }
}

/// The shared block's name.
pub const SKYEQ_SHARED_NAME: &str = "Global\\SkyEQ.3";

/// The C parameters for `draft`, with Protect's `floor_hz` (0 = off),
/// `max_boost_db`, `long_term_dbfs` and `long_term_seconds`.
#[must_use]
pub fn params_of<const N: usize>(draft: &Draft<N>, protect: [f64; 4]) -> SkyeqParams {
    let mut p = SkyeqParams::FLAT;
    for (slot, band) in p.bands.iter_mut().zip(&draft.bands) {
        if let Some(b) = band {
            let kind = match b.kind {
                FilterKind::Bell => 1,
                FilterKind::LowShelf => 2,
                FilterKind::HighShelf => 3,
                FilterKind::HighPass => 4,
                FilterKind::LowPass => 5,
                FilterKind::Notch => 6,
            };
            *slot = SkyeqBand {
                kind,
                freq_hz: b.freq.get(),
                gain_db: b.gain.get(),
                q: b.q.get(),
            };
        }
    }
    let (stereo, stereo_pct) = match draft.layers.stereo {
        StereoImage::Unchanged => (0, 0.0),
        StereoImage::Width(w) => (1, w.get()),
        StereoImage::Crossfeed(c) => (2, c.get()),
    };
    p.layers = SkyeqLayers {
        bass_corner_hz: draft.layers.bass.map_or(0.0, |b| b.corner.get()),
        bass_amount_pct: draft.layers.bass.map_or(0.0, |b| b.amount.get()),
        dynamics_pct: draft.layers.dynamics.get(),
        stereo,
        stereo_pct,
    };
    let [floor_hz, max_boost_db, long_term_dbfs, long_term_seconds] = protect;
    p.preamp_db = draft.preamp.get();
    p.bypass = u32::from(draft.bypass);
    p.transition = u32::from(draft.transition == Transition::Crossfade);
    p.floor_hz = floor_hz;
    p.max_boost_db = max_boost_db;
    p.long_term_dbfs = long_term_dbfs;
    p.long_term_seconds = long_term_seconds;
    p.lift_db = draft.lift.get();
    p.bass_db = draft.bass_shelf.gain.get();
    p.bass_corner_hz = draft.bass_shelf.corner.get();
    p
}

impl SkyeqParams {
    /// No bands, 0 dB preamp, Protect at the unknown-device settings: what
    /// an instance starts with.
    pub const FLAT: Self = Self {
        abi_version: SKYEQ_ABI_VERSION,
        bands: [SkyeqBand::UNUSED; SKYEQ_MAX_BANDS],
        preamp_db: 0.0,
        bypass: 0,
        transition: 0,
        floor_hz: 0.0,
        max_boost_db: 6.0,
        long_term_dbfs: -10.0,
        long_term_seconds: 60.0,
        layers: SkyeqLayers::OFF,
        lift_db: 0.0,
        bass_db: 0.0,
        bass_corner_hz: 100.0,
    };
}

/// A value outside the range a C field allows.
fn out_of_range(unit: &'static str, value: u32, max: u32) -> UnitError {
    UnitError::OutOfRange {
        unit,
        value: f64::from(value),
        min: 0.0,
        max: f64::from(max),
    }
}

/// The validation step of `skyeq_set_params`: C numbers → checked core
/// values. Runs on the control thread, never the audio thread.
pub trait ToCore {
    /// The draft and Protect settings these parameters describe.
    ///
    /// # Errors
    /// The first [`UnitError`] found; reported to C as
    /// [`SkyeqStatus::BadParams`].
    fn to_core(&self) -> Result<(Draft<SKYEQ_MAX_BANDS>, ProtectSettings), UnitError>;
}

impl SkyeqBand {
    /// The band in core units; `None` if unused.
    fn to_core(self) -> Result<Option<BandSpec>, UnitError> {
        let kind = match self.kind {
            0 => return Ok(None),
            1 => FilterKind::Bell,
            2 => FilterKind::LowShelf,
            3 => FilterKind::HighShelf,
            4 => FilterKind::HighPass,
            5 => FilterKind::LowPass,
            6 => FilterKind::Notch,
            other => return Err(out_of_range("band kind", other, 6)),
        };
        Ok(Some(BandSpec {
            kind,
            freq: Hertz::try_new(self.freq_hz)?,
            gain: Decibels::try_new(self.gain_db)?,
            q: Q::try_new(self.q)?,
        }))
    }
}

impl ToCore for SkyeqParams {
    fn to_core(&self) -> Result<(Draft<SKYEQ_MAX_BANDS>, ProtectSettings), UnitError> {
        let mut bands = [None; SKYEQ_MAX_BANDS];
        for (slot, band) in bands.iter_mut().zip(&self.bands) {
            *slot = band.to_core()?;
        }
        let transition = match self.transition {
            0 => Transition::Glide,
            1 => Transition::Crossfade,
            other => return Err(out_of_range("transition", other, 1)),
        };
        let floor = if self.floor_hz.abs() < f64::MIN_POSITIVE {
            None
        } else {
            Some(Hertz::try_new(self.floor_hz)?)
        };
        let protect = ProtectSettings::try_new(
            floor,
            Decibels::try_new(self.max_boost_db)?,
            Dbfs::try_new(self.long_term_dbfs)?,
            Seconds::try_new(self.long_term_seconds)?,
        )?;
        let draft = Draft {
            preamp: Decibels::try_new(self.preamp_db)?,
            bands,
            layers: self.layers.to_core()?,
            bass_shelf: if self.bass_db.abs() < f64::MIN_POSITIVE {
                BassShelf::OFF
            } else {
                BassShelf {
                    corner: Hertz::try_new(self.bass_corner_hz)?,
                    gain: Decibels::try_new(self.bass_db)?,
                }
            },
            lift: Decibels::try_new(self.lift_db)?,
            bypass: self.bypass != 0,
            transition,
        };
        Ok((draft, protect))
    }
}

/// The control half: checks and seals new settings, and hands them over.
struct Control {
    /// The settings cell's writing side.
    settings: Writer<Settings>,
    /// The stream's rate.
    rate: SampleRate,
    /// The generation of the newest snapshot sent.
    generation: u64,
    /// The chain's added latency, frames.
    latency: Samples,
}

impl Control {
    /// Checks, seals and sends `params`. Nothing changes if they are refused.
    fn set(&mut self, params: &SkyeqParams) -> SkyeqStatus {
        if params.abi_version != SKYEQ_ABI_VERSION {
            return SkyeqStatus::AbiMismatch;
        }
        let Ok((draft, protect)) = params.to_core() else {
            return SkyeqStatus::BadParams;
        };
        let generation = self.generation.wrapping_add(1);
        let Ok(snap) = Snap::seal(&draft, self.rate, &protect, generation) else {
            return SkyeqStatus::BadParams;
        };
        self.generation = generation;
        self.settings.publish(snap);
        SkyeqStatus::Ok
    }
}

/// The audio half: the chain, and the block as it came in.
struct Audio {
    /// The live processor.
    chain: Chain,
    /// The block as it came in, given back if the chain panics.
    dry: Box<[f32]>,
}

impl Audio {
    /// Runs the chain on `samples` (interleaved stereo) in place, keeping a
    /// copy first. `samples` is never longer than the copy.
    fn process(&mut self, samples: &mut [f32]) {
        if let Some(dry) = self.dry.get_mut(..samples.len()) {
            dry.copy_from_slice(samples);
        }
        let frames = u32::try_from(samples.len() / CHANNELS).unwrap_or(0);
        let mut block = Block {
            frames: Frames::Interleaved(samples),
            channels: 2,
            len: Samples(frames),
        };
        self.chain.process(&mut block);
    }

    /// Gives `samples` back as they came in to the last `process`.
    fn restore(&self, samples: &mut [f32]) {
        if let Some(dry) = self.dry.get(..samples.len()) {
            samples.copy_from_slice(dry);
        }
    }
}

/// An instance, opaque to C. Its two halves are used from two threads at
/// once; each exported function reaches only its own half.
pub struct SkyeqInstance {
    /// Used by `skyeq_set_params` (the control thread).
    control: Control,
    /// Used by `skyeq_process` (the audio thread).
    audio: Audio,
    /// The largest block accepted.
    max_frames: u32,
    /// A panic was caught; audio passes through untouched from now on.
    poisoned: AtomicBool,
}

impl core::fmt::Debug for SkyeqInstance {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SkyeqInstance")
            .field("rate", &self.control.rate)
            .field("generation", &self.control.generation)
            .field("max_frames", &self.max_frames)
            .field("poisoned", &self.poisoned.load(Ordering::Relaxed))
            .finish_non_exhaustive()
    }
}

/// A report before anything has played.
const QUIET: Report<CHANNELS> = Report::quiet(0);

impl SkyeqInstance {
    /// A flat instance for `format`, Protect at the unknown-device settings.
    ///
    /// # Errors
    /// [`SkyeqStatus::AbiMismatch`] or [`SkyeqStatus::BadFormat`].
    pub fn new(format: &SkyeqFormat) -> Result<Self, SkyeqStatus> {
        if format.abi_version != SKYEQ_ABI_VERSION {
            return Err(SkyeqStatus::AbiMismatch);
        }
        let rate = SampleRate::from_hz(format.sample_rate).map_err(|_| SkyeqStatus::BadFormat)?;
        if format.channels != SKYEQ_CHANNELS
            || format.max_frames == 0
            || format.max_frames > SKYEQ_MAX_FRAMES
        {
            return Err(SkyeqStatus::BadFormat);
        }
        let protect = ProtectSettings::unknown_device();
        let first =
            Snap::seal(&Draft::FLAT, rate, &protect, 0).map_err(|_| SkyeqStatus::BadFormat)?;
        let cells = || {
            let (settings, params) = LatestCell::split(Arc::new(LatestCell::new(first)))?;
            let (meters, _) = LatestCell::split(Arc::new(LatestCell::new(QUIET)))?;
            let (faults, _) = SpscRing::split(Arc::new(SpscRing::<Fault, FAULT_SLOTS>::new(
                Fault::NonFinite,
            )))?;
            Some((settings, params, meters, faults))
        };
        let (settings, params, meters, faults) = cells().ok_or(SkyeqStatus::BadFormat)?;
        let chain = Chain::assemble(params, meters, faults, rate);
        let samples = usize::try_from(format.max_frames).map_err(|_| SkyeqStatus::BadFormat)?;
        Ok(Self {
            control: Control {
                settings,
                rate,
                generation: 0,
                latency: chain.latency(),
            },
            audio: Audio {
                chain,
                dry: vec![0.0; samples * CHANNELS].into_boxed_slice(),
            },
            max_frames: format.max_frames,
            poisoned: AtomicBool::new(false),
        })
    }
}

#[cfg(test)]
mod tests;
