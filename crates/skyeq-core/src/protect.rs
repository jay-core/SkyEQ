//! Protect: the always-on output stage (concept card P1-5).
//!
//! Six steps, in this order, after everything else:
//!
//! | # | Step | Type | Holds |
//! |---|---|---|---|
//! | 1 | Subsonic / DC blocker | [`Cascade`] at [`SUBSONIC`] | no energy below 15 Hz |
//! | 2 | Floor guard | [`Cascade`] at the device floor | no boost below what the speaker can play; unity when the floor is off |
//! | 3 | Boost ceiling | [`Smoother`] | total boost ≤ the device's maximum |
//! | 4 | True-peak limiter | [`TruePeakLimiter`] | output ≤ [`TRUE_PEAK_CEILING`] (−1 dBTP) |
//! | 5 | Long-term guard | [`LongTermGuard`] | average level ≤ the device's long-term limit |
//! | 6 | Sanitizer | [`Sanitizer`] | no NaN, infinity or denormal leaves SkyEQ |
//!
//! Steps 3–5 only ever **lower** the gain, so no later step can undo an
//! earlier one's limit. Every setting comes from the device profile and is
//! bounded by the constants below.
//!
//! ## How the limiter keeps its promise
//!
//! For every frame the limiter estimates the highest point of the waveform
//! between this sample and the next (4× oversampling) and works out the gain
//! that would bring it to the threshold. That gain is held as a **minimum over
//! the look-ahead window**, released slowly, then **averaged** over the window.
//! The audio is delayed so that the averaged gain reaching each sample is no
//! larger than the gain needed by the waveform on both sides of it: the
//! attack is a smooth 2 ms ramp, with no step and no overshoot. The threshold
//! sits [`TP_MARGIN`] below the ceiling to cover the interpolator's own error,
//! and a hard clamp at the ceiling backs it up.

use crate::block::{CHUNK, Chunk};
use crate::equalizer::{Cascade, run_lanes};
use crate::filter::{BandDesign, BandSpec, Coeffs, FilterKind, Matched, UNITY};
use crate::params::ParamSnapshot;
use crate::processor::Fault;
use crate::section::{Glide, Svf, flush};
use crate::smooth::{GLIDE, Ramp, Smooth, Smoother};
use crate::stage::Stage;
use crate::units::{
    Dbfs, Decibels, Hertz, Q, Rate, SampleRate, Samples, Seconds, Unit, UnitError, validate,
};

/// Step 1: the subsonic high-pass corner. 4th order (two sections).
pub const SUBSONIC: Hertz = Hertz(15.0);

/// Lowest speaker floor a profile may set.
pub const FLOOR_MIN: Hertz = Hertz(20.0);

/// Highest speaker floor a profile may set.
pub const FLOOR_MAX: Hertz = Hertz(300.0);

/// No device profile may allow more boost than this.
pub const MAX_BOOST_LIMIT: Decibels = Decibels(12.0);

/// An unknown device's maximum boost.
pub const UNKNOWN_MAX_BOOST: Decibels = Decibels(6.0);

/// An unknown device's long-term guard level.
pub const UNKNOWN_LONG_TERM_LEVEL: Dbfs = Dbfs(-10.0);

/// An unknown device's long-term guard window.
pub const UNKNOWN_LONG_TERM_WINDOW: Seconds = Seconds(60.0);

/// Step 4: the output never exceeds this true-peak level.
pub const TRUE_PEAK_CEILING: Dbfs = Dbfs(-1.0);

/// Step 4: the limiter aims this far below [`TRUE_PEAK_CEILING`], to cover
/// the 4× interpolator's under-reading of peaks between samples (measured in
/// the tests below).
pub const TP_MARGIN: Decibels = Decibels(0.3);

/// Step 4: peaks are detected at this multiple of the sample rate, so
/// inter-sample peaks count (as in ITU-R BS.1770, which uses 4×). 8× with
/// 32 taps per phase under-reads a peak by at most 0.24 dB for content up to
/// 20 kHz at 44.1 kHz; 4× with 12 taps (BS.1770's size) needs 5 dB.
pub const OVERSAMPLE: usize = 8;

/// Step 4: taps per phase of the polyphase interpolator.
pub const INTERP_TAPS: usize = 32;

/// Step 4: the limiter's fixed look-ahead. Protect's whole latency is this
/// plus about half the interpolator ([`INTERP_TAPS`]` / 2 − 1` frames).
pub const LOOKAHEAD: Seconds = Seconds(0.002);

/// Step 4: how fast the limiter lets go after a peak (time constant).
pub const RELEASE: Seconds = Seconds(0.080);

/// Step 4: delay-line length, enough for [`LOOKAHEAD`] at 384 kHz (768
/// frames) plus the interpolator's delay, rounded up to a power of two.
pub const LOOKAHEAD_FRAMES_MAX: usize = 1024;

/// Index mask for the limiter's power-of-two buffers.
const MASK: usize = LOOKAHEAD_FRAMES_MAX - 1;

/// Frames between the newest input and the centre of the interpolator.
const INTERP_DELAY: usize = INTERP_TAPS / 2;

