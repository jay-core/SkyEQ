//! The simulation layers, after the EQ and before Protect (concept card R-6,
//! research C11).
//!
//! | Layer | What it does |
//! |---|---|
//! | Virtual bass | adds the 2nd, 3rd and 4th harmonics of what lies below a corner |
//! | Dynamics | a gentle, stereo-linked, soft-knee compressor |
//! | Stereo image | width on speakers, crossfeed on headphones |
//!
//! The engine asks in plain units with a [`LayerDraft`]. [`LayerSettings::design`]
//! turns it, off the audio thread, into designed filters and gains. A layer at
//! its neutral setting is designed as off and skipped, so all layers off leave
//! every sample exactly as it was.
//!
//! **Virtual bass.** The band below the corner is split off with a 4th-order
//! Butterworth low-pass and divided by its own envelope, which gives a signal
//! `u` of amplitude 1. For `u = cos θ`, the Chebyshev polynomial `Tₙ(u)` is
//! exactly `cos nθ`, so three polynomials give the three harmonics, each at a
//! fixed share of the band's level whatever that level is. The polynomials
//! used differ from `T₂` and `T₄` by a constant, so that silence stays exactly
//! silent; the band-pass after them removes the constant. The ear hears the
//! missing fundamental from its harmonics.
//!
//! **Dynamics.** A peak detector (instant attack, 150 ms release) feeds a
//! soft-knee gain computer; the gain change is smoothed with a 10 ms attack.
//! Make-up gain equals the reduction at a loud passage (−12 dBFS peak), at most
//! 6 dB, so loudness stays about the same.
//!
//! **Stereo image.** Mid and side: `side' = side + k · F(side)`.
//! - Narrowing: `F` is unity, `k = width − 1`.
//! - Widening: `F` is a 150 Hz high-pass, so bass is never widened.
//! - Crossfeed: `F` is a 700 Hz low-pass and `k < 0`. The low side is reduced:
//!   each ear hears the other channel's lows, as from speakers. A centred
//!   sound has no side and passes exactly.

use crate::block::{CHUNK, Chunk};
use crate::filter::{BandDesign, BandSpec, Coeffs, FilterKind, Matched, UNITY};
use crate::protect::BUTTERWORTH_4;
use crate::section::{Section, Svf, flush};
use crate::stage::Stage;
use crate::units::{Decibels, Hertz, Percent, Q, Rate, SampleRate, Samples, UnitError, validate};

#[cfg(test)]
mod tests;

/// Lowest corner for virtual bass, in Hz.
pub const BASS_CORNER_MIN: f64 = 20.0;
/// Highest corner for virtual bass, in Hz.
pub const BASS_CORNER_MAX: f64 = 500.0;
/// Each harmonic's share: 2nd, 3rd, 4th. They add up to 1, so the harmonics
/// together never exceed the band they come from.
const HARMONICS: [f64; 3] = [0.5, 0.3, 0.2];
/// The virtual-bass envelope's release.
const BASS_RELEASE_S: f64 = 0.3;
/// The envelope never falls below this (−100 dBFS), so the division is safe.
const ENVELOPE_FLOOR: f64 = 1e-5;
/// The compressor's threshold, peak dBFS.
const THRESHOLD_DB: f64 = -20.0;
/// The soft knee's width.
const KNEE_DB: f64 = 10.0;
/// The level whose reduction the make-up gain gives back.
const MAKEUP_AT_DB: f64 = -12.0;
/// The most make-up gain.
const MAKEUP_MAX_DB: f64 = 6.0;
/// The compressor's attack.
const ATTACK_S: f64 = 0.010;
/// The compressor's release.
const RELEASE_S: f64 = 0.150;
/// Side below this is never widened.
const WIDTH_CORNER_HZ: f64 = 150.0;
/// Crossfeed's corner.
const CROSSFEED_CORNER_HZ: f64 = 700.0;
/// Crossfeed's low-pass Q: critically damped, no overshoot.
const CROSSFEED_Q: f64 = 0.5;
/// How much of the low side crossfeed removes at 100 %.
const CROSSFEED_MAX: f64 = 0.6;

/// Virtual bass below `corner`, at `amount` (100 % = the harmonics together as
/// loud as the band; more is held at 100 %).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VirtualBass {
    /// The speaker's floor: harmonics are made of what lies below it.
    pub corner: Hertz,
    /// How much.
    pub amount: Percent,
}

