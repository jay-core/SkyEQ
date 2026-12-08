//! The per-sample glide (concept card P1-4).
//!
//! Every continuous change (a gain, a band's coefficients, the boost ceiling)
//! moves in a straight line over a fixed time, one step per sample, and lands
//! **exactly** on its target: the last step writes the target itself, so no
//! rounding drift is left behind.

use crate::units::{Samples, Seconds};

/// How long a glide takes: 20 ms, whatever the change.
pub const GLIDE: Seconds = Seconds(0.020);

/// How a new value takes over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ramp {
    /// Move linearly over this many frames.
    Glide(Samples),
    /// Take the new value at once. Used only where nobody hears it: the
    /// silent half of a crossfade, and the first value of a stream.
    Jump,
}

/// `K` values gliding together (e.g. the five native parameters of an SVF).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Smoother<const K: usize> {
    /// The current values.
    pub(crate) value: [f64; K],
    /// Added to `value` each frame while gliding.
    pub(crate) step: [f64; K],
    /// Where the glide ends.
    pub(crate) target: [f64; K],
    /// Frames left in the glide; 0 when settled.
    pub(crate) left: u32,
}

/// Operating a [`Smoother`]. Fixed cost per frame: `K` additions.
pub trait Smooth<const K: usize>: Sized {
    /// A smoother resting at `value`.
    fn settled(value: [f64; K]) -> Self;

    /// Starts moving towards `target`. A new target mid-glide starts from the
    /// current value, so there is never a jump.
    fn retarget(&mut self, target: [f64; K], ramp: Ramp);

    /// Advances one frame and returns the new values.
    fn advance(&mut self) -> [f64; K];

    /// True when the target has been reached.
    fn is_settled(&self) -> bool;
}

impl<const K: usize> Smoother<K> {
    /// A smoother resting at `value`, usable in `const` items.
    pub(crate) const fn at(value: [f64; K]) -> Self {
        Self {
            value,
            step: [0.0; K],
            target: value,
            left: 0,
        }
    }
}

impl<const K: usize> Smooth<K> for Smoother<K> {
    fn settled(value: [f64; K]) -> Self {
        Self::at(value)
    }

    fn retarget(&mut self, target: [f64; K], ramp: Ramp) {
        self.target = target;
        match ramp {
            Ramp::Glide(Samples(n)) if n > 0 => {
                let frames = f64::from(n);
                for ((s, t), v) in self.step.iter_mut().zip(&target).zip(&self.value) {
                    *s = (t - v) / frames;
                }
                self.left = n;
            }
            Ramp::Glide(_) | Ramp::Jump => {
                self.value = target;
                self.step = [0.0; K];
                self.left = 0;
            }
        }
    }

    fn advance(&mut self) -> [f64; K] {
        if self.left > 0 {
            self.left -= 1;
            if self.left == 0 {
                // Land exactly: no accumulated rounding is left behind.
                self.value = self.target;
            } else {
                for (v, s) in self.value.iter_mut().zip(&self.step) {
                    *v += s;
                }
            }
        }
        self.value
    }

    fn is_settled(&self) -> bool {
        self.left == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glide_lands_exactly_and_moves_in_equal_steps() {
        let mut s = Smoother::<2>::settled([0.0, 1.0]);
        s.retarget([1.0, -0.3], Ramp::Glide(Samples(960)));
        let mut prev = s.value;
        for i in 1..=960 {
            let v = s.advance();
            if i < 960 {
                assert!((v[0] - prev[0] - 1.0 / 960.0).abs() < 1e-12);
            }
            prev = v;
        }
        assert_eq!(s.value, [1.0, -0.3], "must land exactly on the target");
        assert!(s.is_settled());
        assert_eq!(s.advance(), [1.0, -0.3], "settled values stay put");
    }

    #[test]
    fn retarget_mid_glide_starts_from_where_it_is() {
        let mut s = Smoother::<1>::settled([0.0]);
        s.retarget([10.0], Ramp::Glide(Samples(100)));
        for _ in 0..50 {
            s.advance();
        }
        let here = s.value[0];
        s.retarget([0.0], Ramp::Glide(Samples(100)));
        let next = s.advance()[0];
        assert!((next - here).abs() < 0.11, "no jump: {here} → {next}");
    }

    #[test]
    fn jump_and_zero_length_glide_are_immediate() {
        let mut s = Smoother::<1>::settled([0.0]);
        s.retarget([3.0], Ramp::Jump);
        assert_eq!(s.value, [3.0]);
        s.retarget([4.0], Ramp::Glide(Samples(0)));
        assert_eq!(s.value, [4.0]);
        assert!(s.is_settled());
    }
}
