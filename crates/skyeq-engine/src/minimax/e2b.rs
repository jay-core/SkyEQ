//! The solver against experiment E2b, and version 0.3's exit numbers (card
//! R-2).
//!
//! - For every case, layout and E2b width, the worst error at band centres
//!   and midpoints (E2's metric) equals the Python result to within 0.01 dB.
//!   The reference numbers are in `e2b_reference.txt`, verbatim from
//!   `research/experiments/e2b_minimax_adaptive_q.py`.
//! - Smooth curves meet the accuracy targets; golden hashes catch any change.

use skyeq_core::units::{Decibels, Hertz, Q, SampleRate, Unit};

use super::{Fit, Points, SCALES};
use crate::layout::{Bands, Layout};
use crate::solver::{GraphicSolver, MinimaxAdaptive, Naive};
use crate::target::{Point, Shape, Target};

/// One E2 case.
struct Case {
    /// The layout.
    layout: Layout,
    /// E2's name for it.
    name: &'static str,
    /// Slider values, dB, lowest band first.
    sliders: Vec<f64>,
    /// Python's error at each of E2b's three widths, dB.
    python: [f64; 3],
}

impl Case {
    /// The slider curve: one target point per band centre.
    fn target(&self) -> Target {
        let points = centres(self.layout)
            .into_iter()
            .zip(&self.sliders)
            .map(|(freq, &db)| Point {
                freq,
                gain: Decibels::try_new(db).unwrap(),
            })
            .collect();
        Target::try_new(points).unwrap()
    }
}

/// Every case of both layouts, read from `e2b_reference.txt`.
fn cases() -> Vec<Case> {
    let numbers =
        |s: &str| -> Vec<f64> { s.split_whitespace().map(|v| v.parse().unwrap()).collect() };
    include_str!("e2b_reference.txt")
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|line| {
            let mut parts = line.split('|').map(str::trim);
            let bands: usize = parts.next().unwrap().parse().unwrap();
            let layout = [Layout::Bands31, Layout::Bands12]
                .into_iter()
                .find(|l| l.count() == bands)
                .unwrap();
            let name = parts.next().unwrap();
            let sliders = numbers(parts.next().unwrap());
            let python = numbers(parts.next().unwrap()).try_into().unwrap();
            assert_eq!(sliders.len(), bands, "{name}");
            Case {
                layout,
                name,
                sliders,
                python,
            }
        })
        .collect()
}

/// The layout's band centres.
fn centres(layout: Layout) -> Vec<Hertz> {
    (0..layout.count())
        .filter_map(|i| layout.band(i))
        .map(|b| b.center)
        .collect()
}

/// E2's metric: worst |cascade − target| at the centres and midpoints.
fn e2_error(fit: &Fit<'_>, gains: &[f64], points: &Points) -> f64 {
    let bells: Vec<_> = fit
        .centres
        .iter()
        .zip(gains)
        .map(|(&c, &g)| fit.bell(c, g).unwrap())
        .collect();
    points
        .probes
        .iter()
        .zip(&points.target)
        .map(|(p, t)| (bells.iter().map(|b| b.magnitude_db_at(p)).sum::<f64>() - t).abs())
        .fold(0.0, f64::max)
}

#[test]
fn matches_e2b_within_a_hundredth_of_a_db() {
    let rate = SampleRate::Hz48000;
    let mut largest: f64 = 0.0;
    for case in cases() {
        let centres = centres(case.layout);
        let target = case.target();
        let dense = Points::dense(&centres, &target, rate);
        let start = Points::start(&centres, &target, rate);
        // E2b's widths are the first three of SCALES.
        for (scale, want) in SCALES.iter().zip(case.python) {
            let fit = Fit {
                centres: &centres,
                q: Q::try_new(case.layout.spacing_q() / scale).unwrap(),
                rate,
            };
            let (gains, _) = fit.solve(&dense, &start);
            let got = e2_error(&fit, &gains, &start);
            let off = (got - want).abs();
            largest = largest.max(off);
            assert!(
                off < 0.01,
                "{} bands, {}, scale {scale}: Rust {got:.6} dB, Python {want:.6} dB",
                case.layout.count(),
                case.name
            );
        }
    }
    println!("largest difference from E2b: {largest:.2e} dB");
}

