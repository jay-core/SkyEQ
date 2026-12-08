# SkyEQ

A precise, predictable, system-wide 12- and 31-band equalizer for Linux, Windows and macOS,
with saved presets, built-in presets and sound-system simulations. (iOS is set aside: D35.)

Every push and pull request runs the checks on Linux and Windows
([GitHub Actions](.github/workflows/ci.yml)); macOS is checked on the Mac.

**Status (2026-12-07):** Phase 0 research and Phase 1 declarations complete and approved.
P2 core DSP done (filters, crossfade, Protect, live processor). **App version 0.4 runs:**
- `tools/run.sh` opens the real window with the 12/31-band panel, driven by the Rust
  engine.
- **System-wide on Linux:** the System-wide switch sends every app's sound (browsers
  included) through SkyEQ to your default output, follows it when it changes, and keeps a
  sound per output. Closing the window stops SkyEQ and gives the sound back.
- The minimax solver keeps smooth curves within about 0.5 dB (worst 0.51 dB; it was 9 dB in
  0.2).
- **Presets:** eight built-in, yours, plus import and export of Equalizer APO, AutoEQ, CSV
  and SkyEQ files.
- **Measured against `EasyEffects`** on this PC: SkyEQ's curves are 6–30× closer to what
  you set, it never clips (−1 dBTP held where `EasyEffects` reached +30 dBTP), and it does
  not click when a preset changes; `EasyEffects` adds less latency (0 against 2.3 ms) and
  uses about 0.3% less of a core. Every number is in the changelog.

What it does and what is missing: [progress/CHANGELOG.md](progress/CHANGELOG.md).

**First rule:** reliable, predictable implementation. Then precision, then speed.
**Second rule:** OS-agnostic code first; OS-specific audio code lives apart from the core.
Every directive you have given is logged in [DIRECTIVES.md](DIRECTIVES.md).

## Read in this order

| File | What it holds |
|---|---|
| [docs/00_research_report.md](docs/00_research_report.md) | Summary, honest corrections, platform findings, measured results, **what SkyEQ can do better**, hard limits, sources |
| [docs/01_concept_deep_dives.md](docs/01_concept_deep_dives.md) | Every concept (C1–C17): problem, options, evidence, recommendation, decisions for you |
| [docs/02_feature_catalog.md](docs/02_feature_catalog.md) | Everything possible, by tier and platform |
| [docs/03_decision_language.md](docs/03_decision_language.md) | Why Rust (proposed), and how native glue stays thin |
| [docs/04_presets_and_simulations.md](docs/04_presets_and_simulations.md) | Preset format, built-in presets, sound-system simulations, device limit models |
| [docs/05_roadmap_and_discipline.md](docs/05_roadmap_and_discipline.md) | Concept → declaration → definition → code; rules; phases with measured exit criteria |
| [docs/06_decision_ui_and_layers.md](docs/06_decision_ui_and_layers.md) | ADR-002: OS-agnostic layers, Qt Quick + Rust UI, licence notes |
| [docs/07_ui_design.md](docs/07_ui_design.md) | UI concept, grid, screens, parts declarations, handles, keyboard, colour, states |
| [docs/08_features_beyond_eq.md](docs/08_features_beyond_eq.md) | Features beyond EQ: chain-as-menu, Boom 3D comparison, Audition effects, Protect (device health) |
| [docs/09_concept_cards.md](docs/09_concept_cards.md) | **Concept cards**: every feature's concept, reason, reliability and edge over other EQs, approved before it is built (D18) |
| [design/](design/README.md) | The clickable QML prototype and its renders (`design/shots/`) |
| [research/](research/) | Experiments E1–E4 (code) and their results |
| [DIRECTIVES.md](DIRECTIVES.md) | Your directives D1–D34, dated, with where each is applied |

## Folder layout

```
SkyEQ/
├── README.md
├── DIRECTIVES.md              every directive you have given, dated
├── Cargo.toml                 the workspace: 7 crates, shared lints, release profile
├── rust-toolchain.toml        installed stable Rust (checked = 1.100.1) and the 4 targets
├── clippy.toml, rustfmt.toml  lint and format settings
├── crates/
│   ├── skyeq-rt/              real-time primitives (denormal guard, latest-value cell, ring)
│   ├── skyeq-core/            the DSP: units, filters, equalizer, Protect (no_std, no alloc)
│   ├── skyeq-engine/          layouts, solver, presets, device profiles, watchdog
│   ├── skyeq-backend-api/     the AudioBackend trait: the one door to the OS
│   ├── skyeq-backend-pipewire/ Linux: Listen's stream and the system-wide sink (PipeWire)
│   ├── skyeq-app/             commands, activity log, session, view-models (no Qt)
│   ├── skyeq-qt/              the window: Qt Quick over skyeq-app (CXX-Qt)
│   ├── skyeq-ffi/             C ABI for Windows APO and macOS HAL plug-in hosts
│   └── skyeq-cli/             offline tool (library in P1, binary in P3)
├── include/skyeq.h            the C header for in-process hosts
├── tools/check.sh             every check: fmt, clippy, docs, tests, OS-agnostic, 4 targets
├── docs/                      research, concept and design documents (00–09)
├── design/
│   ├── qml/                   clickable design prototype (mock data, not product code)
│   └── shots/                 rendered screenshots
└── research/
    ├── experiments/           reference math (Python) and benchmark (Rust), not product code
    └── results/               saved outputs of every experiment
```

## Check and read the code

```bash
cd ~/Desktop/SkyEQ && tools/check.sh
```

```bash
cd ~/Desktop/SkyEQ && cargo doc --workspace --no-deps --document-private-items --open
```

The second command opens the declarations as browsable documentation (each crate's front
page has a table of its modules).
