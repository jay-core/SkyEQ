//! Listen (card R-1): a WAV file or the test signal played through the real
//! chain and Protect, in SkyEQ's own window. The system-wide sound (card R-3)
//! runs the same chain as an [`Effect`] on what apps play.
//!
//! ```text
//! window ── Feed ── snapshot ──→ [LatestCell] ──→ Player (audio thread) ──→ OS stream
//!        ←─────── meters ──────── [LatestCell] ←──┤
//!        ←─────── faults ──────── [SpscRing]   ←──┤
//!        ←── frames, before and after ── [SpscRing] ←──┘  (the analyzer, card R-4)
//! ```
//!
//! OS-agnostic: the OS stream (`skyeq-backend-pipewire` on Linux) only calls
//! [`Player::fill`]. Every listening session gets fresh cells, split once, so
//! a stopped session can never touch a new one.

use std::sync::Arc;

use skyeq_core::block::{Block, Frames};
use skyeq_core::params::{ParamSnapshot, Seal};
use skyeq_core::processor::{Assemble, Fault, Live, Processor, Report};
use skyeq_core::units::{Rate, SampleRate, Samples};
use skyeq_engine::analyzer::Frame;
use skyeq_rt::cell::{Fetch, Latest, LatestCell, Publish, Reader, Writer};
use skyeq_rt::ring::{Pop, Push, Ring, RingReader, RingWriter, SpscRing};

/// Sections of the chain Listen plays through (the 31-band layout).
pub const SECTIONS: usize = 31;

/// Listen plays stereo.
pub const CHANNELS: usize = 2;

/// Faults held between two reads by the window; more are counted as dropped.
pub const FAULT_SLOTS: usize = 64;

/// Longest track Listen loads. It is decoded into memory whole, so this
/// bounds memory: 10 minutes at 48 kHz is 230 MB.
pub const MAX_SECONDS: u32 = 600;

/// Test-signal level: pink noise at about −20 dBFS RMS, loud enough to hear
/// every band, far below the limiter.
pub const NOISE_GAIN: f64 = 0.057;

/// Frames the analyzer's tap holds between two reads by the window: 170 ms
/// at 48 kHz, more than three of the window's reads. When the window reads
/// less often, newer frames are dropped until it reads again. The ring is
/// built in place on the stack (128 KB), so it stays this small.
pub const TAP_SLOTS: usize = 8_192;

/// Most frames of one audio block the tap copies; the rest of a longer
/// block is not analysed.
pub const TAP_BLOCK: usize = 4_096;

/// What the audio thread plays.
pub type Snap = ParamSnapshot<SECTIONS>;

/// The settings cell, shared by the window and the audio thread.
type Settings = Arc<LatestCell<Snap>>;
/// The meters cell.
type Meters = Arc<LatestCell<Report<CHANNELS>>>;
/// The fault ring.
type Faults = Arc<SpscRing<Fault, FAULT_SLOTS>>;
/// The analyzer's tap: each frame before and after the chain.
type Tap = Arc<SpscRing<Frame, TAP_SLOTS>>;

/// A track decoded for Listen: stereo, interleaved `L R L R …`, at its own
/// rate.
#[derive(Clone, Debug)]
pub struct Track {
    /// Display name (the file name).
    pub name: String,
    /// Its sample rate; the stream runs at this rate.
    pub rate: SampleRate,
    /// The samples.
    pub samples: Arc<[f32]>,
}

/// Why a file cannot be played. Nothing is played instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WavError {
    /// Not a RIFF/WAVE file.
    NotWav,
    /// No `fmt ` or no `data` chunk.
    Incomplete,
    /// A sample format other than PCM 16/24/32-bit or float 32/64-bit.
    Encoding {
        /// The format code (1 = PCM, 3 = float).
        format: u16,
        /// Bits per sample.
        bits: u16,
    },
    /// More than two channels.
    Channels(u16),
    /// A sample rate SkyEQ does not run at.
    Rate(u32),
    /// Longer than [`MAX_SECONDS`].
    TooLong {
        /// The file's length.
        seconds: u32,
    },
}

