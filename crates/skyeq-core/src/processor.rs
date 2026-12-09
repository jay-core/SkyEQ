//! The real-time contract (concept card P1-4).
//!
//! [`Processor`] is what every host calls: a backend's audio callback (Linux,
//! iOS) or the C ABI (Windows APO, macOS HAL plug-in). [`Live`] is the one
//! implementation: it takes the newest snapshot, runs the chain, checks the
//! output and reports back. Its three links to the outside are generic, so
//! tests use plain in-memory fakes and the engine uses the `skyeq-rt` cells.

use skyeq_rt::cell::{Fetch, Publish};
use skyeq_rt::ring::Push;

use crate::block::{Block, Chunk, Transfer};
use crate::chain::{Build, Chain};
use crate::params::ParamSnapshot;
use crate::protect::{Configure, Inspect, ProtectSettings};
use crate::stage::Stage;
use crate::units::{LinearGain, SampleRate, Samples, Unit};

/// Capacity of the fault ring (audio thread → watchdog).
pub const FAULT_RING: usize = 64;

/// The real-time contract.
///
/// `process` must not allocate, lock, make a system call or panic, and its
/// cost is fixed per frame. In `skyeq-core` the first and last are
/// compile-time impossible (`no_std` without `alloc`; panic lints); the rest
/// are kept by review and by tests that time every block.
pub trait Processor {
    /// Processes one host block in place.
    fn process(&mut self, block: &mut Block<'_>);

    /// The delay SkyEQ adds, in frames. Constant for the stream.
    fn latency(&self) -> Samples;
}

/// Why a block was passed through unprocessed. Sent to the watchdog, which
/// writes it to the activity log.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fault {
    /// NaN or ±∞ in the output.
    NonFinite,
    /// A denormal in the output (should be impossible: every filter state and
    /// level detector is flushed once per chunk, card P1-4b).
    Denormal,
    /// The block's slices do not match its length and channel count.
    BlockShape,
    /// The block has a different channel count from the chain.
    ChannelMismatch,
    /// The newest snapshot was designed for another sample rate.
    RateMismatch,
}

/// Meters and state, published once per block (audio thread → UI side).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Report<const C: usize> {
    /// Generation of the snapshot now playing.
    pub generation: u64,
    /// Frames processed since the stream started.
    pub frames: u64,
    /// Sample peak per channel, before SkyEQ.
    pub peak_in: [LinearGain; C],
    /// Sample peak per channel, after Protect.
    pub peak_out: [LinearGain; C],
    /// Gain applied by the boost ceiling (1 = not acting).
    pub ceiling: LinearGain,
    /// Gain applied by the true-peak limiter (1 = not acting).
    pub limiter: LinearGain,
    /// Gain applied by the long-term guard (1 = not acting).
    pub long_term: LinearGain,
    /// True if this block was passed through because of a fault.
    pub passthrough: bool,
}

impl<const C: usize> Report<C> {
    /// The report before anything has played, for `generation`.
    #[must_use]
    pub const fn quiet(generation: u64) -> Self {
        Self {
            generation,
            frames: 0,
            peak_in: [LinearGain::ZERO; C],
            peak_out: [LinearGain::ZERO; C],
            ceiling: LinearGain::UNITY,
            limiter: LinearGain::UNITY,
            long_term: LinearGain::UNITY,
            passthrough: false,
        }
    }
}

/// The processor: chain, dry copy for pass-through, and the three links.
///
/// - `P` fetches [`ParamSnapshot`]s ([`Fetch`]);
/// - `M` publishes [`Report`]s ([`Publish`]);
/// - `F` pushes [`Fault`]s ([`Push`]).
#[derive(Debug)]
pub struct Live<P, M, F, const N: usize, const C: usize> {
    /// Settings in.
    pub(crate) params: P,
    /// Meters out.
    pub(crate) meters: M,
    /// Faults out.
    pub(crate) faults: F,
    /// The chain.
    pub(crate) chain: Chain<N, C>,
    /// The input of the current chunk, kept for pass-through.
    pub(crate) dry: Chunk<C>,
    /// The report being filled.
    pub(crate) report: Report<C>,
    /// The stream's rate.
    pub(crate) rate: SampleRate,
}

