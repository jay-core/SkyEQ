//! The curve you want (concept card P1-6).
//!
//! A [`Target`] is a list of points, gain at frequency, interpolated
//! linearly on a log-frequency axis and flat beyond its ends. It is what the
//! graphic solver aims at and what accuracy is measured against.

use skyeq_core::units::{Decibels, Hertz, Unit};

/// One point of a curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// Frequency.
    pub freq: Hertz,
    /// Gain there.
    pub gain: Decibels,
}

/// A target curve. Only [`Shape::try_new`] makes one, so the points are
/// never empty and their frequencies strictly increase.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    /// The points, by increasing frequency.
    pub(crate) points: Vec<Point>,
}

/// Why a list of points is not a valid target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetError {
    /// No points.
    Empty,
    /// Point `index` is not above the frequency of the point before it.
    NotIncreasing {
        /// Index of the offending point.
        index: usize,
    },
}

/// Making a target.
pub trait Shape: Sized {
    /// Checks and wraps `points`.
    ///
    /// # Errors
    /// [`TargetError`] if the list is empty or not strictly increasing in
    /// frequency.
    fn try_new(points: Vec<Point>) -> Result<Self, TargetError>;

    /// The flat curve: 0 dB everywhere.
    fn flat() -> Self;
}

/// Anything that has a gain at every frequency: targets, preset curves,
/// solutions.
pub trait Evaluate {
    /// Gain in dB at `freq`.
    fn db_at(&self, freq: Hertz) -> f64;
}

/// Checks that `points` would make a valid [`Target`].
///
/// # Errors
/// As [`Shape::try_new`].
pub fn check(points: &[Point]) -> Result<(), TargetError> {
    if points.is_empty() {
        return Err(TargetError::Empty);
    }
    for (index, pair) in points.windows(2).enumerate() {
        if let [a, b] = pair
            && b.freq.get() <= a.freq.get()
        {
            return Err(TargetError::NotIncreasing { index: index + 1 });
        }
    }
    Ok(())
}

/// Gain at `freq` of `points`: linear in dB on a log-frequency axis between
/// points, flat beyond the first and last, 0 dB with no points. A pair that
/// does not increase in frequency is skipped, so the result is always finite.
pub(crate) fn interpolate(points: &[Point], freq: Hertz) -> f64 {
    let f = freq.get();
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return 0.0;
    };
    if f <= first.freq.get() {
        return first.gain.get();
    }
    for pair in points.windows(2) {
        if let [a, b] = pair
            && b.freq.get() > a.freq.get()
            && f <= b.freq.get()
        {
            let t = libm::log(f / a.freq.get()) / libm::log(b.freq.get() / a.freq.get());
            // Written so that a point's own frequency gives its gain exactly
            // (t = 1 → 0·a + b), so reading a curve at its points is lossless.
            return a.gain.get() * (1.0 - t) + b.gain.get() * t;
        }
    }
    last.gain.get()
}

impl Shape for Target {
    fn try_new(points: Vec<Point>) -> Result<Self, TargetError> {
        check(&points)?;
        Ok(Self { points })
    }

    fn flat() -> Self {
        Self {
            points: vec![Point {
                freq: Hertz::ONE_KHZ,
                gain: Decibels::ZERO,
            }],
        }
    }
}

impl Evaluate for Target {
    /// Linear in dB on a log-frequency axis between points; flat beyond the
    /// first and last point.
    fn db_at(&self, freq: Hertz) -> f64 {
        interpolate(&self.points, freq)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(hz: f64, db: f64) -> Point {
        Point {
            freq: Hertz::try_new(hz).unwrap(),
            gain: Decibels::try_new(db).unwrap(),
        }
    }

    #[test]
    fn interpolates_on_log_frequency_and_is_flat_outside() {
        let t = Target::try_new(vec![p(100.0, 0.0), p(1000.0, 10.0)]).unwrap();
        let at = |hz| t.db_at(Hertz::try_new(hz).unwrap());
        assert!((at(10.0) - 0.0).abs() < 1e-12);
        assert!(
            (at(316.227_766) - 5.0).abs() < 1e-6,
            "half-way on a log axis"
        );
        assert!((at(5000.0) - 10.0).abs() < 1e-12);
        assert!((Target::flat().db_at(Hertz::try_new(50.0).unwrap())).abs() < 1e-12);
    }

    #[test]
    fn refuses_empty_and_unordered_points() {
        assert_eq!(Target::try_new(vec![]), Err(TargetError::Empty));
        let bad = vec![p(100.0, 0.0), p(100.0, 1.0)];
        assert_eq!(
            Target::try_new(bad),
            Err(TargetError::NotIncreasing { index: 1 })
        );
    }
}