/// The stereo layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StereoImage {
    /// As it is.
    Unchanged,
    /// Speakers: 0 % mono, 100 % unchanged, 200 % twice the side above 150 Hz.
    Width(Percent),
    /// Headphones: 0 % off, 100 % full crossfeed (more is held at 100 %).
    Crossfeed(Percent),
}

/// The engine's request for the layers, in valid units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerDraft {
    /// Virtual bass; `None` = off.
    pub bass: Option<VirtualBass>,
    /// Compression amount: 0 % off, 100 % a 2:1 ratio (more is held at 100 %).
    pub dynamics: Percent,
    /// Width or crossfeed.
    pub stereo: StereoImage,
}

impl LayerDraft {
    /// Every layer off.
    pub const OFF: Self = Self {
        bass: None,
        dynamics: Percent(0.0),
        stereo: StereoImage::Unchanged,
    };
}

/// Virtual bass, designed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BassDesign {
    /// The 4th-order low-pass that splits off the band.
    split: [Coeffs; 2],
    /// The band-pass for the harmonics: a high-pass at the corner, a low-pass
    /// at four times it.
    band: [Coeffs; 2],
    /// The harmonics' gain.
    gain: f64,
    /// The envelope's decay per sample.
    decay: f64,
}

/// Dynamics, designed. Levels in dB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Compressor {
    /// `1/ratio − 1`: the curve's slope above the knee (≤ 0).
    slope: f64,
    /// Make-up gain.
    makeup: f64,
    /// Below this linear peak the curve is flat, so no logarithm is needed.
    knee_start: f64,
    /// The smoothing step of the attack, per sample.
    attack: f64,
    /// The peak detector's decay per sample.
    decay: f64,
}

/// The stereo layer, designed: `side' = side + k · filter(side)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SideFilter {
    /// The filter on the side.
    filter: Coeffs,
    /// How much of the filtered side is added (negative: removed).
    k: f64,
}

/// What the audio thread receives for the layers, inside each
/// [`ParamSnapshot`](crate::params::ParamSnapshot). `None` = off, skipped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerSettings {
    /// Virtual bass.
    pub(crate) bass: Option<BassDesign>,
    /// Dynamics.
    pub(crate) dynamics: Option<Compressor>,
    /// Width or crossfeed.
    pub(crate) stereo: Option<SideFilter>,
}

/// One second-order section of `kind` at `hz`.
fn section(kind: FilterKind, hz: f64, q: f64, rate: SampleRate) -> Result<Coeffs, UnitError> {
    let spec = BandSpec {
        kind,
        freq: Hertz(hz),
        gain: Decibels::ZERO,
        q: Q(q),
    };
    Matched::design(&spec, rate)
}

/// The per-sample step of a one-pole smoother with time constant `seconds`.
fn step(seconds: f64, rate: SampleRate) -> f64 {
    1.0 - libm::exp(-1.0 / (seconds * rate.hz()))
}

/// A percentage as a fraction, held at 1.
fn share(p: Percent) -> f64 {
    (p.0 / 100.0).min(1.0)
}

impl Compressor {
    /// The gain change, in dB (≤ 0), for a peak level in dBFS.
    fn curve(&self, level_db: f64) -> f64 {
        let over = level_db - THRESHOLD_DB;
        if 2.0 * over <= -KNEE_DB {
            0.0
        } else if 2.0 * over < KNEE_DB {
            let t = over + KNEE_DB / 2.0;
            self.slope * t * t / (2.0 * KNEE_DB)
        } else {
            self.slope * over
        }
    }

    /// The compressor at `amount` (0 < amount ≤ 1).
    fn new(amount: f64, rate: SampleRate) -> Self {
        let ratio = 1.0 + amount;
        let mut c = Self {
            slope: 1.0 / ratio - 1.0,
            makeup: 0.0,
            knee_start: libm::pow(10.0, (THRESHOLD_DB - KNEE_DB / 2.0) / 20.0),
            attack: step(ATTACK_S, rate),
            decay: 1.0 - step(RELEASE_S, rate),
        };
        c.makeup = (-c.curve(MAKEUP_AT_DB)).min(MAKEUP_MAX_DB);
        c
    }
}

impl LayerSettings {
    /// Every layer off.
    pub const OFF: Self = Self {
        bass: None,
        dynamics: None,
        stereo: None,
    };

