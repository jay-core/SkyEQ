//! E4 - Speed: what does a 12/31-band 64-bit EQ cost on this CPU, and what do
//! denormal numbers cost when the music stops?
//!
//! Build: rustc -C opt-level=3 -C target-cpu=native e4_throughput.rs -o /tmp/e4
//! Research code, not product code. One generic cascade, two section kinds.

use std::hint::black_box;
use std::time::Instant;

/// One second-order section that processes one sample at a time.
trait Section: Copy {
    fn bell(fs: f64, f0: f64, gain_db: f64, q: f64) -> Self;
    fn tick(&mut self, x: f64) -> f64;
}

/// Transposed Direct Form II biquad (cookbook bell coefficients).
#[derive(Clone, Copy)]
struct Tdf2 { b0: f64, b1: f64, b2: f64, a1: f64, a2: f64, s1: f64, s2: f64 }

impl Section for Tdf2 {
    fn bell(fs: f64, f0: f64, gain_db: f64, q: f64) -> Self {
        let a = 10f64.powf(gain_db / 40.0);
        let w0 = 2.0 * std::f64::consts::PI * f0 / fs;
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha / a;
        Tdf2 {
            b0: (1.0 + alpha * a) / a0, b1: -2.0 * w0.cos() / a0, b2: (1.0 - alpha * a) / a0,
            a1: -2.0 * w0.cos() / a0, a2: (1.0 - alpha / a) / a0, s1: 0.0, s2: 0.0,
        }
    }
    #[inline(always)]
    fn tick(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.s1;
        self.s1 = self.b1 * x - self.a1 * y + self.s2;
        self.s2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Trapezoidal state-variable filter bell (Simper / Cytomic form).
#[derive(Clone, Copy)]
struct Svf { a1: f64, a2: f64, a3: f64, m1: f64, ic1: f64, ic2: f64 }

impl Section for Svf {
    fn bell(fs: f64, f0: f64, gain_db: f64, q: f64) -> Self {
        let a = 10f64.powf(gain_db / 40.0);
        let g = (std::f64::consts::PI * f0 / fs).tan();
        let k = 1.0 / (q * a);
        let a1 = 1.0 / (1.0 + g * (g + k));
        Svf { a1, a2: g * a1, a3: g * g * a1, m1: k * (a * a - 1.0), ic1: 0.0, ic2: 0.0 }
    }
    #[inline(always)]
    fn tick(&mut self, v0: f64) -> f64 {
        let v3 = v0 - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        v0 + self.m1 * v1
    }
}

/// N bands for one channel; sections run in series.
struct Cascade<S: Section, const N: usize> { sections: [S; N] }

impl<S: Section, const N: usize> Cascade<S, N> {
    fn new(fs: f64, centers: [f64; N], q: f64) -> Self {
        let mut i = 0usize;
        let sections = centers.map(|f0| {
            i += 1;
            S::bell(fs, f0, if i % 2 == 0 { 6.0 } else { -4.0 }, q)
        });
        Cascade { sections }
    }
    #[inline(always)]
    fn process_block(&mut self, buf: &mut [f64]) {
        for s in self.sections.iter_mut() {
            for x in buf.iter_mut() { *x = s.tick(*x); }
        }
    }
}

fn centers<const N: usize>(lo: f64, ratio: f64) -> [f64; N] {
    let mut out = [0.0; N];
    for (k, f) in out.iter_mut().enumerate() { *f = lo * ratio.powi(k as i32); }
    out
}

/// x86 flush-to-zero + denormals-are-zero control (MXCSR bits 15 and 6).
fn set_ftz_daz(on: bool) {
    #[cfg(target_arch = "x86_64")]
    unsafe {
        let mut csr: u32 = 0;
        std::arch::asm!("stmxcsr [{}]", in(reg) &mut csr);
        csr = if on { csr | 0x8040 } else { csr & !0x8040 };
        std::arch::asm!("ldmxcsr [{}]", in(reg) &csr);
    }
}

const FS: f64 = 48_000.0;

/// Test signal fed to the cascade.
#[derive(Clone, Copy, PartialEq)]
enum Input { Noise, ImpulseThenSilence, SubnormalNoise }
const BLOCK: usize = 512;

/// Returns nanoseconds per stereo frame for `seconds` of audio.
fn bench<S: Section, const N: usize>(c: [f64; N], q: f64, seconds: f64, input: Input) -> f64 {
    let mut left = Cascade::<S, N>::new(FS, c, q);
    let mut right = Cascade::<S, N>::new(FS, c, q);
    let blocks = (seconds * FS) as usize / BLOCK;
    let mut l = [0.0f64; BLOCK];
    let mut r = [0.0f64; BLOCK];
    let mut seed = 0x2545F4914F6CDD1Du64;
    let t = Instant::now();
    for blk in 0..blocks {
        for i in 0..BLOCK {
            seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
            let noise = (seed >> 11) as f64 / (1u64 << 53) as f64 - 0.5;
            let v = match input {
                Input::Noise => noise,
                Input::ImpulseThenSilence => if blk == 0 && i == 0 { 1.0 } else { 0.0 },
                Input::SubnormalNoise => noise * 1e-310,
            };
            l[i] = v; r[i] = -v;
        }
        left.process_block(&mut l);
        right.process_block(&mut r);
        black_box((&l, &r));
    }
    let ns = t.elapsed().as_nanos() as f64 / (blocks * BLOCK) as f64;
    if input != Input::Noise {
        let sub = l.iter().chain(r.iter()).filter(|v| v.is_subnormal()).count();
        println!("  (subnormal output samples in last block: {sub} of {})", 2 * BLOCK);
    }
    ns
}

fn report(label: &str, ns: f64) {
    let budget_48k = 1e9 / 48_000.0;
    let budget_192k = 1e9 / 192_000.0;
    println!("{label:<44} {ns:8.2} ns/frame   {:6.3}% of a core @48k   {:6.3}% @192k",
             100.0 * ns / budget_48k, 100.0 * ns / budget_192k);
}

fn main() {
    let c31: [f64; 31] = centers(19.95, 10f64.powf(0.1));
    let c12: [f64; 12] = centers(26.6, 1000f64.powf(1.0 / 12.0));
    let q31 = 4.33;
    let q12 = 1.71;

    println!("Throughput, stereo, f64, white noise, 20 s of audio per row:");
    set_ftz_daz(true);
    report("12-band TDF2", bench::<Tdf2, 12>(c12, q12, 20.0, Input::Noise));
    report("12-band SVF", bench::<Svf, 12>(c12, q12, 20.0, Input::Noise));
    report("31-band TDF2", bench::<Tdf2, 31>(c31, q31, 20.0, Input::Noise));
    report("31-band SVF", bench::<Svf, 31>(c31, q31, 20.0, Input::Noise));

    for (label, input) in [("impulse then 20 s of silence", Input::ImpulseThenSilence),
                           ("20 s of subnormal-level noise (forced case)", Input::SubnormalNoise)] {
        println!("\nDenormal cost, 31-band SVF, {label}:");
        set_ftz_daz(false);
        let slow = bench::<Svf, 31>(c31, q31, 20.0, input);
        report("FTZ/DAZ off (default CPU state)", slow);
        set_ftz_daz(true);
        let fast = bench::<Svf, 31>(c31, q31, 20.0, input);
        report("FTZ/DAZ on", fast);
        println!("slowdown without FTZ/DAZ: {:.1}x", slow / fast);
    }
}
