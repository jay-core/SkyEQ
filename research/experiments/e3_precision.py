"""
E3 - Numeric precision: which filter structure and which float width?

Stress case: a low bell (25 Hz, +12 dB, Q 4.33) at a high sample rate. Its poles
sit very close to z = 1, which is where rounding hurts most.

Part A - coefficient rounding: response at f0 when coefficients are stored as
         float32 instead of float64.
Part B - running noise: each structure is run in float32 and float64 and
         compared with the same structure run in 80-bit long double.
         Result = error level relative to the signal (more negative = cleaner).
"""
import math
import numpy as np
import dsp_reference as ref

F0, GAIN_DB, Q = 25.0, 12.0, 4.33
FS_B = 96000.0
N = 48000


# ---------------------------------------------------------------- Part A
def part_a():
    print("Part A - response error at f0 caused by float32 coefficients")
    print(f"{'fs':>7} {'f0':>5} {'err dB (f32 coeffs)':>20} {'err dB (f64 coeffs)':>20}")
    for fs in (48000.0, 96000.0, 192000.0):
        for f0 in (20.0, 1000.0):
            b, a = ref.rbj_peak(fs, f0, GAIN_DB, Q)
            exact = ref.biquad_mag_db(b, a, np.array([f0]), fs)[0]
            b32 = b.astype(np.float32).astype(float)
            a32 = a.astype(np.float32).astype(float)
            e32 = abs(ref.biquad_mag_db(b32, a32, np.array([f0]), fs)[0] - exact)
            e64 = abs(exact - GAIN_DB)
            print(f"{fs:7.0f} {f0:5.0f} {e32:20.4f} {e64:20.2e}")


# ---------------------------------------------------------------- Part B
def df1(x, b, a, t):
    b0, b1, b2, a1, a2 = (t(v) for v in (b[0], b[1], b[2], a[1], a[2]))
    x1 = x2 = y1 = y2 = t(0)
    out = np.empty(len(x), dtype=object)
    for i, xi in enumerate(x):
        xi = t(xi)
        y = b0 * xi + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2
        x2, x1, y2, y1 = x1, xi, y1, y
        out[i] = y
    return out


def df2(x, b, a, t):
    b0, b1, b2, a1, a2 = (t(v) for v in (b[0], b[1], b[2], a[1], a[2]))
    w1 = w2 = t(0)
    out = np.empty(len(x), dtype=object)
    for i, xi in enumerate(x):
        w = t(xi) - a1 * w1 - a2 * w2
        out[i] = b0 * w + b1 * w1 + b2 * w2
        w2, w1 = w1, w
    return out


def tdf2(x, b, a, t):
    b0, b1, b2, a1, a2 = (t(v) for v in (b[0], b[1], b[2], a[1], a[2]))
    s1 = s2 = t(0)
    out = np.empty(len(x), dtype=object)
    for i, xi in enumerate(x):
        xi = t(xi)
        y = b0 * xi + s1
        s1 = b1 * xi - a1 * y + s2
        s2 = b2 * xi - a2 * y
        out[i] = y
    return out


def svf_coeffs(fs):
    """Simper (Cytomic) trapezoidal SVF bell - same transfer function as the cookbook bell."""
    a = 10.0 ** (GAIN_DB / 40.0)
    g = math.tan(math.pi * F0 / fs)
    k = 1.0 / (Q * a)
    a1 = 1.0 / (1.0 + g * (g + k))
    return a1, g * a1, g * g * a1, k * (a * a - 1.0)


def svf(x, coeffs, t):
    a1, a2, a3, m1 = (t(v) for v in coeffs)
    two = t(2)
    ic1 = ic2 = t(0)
    out = np.empty(len(x), dtype=object)
    for i, xi in enumerate(x):
        v0 = t(xi)
        v3 = v0 - ic2
        v1 = a1 * ic1 + a2 * v3
        v2 = ic2 + a2 * ic1 + a3 * v3
        ic1 = two * v1 - ic1
        ic2 = two * v2 - ic2
        out[i] = v0 + m1 * v1
    return out


def error_db(y, ref_y):
    y = np.array([float(v) for v in y])
    r = np.array([float(v) for v in ref_y])
    return 10.0 * math.log10(np.sum((y - r) ** 2) / np.sum(r ** 2))


def part_b():
    rng = np.random.default_rng(7)
    n = np.arange(N)
    x = (0.25 * np.sin(2 * np.pi * 30.0 * n / FS_B)
         + 0.25 * np.sin(2 * np.pi * 1000.0 * n / FS_B)
         + 1e-3 * rng.standard_normal(N))
    b, a = ref.rbj_peak(FS_B, F0, GAIN_DB, Q)
    sc = svf_coeffs(FS_B)
    structures = {
        "Direct Form I": lambda t: df1(x, b, a, t),
        "Direct Form II": lambda t: df2(x, b, a, t),
        "Transposed DF II": lambda t: tdf2(x, b, a, t),
        "SVF (trapezoidal)": lambda t: svf(x, sc, t),
    }
    print(f"\nPart B - error vs 80-bit reference, bell {F0:.0f} Hz +{GAIN_DB:.0f} dB at {FS_B:.0f} Hz")
    print(f"{'structure':<20} {'float32 err dB':>15} {'float64 err dB':>15}")
    for name, run in structures.items():
        r = run(np.longdouble)
        print(f"{name:<20} {error_db(run(np.float32), r):15.1f} {error_db(run(np.float64), r):15.1f}")


if __name__ == "__main__":
    part_a()
    part_b()