const _: () = assert!(LOOKAHEAD_FRAMES_MAX.is_power_of_two());
const _: () = assert!(
    768 + INTERP_DELAY < LOOKAHEAD_FRAMES_MAX,
    "delay fits at 384 kHz"
);

/// The two Q values of a 4th-order Butterworth high-pass:
/// `1 / (2·cos(π/8))` and `1 / (2·cos(3π/8))`.
pub(crate) const BUTTERWORTH_4: [f64; 2] = [0.541_196_100_146_197, 1.306_562_964_876_376_6];

/// Step 5 settings: the level the average may not exceed, and the window it
/// is averaged over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LongTerm {
    /// Highest allowed RMS level.
    pub(crate) level: Dbfs,
    /// Averaging window (seconds to minutes).
    pub(crate) window: Seconds,
}

/// Protect's settings, from the device profile. Only [`Configure`] makes
/// one, so every value is within the bounds above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProtectSettings {
    /// Speaker floor; `None` = off.
    pub(crate) floor: Option<Hertz>,
    /// Highest total boost allowed.
    pub(crate) max_boost: Decibels,
    /// Long-term guard.
    pub(crate) long_term: LongTerm,
}

/// Making [`ProtectSettings`].
pub trait Configure: Sized {
    /// Validates a profile's protection values.
    ///
    /// # Errors
    /// [`UnitError::OutOfRange`] if the floor is outside
    /// [`FLOOR_MIN`]`..=`[`FLOOR_MAX`], the boost outside 0 dB …
    /// [`MAX_BOOST_LIMIT`], the long-term level above 0 dBFS, or its window
    /// outside 1 s … 10 min.
    fn try_new(
        floor: Option<Hertz>,
        max_boost: Decibels,
        long_term_level: Dbfs,
        long_term_window: Seconds,
    ) -> Result<Self, UnitError>;

    /// The settings for an unknown device: no floor, +6 dB maximum boost,
    /// long-term guard at −10 dBFS over 60 s.
    fn unknown_device() -> Self;
}

/// Phases 1 … OVERSAMPLE − 1 of the interpolator, stored tap by tap (row
/// `i` holds tap `i` of every phase) so all phases advance together; phase 0
/// is the sample itself.
type Interp = [[f64; OVERSAMPLE - 1]; INTERP_TAPS];

/// Step 4: look-ahead limiter on the oversampled ([`OVERSAMPLE`]) peak.
#[derive(Clone, Copy, Debug)]
pub struct TruePeakLimiter<const C: usize> {
    /// Delay lines, one per channel.
    pub(crate) delay: [[f64; LOOKAHEAD_FRAMES_MAX]; C],
    /// Write position in the delay lines and the hold and average buffers.
    pub(crate) write: usize,
    /// Look-ahead in frames at the current rate (`A`: the averaging length).
    pub(crate) lookahead: usize,
    /// Audio delay in frames: `A + INTERP_TAPS/2 − 1`.
    pub(crate) latency: usize,
    /// Interpolator history, one per channel: every sample is written twice,
    /// [`INTERP_TAPS`] apart, so the latest [`INTERP_TAPS`] samples always
    /// sit in order, oldest first, at `history_at + 1` without moving any.
    pub(crate) history: [[f64; 2 * INTERP_TAPS]; C],
    /// Where the next sample is written in `history` (`0 … INTERP_TAPS − 1`).
    pub(crate) history_at: usize,
    /// The interpolator.
    pub(crate) taps: Interp,
    /// Sliding minimum over `A + 1` frames: values (a monotonic queue).
    pub(crate) hold_val: [f64; LOOKAHEAD_FRAMES_MAX],
    /// Sliding minimum: the frame each value was needed at.
    pub(crate) hold_at: [u32; LOOKAHEAD_FRAMES_MAX],
    /// Sliding minimum: first entry and entry count.
    pub(crate) hold_head: usize,
    /// Sliding minimum: entry count.
    pub(crate) hold_len: usize,
    /// Frame counter for the sliding minimum (wraps).
    pub(crate) clock: u32,
    /// The held gain after the slow release.
    pub(crate) released: f64,
    /// Per-frame release step towards the held gain.
    pub(crate) release: f64,
    /// The last `A` released gains, for the moving average.
    pub(crate) recent: [f64; LOOKAHEAD_FRAMES_MAX],
    /// Next slot of `recent` (cycles through `0 … A − 1`).
    pub(crate) recent_at: usize,
    /// Running sum of `recent`.
    pub(crate) sum: f64,
    /// Peak level the limiter aims for (ceiling minus margin), linear.
    pub(crate) threshold: f64,
    /// A sample at most this loud can never lift the interpolated peak above
    /// `threshold`: `threshold` over the interpolator's largest gain, with
    /// [`QUIET_MARGIN`] to spare.
    pub(crate) quiet: f64,
    /// Samples in the channels' windows louder than `quiet`, or not numbers.
    /// While there are none the limiter needs no reduction, so the peak is
    /// not computed: the gain is the same as if it were.
    pub(crate) loud: usize,
    /// The ceiling itself, linear: the hard clamp.
    pub(crate) ceiling: f64,
    /// Gain now applied (≤ 1), shared by all channels so the image holds.
    pub(crate) gain: f64,
}

