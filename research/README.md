# SkyEQ research experiments

Research code only. It checks design claims numerically before product code is written.
Every result file in `results/` was produced by the script of the same name.

| ID | Script | Question | Result file |
|---|---|---|---|
| E1 | `experiments/e1_cramping.py` | How far do digital bells drift from the ideal near Nyquist? Cookbook vs matched design | `results/e1_cramping.txt` |
| E2 | `experiments/e2_band_interaction.py` | How far does a graphic EQ miss its sliders? Naive vs two-pass least squares | `results/e2_band_interaction.txt` |
| E2b | `experiments/e2b_minimax_adaptive_q.py` | Minimax solve + adaptive bandwidth | `results/e2b_minimax_adaptive_q.txt` |
| E3 | `experiments/e3_precision.py` | float32 vs float64; DF-I, DF-II, TDF-II, SVF noise vs an 80-bit reference | `results/e3_precision.txt` |
| E4 | `experiments/e4_throughput.rs` | CPU cost of 12/31-band stereo float64; denormal slowdown with and without FTZ/DAZ | `results/e4_throughput.txt` |

Shared reference math: `experiments/dsp_reference.py` (band layouts, analog bell, cookbook
bell, matched bell, response evaluation).

## Re-run

Needs Python 3 with NumPy, and Rust. Run from `research/experiments`:

```bash
python3 e1_cramping.py && python3 e2_band_interaction.py && python3 e2b_minimax_adaptive_q.py && python3 e3_precision.py
```

```bash
rustc -C opt-level=3 -C target-cpu=native e4_throughput.rs -o /tmp/skyeq_e4 && /tmp/skyeq_e4
```

Measured on: Intel i7-1165G7, Ubuntu 24.04, Python 3.12.3, NumPy 2.5.4, Rust 1.100.1.
