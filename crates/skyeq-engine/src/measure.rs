//! Sweep measurement (concept card R-6, research C10).
//!
//! The exponential sine sweep (Farina): one sweep from `low` to `high` gives
//! a system's impulse response by deconvolution. The sweep's frequency rises
//! exponentially, so each harmonic of a distorting speaker arrives as if it
//! had come earlier. After deconvolution, the nth harmonic sits at
//! `−L · ln n` seconds, before the linear response. The window keeps half
//! the gap to the 2nd harmonic before time zero (at most 0.1 s, for the band
//! limit's ringing) and leaves the harmonics out.
//!
//! Deconvolution divides the recording's spectrum by the sweep's own. The
//! sweep's fades and its level therefore cancel exactly: a recording of the
//! sweep itself measures 0 dB everywhere in the band. Outside the band the
//! division would only amplify noise, so a raised-cosine taper closes it
//! from `low` to 1.5 × `low` and from 0.9 × `high` to `high`.
//!
//! The response is then read in dB at any frequencies, each the mean power
//! over a fraction of an octave around it. Runs off the audio thread, and
//! allocates.

use core::f64::consts::PI;

use skyeq_core::units::{Hertz, Rate, SampleRate, Seconds, Unit};

use crate::analyzer::Fft;
use crate::num::{real, whole};

#[cfg(test)]
mod tests;

/// The most time kept before the impulse's start, for the band limit's
/// ringing.
const BEFORE_MAX_S: f64 = 0.1;
/// Time kept after the impulse's start. The last quarter fades out.
const AFTER_S: f64 = 0.3;
/// The sweep's fade-in.
const FADE_IN_S: f64 = 0.010;
/// The sweep's fade-out.
const FADE_OUT_S: f64 = 0.005;
/// The shortest sweep.
const SHORTEST_S: f64 = 0.5;
/// Points of the response's transform: bins 0.73 Hz apart at 48 kHz.
const RESPONSE_POINTS: usize = 65_536;
/// Below this peak a recording is silence.
const SILENT: f64 = 1e-6;

/// Why a measurement failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeasureError {
    /// Not `low < high < Nyquist`, or the sweep is shorter than 0.5 s.
    Band,
    /// The recording is shorter than the sweep.
    TooShort,
    /// The recording is silent: no microphone, or muted.
    Silent,
}

impl core::fmt::Display for MeasureError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::Band => "the sweep does not fit this output",
            Self::TooShort => "the recording was too short",
            Self::Silent => "nothing was heard",
        })
    }
}

/// One exponential sine sweep, ready to play and to deconvolve.
#[derive(Clone, Debug, PartialEq)]
pub struct Sweep {
    /// The rate, in Hz.
    rate: f64,
    /// The lowest frequency.
    low: f64,
    /// The highest frequency.
    high: f64,
    /// The time kept before the impulse's start, in seconds.
    before: f64,
    /// The samples to play, peak 1.
    signal: Vec<f64>,
}

/// `x` rounded to a count; below 0 and NaN become 0.
fn count(x: f64) -> usize {
    whole(x.round(), usize::MAX)
}

/// A half Hann rise: 0 at `x ≤ 0`, 1 at `x ≥ 1`.
fn rise(x: f64) -> f64 {
    if x >= 1.0 {
        1.0
    } else if x <= 0.0 {
        0.0
    } else {
        0.5 - 0.5 * libm::cos(PI * x)
    }
}

/// `x` zero-padded to `n` points, and an all-zero imaginary part.
fn padded(x: &[f64], n: usize) -> (Vec<f64>, Vec<f64>) {
    let mut re = x.to_vec();
    re.resize(n, 0.0);
    (re, vec![0.0; n])
}

impl Sweep {
    /// A sweep from `low` to `high` lasting `length`, at `rate`. Peak 1:
    /// scale it to the level you play.
    ///
    /// # Errors
    /// [`MeasureError::Band`] unless `low < high < Nyquist` and `length` is
    /// at least 0.5 s.
    pub fn new(
        rate: SampleRate,
        low: Hertz,
        high: Hertz,
        length: Seconds,
    ) -> Result<Self, MeasureError> {
        let fs = rate.hz();
        let (f1, f2, t) = (low.get(), high.get(), length.get());
        if f1 >= f2 || f2 >= 0.5 * fs || t < SHORTEST_S {
            return Err(MeasureError::Band);
        }
        let l = t / libm::log(f2 / f1);
        let n = count(t * fs);
        let (fade_in, fade_out) = (FADE_IN_S * fs, FADE_OUT_S * fs);
        let signal = (0..n)
            .map(|i| {
                let time = real(i) / fs;
                let x = libm::sin(2.0 * PI * f1 * l * (libm::exp(time / l) - 1.0));
                x * rise(real(i) / fade_in) * rise(real(n - 1 - i) / fade_out)
            })
            .collect();
        Ok(Self {
            rate: fs,
            low: f1,
            high: f2,
            before: BEFORE_MAX_S.min(0.5 * l * libm::log(2.0)),
            signal,
        })
    }

    /// The samples to play.
    #[must_use]
    pub fn signal(&self) -> &[f64] {
        &self.signal
    }