/// Step 5: a slow RMS limiter.
#[derive(Clone, Copy, Debug)]
pub struct LongTermGuard<const C: usize> {
    /// Running mean square, per channel.
    pub(crate) power: [f64; C],
    /// Gain now applied (≤ 1), gliding.
    pub(crate) gain: Smoother<1>,
    /// Per-frame weight of the newest sample in the running mean.
    pub(crate) alpha: f64,
    /// The highest allowed mean square.
    pub(crate) limit: f64,
}

/// Step 6: checks the output for NaN, infinity and denormals.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sanitizer {
    /// Faults seen since the stream started.
    pub(crate) faults: u32,
}

/// The whole stage for `C` channels. It has no "off" setting.
#[derive(Clone, Copy, Debug)]
pub struct Protect<const C: usize> {
    /// Step 1.
    pub(crate) subsonic: [Cascade<Svf, 2>; C],
    /// Step 2.
    pub(crate) floor: [Cascade<Svf, 2>; C],
    /// Step 3.
    pub(crate) ceiling: Smoother<1>,
    /// Step 4.
    pub(crate) limiter: TruePeakLimiter<C>,
    /// Step 5.
    pub(crate) long_term: LongTermGuard<C>,
    /// Step 6.
    pub(crate) sanitizer: Sanitizer,
    /// The 20 ms glide at the stream's rate.
    pub(crate) glide: Samples,
}

/// What the sanitizer found in one chunk.
pub trait Inspect<const C: usize> {
    /// `None` if every sample is a normal finite number, otherwise the first
    /// fault found. The caller then outputs the dry input instead.
    fn inspect(&mut self, chunk: &Chunk<C>) -> Option<Fault>;
}

impl Configure for ProtectSettings {
    fn try_new(
        floor: Option<Hertz>,
        max_boost: Decibels,
        long_term_level: Dbfs,
        long_term_window: Seconds,
    ) -> Result<Self, UnitError> {
        if let Some(f) = floor {
            validate(f.0, Hertz::NAME, FLOOR_MIN.0, FLOOR_MAX.0)?;
        }
        validate(max_boost.0, Decibels::NAME, 0.0, MAX_BOOST_LIMIT.0)?;
        validate(long_term_level.0, Dbfs::NAME, Dbfs::MIN, 0.0)?;
        validate(long_term_window.0, Seconds::NAME, 1.0, 600.0)?;
        Ok(Self {
            floor,
            max_boost,
            long_term: LongTerm {
                level: long_term_level,
                window: long_term_window,
            },
        })
    }

    fn unknown_device() -> Self {
        Self {
            floor: None,
            max_boost: UNKNOWN_MAX_BOOST,
            long_term: LongTerm {
                level: UNKNOWN_LONG_TERM_LEVEL,
                window: UNKNOWN_LONG_TERM_WINDOW,
            },
        }
    }
}

/// The two sections of a 4th-order Butterworth high-pass at `corner`.
/// Unity if the corner is too close to Nyquist (never, for 15–300 Hz).
pub(crate) fn high_pass_pair(corner: Hertz, rate: SampleRate) -> [Coeffs; 2] {
    BUTTERWORTH_4.map(|q| {
        let spec = BandSpec {
            kind: FilterKind::HighPass,
            freq: corner,
            gain: Decibels::ZERO,
            q: Q(q),
        };
        Matched::design(&spec, rate).unwrap_or(UNITY)
    })
}

/// `sin(πx)/(πx)`.
fn sinc(x: f64) -> f64 {
    if x == 0.0 {
        1.0
    } else {
        let px = core::f64::consts::PI * x;
        libm::sin(px) / px
    }
}

/// The zeroth-order modified Bessel function (power series; 30 terms reach
/// full `f64` precision for the arguments used here).
fn bessel_i0(x: f64) -> f64 {
    let quarter_x2 = 0.25 * x * x;
    let (mut term, mut sum) = (1.0, 1.0);
    for k in 1..30_u32 {
        let k = f64::from(k);
        term *= quarter_x2 / (k * k);
        sum += term;
    }
    sum
}

/// Kaiser window shape of the interpolator. Chosen with the tests below:
/// it gives the smallest under-reading of inter-sample peaks up to 20 kHz.
const KAISER_BETA: f64 = 3.0;

/// The Kaiser window at `u` in −1 … 1.
fn kaiser(u: f64) -> f64 {
    let inside = (1.0 - u * u).max(0.0);
    bessel_i0(KAISER_BETA * libm::sqrt(inside)) / bessel_i0(KAISER_BETA)
}

