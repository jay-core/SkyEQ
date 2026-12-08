# SkyEQ — Directives Log

Every rule and decision you have given, in your words where possible, with the date and where
it is applied. New directives are appended. Nothing here is removed without your say-so.

| # | Date | Directive | Applied in |
|---|---|---|---|
| D1 | 2026-12-07 | Build the fastest, highest-quality, most precise equalizer for **Linux, Windows, macOS and iOS**, with **12-band and 31-band** options. | docs/00, docs/01 C6 |
| D2 | 2026-12-07 | **Presets:** save your own, ship built-in ones, and include **special presets that simulate a real sound system** on a laptop speaker or any speaker, as close as possible. | docs/04 |
| D3 | 2026-12-07 | Keep **everything in the SkyEQ folder on the Desktop**. | this folder |
| D4 | 2026-12-07 | Choose a fast, reliable language with maximum control. | docs/03 (Rust, proposed) |
| D5 | 2026-12-07 | **Discipline:** concept formation → parts and subparts **declarations** → **definitions** → code. Generic code to the maximum. Predictable, reliable code. | docs/05 §1 |
| D6 | 2026-12-07 | Show **what SkyEQ can do better than any EQ**; dive deep into each concept and explore the options. | docs/00 §5, docs/01 |
| D7 | 2026-12-07 | **We are targeting reliable, predictable implementation.** This is the first rule for every choice. | docs/01 (ranking), docs/05 |
| D8 | 2026-12-07 | **UI in Rust + Qt**, designed like the Manifest file manager (`manifest-design.zip`), with **larger EQ handles** and a very polished, intuitive UI. | docs/06, docs/07, design/ |
| D9 | 2026-12-07 | **OS-agnostic code first.** OS-specific code only where necessary. Audio control that needs OS dependencies lives **separately from the agnostic core**. | docs/06 §1–2 |
| D10 | 2026-12-07 | **Minimal, but feature-packed.** Discuss features beyond EQ. | docs/08 |
| D11 | 2026-12-07 | Follow **Boom 3D (BoomEQ)** and beat it on every front: more responsive, more sensitive but easy to control, reliable and predictable response, **safe on the audio driver**, **keeps the device healthy**. | docs/08 §2, §4 |
| D12 | 2026-12-07 | Easy editing as **graphic, parametric, spectrum, log**, and more. | docs/07, docs/08 §5, design/ |
| D13 | 2026-12-07 | Look at **Adobe Audition** for features we can offer reliably while controlling the audio output directly. | docs/08 §3 |
| D14 | 2026-12-07 | **Keep a note of all these in the folder itself.** | this file |
| D15 | 2026-12-07 | **Vertical lines and numbers clearly visible**, for accuracy and speed of use. | docs/07 §5a, design/ |
| D16 | 2026-12-07 | Handles are good, but **a little spaced out**. | docs/07 §5, design/ |
| D17 | 2026-12-07 | **Minimal UI.** A *similar* idea to Manifest, not identical. **Most features go inside the hamburger menu**; tabs are fine. | docs/07 §2–4, docs/08 §1, design/ |
| D18 | 2026-12-07 | **Rule: before implementing any feature, show me** the concept you will follow, the reason it is done this way, why it is reliable, and how it surpasses existing EQ features. Implementation starts only after my approval. | docs/05 §1, docs/09 (concept cards) |
| D19 | 2026-12-07 | "**All approved. Start with Phase 1.**" | DIRECTIVES (interpretation below), docs/09 Phase 1 cards |
| D20 | 2026-12-07 | Add a **collapsible taskbar icon**: on macOS and Linux a separate (white) icon in the top bar, as other menu-bar apps have; on Windows an icon in the system tray. | docs/09 card UI-4 (approved) |
| D21 | 2026-12-07 | "**Approve all three**": the Phase 1 declarations, card UI-4 (tray icon) and card P1-4a (equal-gain crossfade before one Protect). Asked: *can I see progress — an app that keeps adding features, or all features at once, then the app?* | docs/09 approval log; card R-1 (proposed) answers the question |
| D22 | 2026-12-07 | "**Start with next implementation please.**" (after installing the PipeWire and libclang dev packages for Listen) | Read as approving card R-1 with Listen, and starting P2; docs/09 |
| D23 | 2026-12-07 | "I hope you are really doing it better, **more sensitive but easy to control, responsive**, etc. **I want it the best.**" | Restates D11 as a standing goal; turned into measured targets (docs/09, P2 targets) |
| D24 | 2026-12-07 | "**Approve P1-4b**": denormal protection by a per-chunk flush in SkyEQ's own arithmetic; `DenormalGuard` (CPU-mode switch, undefined behaviour in Rust) is dropped. Asked: *when will the application build be available to see?* | docs/09 card P1-4b; answer: version 0.2 (card R-1) is next |
| D25 | 2026-12-07 | "**Start 0.2**" | Card R-1 version 0.2: window and graphic panel over `skyeq-app` done (`tools/run.sh`, progress/CHANGELOG.md); Listen waits for an OK to fetch the PipeWire binding crate |
| D26 | 2026-12-07 | "**Yes, fetch it**". Asked: *when shall we be ready to use the application fully?* | `pipewire` 0.10.1 fetched (24 crates, 1.2 MB); Listen built in 0.2 (`skyeq-backend-pipewire`, `skyeq_app::listen`); answer: daily use on Linux from 0.4 (P4, system-wide), full UI 0.5, other systems 0.6+ |
| D27 | 2026-12-07 | "**Start with 0.3 and then 0.4 … accelerate this and also maintain the quality.**" Asked: *can we build without an Apple developer account?* Nothing is published: iOS is for your own iPhone (iOS 27); macOS, Windows and Linux are hosted on GitHub only. | Card R-2 proposed (0.3, one approval per version). Roadmap P6–P8 updated: no notarisation or code-signing needed; the iOS in-app player builds with a free Apple ID; system-wide iOS (I1) needs a paid account and Apple's capability, according to the open sample's README (Apple's docs not yet read) |
| D28 | 2026-12-07 | "**Okay, go ahead with R-2**". Asked: *it shall have achieved the benchmark by 0.4, right?* | Card R-2 approved with the recommended choices (presets named by what they do; `Ramo2020` moved to P9); 0.3 build started. Answer: our own targets are met from 0.3 (accuracy) and 0.4 (system-wide); a measured comparison with EasyEffects goes into the 0.4 card |
| D29 | 2026-12-07 | Two 0.3 targets missed on first measurement; you chose: "**Parallel widths**" and "**Add width 1.6**" | The solver's widths run on their own threads (31 bands: 28–30 ms → about 11 ms); a 4th width (1.6 × spacing) halves the error on smooth curves. One 12-band single-slider spike stays at 0.51 dB at 96 kHz (target 0.5), recorded in the tests and changelog |
| D30 | 2026-12-07 | "**Write the 0.4 card**" (0.3 built and handed over for your listening test) | Card R-3 written and proposed: system-wide on Linux (L1 SkyEQ output, a System-wide switch, following outputs, per-output sound, meters), its exit numbers as tests, three choices (closing the window; per-output sound; how to install EasyEffects for the measured comparison: apt is 24 packages, 50.6 MB). Waiting for your approval |
| D31 | 2026-12-07 | "**Approve R-3**" | Card R-3 approved with the recommended choices: closing the window stops SkyEQ; per-output sound; EasyEffects installed with apt (you run `sudo apt install easyeffects` when the comparison stage arrives). 0.4 build started |
| D32 | 2026-12-07 | "**No comments from now on in any code.** Establish that as a rule"; you chose "**Only // comments**" and "**Leave them**" | Standing rule: code written from now on has no `//` or `/* */` comments. The `///` and `//!` docs that the `missing_docs` lint and the docs check require stay. Comments already in the code (0.1–0.3 and 0.4 so far) are left as they are |
| D33 | 2026-12-07 | CPU missed 2% (4.9% for the chain): you chose "**Option 1, then 2**", then "**Skip quiet peak checks**", then "**Accept ~2.2%**" | The chain was made faster with the same output bit for bit (locked by two fingerprint tests): the second EQ half runs only while fading, channels side by side in every filter, the peak finder's phases side by side on a ring buffer, and no peak check while the window cannot reach the limiter. The chain now costs 1.88% of one core on music-loud audio (2.15% with the limiter busy); with SkyEQ's path about 2.2%. R-3's CPU exit number is accepted at that, recorded as a miss by about 0.2 |
| D34 | 2026-12-07 | "**Keep going until you complete the whole SkyEQ** … run continuously … till tomorrow 7:00 AM at least … be fast and high quality." Concept cards: "**Self-approve, you review**". Scope: "**verify on linux and in parallel, verify for Windows if possible** … Install any dependencies now … then run all on your own without asking." | Overnight: each new card is written in docs/09 as before, takes the recommended choice, is marked "self-approved (D34)" in the approval log, and is built; you review and can reverse any of them. Downloads needed for the work are allowed without asking. Windows code is checked with the Windows target and its tests run under Wine; macOS and iOS get cards and code checked with their targets only where that is possible without Apple's SDK. Still never: audible sound without you, changes to your system outside SkyEQ's test objects, commits or tags you did not ask for |
| D35 | 2026-12-08 | "**Skip the iOS version**, as it requires a developer account to even develop and ship. **Focus only on the dependency-free macOS and Windows development.**" "Create a **public repository on github.com/jay-core** and maintain it there itself. We shall **test Windows and Linux using GitHub Actions**." | P8 (iOS) is set aside. The repository is [github.com/jay-core/SkyEQ](https://github.com/jay-core/SkyEQ); commits and pushes to it are part of the work, tags and releases only when you ask. `.github/workflows/ci.yml` runs Linux's `tools/check.sh` and the Windows tests and C ABI check on every push and pull request. macOS is built and tested on the Mac |
| D36 | 2026-12-08 | "**Windows development too shall happen here** (on the Mac), so proceed carefully." | Windows code is written on the Mac and checked there with the Windows target; its tests run on the Windows runner (D35) |
| D37 | 2026-12-08 | "**No need for Xcode** … simple Qt and Rust toolchain. **Use code only.**" | macOS is built with Apple's command-line tools (clang, the macOS SDK, `codesign`), Qt and Rust only: no Xcode and no Xcode project. docs/10 §3, docs/05 |
| D38 | 2026-12-08 | "**Approve R-10**" | Card R-10 approved with the recommended choices: the solver and the app do their maths through `libm`, so a preset gives the same filters on every system; the window builds on the Mac and on Windows, with "not available on this system yet" where their audio is not written; SkyEQ's own `extern "C"` declarations for CoreAudio in stage 3. Built on the branch `r10/same-results-and-mac-window` |
| D39 | 2026-12-08 | "**jay-core is the only contributor**; no commit names a co-author." | Every commit is authored by jay-core alone, with no `Co-Authored-By` line; GitHub lists jay-core as the only contributor. A local `commit-msg` hook refuses any message with such a line |
| D40 | 2026-12-08 | "Let us now **build icons and tray icons** and then **assess if both branches main and R-10 can be merged safely**. **Do it** and then **complete the app right now**. Use GitHub Actions as needed." Then: "**Maintain it on the Desktop.**" | Card R-11 (the icons) approved with the recommendations; R-10 is merged into `main` once CI passes; the remaining parts follow card by card with the recommended choices. The project lives in `~/Desktop/SkyEQ` |
| D41 | 2026-12-08 | The Linux patch "**tested on Linux and it works**", with: "**overwriting and only 1 restore to original** (not many). Any number of overwrites, but 1 restore"; on saving, "**user is not directed to preset section**"; "**make the UI a bit simpler**"; "**now we shall release it**" (after "release SkyEQ 1.0") | The patch (P9b-2a, P9b-2b) is on `main`. Card R-12 written and taken as approved by this request: overwrite any preset, one kept original per preset, Save opens the Presets section with the name ready, a simpler window. Released as SkyEQ 1.0, with macOS and Windows marked as having no system-wide sound yet |

## Standing interpretations (open to correction)

- D19 "All approved" is read as approving every recommendation that was waiting for you:
  Rust (ADR-001); Qt Quick + Rust (ADR-002); the v1 OS doors **L1** (PipeWire virtual sink),
  **W1** (APO on chosen endpoints), **M2** (HAL virtual output), **I1** (iOS 27 media device
  extension); the **12-band layout A** (log-uniform, 20 Hz–20 kHz); and starting Phase 1.
  Under D18, Phase 1 starts with its concept cards; code follows their approval.

- "Log" in D12 is read as both a **logarithmic frequency axis** (with a linear option) and
  an **activity log** of every change, which doubles as undo history. Say if you meant
  something else.
- "Control the audio output directly" (D13) is read as processing the system's output stream
  at the OS door chosen in docs/01 C1. Kernel drivers are avoided, in line with D11's
  "safe on the audio driver".
- "Dependency-free" (D35) is read as: nothing that needs a paid Apple account, no Xcode
  (D37), and no new third-party crates for the OS doors. CoreAudio and the Windows audio
  APIs are called through SkyEQ's own `extern "C"` declarations, as `skyeq-ffi` declares
  its C ABI, instead of generated bindings that need libclang. Qt and the Rust crates
  already in `Cargo.lock` stay.