    /// The lowest frequency, Hz.
    #[must_use]
    pub const fn low(&self) -> f64 {
        self.low
    }

    /// The highest frequency, Hz.
    #[must_use]
    pub const fn high(&self) -> f64 {
        self.high
    }

    /// How much of the band the deconvolution keeps at `hz`.
    fn taper(&self, hz: f64) -> f64 {
        rise((hz / self.low - 1.0) / 0.5) * rise((self.high - hz) / (0.1 * self.high))
    }

    /// The system's impulse response from a recording that starts as the
    /// sweep starts. Time zero is a little in (up to 0.1 s); the window then
    /// runs 0.3 s on.
    ///
    /// # Errors
    /// [`MeasureError::TooShort`] if the recording is shorter than the
    /// sweep; [`MeasureError::Silent`] if it holds no sound.
    pub fn impulse_response(&self, recorded: &[f64]) -> Result<Vec<f64>, MeasureError> {
        let (yr, scale) = self.deconvolved(recorded)?;
        let n = yr.len();
        let before = count(self.before * self.rate).max(1);
        let after = count(AFTER_S * self.rate);
        let fade_from = after - after / 4;
        let tail = yr.get(n - before..).unwrap_or_default();
        let head = yr.get(..after).unwrap_or_default();
        Ok(tail
            .iter()
            .chain(head)
            .enumerate()
            .map(|(j, v)| {
                let shape = if j < before {
                    rise(real(j) / real(before))
                } else {
                    let past = (j - before).saturating_sub(fade_from);
                    1.0 - rise(real(past) / real(after - fade_from))
                };
                v * scale * shape
            })
            .collect())
    }

    /// Where the sweep arrives in `recorded`, in samples: the strongest
    /// point of the impulse response within the first `within` samples. Any
    /// latency is found this way, with no loopback cable.
    ///
    /// # Errors
    /// As [`Sweep::impulse_response`].
    pub fn arrival(&self, recorded: &[f64], within: usize) -> Result<usize, MeasureError> {
        let (yr, _) = self.deconvolved(recorded)?;
        let limit = within.min(recorded.len() - self.signal.len() + 1);
        Ok(yr
            .get(..limit)
            .unwrap_or_default()
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .map_or(0, |(i, _)| i))
    }

    /// The whole deconvolution of `recorded`, unscaled, and its scale.
    fn deconvolved(&self, recorded: &[f64]) -> Result<(Vec<f64>, f64), MeasureError> {
        if recorded.len() < self.signal.len() {
            return Err(MeasureError::TooShort);
        }
        if recorded.iter().all(|x| x.abs() < SILENT) {
            return Err(MeasureError::Silent);
        }
        let n = (recorded.len() + self.signal.len()).next_power_of_two();
        let fft = Fft::new(n);
        let (mut xr, mut xi) = padded(&self.signal, n);
        fft.run(&mut xr, &mut xi);
        let (mut yr, mut yi) = padded(recorded, n);
        fft.run(&mut yr, &mut yi);
        let spacing = self.rate / real(n);
        for (k, ((yr, yi), (xr, xi))) in yr
            .iter_mut()
            .zip(yi.iter_mut())
            .zip(xr.iter().zip(&xi))
            .enumerate()
        {
            let keep = self.taper(real(k.min(n - k)) * spacing);
            let power = xr * xr + xi * xi;
            let (re, im) = if keep > 0.0 && power > 0.0 {
                let scale = keep / power;
                ((*yr * xr + *yi * xi) * scale, (*yi * xr - *yr * xi) * scale)
            } else {
                (0.0, 0.0)
            };
            *yr = re;
            *yi = -im;
        }
        fft.run(&mut yr, &mut yi);
        Ok((yr, 1.0 / real(n)))
    }

    /// The response in dB at each of `points` (Hz), each the mean power
    /// over `1/fraction` of an octave around it, from a recording that starts
    /// as the sweep starts.
    ///
    /// # Errors
    /// As [`Sweep::impulse_response`].
    pub fn response(
        &self,
        recorded: &[f64],
        points: &[f64],
        fraction: f64,
    ) -> Result<Vec<f64>, MeasureError> {
        let ir = self.impulse_response(recorded)?;
        let m = RESPONSE_POINTS.max(ir.len().next_power_of_two());
        let fft = Fft::new(m);
        let (mut re, mut im) = padded(&ir, m);
        fft.run(&mut re, &mut im);
        let spacing = self.rate / real(m);
        let half = libm::pow(2.0, 0.5 / fraction.max(1.0));
        Ok(points
            .iter()
            .map(|&hz| {
                let lo = count((hz / half / spacing).ceil());
                let hi = count((hz * half / spacing).floor()).max(lo);
                let (sum, bins) = re
                    .get(lo..=hi)
                    .unwrap_or_default()
                    .iter()
                    .zip(im.get(lo..=hi).unwrap_or_default())
                    .fold((0.0, 0.0), |(s, c), (r, i)| (s + r * r + i * i, c + 1.0));
                if bins > 0.0 {
                    10.0 * libm::log10(sum / bins)
                } else {
                    f64::NEG_INFINITY
                }
            })
            .collect())
    }
}
