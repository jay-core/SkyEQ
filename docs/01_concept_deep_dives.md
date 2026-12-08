# SkyEQ — Concept Deep Dives

Status: **Research complete, concepts proposed — awaiting your decisions** (2026-12-07)

Every concept below follows the same shape:
**Problem → Options → Evidence → Recommendation → Decisions for you.**

Options are ranked by the project's first rule, set on 2026-12-07:
**reliable, predictable implementation first**. Precision and speed come next; novelty last.
Where a number is quoted, it was measured here (experiments E1–E4 in `research/`) or comes
from a cited source. Anything unverified is marked *to verify*.

Concept map (parts → subparts):

```
SkyEQ
├── A. Signal path (runs on the audio thread)
│   ├── C1  Capture point        – where we get the system's audio, per OS
│   ├── C2  Format & precision   – 64-bit internal, deterministic math
│   ├── C3  Band filter design   – the math of one band
│   ├── C4  Filter realization   – the structure that runs that math
│   ├── C7  Gain staging         – headroom, limiter, never clip
│   └── C8  Real-time safety     – no alloc/locks, FTZ, smooth changes
├── B. Shaping (runs off the audio thread)
│   ├── C5  Graphic-EQ solver    – "what you set is what you get"
│   ├── C6  Band layouts         – 12 and 31 bands
│   ├── C9  Presets              – curves, files, import/export
│   ├── C10 Device profiles      – per-output profiles, measurement
│   ├── C11 System simulation    – voicing, virtual bass, space
│   └── C12 Loudness compensation
├── C. Trust
│   ├── C13 Verification         – analyzer, test harness, golden files
│   └── C17 Determinism          – same bits on every OS
└── D. People
    ├── C14 Control & UX         – easy and precise at once
    ├── C15 Platform shells & UI
    └── C16 Language             – see 03_decision_language.md
```

---

## C1. Capture point — where SkyEQ enters the audio path

**Problem.** An EQ can only change sound it receives. "Controlling the audio driver" in
practice means inserting SkyEQ into the operating system's audio graph, between apps and
the hardware. Each OS offers different doors, and they differ in reliability.

### Linux (PipeWire 1.0.5 on this machine)

| Option | How it works | Reliability / predictability | Notes |
|---|---|---|---|
| **L1. Own virtual sink (separate process)** | SkyEQ creates a "SkyEQ" sink in PipeWire, processes, forwards to the hardware sink; WirePlumber makes it default | **High.** A crash removes only the SkyEQ sink, and audio falls back to the hardware. Fully user-space. | The model EasyEffects uses. One PipeWire quantum of latency (configurable). |
| L2. Plugin inside PipeWire's filter-chain | Our DSP built as an LV2/LADSPA plugin, loaded by `libpipewire-module-filter-chain` | Medium-high. No separate process to keep alive, but a bug in our plugin crashes the PipeWire daemon, which takes down **all** audio. | Filter-chain already has builtin biquads and a `param_eq` (PipeWire docs). |
| L3. ALSA plugin / PulseAudio LADSPA sink | Legacy stacks | Medium. Only for distros without PipeWire. | Later, if needed. |

**Recommendation: L1** (isolation of failure). Ship the LV2 plugin (L2) as a bonus for power users.

### Windows 11

| Option | How it works | Reliability / predictability | Notes |
|---|---|---|---|
| **W1. APO registered on chosen endpoints (Equalizer APO model)** | A user-mode DLL loaded by the Windows audio engine (`audiodg.exe`) for the devices the user selects | **Medium.** Zero added latency, no kernel code. But Microsoft does not support this deployment path, and driver updates or Windows updates can remove the registration. User reports on 25H2 are mixed. | Exclusive-mode and ASIO apps bypass all APOs. |
| W2. Signed APO driver package | `Class=AudioProcessingObject` INF, signed via Microsoft; Windows 11 APOs must use the CAPX APIs and pass HLK tests | High *once accepted*, but the path is designed for hardware vendors and binds to specific hardware. *To verify:* whether a third party can target arbitrary devices. | Microsoft Learn: Windows 11 APIs for APOs; deploying APOs. |
| W3. Virtual audio device (kernel driver) + user-mode engine | Like FxSound: a virtual output device; SkyEQ captures it and renders to the real device via WASAPI | Medium. Works on every device, but a kernel-driver bug can crash Windows. Needs attestation signing (EV certificate). Adds a buffer of latency. | Based on Microsoft's SysVAD sample. |