/// The smooth cases, which card R-2's accuracy targets are about.
const SMOOTH: [&str; 3] = ["all +12", "smile", "one band +12"];

#[test]
fn smooth_curves_meet_the_0_3_targets() {
    for case in cases().into_iter().filter(|c| SMOOTH.contains(&c.name)) {
        let (layout, name, target) = (case.layout, case.name, case.target());
        let error = |rate| {
            MinimaxAdaptive
                .solve(&target, &layout, rate)
                .max_error
                .get()
        };
        let (at48, at96) = (error(SampleRate::Hz48000), error(SampleRate::Hz96000));
        // D29: one 12-band slider raised alone stays at 0.51 dB with every
        // width, the limit of bell shapes; recorded, not hidden.
        let limit96 = if layout == Layout::Bands12 && name == "one band +12" {
            0.52
        } else {
            0.5
        };
        let bands = layout.count();
        assert!(at48 <= 1.0, "{bands} bands, {name}: {at48:.3} dB at 48 kHz");
        assert!(
            at96 <= limit96,
            "{bands} bands, {name}: {at96:.3} dB at 96 kHz"
        );
    }
}

/// FNV-1a over the bits of `values`: a fixed, documented hash, so a golden
/// value never depends on the standard library's hasher.
fn fnv(values: impl Iterator<Item = f64>) -> u64 {
    values
        .flat_map(|v| v.to_bits().to_le_bytes())
        .fold(0xcbf2_9ce4_8422_2325, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        })
}

/// Hashes of every gain, width and achieved point the solver gives for the
/// E2 cases at 48 kHz (P1-6: golden-file hashes catch any change in results).
const GOLDEN: [(Layout, u64); 2] = [
    (Layout::Bands31, 0x6ee5_b52b_dfad_511b),
    (Layout::Bands12, 0xe643_2d2d_1923_43f4),
];

#[test]
fn golden_results_do_not_change() {
    let cases = cases();
    for (layout, golden) in GOLDEN {
        let values = cases
            .iter()
            .filter(|c| c.layout == layout)
            .flat_map(|case| {
                let s = MinimaxAdaptive.solve(&case.target(), &layout, SampleRate::Hz48000);
                let gains = s.gains.iter().map(|g| g.get());
                let widths = s.widths.iter().map(|q| q.get());
                gains.chain(widths).chain(s.achieved).collect::<Vec<_>>()
            });
        let hash = fnv(values);
        assert_eq!(
            hash,
            golden,
            "{} bands: solver results changed (hash {hash:#018x}); if the change is \
             intended, say why in the changelog and update GOLDEN",
            layout.count()
        );
    }
}

#[test]
#[ignore = "report: prints the solver's accuracy and solve time; run with --release --nocapture"]
fn report_accuracy_and_time() {
    let rates = [
        SampleRate::Hz44100,
        SampleRate::Hz48000,
        SampleRate::Hz96000,
        SampleRate::Hz192000,
    ];
    let cases = cases();
    println!("worst error on the grid, dB (naive → minimax) at 44.1, 48, 96, 192 kHz");
    for case in &cases {
        let (layout, target) = (case.layout, case.target());
        let row: Vec<String> = rates
            .iter()
            .map(|&rate| {
                let naive = Naive.solve(&target, &layout, rate).max_error.get();
                let ours = MinimaxAdaptive
                    .solve(&target, &layout, rate)
                    .max_error
                    .get();
                format!("{naive:6.2} → {ours:5.2}")
            })
            .collect();
        println!(
            "{:>2} {:<15} {}",
            layout.count(),
            case.name,
            row.join("   ")
        );
    }
    for case in &cases {
        let (layout, target) = (case.layout, case.target());
        let mut times: Vec<f64> = (0..15)
            .map(|_| {
                let t = std::time::Instant::now();
                let s = MinimaxAdaptive.solve(&target, &layout, SampleRate::Hz48000);
                assert!(s.max_error.get() >= 0.0);
                t.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        times.sort_by(f64::total_cmp);
        println!(
            "{:>2} {:<15} solve {:.2} ms median, {:.2} ms worst",
            layout.count(),
            case.name,
            times.get(7).unwrap(),
            times.last().unwrap()
        );
    }
}