impl core::fmt::Display for WavError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NotWav => f.write_str("it is not a WAV file"),
            Self::Incomplete => f.write_str("the file is incomplete"),
            Self::Encoding { format, bits } => write!(
                f,
                "its samples are {bits}-bit, format {format}; SkyEQ plays 16, 24 and 32-bit PCM and 32 and 64-bit float"
            ),
            Self::Channels(n) => write!(f, "it has {n} channels; SkyEQ plays mono and stereo"),
            Self::Rate(hz) => write!(f, "SkyEQ does not play at {hz} Hz"),
            Self::TooLong { seconds } => write!(
                f,
                "it is {seconds} s long; SkyEQ plays up to {MAX_SECONDS} s"
            ),
        }
    }
}

/// How samples are stored in a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Encoding {
    /// 16-bit integer.
    I16,
    /// 24-bit integer.
    I24,
    /// 32-bit integer.
    I32,
    /// 32-bit float.
    F32,
    /// 64-bit float.
    F64,
}

impl Encoding {
    /// The encoding for a format code and bit depth.
    const fn of(format: u16, bits: u16) -> Option<Self> {
        match (format, bits) {
            (1, 16) => Some(Self::I16),
            (1, 24) => Some(Self::I24),
            (1, 32) => Some(Self::I32),
            (3, 32) => Some(Self::F32),
            (3, 64) => Some(Self::F64),
            _ => None,
        }
    }

    /// Bytes per sample.
    const fn width(self) -> usize {
        match self {
            Self::I16 => 2,
            Self::I24 => 3,
            Self::I32 | Self::F32 => 4,
            Self::F64 => 8,
        }
    }

    /// One sample, scaled to ±1. Anything not finite becomes silence.
    fn sample(self, bytes: &[u8]) -> f32 {
        // A slice of the wrong length (never, given `width`) reads as silence.
        let x = match self {
            Self::I16 => bytes
                .try_into()
                .map_or(0.0, |b| f64::from(i16::from_le_bytes(b)) / 32_768.0),
            Self::I24 => bytes.try_into().map_or(0.0, |[lo, mid, hi]: [u8; 3]| {
                f64::from(i32::from_le_bytes([0, lo, mid, hi]) >> 8) / 8_388_608.0
            }),
            Self::I32 => bytes
                .try_into()
                .map_or(0.0, |b| f64::from(i32::from_le_bytes(b)) / 2_147_483_648.0),
            Self::F32 => bytes
                .try_into()
                .map_or(0.0, |b| f64::from(f32::from_le_bytes(b))),
            Self::F64 => bytes.try_into().map_or(0.0, f64::from_le_bytes),
        };
        if x.is_finite() { narrow(x) } else { 0.0 }
    }
}

/// An audio sample from `f64` to the stream's `f32`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "audio samples: rounding f64 to the stream's f32 is the intent"
)]
const fn narrow(x: f64) -> f32 {
    x as f32
}

/// Little-endian `u16` at `at`.
fn le16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        b.get(at..at.checked_add(2)?)?.try_into().ok()?,
    ))
}

/// Little-endian `u32` at `at`.
fn le32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        b.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

/// The `fmt ` and `data` chunk bodies of a RIFF/WAVE file. A `data` chunk
/// that claims more bytes than the file has (a recording cut short) is read
/// up to the end of the file.
fn chunks(bytes: &[u8]) -> Result<(&[u8], &[u8]), WavError> {
    if bytes.get(0..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return Err(WavError::NotWav);
    }
    let (mut fmt, mut data) = (None, None);
    let mut at = 12_usize;
    while let (Some(id), Some(size)) = (
        bytes.get(at..at.saturating_add(4)),
        le32(bytes, at.saturating_add(4)),
    ) {
        let start = at.saturating_add(8);
        let size = usize::try_from(size).unwrap_or(usize::MAX);
        let end = start.saturating_add(size).min(bytes.len());
        let body = bytes.get(start..end).unwrap_or(&[]);
        match id {
            b"fmt " => fmt = Some(body),
            b"data" => data = Some(body),
            _ => {}
        }
        // Chunks are padded to an even length.
        at = start.saturating_add(size).saturating_add(size & 1);
    }
    fmt.zip(data).ok_or(WavError::Incomplete)
}

