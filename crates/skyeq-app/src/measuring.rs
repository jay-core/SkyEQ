//! One measurement of an output with a microphone (card R-9).
//!
//! What it plays, the same on both channels: [`SWEEP_S`] + [`GAP_S`] of
//! silence first, for the room's noise floor, then [`SWEEPS`] sweeps, each
//! followed by [`GAP_S`] of silence for the room's tail. The sweep runs from
//! half the output's floor to 20 kHz at [`LEVEL_DBFS`], straight to the
//! output device, so it measures the speaker, not SkyEQ.
//!
//! What it reads from the recording:
//! - each sweep's arrival, from the impulse's peak: any latency up to
//!   [`LATENCY_MAX_S`] works;
//! - each sweep's response, smoothed to a 12th of an octave, and their mean
//!   in power;
//! - the noise floor, read from the first silence the same way.
//!
//! It refuses a recording that clips, one less than [`MIN_MARGIN_DB`] above
//! the noise, and one whose sweeps differ by more than [`MAX_SPREAD_DB`]
//! (something moved or made a noise). Runs off the audio thread, allocates.

use skyeq_core::filter::{BandDesign, BandSpec, Matched};
use skyeq_core::section::{Section, Svf};
use skyeq_core::units::{Hertz, Rate, SampleRate, Seconds, Unit};
use skyeq_engine::correct::Limits;
use skyeq_engine::device::DeviceProfile;
use skyeq_engine::measure::{MeasureError, Sweep};

#[cfg(test)]
mod tests;

/// Sweeps per measurement.
pub const SWEEPS: usize = 3;
/// Each sweep's length.
pub const SWEEP_S: f64 = 3.0;
/// The silence after each sweep.
pub const GAP_S: f64 = 1.0;
/// The sweep's peak level.
pub const LEVEL_DBFS: f64 = -18.0;
/// The longest latency found, from the player to the microphone.
pub const LATENCY_MAX_S: f64 = 1.0;
/// The least margin above the noise floor.
pub const MIN_MARGIN_DB: f64 = 20.0;
/// The most two sweeps may differ at a point.
pub const MAX_SPREAD_DB: f64 = 3.0;
/// A recorded sample at or above this clipped (−1 dBFS).
const CLIP: f64 = 0.891;
/// Time kept before each arrival.
const LEAD_S: f64 = 0.05;
/// The response's smoothing, in fractions of an octave.
const FRACTION: f64 = 12.0;
/// Response points per octave.
const PER_OCTAVE: f64 = 24.0;
/// The lowest and highest sweep frequency.
const SWEEP_BAND: (f64, f64) = (20.0, 20_000.0);

/// Why a recording was refused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReadError {
    /// The recording is silent or too short.
    Measure(MeasureError),
    /// The sweep is less than [`MIN_MARGIN_DB`] above the noise floor.
    TooQuiet {
        /// The margin found, dB.
        margin_db: f64,
    },
    /// The recording clips.
    TooLoud,
    /// The sweeps differ by more than [`MAX_SPREAD_DB`].
    NotRepeatable {
        /// The largest difference, dB.
        spread_db: f64,
        /// Where, Hz.
        at_hz: f64,
    },
}

impl From<MeasureError> for ReadError {
    fn from(e: MeasureError) -> Self {
        Self::Measure(e)
    }
}

/// What a measurement read.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    /// The response, (Hz, dB relative to what played).
    pub response: Vec<(f64, f64)>,
    /// The median margin above the noise floor in the band, dB.
    pub margin_db: f64,
    /// The largest difference between the sweeps in the band, dB.
    pub spread_db: f64,
    /// The latency found, seconds.
    pub latency_s: f64,
}

/// One measurement of one output.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// The sweep.
    sweep: Sweep,
    /// The rate.
    rate: SampleRate,
}

/// `x` as a float.
fn real(x: usize) -> f64 {
    f64::from(u32::try_from(x).unwrap_or(u32::MAX))
}