/// The interpolator: for phase `k`, the waveform at `q + k/OVERSAMPLE` from
/// the samples `q − 15 … q + 16`. Windowed sinc, each phase scaled to unity
/// gain at DC.
fn interpolator() -> Interp {
    let mut phases = [[0.0; INTERP_TAPS]; OVERSAMPLE - 1];
    let as_f64 = |n: usize| f64::from(u16::try_from(n).unwrap_or(0));
    let half_span = as_f64(INTERP_DELAY);
    let centre = as_f64(INTERP_DELAY - 1);
    for (k, phase) in (1_u32..).zip(phases.iter_mut()) {
        let frac = f64::from(k) / as_f64(OVERSAMPLE);
        for (i, c) in (0_u32..).zip(phase.iter_mut()) {
            // Distance from tap i (sample q − 15 + i) to the point q + frac.
            let d = frac + centre - f64::from(i);
            *c = sinc(d) * kaiser(d / half_span);
        }
        let dc: f64 = phase.iter().sum();
        for c in phase.iter_mut() {
            *c /= dc;
        }
    }
    let mut taps = [[0.0; OVERSAMPLE - 1]; INTERP_TAPS];
    for (p, phase) in phases.iter().enumerate() {
        for (row, c) in taps.iter_mut().zip(phase) {
            if let Some(t) = row.get_mut(p) {
                *t = *c;
            }
        }
    }
    taps
}

/// The highest absolute value of the waveform from the window's sample `q`
/// to `q + 1`, both ends included. `window` is the latest [`INTERP_TAPS`]
/// samples, oldest first. Each phase adds its products in tap order, so the
/// phases can run side by side and each sum is the same as on its own.
fn interval_peak(window: &[f64], taps: &Interp) -> f64 {
    let at_sample = window
        .iter()
        .skip(INTERP_DELAY - 1)
        .take(2)
        .fold(0.0_f64, |a, x| a.max(x.abs()));
    let mut sums = [-0.0_f64; OVERSAMPLE - 1];
    for (row, x) in taps.iter().zip(window) {
        for (sum, c) in sums.iter_mut().zip(row) {
            *sum += c * x;
        }
    }
    sums.iter().fold(at_sample, |peak, y| peak.max(y.abs()))
}

/// Margin on [`TruePeakLimiter::quiet`]: 10⁻⁹, far above the rounding a
/// 32-tap sum can add (about 4 × 10⁻¹⁵ of its size).
const QUIET_MARGIN: f64 = 1e-9;

/// The interpolator's largest gain: the biggest sum of absolute taps over
/// the phases, and at least 1 (the samples themselves). No value
/// [`interval_peak`] returns is above this times its window's loudest sample.
fn largest_gain(taps: &Interp) -> f64 {
    let mut sums = [0.0_f64; OVERSAMPLE - 1];
    for row in taps {
        for (sum, c) in sums.iter_mut().zip(row) {
            *sum += c.abs();
        }
    }
    sums.iter().fold(1.0, |a, s| a.max(*s))
}

/// `x` is louder than `quiet`, or not a number.
fn is_loud(x: f64, quiet: f64) -> bool {
    x.is_nan() || x.abs() > quiet
}

/// `10^(db/20)` for any `f64` (constants here are outside unit ranges).
fn db_to_linear(db: f64) -> f64 {
    libm::pow(10.0, db / 20.0)
}

/// `n` as `usize` (a sample count of a supported rate always fits).
fn frames(n: Samples) -> usize {
    usize::try_from(n.0).unwrap_or(LOOKAHEAD_FRAMES_MAX)
}

impl<const C: usize> TruePeakLimiter<C> {
    /// A limiter at rest for a stream at `rate`.
    pub(crate) fn new(rate: SampleRate) -> Self {
        let lookahead = frames(rate.frames(LOOKAHEAD)).clamp(1, LOOKAHEAD_FRAMES_MAX / 2);
        let release = 1.0 - libm::exp(-1.0 / (RELEASE.0 * rate.hz()));
        Self::at_rest(lookahead, &interpolator(), release)
    }

    /// Clears the audio state; the gain returns to 1.
    fn reset(&mut self) {
        *self = Self::at_rest(self.lookahead, &self.taps, self.release);
    }

    /// A limiter with cleared state, from its rate-derived constants: the
    /// one place both [`Self::new`] and [`Self::reset`] build it.
    fn at_rest(lookahead: usize, taps: &Interp, release: f64) -> Self {
        let ceiling = db_to_linear(TRUE_PEAK_CEILING.0);
        let threshold = ceiling * db_to_linear(-TP_MARGIN.0);
        Self {
            delay: [[0.0; LOOKAHEAD_FRAMES_MAX]; C],
            write: 0,
            lookahead,
            latency: lookahead + INTERP_DELAY - 1,
            history: [[0.0; 2 * INTERP_TAPS]; C],
            history_at: 0,
            taps: *taps,
            hold_val: [1.0; LOOKAHEAD_FRAMES_MAX],
            hold_at: [0; LOOKAHEAD_FRAMES_MAX],
            hold_head: 0,
            hold_len: 0,
            clock: 0,
            released: 1.0,
            release,
            recent: [1.0; LOOKAHEAD_FRAMES_MAX],
            recent_at: 0,
            sum: f64::from(u32::try_from(lookahead).unwrap_or(1)),
            threshold,
            quiet: threshold / (largest_gain(taps) * (1.0 + QUIET_MARGIN)),
            loud: 0,
            ceiling,
            gain: 1.0,
        }
    }

