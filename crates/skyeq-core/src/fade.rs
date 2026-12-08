//! The crossfade for whole-setting changes (concept cards P1-4, P1-4a).
//!
//! A preset, layout or bypass change swaps every band at once; gliding all of
//! them would sweep audibly through in-between curves. Instead the new
//! setting is loaded, silently, into the second half of the
//! [`Chain`](crate::chain::Chain), and the output fades from the old half to
//! the new one over a fixed time. The fade sits **before** Protect, so the
//! −1 dBTP ceiling holds during the fade too.

use crate::block::Chunk;
use crate::units::{Samples, Seconds};

/// How long a crossfade takes: 50 ms.
pub const CROSSFADE: Seconds = Seconds(0.050);

/// The shape of the two gain curves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FadeLaw {
    /// `old = 1 − t`, `new = t`. Keeps the level of **correlated** signals:
    /// two EQ settings applied to the same music.
    EqualGain,
    /// `old = cos(t·π/2)`, `new = sin(t·π/2)`. Keeps the level of
    /// **uncorrelated** signals; with correlated ones it swells by up to
    /// +3 dB half-way.
    EqualPower,
}

/// The law in use: equal-gain, because both halves carry the same music
/// (card P1-4a, approved 2026-12-07). Experiment E5 in P2 measures both laws
/// on real preset changes to confirm it.
pub const FADE_LAW: FadeLaw = FadeLaw::EqualGain;

/// A crossfade in progress, or idle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crossfade {
    /// Frames done.
    pub(crate) at: u32,
    /// Total frames; 0 when idle.
    pub(crate) len: u32,
    /// The law.
    pub(crate) law: FadeLaw,
}

/// Running a crossfade. Fixed cost per frame.
pub trait Fade {
    /// Starts a fade of `len` frames from the beginning (0 frames: idle).
    /// Fades never stack: what to do with a change that arrives mid-fade is
    /// the chain's choice (it glides the incoming half; see
    /// [`Build::apply`](crate::chain::Build::apply)).
    fn start(&mut self, len: Samples, law: FadeLaw);

    /// True while fading.
    fn is_active(&self) -> bool;

    /// Mixes one chunk: `incoming` becomes `old·g_old + new·g_new`. The last
    /// frame of the fade has `g_new = 1` exactly; after it, `incoming` is
    /// left as it is.
    fn mix<const C: usize>(&mut self, outgoing: &Chunk<C>, incoming: &mut Chunk<C>);
}

impl FadeLaw {
    /// `(g_old, g_new)` at position `t` (0 … 1) of the fade.
    pub(crate) fn gains(self, t: f64) -> (f64, f64) {
        match self {
            Self::EqualGain => (1.0 - t, t),
            Self::EqualPower => {
                let a = t * core::f64::consts::FRAC_PI_2;
                (libm::cos(a), libm::sin(a))
            }
        }
    }
}

impl Crossfade {
    /// Not fading.
    pub(crate) const IDLE: Self = Self {
        at: 0,
        len: 0,
        law: FADE_LAW,
    };
}

impl Fade for Crossfade {
    fn start(&mut self, len: Samples, law: FadeLaw) {
        *self = Self {
            at: 0,
            len: len.0,
            law,
        };
    }

    fn is_active(&self) -> bool {
        self.len > 0
    }

