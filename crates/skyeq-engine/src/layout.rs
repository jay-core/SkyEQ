//! Band layouts (concept card P1-6).
//!
//! | Layout | Centres | Range |
//! |---|---|---|
//! | 31 bands | exact ISO third-octave, `1000 · 10^(n/10)` Hz, n = −17 … 13 | 19.95 Hz – 19.95 kHz |
//! | 12 bands | log-uniform, `20 · 1000^((k + 0.5)/12)` Hz, k = 0 … 11 (option A) | 26.7 Hz – 15.0 kHz |
//!
//! The DSP always uses the **exact** centre. Labels ("31.5", "1.6k") are for
//! display only and never feed back into the math.

use skyeq_core::units::{Hertz, Unit};

/// The two graphic layouts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layout {
    /// 12 log-uniform bands.
    Bands12,
    /// 31 ISO third-octave bands.
    Bands31,
}

/// The four regions of the region chips and the band colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Region {
    /// Below 180 Hz.
    Low,
    /// 180 Hz – 900 Hz.
    Body,
    /// 900 Hz – 5.6 kHz.
    Presence,
    /// 5.6 kHz and above.
    Air,
}

/// Region boundaries in Hz: Low | Body | Presence | Air. A centre exactly on
/// a boundary belongs to the higher region.
pub const REGION_EDGES: [f64; 3] = [180.0, 900.0, 5_600.0];

/// One band of a layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    /// Position in the layout, from 0 (lowest).
    pub index: usize,
    /// Exact centre frequency.
    pub center: Hertz,
    /// Display label, e.g. `"31.5"`, `"1.6k"`.
    pub label: &'static str,
    /// Region.
    pub region: Region,
}

/// Questions about a layout. Pure and deterministic.
pub trait Bands: Copy {
    /// Number of bands: 12 or 31.
    fn count(self) -> usize;

    /// Band `index`, or `None` past the end.
    fn band(self, index: usize) -> Option<Band>;

    /// Index of the band whose centre is nearest to `freq` on a log scale.
    fn nearest(self, freq: Hertz) -> usize;

    /// The band in this layout that best matches band `index` of `from`
    /// (nearest by frequency). Keeps the selection when switching 31 ↔ 12.
    fn carry_selection(self, from: Layout, index: usize) -> usize;
}

/// ISO nominal labels of the 31 third-octave bands.
const LABELS_31: [&str; 31] = [
    "20", "25", "31.5", "40", "50", "63", "80", "100", "125", "160", "200", "250", "315", "400",
    "500", "630", "800", "1k", "1.25k", "1.6k", "2k", "2.5k", "3.15k", "4k", "5k", "6.3k", "8k",
    "10k", "12.5k", "16k", "20k",
];

/// Rounded labels of the 12 log-uniform bands.
const LABELS_12: [&str; 12] = [
    "27", "47", "84", "150", "267", "474", "843", "1.5k", "2.7k", "4.7k", "8.4k", "15k",
];

impl Layout {
    /// The exact centre of band `index` in Hz (no range check).
    fn centre_hz(self, index: usize) -> f64 {
        let k = f64::from(u32::try_from(index).unwrap_or(0));
        match self {
            // n = index − 17, so index 17 is 1 kHz.
            Self::Bands31 => 1000.0 * libm::pow(10.0, (k - 17.0) / 10.0),
            Self::Bands12 => 20.0 * libm::pow(1000.0, (k + 0.5) / 12.0),
        }
    }

    /// The width that makes neighbouring bands meet at their −3 dB points
    /// for a constant spacing ratio `r`: `Q = √r / (r − 1)`. 4.33 for 31
    /// bands (third octave), 1.71 for 12.
    pub(crate) fn spacing_q(self) -> f64 {
        let r = self.centre_hz(1) / self.centre_hz(0);
        r.sqrt() / (r - 1.0)
    }
}

impl Region {
    /// The region a centre frequency belongs to.
    fn of(hz: f64) -> Self {
        match REGION_EDGES {
            [low, _, _] if hz < low => Self::Low,
            [_, body, _] if hz < body => Self::Body,
            [_, _, presence] if hz < presence => Self::Presence,
            _ => Self::Air,
        }
    }
}

impl Bands for Layout {
    fn count(self) -> usize {
        match self {
            Self::Bands12 => 12,
            Self::Bands31 => 31,
        }
    }

    fn band(self, index: usize) -> Option<Band> {
        let label = match self {
            Self::Bands12 => LABELS_12.get(index),
            Self::Bands31 => LABELS_31.get(index),
        }?;
        let hz = self.centre_hz(index);
        Some(Band {
            index,
            center: Hertz::try_new(hz).ok()?,
            label,
            region: Region::of(hz),
        })
    }

    fn nearest(self, freq: Hertz) -> usize {
        let target = libm::log(freq.get());
        (0..self.count())
            .min_by(|&a, &b| {
                let da = (libm::log(self.centre_hz(a)) - target).abs();
                let db = (libm::log(self.centre_hz(b)) - target).abs();
                da.total_cmp(&db)
            })
            .unwrap_or(0)
    }

    fn carry_selection(self, from: Layout, index: usize) -> usize {
        from.band(index).map_or(0, |b| self.nearest(b.center))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centres_labels_and_regions() {
        let b = Layout::Bands31.band(17).unwrap();
        assert!((b.center.get() - 1000.0).abs() < 1e-9);
        assert_eq!((b.label, b.region), ("1k", Region::Presence));
        let first = Layout::Bands12.band(0).unwrap();
        assert!((first.center.get() - 26.67).abs() < 0.01);
        assert_eq!(Layout::Bands12.band(11).unwrap().label, "15k");
        assert!(Layout::Bands31.band(31).is_none());
        // ISO base-10 third octave: r = 10^0.1, so Q = 4.334 (base 2 gives 4.318).
        assert!((Layout::Bands31.spacing_q() - 4.334).abs() < 0.001);
        assert!((Layout::Bands12.spacing_q() - 1.713).abs() < 0.001);
    }

    #[test]
    fn selection_carries_to_the_nearest_band() {
        // 1 kHz (31-band index 17) is nearest to 843 Hz in the 12-band layout.
        assert_eq!(Layout::Bands12.carry_selection(Layout::Bands31, 17), 6);
        // 1.5 kHz (12-band index 7) is nearest to 1.6 kHz (31-band index 19).
        assert_eq!(Layout::Bands31.carry_selection(Layout::Bands12, 7), 19);
    }
}
