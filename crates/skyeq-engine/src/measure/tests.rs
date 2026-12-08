use skyeq_core::filter::{BandDesign, BandSpec, Coeffs, FilterKind, Matched, Probe};
use skyeq_core::section::{Section, Svf};
use skyeq_core::units::{Decibels, Normalize, Q};

use super::*;

const RATE: SampleRate = SampleRate::Hz48000;

fn sweep() -> Sweep {
    Sweep::new(
        RATE,
        Hertz::try_new(20.0).unwrap(),
        Hertz::try_new(20_000.0).unwrap(),
        Seconds::try_new(2.0).unwrap(),
    )
    .unwrap()
}

fn eq() -> Vec<Coeffs> {
    use FilterKind::{Bell, HighShelf, LowShelf};
    [
        (LowShelf, 100.0, -4.0, 0.707),
        (Bell, 1_000.0, 6.0, 1.0),
        (Bell, 3_000.0, -3.0, 2.0),
        (HighShelf, 8_000.0, 3.0, 0.707),
    ]
    .map(|(kind, hz, db, q)| {
        let spec = BandSpec {
            kind,
            freq: Hertz::try_new(hz).unwrap(),
            gain: Decibels::try_new(db).unwrap(),
            q: Q::try_new(q).unwrap(),
        };
        Matched::design(&spec, RATE).unwrap()
    })
    .to_vec()
}

fn through(coeffs: &[Coeffs], x: &[f64]) -> Vec<f64> {
    let mut sections: Vec<Svf> = coeffs
        .iter()
        .map(|c| {
            let mut s = Svf::UNITY;
            s.set(c);
            s
        })
        .collect();
    x.iter()
        .map(|&v| sections.iter_mut().fold(v, |acc, s| s.tick(acc)))
        .collect()
}

fn truth(coeffs: &[Coeffs], hz: f64) -> f64 {
    let probe = Probe::new(Hertz::try_new(hz).unwrap().normalize(RATE).unwrap());
    coeffs.iter().map(|c| c.magnitude_db_at(&probe)).sum()
}

fn third_octaves() -> Vec<f64> {
    (-14..=12)
        .map(|n| 1_000.0 * 10_f64.powf(f64::from(n) / 10.0))
        .collect()
}

fn played(s: &Sweep, level: f64) -> Vec<f64> {
    let mut x: Vec<f64> = s.signal().iter().map(|v| level * v).collect();
    x.resize(x.len() + 24_000, 0.0);
    x
}

fn noise(seed: u32, len: usize, amp: f64) -> Vec<f64> {
    let mut x = seed.wrapping_mul(2_654_435_761);
    (0..len)
        .map(|_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            amp * (2.0 * f64::from(x >> 8) / f64::from(1_u32 << 24) - 1.0)
        })
        .collect()
}

#[test]
fn a_recording_of_the_sweep_itself_reads_0_db() {
    let s = sweep();
    let points = third_octaves();
    let got = s.response(&played(&s, 1.0), &points, 6.0).unwrap();
    for (hz, db) in points.iter().zip(&got) {
        assert!(db.abs() < 0.05, "{hz:.0} Hz: {db:.3} dB");
    }
}

#[test]
fn a_known_eq_through_noise_reads_true_within_half_a_db_repeatably() {
    let s = sweep();
    let eq = eq();
    let points = third_octaves();
    let level = 0.5;
    let clean = through(&eq, &played(&s, level));
    let mut runs = Vec::new();
    for seed in 1..=5 {
        let recorded: Vec<f64> = clean
            .iter()
            .zip(noise(seed, clean.len(), 0.01))
            .map(|(x, n)| x + n)
            .collect();
        let got = s.response(&recorded, &points, 6.0).unwrap();
        for (hz, db) in points.iter().zip(&got) {
            let expected = truth(&eq, *hz) + 20.0 * level.log10();
            assert!(
                (db - expected).abs() < 0.5,
                "seed {seed}, {hz:.0} Hz: {db:.2} dB, true {expected:.2}"
            );
        }
        runs.push(got);
    }
    let mut worst = (0.0_f64, 0.0_f64);
    for (i, hz) in points.iter().enumerate() {
        let at: Vec<f64> = runs.iter().map(|r| r[i]).collect();
        let mean = at.iter().sum::<f64>() / 5.0;
        let expected = truth(&eq, *hz) + 20.0 * level.log10();
        worst.0 = worst.0.max((mean - expected).abs());
        for db in &at {
            worst.1 = worst.1.max((db - mean).abs());
            assert!(
                (db - mean).abs() < 0.5,
                "{hz:.0} Hz repeats within ±0.5 dB: {at:?}"
            );
        }
    }
    assert!(
        worst.0 < 0.1 && worst.1 < 0.05,
        "well inside the exit: worst error {:.3} dB, spread ±{:.3} dB",
        worst.0,
        worst.1
    );
}

#[test]
fn a_distorting_speaker_does_not_bend_the_measured_response() {
    let s = sweep();
    let eq = eq();
    let points = third_octaves();
    let clipped: Vec<f64> = played(&s, 0.8)
        .iter()
        .map(|x| (2.0 * x).tanh() / 2.0)
        .collect();
    let distortion: f64 = clipped
        .iter()
        .zip(played(&s, 0.8))
        .map(|(c, x)| (c - x).abs())
        .fold(0.0, f64::max);
    assert!(distortion > 0.05, "the speaker distorts: {distortion}");
    let got = s.response(&through(&eq, &clipped), &points, 6.0).unwrap();
    let k = points
        .iter()
        .position(|&hz| (hz - 1_000.0).abs() < 1.0)
        .unwrap();
    let offset = got[k] - truth(&eq, 1_000.0);
    for (hz, db) in points.iter().zip(&got) {
        let expected = truth(&eq, *hz) + offset;
        assert!(
            (db - expected).abs() < 0.5,
            "{hz:.0} Hz: {db:.2} dB, true shape {expected:.2}"
        );
    }
}

#[test]
fn a_short_silent_or_impossible_measurement_is_refused() {
    let s = sweep();
    assert_eq!(
        s.impulse_response(&s.signal()[..1_000]),
        Err(MeasureError::TooShort)
    );
    assert_eq!(
        s.impulse_response(&vec![0.0; s.signal().len() + 100]),
        Err(MeasureError::Silent)
    );
    let hz = |v| Hertz::try_new(v).unwrap();
    let secs = |v| Seconds::try_new(v).unwrap();
    for (low, high, length) in [
        (1_000.0, 500.0, 2.0),
        (20.0, 30_000.0, 2.0),
        (20.0, 20_000.0, 0.1),
    ] {
        assert_eq!(
            Sweep::new(RATE, hz(low), hz(high), secs(length)),
            Err(MeasureError::Band)
        );
    }
}

#[test]
fn the_arrival_is_found_at_any_delay() {
    let s = sweep();
    for delay in [0, 4_321, 40_000] {
        let mut recorded = vec![0.0; delay];
        recorded.extend(through(&eq(), &played(&s, 0.5)));
        recorded.extend(noise(7, 48_000, 0.001));
        let found = s.arrival(&recorded, 96_000).unwrap();
        assert!(
            found.abs_diff(delay) <= 2,
            "delay {delay}: found at {found}"
        );
    }
}
