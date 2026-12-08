# SkyEQ — Catalog of Everything Possible

Legend for platforms: **Y** = feasible, **P** = partial or with limits (see note), **N** = not
possible.
Tiers: **v1** core release · **v2** advanced · **v3** later or research.
Concept IDs refer to `01_concept_deep_dives.md`.

## A. Equalization

| Feature | Tier | Linux | Win | Mac | iOS | Concept |
|---|---|---|---|---|---|---|
| 31-band third-octave graphic EQ (ISO centers) | v1 | Y | Y | Y | Y | C6 |
| 12-band graphic EQ | v1 | Y | Y | Y | Y | C6 |
| Interaction-compensated solver (achieved curve ≈ sliders) | v1 | Y | Y | Y | Y | C5 |
| Displayed accuracy figure ("±0.4 dB") | v1 | Y | Y | Y | Y | C5, C13 |
| Cramp-free high bands (matched design) | v1 | Y | Y | Y | Y | C3 |
| 0.1 dB slider steps, 0.01 dB fine drag, typed values | v1 | Y | Y | Y | Y | C14 |
| Parametric mode (bell, shelves, high/low cut, notch) | v1 | Y | Y | Y | Y | C3 |
| Per-channel EQ (L/R different, mid/side) | v2 | Y | Y | Y | Y | C2 |
| Multichannel (5.1/7.1) | v2 | Y | Y | Y | N (stereo only) | C1 |
| Oversampled precision mode | v2 | Y | Y | Y | Y | C3 |
| Linear- or minimum-phase FIR "studio mode" | v2 | Y | Y | Y | P (latency) | C5 |
| Dynamic EQ (band gain follows level) | v2 | Y | Y | Y | Y | C11 |
| Per-application EQ | v3 | Y | P (stream-level only) | P (process taps) | N | C1 |

## B. Protection and level

| Feature | Tier | Linux | Win | Mac | iOS | Concept |
|---|---|---|---|---|---|---|
| Auto preamp from solved response | v1 | Y | Y | Y | Y | C7 |
| True-peak safety limiter | v1 | Y | Y | Y | Y | C7 |
| Clip and limiter activity meters | v1 | Y | Y | Y | Y | C7 |
| Smart headroom (slow give-back) | v2 | Y | Y | Y | Y | C7 |
| Loudness compensation (ISO 226) | v1 | Y | Y | Y | Y | C12 |
| Volume-linked loudness (reads system volume) | v2 | Y | Y | Y | P | C12 |
| Night mode (gentle compression) | v2 | Y | Y | Y | Y | C11 |

## C. Presets

| Feature | Tier | Linux | Win | Mac | iOS | Concept |
|---|---|---|---|---|---|---|
| Save / load / rename / delete user presets | v1 | Y | Y | Y | Y | C9 |
| Built-in genre and use-case presets | v1 | Y | Y | Y | Y | C9 |
| Presets as curves (work on 12, 31 and parametric) | v1 | Y | Y | Y | Y | C9 |
| Import Equalizer APO / AutoEQ / GraphicEQ / CSV | v1 | Y | Y | Y | Y | C9 |
| Export to the same + PipeWire config + WAV impulse response | v2 | Y | Y | Y | Y | C9 |
| Per-output-device auto-switching profiles | v1 | Y | Y | Y | P (route-based) | C10 |
| Glitch-free preset crossfade | v1 | Y | Y | Y | Y | C8 |
| Preset library sync between devices (file-based, offline) | v3 | Y | Y | Y | Y | C9 |

## D. Sound-system simulation

| Feature | Tier | Linux | Win | Mac | iOS | Concept |
|---|---|---|---|---|---|---|
| Voicing curves (studio, hi-fi, club, car, hall, vintage...) | v1 | Y | Y | Y | Y | C11 |
| Device physical-limit model (laptop, earbuds, small BT...) | v1 | Y | Y | Y | Y | C10 |
| Virtual bass (missing fundamental) | v1 | Y | Y | Y | Y | C11 |
| Physical-limit indicator | v1 | Y | Y | Y | Y | C11 |
| Headphone crossfeed | v1 | Y | Y | Y | Y | C11 |
| Room / hall reverb (synthetic impulse response) | v2 | Y | Y | Y | Y | C11 |
| Crosstalk cancellation for laptop speakers (wider stage) | v2 | Y | Y | Y | P | C11 |
| Virtual speakers over headphones (HRTF, SOFA files) | v3 | Y | Y | Y | Y | C11 |
| High-frequency exciter for dull speakers | v2 | Y | Y | Y | Y | C11 |

## E. Measurement and calibration

| Feature | Tier | Linux | Win | Mac | iOS | Concept |
|---|---|---|---|---|---|---|
| Live spectrum analyzer (before/after) | v1 | Y | Y | Y | Y | C13 |
| Achieved-response overlay | v1 | Y | Y | Y | Y | C13 |
| Sweep measurement with USB mic + calibration file | v2 | Y | Y | Y | Y | C10 |
| Phone-as-measurement-mic for desktop speakers | v2 | Y | Y | Y | Y (as the mic) | C10 |
| Auto-correct to target (capped, smoothed) | v2 | Y | Y | Y | Y | C10 |
| Headphone correction database import | v1 | Y | Y | Y | Y | C10 |
| Loopback self-test | v2 | Y | P | P | N | C13 |

## F. Control and comfort

| Feature | Tier | Linux | Win | Mac | iOS | Concept |
|---|---|---|---|---|---|---|
| Simple / Graphic / Expert layers | v1 | Y | Y | Y | Y | C14 |
| Macro knobs (Bass, Warmth, Clarity, Air, Space) | v1 | Y | Y | Y | Y | C14 |
| Unlimited undo / redo | v1 | Y | Y | Y | Y | C14 |
| A/B with automatic level match | v1 | Y | Y | Y | Y | C14 |
| Blind A/B with result statistics | v2 | Y | Y | Y | Y | C14 |
| Tray / menu-bar quick panel | v1 | Y | Y | Y | N (Control Center route) | C15 |
| Global bypass hotkey (click-free) | v1 | Y | Y | Y | N | C14 |
| Descriptive words → curve, offline ("less muddy") | v3 | Y | Y | Y | Y | C14 |
| Command line control and scripting | v1 | Y | Y | Y | N | C15 |

## G. Reliability and trust

| Feature | Tier | Linux | Win | Mac | iOS | Concept |
|---|---|---|---|---|---|---|
| No allocation, locks or I/O on the audio thread (compile-time) | v1 | Y | Y | Y | Y | C8 |
| Denormal protection (FTZ/DAZ, FZ) | v1 | Y | Y | Y | Y | C8 |
| Bit-identical output across platforms (same rate) | v1 | Y | Y | Y | Y | C17 |
| Fail-safe: EQ crash → audio falls back to hardware | v1 | Y | P | Y | Y | C1 |
| Self-healing install (re-register after updates) | v1 | N/A | Y | Y | N/A | C1 |
| Offline, no account, no telemetry | v1 | Y | Y | Y | Y | — |

## H. Not possible (any platform)

- Bass below a speaker's physical floor at real loudness: perceived only, via virtual bass.
- Exact copy of a named real-world sound system.
- On Windows: processing exclusive-mode or ASIO applications.
- On iOS: automatic insertion, other sample rates than 48 kHz, apps with video on screen at
  selection time.
- Overriding hardware speaker protection.
