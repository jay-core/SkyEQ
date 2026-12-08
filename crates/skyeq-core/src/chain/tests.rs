use super::*;
use crate::block::CHUNK;
use crate::filter::{BandSpec, FilterKind};
use crate::layers::{LayerDraft, StereoImage, VirtualBass};
use crate::params::{Draft, Seal};
use crate::protect::{Configure, ProtectSettings};
use crate::units::{Decibels, Hertz, Percent, Q, SampleRate};

const RATE: SampleRate = SampleRate::Hz48000;

fn snap(draft: &Draft<4>, generation: u64) -> ParamSnapshot<4> {
    ParamSnapshot::seal(draft, RATE, &ProtectSettings::unknown_device(), generation).unwrap()
}

fn bell() -> Draft<4> {
    let mut d = Draft::FLAT;
    d.bands[0] = Some(BandSpec {
        kind: FilterKind::Bell,
        freq: Hertz(1_000.0),
        gain: Decibels(6.0),
        q: Q(1.0),
    });
    d.preamp = Decibels(-3.0);
    d.transition = Transition::Crossfade;
    d
}

fn club() -> LayerDraft {
    LayerDraft {
        bass: Some(VirtualBass {
            corner: Hertz(100.0),
            amount: Percent(80.0),
        }),
        dynamics: Percent(50.0),
        stereo: StereoImage::Width(Percent(150.0)),
    }
}

fn with_layers(layers: LayerDraft) -> Draft<4> {
    Draft {
        layers,
        ..Draft::FLAT
    }
}

fn noise_chunk(seed: u32) -> Chunk<2> {
    let mut x = seed.wrapping_mul(2_654_435_761);
    let mut chunk = Chunk::<2>::SILENT;
    chunk.len = CHUNK;
    for lane in &mut chunk.lanes {
        for s in lane.iter_mut() {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *s = 0.4 * (f64::from(x >> 8) / f64::from(1_u32 << 24) - 0.5);
        }
    }
    chunk
}

fn bits(c: &Chunk<2>) -> Vec<u64> {
    c.lanes.iter().flatten().map(|x| x.to_bits()).collect()
}

fn run_until_still(chain: &mut Chain<4, 2>, seed: &mut u32) {
    for _ in 0..100 {
        if !chain.fade.is_active() {
            return;
        }
        *seed += 1;
        chain.run(&mut noise_chunk(*seed));
    }
    panic!("the fade never ended");
}

#[test]
fn with_layers_off_the_chain_is_its_eq_then_protect() {
    let s = snap(&bell(), 1);
    assert!(s.layers.is_off());
    let mut chain = Chain::<4, 2>::build(&s);
    let mut eq = Equalizer::<4, 2>::FLAT;
    eq.tune(&s.coeffs, s.gain, Ramp::Jump);
    let mut protect = Protect::<2>::new(&s);
    for seed in 0..60 {
        let mut through_chain = noise_chunk(seed);
        let mut by_hand = through_chain;
        chain.run(&mut through_chain);
        eq.run(&mut by_hand);
        protect.run(&mut by_hand);
        assert_eq!(bits(&through_chain), bits(&by_hand), "chunk {seed}");
    }
}

#[test]
fn a_change_of_layers_crossfades_even_when_a_glide_was_asked() {
    let mut chain = Chain::<4, 2>::build(&snap(&Draft::FLAT, 1));
    let glide = with_layers(club());
    assert_eq!(glide.transition, Transition::Glide);
    let s = snap(&glide, 2);
    chain.apply(&s);
    assert!(chain.fade.is_active(), "a layer change crossfades");
    assert_eq!(*chain.live_layers(), s.layers);
    let mut seed = 0;
    run_until_still(&mut chain, &mut seed);
    chain.apply(&snap(&glide, 3));
    assert!(
        !chain.fade.is_active(),
        "the same layers with a glide glide"
    );
}

#[test]
fn layers_asked_for_during_a_fade_get_a_fade_of_their_own_after_it() {
    let mut chain = Chain::<4, 2>::build(&snap(&Draft::FLAT, 1));
    chain.apply(&snap(&bell(), 2));
    assert!(chain.fade.is_active());
    let mut seed = 0;
    for _ in 0..5 {
        seed += 1;
        chain.run(&mut noise_chunk(seed));
    }
    let layered = snap(
        &Draft {
            layers: club(),
            transition: Transition::Glide,
            ..bell()
        },
        3,
    );
    let live = chain.live;
    chain.apply(&layered);
    assert_eq!(chain.live, live, "the running fade was not restarted");
    assert_eq!(chain.pending, Some(layered.layers));
    assert!(chain.live_layers().is_off());
    let mut fades = 0;
    while chain.pending.is_some() || chain.fade.is_active() {
        let before = chain.live;
        seed += 1;
        chain.run(&mut noise_chunk(seed));
        if chain.live != before {
            fades += 1;
        }
        assert!(seed < 200, "the layers never arrived");
    }
    assert_eq!(fades, 1, "one more fade, for the layers");
    assert_eq!(*chain.live_layers(), layered.layers);
}

#[test]
fn bypass_turns_the_layers_off_and_protect_stays() {
    let s = snap(
        &Draft {
            bypass: true,
            ..with_layers(club())
        },
        1,
    );
    assert!(s.layers.is_off());
    assert!(!snap(&with_layers(club()), 2).layers.is_off());
}