**Recommendation: W1 for v1, plus a self-healing installer.** The installer detects a lost
registration after driver or Windows updates and offers a one-click repair. Evaluate W3 later
only if W1 proves fragile in testing. Avoid writing kernel code unless forced: a kernel bug
means a crashed machine.

### macOS

| Option | How it works | Reliability / predictability | Notes |
|---|---|---|---|
| **M2. Virtual output device (AudioServerPlugIn)** | User-space HAL plug-in in `/Library/Audio/Plug-Ins/HAL`; the user picks "SkyEQ" as output; the app processes and forwards to the real device | **High, proven.** Same model as eqMac, BlackHole and Pragmatic Audio PEQ (signed and notarised). | Admin install, Core Audio restart once. Adds about one buffer of latency. |
| M1. Core Audio process tap (macOS 14.2+) | `AudioHardwareCreateProcessTap` taps all processes (muted), then an aggregate device and IOProc processes and plays out | Medium (young API). No driver install, but needs an audio-capture permission prompt. Developers report silent all-zero buffers and level attenuation. A denied permission produces silence, not an error. | Apple forums 825780, 806799; AudioCap sample. |

**Recommendation: M2 for v1. Spike M1** in the macOS phase and switch only if measurements
show it is as stable.

### iOS / iPadOS

| Option | How it works | Reliability / predictability | Notes |
|---|---|---|---|
| **I1. iOS 27 Media Device Extension** | SkyEQ appears as an output in Control Center. iOS hands it other apps' audio; the app filters it and plays it to the speaker or headphones | Medium. Requires iOS 27, a special entitlement (`com.apple.developer.media-device-extension`), the app running, and the user selecting the route. Format is fixed at 48 kHz float32 stereo. Apps with video on screen refuse the route. | Confirmed by an open sample (`ios27-media-device-passthrough`) and a shipping app (Pragmatic Audio PEQ, Oct 2026). Apple's own docs not yet read: *to verify*. The sample's README (read 2026-12-07) says the entitlement cannot be added from Xcode: the App ID needs the capability switched on in Apple's developer portal (a paid account), and Apple grants it for alternative distribution. |
| I2. In-app player | SkyEQ plays the user's own files | High, but not system-wide. | Fallback and demo mode. |
| I3. AUv3 plugin | Runs inside host apps (GarageBand and others) | High, but only inside hosts. | Later. |
| I4. Hardware PEQ programming | Write EQ into USB/Bluetooth DACs that have onboard DSP | Device-specific protocols. | The literal "control the hardware" option, later. |

**Recommendation: I1 primary (iOS 27+), I2 always available.**

**Decisions for you:** (1) accept L1 / W1 / M2 / I1 as v1 doors; (2) Android is out of scope
unless you want it (Pragmatic Audio shows it works per-player, not system-wide).

---

## C2. Signal format and precision policy

**Problem.** Rounding error and format conversions are where "ultra precision" is won or lost.

**Evidence (E3).** One low bell (25 Hz, +12 dB) at 96 kHz, error against an 80-bit reference:

| Structure | float32 | float64 |
|---|---|---|
| Direct Form II | −30 dB (audible) | −205 dB |
| Direct Form I | −46 dB | −224 dB |
| Transposed DF II | −46 dB | −225 dB |
| SVF (trapezoidal) | −93 dB | **−287 dB** |

Storing coefficients as float32 alone moves a 20 Hz band by **0.20 dB** at 96/192 kHz.
float64 coefficients: about 1e-11 dB error.

**Options.** (a) float32 everywhere; (b) float64 inside, float32 at the boundary;
(c) float64 inside plus dither on any integer output.

**Recommendation: (c).** float64 for every coefficient, state and gain. Convert to the OS format
(usually float32) only at the edge. Add TPDF dither only when the output is integer
(16/24-bit). The cost was measured in E4 and is negligible.

**Decision for you:** none, unless you want to discuss float32 for battery on iOS. Not
recommended: 31 bands in float64 cost 1.4 % of one core.

---

## C3. Band filter design — the math of one band

**Problem.** The textbook bell (RBJ "Audio EQ Cookbook", bilinear transform) is exact at its
center but squeezed ("cramped") near the top of the spectrum. A 31-band EQ has bands at
12.5, 16 and 20 kHz, right where that error lives.