/// Decodes a WAV file (PCM 16/24/32-bit or float 32/64-bit, mono or stereo,
/// at a rate SkyEQ runs at, up to [`MAX_SECONDS`]). Mono plays on both sides.
///
/// # Errors
/// [`WavError`] says what the file is and why it is refused.
pub fn read_wav(name: &str, bytes: &[u8]) -> Result<Track, WavError> {
    let (fmt, data) = chunks(bytes)?;
    let field = |at| le16(fmt, at).ok_or(WavError::Incomplete);
    let (mut format, channels, bits) = (field(0)?, field(2)?, field(14)?);
    let hz = le32(fmt, 4).ok_or(WavError::Incomplete)?;
    if format == 0xFFFE {
        // WAVE_FORMAT_EXTENSIBLE: the real code opens the sub-format GUID.
        format = field(24)?;
    }
    let encoding = Encoding::of(format, bits).ok_or(WavError::Encoding { format, bits })?;
    if !(1..=2).contains(&channels) {
        return Err(WavError::Channels(channels));
    }
    let rate = SampleRate::from_hz(hz).map_err(|_| WavError::Rate(hz))?;
    let width = encoding.width();
    let frame = width.saturating_mul(usize::from(channels));
    let frames = data.len() / frame;
    let seconds =
        u32::try_from(frames / usize::try_from(hz).unwrap_or(1).max(1)).unwrap_or(u32::MAX);
    if seconds > MAX_SECONDS {
        return Err(WavError::TooLong { seconds });
    }
    let mut samples = Vec::with_capacity(frames.saturating_mul(CHANNELS));
    for f in data.chunks_exact(frame) {
        let (left, right) = f.split_at(width);
        let l = encoding.sample(left);
        let r = if channels == 2 {
            encoding.sample(right)
        } else {
            l
        };
        samples.extend([l, r]);
    }
    Ok(Track {
        name: name.to_owned(),
        rate,
        samples: samples.into(),
    })
}

/// Pink noise (−3 dB per octave, equal energy per octave): the standard
/// signal for hearing an EQ. Paul Kellet's filter on xorshift white noise;
/// the same seed gives the same noise.
#[derive(Clone, Copy, Debug)]
pub struct PinkNoise {
    /// White-noise state.
    state: u64,
    /// Filter states.
    b: [f64; 7],
}

impl PinkNoise {
    /// A generator with a fixed seed.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: 0x9E37_79B9_7F4A_7C15,
            b: [0.0; 7],
        }
    }

    /// The next sample, about −20 dBFS RMS.
    pub fn next_sample(&mut self) -> f32 {
        self.state ^= self.state >> 12;
        self.state ^= self.state << 25;
        self.state ^= self.state >> 27;
        let bits = self.state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32;
        let white = f64::from(u32::try_from(bits).unwrap_or(0)) / 2_147_483_648.0 - 1.0;
        let [b0, b1, b2, b3, b4, b5, b6] = &mut self.b;
        *b0 = 0.998_86f64.mul_add(*b0, white * 0.055_517_9);
        *b1 = 0.993_32f64.mul_add(*b1, white * 0.075_075_9);
        *b2 = 0.969_00f64.mul_add(*b2, white * 0.153_852_0);
        *b3 = 0.866_50f64.mul_add(*b3, white * 0.310_485_6);
        *b4 = 0.550_00f64.mul_add(*b4, white * 0.532_952_2);
        *b5 = (-0.761_6f64).mul_add(*b5, -white * 0.016_898_0);
        let pink = *b0 + *b1 + *b2 + *b3 + *b4 + *b5 + *b6 + white * 0.536_2;
        *b6 = white * 0.115_926;
        narrow(pink * NOISE_GAIN)
    }
}

impl Default for PinkNoise {
    fn default() -> Self {
        Self::new()
    }
}

/// What Listen plays.
#[derive(Clone, Debug)]
pub enum Source {
    /// A decoded track, looped.
    Track(Arc<[f32]>),
    /// Pink noise, the same on both sides.
    Noise,
}

/// The source, and where in it playback is.
#[derive(Debug)]
struct Playing {
    /// The source.
    source: Source,
    /// Next sample of a track.
    at: usize,
    /// The noise generator.
    noise: PinkNoise,
}

impl Playing {
    /// Fills `out` (interleaved stereo) with the next frames.
    fn read(&mut self, out: &mut [f32]) {
        match &self.source {
            Source::Noise => {
                for frame in out.as_chunks_mut::<CHANNELS>().0 {
                    frame.fill(self.noise.next_sample());
                }
            }
            Source::Track(samples) => {
                let mut rest = out;
                while !rest.is_empty() {
                    let tail = samples.get(self.at..).unwrap_or(&[]);
                    if tail.is_empty() {
                        if samples.is_empty() {
                            rest.fill(0.0);
                            return;
                        }
                        self.at = 0;
                        continue;
                    }
                    let n = tail.len().min(rest.len());
                    let (now, later) = rest.split_at_mut(n);
                    for (o, s) in now.iter_mut().zip(tail) {
                        *o = *s;
                    }
                    self.at = self.at.saturating_add(n);
                    rest = later;
                }
            }
        }
    }
}