    /// Designs `draft` for `rate`. Off the audio thread.
    ///
    /// # Errors
    /// [`UnitError::OutOfRange`] if the virtual-bass corner is outside
    /// [`BASS_CORNER_MIN`]…[`BASS_CORNER_MAX`]; [`UnitError::AboveNyquist`]
    /// never in practice (every corner is below 2 kHz).
    pub fn design(draft: &LayerDraft, rate: SampleRate) -> Result<Self, UnitError> {
        let bass = match draft.bass {
            Some(b) if b.amount.0 > 0.0 => {
                let hz = validate(b.corner.0, "Hz", BASS_CORNER_MIN, BASS_CORNER_MAX)?;
                let [q1, q2] = BUTTERWORTH_4;
                Some(BassDesign {
                    split: [
                        section(FilterKind::LowPass, hz, q1, rate)?,
                        section(FilterKind::LowPass, hz, q2, rate)?,
                    ],
                    band: [
                        section(FilterKind::HighPass, hz, Q::BUTTERWORTH.0, rate)?,
                        section(FilterKind::LowPass, 4.0 * hz, Q::BUTTERWORTH.0, rate)?,
                    ],
                    gain: share(b.amount),
                    decay: 1.0 - step(BASS_RELEASE_S, rate),
                })
            }
            _ => None,
        };
        let dynamics =
            (draft.dynamics.0 > 0.0).then(|| Compressor::new(share(draft.dynamics), rate));
        let stereo = match draft.stereo {
            StereoImage::Width(w) if w.0 < 100.0 => Some(SideFilter {
                filter: UNITY,
                k: w.0 / 100.0 - 1.0,
            }),
            StereoImage::Width(w) if w.0 > 100.0 => Some(SideFilter {
                filter: section(
                    FilterKind::HighPass,
                    WIDTH_CORNER_HZ,
                    Q::BUTTERWORTH.0,
                    rate,
                )?,
                k: w.0 / 100.0 - 1.0,
            }),
            StereoImage::Crossfeed(a) if a.0 > 0.0 => Some(SideFilter {
                filter: section(FilterKind::LowPass, CROSSFEED_CORNER_HZ, CROSSFEED_Q, rate)?,
                k: -CROSSFEED_MAX * share(a),
            }),
            _ => None,
        };
        Ok(Self {
            bass,
            dynamics,
            stereo,
        })
    }

    /// True if every layer is off.
    #[must_use]
    pub fn is_off(&self) -> bool {
        *self == Self::OFF
    }
}

/// One channel's virtual-bass state.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BassLane {
    /// The split's two sections.
    split: [Svf; 2],
    /// The band-pass's two sections.
    band: [Svf; 2],
    /// The band's peak envelope.
    envelope: f64,
}

impl BassLane {
    /// Cleared, all sections unity.
    const UNITY: Self = Self {
        split: [Svf::UNITY; 2],
        band: [Svf::UNITY; 2],
        envelope: 0.0,
    };

    /// One sample in, the harmonics to add out.
    fn tick(&mut self, x: f64, design: &BassDesign) -> f64 {
        let [s1, s2] = &mut self.split;
        let low = s2.tick(s1.tick(x));
        let peak = low.abs();
        self.envelope = if peak > self.envelope {
            peak
        } else {
            self.envelope * design.decay
        };
        let e = self.envelope.max(ENVELOPE_FLOOR);
        let u = (low / e).clamp(-1.0, 1.0);
        let u2 = u * u;
        let [w2, w3, w4] = HARMONICS;
        let h = w2 * 2.0 * u2 + w3 * u * (4.0 * u2 - 3.0) + w4 * 8.0 * u2 * (u2 - 1.0);
        let [b1, b2] = &mut self.band;
        b2.tick(b1.tick(h * e))
    }

    /// Clears the state.
    fn reset(&mut self) {
        for s in self.split.iter_mut().chain(&mut self.band) {
            s.reset();
        }
        self.envelope = 0.0;
    }

    /// Sets tiny state values to exactly 0 (card P1-4b).
    fn flush(&mut self) {
        for s in self.split.iter_mut().chain(&mut self.band) {
            s.flush();
        }
        flush(&mut self.envelope);
    }
}