    /// The gain for the frame leaving the delay line, given the gain `need`
    /// that the newest interval asks for.
    fn envelope(&mut self, need: f64) -> f64 {
        let now = self.clock;
        self.clock = now.wrapping_add(1);
        // Sliding minimum over the last A + 1 needs (monotonic queue: values
        // rise from front to back, so the front is the minimum).
        while self.hold_len > 0 {
            let back = (self.hold_head + self.hold_len - 1) & MASK;
            if self.hold_val.get(back).is_some_and(|v| *v >= need) {
                self.hold_len -= 1;
            } else {
                break;
            }
        }
        let slot = (self.hold_head + self.hold_len) & MASK;
        if let (Some(v), Some(t)) = (self.hold_val.get_mut(slot), self.hold_at.get_mut(slot)) {
            *v = need;
            *t = now;
        }
        self.hold_len += 1;
        let window = u32::try_from(self.lookahead + 1).unwrap_or(1);
        while self.hold_len > 1
            && self
                .hold_at
                .get(self.hold_head)
                .is_some_and(|t| now.wrapping_sub(*t) >= window)
        {
            self.hold_head = (self.hold_head + 1) & MASK;
            self.hold_len -= 1;
        }
        let held = self.hold_val.get(self.hold_head).copied().unwrap_or(need);
        // Instant attack, slow release; never above the held value.
        self.released = if held <= self.released {
            held
        } else {
            self.released + (held - self.released) * self.release
        };
        // Moving average over A frames. The sum is recomputed once per lap,
        // so rounding never builds up.
        if let Some(old) = self.recent.get_mut(self.recent_at) {
            self.sum += self.released - *old;
            *old = self.released;
        }
        self.recent_at += 1;
        if self.recent_at >= self.lookahead {
            self.recent_at = 0;
            self.sum = self.recent.iter().take(self.lookahead).sum();
        }
        let a = f64::from(u32::try_from(self.lookahead).unwrap_or(1));
        (self.sum / a).min(1.0)
    }

    /// Limits one chunk in place.
    fn run(&mut self, chunk: &mut Chunk<C>) {
        for i in 0..chunk.len {
            let at = self.history_at;
            for ((lane, history), line) in chunk
                .lanes
                .iter()
                .zip(&mut self.history)
                .zip(&mut self.delay)
            {
                let x = lane.get(i).copied().unwrap_or(0.0);
                if history.get(at).is_some_and(|old| is_loud(*old, self.quiet)) {
                    self.loud = self.loud.saturating_sub(1);
                }
                if is_loud(x, self.quiet) {
                    self.loud += 1;
                }
                for slot in [at, at + INTERP_TAPS] {
                    if let Some(s) = history.get_mut(slot) {
                        *s = x;
                    }
                }
                if let Some(slot) = line.get_mut(self.write) {
                    *slot = x;
                }
            }
            self.history_at = (at + 1) % INTERP_TAPS;
            let peak = if self.loud == 0 {
                0.0
            } else {
                self.history.iter().fold(0.0_f64, |peak, history| {
                    let window = history.get(at + 1..=at + INTERP_TAPS).unwrap_or_default();
                    peak.max(interval_peak(window, &self.taps))
                })
            };
            let need = if peak > self.threshold {
                self.threshold / peak
            } else {
                1.0
            };
            self.gain = self.envelope(need);
            let read = (self.write + LOOKAHEAD_FRAMES_MAX - self.latency) & MASK;
            for (lane, line) in chunk.lanes.iter_mut().zip(&self.delay) {
                if let (Some(y), Some(d)) = (lane.get_mut(i), line.get(read)) {
                    *y = (d * self.gain).clamp(-self.ceiling, self.ceiling);
                }
            }
            self.write = (self.write + 1) & MASK;
        }
    }
}

impl<const C: usize> LongTermGuard<C> {
    /// A guard at rest.
    fn new(settings: LongTerm, rate: SampleRate) -> Self {
        let mut guard = Self {
            power: [0.0; C],
            gain: Smoother::at([1.0]),
            alpha: 0.0,
            limit: 0.0,
        };
        guard.configure(settings, rate);
        guard
    }

    /// Takes new settings; the running mean is kept.
    fn configure(&mut self, settings: LongTerm, rate: SampleRate) {
        self.alpha = 1.0 - libm::exp(-1.0 / (settings.window.0 * rate.hz()));
        self.limit = libm::pow(10.0, settings.level.0 / 10.0);
    }

    /// Applies the guard to one chunk. The gain for this chunk comes from the
    /// mean so far, gliding from the last chunk's: feed-forward, no loop.
    fn run(&mut self, chunk: &mut Chunk<C>) {
        let n = chunk.len;
        let loudest = self.power.iter().fold(0.0, |a: f64, p| a.max(*p));
        let target = if loudest > self.limit {
            libm::sqrt(self.limit / loudest)
        } else {
            1.0
        };
        let frames = Samples(u32::try_from(n).unwrap_or(0));
        self.gain.retarget([target], Ramp::Glide(frames));
        let mut gains = [0.0; CHUNK];
        for g in gains.iter_mut().take(n) {
            [*g] = self.gain.advance();
        }
        for (lane, power) in chunk.lanes.iter_mut().zip(&mut self.power) {
            for (x, g) in lane.iter_mut().zip(&gains).take(n) {
                *power += self.alpha * (*x * *x - *power);
                *x *= g;
            }
            flush(power);
        }
    }
}