/// Making a [`Live`] processor. Runs off the audio thread.
pub trait Assemble<P, M, F, const N: usize, const C: usize>: Sized
where
    P: Fetch<ParamSnapshot<N>>,
    M: Publish<Report<C>>,
    F: Push<Fault>,
{
    /// A processor for a stream at `rate`, set to the snapshot `params`
    /// holds now. If that snapshot was designed for another rate, the
    /// processor starts flat (Protect on, unknown-device settings) and
    /// reports [`Fault::RateMismatch`].
    fn assemble(params: P, meters: M, faults: F, rate: SampleRate) -> Self;
}

/// Highest absolute sample per channel, folded into `peaks`.
fn fold_peaks<const C: usize>(chunk: &Chunk<C>, peaks: &mut [LinearGain; C]) {
    for (lane, peak) in chunk.lanes.iter().zip(peaks.iter_mut()) {
        let p = lane
            .iter()
            .take(chunk.len)
            .fold(peak.0, |a, x| a.max(x.abs()));
        // A meter reading, kept inside LinearGain's range.
        *peak = LinearGain(p.min(LinearGain::MAX));
    }
}

impl<P, M, F, const N: usize, const C: usize> Assemble<P, M, F, N, C> for Live<P, M, F, N, C>
where
    P: Fetch<ParamSnapshot<N>>,
    M: Publish<Report<C>>,
    F: Push<Fault>,
{
    fn assemble(mut params: P, meters: M, mut faults: F, rate: SampleRate) -> Self {
        let (snap, _) = params.latest();
        let first = if snap.rate == rate {
            *snap
        } else {
            faults.push(Fault::RateMismatch);
            ParamSnapshot::flat(rate, &ProtectSettings::unknown_device())
        };
        Self {
            params,
            meters,
            faults,
            chain: Chain::build(&first),
            dry: Chunk::SILENT,
            report: Report::quiet(first.generation),
            rate,
        }
    }
}

impl<P, M, F, const N: usize, const C: usize> Live<P, M, F, N, C>
where
    P: Fetch<ParamSnapshot<N>>,
    M: Publish<Report<C>>,
    F: Push<Fault>,
{
    /// Takes the newest snapshot, if there is a new one for this rate.
    fn take_params(&mut self) {
        let (snap, fresh) = self.params.latest();
        if !fresh || snap.generation == self.report.generation {
            return;
        }
        if snap.rate != self.rate {
            self.faults.push(Fault::RateMismatch);
            return;
        }
        let snap = *snap;
        self.chain.apply(&snap);
        self.report.generation = snap.generation;
    }

    /// Processes one well-formed block, chunk by chunk.
    fn run_block(&mut self, block: &mut Block<'_>) {
        let len = usize::try_from(block.len.0).unwrap_or(0);
        let mut start = 0;
        while start < len {
            let n = self.dry.load(block, start);
            if n == 0 {
                break;
            }
            fold_peaks(&self.dry, &mut self.report.peak_in);
            let mut chunk = self.dry;
            self.chain.run(&mut chunk);
            if let Some(fault) = self.chain.protect.sanitizer.inspect(&chunk) {
                // Pass the input through (anything non-finite in it silenced),
                // and start the chain afresh.
                self.faults.push(fault);
                self.chain.reset();
                self.report.passthrough = true;
                chunk = self.dry;
                for x in chunk.lanes.iter_mut().flatten() {
                    if !x.is_finite() {
                        *x = 0.0;
                    }
                }
            }
            fold_peaks(&chunk, &mut self.report.peak_out);
            chunk.store(block, start);
            start += n;
        }
    }
}

