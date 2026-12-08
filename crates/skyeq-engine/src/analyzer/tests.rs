//! Analyzer tests: card R-4's exit numbers for the analyzer, and the
//! standard meters' reference readings.

use skyeq_core::units::Unit;

use super::*;
use crate::layout::{Bands, Layout};

fn centres() -> Vec<f64> {
    (0..31)
        .filter_map(|i| Layout::Bands31.band(i))
        .map(|b| b.center.get())
        .collect()
}

fn tone(hz: f64, rate: u32, amplitude: f64, phase: f64, frames: usize) -> Vec<f64> {
    (0..frames)
        .map(|n| amplitude * (2.0 * PI * hz * real(n) / f64::from(rate) + phase).sin())
        .collect()
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "test signals are below full scale"
)]
fn frames(left: &[f64], right: &[f64]) -> Vec<Frame> {
    left.iter()
        .zip(right)
        .map(|(&l, &r)| [l as f32, r as f32, l as f32, r as f32])
        .collect()
}

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        real(usize::try_from(self.0 >> 11).unwrap()) / real(1 << 53) * 2.0 - 1.0
    }
}

#[test]
fn the_fft_equals_a_direct_dft() {
    let mut noise = Lcg(7);
    let x: Vec<(f64, f64)> = (0..SIZE).map(|_| (noise.next(), noise.next())).collect();
    let (mut re, mut im): (Vec<f64>, Vec<f64>) = x.iter().copied().unzip();
    Fft::new(SIZE).run(&mut re, &mut im);
    let mut worst: f64 = 0.0;
    for (k, (fr, fi)) in re.iter().zip(&im).enumerate() {
        let (mut dr, mut di) = (0.0, 0.0);
        for (n, (xr, xi)) in x.iter().enumerate() {
            let angle = -2.0 * PI * real((k * n) % SIZE) / real(SIZE);
            let (c, s) = (angle.cos(), angle.sin());
            dr += xr * c - xi * s;
            di += xr * s + xi * c;
        }
        worst = worst.max((fr - dr).abs()).max((fi - di).abs());
    }
    assert!(worst < 1e-9, "the FFT is {worst:e} away from the DFT");
}

#[test]
fn a_tone_reads_its_level_in_its_band() {
    for rate in [44_100, 48_000] {
        let mut worst: f64 = 0.0;
        for (i, &hz) in centres().iter().enumerate() {
            let mut analyzer = Analyzer::new(rate, &centres());
            let phase = real(i) * 0.7;
            let side = tone(hz, rate, 0.1, phase, SIZE);
            analyzer.take(&frames(&side, &side));
            let reading = analyzer.reading();
            let error = (reading.post[i] + 20.0).abs();
            assert!(
                error <= 0.5,
                "{hz} Hz at {rate} Hz reads {:.2} dB",
                reading.post[i]
            );
            assert!((reading.pre[i] - reading.post[i]).abs() < 1e-9);
            worst = worst.max(error);
        }
        println!("worst band error at {rate} Hz: {worst:.3} dB");
    }
}

#[test]
fn the_reference_tone_reads_minus_3_01_lufs() {
    let rate = 48_000;
    let left = tone(997.0, rate, 1.0, 0.0, 4 * 48_000);
    let right = vec![0.0; left.len()];
    let mut analyzer = Analyzer::new(rate, &centres());
    analyzer.take(&frames(&left, &right));
    let reading = analyzer.reading();
    assert!(
        (reading.loudness + 3.01).abs() < 0.05,
        "reads {:.3} LUFS",
        reading.loudness
    );
    assert!(reading.correlation.abs() < 1e-12);
}

#[test]
fn the_true_peak_is_found_between_samples() {
    let rate = 48_000;
    let fade = 480;
    for (hz, phase) in [
        (12_000.0, PI / 4.0),
        (5_000.0, 0.3),
        (1_000.0, 1.1),
        (15_000.0, 0.9),
    ] {
        let mut side = tone(hz, rate, 0.5, phase, 48_000);
        for (n, s) in side.iter_mut().take(fade).enumerate() {
            *s *= 0.5 - 0.5 * (PI * real(n) / real(fade)).cos();
        }
        let sample_peak = side.iter().fold(0.0_f64, |p, s| p.max(s.abs()));
        let mut analyzer = Analyzer::new(rate, &centres());
        analyzer.take(&frames(&side, &side));
        let reading = analyzer.reading();
        let wanted = 20.0 * 0.5_f64.log10();
        assert!(
            (reading.true_peak - wanted).abs() < 0.2,
            "{hz} Hz: true peak {:.3} dBTP, sample peak {:.3} dBFS",
            reading.true_peak,
            20.0 * sample_peak.log10()
        );
    }
}

#[test]
fn correlation_reads_mono_inverted_and_silence() {
    let rate = 48_000;
    let side = tone(440.0, rate, 0.3, 0.0, SIZE);
    let inverted: Vec<f64> = side.iter().map(|s| -s).collect();
    let mut analyzer = Analyzer::new(rate, &centres());
    analyzer.take(&frames(&side, &side));
    assert!((analyzer.reading().correlation - 1.0).abs() < 1e-9);
    analyzer.take(&frames(&side, &inverted));
    assert!((analyzer.reading().correlation + 1.0).abs() < 1e-9);
    let silence = vec![0.0; 3 * 48_000 + 9_600];
    analyzer.take(&frames(&silence, &silence));
    let silent = analyzer.reading();
    assert!(silent.correlation.abs() < 1e-12);
    assert!(silent.loudness <= FLOOR + 1e-9);
    assert!(silent.true_peak <= FLOOR + 1e-9);
}

#[test]
fn levels_fall_slowly_and_peaks_hold() {
    let rate = 48_000;
    let hz = 1_000.0;
    let band = centres()
        .iter()
        .position(|&c| (c - hz).abs() < 1.0)
        .unwrap();
    let mut analyzer = Analyzer::new(rate, &centres());
    let side = tone(hz, rate, 0.1, 0.0, SIZE);
    analyzer.take(&frames(&side, &side));
    let loud = analyzer.reading();
    let quiet = vec![0.0; 2_400];
    let mut shown = loud.post[band];
    for step in 1..=10 {
        analyzer.take(&frames(&quiet, &quiet));
        let now = analyzer.reading();
        assert!(
            now.post[band] >= shown - RELEASE * 0.05 - 1e-9,
            "fell too fast at step {step}"
        );
        if step * 50 <= 1_000 {
            assert!(
                (now.hold[band] - loud.post[band]).abs() < 1e-9,
                "the peak did not hold"
            );
        }
        shown = now.post[band];
    }
}
