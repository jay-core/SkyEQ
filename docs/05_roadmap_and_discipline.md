# SkyEQ — Engineering Discipline and Roadmap

## 1. The discipline (applies to every concept, C1–C17)

Work always moves through four stages, in order. A stage is finished only when its artifact
exists and is approved.

| Stage | Artifact | Content | Gate |
|---|---|---|---|
| **1. Concept** | section in `01_concept_deep_dives.md`, or a **concept card** in `09_concept_cards.md` for each feature | purpose, problem, options, evidence, decision. Every card states **(1) the concept, (2) why it is done this way, (3) why it is reliable, (4) how it surpasses existing EQs** (D18) | your approval, **before any implementation** |
| **2. Declaration** | Rust declarations that compile: types, traits, function signatures, error enums, **no bodies** | parts and subparts, units, invariants written as doc comments | your approval |
| **3. Definition** | specification + tests, written **before** code | pre/post-conditions, numeric tolerances, test vectors (from the research experiments) | tests compile and fail for the right reason |
| **4. Code** | implementation | the smallest code that makes the definitions pass | all tests, lints, worst-case timing pass |

### Generic-code rules

1. **One trait per concept.** Examples: `BandDesign` (C3), `Section` (C4), `GraphicSolver` (C5),
   `AudioBackend` (C1), `PresetCodec` (C9). Every variant implements the same trait and runs
   through the same tests.
2. **Sizes are types.** The band count is a const generic (`Equalizer<const N: usize>`), so
   12 and 31 bands are the *same code*.
3. **Units are types.** `Hertz`, `Decibels`, `SampleRate`, `Seconds` are newtypes, so passing
   dB where Hz is expected does not compile.
4. **No duplication.** Two similar code paths become one generic function.
5. **No hidden state.** Functions take what they need and return what they produce.
   Configuration is immutable once built.
6. **OS-agnostic first (D9).** `skyeq-core`, `skyeq-engine`, `skyeq-app` and the UI contain no
   OS-specific code. Each OS door lives in its own backend crate
   (`skyeq-backend-pipewire`, `-windows`, `-coreaudio`, `-ios`) behind one `AudioBackend`
   trait. CI fails if `cfg(target_os)` or an OS crate appears in an agnostic crate
   (docs/06 §1–2).

### Predictability rules (audio thread)

1. No allocation: `skyeq-core` is `no_std` with no `alloc`, so this is impossible at compile
   time.
2. No locks, I/O, logging or system calls. Lock-free single-producer/single-consumer queue in,
   lock-free metering out.
3. Denormal protection set on every callback entry (E4: 28× slowdown without it).
4. No panics: indexing, unwrap and expect are denied by lints in the core.
5. Fixed work per sample: no data-dependent loops, fixed solver iterations off-thread.
6. Deterministic math (C17): pure-Rust `libm`, no FMA, no reordering inside a filter.
7. Worst-case time measured and enforced in CI, not only the average.

## 2. Roadmap

| Phase | Scope | Exit criteria (measured) | Runs on |
|---|---|---|---|
| **P0 Research** | this folder | done: report, deep dives, catalog, experiments E1–E4 | ✔ |
| **P1 Declarations** | Cargo workspace of 7 crates (`skyeq-rt`, `skyeq-core`, `skyeq-engine`, `skyeq-backend-api`, `skyeq-app`, `skyeq-ffi`, `skyeq-cli`); all traits, types and units declared; `include/skyeq.h` sketch (cards P1-1 … P1-9) | `tools/check.sh` passes on 4 targets (**done 2026-12-07**); you approve the declarations | this Linux PC |
| **P2 Core DSP** | matched bell and shelves, low-noise realization, cascade, smoothing, crossfade, limiter, FTZ; app version 0.2 (card R-1): the Qt window and graphic panel over `skyeq-app`, and Listen | E1/E3 targets as tests; noise ≤ −200 dB; worst-case callback ≤ 5 % of budget at 192 kHz | this Linux PC |
| **P3 Solver + presets** | C5 solver(s) behind one trait, TOML presets, import/export, built-in presets | ≤ 1.0 dB on smooth curves @48k, ≤ 0.5 dB @96k; golden-file hashes stable | this Linux PC |
| **P4 Linux system-wide** | PipeWire virtual sink, device profiles, CLI | 24 h soak with zero xruns; crash falls back to hardware sink | this Linux PC |
| **P5 UI (Linux first)** | Complete the UI (the Qt binding itself arrives in P2, card R-1): Qt Quick + Rust (`skyeq-qt`, CXX-Qt) over `skyeq-app`: the five editors, menu, readout, status bar, analyzer, A/B (cards UI-1 … UI-3); menu-bar / tray icon if card UI-4 is approved | usability checklist; UI never blocks audio | this Linux PC |
| **P6 macOS** | HAL virtual output (M2) + the same Qt Quick app; spike on process taps | soak test; device switching; build from GitHub, signed for local use (not notarised: D27, nothing is published) | **needs a Mac** with Apple's command-line tools, Qt and Rust; no Xcode (D37) |
| **P7 Windows** | APO shell + self-healing installer + UI | soak test on 24H2/25H2; repair after driver update | **needs Windows 11 PC**; a code-signing certificate only removes the "unknown publisher" warning (D27); whether the audio engine loads an unsigned APO is checked first in P7 |
| **P8 iOS 27** (**set aside, D35**) | In-app player (I2) with a free Apple ID on your own iPhone; Media Device Extension (I1, system-wide) only if the account below is ever available | player: 48 kHz path bit-identical to desktop at 48 kHz | **needs a Mac + Xcode**. I1 needs a paid Apple Developer account and Apple granting the media-device capability (D27) |
| **P9 Simulation + measurement** | virtual bass, space, crossfeed/XTC, sweep measurement, phone-as-mic | blind A/B panels; measurement repeatability ±0.5 dB | all |

## 3. What you will need to provide later

1. A Mac for P6, with Apple's command-line tools, Qt and Rust; no Xcode (D37). Apple
   software cannot be built on Linux.
2. For system-wide EQ on iPhone only (I1): a paid Apple Developer account and Apple's
   media-device capability. Not needed for the in-app player on your own iPhone, which a
   free Apple ID can sign (D27).
3. A Windows 11 machine (P7). A code-signing certificate is optional (D27).
4. Optional but valuable: a USB measurement microphone with a calibration file (P9).
