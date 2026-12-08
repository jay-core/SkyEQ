#include <math.h>
#include <stdio.h>
#include <string.h>

#include "skyeq.h"

static int failures = 0;

static void check(int ok, const char *what)
{
    if (!ok) {
        fprintf(stderr, "FAIL: %s\n", what);
        failures++;
    }
}

static skyeq_params cut_at_1k(void)
{
    skyeq_params params;
    memset(&params, 0, sizeof params);
    params.abi_version = SKYEQ_ABI_VERSION;
    params.max_boost_db = 6.0;
    params.long_term_dbfs = -10.0;
    params.long_term_seconds = 60.0;
    params.bands[0].kind = SKYEQ_BAND_BELL;
    params.bands[0].freq_hz = 1000.0;
    params.bands[0].gain_db = -12.0;
    params.bands[0].q = 1.0;
    return params;
}

static double tone_gain_db(skyeq_instance *eq)
{
    float block[256 * 2];
    double in_power = 0.0;
    double out_power = 0.0;
    for (int b = 0; b < 200; b++) {
        for (int i = 0; i < 256; i++) {
            double t = (double)(b * 256 + i) / 48000.0;
            float s = (float)(0.25 * sin(2.0 * 3.14159265358979 * 1000.0 * t));
            block[2 * i] = s;
            block[2 * i + 1] = s;
            if (b >= 100) {
                in_power += (double)s * s;
            }
        }
        check(skyeq_process(eq, block, 256) == SKYEQ_OK, "process");
        for (int i = 0; b >= 100 && i < 256; i++) {
            check(isfinite(block[2 * i]) && isfinite(block[2 * i + 1]), "finite output");
            out_power += (double)block[2 * i] * block[2 * i];
        }
    }
    return 10.0 * log10(out_power / in_power);
}

static double widest_left_right_gap(skyeq_instance *eq)
{
    float block[256 * 2];
    double gap = 0.0;
    for (int b = 0; b < 200; b++) {
        for (int i = 0; i < 256; i++) {
            double t = (double)(b * 256 + i) / 48000.0;
            block[2 * i] = (float)(0.25 * sin(2.0 * 3.14159265358979 * 440.0 * t));
            block[2 * i + 1] = 0.0f;
        }
        check(skyeq_process(eq, block, 256) == SKYEQ_OK, "process");
        for (int i = 0; b >= 150 && i < 256; i++) {
            gap = fmax(gap, fabs((double)block[2 * i] - (double)block[2 * i + 1]));
        }
    }
    return gap;
}

int main(void)
{
    check(skyeq_abi_version() == SKYEQ_ABI_VERSION, "version");

    skyeq_format format = { SKYEQ_ABI_VERSION, 48000, 2, 256 };
    skyeq_instance *eq = NULL;
    check(skyeq_create(&format, &eq) == SKYEQ_OK && eq != NULL, "create");

    skyeq_format mono = format;
    mono.channels = 1;
    skyeq_instance *refused = eq;
    check(skyeq_create(&mono, &refused) == SKYEQ_BAD_FORMAT && refused == NULL, "mono refused");
    check(skyeq_create(NULL, &refused) == SKYEQ_NULL_POINTER, "null format refused");

    skyeq_params params = cut_at_1k();
    check(skyeq_set_params(eq, &params) == SKYEQ_OK, "set params");
    skyeq_params bad = params;
    bad.bands[1].kind = 99;
    check(skyeq_set_params(eq, &bad) == SKYEQ_BAD_PARAMS, "unknown band kind refused");
    bad = params;
    bad.abi_version = 7;
    check(skyeq_set_params(eq, &bad) == SKYEQ_ABI_MISMATCH, "wrong version refused");

    uint32_t latency = 0;
    check(skyeq_latency_frames(eq, &latency) == SKYEQ_OK && latency == 111, "latency 111 frames");

    double gain = tone_gain_db(eq);
    check(gain < -11.0 && gain > -13.0, "a -12 dB bell at 1 kHz cuts a 1 kHz tone by 12 dB");

    bad = params;
    bad.layers.stereo = 3u;
    check(skyeq_set_params(eq, &bad) == SKYEQ_BAD_PARAMS, "unknown stereo mode refused");
    bad = params;
    bad.layers.bass_corner_hz = 10.0;
    bad.layers.bass_amount_pct = 100.0;
    check(skyeq_set_params(eq, &bad) == SKYEQ_BAD_PARAMS, "a 10 Hz bass corner refused");
    skyeq_params narrow = params;
    narrow.layers.stereo = SKYEQ_STEREO_WIDTH;
    narrow.layers.stereo_pct = 0.0;
    check(skyeq_set_params(eq, &narrow) == SKYEQ_OK, "width 0 %");
    double gap = widest_left_right_gap(eq);
    if (gap >= 1e-6) {
        fprintf(stderr, "left and right differ by %g\n", gap);
    }
    check(gap < 1e-6, "width 0 % plays a left-only tone in both ears alike");

    float block[257 * 2] = { 0 };
    check(skyeq_process(eq, block, 257) == SKYEQ_BAD_FORMAT, "oversized block refused");
    check(skyeq_destroy(eq) == SKYEQ_OK, "destroy");
    check(skyeq_destroy(NULL) == SKYEQ_OK, "destroy null");

    if (failures == 0) {
        printf("C ABI: all checks passed (a 1 kHz tone reads %.2f dB through a -12 dB bell)\n", gain);
    }
    return failures == 0 ? 0 : 1;
}