impl<P, M, F, const N: usize, const C: usize> Processor for Live<P, M, F, N, C>
where
    P: Fetch<ParamSnapshot<N>>,
    M: Publish<Report<C>>,
    F: Push<Fault>,
{
    fn process(&mut self, block: &mut Block<'_>) {
        self.take_params();
        self.report.passthrough = false;
        self.report.peak_in = [LinearGain::ZERO; C];
        self.report.peak_out = [LinearGain::ZERO; C];
        if usize::from(block.channels) != C {
            self.faults.push(Fault::ChannelMismatch);
            self.report.passthrough = true;
        } else if !block.is_well_formed() {
            self.faults.push(Fault::BlockShape);
            self.report.passthrough = true;
        } else {
            self.run_block(block);
        }
        self.report.frames = self.report.frames.wrapping_add(u64::from(block.len.0));
        let [ceiling, limiter, long_term] = self.chain.protect.gains();
        self.report.ceiling = LinearGain(ceiling);
        self.report.limiter = LinearGain(limiter);
        self.report.long_term = LinearGain(long_term);
        self.meters.publish(self.report);
    }

    fn latency(&self) -> Samples {
        self.chain.latency()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{CHUNK, Frames};
    use crate::equalizer::{Eq31, Tune};
    use crate::filter::FilterKind;
    use crate::params::{Draft, Seal, Transition};
    use crate::protect::Protect;
    use crate::section::tests::{Lcg, band};
    use crate::smooth::{GLIDE, Ramp};
    use crate::units::{Dbfs, Decibels, Rate, Seconds};
    use skyeq_rt::cell::{Latest, LatestCell, Reader, Writer};
    use skyeq_rt::ring::{Pop, Ring, RingReader, RingWriter, SpscRing};

    const RATE: SampleRate = SampleRate::Hz48000;

    type Snap = ParamSnapshot<31>;
    type Proc<'a> = Live<
        Reader<&'a LatestCell<Snap>>,
        Writer<&'a LatestCell<Report<2>>>,
        RingWriter<&'a SpscRing<Fault, FAULT_RING>>,
        31,
        2,
    >;

    /// The three links, as the engine will hold them.
    struct Rig {
        params: LatestCell<Snap>,
        meters: LatestCell<Report<2>>,
        faults: SpscRing<Fault, FAULT_RING>,
    }

    struct Open<'a> {
        settings: Writer<&'a LatestCell<Snap>>,
        eq: Proc<'a>,
        meters: Reader<&'a LatestCell<Report<2>>>,
        faults: RingReader<&'a SpscRing<Fault, FAULT_RING>>,
    }

    impl Rig {
        fn new(first: &Snap) -> Self {
            let report = Report::quiet(0);
            Self {
                params: LatestCell::new(*first),
                meters: LatestCell::new(report),
                faults: SpscRing::new(Fault::NonFinite),
            }
        }

        fn open(&self) -> Open<'_> {
            let (settings, params) = LatestCell::split(&self.params).unwrap();
            let (meters_in, meters) = LatestCell::split(&self.meters).unwrap();
            let (faults_in, faults) = SpscRing::split(&self.faults).unwrap();
            Open {
                settings,
                eq: Live::assemble(params, meters_in, faults_in, RATE),
                meters,
                faults,
            }
        }
    }

    fn snap(
        bands: &[(FilterKind, f64, f64, f64)],
        transition: Transition,
        generation: u64,
    ) -> Snap {
        let mut draft = Draft::<31>::FLAT;
        for (b, &(kind, f, db, q)) in draft.bands.iter_mut().zip(bands) {
            *b = Some(band(kind, f, db, q));
        }
        draft.transition = transition;
        // A device that allows +12 dB, so these tests see the curves as set.
        let protect =
            ProtectSettings::try_new(None, Decibels(12.0), Dbfs(-3.0), Seconds(60.0)).unwrap();
        ParamSnapshot::seal(&draft, RATE, &protect, generation).unwrap()
    }

    /// A 31-band graphic curve with `db_at(band)` dB at each band.
    fn curve(generation: u64, transition: Transition, db_at: impl Fn(f64) -> f64) -> Snap {
        let bands: Vec<_> = (0..31_u32)
            .map(|k| {
                let k = f64::from(k);
                let f = 20.0 * 1000.0_f64.powf((k + 0.5) / 31.0);
                (FilterKind::Bell, f, db_at(k), 4.3)
            })
            .collect();
        snap(&bands, transition, generation)
    }

    /// A 31-band graphic curve, ±6 dB.
    fn graphic(generation: u64) -> Snap {
        curve(generation, Transition::Crossfade, |k| 6.0 * (k * 0.7).sin())
    }

    /// FNV-1a over the bits of `samples`.
    fn fingerprint(samples: &[f32]) -> u64 {
        samples.iter().fold(0xcbf2_9ce4_8422_2325, |hash, x| {
            x.to_bits().to_le_bytes().iter().fold(hash, |h, b| {
                (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
            })
        })
    }

    /// The fingerprint of [`the_chain_sounds_as_it_did_bit_for_bit`]'s
    /// output, recorded from version 0.3's chain.
    const SOUND_OF_0_3: u64 = 0xcb21_ade2_3b78_a72c;

    /// The same for the swelling input, recorded from a chain proved
    /// identical to 0.3's by [`SOUND_OF_0_3`].
    const SWELL_OF_0_3: u64 = 0xa18e_4d77_b3b5_3e19;

    #[expect(
        clippy::cast_possible_truncation,
        reason = "test signal to the host's f32"
    )]
    fn stereo_noise(frames: usize, amp: f64, seed: u64) -> Vec<f32> {
        let mut n = Lcg(seed);
        (0..frames * 2).map(|_| (amp * n.next()) as f32).collect()
    }

    /// Plays interleaved stereo `audio` through `eq` in blocks cycling
    /// through `sizes`; returns the output and the last report.
    fn play(open: &mut Open<'_>, audio: &[f32], sizes: &[usize]) -> Vec<f32> {
        let mut out = audio.to_vec();
        let total = out.len() / 2;
        let (mut at, mut k) = (0, 0);
        while at < total {
            let n = sizes[k % sizes.len()].min(total - at);
            k += 1;
            let mut block = Block {
                frames: Frames::Interleaved(&mut out[at * 2..(at + n) * 2]),
                channels: 2,
                len: Samples(u32::try_from(n).unwrap()),
            };
            open.eq.process(&mut block);
            at += n;
        }
        out
    }

    #[test]
    fn any_block_size_gives_bit_identical_output() {
        // Hot input through a 31-band curve: every stage, limiter included, acts.
        let input = stereo_noise(9_600, 1.5, 21);
        let mut reference = None;
        for sizes in [
            &[9_600][..],
            &[1],
            &[127],
            &[128],
            &[129, 64, 1000, 3],
            &[4096],
        ] {
            let rig = Rig::new(&graphic(1));
            let mut open = rig.open();
            let out = play(&mut open, &input, sizes);
            let bits: Vec<u32> = out.iter().map(|x| x.to_bits()).collect();
            match &reference {
                None => reference = Some(bits),
                Some(r) => assert!(*r == bits, "block sizes {sizes:?} changed the output"),
            }
            let (report, _) = open.meters.latest();
            assert_eq!(report.frames, 9_600);
            assert!(report.limiter.0 < 1.0, "the limiter acted on this input");
        }
    }

    #[test]
    fn the_chain_sounds_as_it_did_bit_for_bit() {
        let (hot, limited) = through_changes(&stereo_noise(48_000, 1.5, 34));
        assert!(limited, "the limiter acted");
        let print = fingerprint(&hot);
        assert_eq!(print, SOUND_OF_0_3, "the output changed: {print:#018x}");
        let swell = swelling_noise(48_000);
        let (out, _) = through_changes(&swell);
        assert!(
            out.iter().zip(&swell).any(|(y, x)| (y - x).abs() > 0.5),
            "the limiter acted on the loud swells"
        );
        let print = fingerprint(&out);
        assert_eq!(print, SWELL_OF_0_3, "the output changed: {print:#018x}");
    }

    /// One second of noise whose level swells from very quiet (−34 dBFS)
    /// to very loud (+3.5 dBFS) and back, four times: the limiter keeps
    /// starting and stopping.
    fn swelling_noise(frames: usize) -> Vec<f32> {
        let noise = stereo_noise(frames, 1.0, 55);
        (0_u32..)
            .zip(noise)
            .map(|(i, x)| {
                let t = f64::from(i / 2) / RATE.hz();
                let swell = (4.0 * core::f64::consts::PI * t).sin();
                let level = 0.02 + 1.48 * swell * swell;
                #[expect(clippy::cast_possible_truncation, reason = "test signal")]
                let y = (f64::from(x) * level) as f32;
                y
            })
            .collect()
    }

    /// Plays `input` (48 000 frames) through crossfades, a glide and a
    /// crossfade that arrives mid-fade, in odd block sizes. Returns the
    /// output and whether the limiter was acting at the end.
    fn through_changes(input: &[f32]) -> (Vec<f32>, bool) {
        let rig = Rig::new(&graphic(1));
        let mut open = rig.open();
        let steps = vec![
            (9_600, None),
            (
                9_600,
                Some(curve(2, Transition::Crossfade, |k| 5.0 * (k * 0.4).cos())),
            ),
            (
                4_800,
                Some(curve(3, Transition::Glide, |k| 3.0 * (k * 0.9).sin())),
            ),
            (
                1_200,
                Some(curve(4, Transition::Crossfade, |k| -4.0 * (k * 0.3).sin())),
            ),
            (
                12_800,
                Some(curve(5, Transition::Crossfade, |k| 6.0 * (k * 0.5).cos())),
            ),
            (10_000, Some(graphic(6))),
        ];
        let mut out = Vec::new();
        let mut at = 0;
        for (frames, next) in steps {
            if let Some(next) = next {
                open.settings.publish(next);
            }
            out.extend(play(
                &mut open,
                &input[2 * at..2 * (at + frames)],
                &[256, 100, 512],
            ));
            at += frames;
        }
        assert_eq!(at, 48_000);
        let limited = open.meters.latest().0.limiter.0 < 1.0;
        (out, limited)
    }

    #[test]
    fn a_fault_passes_the_input_through_and_the_chain_recovers() {
        let rig = Rig::new(&graphic(1));
        let mut open = rig.open();
        let mut input = stereo_noise(4 * 256, 0.2, 3);
        input[2 * 300] = f32::NAN;
        input[2 * 301 + 1] = f32::INFINITY;
        let mut out = Vec::new();
        let mut through = Vec::new();
        for block in input.chunks(512) {
            out.extend(play(&mut open, block, &[256]));
            through.push(open.meters.latest().0.passthrough);
        }
        assert!(
            out.iter().all(|x| x.is_finite()),
            "nothing non-finite leaves SkyEQ"
        );
        assert_eq!(open.faults.pop(), Some(Fault::NonFinite));
        assert_eq!(
            through,
            [false, true, false, false],
            "only the faulty block passes through"
        );
    }

    #[test]
    fn wrong_channels_wrong_shape_and_wrong_rate_are_refused() {
        let rig = Rig::new(&graphic(1));
        let mut open = rig.open();
        let mut mono = vec![0.25_f32; 64];
        let mut block = Block {
            frames: Frames::Interleaved(&mut mono),
            channels: 1,
            len: Samples(64),
        };
        open.eq.process(&mut block);
        assert!(
            mono.iter().all(|x| x.to_bits() == 0.25_f32.to_bits()),
            "untouched"
        );
        assert_eq!(open.faults.pop(), Some(Fault::ChannelMismatch));

        let mut short = vec![0.25_f32; 63];
        let mut block = Block {
            frames: Frames::Interleaved(&mut short),
            channels: 2,
            len: Samples(32),
        };
        open.eq.process(&mut block);
        assert_eq!(open.faults.pop(), Some(Fault::BlockShape));

        let mut other = graphic(2);
        other.rate = SampleRate::Hz44100;
        open.settings.publish(other);
        play(&mut open, &[0.0; 128], &[64]);
        assert_eq!(open.faults.pop(), Some(Fault::RateMismatch));
        assert_eq!(
            open.meters.latest().0.generation,
            1,
            "the 44.1 kHz snapshot was ignored"
        );
    }

    /// Largest |second difference| of channel 0 over `range` of interleaved
    /// `audio`: steady for a clean sine (a·ω²), large at a click.
    fn roughness(audio: &[f32], range: core::ops::Range<usize>) -> f64 {
        let left: Vec<f64> = audio.iter().step_by(2).map(|x| f64::from(*x)).collect();
        left[range]
            .windows(3)
            .map(|w| (w[0] - 2.0 * w[1] + w[2]).abs())
            .fold(0.0, f64::max)
    }

    #[test]
    fn preset_changes_and_glides_are_click_free() {
        // A 1 kHz sine, then +9 dB at 1 kHz arrives: the level rises ×2.8.
        let w = 2.0 * core::f64::consts::PI * 1000.0 / RATE.hz();
        #[expect(clippy::cast_possible_truncation, reason = "test signal")]
        let sine: Vec<f32> = (0..2 * 9_600_u32)
            .map(|i| (0.2 * (w * f64::from(i / 2)).sin()) as f32)
            .collect();
        let boost = [(FilterKind::Bell, 1000.0, 9.0, 1.0)];
        // A sine of amplitude a has |second difference| = a·ω²·(1 + ε).
        let smooth_limit = 0.2 * 2.818 * w * w * 1.02;
        for transition in [Transition::Crossfade, Transition::Glide] {
            let rig = Rig::new(&snap(&[], Transition::Crossfade, 1));
            let mut open = rig.open();
            let mut out = play(&mut open, &sine[..9_600], &[256]);
            open.settings.publish(snap(&boost, transition, 2));
            out.extend(play(&mut open, &sine[9_600..], &[256]));
            let r = roughness(&out, 4_000..9_600);
            assert!(
                r <= smooth_limit,
                "{transition:?}: roughness {r:.5} > {smooth_limit:.5}"
            );
        }
        // The same change as a jump does click, so the test can see one.
        let mut eq = Eq31::FLAT;
        let mut jumped = Vec::new();
        for (k, part) in sine.chunks(2 * CHUNK).enumerate() {
            if k == 30 {
                let s = snap(&boost, Transition::Glide, 2);
                eq.tune(&s.coeffs, s.gain, Ramp::Jump);
            }
            let mut c = Chunk::<2>::SILENT;
            c.len = part.len() / 2;
            for (i, f) in part.chunks(2).enumerate() {
                c.lanes[0][i] = f64::from(f[0]);
                c.lanes[1][i] = f64::from(f[1]);
            }
            eq.run(&mut c);
            #[expect(clippy::cast_possible_truncation, reason = "test signal")]
            jumped.extend(c.lanes[0][..c.len].iter().flat_map(|y| [*y as f32, 0.0]));
        }
        let r = roughness(&jumped, 3_000..5_000);
        assert!(
            r > 1.3 * smooth_limit,
            "a jump must show as a click: {r:.5}"
        );
        assert_eq!(RATE.frames(GLIDE), Samples(960));
    }

    #[test]
    fn timing_31_bands_stereo_at_48_khz() {
        let rig = Rig::new(&graphic(1));
        let mut open = rig.open();
        let input = stereo_noise(48_000 * 10, 0.5, 8);
        let mut audio = input;
        let mut worst = 0.0_f64;
        let started = std::time::Instant::now();
        for block in audio.chunks_mut(2 * 256) {
            let t = std::time::Instant::now();
            let mut b = Block {
                frames: Frames::Interleaved(block),
                channels: 2,
                len: Samples(256),
            };
            open.eq.process(&mut b);
            worst = worst.max(t.elapsed().as_secs_f64());
        }
        let load = started.elapsed().as_secs_f64() / 10.0 * 100.0;
        let block_ms = 256.0 / 48.0;
        let worst_pct = worst * 1000.0 / block_ms * 100.0;
        let build = if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        };
        eprintln!(
            "timing ({build}): 31 bands × 2 halves, stereo, 48 kHz: {load:.2} % of one core; \
             worst 256-frame block {worst_pct:.1} % of its {block_ms:.2} ms"
        );
        if !cfg!(debug_assertions) {
            assert!(load < 10.0, "average load {load:.2} %");
        }
    }

    #[test]
    #[ignore = "a measurement: run by hand in release"]
    fn timing_by_stage() {
        let first = graphic(1);
        let mut half = Eq31::FLAT;
        half.tune(&first.coeffs, first.gain, Ramp::Jump);
        let mut protect = Protect::<2>::new(&first);
        let mut chain = <Chain<31, 2> as Build<31, 2>>::build(&first);
        let mut source = Chunk::<2>::SILENT;
        source.len = CHUNK;
        for (i, f) in stereo_noise(CHUNK, 0.5, 9).chunks(2).enumerate() {
            source.lanes[0][i] = f64::from(f[0]);
            source.lanes[1][i] = f64::from(f[1]);
        }
        let seconds = 10.0;
        let time = |stage: &mut dyn Stage<2>| {
            let mut busy = std::time::Duration::ZERO;
            for _ in 0..48_000 * 10 / CHUNK {
                let mut chunk = source;
                let t = std::time::Instant::now();
                stage.run(&mut chunk);
                busy += t.elapsed();
            }
            busy.as_secs_f64() / seconds * 100.0
        };
        let all_on = crate::layers::LayerDraft {
            bass: Some(crate::layers::VirtualBass {
                corner: crate::units::Hertz(120.0),
                amount: crate::units::Percent(100.0),
            }),
            dynamics: crate::units::Percent(100.0),
            stereo: crate::layers::StereoImage::Width(crate::units::Percent(150.0)),
        };
        let mut layers = crate::layers::Layers::<2>::new(
            &crate::layers::LayerSettings::design(&all_on, SampleRate::Hz48000).unwrap(),
        );
        let half = time(&mut half);
        let protect = time(&mut protect);
        let chain = time(&mut chain);
        let layers = time(&mut layers);
        eprintln!(
            "% of one core, stereo at 48 kHz: one EQ half {half:.2} · Protect {protect:.2} · \
             the whole chain (two halves, crossfade, Protect) {chain:.2} · \
             every layer on {layers:.2}"
        );
    }
}