/// Seconds as a count of samples at `rate`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "rounded, and checked positive and within u32 first"
)]
fn samples(seconds: f64, rate: f64) -> usize {
    let n = (seconds * rate).round();
    if n.is_finite() && n > 0.0 && n < f64::from(u32::MAX) {
        n as usize
    } else {
        0
    }
}

impl Plan {
    /// The measurement of `device` at `rate`: the sweep from half its floor
    /// (its class's typical floor if not measured, 20 Hz at the lowest) to
    /// 20 kHz.
    ///
    /// # Errors
    /// [`MeasureError::Band`] if the rate cannot carry the band.
    pub fn for_device(device: &DeviceProfile, rate: SampleRate) -> Result<Self, MeasureError> {
        let floor = device
            .floor
            .map(Unit::get)
            .or_else(|| device.class.typical_floor());
        let low = floor.map_or(SWEEP_BAND.0, |f| (f / 2.0).max(SWEEP_BAND.0));
        let high = SWEEP_BAND.1.min(0.45 * rate.hz());
        let hz = |v| Hertz::try_new(v).map_err(|_| MeasureError::Band);
        let length = Seconds::try_new(SWEEP_S).map_err(|_| MeasureError::Band)?;
        Ok(Self {
            sweep: Sweep::new(rate, hz(low)?, hz(high)?, length)?,
            rate,
        })
    }

    /// The band the measurement holds, where the sweep is at full level:
    /// (Hz, Hz).
    #[must_use]
    pub fn band(&self) -> (f64, f64) {
        (1.5 * self.sweep.low(), 0.9 * self.sweep.high())
    }

    /// The correction limits for `device` within this measurement's band.
    #[must_use]
    pub fn limits(&self, device: &DeviceProfile) -> Limits {
        let mut limits = Limits::of(device);
        let (low, high) = self.band();
        limits.low = limits.low.max(low);
        limits.high = limits.high.min(high);
        limits
    }

    /// Samples from the start of one sweep to the next.
    fn period(&self) -> usize {
        samples(SWEEP_S + GAP_S, self.rate.hz())
    }

    /// What to play, mono: the silence, then each sweep and its gap.
    #[must_use]
    pub fn signal(&self) -> Vec<f32> {
        let level = libm::pow(10.0, LEVEL_DBFS / 20.0);
        let period = self.period();
        let mut out = vec![0.0_f32; period * (SWEEPS + 1)];
        for k in 1..=SWEEPS {
            let from = k * period;
            for (o, s) in out
                .iter_mut()
                .skip(from)
                .take(period)
                .zip(self.sweep.signal())
            {
                *o = narrow(level * s);
            }
        }
        out
    }

    /// How many samples to record after the signal starts: all of it, and
    /// the longest latency.
    #[must_use]
    pub fn record_len(&self) -> usize {
        self.period() * (SWEEPS + 1) + samples(LATENCY_MAX_S, self.rate.hz())
    }

    /// The response points, a 24th of an octave apart across the sweep.
    fn points(&self) -> Vec<f64> {
        let (low, high) = (self.sweep.low(), self.sweep.high());
        (0..=480_u32)
            .map(|k| low * libm::pow(2.0, f64::from(k) / PER_OCTAVE))
            .take_while(|&f| f <= high)
            .collect()
    }

