# SkyEQ — Features Beyond the EQ

Status: **Proposal for discussion** (D10–D13 in `DIRECTIVES.md`)

## 1. How to be minimal *and* feature-packed

**One hamburger menu holds every feature beyond the EQ** (D17, concept card UI-3). The main
window is the instrument: the panel, its scales, one readout line, and what must always be
in reach (tabs, output, Bypass, A/B, Protect's status, accuracy). The menu's **Sound chain**
list shows the signal path in order:

```
PREAMP −4.2 → EQ 31 → BASS → DYNAMICS → SPACE → STEREO → PROTECT → OUT
```

Each stage has an on/off square, its current value, and ↗ to open its editor. Protect is
always on and cannot be switched off there. A new feature costs one line in the menu, not a
panel in the window, so the window stays minimal as SkyEQ grows.

Every feature must pass three gates before it is accepted:

| Gate | Question | Fails if |
|---|---|---|
| **Real-time safe** | Fixed cost per sample, no allocation, bounded latency? | needs look-ahead over 10 ms, variable cost, or file access |
| **Predictable** | Same input + same settings → same output on every OS? | depends on randomness, learning or timing |
| **Device-safe** | Can it harm a speaker, an ear, or the driver? | it can raise peaks or bass beyond the device's limits without a guard |

## 2. Boom 3D (the "BoomEQ" benchmark), and how to beat it

Boom 3D's published features: 31-band graphic EQ with presets, 3D surround on any
headphones, Ambience, Fidelity, Night Mode, Spatial, a system-wide volume booster with
"controlled boost", per-app volume, and a remote app.

| Boom 3D | SkyEQ equivalent | How SkyEQ is better (and proves it) |
|---|---|---|
| 31-band graphic EQ | Graphic 12/31 + parametric + spectrum + draw | Bands land where set (±0.2–1.6 dB measured, E2b) with the accuracy shown; cramp-free top bands; 64-bit; large handles, fine mode |
| Presets | Curve presets + 12 sound-system simulations | One preset renders on every layout; simulations show their physical limits honestly |
| 3D surround on headphones | **Stereo → Virtual speakers** (HRTF), crossfeed | Uses published HRTF sets (SOFA); crossfeed is v1; no "patent-pending" black box |
| Ambience / Spatial | **Space** (short room / hall) + **Stereo width** | Fixed, documented reverb designs; width with a mono-compatibility meter |
| Fidelity | **Clarity**: gentle high-frequency exciter + de-esser | Level-matched A/B shows what it really adds |
| Night Mode | **Dynamics → Night** + loudness compensation (ISO 226) | Slow, transparent leveling; no pumping faster than 1 s |
| Volume booster | **Safe Boost** | Loudness (LUFS) rises through gentle multiband dynamics and a true-peak limiter. A plain gain beyond 0 dBFS is never applied. A device-aware ceiling protects small speakers |
| Per-app volume | **Apps** (per-app volume, later per-app EQ) | Linux: native (PipeWire streams). Windows: native session volumes. macOS: needs process taps. iOS: not possible. Stated per platform |
| Remote app | Phone as remote **and as measurement mic** | The iOS app also measures the desktop speakers (docs/01 C10) |
| — | **Protect** (device health), see §4 | Boom does not publish an equivalent |
| — | Analyzer, loudness meter, activity log, A/B blind test | Instrument-grade readouts |

## 3. Adobe Audition, and what transfers to live output

Audition is a file and multitrack editor. Only its **real-time-safe** effects transfer to a
live system output. Offline tools (spectral editing, healing, multitrack) do not.

| Audition feature | Real-time safe? | SkyEQ module | Tier |
|---|---|---|---|
| Parametric Equalizer (IIR; frequency, Q, gain) | Yes | EQ → Parametric | v1 |
| Graphic Equalizer (FIR, fixed bands) | Yes, with latency | EQ → Graphic, studio mode (linear phase) | v1 / v2 |
| FFT Filter (draw a curve) | Yes, with latency | EQ → **Draw** (minimum or linear phase) | v2 |
| Dynamics: gate, compressor, expander, limiter | Yes | Dynamics | v1 (compressor, limiter), v2 (gate, expander) |
| Hard Limiter | Yes | Protect → true-peak limiter | v1 |
| Multiband Compressor | Yes | Dynamics → Multiband (also powers Safe Boost) | v2 |
| Speech Volume Leveler | Yes (slow AGC) | Dynamics → Leveler | v2 |
| DeHummer (50/60 Hz and harmonics) | Yes | Clarity → De-hum | v2 |
| DeEsser | Yes | Clarity → De-ess | v2 |
| Adaptive Noise Reduction / DeNoise | Yes, but costly and signal-dependent | Clarity → Denoise (fixed-profile version only) | v3 |
| Stereo Expander *(to verify name)* | Yes | Stereo → Width | v1 |
| Center Channel Extractor *(to verify)* | Yes | Stereo → Dialogue focus / vocal reduce | v2 |
| Channel Mixer (swap, mono, balance) | Yes | Stereo → Mixer | v1 |
| Convolution / Studio Reverb | Yes | Space | v2 |
| Frequency Analysis (log or linear axis) | Yes (read-only) | Analyzer: RTA 1/3-octave, FFT, **log / linear axis**, peak hold, before/after | v1 |
| Phase / correlation meter | Yes (read-only) | Analyzer → Stereo meter | v1 |
| Loudness meter (ITU-R BS.1770) | Yes (read-only) | Analyzer → LUFS (momentary, short-term, integrated) | v1 |
| Match Loudness | Offline as a file tool; live version = slow leveler | Dynamics → Leveler | v2 |
| Spectral editing, healing, multitrack, recording | **No** (offline editing) | — (out of scope) | — |

## 4. Protect — device health and driver safety (always on)

| Guard | What it prevents | Behavior |
|---|---|---|
| True-peak limiter (−1 dBTP ceiling) | clipping, harsh peaks | fixed look-ahead, fixed latency |
| Speaker floor guard | small drivers over-excursing on deep bass | a protective high-pass at the device floor; the missing bass is rendered as virtual bass |
| Maximum boost per device | overdriving amplifiers and drivers | +12 dB; +6 dB below what a speaker plays, e.g. 150 Hz on a laptop (card R-18) |
| Long-term level guard | voice-coil heating on tiny speakers | a slow RMS limiter (seconds to minutes), shown as "% of safe" |
| Subsonic and DC blocker | inaudible energy wasting excursion | a fixed high-pass below 15–20 Hz |
| Click-free switching | pops on enable, bypass, preset change, device change | fixed crossfades and start/stop ramps |
| Sanitized output | NaN, Inf or denormals reaching the driver | checked at the output; on any fault the chain passes audio through unchanged |
| Watchdog | engine overrun or hang | automatic pass-through; reported in the activity log |
| Hearing guard (headphones) | long loud sessions | optional exposure estimate after calibration; advisory, never a medical claim |
| Driver hygiene | instability | user-space only, never takes exclusive mode, follows the device's format, survives hot-plug |

## 5. Editors (how sound is edited)

| Editor | For | Interaction |
|---|---|---|
| **Simple** | everyone | five macro faders: Bass, Warmth, Clarity, Air, Space |
| **Graphic 12 / 31** | quick, precise shaping | large handles, column-wide hit area, draw across bands, Shift for fine control |
| **Parametric** | exact filters | numbered nodes on the curve: drag sets frequency and gain, wheel sets Q; types bell, shelves, high- and low-pass, notch |
| **Spectrum** | seeing the sound | 1/3-octave RTA and FFT, log/linear axis, peak hold, before/after, cursor readout |
| **Draw** (v2) | free curves | draw on the panel, smoothed; minimum or linear phase |
| **Activity log** | trust and undo | every change with time and value; click a line to return to it |

## 6. Everything else worth having

| Feature | Tier | Notes |
|---|---|---|
| Output switcher with per-device profiles | v1 | the header's output name, and the menu's Output list |
| A/B and blind A/B (level-matched) | v1 / v2 | the header's A/B boxes |
| Hotkeys: bypass, next preset, A/B | v1 | global where the OS allows |
| Tray / menu-bar quick panel | v1 | preset, bypass, Safe Boost |
| Import and export (Equalizer APO, AutoEQ, CSV, WAV impulse response) | v1 / v2 | docs/01 C9 |
| Measure and correct (sweep, mic calibration, phone-as-mic) | v2 | docs/01 C10 |
| Per-app volume, then per-app EQ | v2 / v3 | platform-limited, see §2 |
| File mode: run a file through the same chain | v3 | offline and deterministic; the same code path |
| Internet radio, music player (Boom has them) | **No** | outside an EQ's job, so it is left out to stay minimal |