/// The audio thread's side: the source and the real chain.
#[derive(Debug)]
pub struct Player {
    /// The chain and Protect.
    effect: Effect,
    /// The source.
    playing: Playing,
}

impl Player {
    /// Fills `out`, interleaved stereo, with the next frames of the source,
    /// processed by the chain and Protect. Wait-free and allocation-free: the
    /// OS stream calls it on its audio thread.
    pub fn fill(&mut self, out: &mut [f32]) {
        self.playing.read(out);
        self.effect.process(out);
    }

    /// The chain's added latency.
    #[must_use]
    pub fn latency(&self) -> Samples {
        self.effect.latency()
    }
}

/// The window's side: new sounds in, meters and faults out.
#[derive(Debug)]
pub struct Feed {
    /// New snapshots.
    settings: Writer<Settings>,
    /// Meters.
    meters: Reader<Meters>,
    /// Faults.
    faults: RingReader<Faults>,
    /// The analyzer's tap.
    tap: RingReader<Tap>,
    /// The stream rate.
    rate: SampleRate,
}

impl Feed {
    /// Moves the frames copied since the last call into `out`, oldest
    /// first, after clearing it.
    pub fn tapped(&mut self, out: &mut Vec<Frame>) {
        out.clear();
        while let Some(frame) = self.tap.pop() {
            out.push(frame);
        }
    }

    /// Hands the audio thread a new sound (rendered for [`Self::rate`]).
    pub fn send(&mut self, snap: Snap) {
        self.settings.publish(snap);
    }

    /// The latest meter report.
    pub fn report(&mut self) -> Report<CHANNELS> {
        *self.meters.latest().0
    }

    /// The oldest fault not read yet.
    pub fn fault(&mut self) -> Option<Fault> {
        self.faults.pop()
    }

    /// The stream rate.
    #[must_use]
    pub const fn rate(&self) -> SampleRate {
        self.rate
    }
}

/// The system-wide sound's audio-thread side (card R-3): the real chain and
/// Protect, run on what apps play into the SkyEQ output.
#[derive(Debug)]
pub struct Effect {
    /// The live processor.
    live: Live<Reader<Settings>, Writer<Meters>, RingWriter<Faults>, SECTIONS, CHANNELS>,
    /// The analyzer's tap.
    tap: RingWriter<Tap>,
    /// The block as it was before the chain, for the tap.
    before: Box<[f32]>,
}

impl Effect {
    /// Processes `io` (interleaved stereo) in place, then hands the
    /// analyzer a copy of each frame before and after. Wait-free and
    /// allocation-free: the OS stream calls it on its audio thread.
    pub fn process(&mut self, io: &mut [f32]) {
        let taken = io.len().min(self.before.len());
        if let (Some(before), Some(now)) = (self.before.get_mut(..taken), io.get(..taken)) {
            before.copy_from_slice(now);
        }
        let frames = u32::try_from(io.len() / CHANNELS).unwrap_or(0);
        let mut block = Block {
            frames: Frames::Interleaved(io),
            channels: 2,
            len: Samples(frames),
        };
        self.live.process(&mut block);
        let before = self.before.get(..taken).unwrap_or(&[]);
        for (&[pre_l, pre_r], &[post_l, post_r]) in before
            .as_chunks::<CHANNELS>()
            .0
            .iter()
            .zip(io.as_chunks::<CHANNELS>().0)
        {
            if !self.tap.push([pre_l, pre_r, post_l, post_r]) {
                break;
            }
        }
    }

    /// The chain's added latency.
    #[must_use]
    pub fn latency(&self) -> Samples {
        self.live.latency()
    }
}

/// Listen's source without the chain: used while the system-wide sound is
/// on, so Listen is equalised once, by the SkyEQ output, like any app.
#[derive(Debug)]
pub struct Dry {
    /// The source.
    playing: Playing,
}

impl Dry {
    /// Listen's source, unprocessed.
    #[must_use]
    pub fn new(source: Source) -> Self {
        Self {
            playing: Playing::new(source),
        }
    }

