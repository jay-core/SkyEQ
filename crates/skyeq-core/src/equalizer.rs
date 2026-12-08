//! The equalizer: N sections per channel, C channels (concept card P1-3).
//!
//! Sizes are compile-time constants. 12 and 31 bands are [`Eq12`] and
//! [`Eq31`]: the same code, two sizes, no heap.

use crate::block::{CHUNK, Chunk};
use crate::filter::Coeffs;
use crate::section::{Glide, Section, Svf};
use crate::smooth::{Ramp, Smooth, Smoother};
use crate::stage::Stage;
use crate::units::{LinearGain, Samples};

/// The largest equalizer SkyEQ runs: 31 graphic bands, or up to 31
/// parametric filters.
pub const MAX_BANDS: usize = 31;

/// `N` sections of type `S` ([`Section`]) in series for one channel. The
/// bound sits on the definitions, not here, as usual in Rust.
#[derive(Clone, Copy, Debug)]
pub struct Cascade<S, const N: usize> {
    /// The sections, in signal order. Unused ones hold unity.
    pub(crate) sections: [S; N],
}

/// The equalizer for `C` channels: a gain (the preamp) and one
/// [`Cascade`] of `N` [`Svf`] sections per channel. Every channel gets the
/// same settings, so the stereo image is untouched.
#[derive(Clone, Copy, Debug)]
pub struct Equalizer<const N: usize, const C: usize> {
    /// One cascade per channel.
    pub(crate) lanes: [Cascade<Svf, N>; C],
    /// The preamp, gliding.
    pub(crate) gain: Smoother<1>,
}

/// 12 bands, stereo.
pub type Eq12 = Equalizer<12, 2>;

/// 31 bands, stereo.
pub type Eq31 = Equalizer<31, 2>;

/// Retuning an equalizer. Runs on the audio thread when a new snapshot
/// arrives: copies and starts glides only; nothing is designed here.
pub trait Tune<const N: usize> {
    /// Takes new coefficients (unused bands as
    /// [`UNITY`](crate::filter::UNITY)) and a new preamp gain.
    fn tune(&mut self, coeffs: &[Coeffs; N], gain: LinearGain, ramp: Ramp);
}

impl<S: Section, const N: usize> Cascade<S, N> {
    /// All sections at unity.
    pub(crate) const UNITY: Self = Self {
        sections: [S::UNITY; N],
    };

    /// Sets every section at once.
    pub(crate) fn set(&mut self, coeffs: &[Coeffs; N]) {
        for (s, c) in self.sections.iter_mut().zip(coeffs) {
            s.set(c);
        }
    }

    /// Clears every section's state.
    pub(crate) fn reset(&mut self) {
        for s in &mut self.sections {
            s.reset();
        }
    }

    /// Sets tiny state values to exactly 0 (card P1-4b). Once per chunk.
    pub(crate) fn flush(&mut self) {
        for s in &mut self.sections {
            s.flush();
        }
    }
}

/// One frame through every lane's cascade, a section at a time across the
/// lanes, so the CPU overlaps the lanes' independent arithmetic. Each lane
/// computes exactly what running its sections in order on its own would.
pub(crate) fn tick_lanes<S: Section, const N: usize, const C: usize>(
    lanes: &mut [Cascade<S, N>; C],
    frame: &mut [f64; C],
) {
    for s in 0..N {
        for (x, lane) in frame.iter_mut().zip(lanes.iter_mut()) {
            if let Some(section) = lane.sections.get_mut(s) {
                *x = section.tick(*x);
            }
        }
    }
}

/// Runs `chunk` through one cascade per lane, frame by frame, after
/// `before` has had each sample. Each lane computes exactly what running
/// its cascade on its own would.
pub(crate) fn run_lanes<S: Section, const N: usize, const C: usize>(
    lanes: &mut [Cascade<S, N>; C],
    chunk: &mut Chunk<C>,
    before: impl Fn(usize, f64) -> f64,
) {
    for i in 0..chunk.len.min(CHUNK) {
        let mut frame = [0.0; C];
        for (y, lane) in frame.iter_mut().zip(&chunk.lanes) {
            *y = lane.get(i).map_or(0.0, |x| before(i, *x));
        }
        tick_lanes(lanes, &mut frame);
        for (lane, y) in chunk.lanes.iter_mut().zip(frame) {
            if let Some(x) = lane.get_mut(i) {
                *x = y;
            }
        }
    }
    for lane in lanes {
        lane.flush();
    }
}

impl<const N: usize, const C: usize> Equalizer<N, C> {
    /// Flat, gain ×1, state cleared: output equals input bit for bit.
    pub(crate) const FLAT: Self = Self {
        lanes: [Cascade::UNITY; C],
        gain: Smoother::at([1.0]),
    };
}

impl<const N: usize, const C: usize> Tune<N> for Equalizer<N, C> {
    fn tune(&mut self, coeffs: &[Coeffs; N], gain: LinearGain, ramp: Ramp) {
        for lane in &mut self.lanes {
            for (s, c) in lane.sections.iter_mut().zip(coeffs) {
                s.glide_to(c, ramp);
            }
        }
        self.gain.retarget([gain.0], ramp);
    }
}

impl<const N: usize, const C: usize> Stage<C> for Equalizer<N, C> {
    fn run(&mut self, chunk: &mut Chunk<C>) {
        // The preamp advances once per frame, shared by every channel.
        let mut gains = [0.0; CHUNK];
        for g in gains.iter_mut().take(chunk.len) {
            *g = self.gain.advance()[0];
        }
        run_lanes(&mut self.lanes, chunk, |i, x| {
            x * gains.get(i).copied().unwrap_or(0.0)
        });
    }