**Evidence (E1)**, +12 dB third-octave bell, max error against the ideal analog bell:

| fs | band | cookbook (bilinear) | matched design |
|---|---|---|---|
| 44.1 kHz | 16 kHz | 5.73 dB | 0.58 dB |
| 44.1 kHz | 20 kHz | **8.84 dB** | 1.56 dB |
| 48 kHz | 20 kHz | 7.04 dB | 0.97 dB |
| 96 kHz | 20 kHz | 1.42 dB | **0.11 dB** |

**Options.**

| Option | Precision | Predictability | Cost |
|---|---|---|---|
| Cookbook bilinear | poor above 8 kHz at 44.1/48k | trivial, closed form | lowest |
| **Matched design** (exact poles + magnitude matched at DC, f0, Nyquist; Vicanek 2016) | 6–14× better | closed form, no iteration | same per-sample cost |
| Orfanidis prescribed-Nyquist-gain bell | similar to matched | closed form | same |
| 2× oversampling inside the EQ | near-ideal | adds resampler latency and complexity | 2×+ CPU |
| FIR (linear or minimum phase) | arbitrary | fixed latency, large | high |

**Recommendation:** use the **matched design** as default (closed form, deterministic, free).
For 44.1/48 kHz, add an optional *precision mode* with 2× oversampling, decided by measured
error, not by default. Keep FIR for C5's "studio mode".

**Decision for you:** is an extra ~1 ms of latency in precision mode acceptable? *To measure.*

---

## C4. Filter realization — the structure that runs the math

**Problem.** The same transfer function can be computed several ways. They differ in noise,
in behavior when parameters move, and in speed.

**Evidence.** E3 (noise, above) and E4 (speed, stereo, float64, this i7-1165G7):

| Structure | 12-band | 31-band | 31-band @192 kHz |
|---|---|---|---|
| TDF-II | 96 ns/frame | 227 ns/frame (1.1 % of a core @48k) | 4.4 % |
| **SVF** | 117 ns/frame | 297 ns/frame (1.4 % of a core @48k) | 5.7 % |

**Recommendation: SVF (trapezoidal, Simper/Cytomic form) in float64.** It has the lowest
noise by about 60 dB, and its state stays well-behaved when gains move. That matters for
zipper-free sliders. It costs about 30 % more CPU, which is still around 1.5 % of one core.

One subtlety: the SVF realizes the *bilinear* response. To combine it with C3's matched
design, the matched biquad can be converted to an equivalent state-space form with the same
low-noise properties. *Open technical item: prove in Phase 1 by measurement which pairing
(matched + DF-I/TDF-II with float64, or matched in state-space) meets the −200 dB target.*
Both pass the target in float64 per E3.

Speed headroom: today each band waits on its previous sample, so the CPU waits on
dependencies. Packing 4–8 bands into SIMD lanes with a one-sample skew is the known route
to a several-fold speedup. *Not yet measured, and not needed for v1.*

---

## C5. Graphic-EQ solver — "what you set is what you get"

**Problem.** Neighbouring bands overlap. If each band's gain simply equals its slider, the
result misses the slider curve by up to 9 dB. Most graphic EQs work this way; the industry
calls it band interaction.

**Evidence (E2, E2b)**, fs = 48 kHz, max error at band centers and midpoints:

| Case (31-band) | naive | two-pass least squares | **minimax + adaptive width** |
|---|---|---|---|
| all +12 dB | 8.95 | 2.52 | **0.50** |
| smile curve | 3.33 | 1.32 | **0.22** |
| one band +12 | 2.71 | 1.36 | **0.53** |
| random ±12 (3 fixed-seed runs) | 3.7–5.7 | 1.9–2.8 | **0.66–1.55** |
| zigzag ±12 (extreme) | 5.62 | 1.76 | 2.13 |

The 12-band layout is similar: smooth curves 0.15–0.52 dB, random 0.65–1.39 dB.

Published state of the art: a third-octave design with symmetric band filters and prescribed
Nyquist gain reaches **0.81 dB** maximum error (Rämö, Liski, Välimäki 2020). A neural
approximation reaches 1.2 dB (DAFx 2019). A 2024 multi-shelf design covers more than 60 dB
of dynamic range.

