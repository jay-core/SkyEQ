use skyeq_core::filter::{Analog, BandSpec, FilterKind, Prototype};
use skyeq_core::units::{Decibels, Hertz};

use super::*;
use crate::device::{ClassDefaults, DeviceClass};

fn spec(kind: FilterKind, hz: f64, db: f64, q: f64) -> BandSpec {
    BandSpec::try_new(kind, hz, db, q).unwrap()
}

fn hz(f: f64) -> Hertz {
    Hertz::try_new(f).unwrap()
}

fn points() -> Vec<f64> {
    (0..=240)
        .map(|k| 20.0 * 2_f64.powf(f64::from(k) / 24.0))
        .take_while(|&f| f <= 20_000.0)
        .collect()
}

fn measured(speaker: &[BandSpec], offset: f64) -> Vec<(f64, f64)> {
    points()
        .into_iter()
        .map(|f| {
            let db: f64 = speaker.iter().map(|b| Analog::magnitude_db(b, hz(f))).sum();
            (f, db + offset)
        })
        .collect()
}

fn flat() -> Curve {
    Curve::Parametric(Vec::new())
}

fn wide(max_boost: f64) -> Limits {
    Limits {
        max_boost,
        low: 40.0,
        high: 16_000.0,
    }
}

fn worst_miss(speaker: &[BandSpec], fix: &Curve, target: &Curve) -> f64 {
    let miss = |f: f64| {
        speaker
            .iter()
            .map(|b| Analog::magnitude_db(b, hz(f)))
            .sum::<f64>()
            + fix.db_at(hz(f))
            - target.db_at(hz(f))
    };
    let band: Vec<f64> = points()
        .into_iter()
        .filter(|f| (200.0..=2_000.0).contains(f))
        .map(miss)
        .collect();
    let level = band.iter().sum::<f64>() / f64::from(u32::try_from(band.len()).unwrap());
    points()
        .into_iter()
        .filter(|f| (60.0..=12_000.0).contains(f))
        .map(|f| (miss(f) - level).abs())
        .fold(0.0, f64::max)
}

fn bells(curve: &Curve) -> usize {
    match curve {
        Curve::Parametric(b) => b.len(),
        Curve::Points(_) => usize::MAX,
    }
}

#[test]
fn the_correction_flattens_a_known_speaker() {
    use FilterKind::{Bell, HighShelf};
    let speaker = [
        spec(Bell, 150.0, 8.0, 2.0),
        spec(Bell, 2_000.0, 5.0, 1.5),
        spec(HighShelf, 10_000.0, -4.0, 0.707),
    ];
    let fix = correction(&measured(&speaker, 3.0), &flat(), &wide(12.0)).unwrap();
    assert!(bells(&fix) <= MAX_BELLS, "{fix:?}");
    let worst = worst_miss(&speaker, &fix, &flat());
    assert!(worst <= 0.5, "worst {worst:.2} dB from flat; {fix:?}");
}

#[test]
fn the_correction_reaches_a_target_not_only_flat() {
    use FilterKind::{Bell, LowShelf};
    let target = Curve::Parametric(vec![spec(LowShelf, 120.0, 4.0, 0.707)]);
    let speaker = [spec(Bell, 3_000.0, -4.0, 1.0)];
    let fix = correction(&measured(&speaker, -2.0), &target, &wide(12.0)).unwrap();
    let worst = worst_miss(&speaker, &fix, &target);
    assert!(worst <= 0.5, "worst {worst:.2} dB from the target; {fix:?}");
}

#[test]
fn a_flat_speaker_needs_no_correction() {
    let fix = correction(&measured(&[], 7.5), &flat(), &wide(6.0)).unwrap();
    assert_eq!(bells(&fix), 0, "{fix:?}");
}

#[test]
fn the_correction_stays_within_its_limits() {
    use FilterKind::Bell;
    let dip = [spec(Bell, 4_000.0, -20.0, 4.0)];
    let fix = correction(&measured(&dip, 0.0), &flat(), &wide(6.0)).unwrap();
    let most = points()
        .into_iter()
        .map(|f| fix.db_at(hz(f)))
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(most <= 6.05, "boost {most:.2} dB past +6; {fix:?}");
    assert!(
        most >= 5.0,
        "the dip is filled as far as allowed: {most:.2}"
    );
    let peak = [spec(Bell, 5_000.0, 18.0, 4.0)];
    let fix = correction(&measured(&peak, 0.0), &flat(), &wide(6.0)).unwrap();
    let least = points()
        .into_iter()
        .map(|f| fix.db_at(hz(f)))
        .fold(f64::INFINITY, f64::min);
    assert!(
        least >= -MAX_CUT_DB - 0.05,
        "cut {least:.2} dB past −12; {fix:?}"
    );
    assert!(
        least <= -11.0,
        "the peak is cut as far as allowed: {least:.2}"
    );
}

#[test]
fn nothing_is_chased_below_the_floor() {
    use FilterKind::HighPass;
    let mut device = DeviceProfile::defaults(DeviceClass::LaptopSpeakers, "test");
    device.floor = Some(hz(150.0));
    device.max_boost = Decibels::try_new(12.0).unwrap();
    let limits = Limits::of(&device);
    assert!((limits.low - 150.0).abs() < 1e-9);
    assert!((limits.max_boost - 12.0).abs() < 1e-9);
    let rolls_off = [spec(HighPass, 150.0, 0.0, 0.707)];
    let fix = correction(&measured(&rolls_off, 0.0), &flat(), &limits).unwrap();
    for f in points().into_iter().filter(|&f| f <= 75.0) {
        let c = fix.db_at(hz(f));
        assert!(c.abs() <= 1.0, "{f:.0} Hz below the floor gets {c:.2} dB");
    }
}

#[test]
fn an_unknown_floor_is_corrected_from_40_hz_and_a_class_from_its_own() {
    let limits = Limits::of(&DeviceProfile::defaults(DeviceClass::Unknown, "test"));
    assert!((limits.low - 40.0).abs() < 1e-9);
    assert!((limits.high - 16_000.0).abs() < 1e-9);
    let laptop = Limits::of(&DeviceProfile::defaults(
        DeviceClass::LaptopSpeakers,
        "test",
    ));
    assert!((laptop.low - 150.0).abs() < 1e-9);
}

#[test]
fn bad_measurements_are_refused() {
    let limits = wide(6.0);
    assert_eq!(
        correction(&[(1_000.0, 0.0)], &flat(), &limits),
        Err(CorrectError::TooFew)
    );
    assert_eq!(
        correction(&[(20.0, 0.0), (100.0, 0.0)], &flat(), &limits),
        Err(CorrectError::TooFew)
    );
    assert_eq!(
        correction(&[(500.0, f64::NAN), (1_000.0, 0.0)], &flat(), &limits),
        Err(CorrectError::NotFinite)
    );
    assert_eq!(
        correction(&[(0.0, 0.0), (1_000.0, 0.0)], &flat(), &limits),
        Err(CorrectError::NotFinite)
    );
}
