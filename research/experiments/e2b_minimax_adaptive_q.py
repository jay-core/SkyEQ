"""
E2b - Push graphic-EQ accuracy further.

Two ideas on top of E2:
  1. minimax fit: reweighted least squares (Lawson) on a dense grid (8 points
     per band), band gains bounded to +-30 dB;
  2. adaptive bandwidth: the design runs off the audio thread whenever a slider
     moves, so we can try a few bell widths per configuration and keep the best.
Metric is the same as E2 (centers + midpoints).
"""
import numpy as np
import dsp_reference as ref
import e2_band_interaction as e2

LIMIT_DB = 30.0
SCALES = (0.8, 1.0, 1.3)        # bell width relative to band spacing


def dense_points(centers, per_band):
    return np.exp(np.linspace(np.log(centers[0]), np.log(centers[-1]),
                              (len(centers) - 1) * per_band + 1))


def solve_minimax(centers, sliders, q, per_band=8, iters=40):
    pts = dense_points(centers, per_band)
    t = e2.target_at(pts, centers, sliders)
    g = np.clip(e2.solve_gains(centers, sliders, q, 2), -LIMIT_DB, LIMIT_DB)
    w = np.ones(len(pts))
    best_err, best_g = np.inf, g
    for _ in range(iters):
        bm = e2.interaction_matrix(centers, g, q, pts)
        sw = np.sqrt(w)
        g_new, *_ = np.linalg.lstsq(bm * sw[:, None], t * sw, rcond=None)
        g = np.clip(g_new, -LIMIT_DB, LIMIT_DB)
        err = np.abs(ref.cascade_mag_db(e2.sections_for(centers, g, q), pts, e2.FS) - t)
        if err.max() < best_err:
            best_err, best_g = err.max(), g
        w = w * np.sqrt(err + 1e-6)
        w /= w.mean()
    return best_g


def run(label, centers, spacing):
    q_naive = ref.q_for_spacing(spacing)
    names = list(e2.cases(len(centers)).keys())
    table = {}
    for scale in SCALES:
        q = q_naive / scale
        table[scale] = [e2.max_error(centers, s, solve_minimax(centers, s, q), q)
                        for s in e2.cases(len(centers)).values()]
    print(f"\n{label}: max error (dB) at centers + midpoints")
    head = "".join(f"{'Q=' + format(q_naive / s, '.2f'):>10}" for s in SCALES)
    print(f"{'case':<18}{head}{'adaptive':>10}")
    for i, name in enumerate(names):
        row = [table[s][i] for s in SCALES]
        print(f"{name:<18}" + "".join(f"{x:10.2f}" for x in row) + f"{min(row):10.2f}")


if __name__ == "__main__":
    run("31-band", ref.iso_third_octave_centers(), 10.0 ** 0.1)
    run("12-band", ref.skyeq_12_band_centers(), 1000.0 ** (1.0 / 12.0))
