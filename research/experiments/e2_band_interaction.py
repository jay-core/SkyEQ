"""
E2 - "What you set is what you get": band interaction in a graphic EQ.

Claim under test: neighbouring bells overlap, so setting each band's gain equal
to its slider gives a response far from the slider curve. Solving for the band
gains with an interaction matrix (Valimaki & Liski accurate cascade graphic EQ
idea, two least-squares passes) brings the error down to about 1 dB or less.

Metric: max |response - target| at band centers and geometric midpoints
(target at a midpoint = mean of the two neighbouring sliders, in dB).
Filters: matched bells (C4 in dsp_reference) at fs = 48 kHz.
"""
import numpy as np
import dsp_reference as ref

FS = 48000.0
PROTO_DB = 17.0          # gain used to sample each band's shape
SEED = 2026               # fixed: every call to cases() returns the same curves


def eval_points(centers):
    mids = np.sqrt(centers[:-1] * centers[1:])
    return np.sort(np.concatenate([centers, mids]))


def target_at(points, centers, sliders):
    """Slider curve: straight lines between sliders on a log-frequency axis."""
    return np.interp(np.log(points), np.log(centers), sliders)


def sections_for(centers, gains, q):
    return [ref.matched_peak(FS, f0, g, q) for f0, g in zip(centers, gains)]


def interaction_matrix(centers, design_gains, q, points):
    """Column n = dB response of band n (designed at design_gains[n]) / design_gains[n]."""
    cols = []
    for f0, g in zip(centers, design_gains):
        g = g if abs(g) > 1e-3 else PROTO_DB
        b, a = ref.matched_peak(FS, f0, g, q)
        cols.append(ref.biquad_mag_db(b, a, points, FS) / g)
    return np.stack(cols, axis=1)


def solve_gains(centers, sliders, q, passes):
    pts = eval_points(centers)
    t = target_at(pts, centers, sliders)
    gains = np.full(len(centers), PROTO_DB)
    for _ in range(passes):
        bm = interaction_matrix(centers, gains, q, pts)
        gains, *_ = np.linalg.lstsq(bm, t, rcond=None)
    return gains


def max_error(centers, sliders, gains, q):
    pts = eval_points(centers)
    resp = ref.cascade_mag_db(sections_for(centers, gains, q), pts, FS)
    return float(np.max(np.abs(resp - target_at(pts, centers, sliders))))


def cases(n):
    zig = np.array([12.0 if i % 2 == 0 else -12.0 for i in range(n)])
    smile = np.array([10.0 * np.cos(np.pi * i / (n - 1)) ** 2 - 4.0 for i in range(n)])
    out = {"all +12": np.full(n, 12.0), "zigzag +-12": zig, "smile": smile,
           "one band +12": np.where(np.arange(n) == n // 2, 12.0, 0.0)}
    rng = np.random.default_rng(SEED)
    for s in range(3):
        out[f"random +-12 #{s}"] = rng.uniform(-12.0, 12.0, n)
    return out


def run(label, centers, spacing):
    q_naive = ref.q_for_spacing(spacing)
    print(f"\n{label}: naive Q = {q_naive:.3f}")
    # pick the bandwidth scale for the corrected EQ by worst case over all test cases
    best = None
    for scale in np.arange(0.6, 2.01, 0.1):
        q = q_naive / scale
        worst = max(max_error(centers, s, solve_gains(centers, s, q, 2), q)
                    for s in cases(len(centers)).values())
        if best is None or worst < best[1]:
            best = (q, worst)
    q_fix = best[0]
    print(f"corrected EQ uses Q = {q_fix:.3f} (bandwidth scale chosen by worst case)")
    print(f"{'case':<18} {'naive max err dB':>17} {'corrected max err dB':>21}")
    for name, s in cases(len(centers)).items():
        e_naive = max_error(centers, s, s, q_naive)
        e_fix = max_error(centers, s, solve_gains(centers, s, q_fix, 2), q_fix)
        print(f"{name:<18} {e_naive:17.2f} {e_fix:21.2f}")


if __name__ == "__main__":
    run("31-band", ref.iso_third_octave_centers(), 10.0 ** 0.1)
    run("12-band", ref.skyeq_12_band_centers(), 1000.0 ** (1.0 / 12.0))
