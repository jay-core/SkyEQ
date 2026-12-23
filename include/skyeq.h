/*
 * skyeq.h — C ABI for hosts inside the OS audio process (concept card P1-8).
 *
 * Phase 1 sketch, written by hand to match crates/skyeq-ffi/src/lib.rs.
 * From P2 it is generated from the Rust declarations and checked in CI.
 *
 * Rules:
 *   - Every call returns a status code (or a plain value) and never unwinds.
 *   - Every pointer is null-checked; out-of-range values are refused with
 *     SKYEQ_BAD_PARAMS and nothing changes.
 *   - Every struct starts with abi_version, which must equal SKYEQ_ABI_VERSION.
 *
 * Threads:
 *   skyeq_abi_version            anywhere
 *   skyeq_create, skyeq_destroy  setup thread, never during skyeq_process
 *   skyeq_set_params             one control thread (wait-free for audio)
 *   skyeq_process                the audio thread only (real-time safe)
 */
#ifndef SKYEQ_H
#define SKYEQ_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define SKYEQ_ABI_VERSION 3u
#define SKYEQ_MAX_BANDS   31
#define SKYEQ_MAX_FRAMES  16384u

typedef int32_t skyeq_status;
#define SKYEQ_OK             0
#define SKYEQ_NULL_POINTER  -1
#define SKYEQ_ABI_MISMATCH  -2
#define SKYEQ_BAD_FORMAT    -3
#define SKYEQ_BAD_PARAMS    -4
#define SKYEQ_PANICKED      -5

/* Band kinds. */
#define SKYEQ_BAND_UNUSED      0u
#define SKYEQ_BAND_BELL        1u
#define SKYEQ_BAND_LOW_SHELF   2u
#define SKYEQ_BAND_HIGH_SHELF  3u
#define SKYEQ_BAND_HIGH_PASS   4u
#define SKYEQ_BAND_LOW_PASS    5u
#define SKYEQ_BAND_NOTCH       6u

typedef struct skyeq_format {
    uint32_t abi_version;   /* SKYEQ_ABI_VERSION */
    uint32_t sample_rate;   /* 44100 ... 384000 */
    uint32_t channels;      /* 2 in v1 */
    uint32_t max_frames;    /* largest block given to skyeq_process */
} skyeq_format;

typedef struct skyeq_band {
    uint32_t kind;          /* SKYEQ_BAND_* */
    double   freq_hz;
    double   gain_db;
    double   q;
} skyeq_band;

#define SKYEQ_STEREO_UNCHANGED 0u
#define SKYEQ_STEREO_WIDTH     1u
#define SKYEQ_STEREO_CROSSFEED 2u

typedef struct skyeq_layers {
    double   bass_corner_hz;
    double   bass_amount_pct;
    double   dynamics_pct;
    uint32_t stereo;
    double   stereo_pct;
} skyeq_layers;

typedef struct skyeq_params {
    uint32_t   abi_version; /* SKYEQ_ABI_VERSION */
    skyeq_band bands[SKYEQ_MAX_BANDS];
    double     preamp_db;
    uint32_t   bypass;      /* non-zero: EQ bypassed, Protect stays on */
    uint32_t   transition;  /* 0 glide (20 ms), 1 crossfade (50 ms) */
    double     floor_hz;    /* 0 = off */
    double     max_boost_db;
    double     long_term_dbfs;
    double     long_term_seconds;
    skyeq_layers layers;
    double     lift_db;        /* 0 ... 12 */
    double     bass_db;        /* 0 ... 10; 0 = off */
    double     bass_corner_hz; /* 20 ... 500, read when bass_db > 0 */
} skyeq_params;

/* The block the Windows APO shares with SkyEQ's window, named SKYEQ_SHARED_NAME. */
#define SKYEQ_SHARED_NAME L"Global\\SkyEQ.3"
typedef struct skyeq_shared {
    volatile uint32_t sequence; /* odd while the window writes */
    uint32_t     enabled;       /* 0: pass the sound through */
    skyeq_params params;
    volatile uint32_t heard;    /* one more for every buffer of sound */
    uint32_t     channels;      /* of the output the APO last started on */
    uint32_t     rate;          /* the same, Hz */
    uint32_t     state;         /* skyeq_effect_state */
    uint32_t     hosted;        /* the driver's own effects the APO runs first */
    volatile uint32_t beat;     /* one more several times a second while SkyEQ runs */
} skyeq_shared;

/* How the APO is. */
typedef enum skyeq_effect_state {
    SKYEQ_EFFECT_IDLE = 0,
    SKYEQ_EFFECT_READY = 1,
    SKYEQ_EFFECT_FORMAT = 2,
    SKYEQ_EFFECT_FAILED = 3,
    SKYEQ_EFFECT_REFUSED = 4
} skyeq_effect_state;

typedef struct skyeq_instance skyeq_instance; /* opaque */

uint32_t     skyeq_abi_version(void);
skyeq_status skyeq_create(const skyeq_format *format, skyeq_instance **out);
skyeq_status skyeq_set_params(skyeq_instance *instance, const skyeq_params *params);
skyeq_status skyeq_process(skyeq_instance *instance, float *samples, uint32_t frames);
skyeq_status skyeq_latency_frames(const skyeq_instance *instance, uint32_t *out);
skyeq_status skyeq_destroy(skyeq_instance *instance);

#ifdef __cplusplus
}
#endif

#endif /* SKYEQ_H */