    /// Fills `out`, interleaved stereo, with the next frames of the source.
    pub fn fill(&mut self, out: &mut [f32]) {
        self.playing.read(out);
    }
}

impl Playing {
    /// `source` from its start.
    fn new(source: Source) -> Self {
        Self {
            source,
            at: 0,
            noise: PinkNoise::new(),
        }
    }
}

/// Fresh cells, split once: the feed for the window and the live chain for
/// the audio thread. `None` only if a fresh cell refused to split.
fn cells(first: &Snap, rate: SampleRate) -> Option<(Feed, Effect)> {
    let (settings, params) = LatestCell::split(Arc::new(LatestCell::new(*first)))?;
    let meters_cell: Meters = Arc::new(LatestCell::new(Report::quiet(first.generation())));
    let (meters_in, meters) = LatestCell::split(meters_cell)?;
    let faults_ring: Faults = Arc::new(SpscRing::new(Fault::NonFinite));
    let (faults_in, faults) = SpscRing::split(faults_ring)?;
    let tap_ring: Tap = Arc::new(SpscRing::new([0.0; 4]));
    let (tap_in, tap) = SpscRing::split(tap_ring)?;
    let live = Live::assemble(params, meters_in, faults_in, rate);
    let feed = Feed {
        settings,
        meters,
        faults,
        tap,
        rate,
    };
    let effect = Effect {
        live,
        tap: tap_in,
        before: vec![0.0; TAP_BLOCK * CHANNELS].into_boxed_slice(),
    };
    Some((feed, effect))
}

/// Opens a listening session: fresh cells, the player for the audio thread
/// and the feed for the window. `first` must be rendered for `rate`; if it
/// is not, the player starts flat and reports a rate mismatch.
///
/// `None` only if a fresh cell refused to split, which the cells rule out
/// (each is split exactly once, here).
#[must_use]
pub fn open(first: Snap, rate: SampleRate, source: Source) -> Option<(Feed, Player)> {
    let (feed, effect) = cells(&first, rate)?;
    let playing = Playing::new(source);
    Some((feed, Player { effect, playing }))
}

/// Opens the system-wide sound (card R-3): fresh cells, the effect for the
/// audio thread and the feed for the window. As [`open`], `first` must be
/// rendered for `rate`.
#[must_use]
pub fn open_effect(first: Snap, rate: SampleRate) -> Option<(Feed, Effect)> {
    cells(&first, rate)
}

/// Seconds of `track`.
#[must_use]
pub fn seconds(track: &Track) -> f64 {
    let frames = u32::try_from(track.samples.len() / CHANNELS).unwrap_or(u32::MAX);
    f64::from(frames) / track.rate.hz()
}

#[cfg(test)]
mod tests {
    use super::*;
    use skyeq_core::params::{Draft, Seal};
    use skyeq_core::protect::{Configure, ProtectSettings};

    fn wav(format: u16, channels: u16, hz: u32, bits: u16, data: &[u8]) -> Vec<u8> {
        let align = channels * bits / 8;
        let mut b = Vec::new();
        b.extend(b"RIFF");
        b.extend(u32::try_from(36 + data.len()).unwrap().to_le_bytes());
        b.extend(b"WAVEfmt ");
        b.extend(16u32.to_le_bytes());
        b.extend(format.to_le_bytes());
        b.extend(channels.to_le_bytes());
        b.extend(hz.to_le_bytes());
        b.extend((hz * u32::from(align)).to_le_bytes());
        b.extend(align.to_le_bytes());
        b.extend(bits.to_le_bytes());
        b.extend(b"data");
        b.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
        b.extend(data);
        b
    }

    #[test]
    fn reads_the_formats_listen_plays() {
        let mono16 = wav(1, 1, 48_000, 16, &[0x00, 0x40, 0x00, 0xC0]);
        let t = read_wav("a.wav", &mono16).unwrap();
        assert_eq!(
            (t.rate, &*t.samples),
            (SampleRate::Hz48000, &[0.5, 0.5, -0.5, -0.5][..])
        );
        let stereo24 = wav(1, 2, 44_100, 24, &[0x00, 0x00, 0x40, 0x00, 0x00, 0xC0]);
        let t = read_wav("b.wav", &stereo24).unwrap();
        assert_eq!(
            (t.rate, &*t.samples),
            (SampleRate::Hz44100, &[0.5, -0.5][..])
        );
        let mut float = Vec::new();
        float.extend(0.25f32.to_le_bytes());
        float.extend(f32::NAN.to_le_bytes());
        let t = read_wav("c.wav", &wav(3, 2, 96_000, 32, &float)).unwrap();
        assert_eq!(
            &*t.samples,
            &[0.25, 0.0][..],
            "NaN in a file plays as silence"
        );
    }

