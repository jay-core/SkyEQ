use std::f64::consts::PI;
use std::vec::Vec;

use super::*;

const RATE: SampleRate = SampleRate::Hz48000;
const FS: f64 = 48_000.0;
const PER_MS: u32 = 48;

fn layers(draft: &LayerDraft) -> Layers<2> {
    Layers::new(&LayerSettings::design(draft, RATE).unwrap())
}

fn draft() -> LayerDraft {
    LayerDraft::OFF
}

fn run(layers: &mut Layers<2>, left: &[f64], right: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let mut out = (Vec::new(), Vec::new());
    for (l, r) in left.chunks(CHUNK).zip(right.chunks(CHUNK)) {
        let mut chunk = Chunk::<2>::SILENT;
        chunk.len = l.len();
        let [a, b] = &mut chunk.lanes;
        a.iter_mut().zip(l).for_each(|(s, x)| *s = *x);
        b.iter_mut().zip(r).for_each(|(s, x)| *s = *x);
        layers.run(&mut chunk);
        let [a, b] = &chunk.lanes;
        out.0.extend_from_slice(&a[..l.len()]);
        out.1.extend_from_slice(&b[..l.len()]);
    }
    out
}

fn sine(hz: f64, amp: f64, ms: u32) -> Vec<f64> {
    (0..ms * PER_MS)
        .map(|i| amp * (2.0 * PI * hz * f64::from(i) / FS).sin())
        .collect()
}

fn noise(seed: u32, n: usize) -> Vec<f64> {
    let mut x = seed;
    (0..n)
        .map(|_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f64::from(x >> 8) / f64::from(1_u32 << 24) - 0.5
        })
        .collect()
}

fn amplitude(x: &[f64], hz: f64) -> f64 {
    let (re, im) = x.iter().zip(0_u32..).fold((0.0, 0.0), |(re, im), (v, i)| {
        let a = 2.0 * PI * hz * f64::from(i) / FS;
        (re + v * a.cos(), im - v * a.sin())
    });
    2.0 * re.hypot(im) / f64::from(u32::try_from(x.len()).unwrap())
}

fn db(x: f64) -> f64 {
    20.0 * x.log10()
}

fn last(x: &[f64], ms: u32) -> &[f64] {
    &x[x.len() - usize::try_from(ms * PER_MS).unwrap()..]
}

fn bits(x: &[f64]) -> Vec<u64> {
    x.iter().map(|v| v.to_bits()).collect()
}

fn bass(corner: f64, amount: f64) -> VirtualBass {
    VirtualBass {
        corner: Hertz(corner),
        amount: Percent(amount),
    }
}

#[test]
fn neutral_settings_design_as_off_and_leave_every_sample() {
    let neutral = [
        draft(),
        LayerDraft {
            bass: Some(bass(100.0, 0.0)),
            dynamics: Percent(0.0),
            stereo: StereoImage::Width(Percent(100.0)),
        },
        LayerDraft {
            stereo: StereoImage::Crossfeed(Percent(0.0)),
            ..draft()
        },
    ];
    for d in neutral {
        assert!(LayerSettings::design(&d, RATE).unwrap().is_off(), "{d:?}");
    }
    let (l, r) = (noise(1, 4_000), noise(2, 4_000));
    let (a, b) = run(&mut layers(&draft()), &l, &r);
    assert_eq!(bits(&a), bits(&l));
    assert_eq!(bits(&b), bits(&r));
}

#[test]
fn silence_stays_exactly_silent_with_every_layer_on() {
    let all = LayerDraft {
        bass: Some(bass(120.0, 100.0)),
        dynamics: Percent(100.0),
        stereo: StereoImage::Width(Percent(180.0)),
    };
    let zero = vec![0.0; 3_000];
    let (a, b) = run(&mut layers(&all), &zero, &zero);
    assert!(a.iter().chain(&b).all(|x| x.to_bits() == 0));
}

#[test]
fn a_corner_outside_20_to_500_hz_is_refused() {
    for corner in [10.0, 600.0] {
        let d = LayerDraft {
            bass: Some(bass(corner, 100.0)),
            ..draft()
        };
        assert!(matches!(
            LayerSettings::design(&d, RATE),
            Err(UnitError::OutOfRange { .. })
        ));
    }
}

#[test]
fn virtual_bass_adds_the_harmonics_of_40_hz_and_nothing_between() {
    let mut l = layers(&LayerDraft {
        bass: Some(bass(100.0, 100.0)),
        ..draft()
    });
    let x = sine(40.0, 0.25, 3_000);
    let (out, _) = run(&mut l, &x, &x);
    let added: Vec<f64> = out.iter().zip(&x).map(|(o, i)| o - i).collect();
    let tail = last(&added, 1_000);
    for hz in [80.0, 120.0, 160.0] {
        let a = amplitude(tail, hz);
        assert!(a > 0.03 && a < 0.25, "{hz} Hz: {a}");
    }
    for hz in [60.0, 100.0, 140.0, 180.0] {
        let a = amplitude(tail, hz);
        assert!(a < 1e-6, "between the harmonics, {hz} Hz: {a}");
    }
    assert!(
        amplitude(tail, 40.0) < 0.1 * 0.25,
        "the fundamental stays within 1 dB"
    );
}

#[test]
fn virtual_bass_adds_nothing_to_a_1_khz_tone() {
    let mut l = layers(&LayerDraft {
        bass: Some(bass(100.0, 100.0)),
        ..draft()
    });
    let x = sine(1_000.0, 0.5, 1_000);
    let (out, _) = run(&mut l, &x, &x);
    let worst = last(&out, 500)
        .iter()
        .zip(last(&x, 500))
        .fold(0.0_f64, |m, (o, i)| m.max((o - i).abs()));
    assert!(worst < 1e-4, "{worst}");
}

