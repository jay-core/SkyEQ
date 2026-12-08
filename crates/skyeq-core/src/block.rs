//! Audio buffers (concept card P1-4).
//!
//! A host hands SkyEQ one [`Block`] per callback: its own `f32` samples,
//! processed in place. Inside, the work happens on fixed-size 64-bit
//! [`Chunk`]s, so a host buffer of any length costs the same per frame and
//! needs no allocation.

use crate::units::Samples;

/// The most channels a block may carry. The equalizer's own channel count
/// `C` is fixed at compile time and must match the block's.
pub const MAX_CHANNELS: usize = 8;

/// Frames per internal chunk. Host buffers are processed in chunks of this
/// size; the last chunk may be shorter.
pub const CHUNK: usize = 128;

/// The host's samples, as the host lays them out.
#[derive(Debug)]
pub enum Frames<'a> {
    /// `L R L R …` in one slice of `len × channels` samples (Windows APO,
    /// macOS HAL, PipeWire).
    Interleaved(&'a mut [f32]),
    /// One slice of `len` samples per channel (iOS); unused slots are `None`.
    Planar([Option<&'a mut [f32]>; MAX_CHANNELS]),
}

/// One host buffer, processed in place.
///
/// Built by a backend. Its shape is checked once per callback: a block whose
/// slices do not match `len` and `channels` passes through untouched and
/// raises [`Fault::BlockShape`](crate::processor::Fault::BlockShape).
#[derive(Debug)]
pub struct Block<'a> {
    /// The samples.
    pub frames: Frames<'a>,
    /// Channels in this block.
    pub channels: u8,
    /// Frames in this block.
    pub len: Samples,
}

/// Up to [`CHUNK`] frames of `C` channels in `f64`, one array per channel.
#[derive(Clone, Copy, Debug)]
pub struct Chunk<const C: usize> {
    /// The samples, by channel.
    pub(crate) lanes: [[f64; CHUNK]; C],
    /// Frames in use (`1..=CHUNK`).
    pub(crate) len: usize,
}

impl<const C: usize> Chunk<C> {
    /// All zeros, no frames in use.
    pub(crate) const SILENT: Self = Self {
        lanes: [[0.0; CHUNK]; C],
        len: 0,
    };
}

/// Moving samples between a host [`Block`] and a [`Chunk`].
pub trait Transfer<const C: usize> {
    /// Reads frames `start..start + len` of `block` into this chunk,
    /// converting `f32` → `f64`. Returns how many frames were read.
    fn load(&mut self, block: &Block<'_>, start: usize) -> usize;

    /// Writes this chunk back to the same frames of `block`, converting
    /// `f64` → `f32`. Values too small for a normal `f32` (below −758 dBFS)
    /// are written as 0, so no denormal reaches the host.
    fn store(&self, block: &mut Block<'_>, start: usize);
}

impl Block<'_> {
    /// True if the slices match `len` and `channels` (checked once per
    /// callback, before any sample is touched).
    pub(crate) fn is_well_formed(&self) -> bool {
        let len = usize::try_from(self.len.0).unwrap_or(usize::MAX);
        let channels = usize::from(self.channels);
        match &self.frames {
            Frames::Interleaved(s) => len.checked_mul(channels) == Some(s.len()),
            Frames::Planar(lanes) => {
                channels <= MAX_CHANNELS
                    && lanes
                        .iter()
                        .take(channels)
                        .all(|l| l.as_ref().is_some_and(|s| s.len() == len))
            }
        }
    }
}

/// `f64` → `f32` for the host, with values below the normal `f32` range
/// written as 0.
#[expect(
    clippy::cast_possible_truncation,
    reason = "f64 → f32 is the host's format; rounding to nearest is intended"
)]
fn to_host(x: f64) -> f32 {
    let y = x as f32;
    if y.is_subnormal() { 0.0 } else { y }
}

impl<const C: usize> Transfer<C> for Chunk<C> {
    fn load(&mut self, block: &Block<'_>, start: usize) -> usize {
        const { assert!(C > 0 && C <= MAX_CHANNELS, "1 … 8 channels") };
        let len = usize::try_from(block.len.0).unwrap_or(0);
        let n = len.saturating_sub(start).min(CHUNK);
        self.len = n;
        match &block.frames {
            Frames::Interleaved(s) => {
                for (i, frame) in s.as_chunks::<C>().0.iter().skip(start).take(n).enumerate() {
                    for (lane, x) in self.lanes.iter_mut().zip(frame) {
                        if let Some(d) = lane.get_mut(i) {
                            *d = f64::from(*x);
                        }
                    }
                }
            }
            Frames::Planar(lanes) => {
                for (lane, src) in self.lanes.iter_mut().zip(lanes) {
                    let part = src.as_deref().and_then(|s| s.get(start..start + n));
                    for (d, x) in lane.iter_mut().zip(part.unwrap_or_default()) {
                        *d = f64::from(*x);
                    }
                }
            }
        }
        n
    }