    #[test]
    fn refuses_what_it_cannot_play() {
        assert_eq!(
            read_wav("x", b"not a wav file at all").err(),
            Some(WavError::NotWav)
        );
        let refuse = |b: Vec<u8>| read_wav("x", &b).err();
        assert_eq!(
            refuse(wav(1, 3, 48_000, 16, &[0; 6])),
            Some(WavError::Channels(3))
        );
        assert_eq!(
            refuse(wav(1, 2, 22_050, 16, &[0; 4])),
            Some(WavError::Rate(22_050))
        );
        assert_eq!(
            refuse(wav(1, 2, 48_000, 8, &[0; 2])),
            Some(WavError::Encoding { format: 1, bits: 8 })
        );
        let long = wav(1, 1, 44_100, 16, &[]);
        let mut long = long;
        // Claim 11 minutes of data; the reader refuses before decoding.
        let claimed = 44_100u32 * 2 * 660;
        let len = long.len();
        long.truncate(len - 4);
        long.extend(claimed.to_le_bytes());
        long.resize(len + usize::try_from(claimed).unwrap(), 0);
        assert_eq!(refuse(long), Some(WavError::TooLong { seconds: 660 }));
    }

    #[test]
    fn pink_noise_level() {
        let mut n = PinkNoise::new();
        let count = 480_000;
        let power: f64 = (0..count)
            .map(|_| f64::from(n.next_sample()).powi(2))
            .sum::<f64>()
            / f64::from(count);
        let dbfs = 10.0 * power.log10();
        assert!(
            (dbfs + 20.0).abs() < 1.5,
            "pink noise at {dbfs:.1} dBFS RMS"
        );
    }

    #[test]
    fn the_player_runs_the_chain_and_takes_new_sounds() {
        let rate = SampleRate::Hz48000;
        let protect = ProtectSettings::unknown_device();
        let first: Snap = Seal::seal(&Draft::FLAT, rate, &protect, 1).unwrap();
        let (mut feed, mut player) = open(first, rate, Source::Noise).unwrap();
        let mut out = vec![0.0f32; 2 * 512];
        player.fill(&mut out);
        assert!(out.iter().all(|x| x.is_finite()) && out.iter().any(|x| *x != 0.0));
        let next: Snap = Seal::seal(&Draft::FLAT, rate, &protect, 2).unwrap();
        feed.send(next);
        player.fill(&mut out);
        let report = feed.report();
        assert_eq!((report.generation, report.frames), (2, 1024));
        assert_eq!(feed.fault(), None);
    }

    #[test]
    fn the_tap_hands_over_each_frame_and_never_blocks() {
        let rate = SampleRate::Hz48000;
        let protect = ProtectSettings::unknown_device();
        let first: Snap = Seal::seal(&Draft::FLAT, rate, &protect, 1).unwrap();
        let (mut feed, mut effect) = open_effect(first, rate).unwrap();
        let mut io: Vec<f32> = (0..1024_u16)
            .map(|n| (f32::from(n) * 0.01).sin() * 0.1)
            .collect();
        let before = io.clone();
        effect.process(&mut io);
        let mut frames = Vec::new();
        feed.tapped(&mut frames);
        assert_eq!(frames.len(), 512);
        for ((frame, pre), post) in frames
            .iter()
            .zip(before.as_chunks::<CHANNELS>().0)
            .zip(io.as_chunks::<CHANNELS>().0)
        {
            assert_eq!(*frame, [pre[0], pre[1], post[0], post[1]]);
        }
        let mut long = vec![0.0f32; 2 * TAP_BLOCK];
        for _ in 0..(TAP_SLOTS / TAP_BLOCK + 2) {
            effect.process(&mut long);
        }
        feed.tapped(&mut frames);
        assert_eq!(frames.len(), TAP_SLOTS);
        feed.tapped(&mut frames);
        assert_eq!(frames, Vec::<Frame>::new());
    }
}