impl<const C: usize> Protect<C> {
    /// Protect for the stream and device in `snap`, state cleared.
    pub(crate) fn new<const N: usize>(snap: &ParamSnapshot<N>) -> Self {
        let rate = snap.rate;
        let mut subsonic = Cascade::UNITY;
        subsonic.set(&high_pass_pair(SUBSONIC, rate));
        let mut floor = Cascade::UNITY;
        floor.set(&snap.floor);
        Self {
            subsonic: [subsonic; C],
            floor: [floor; C],
            ceiling: Smoother::at([snap.ceiling.0]),
            limiter: TruePeakLimiter::new(rate),
            long_term: LongTermGuard::new(snap.protect.long_term, rate),
            sanitizer: Sanitizer::default(),
            glide: rate.frames(GLIDE),
        }
    }

    /// Takes a newer snapshot's device settings; the boost ceiling glides to
    /// `ceiling` (the chain picks it: see [`Chain`](crate::chain::Chain)).
    pub(crate) fn retune<const N: usize>(&mut self, snap: &ParamSnapshot<N>, ceiling: f64) {
        for lane in &mut self.floor {
            for (s, c) in lane.sections.iter_mut().zip(&snap.floor) {
                s.glide_to(c, Ramp::Glide(self.glide));
            }
        }
        self.long_term.configure(snap.protect.long_term, snap.rate);
        self.retarget_ceiling(ceiling);
    }

    /// Glides the boost ceiling to `ceiling`.
    pub(crate) fn retarget_ceiling(&mut self, ceiling: f64) {
        self.ceiling.retarget([ceiling], Ramp::Glide(self.glide));
    }

    /// Where the boost ceiling is heading.
    pub(crate) fn ceiling_target(&self) -> f64 {
        let [t] = self.ceiling.target;
        t
    }

    /// The gains now applied by steps 3, 4 and 5 (1 = not acting).
    pub(crate) fn gains(&self) -> [f64; 3] {
        let [ceiling] = self.ceiling.value;
        let [long_term] = self.long_term.gain.value;
        [ceiling, self.limiter.gain, long_term]
    }
}

impl<const C: usize> Stage<C> for Protect<C> {
    fn run(&mut self, chunk: &mut Chunk<C>) {
        let n = chunk.len;
        run_lanes(&mut self.subsonic, chunk, |_, x| x);
        run_lanes(&mut self.floor, chunk, |_, x| x);
        let mut gains = [0.0; CHUNK];
        for g in gains.iter_mut().take(n) {
            [*g] = self.ceiling.advance();
        }
        for lane in &mut chunk.lanes {
            for (x, g) in lane.iter_mut().zip(&gains).take(n) {
                *x *= g;
            }
        }
        self.limiter.run(chunk);
        self.long_term.run(chunk);
    }

    fn reset(&mut self) {
        for lane in self.subsonic.iter_mut().chain(&mut self.floor) {
            lane.reset();
        }
        self.limiter.reset();
        self.long_term.power = [0.0; C];
        self.long_term.gain = Smoother::at([1.0]);
    }

    fn latency(&self) -> Samples {
        Samples(u32::try_from(self.limiter.latency).unwrap_or(0))
    }
}