fn compressed(level_db: f64, ms: u32, l: &mut Layers<2>) -> Vec<f64> {
    let x = sine(1_000.0, 10f64.powf(level_db / 20.0), ms);
    run(l, &x, &x).0
}

#[test]
fn dynamics_follows_its_static_curve_within_a_quarter_db() {
    let full = LayerDraft {
        dynamics: Percent(100.0),
        ..draft()
    };
    let expected = [
        (-40.0, -36.0),
        (-25.0, -21.0),
        (-20.0, -16.625),
        (-15.0, -13.5),
        (-10.0, -11.0),
        (-3.0, -7.5),
    ];
    for (input, output) in expected {
        let mut l = layers(&full);
        let out = compressed(input, 1_000, &mut l);
        let got = db(amplitude(last(&out, 100), 1_000.0));
        assert!(
            (got - output).abs() < 0.25,
            "{input} dBFS → {got}, not {output}"
        );
    }
}

#[test]
fn dynamics_attack_and_release_are_within_ten_percent() {
    let full = LayerDraft {
        dynamics: Percent(100.0),
        ..draft()
    };
    let mut l = layers(&full);
    let c = l.settings.dynamics.unwrap();
    compressed(-40.0, 500, &mut l);
    assert!(l.reduction.abs() < 1e-12);
    let loud = -4.0;
    let target = c.curve(loud);
    let attack_at = |t: f64| target * (1.0 - (-t / ATTACK_S).exp());
    compressed(loud, 10, &mut l);
    let (slow, fast) = (attack_at(0.009), attack_at(0.011));
    assert!(
        l.reduction <= slow && l.reduction >= fast,
        "after 10 ms {} dB, between {slow} and {fast}",
        l.reduction
    );
    compressed(loud, 500, &mut l);
    let settled = l.reduction;
    assert!((settled - target).abs() < 0.05, "{settled} vs {target}");
    let release_at = |t: f64| c.curve(loud - 20.0 * (t / RELEASE_S).exp().log10());
    let quiet = vec![0.0; usize::try_from(150 * PER_MS).unwrap()];
    run(&mut l, &quiet, &quiet);
    let (slow, fast) = (release_at(0.135), release_at(0.165));
    assert!(
        l.reduction <= fast && l.reduction >= slow,
        "after 150 ms {} dB, between {slow} and {fast}",
        l.reduction
    );
}

#[test]
fn dynamics_keeps_the_stereo_balance() {
    let mut l = layers(&LayerDraft {
        dynamics: Percent(100.0),
        ..draft()
    });
    let left = sine(500.0, 0.8, 500);
    let right: Vec<f64> = left.iter().map(|x| 0.25 * x).collect();
    let (a, b) = run(&mut l, &left, &right);
    for (x, y) in a.iter().zip(&b).skip(100) {
        assert!((0.25 * x - y).abs() < 1e-12);
    }
}

fn side_gain(width_or_feed: StereoImage, hz: f64) -> f64 {
    let mut l = layers(&LayerDraft {
        stereo: width_or_feed,
        ..draft()
    });
    let s = sine(hz, 0.25, 2_000);
    let minus: Vec<f64> = s.iter().map(|x| -x).collect();
    let (a, b) = run(&mut l, &s, &minus);
    let side: Vec<f64> = a.iter().zip(&b).map(|(x, y)| 0.5 * (x - y)).collect();
    db(amplitude(last(&side, 1_000), hz) / 0.25)
}

#[test]
fn width_0_is_mono_and_200_never_widens_the_bass() {
    let mut mono = layers(&LayerDraft {
        stereo: StereoImage::Width(Percent(0.0)),
        ..draft()
    });
    let (a, b) = run(&mut mono, &noise(3, 5_000), &noise(4, 5_000));
    assert_eq!(bits(&a), bits(&b));

    let wide = StereoImage::Width(Percent(200.0));
    let low = side_gain(wide, 40.0);
    assert!(low.abs() < 1.0, "40 Hz side {low} dB");
    let high = side_gain(wide, 2_000.0);
    assert!((high - 6.02).abs() < 0.3, "2 kHz side {high} dB");

    let centred = noise(5, 5_000);
    let mut l = layers(&LayerDraft {
        stereo: wide,
        ..draft()
    });
    let (a, b) = run(&mut l, &centred, &centred);
    assert_eq!(bits(&a), bits(&centred));
    assert_eq!(bits(&b), bits(&centred));
}

#[test]
fn crossfeed_keeps_mono_exact_and_feeds_only_the_lows_across() {
    let feed = LayerDraft {
        stereo: StereoImage::Crossfeed(Percent(100.0)),
        ..draft()
    };
    let centred = noise(6, 5_000);
    let (a, b) = run(&mut layers(&feed), &centred, &centred);
    assert_eq!(bits(&a), bits(&centred));
    assert_eq!(bits(&b), bits(&centred));

    let other_ear = |hz: f64| {
        let x = sine(hz, 0.5, 2_000);
        let silent = vec![0.0; x.len()];
        let (_, right) = run(&mut layers(&feed), &x, &silent);
        db(amplitude(last(&right, 1_000), hz) / 0.5)
    };
    let low = other_ear(100.0);
    assert!(
        (-12.0..-9.0).contains(&low),
        "100 Hz to the other ear {low} dB"
    );
    let high = other_ear(8_000.0);
    assert!(high < -30.0, "8 kHz to the other ear {high} dB");
}
