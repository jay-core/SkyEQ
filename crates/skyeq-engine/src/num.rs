//! Counts and floats, converted in one place, each with its reason.

/// `n` as a float.
#[expect(
    clippy::cast_precision_loss,
    reason = "every count here stays far below 2^52"
)]
pub(crate) fn real(n: usize) -> f64 {
    n as f64
}

/// `x` as a whole count, cut to `0..=limit` first; NaN becomes 0.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0..=limit first; NaN becomes 0"
)]
pub(crate) fn whole(x: f64, limit: usize) -> usize {
    x.clamp(0.0, real(limit)) as usize
}