    /// Reads `recorded` (mono, starting no later than the signal started).
    ///
    /// # Errors
    /// [`ReadError`]: silent, too short, clipping, too quiet or not
    /// repeatable.
    pub fn read(&self, recorded: &[f64]) -> Result<Reading, ReadError> {
        if recorded.iter().any(|x| x.abs() >= CLIP) {
            return Err(ReadError::TooLoud);
        }
        let period = self.period();
        let lead = samples(LEAD_S, self.rate.hz());
        let first = self
            .sweep
            .arrival(recorded, period + samples(LATENCY_MAX_S, self.rate.hz()))?;
        let points = self.points();
        let level = LEVEL_DBFS;
        let mut sweeps = Vec::with_capacity(SWEEPS);
        for k in 0..SWEEPS {
            let start = (first + k * period).saturating_sub(lead);
            let part = recorded
                .get(start..start + period)
                .ok_or(MeasureError::TooShort)?;
            let db = self.sweep.response(part, &points, FRACTION)?;
            sweeps.push(db.into_iter().map(|d| d - level).collect::<Vec<f64>>());
        }
        let quiet = recorded.get(..period).ok_or(MeasureError::TooShort)?;
        let noise = match self.sweep.response(quiet, &points, FRACTION) {
            Ok(db) => db.into_iter().map(|d| d - level).collect(),
            Err(MeasureError::Silent) => vec![f64::NEG_INFINITY; points.len()],
            Err(e) => return Err(e.into()),
        };
        let mean: Vec<f64> = (0..points.len())
            .map(|i| {
                let power: f64 = sweeps
                    .iter()
                    .filter_map(|s| s.get(i))
                    .map(|d| libm::pow(10.0, d / 10.0))
                    .sum();
                10.0 * libm::log10(power / real(SWEEPS))
            })
            .collect();
        let (low, high) = self.band();
        let inside = |i: usize| points.get(i).is_some_and(|f| (low..=high).contains(f));
        let mut margins: Vec<f64> = (0..points.len())
            .filter(|&i| inside(i))
            .filter_map(|i| Some(mean.get(i)? - noise.get(i)?))
            .collect();
        margins.sort_by(f64::total_cmp);
        let margin_db = margins
            .get(margins.len() / 2)
            .copied()
            .unwrap_or(f64::NEG_INFINITY);
        if margin_db < MIN_MARGIN_DB {
            return Err(ReadError::TooQuiet { margin_db });
        }
        let (at_hz, spread_db) = (0..points.len())
            .filter(|&i| inside(i))
            .filter_map(|i| {
                let at: Vec<f64> = sweeps.iter().filter_map(|s| s.get(i).copied()).collect();
                let most = at.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                let least = at.iter().copied().fold(f64::INFINITY, f64::min);
                Some((*points.get(i)?, most - least))
            })
            .fold((0.0, 0.0), |w, p| if p.1 > w.1 { p } else { w });
        if spread_db > MAX_SPREAD_DB {
            return Err(ReadError::NotRepeatable { spread_db, at_hz });
        }
        Ok(Reading {
            response: points.into_iter().zip(mean).collect(),
            margin_db,
            spread_db,
            latency_s: real(first.saturating_sub(period)) / self.rate.hz(),
        })
    }
}

impl Plan {
    /// What a microphone would record of `speaker` (its filters) playing
    /// this measurement, `latency` samples late, in a quiet room (noise at
    /// −80 dBFS). For the window's offline demonstration and for tests: no
    /// audio device.
    ///
    /// # Errors
    /// [`MeasureError::Band`] if a filter cannot be designed at the rate.
    pub fn rehearse(&self, speaker: &[BandSpec], latency: usize) -> Result<Vec<f64>, MeasureError> {
        let rate = self.rate;
        let mut sections = Vec::with_capacity(speaker.len());
        for band in speaker {
            let mut s = Svf::UNITY;
            s.set(&Matched::design(band, rate).map_err(|_| MeasureError::Band)?);
            sections.push(s);
        }
        let mut out = vec![0.0; latency];
        out.extend(
            self.signal()
                .iter()
                .map(|&x| sections.iter_mut().fold(f64::from(x), |acc, s| s.tick(acc))),
        );
        out.resize(self.record_len() + latency, 0.0);
        let mut seed = 0x9e37_79b9_u32;
        for x in &mut out {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *x += 1e-4 * (2.0 * f64::from(seed >> 8) / f64::from(1_u32 << 24) - 1.0);
        }
        Ok(out)
    }
}

/// `x` as an `f32` sample.
#[expect(clippy::cast_possible_truncation, reason = "a sample within ±1")]
fn narrow(x: f64) -> f32 {
    x as f32
}