/// The layers' real-time state for `C` channels. The stereo layer works on
/// two channels only; with any other count it passes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Layers<const C: usize> {
    /// The designed settings.
    pub(crate) settings: LayerSettings,
    /// Virtual bass, per channel.
    bass: [BassLane; C],
    /// The compressor's peak detector (linear).
    level: f64,
    /// The compressor's smoothed gain change, dB (≤ 0).
    reduction: f64,
    /// The last gain change applied, dB, and its linear gain.
    applied: (f64, f64),
    /// The side filter.
    side: Svf,
}

impl<const C: usize> Layers<C> {
    /// Every layer off, state cleared.
    pub(crate) const OFF: Self = Self {
        settings: LayerSettings::OFF,
        bass: [BassLane::UNITY; C],
        level: 0.0,
        reduction: 0.0,
        applied: (0.0, 1.0),
        side: Svf::UNITY,
    };

    /// Layers set to `settings`, state cleared.
    pub(crate) fn new(settings: &LayerSettings) -> Self {
        let mut layers = Self::OFF;
        layers.retune(settings);
        layers
    }

    /// Takes new settings at once, keeping the state. Used only on a half of
    /// the chain that fades in from silence.
    pub(crate) fn retune(&mut self, settings: &LayerSettings) {
        self.settings = *settings;
        if let Some(bass) = &settings.bass {
            for lane in &mut self.bass {
                let [s1, s2] = &mut lane.split;
                s1.set(&bass.split[0]);
                s2.set(&bass.split[1]);
                let [b1, b2] = &mut lane.band;
                b1.set(&bass.band[0]);
                b2.set(&bass.band[1]);
            }
        }
        if let Some(stereo) = &settings.stereo {
            self.side.set(&stereo.filter);
        }
    }

    /// The compressor over `n` frames, one gain for all channels.
    fn compress(&mut self, c: &Compressor, chunk: &mut Chunk<C>, n: usize) {
        for i in 0..n {
            let peak = chunk.lanes.iter().fold(0.0_f64, |m, lane| {
                m.max(lane.get(i).map_or(0.0, |x| x.abs()))
            });
            self.level = if peak > self.level {
                peak
            } else {
                self.level * c.decay
            };
            let target = if self.level > c.knee_start {
                c.curve(20.0 * libm::log10(self.level))
            } else {
                0.0
            };
            self.reduction = if target < self.reduction {
                self.reduction + c.attack * (target - self.reduction)
            } else {
                target
            };
            let db = self.reduction + c.makeup;
            if db.to_bits() != self.applied.0.to_bits() {
                self.applied = (db, libm::pow(10.0, db / 20.0));
            }
            let gain = self.applied.1;
            for lane in &mut chunk.lanes {
                if let Some(x) = lane.get_mut(i) {
                    *x *= gain;
                }
            }
        }
        flush(&mut self.level);
    }

    /// Width or crossfeed over `n` frames (two channels only).
    fn image(&mut self, s: &SideFilter, chunk: &mut Chunk<C>, n: usize) {
        if let [left, right] = chunk.lanes.as_mut_slice() {
            for (l, r) in left.iter_mut().zip(right.iter_mut()).take(n) {
                let mid = f64::midpoint(*l, *r);
                let side = 0.5 * (*l - *r);
                let side = side + s.k * self.side.tick(side);
                *l = mid + side;
                *r = mid - side;
            }
            self.side.flush();
        }
    }
}

impl<const C: usize> Stage<C> for Layers<C> {
    /// Runs every layer that is on over one chunk.
    fn run(&mut self, chunk: &mut Chunk<C>) {
        let n = chunk.len.min(CHUNK);
        if let Some(design) = self.settings.bass {
            for (lane, state) in chunk.lanes.iter_mut().zip(&mut self.bass) {
                for x in lane.iter_mut().take(n) {
                    *x += design.gain * state.tick(*x, &design);
                }
                state.flush();
            }
        }
        if let Some(compressor) = self.settings.dynamics {
            self.compress(&compressor, chunk, n);
        }
        if let Some(image) = self.settings.stereo {
            self.image(&image, chunk, n);
        }
    }

    /// Clears the state, keeping the settings.
    fn reset(&mut self) {
        for lane in &mut self.bass {
            lane.reset();
        }
        self.level = 0.0;
        self.reduction = 0.0;
        self.side.reset();
    }

    /// None: every layer is IIR, with no look-ahead.
    fn latency(&self) -> Samples {
        Samples(0)
    }
}