    fn reset(&mut self) {
        for lane in &mut self.lanes {
            lane.reset();
        }
    }

    fn latency(&self) -> Samples {
        Samples(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::{BandDesign, FilterKind, Matched, UNITY};
    use crate::section::tests::{Lcg, band};
    use crate::units::{Rate, SampleRate};

    fn noise_chunk<const C: usize>(seed: u64) -> Chunk<C> {
        let mut n = Lcg(seed);
        let mut c = Chunk::<C>::SILENT;
        for lane in &mut c.lanes {
            for x in lane.iter_mut() {
                *x = 0.5 * n.next();
            }
        }
        c.len = CHUNK;
        c
    }

    #[test]
    fn a_flat_equalizer_is_bit_transparent() {
        let mut eq = Eq31::FLAT;
        for seed in 1..50 {
            let input = noise_chunk::<2>(seed);
            let mut out = input;
            eq.run(&mut out);
            for (a, b) in input.lanes.iter().flatten().zip(out.lanes.iter().flatten()) {
                assert_eq!(a.to_bits(), b.to_bits());
            }
        }
    }

    #[test]
    fn twelve_and_thirty_one_bands_are_the_same_code() {
        // A 12-band equalizer and a 31-band one with the same 12 bands (the
        // other 19 at unity) give identical output.
        let rate = SampleRate::Hz48000;
        let mut c12 = [UNITY; 12];
        let mut c31 = [UNITY; 31];
        for (k, (a, b)) in (0_u32..).zip(c12.iter_mut().zip(c31.iter_mut())) {
            let k = f64::from(k);
            let f = 20.0 * libm::pow(1000.0, (k + 0.5) / 12.0);
            let c = Matched::design(&band(FilterKind::Bell, f, 6.0 - k, 1.7), rate).unwrap();
            *a = c;
            *b = c;
        }
        let (mut e12, mut e31) = (Eq12::FLAT, Eq31::FLAT);
        e12.tune(&c12, LinearGain::UNITY, Ramp::Jump);
        e31.tune(&c31, LinearGain::UNITY, Ramp::Jump);
        for seed in 1..10 {
            let (mut a, mut b) = (noise_chunk::<2>(seed), noise_chunk::<2>(seed));
            e12.run(&mut a);
            e31.run(&mut b);
            for (x, y) in a.lanes.iter().flatten().zip(b.lanes.iter().flatten()) {
                assert_eq!(x.to_bits(), y.to_bits());
            }
        }
    }

    #[test]
    fn preamp_glides_over_exactly_twenty_ms() {
        let rate = SampleRate::Hz48000;
        let frames = rate.frames(crate::smooth::GLIDE);
        let mut eq = Eq12::FLAT;
        eq.tune(&[UNITY; 12], LinearGain(0.5), Ramp::Glide(frames));
        let mut ones = Chunk::<2>::SILENT;
        ones.len = CHUNK;
        let mut seen = Vec::new();
        for _ in 0..(frames.0 as usize / CHUNK + 2) {
            let mut c = ones;
            for lane in &mut c.lanes {
                lane.fill(1.0);
            }
            eq.run(&mut c);
            seen.extend_from_slice(&c.lanes[0]);
        }
        assert!((seen[0] - (1.0 - 0.5 / 960.0)).abs() < 1e-12, "first step");
        assert!(
            (seen[958] - (0.5 + 0.5 / 960.0)).abs() < 1e-9,
            "next to last step"
        );
        let half = 0.5_f64.to_bits();
        assert_eq!(
            seen[959].to_bits(),
            half,
            "lands exactly after 960 frames (20 ms)"
        );
        assert!(seen[960..].iter().all(|x| x.to_bits() == half));
    }

    #[test]
    fn p1_4b_silence_never_leaves_a_denormal_in_the_state() {
        // A 1 kHz bell rings down in silence; its state would pass through
        // the denormal range after about 11 000 frames.
        let c = Matched::design(
            &band(FilterKind::Bell, 1000.0, 6.0, 1.0),
            SampleRate::Hz48000,
        )
        .unwrap();
        let states = |eq: &Eq12| -> Vec<f64> {
            eq.lanes
                .iter()
                .flat_map(|l| l.sections.iter().flat_map(|s| [s.ic1eq, s.ic2eq]))
                .collect()
        };
        let mut eq = Eq12::FLAT;
        eq.tune(&[c; 12], LinearGain::UNITY, Ramp::Jump);
        let mut burst = noise_chunk::<2>(4);
        eq.run(&mut burst);
        for _ in 0..200 {
            let mut silence = Chunk::<2>::SILENT;
            silence.len = CHUNK;
            eq.run(&mut silence);
            assert!(states(&eq).iter().all(|x| !x.is_subnormal()));
        }
        assert!(
            states(&eq).iter().all(|x| x.to_bits() == 0),
            "all exactly 0"
        );

        // Without the flush the same decay does go denormal: the test bites.
        let mut svf = Svf::UNITY;
        svf.set(&c);
        svf.tick(1.0);
        let went_denormal = (0..200 * CHUNK).any(|_| {
            svf.tick(0.0);
            svf.ic1eq.is_subnormal() || svf.ic2eq.is_subnormal()
        });
        assert!(went_denormal);
    }
}