**Options.**

| Option | Accuracy | Predictability |
|---|---|---|
| Naive | poor (up to 9 dB) | trivial |
| Two-pass least squares (ACGE idea) | ~2–3 dB | closed form, fixed cost |
| **Minimax + adaptive bandwidth** (measured here) | 0.2–1.6 dB typical | iterative but **fixed iteration count**, runs off the audio thread |
| Published symmetric-band-filter design (2020) | 0.81 dB | closed form + solve |
| Two sections per band / FIR studio mode | arbitrary (<0.1 dB) | more CPU, or fixed latency (FIR) |

**Recommendation.**
1. Implement the published 2020 design and our minimax/adaptive solver behind one trait.
   Run both through the same harness and keep the more accurate one.
2. Fixed iteration counts and fixed candidate widths make the result deterministic and
   bounded in time.
3. The UI shows the *achieved* curve and its maximum deviation, e.g. "accuracy ±0.4 dB".
4. Studio mode: a minimum- or linear-phase FIR for exact curves, with latency shown.

Acceptance target, proposed: **≤ 1.0 dB on smooth or realistic curves at 48 kHz, ≤ 0.5 dB at
96 kHz.** Extreme zigzags are reported honestly, not hidden.

---

## C6. Band layouts — 12 and 31

**31-band:** fixed by standard, ISO 266 / IEC 61260-1 third-octave centers, exact values
1000·10^(n/10) Hz, n = −17…13, labelled 20 Hz … 20 kHz.

**12-band:** no standard exists. Options:

| Option | Centers (Hz) | Spacing | Comment |
|---|---|---|---|
| **A. Log-uniform 20 Hz–20 kHz (proposed)** | 26.6, 47.3, 84.1, 150, 266, 473, 841, 1.5k, 2.66k, 4.73k, 8.41k, 15k | 0.83 octave | Even coverage. Measured accuracy in E2b. |
| B. Octave ISO (10) + 2 extra | 31.5, 63, 125, 250, 500, 1k, 2k, 4k, 8k, 16k + 20 Hz + 20 kHz | uneven ends | Familiar labels, uneven at the edges. |
| C. Musical (perceptual) | denser in 100 Hz–4 kHz | variable | Better for voice; less "graphic". |

Labels for A can round to friendly values (27, 47, 84, 150, 270 …). The engine keeps exact
centers.

**Decision for you:** A, B or C for the 12-band layout.

---

## C7. Gain staging and protection — never clip

**Problem.** Boosts push peaks over 0 dBFS and the OS or DAC clips them: harsh distortion,
and on laptops a protection limiter may kick in.

**Options.** Manual preamp; auto preamp from the slider maximum (common); **auto preamp from
the solved response maximum** (exact); a soft limiter; a true-peak limiter with 4×
oversampled peak detection (ITU-R BS.1770 style).

**Recommendation.**
- Preamp = −(maximum of the *solved* response) by default, which is exact rather than a guess.
- An optional "smart headroom" mode gives back level when the music is quiet. This is
  slower-moving and predictable: no pumping faster than 1 s.
- A true-peak safety limiter is always last in the chain, with fixed lookahead and therefore
  fixed latency.
- The UI shows the headroom used and any limiter activity, so nothing is hidden.

---

## C8. Real-time safety and parameter changes

**Problem.** Glitches and dropouts come from variable work on the audio thread: memory
allocation, locks, logging, page faults, and denormal numbers.

**Evidence (E4).** With denormal-level signals, the 31-band EQ slowed **28.4×**: 40 % of a
core at 48 kHz and **160 % at 192 kHz**, a guaranteed dropout. With flush-to-zero
(FTZ/DAZ) enabled: 1.4 %. A plain "impulse then silence" test showed no slowdown only because
the signal never reached the denormal range. The forced test is the one that proves the risk.

**Rules (non-negotiable):**
1. The audio thread never allocates, locks, logs, or does I/O. The DSP crate is `no_std`
   *without* `alloc`, so allocation is impossible at compile time.
2. FTZ/DAZ (x86) and FZ (ARM) are set on entry to every audio callback.
3. Parameters arrive through a lock-free single-producer/single-consumer queue. Coefficient
   sets are double-buffered.
4. Slider moves are smoothed per sample, using SVF parameter interpolation, over a fixed time
   (e.g. 20 ms). Preset switches use a fixed equal-power crossfade (e.g. 50 ms).
