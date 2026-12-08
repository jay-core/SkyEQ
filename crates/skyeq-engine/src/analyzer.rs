//! The analyzer (card R-4, choice A): what plays, band by band, with its
//! loudness, true peak and stereo correlation. It runs on the window's side,
//! on a copy of the sound the audio thread hands over, so the audio thread
//! does no more work.
//!
//! | Reading | How | Checked by |
//! |---|---|---|
//! | Band levels | [`SIZE`]-point FFT, Hann window, power summed over each third-octave band, both sides averaged | the FFT equals a direct DFT within 10⁻⁹; a −20 dBFS tone at any band centre reads −20 ± 0.5 dB |
//! | Short-term loudness | ITU-R BS.1770 K-weighting, the last 3 s | a 0 dBFS 997 Hz tone in one channel reads −3.01 LUFS |
//! | True peak | 4× oversampled by windowed-sinc interpolation, highest in the last 3 s | a tone peaking between samples reads its amplitude within 0.2 dB |
//! | Correlation | Σ LR / √(Σ L² · Σ R²), the last [`SIZE`] frames | +1 for mono, −1 for one side inverted, 0 for silence |
//!
//! Band levels are in dBFS of a sine: a full-scale sine reads 0 dB in its
//! band. Shown levels rise at once and fall at most [`RELEASE`] dB a second;
//! each band's peak holds for a second, then falls.

use std::collections::VecDeque;
use std::f64::consts::PI;

use crate::num::{real, whole};

/// Points of the FFT: 85 ms at 48 kHz, 11.7 Hz between bins.
pub const SIZE: usize = 4096;

/// The lowest level any reading shows, in dB.
pub const FLOOR: f64 = -120.0;

/// How fast a band's shown level may fall, in dB a second.
pub const RELEASE: f64 = 24.0;

/// One frame the audio thread hands over: left and right before the chain,
/// then left and right after it (what you hear).
pub type Frame = [f32; 4];

/// Seconds of the short-term loudness and of the true-peak reading.
const SHORT_TERM: f64 = 3.0;
/// Loudness blocks a second.
const BLOCKS_PER_SECOND: u32 = 10;
/// Bins each side of a tone's own bin that its Hann main lobe covers.
const LOBE: f64 = 2.0;
/// Oversampling of the true-peak reading.
const OVERSAMPLE: usize = 4;
/// Samples each side of an interpolated point that the interpolator reads.
const REACH: usize = 16;
/// Seconds a band's peak holds before it falls.
const HOLD: f64 = 1.0;
/// How fast a held peak falls, in dB a second.
const HOLD_FALL: f64 = 12.0;

/// `power` (a sine's squared amplitude) in dB, never below [`FLOOR`].
fn decibels(power: f64) -> f64 {
    (10.0 * libm::log10(power)).max(FLOOR)
}

/// A radix-2 FFT of one size, its tables made once.
#[derive(Clone, Debug)]
pub struct Fft {
    /// `e^(−2πik/N)` for `k < N/2`, as (re, im).
    twiddles: Vec<(f64, f64)>,
    /// Where each input lands: its index with the bits reversed.
    order: Vec<usize>,
}

impl Fft {
    /// The FFT of `size` points, rounded up to a power of two (at least 2).
    #[must_use]
    pub fn new(size: usize) -> Self {
        let size = size.max(2).next_power_of_two();
        let bits = size.trailing_zeros();
        let twiddles = (0..size / 2)
            .map(|k| {
                let angle = -2.0 * PI * real(k) / real(size);
                (libm::cos(angle), libm::sin(angle))
            })
            .collect();
        let order = (0..size)
            .map(|i| i.reverse_bits() >> (usize::BITS - bits))
            .collect();
        Self { twiddles, order }
    }

    /// Its number of points.
    #[must_use]
    pub fn len(&self) -> usize {
        self.order.len()
    }

    /// Always false: an FFT has at least two points.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// The forward transform of `re + i·im`, in place, unscaled. Slices of
    /// another length are left as they are.
    pub fn run(&self, re: &mut [f64], im: &mut [f64]) {
        let n = self.order.len();
        if re.len() != n || im.len() != n {
            return;
        }
        for (i, &j) in self.order.iter().enumerate() {
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let mut half = 1;
        while half < n {
            let step = n / (half * 2);
            for (rs, is) in re
                .chunks_exact_mut(half * 2)
                .zip(im.chunks_exact_mut(half * 2))
            {
                let (r0, r1) = rs.split_at_mut(half);
                let (i0, i1) = is.split_at_mut(half);
                let turns = self.twiddles.iter().step_by(step);
                for ((((ar, ai), br), bi), &(wr, wi)) in r0
                    .iter_mut()
                    .zip(i0.iter_mut())
                    .zip(r1.iter_mut())
                    .zip(i1.iter_mut())
                    .zip(turns)
                {
                    let tr = *br * wr - *bi * wi;
                    let ti = *br * wi + *bi * wr;
                    *br = *ar - tr;
                    *bi = *ai - ti;
                    *ar += tr;
                    *ai += ti;
                }
            }
            half *= 2;
        }
    }
}

/// What the analyzer shows now.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    /// Each band's level before the chain, dB.
    pub pre: Vec<f64>,
    /// Each band's level after the chain (what you hear), dB.
    pub post: Vec<f64>,
    /// Each band's held peak after the chain, dB.
    pub hold: Vec<f64>,
    /// Short-term loudness after the chain, LUFS.
    pub loudness: f64,
    /// The highest true peak after the chain in the last 3 s, dBTP.
    pub true_peak: f64,
    /// Correlation of left and right after the chain, −1 … +1.
    pub correlation: f64,
}

