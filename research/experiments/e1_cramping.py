"""
E1 - How far does a digital bell drift from the ideal (analog) bell?

Claim under test: the cookbook (bilinear) bell is exact at f0 but its shape is
squeezed ("cramped") toward Nyquist, so high bands of a 31-band EQ are wrong at
44.1/48 kHz; a magnitude-matched design removes most of that error.

Metric: max |digital dB - analog dB| over 20 Hz .. min(20 kHz, 0.999*fs/2).
"""
import numpy as np
import dsp_reference as ref

GAIN_DB = 12.0
Q_THIRD = ref.q_for_spacing(2.0 ** (1.0 / 3.0))   # 4.318, one third-octave band
Q_12 = ref.q_for_spacing(1000.0 ** (1.0 / 12.0))  # 12-band layout spacing


def max_err(design, fs, f0, q):
    f = np.geomspace(20.0, min(20000.0, 0.999 * fs / 2.0), 4000)
    b, a = design(fs, f0, GAIN_DB, q)
    ideal = 10.0 * np.log10(ref.analog_peak_mag2(f, f0, GAIN_DB, q))
    return float(np.max(np.abs(ref.biquad_mag_db(b, a, f, fs) - ideal)))


def run(label, q, centers):
    print(f"\n{label}  (gain +{GAIN_DB:.0f} dB, Q = {q:.3f})")
    print(f"{'fs':>7} {'f0 Hz':>8} {'bilinear err dB':>16} {'matched err dB':>15}")
    for fs in (44100.0, 48000.0, 96000.0):
        for f0 in centers:
            if f0 >= 0.49 * fs:
                continue
            e_b = max_err(ref.rbj_peak, fs, f0, q)
            e_m = max_err(ref.matched_peak, fs, f0, q)
            print(f"{fs:7.0f} {f0:8.0f} {e_b:16.3f} {e_m:15.3f}")


if __name__ == "__main__":
    run("31-band (third-octave) bells", Q_THIRD, [1000.0, 8000.0, 12589.0, 15849.0, 19953.0])
    run("12-band bells", Q_12, [1500.0, 4730.0, 8410.0, 14960.0])