5. No panics in the audio path: no slice indexing that can fail, enforced by lints.
6. Worst-case cost is measured, not just the average, and the 99.99th percentile is tracked
   in CI.

---

## C9. Presets

**Problem.** Presets must survive layout changes (12 vs 31 bands), versions, and platforms,
and import the world's existing EQ data.

**Key idea: a preset is a curve, not slider positions.** It stores a continuous target
(a list of shelves and bells, or points). The C5 solver renders it onto 12-band, 31-band or
parametric mode, so one preset sounds the same in every mode.

**File format options:** TOML (human-editable, strict); JSON (universal); binary (fast,
opaque). **Recommendation: TOML** with a mandatory `schema_version`, unknown-key rejection,
and range validation on load. A preset that fails validation is never applied.

**Import:** Equalizer APO config / AutoEQ `ParametricEQ.txt`, GraphicEQ lines, EasyEffects
JSON, CSV curves. **Export:** the same, plus a PipeWire filter-chain config and a WAV impulse
response for other players.

Built-in and special presets: see `04_presets_and_simulations.md`.

---

## C10. Device profiles and measurement

**Problem.** A curve that is right for headphones is wrong for laptop speakers.

**Options and recommendation:**
1. **Per-output profiles** that switch automatically when the output device changes. This is
   v1 and fully predictable.
2. **Generic device classes** (laptop speaker, small Bluetooth speaker, earbuds, bookshelf),
   each with a *physical limit model*: low-frequency floor, maximum safe boost, high-frequency
   roll-off.
3. **Measured correction.** Measure the speaker with an exponential sine sweep (Farina's
   method) using a USB measurement microphone with its calibration file, or **SkyEQ on an
   iPhone as the microphone for the laptop** (cross-device measurement). Correct only within
   limits: smoothed response, boost capped (e.g. +6 dB), no attempt to fill acoustic nulls.
4. **Headphones:** import AutoEQ / oratory1990-style corrections, with credit to the source.

The laptop's built-in microphone is *not* a measurement microphone: it has an unknown
response and sits millimetres from the speakers. It may be offered for relative checks only.

---

## C11. Sound-system simulation

**Problem.** Make any speaker sound "as close as possible" to a reference sound system.
Exact identity is physically impossible: a laptop driver cannot move the air a subwoofer does.

**The honest recipe, five layers per simulation preset:**

| Layer | What it does | Works on |
|---|---|---|
| 1. Voicing | target curve of the reference system ÷ device response (C10) | any speaker |
| 2. Bass extension | real EQ down to the device floor, then **virtual bass** (missing-fundamental harmonics) below it | small speakers |
| 3. Dynamics | the reference system's character: cabin compression, club punch | any |
| 4. Space | short room or hall reverb (convolution with a synthetic impulse response) | any |
| 5. Stereo image | crosstalk cancellation (wider stage) on speakers; crossfeed or virtual speakers (HRTF) on headphones | speakers / headphones |

Virtual bass has two known families: time-domain nonlinear harmonic generation and
frequency-domain phase vocoder. Hybrids handle transients and steady tones separately to
avoid smearing. Adding harmonics without degrading quality remains the open challenge
(NTU virtual bass systems work).

**Recommendation:** v1 ships layers 1, 2, 3 and 5-crossfeed. Layers 4 and 5-XTC/HRTF follow
in v2. Every simulation shows a **physical-limit indicator**, for example "below 180 Hz is
rendered psychoacoustically on this speaker".

---

## C12. Loudness compensation

**Problem.** At low volume, human hearing loses bass and extreme treble (equal-loudness
contours), so music sounds thin at night.

**Option:** apply the difference between ISO 226 equal-loudness contours at the reference
level and at the current listening level, tied to the system volume. **Recommendation:** v1,
off by default, a single "Loudness" switch. *The exact ISO 226:2023 data must be sourced from
the standard. To verify licensing of the tables before shipping.*

---

## C13. Verification — trust through measurement

1. **Response harness.** Every filter, solver and preset is checked against its specification
   on a dense frequency grid, in CI. The E1–E2b scripts become these tests.
2. **Golden files.** Fixed input files through fixed presets produce expected output hashes,
   checked on all four platforms (see C17).