/// One biquad section, direct form I.
#[derive(Clone, Copy, Debug)]
struct Biquad {
    /// Feed-forward coefficients.
    b: [f64; 3],
    /// Feedback coefficients (a₁, a₂; a₀ is 1).
    a: [f64; 2],
    /// The last two inputs.
    x: [f64; 2],
    /// The last two outputs.
    y: [f64; 2],
}

impl Biquad {
    /// A section with these coefficients, at rest.
    const fn new(b: [f64; 3], a: [f64; 2]) -> Self {
        Self {
            b,
            a,
            x: [0.0; 2],
            y: [0.0; 2],
        }
    }

    /// The next output.
    fn run(&mut self, input: f64) -> f64 {
        let [b0, b1, b2] = self.b;
        let [a1, a2] = self.a;
        let [x1, x2] = self.x;
        let [y1, y2] = self.y;
        let out = b0 * input + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        self.x = [input, x1];
        self.y = [out, y1];
        out
    }
}

/// The two K-weighting sections of ITU-R BS.1770 at `rate`: the head's
/// high shelf, then the high-pass.
fn k_weighting(rate: f64) -> [Biquad; 2] {
    let k = libm::tan(PI * 1_681.974_450_955_533 / rate);
    let q = 0.707_175_236_955_419_6;
    let vh = libm::pow(10.0, 3.999_843_853_973_347 / 20.0);
    let vb = libm::pow(vh, 0.499_666_774_154_541_6);
    let a0 = 1.0 + k / q + k * k;
    let shelf = Biquad::new(
        [
            (vh + vb * k / q + k * k) / a0,
            2.0 * (k * k - vh) / a0,
            (vh - vb * k / q + k * k) / a0,
        ],
        [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
    );
    let k = libm::tan(PI * 38.135_470_876_024_44 / rate);
    let q = 0.500_327_037_323_877_3;
    let a0 = 1.0 + k / q + k * k;
    let high_pass = Biquad::new(
        [1.0, -2.0, 1.0],
        [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
    );
    [shelf, high_pass]
}

/// The interpolator's taps: for each point between two samples, the
/// weights of the [`REACH`] samples each side (Blackman-windowed sinc, each
/// set summing to 1).
fn interpolator() -> Vec<[f64; 2 * REACH]> {
    (1..OVERSAMPLE)
        .map(|phase| {
            let mut taps = [0.0; 2 * REACH];
            let at = real(REACH - 1) + real(phase) / real(OVERSAMPLE);
            for (j, tap) in taps.iter_mut().enumerate() {
                let u = at - real(j);
                let sinc = if u.abs() < 1e-12 {
                    1.0
                } else {
                    libm::sin(PI * u) / (PI * u)
                };
                let r = u / real(REACH);
                let window = 0.42 + 0.5 * libm::cos(PI * r) + 0.08 * libm::cos(2.0 * PI * r);
                *tap = sinc * window;
            }
            let sum: f64 = taps.iter().sum();
            for tap in &mut taps {
                *tap /= sum;
            }
            taps
        })
        .collect()
}

/// One loudness block: 100 ms after the chain.
#[derive(Clone, Copy, Debug, Default)]
struct Block {
    /// Σ of the K-weighted squares of both sides.
    energy: f64,
    /// Frames in it.
    frames: u32,
    /// Its highest true peak, linear.
    peak: f64,
}

/// The last samples of one side, for the true-peak interpolator.
#[derive(Clone, Copy, Debug)]
struct Tail {
    /// The samples, a ring.
    samples: [f64; 2 * REACH],
    /// The oldest sample's slot.
    at: usize,
}

impl Tail {
    /// Adds `x` and returns the highest magnitude between the two middle
    /// samples, the earlier one included.
    fn peak(&mut self, x: f64, taps: &[[f64; 2 * REACH]]) -> f64 {
        if let Some(slot) = self.samples.get_mut(self.at) {
            *slot = x;
        }
        self.at = (self.at + 1) % (2 * REACH);
        let (recent, oldest) = self.samples.split_at(self.at);
        let middle = oldest
            .iter()
            .chain(recent)
            .nth(REACH - 1)
            .map_or(0.0, |s| s.abs());
        taps.iter().fold(middle, |peak, set| {
            let between: f64 = oldest
                .iter()
                .chain(recent)
                .zip(set)
                .map(|(s, w)| s * w)
                .sum();
            peak.max(between.abs())
        })
    }
}

/// Loudness and true peak, sample by sample.
#[derive(Clone, Debug)]
struct Meters {
    /// K-weighting, per side.
    weighting: [[Biquad; 2]; 2],
    /// True-peak history, per side.
    tails: [Tail; 2],
    /// The interpolator's taps.
    taps: Vec<[f64; 2 * REACH]>,
    /// The block being filled.
    block: Block,
    /// Frames in a block.
    block_frames: u32,
    /// The last [`SHORT_TERM`] seconds of blocks.
    blocks: VecDeque<Block>,
    /// Blocks kept.
    keep: usize,
}

impl Meters {
    /// Meters at rest for `rate`.
    fn new(rate: u32) -> Self {
        let weighting = k_weighting(f64::from(rate));
        let tail = Tail {
            samples: [0.0; 2 * REACH],
            at: 0,
        };
        let keep = whole(SHORT_TERM * f64::from(BLOCKS_PER_SECOND), 1_000);
        Self {
            weighting: [weighting, weighting],
            tails: [tail, tail],
            taps: interpolator(),
            block: Block::default(),
            block_frames: (rate / BLOCKS_PER_SECOND).max(1),
            blocks: VecDeque::with_capacity(keep + 1),
            keep,
        }
    }

    /// Takes one frame after the chain.
    fn take(&mut self, left: f64, right: f64) {
        for ((x, sections), tail) in [left, right]
            .into_iter()
            .zip(&mut self.weighting)
            .zip(&mut self.tails)
        {
            let z = sections.iter_mut().fold(x, |s, section| section.run(s));
            self.block.energy += z * z;
            self.block.peak = self.block.peak.max(tail.peak(x, &self.taps));
        }
        self.block.frames += 1;
        if self.block.frames >= self.block_frames {
            self.blocks.push_back(self.block);
            while self.blocks.len() > self.keep {
                self.blocks.pop_front();
            }
            self.block = Block::default();
        }
    }

    /// Short-term loudness, LUFS.
    fn loudness(&self) -> f64 {
        let (energy, frames) = self.blocks.iter().fold((0.0, 0.0), |(e, n), b| {
            (e + b.energy, n + f64::from(b.frames))
        });
        if frames > 0.0 {
            (-0.691 + 10.0 * libm::log10(energy / frames)).max(FLOOR)
        } else {
            FLOOR
        }
    }

    /// The highest true peak of the kept blocks and the one being filled,
    /// dBTP.
    fn true_peak(&self) -> f64 {
        let peak = self
            .blocks
            .iter()
            .fold(self.block.peak, |p, b| p.max(b.peak));
        decibels(peak * peak)
    }
}

/// The analyzer: the last [`SIZE`] frames, the meters and what is shown.
#[derive(Clone, Debug)]
pub struct Analyzer {
    /// The sample rate.
    rate: f64,
    /// The transform.
    fft: Fft,
    /// The Hann window.
    window: Vec<f64>,
    /// Turns a band's summed bin power into a sine's squared amplitude.
    scale: f64,
    /// Each band's bins, `from..to`.
    bins: Vec<(usize, usize)>,
    /// The last [`SIZE`] frames, a ring.
    history: Vec<Frame>,
    /// The oldest frame's slot.
    at: usize,
    /// Frames taken since the last reading.
    fresh: usize,
    /// Loudness and true peak.
    meters: Meters,
    /// Shown levels before the chain.
    pre: Vec<f64>,
    /// Shown levels after the chain.
    post: Vec<f64>,
    /// Held peaks after the chain.
    hold: Vec<f64>,
    /// Seconds each peak has held.
    held: Vec<f64>,
    /// Scratch: real parts.
    re: Vec<f64>,
    /// Scratch: imaginary parts.
    im: Vec<f64>,
}

impl Analyzer {
    /// An analyzer for `rate`, with third-octave bands at `centres` (Hz).
    #[must_use]
    pub fn new(rate: u32, centres: &[f64]) -> Self {
        let rate_hz = f64::from(rate.max(1));
        let window: Vec<f64> = (0..SIZE)
            .map(|n| 0.5 - 0.5 * libm::cos(2.0 * PI * real(n) / real(SIZE)))
            .collect();
        let power: f64 = window.iter().map(|w| w * w).sum();
        let spacing = rate_hz / real(SIZE);
        let last = SIZE / 2 - 1;
        let edge = libm::pow(2.0, 1.0 / 6.0);
        let bins = centres
            .iter()
            .map(|&centre| {
                let own = (centre / spacing).round();
                let from = (centre / edge / spacing).ceil().min(own - LOBE).max(1.0);
                let to = (centre * edge / spacing).floor().max(own + LOBE);
                (whole(from, last), whole(to, last) + 1)
            })
            .collect();
        let bands = centres.len();
        Self {
            rate: rate_hz,
            fft: Fft::new(SIZE),
            window,
            scale: 4.0 / (real(SIZE) * power),
            bins,
            history: vec![[0.0; 4]; SIZE],
            at: 0,
            fresh: 0,
            meters: Meters::new(rate.max(1)),
            pre: vec![FLOOR; bands],
            post: vec![FLOOR; bands],
            hold: vec![FLOOR; bands],
            held: vec![0.0; bands],
            re: vec![0.0; SIZE],
            im: vec![0.0; SIZE],
        }
    }

    /// Takes frames the audio thread handed over, oldest first.
    pub fn take(&mut self, frames: &[Frame]) {
        for frame in frames {
            if let Some(slot) = self.history.get_mut(self.at) {
                *slot = *frame;
            }
            self.at = (self.at + 1) % SIZE;
            let [_, _, left, right] = *frame;
            self.meters.take(f64::from(left), f64::from(right));
        }
        self.fresh = self.fresh.saturating_add(frames.len());
    }

    /// Each band's summed bin power for side `side` of the frames (0 … 3),
    /// over the last [`SIZE`] frames.
    fn band_power(&mut self, side: usize) -> Vec<f64> {
        let (recent, oldest) = self.history.split_at(self.at);
        for (((re, im), w), frame) in self
            .re
            .iter_mut()
            .zip(self.im.iter_mut())
            .zip(&self.window)
            .zip(oldest.iter().chain(recent))
        {
            *re = frame.get(side).map_or(0.0, |s| f64::from(*s)) * w;
            *im = 0.0;
        }
        self.fft.run(&mut self.re, &mut self.im);
        self.bins
            .iter()
            .map(|&(from, to)| {
                let re = self.re.get(from..to).unwrap_or(&[]);
                let im = self.im.get(from..to).unwrap_or(&[]);
                re.iter().zip(im).map(|(r, i)| r * r + i * i).sum::<f64>()
            })
            .collect()
    }

    /// Each band's level, dB, of the two sides starting at `first`, their
    /// powers averaged.
    fn levels(&mut self, first: usize) -> Vec<f64> {
        let left = self.band_power(first);
        let right = self.band_power(first + 1);
        left.iter()
            .zip(&right)
            .map(|(l, r)| decibels((l + r) / 2.0 * self.scale))
            .collect()
    }

    /// Correlation of left and right after the chain.
    fn correlation(&self) -> f64 {
        let (lr, ll, rr) = self
            .history
            .iter()
            .fold((0.0, 0.0, 0.0), |(lr, ll, rr), f| {
                let [_, _, l, r] = *f;
                let (l, r) = (f64::from(l), f64::from(r));
                (lr + l * r, ll + l * l, rr + r * r)
            });
        if ll > 1e-10 && rr > 1e-10 {
            (lr / (ll * rr).sqrt()).clamp(-1.0, 1.0)
        } else {
            0.0
        }
    }

    /// What to show now. Time passes by the frames taken since the last
    /// reading: levels fall and peaks hold and fall by that.
    pub fn reading(&mut self) -> Reading {
        let elapsed = real(self.fresh) / self.rate;
        self.fresh = 0;
        let fall = RELEASE * elapsed;
        let pre = self.levels(0);
        let post = self.levels(2);
        for (shown, now) in self.pre.iter_mut().zip(&pre) {
            *shown = now.max(*shown - fall).max(FLOOR);
        }
        for (shown, now) in self.post.iter_mut().zip(&post) {
            *shown = now.max(*shown - fall).max(FLOOR);
        }
        for ((hold, held), shown) in self.hold.iter_mut().zip(&mut self.held).zip(&self.post) {
            if *shown >= *hold {
                *hold = *shown;
                *held = 0.0;
            } else {
                *held += elapsed;
                if *held > HOLD {
                    *hold = (*hold - HOLD_FALL * elapsed).max(*shown);
                }
            }
        }
        Reading {
            pre: self.pre.clone(),
            post: self.post.clone(),
            hold: self.hold.clone(),
            loudness: self.meters.loudness(),
            true_peak: self.meters.true_peak(),
            correlation: self.correlation(),
        }
    }
}

#[cfg(test)]
mod tests;
