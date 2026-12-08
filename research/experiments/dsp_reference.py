"""
SkyEQ research - reference DSP math (NOT product code).

Purpose: a small, readable reference used by the research experiments to
check design claims numerically before any product code is written.

Concepts implemented here (each is one function, no hidden state):
  C1  band layouts        : iso_third_octave_centers(), skyeq_12_band_centers()
  C2  analog prototype    : analog_peak_mag2()          (the "ideal" bell)
  C3  bilinear design     : rbj_peak()                  (Audio EQ Cookbook)
  C4  matched design      : matched_peak()              (exact poles + 3-point magnitude match)
  C5  response evaluation : biquad_mag_db()
All frequencies are in Hz, all gains in dB, sample rate `fs` in Hz.
Coefficient convention: b = (b0, b1, b2), a = (1, a1, a2).
"""
from __future__ import annotations

import math
import numpy as np

# ---------------------------------------------------------------- C1 layouts

def iso_third_octave_centers() -> np.ndarray:
    """31 exact base-10 third-octave centers, 20 Hz .. 20 kHz (IEC 61260-1 / ISO 266).
    Exact value: 1000 * 10**(n/10), n = -17 .. 13. Nominal labels round these
    (e.g. 31.62 -> "31.5")."""
    return np.array([1000.0 * 10.0 ** (n / 10.0) for n in range(-17, 14)])


def skyeq_12_band_centers() -> np.ndarray:
    """12 bands, log-uniform over 20 Hz..20 kHz, centers at the geometric
    middle of each slot: f_k = 20 * 1000**((k + 0.5) / 12).
    Spacing = 10/12 decade = 0.830 octave per band."""
    return np.array([20.0 * 1000.0 ** ((k + 0.5) / 12.0) for k in range(12)])


def q_for_spacing(ratio: float) -> float:
    """Q of a bell whose -3 dB bandwidth equals the band spacing `ratio` (f_hi/f_lo)."""
    return math.sqrt(ratio) / (ratio - 1.0)

# ------------------------------------------------------- C2 analog prototype

def analog_peak_mag2(f: np.ndarray, f0: float, gain_db: float, q: float) -> np.ndarray:
    """|H(j 2 pi f)|^2 of the analog bell H(s) = (s^2 + s*w0*A/Q + w0^2)/(s^2 + s*w0/(A*Q) + w0^2),
    A = 10**(gain_db/40). This is the response the user *means* when moving a slider."""
    a = 10.0 ** (gain_db / 40.0)
    w = 2.0 * np.pi * np.asarray(f, dtype=float)
    w0 = 2.0 * np.pi * f0
    re = w0 * w0 - w * w
    num = re * re + (w * w0 * a / q) ** 2
    den = re * re + (w * w0 / (a * q)) ** 2
    return num / den

# ----------------------------------------------------- C3 bilinear (cookbook)

def rbj_peak(fs: float, f0: float, gain_db: float, q: float):
    """Robert Bristow-Johnson cookbook peaking EQ (bilinear transform, prewarped at f0).
    Exact at f0, compressed ("cramped") toward Nyquist."""
    a = 10.0 ** (gain_db / 40.0)
    w0 = 2.0 * math.pi * f0 / fs
    alpha = math.sin(w0) / (2.0 * q)
    cw = math.cos(w0)
    a0 = 1.0 + alpha / a
    b = np.array([1.0 + alpha * a, -2.0 * cw, 1.0 - alpha * a]) / a0
    den = np.array([1.0, -2.0 * cw / a0, (1.0 - alpha / a) / a0])
    return b, den

# ------------------------------------------------- C4 matched (generic method)

def _poles_impulse_invariant(w0n: float, zeta: float):
    """Digital denominator (1, a1, a2) whose poles are exp(s_k / fs) of the analog
    poles of s^2 + 2*zeta*w0*s + w0^2 (w0n = w0/fs, normalised rad/sample)."""
    r = math.exp(-zeta * w0n)
    if zeta <= 1.0:
        a1 = -2.0 * r * math.cos(w0n * math.sqrt(1.0 - zeta * zeta))
    else:
        a1 = -2.0 * r * math.cosh(w0n * math.sqrt(zeta * zeta - 1.0))
    return a1, r * r


def _phi(wn: float):
    """Basis (phi0, phi1, phi2) such that |c0 + c1 z^-1 + c2 z^-2|^2 at wn equals
    C0*phi0 + C1*phi1 + C2*phi2, with C0=(c0+c1+c2)^2, C1=(c0-c1+c2)^2, C2=-4*c0*c2."""
    s = math.sin(wn / 2.0) ** 2
    return 1.0 - s, s, 4.0 * (1.0 - s) * s


def matched_peak(fs: float, f0: float, gain_db: float, q: float):
    """Magnitude-matched bell (after Vicanek, 'Matched Second Order Digital Filters', 2016):
      1. poles mapped exactly from the analog prototype (impulse invariance),
      2. numerator solved so |H| equals the analog |H| at DC, at f0 and at Nyquist.
    Removes bilinear cramping; the generic steps work for any analog biquad."""
    a_lin = 10.0 ** (gain_db / 40.0)
    w0n = 2.0 * math.pi * f0 / fs
    a1, a2 = _poles_impulse_invariant(w0n, 1.0 / (2.0 * a_lin * q))
    den = np.array([1.0, a1, a2])
    A0, A1, A2 = (1.0 + a1 + a2) ** 2, (1.0 - a1 + a2) ** 2, -4.0 * a2

    match_hz = [0.0, f0, fs / 2.0]
    rows, rhs = [], []
    for f in match_hz:
        wn = 2.0 * math.pi * f / fs
        p0, p1, p2 = _phi(wn)
        den_mag2 = A0 * p0 + A1 * p1 + A2 * p2
        rows.append([p0, p1, p2])
        rhs.append(float(analog_peak_mag2(np.array([f]), f0, gain_db, q)[0]) * den_mag2)
    B0, B1, B2 = np.linalg.solve(np.array(rows), np.array(rhs))

    w_sum, v_sum = math.sqrt(max(B0, 0.0)), math.sqrt(max(B1, 0.0))
    b1 = 0.5 * (w_sum - v_sum)
    s, p = 0.5 * (w_sum + v_sum), -0.25 * B2
    disc = math.sqrt(max(s * s - 4.0 * p, 0.0))
    b0, b2 = 0.5 * (s + disc), 0.5 * (s - disc)
    return np.array([b0, b1, b2]), den

# ------------------------------------------------------- C5 evaluation

def biquad_mag_db(b, a, f: np.ndarray, fs: float) -> np.ndarray:
    """Magnitude in dB of one biquad at frequencies f (Hz)."""
    z1 = np.exp(-1j * 2.0 * np.pi * np.asarray(f, dtype=float) / fs)
    z2 = z1 * z1
    h = (b[0] + b[1] * z1 + b[2] * z2) / (a[0] + a[1] * z1 + a[2] * z2)
    return 20.0 * np.log10(np.abs(h))


def cascade_mag_db(sections, f: np.ndarray, fs: float) -> np.ndarray:
    """Magnitude in dB of a cascade = sum of section dB responses."""
    total = np.zeros_like(np.asarray(f, dtype=float))
    for b, a in sections:
        total += biquad_mag_db(b, a, f, fs)
    return total