3. **Real-time harness.** Worst-case cost per callback, denormal inputs, parameter storms
   (1000 slider changes per second), device hot-plug.
4. **In-app analyzer.** A before/after spectrum and the achieved-response overlay, so the user
   can see the EQ doing what it says.
5. **Loopback self-test** where the OS allows it: play a sweep through SkyEQ, capture it, and
   compare with the expected curve.

---

## C14. Control and UX — easy *and* precise

**Problem.** Precision usually makes tools hard. Three layers solve it:

| Layer | For | Controls |
|---|---|---|
| **Simple** | everyone | preset picker; 4 macro knobs (Bass, Warmth, Clarity, Air) + Space; Loudness switch |
| **Graphic** | enthusiasts | 12 or 31 sliders, 0.1 dB steps, fine-drag (0.01 dB) with a modifier key, typed values, the achieved curve drawn live |
| **Expert** | engineers | parametric bands (type, f, Q, gain), phase mode, oversampling, analyzer, measurement |

Comfort features: unlimited undo/redo; A/B with automatic level matching; blind A/B with a
binomial result; per-device auto-switching; keyboard control; system-tray / menu-bar quick
panel; a "bypass" hotkey that is click-free (crossfaded).

Optional later: **descriptive words to curves**, fully offline: "less muddy" cuts
200–400 Hz, "more air" lifts a 10 kHz shelf. Based on published crowdsourced descriptor maps
(SocialEQ, Cartwright & Pardo, *to re-verify*). The map is a fixed table, so the result is
deterministic.

---

## C15. Platform shells and UI

**Problem.** One engine, four very different hosts.

**Architecture:** `skyeq-core` (Rust, `no_std`, the DSP) → `skyeq-engine` (Rust, solver,
presets, profiles) → **C ABI** → thin per-OS shells. Shells contain no DSP, only glue.

| Platform | Shell | UI options |
|---|---|---|
| Linux | Rust (PipeWire bindings) | Slint / egui / GTK4 |
| Windows | APO COM DLL: thin C++ (COM/WRL) calling the Rust C ABI | Slint / WinUI 3 |
| macOS | HAL plug-in (C interface; Rust or C) + Swift app | SwiftUI |
| iOS | Swift app + Media Device Extension | SwiftUI |

**UI options compared:**

| Option | Pros | Cons |
|---|---|---|
| **SwiftUI on Apple + Slint on Linux/Windows** | native feel on Apple; Slint is Rust-native, small, fast, declarative | two UI codebases |
| Tauri 2 (web UI) everywhere | one UI codebase, iOS support | web runtime; cannot host the iOS extension UI |
| Native per OS (GTK, WinUI, SwiftUI) | best integration | three UI codebases |
| egui everywhere | simplest, pure Rust | immediate-mode look; iOS support weak |

~~Recommendation: SwiftUI (macOS and iOS) + Slint (Linux and Windows).~~

**Superseded by your directive D8 (2026-12-07) and ADR-002 (`06_decision_ui_and_layers.md`):**
one UI in **Qt 6 Quick (QML) with Rust behind it**, in the Manifest file manager's design
language, on all four platforms. The OS-specific audio doors (C1) stay in separate backend
crates, apart from the OS-agnostic core (D9). The UI design is in `07_ui_design.md`; the
prototype and renders are in `design/`.

---

## C16. Language

See `03_decision_language.md`. In short: **Rust** for everything that computes, a C ABI at the
boundary, and the platform's native language only where the OS requires it (Swift, thin C++
for COM).

---

## C17. Determinism — same bits on every OS

**Problem.** "Predictable" should mean the same preset produces the same output samples on
Linux, Windows, macOS and iPhone.

**What breaks it, and the fixes:**
1. Different `sin`/`cos`/`tan`/`pow` implementations per OS → use one **pure-Rust math
   library** (the `libm` crate) for all coefficient design.
2. Fused multiply-add on one CPU but not another → Rust never fuses on its own. Policy: no
   FMA in the audio path for v1.
3. Different operation order through SIMD → vectorize only across channels or bands, never
   reorder the operations inside one filter.
4. Different solver results → fixed iteration counts and fixed candidates, no randomness.

**Proof:** golden-file hashes are identical on x86-64 and ARM64 in CI. Where an OS forces a
resample (iOS: 48 kHz), the guarantee is "identical at the same sample rate", stated openly.