impl<const C: usize> Inspect<C> for Sanitizer {
    fn inspect(&mut self, chunk: &Chunk<C>) -> Option<Fault> {
        let mut found = None;
        for x in chunk
            .lanes
            .iter()
            .flat_map(|lane| lane.iter().take(chunk.len))
        {
            if !x.is_finite() {
                found = Some(Fault::NonFinite);
                break;
            }
            if x.is_subnormal() {
                found.get_or_insert(Fault::Denormal);
            }
        }
        if found.is_some() {
            self.faults = self.faults.saturating_add(1);
        }
        found
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::params::{Draft, Seal};
    use crate::section::tests::{Lcg, band};
    use crate::section::{Section, Tdf2};
    use crate::units::LinearGain;

    /// Protect alone, for a stream at `rate`, set by `protect`, boost ceiling 1.
    fn protect_at(rate: SampleRate, protect: &ProtectSettings) -> Protect<2> {
        let snap = ParamSnapshot::<1>::seal(&Draft::FLAT, rate, protect, 1).unwrap();
        Protect::new(&snap)
    }

    /// Runs `input` (one channel, copied to both) through `stage` in chunks.
    pub(crate) fn run_mono<S: Stage<2>>(stage: &mut S, input: &[f64]) -> Vec<f64> {
        let mut out = Vec::with_capacity(input.len());
        for part in input.chunks(CHUNK) {
            let mut c = Chunk::<2>::SILENT;
            c.len = part.len();
            for lane in &mut c.lanes {
                lane[..part.len()].copy_from_slice(part);
            }
            stage.run(&mut c);
            out.extend_from_slice(&c.lanes[0][..part.len()]);
        }
        out
    }

    /// Reference true peak: 16× oversampling with a long (±64 taps) Kaiser
    /// windowed sinc, far more exact than the limiter's own 12-tap detector.
    pub(crate) fn true_peak(x: &[f64]) -> f64 {
        const HALF: usize = 64;
        const UP: u32 = 16;
        let w = |u: f64| bessel_i0(9.0 * (1.0 - u * u).max(0.0).sqrt()) / bessel_i0(9.0);
        // table[j][m]: weight of sample s − 63 + m for the point s + j/16.
        let table: Vec<Vec<f64>> = (1..UP)
            .map(|j| {
                let frac = f64::from(j) / f64::from(UP);
                (0..2 * HALF)
                    .map(|m| {
                        let d = frac + 63.0 - f64::from(u32::try_from(m).unwrap());
                        sinc(d) * w(d / 65.0)
                    })
                    .collect()
            })
            .collect();
        let mut peak = x.iter().fold(0.0_f64, |a, v| a.max(v.abs()));
        for window in x.windows(2 * HALF) {
            for phase in &table {
                let y: f64 = phase.iter().zip(window).map(|(c, v)| c * v).sum();
                peak = peak.max(y.abs());
            }
        }
        peak
    }

    /// A sine that fades in over 5 ms, as real audio does: switched on at
    /// full level, its first edge would carry energy up to Nyquist.
    fn sine(rate: SampleRate, hz: f64, amp: f64, phase: f64, n: usize) -> Vec<f64> {
        let w = 2.0 * core::f64::consts::PI * hz / rate.hz();
        let fade = 0.005 * rate.hz();
        (0..n)
            .map(|i| {
                let t = f64::from(u32::try_from(i).unwrap());
                let env = 0.5 - 0.5 * (core::f64::consts::PI * (t / fade).min(1.0)).cos();
                env * amp * (w * t + phase).sin()
            })
            .collect()
    }

    #[test]
    fn true_peak_limiter_holds_minus_one_dbtp_under_stress() {
        let ceiling = db_to_linear(TRUE_PEAK_CEILING.0);
        let mut worst = f64::NEG_INFINITY;
        for rate in [
            SampleRate::Hz44100,
            SampleRate::Hz48000,
            SampleRate::Hz96000,
        ] {
            let len = frames(rate.frames(Seconds(0.15)));
            let fs = rate.hz();
            // Band-limited noise at +12 dB: two matched low-passes at 0.85 Nyquist.
            let lp = Matched::design(&band(FilterKind::LowPass, 0.85 * fs / 2.0, 0.0, 0.7), rate)
                .unwrap();
            let (mut first, mut second) = (Tdf2::UNITY, Tdf2::UNITY);
            first.set(&lp);
            second.set(&lp);
            let mut lcg = Lcg(5);
            let hiss: Vec<f64> = (0..len)
                .map(|_| 4.0 * second.tick(first.tick(lcg.next())))
                .collect();
            // A band-limited square wave at 1 kHz (odd harmonics below 20 kHz).
            let square: Vec<f64> = (0..len)
                .map(|i| {
                    let t = f64::from(u32::try_from(i).unwrap()) / fs;
                    (1..20)
                        .step_by(2)
                        .map(|k| {
                            let k = f64::from(k);
                            3.0 * (2.0 * core::f64::consts::PI * 1000.0 * k * t).sin() / k
                        })
                        .sum()
                })
                .collect();
            // Silence, then a sudden loud burst: the attack must not overshoot.
            let mut burst = vec![0.0; len / 2];
            burst.extend(sine(rate, 3000.0, 4.0, 0.3, len / 2));
            let signals = [
                // fs/4 at 45°: the samples read 0.71 of the true peak (+3 dB).
                sine(rate, fs / 4.0, 2.0, core::f64::consts::FRAC_PI_4, len),
                sine(rate, 19_000.0, 3.0, 0.1, len),
                sine(rate, 997.0, 4.0, 0.0, len),
                hiss,
                square,
                burst,
            ];
            for (k, input) in signals.iter().enumerate() {
                let mut p = protect_at(rate, &ProtectSettings::unknown_device());
                let out = run_mono(&mut p, input);
                let tp = 20.0 * true_peak(&out).log10();
                worst = worst.max(tp);
                assert!(
                    true_peak(&out) <= ceiling,
                    "{rate:?} signal {k}: true peak {tp:.3} dBTP"
                );
            }
        }
        eprintln!("limiter: worst true peak {worst:.3} dBTP (ceiling −1.000)");
    }

    #[test]
    fn limiter_adds_nothing_below_the_threshold() {
        // A quiet signal passes the limiter at unity gain, merely delayed.
        let rate = SampleRate::Hz48000;
        let mut lim = TruePeakLimiter::<2>::new(rate);
        let input = sine(rate, 440.0, 0.5, 0.0, 4096);
        let out = run_mono(&mut lim, &input);
        let d = lim.latency;
        for (y, x) in out[d..].iter().zip(&input) {
            assert_eq!(y.to_bits(), x.to_bits());
        }
    }

    impl<const C: usize> Stage<C> for TruePeakLimiter<C> {
        fn run(&mut self, chunk: &mut Chunk<C>) {
            Self::run(self, chunk);
        }
        fn reset(&mut self) {
            Self::reset(self);
        }
        fn latency(&self) -> Samples {
            Samples(u32::try_from(self.latency).unwrap())
        }
    }

    #[test]
    fn long_term_guard_holds_the_average_level() {
        let rate = SampleRate::Hz48000;
        // −10 dBFS over 1 s; feed −3 dBFS RMS (a sine of amplitude 1).
        let settings =
            ProtectSettings::try_new(None, Decibels(6.0), Dbfs(-10.0), Seconds(1.0)).unwrap();
        let mut p = protect_at(rate, &settings);
        let input = sine(rate, 500.0, 1.0, 0.0, 48_000 * 8);
        let out = run_mono(&mut p, &input);
        let last = &out[out.len() - 48_000..];
        let rms = (last.iter().map(|y| y * y).sum::<f64>() / 48_000.0).sqrt();
        let db = 20.0 * rms.log10();
        assert!((-10.5..=-9.9).contains(&db), "long-term level {db:.2} dBFS");
    }

    #[test]
    fn subsonic_cuts_below_15_hz_and_passes_the_bass() {
        let rate = SampleRate::Hz48000;
        let level = |hz: f64| {
            let mut p = protect_at(rate, &ProtectSettings::unknown_device());
            let out = run_mono(&mut p, &sine(rate, hz, 0.1, 0.0, 48_000 * 2));
            let tail = &out[48_000..];
            20.0 * (tail.iter().fold(0.0_f64, |a, y| a.max(y.abs())) / 0.1).log10()
        };
        assert!(level(5.0) < -35.0, "5 Hz: {:.1} dB", level(5.0));
        assert!(level(100.0).abs() < 0.05, "100 Hz: {:.2} dB", level(100.0));
    }

    #[test]
    fn boost_ceiling_holds_the_device_maximum() {
        let rate = SampleRate::Hz48000;
        let protect = ProtectSettings::unknown_device(); // +6 dB
        let mut draft = Draft::<2>::FLAT;
        draft.preamp = Decibels(2.0);
        draft.bands[0] = Some(band(FilterKind::Bell, 1000.0, 12.0, 1.0));
        draft.bands[1] = Some(band(FilterKind::LowShelf, 100.0, 3.0, 0.7));
        let snap = ParamSnapshot::seal(&draft, rate, &protect, 1).unwrap();
        // Highest point of the whole curve, preamp and ceiling included.
        let peak = (1..2000)
            .map(|i| {
                let w = core::f64::consts::PI * f64::from(i) / 2000.0;
                let mag2: f64 = snap.coeffs.iter().map(|c| c.mag2(w)).product();
                10.0 * mag2.log10() + 20.0 * (snap.gain.0 * snap.ceiling.0).log10()
            })
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(
            peak <= 6.005 && peak > 5.9,
            "boost after the ceiling: {peak:.3} dB"
        );
        // A curve within the limit is left alone.
        let mut mild = Draft::<2> {
            preamp: Decibels(-1.0),
            ..draft
        };
        mild.bands[0] = Some(band(FilterKind::Bell, 1000.0, 4.0, 1.0));
        let snap = ParamSnapshot::seal(&mild, rate, &protect, 2).unwrap();
        assert_eq!(snap.ceiling, LinearGain::UNITY);
    }

    #[test]
    fn sanitizer_flags_nan_infinity_and_denormals() {
        let mut s = Sanitizer::default();
        let mut c = Chunk::<2>::SILENT;
        c.len = 4;
        assert_eq!(s.inspect(&c), None);
        c.lanes[1][3] = f64::MIN_POSITIVE / 4.0;
        assert_eq!(s.inspect(&c), Some(Fault::Denormal));
        c.lanes[0][2] = f64::INFINITY;
        assert_eq!(s.inspect(&c), Some(Fault::NonFinite));
        c.lanes[0][2] = f64::NAN;
        assert_eq!(s.inspect(&c), Some(Fault::NonFinite));
        assert_eq!(s.faults, 3);
        // Samples beyond `len` are not part of the chunk.
        let mut d = Chunk::<2>::SILENT;
        d.len = 1;
        d.lanes[0][5] = f64::NAN;
        assert_eq!(s.inspect(&d), None);
    }

    #[test]
    fn configure_refuses_out_of_bounds_profiles() {
        let ok = |f: Option<f64>, b: f64, l: f64, w: f64| {
            ProtectSettings::try_new(f.map(Hertz), Decibels(b), Dbfs(l), Seconds(w)).is_ok()
        };
        assert!(ok(Some(80.0), 6.0, -10.0, 60.0));
        assert!(ok(None, 0.0, -30.0, 1.0));
        assert!(!ok(Some(10.0), 6.0, -10.0, 60.0), "floor below 20 Hz");
        assert!(!ok(Some(400.0), 6.0, -10.0, 60.0), "floor above 300 Hz");
        assert!(!ok(None, 13.0, -10.0, 60.0), "boost above +12 dB");
        assert!(!ok(None, 6.0, 1.0, 60.0), "level above 0 dBFS");
        assert!(!ok(None, 6.0, -10.0, 0.5), "window under 1 s");
    }
}
