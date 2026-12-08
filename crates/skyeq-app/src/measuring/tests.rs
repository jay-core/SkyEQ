use skyeq_core::filter::{BandDesign, BandSpec, FilterKind, Matched, Probe};
use skyeq_core::section::{Section, Svf};
use skyeq_core::units::Normalize;
use skyeq_engine::device::{ClassDefaults, DeviceClass};

use super::*;

const RATE: SampleRate = SampleRate::Hz48000;

fn speaker() -> Vec<BandSpec> {
    use FilterKind::Bell;
    [(Bell, 200.0, 5.0, 1.5), (Bell, 3_000.0, -4.0, 2.0)]
        .map(|(kind, hz, db, q)| BandSpec::try_new(kind, hz, db, q).unwrap())
        .to_vec()
}

fn truth(hz: f64) -> f64 {
    let probe = Probe::new(Hertz::try_new(hz).unwrap().normalize(RATE).unwrap());
    speaker()
        .iter()
        .map(|b| Matched::design(b, RATE).unwrap().magnitude_db_at(&probe))
        .sum()
}

struct Room {
    delay: usize,
    noise: f64,
    gain: f64,
}

const QUIET_ROOM: Room = Room {
    delay: 11_040,
    noise: 3e-4,
    gain: 1.0,
};

fn recording(plan: &Plan, room: &Room) -> Vec<f64> {
    let mut sections: Vec<Svf> = speaker()
        .iter()
        .map(|b| {
            let mut s = Svf::UNITY;
            s.set(&Matched::design(b, RATE).unwrap());
            s
        })
        .collect();
    let mut out = vec![0.0; room.delay];
    out.extend(
        plan.signal()
            .iter()
            .map(|&x| room.gain * sections.iter_mut().fold(f64::from(x), |acc, s| s.tick(acc))),
    );
    out.resize(plan.record_len(), 0.0);
    let mut seed = 0x2545_f491_u32;
    for x in &mut out {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *x += room.noise * (2.0 * f64::from(seed >> 8) / f64::from(1_u32 << 24) - 1.0);
    }
    out
}

fn plan() -> Plan {
    Plan::for_device(&DeviceProfile::defaults(DeviceClass::Unknown, "test"), RATE).unwrap()
}

#[test]
fn a_speaker_reads_true_through_latency_and_noise() {
    let plan = plan();
    let reading = plan.read(&recording(&plan, &QUIET_ROOM)).unwrap();
    let (low, high) = plan.band();
    let mut worst: f64 = 0.0;
    for &(hz, db) in reading
        .response
        .iter()
        .filter(|(f, _)| (low..=high).contains(f))
    {
        worst = worst.max((db - truth(hz)).abs());
    }
    assert!(worst <= 0.5, "worst {worst:.2} dB from the speaker");
    assert!(
        (reading.latency_s - 0.23).abs() < 0.001,
        "latency {:.4} s",
        reading.latency_s
    );
    assert!(
        reading.margin_db > 40.0,
        "margin {:.1} dB",
        reading.margin_db
    );
    assert!(
        reading.spread_db < 0.5,
        "spread {:.2} dB",
        reading.spread_db
    );
}

#[test]
fn a_noisy_room_is_too_quiet() {
    let plan = plan();
    let loud_room = Room {
        noise: 0.2,
        ..QUIET_ROOM
    };
    let got = plan.read(&recording(&plan, &loud_room));
    assert!(
        matches!(got, Err(ReadError::TooQuiet { margin_db }) if margin_db < MIN_MARGIN_DB),
        "{:?}",
        got.map(|r| (r.margin_db, r.spread_db))
    );
}

#[test]
fn a_clipping_recording_is_too_loud() {
    let plan = plan();
    let hot = Room {
        gain: 8.0,
        ..QUIET_ROOM
    };
    assert_eq!(plan.read(&recording(&plan, &hot)), Err(ReadError::TooLoud));
}

#[test]
fn a_short_clap_barely_moves_the_reading() {
    let plan = plan();
    let mut recorded = recording(&plan, &QUIET_ROOM);
    let period = plan.period();
    let at = QUIET_ROOM.delay + 2 * period + period / 3;
    let mut seed = 7_u32;
    for x in recorded.iter_mut().skip(at).take(2_400) {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *x += 0.3 * (2.0 * f64::from(seed >> 8) / f64::from(1_u32 << 24) - 1.0);
    }
    let reading = plan.read(&recorded).unwrap();
    assert!(
        reading.spread_db < 1.0,
        "spread {:.2} dB",
        reading.spread_db
    );
}

#[test]
fn a_change_between_sweeps_is_not_repeatable() {
    let plan = plan();
    let mut recorded = recording(&plan, &QUIET_ROOM);
    let third = QUIET_ROOM.delay + 3 * plan.period();
    for x in recorded.iter_mut().skip(third) {
        *x *= 0.5;
    }
    let got = plan.read(&recorded);
    assert!(
        matches!(got, Err(ReadError::NotRepeatable { spread_db, .. }) if spread_db > MAX_SPREAD_DB),
        "{:?}",
        got.map(|r| (r.margin_db, r.spread_db))
    );
}

#[test]
fn silence_is_refused() {
    let plan = plan();
    assert_eq!(
        plan.read(&vec![0.0; plan.record_len()]),
        Err(ReadError::Measure(MeasureError::Silent))
    );
    assert_eq!(
        plan.read(&recording(&plan, &QUIET_ROOM)[..plan.period()]),
        Err(ReadError::Measure(MeasureError::TooShort))
    );
}

#[test]
fn the_sweep_starts_at_half_the_floor_and_the_correction_within_it() {
    let laptop = DeviceProfile::defaults(DeviceClass::LaptopSpeakers, "test");
    let plan = Plan::for_device(&laptop, RATE).unwrap();
    assert!((plan.band().0 - 112.5).abs() < 1e-9);
    assert!((plan.limits(&laptop).low - 150.0).abs() < 1e-9);
    let unknown = DeviceProfile::defaults(DeviceClass::Unknown, "test");
    let plan = Plan::for_device(&unknown, RATE).unwrap();
    assert!((plan.band().0 - 30.0).abs() < 1e-9);
    assert!((plan.limits(&unknown).low - 40.0).abs() < 1e-9);
    let peak = plan.signal().iter().fold(0.0_f32, |m, x| m.max(x.abs()));
    assert!((20.0 * f64::from(peak).log10() - LEVEL_DBFS).abs() < 0.01);
}

#[test]
fn a_rehearsal_reads_as_its_speaker() {
    let plan = plan();
    let reading = plan
        .read(&plan.rehearse(&speaker(), 2_000).unwrap())
        .unwrap();
    let (low, high) = plan.band();
    let worst = reading
        .response
        .iter()
        .filter(|(f, _)| (low..=high).contains(f))
        .map(|&(hz, db)| (db - truth(hz)).abs())
        .fold(0.0, f64::max);
    assert!(worst <= 0.5, "worst {worst:.2} dB");
}