    fn store(&self, block: &mut Block<'_>, start: usize) {
        const { assert!(C > 0 && C <= MAX_CHANNELS, "1 … 8 channels") };
        let n = self.len;
        match &mut block.frames {
            Frames::Interleaved(s) => {
                let frames = s.as_chunks_mut::<C>().0.iter_mut();
                for (i, frame) in frames.skip(start).take(n).enumerate() {
                    for (lane, y) in self.lanes.iter().zip(frame) {
                        if let Some(v) = lane.get(i) {
                            *y = to_host(*v);
                        }
                    }
                }
            }
            Frames::Planar(lanes) => {
                for (lane, dst) in self.lanes.iter().zip(lanes.iter_mut()) {
                    let part = dst.as_deref_mut().and_then(|s| s.get_mut(start..start + n));
                    for (y, v) in part.unwrap_or_default().iter_mut().zip(lane) {
                        *y = to_host(*v);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interleaved_and_planar_round_trip_in_chunks() {
        let len = 300_usize;
        let src: Vec<f32> = (0..len * 2)
            .map(|i| f32::from(u16::try_from(i).unwrap()) * 0.001 - 0.3)
            .collect();
        let mut inter = src.clone();
        let (mut left, mut right): (Vec<f32>, Vec<f32>) =
            src.chunks(2).map(|f| (f[0], f[1])).unzip();
        let samples = Samples(u32::try_from(len).unwrap());
        let mut a = Block {
            frames: Frames::Interleaved(&mut inter),
            channels: 2,
            len: samples,
        };
        let mut planar = [None, None, None, None, None, None, None, None];
        planar[0] = Some(left.as_mut_slice());
        planar[1] = Some(right.as_mut_slice());
        let mut b = Block {
            frames: Frames::Planar(planar),
            channels: 2,
            len: samples,
        };
        assert!(a.is_well_formed() && b.is_well_formed());
        let mut start = 0;
        while start < len {
            let (mut ca, mut cb) = (Chunk::<2>::SILENT, Chunk::<2>::SILENT);
            let n = ca.load(&a, start);
            assert_eq!(cb.load(&b, start), n);
            assert_eq!(ca.lanes[0][..n], cb.lanes[0][..n]);
            assert_eq!(ca.lanes[1][..n], cb.lanes[1][..n]);
            for lane in ca.lanes.iter_mut().chain(cb.lanes.iter_mut()) {
                for x in &mut lane[..n] {
                    *x = -*x;
                }
            }
            ca.store(&mut a, start);
            cb.store(&mut b, start);
            start += n;
        }
        assert_eq!(start, len, "300 frames = 128 + 128 + 44");
        let Frames::Interleaved(out) = &a.frames else {
            unreachable!()
        };
        let negated = |y: &f32, x: &f32| y.to_bits() == (-*x).to_bits();
        assert!(out.iter().zip(&src).all(|(y, x)| negated(y, x)));
        let Frames::Planar(lanes) = &b.frames else {
            unreachable!()
        };
        let left = lanes[0].as_deref().unwrap();
        assert!(
            left.iter()
                .zip(src.iter().step_by(2))
                .all(|(y, x)| negated(y, x))
        );
    }

    #[test]
    fn misshapen_blocks_are_recognised() {
        let mut short = vec![0.0_f32; 7];
        let b = Block {
            frames: Frames::Interleaved(&mut short),
            channels: 2,
            len: Samples(4),
        };
        assert!(!b.is_well_formed());
        let mut one = vec![0.0_f32; 4];
        let mut planar = [None, None, None, None, None, None, None, None];
        planar[0] = Some(one.as_mut_slice());
        let b = Block {
            frames: Frames::Planar(planar),
            channels: 2,
            len: Samples(4),
        };
        assert!(!b.is_well_formed(), "second channel missing");
    }

    #[test]
    fn values_below_the_f32_range_are_stored_as_zero() {
        assert_eq!(to_host(1e-40).to_bits(), 0.0_f32.to_bits());
        assert!(to_host(-1e-300) == 0.0 && !to_host(-1e-300).is_subnormal());
        assert_eq!(to_host(0.5), 0.5);
    }
}