    fn mix<const C: usize>(&mut self, outgoing: &Chunk<C>, incoming: &mut Chunk<C>) {
        if self.len == 0 {
            return;
        }
        let total = f64::from(self.len);
        for i in 0..incoming.len {
            if self.at >= self.len {
                break;
            }
            self.at += 1;
            let (g_old, g_new) = self.law.gains(f64::from(self.at) / total);
            for (old, new) in outgoing.lanes.iter().zip(incoming.lanes.iter_mut()) {
                if let (Some(o), Some(x)) = (old.get(i), new.get_mut(i)) {
                    *x = o * g_old + *x * g_new;
                }
            }
        }
        if self.at >= self.len {
            *self = Self::IDLE;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::CHUNK;
    use crate::equalizer::{Eq31, Tune};
    use crate::filter::{BandDesign, FilterKind, Matched, UNITY};
    use crate::section::tests::{Lcg, band};
    use crate::smooth::Ramp;
    use crate::stage::Stage;
    use crate::units::{LinearGain, Rate, SampleRate};

    /// Runs `old` and `new` on the same noise and fades between them with
    /// `law`. Returns the worst level error of the mix, in dB, against the
    /// level the fade should have: `(1 − t)·level_old + t·level_new`,
    /// measured in 5 ms windows.
    fn fade_level_error(old: &Eq31, new: &Eq31, law: FadeLaw) -> f64 {
        let rate = SampleRate::Hz48000;
        let len = rate.frames(CROSSFADE);
        let (mut a, mut b, mut mixer) = (*old, *new, Crossfade::IDLE);
        let mut noise = Lcg(9);
        // Settle both filters for 0.5 s first, then fade.
        let mut chunk = |a: &mut Eq31, b: &mut Eq31| {
            let mut x = Chunk::<2>::SILENT;
            x.len = CHUNK;
            for i in 0..CHUNK {
                let v = 0.3 * noise.next();
                x.lanes[0][i] = v;
                x.lanes[1][i] = v;
            }
            let (mut ya, mut yb) = (x, x);
            a.run(&mut ya);
            b.run(&mut yb);
            (ya, yb)
        };
        for _ in 0..(24_000 / CHUNK) {
            chunk(&mut a, &mut b);
        }
        mixer.start(len, law);
        let (mut mix, mut only_a, mut only_b) = (Vec::new(), Vec::new(), Vec::new());
        while mix.len() < usize::try_from(len.0).unwrap() {
            let (ya, yb) = chunk(&mut a, &mut b);
            let mut m = yb;
            mixer.mix(&ya, &mut m);
            mix.extend_from_slice(&m.lanes[0]);
            only_a.extend_from_slice(&ya.lanes[0]);
            only_b.extend_from_slice(&yb.lanes[0]);
        }
        let rms = |v: &[f64]| (v.iter().map(|x| x * x).sum::<f64>() / 240.0).sqrt();
        let total = f64::from(len.0);
        let mut worst = 0.0_f64;
        for w in 0..(usize::try_from(len.0).unwrap() / 240) {
            let r = w * 240..(w + 1) * 240;
            let t = (f64::from(u32::try_from(w).unwrap()) + 0.5) * 240.0 / total;
            let want = (1.0 - t) * rms(&only_a[r.clone()]) + t * rms(&only_b[r.clone()]);
            worst = worst.max((20.0 * (rms(&mix[r]) / want).log10()).abs());
        }
        worst
    }

    fn preset(bands: &[(FilterKind, f64, f64, f64)]) -> Eq31 {
        let mut coeffs = [UNITY; 31];
        for (c, &(kind, f, db, q)) in coeffs.iter_mut().zip(bands) {
            *c = Matched::design(&band(kind, f, db, q), SampleRate::Hz48000).unwrap();
        }
        let mut eq = Eq31::FLAT;
        eq.tune(&coeffs, LinearGain::UNITY, Ramp::Jump);
        eq
    }

    #[test]
    fn e5_equal_gain_keeps_the_level_through_a_preset_change() {
        let flat = Eq31::FLAT;
        let loudness = preset(&[
            (FilterKind::LowShelf, 120.0, 6.0, 0.7),
            (FilterKind::Bell, 3_000.0, -3.0, 1.0),
            (FilterKind::HighShelf, 8_000.0, 4.0, 0.7),
        ]);
        let vocal = preset(&[
            (FilterKind::Bell, 250.0, -4.0, 1.2),
            (FilterKind::Bell, 2_500.0, 5.0, 1.4),
        ]);
        let mut report = Vec::new();
        for (name, a, b) in [
            ("identical", &loudness, &loudness),
            ("flat → loudness", &flat, &loudness),
            ("loudness → vocal", &loudness, &vocal),
        ] {
            let gain = fade_level_error(a, b, FadeLaw::EqualGain);
            let power = fade_level_error(a, b, FadeLaw::EqualPower);
            report.push(format!(
                "{name}: equal-gain {gain:.2} dB, equal-power {power:.2} dB"
            ));
            assert!(gain < power, "{name}: equal-gain must deviate less");
            assert!(gain < 0.5, "{name}: equal-gain deviates {gain:.2} dB");
        }
        eprintln!(
            "E5 worst level error during a 50 ms fade:\n  {}",
            report.join("\n  ")
        );
    }

    #[test]
    fn fade_ends_exactly_on_the_new_signal_and_then_idles() {
        let mut f = Crossfade::IDLE;
        f.start(Samples(200), FadeLaw::EqualGain);
        let mut old = Chunk::<1>::SILENT;
        old.len = CHUNK;
        old.lanes[0] = [1.0; CHUNK];
        let mut seen = Vec::new();
        for _ in 0..3 {
            let mut new = Chunk::<1>::SILENT;
            new.len = CHUNK;
            f.mix(&old, &mut new);
            seen.extend_from_slice(&new.lanes[0]);
        }
        assert!((seen[0] - (1.0 - 1.0 / 200.0)).abs() < 1e-15);
        assert_eq!(
            seen[199].to_bits(),
            0.0_f64.to_bits(),
            "lands on the new signal"
        );
        assert!(seen[200..].iter().all(|x| x.to_bits() == 0.0_f64.to_bits()));
        assert!(!f.is_active());
    }
}
