# SkyEQ — Concept Cards

Rule D18: before any feature is implemented, its card is shown and approved. Every card has
the same four parts. A card's status is **Proposed** until you approve it, then **Approved**
(with the date), and only then is it built.

| Part | Question it answers |
|---|---|
| **1. Concept** | What exactly will be built, with numbers |
| **2. Why this way** | The reason for this design over the alternatives |
| **3. Why it is reliable** | What guarantees it behaves the same way every time |
| **4. How it surpasses existing EQs** | What it does that typical EQ apps do not, stated so it can be checked |

Figures below are for the 1440 × 900 window and the minimum window, 1180 × 720.

---

## UI-1 · Readable grid and numbers (D15)

**Status: Approved 2026-12-07**

**1. Concept**
- **Vertical lines:** every band has its own line through the full panel height, at 17 %
  white. Lines at 100 Hz, 1 kHz and 10 kHz are twice as strong (34 %), so you can find your
  place at a glance. Free-axis editors (Parametric, Spectrum) use a 1-2-5 log grid with the
  same weights.
- **Horizontal lines:** every 3 dB (10 %), stronger every 6 dB (22 %), and 0 dB strongest
  (62 %).
- **dB numbers:** on **both sides of the panel, outside it**, one number per line: +12, +9,
  … 0 … −12. The 6 dB steps are brighter and 0 is bold. The unit (dB, or dBFS on the
  Spectrum view) sits above each scale.
- **Frequency numbers:** under every band in **one row** whenever the bands are at least
  38 px wide; otherwise two staggered rows. They use 11 px mono at near-full contrast, with a
  tick under each line. The selected band's number is inverted (light on dark).
- The live **cursor readout** (Hz and dB under the pointer) stays as it is.

**2. Why this way**
- To read a value you follow a line to a number. A line for every band and every 3 dB
  shortens that path to one step.
- Numbers outside the panel can never be hidden under a handle or the curve. Scales on both
  sides halve the eye travel across a wide panel.
- Three line weights (minor, major, zero) let you find your place without counting lines.

**3. Why it is reliable**
- Lines, numbers and handles all come from **one function each**: `xOfF` for frequency and
  `yOf` for dB. A number therefore cannot drift from its line at any window size, range
  (±12 or ±24 dB) or layout.
- Nothing new is stored. Everything is redrawn from the axis whenever the axis changes.
- One rule decides between one row and two rows of frequency numbers (bands ≥ 38 px wide),
  so labels never overlap.

**4. How it surpasses existing EQs**
- Graphic EQ apps commonly show a dB scale at only a few points, or none, and their plugin
  curve editors usually print the numbers inside the plot, where nodes and curves cover
  them.
- SkyEQ labels **every** band line and **every** 3 dB line, keeps all numbers clear of the
  handles, and adds an exact readout under the pointer.
- On top of that it shows the **achieved accuracy**: how far the real response is from what
  you set (±x dB, the panel's top line). Typical EQ apps do not report this.

---

## UI-2 · Spaced handles (D16)

**Status: Approved 2026-12-07**

**1. Concept**
- **Handle width = band width − a fixed gap**, so neighbouring handles are always visibly
  apart:

| Layout | Handle | Minimum gap | At 1440 px | At 1180 px |
|---|---|---|---|---|
| 31 bands | 12–24 × 44 px | 14 px | 24 px handle, **17 px gap** (now 4 px) | 19 px handle, 14 px gap |
| 12 bands | 32–48 × 56 px | 24 px | 48 px handle, **59 px gap** (now 19 px) | 48 px handle, 38 px gap |

- The **hit area stays the whole column**. A handle draws narrower, but the area you can
  grab does not shrink.
- Everything else about the handles stays: the notch, the value tag, fine mode, drawing
  across bands, double-click to reset.
- UI-3 makes the panel wider, which is where the extra room comes from. Band width on
  31 bands goes from 24 px to 41 px.

**2. Why this way**
- Gaps separate neighbours, so you see which band you are about to move. The selected
  band's colour also reads more clearly.
- Making the visual narrower than the target gives both things at once: clear spacing and
  a large, forgiving target.

**3. Why it is reliable**
- One formula, from the band width, with fixed minimums and maximums. At every allowed
  window size the gap is at least 14 px (31 bands) or 24 px (12 bands), and handles never
  touch.
- Which band you grab depends only on which column the pointer is in, never on the handle's
  drawn size. The same gesture therefore always moves the same band.

**4. How it surpasses existing EQs**
- A packed 31-band row of sliders forces a trade-off: small knobs with gaps, or large knobs
  that touch.
- SkyEQ separates the visual handle from the touch target, so it has **both** spaced
  handles **and** a column-wide target. It adds a fine mode (0.01 dB with Shift) and drawing
  across bands, which slider rows usually lack.

---

## UI-3 · Minimal layout: features in the menu (D17)

**Status: Approved 2026-12-07**

**1. Concept** — the main window keeps only what is used every minute:

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ ☰ SKYEQ   Equalizer  Simulate  Measure  Library       Laptop Speakers ↓  [Bypass] [A|B] │  header
│ Club Sound System ●unsaved     Simple · Graphic 12 · Graphic 31 · Parametric · Spectrum  [Save] │  title row
│ dB ┌───────────────────────────────────────────────────────────────────┐ dB │
│+12 │ All · Low · Body · Presence · Air          achieved ±1.50 dB · log │ +12│
│ +9 │                                                                   │  +9│
│ .. │                 the instrument (handles, curve, grid)             │  ..│
│−12 │                                                                   │ −12│
│    └───────────────────────────────────────────────────────────────────┘    │
│      20   25   31.5   40   50   63   80   100  …                 16K  20K      │  band axis
│ 22/31 ■ Presence   2.51 kHz   +1.7 dB   solved +1.17 · error 0.02 · Q 4.32   [−1][−0.1][+0.1][+1] Reset │  readout line
│ 31 bands · accuracy ±1.50 dB · preamp −8.9 dB      hints      ● Protect OK · 48 kHz │  status bar
└──────────────────────────────────────────────────────────────────────────────┘
```

- **Removed from the main window:** the left rail (outputs, presets), the right inspector
  card, the chain strip and the breadcrumb bar.
- **The inspector becomes one readout line under the panel**, which changes with the
  editor. It shows the band on Graphic, the filter on Parametric, the loudness meters on
  Spectrum, and what the macros wrote on Simple.
- **Region chips** move into the panel's top line, next to what they affect.
- **The hamburger menu** is a drawer that slides in from the left over the window. Escape
  or a click outside closes it. It holds:
  1. Output: device list with live levels.
  2. Presets: recent and favourites, plus a link to the Library.
  3. Sound chain: Preamp, EQ, Bass, Dynamics, Space, Stereo, Protect, each with an on/off
     square, its current value, and a link that opens it.
  4. Device health: details of the speaker-floor guard, limiter, maximum boost and
     long-term level.
  5. Theme.
  6. Measure and correct.
  7. Import and export.
  8. Keyboard shortcuts.
  9. Settings.
  10. About.
- **Tabs stay** in the header: Equalizer, Simulate, Measure, Library. So do the editor
  tabs in the title row.
- **Always visible, never only in the menu:**
  - Bypass and A/B.
  - The current output.
  - **Protect status** and the achieved accuracy, in the status bar.
- **Focus mode (F)** hides the title row and the readout line, leaving the instrument.
- **Design language:** Manifest's ideas carry over (Swiss grid, hairlines, one accent, black
  instrument panel), but SkyEQ looks like itself:
  - no corner brackets on the panel;
  - fewer capital labels;
  - a smaller title (32 px instead of 52 px).

**2. Why this way**
- The EQ is used constantly; outputs, presets, modules and settings are used now and then.
  Taking the permanent side panels away gives the bands **~530 px more width**: the panel
  grows from 756 to 1288 px. That width is what makes UI-1 (one row of numbers) and UI-2
  (spaced handles) possible.
- A single menu holds every other feature. New features add a line to the menu, not a
  panel to the window, so the window stays minimal as SkyEQ grows.
- Controls sit next to what they change: region chips on the panel, the band's steppers
  directly under the band axis.

**3. Why it is reliable**
- **Safety is never hidden.**
  - Protect is always on and cannot be switched off from the menu. Its state is always in
    the status bar.
  - Bypass and A/B are always one click (or B / X) away.
  - Opening or closing the menu never changes the sound. The menu only navigates.
- **One structure on every platform.** A drawer behind a menu button is the same pattern on
  Linux, Windows, macOS and iPhone, so the shared UI code stays OS-agnostic (D9).
- **Fixed geometry.** Every main-window region has a fixed height (header 56, title 56,
  axis 36–58, readout 72, status 40). The panel takes the rest. Nothing can overflow or push
  the panel at any window size from the minimum up.

**4. How it surpasses existing EQs**
- EQ apps tend to choose between showing every module at once, which crowds the curve, and
  hiding things behind several screens, which loses the safety state.
- SkyEQ gives the instrument almost the whole window. The things that keep sound and device
  safe stay in view: output, bypass, A/B, Protect and accuracy. Every other feature is one
  click away in one menu, in the same place on every platform.

---

## UI-4 · Menu-bar and tray icon (D20)

**Status: Approved 2026-12-07. Built in 0.5 (Linux), with these changes, self-approved
under D34 on 2026-12-08:**
- **Qt's tray type.** The icon is Qt Labs Platform's `SystemTrayIcon` (QML), not
  `QSystemTrayIcon`. Both sit on the same Qt platform tray: StatusNotifierItem over D-Bus
  on Linux, and the native ones on Windows and macOS. `QSystemTrayIcon` also needs
  QtWidgets and a `QApplication`, which the Rust binding does not offer without C++ code
  of our own. The "labs" risk is API change, and Qt is pinned (6.11.3), so it cannot
  change under us. Checked on this PC (Ubuntu, GNOME on Wayland): tray available,
  notifications supported, and hiding the window does not quit.
- **`TrayWatch`** (new) follows the meter reports. Bypassed shows only once the bypassed
  sound's generation is heard. The fault dot stays 60 s after the last pass-through,
  and while the output is lost.
- **`Resolve`** returns a `Route` (command, app action, or nothing) instead of
  `Result<Command, AppAction>`, so ‹ › with no preset is "nothing", not an error.
- **Output row** is read-only for now: SkyEQ follows the default output (R-3), and the
  route to `SetOutput` waits for an output picker.
- **Panel placement:** under or over the icon when the tray says where it is. GNOME's
  tray does not, and Wayland lets the desktop place windows, so there it opens where the
  desktop puts it, top right if allowed.
- **Start at login** on Linux writes `~/.config/autostart/skyeq.desktop` (XDG Autostart)
  when turned on, and removes it when turned off. It starts `skyeq --tray`.

**1. Concept** — SkyEQ gets a small monochrome icon outside its window, and a compact
panel that opens from it, so it can be controlled with the window closed.

- **Where the icon lives:**

  | OS | Place | How it looks |
  |---|---|---|
  | macOS | menu bar, top right | template icon: Apple tints it white or black to match the bar |
  | Linux | top bar or panel tray (StatusNotifierItem: KDE, Ubuntu, Xfce, Cinnamon …) | white or symbolic icon |
  | Windows | notification area (system tray) | white on a dark taskbar, black on a light one |
  | iOS | no tray exists; the counterpart is a Control Center control, its own card in P8 | — |

  On Windows 11 a new tray icon starts in the overflow (the **^** button). Windows does not
  let an app pin itself, so the first-run notice shows how to drag the icon out to keep it
  visible.
- **Icon states (three, monochrome, no animation):**
  - **On:** the SkyEQ glyph, filled.
  - **Bypassed:** the same glyph, outline only.
  - **Fault:** the glyph with a small dot. A block was passed through unprocessed, or the
    output was lost.
  - The icon is redrawn only when its state changes, never per frame.
- **Click → compact panel** (320 × ~260 px). It opens under the icon in the menu bar,
  above it on the taskbar, or at the pointer where the tray does not say where the icon is.
  Escape or a click outside closes it. In the same minimal style as the window (D17), it
  holds:
  - SkyEQ on/off (bypass);
  - the preset as ‹ name ›;
  - the output device;
  - one line of Protect status;
  - **Open SkyEQ** and **Quit**.
- **Right-click** (Windows, Linux) → a short native menu with the same items. On macOS the
  panel is the menu, as the menu-bar convention expects.
- **Tooltip:** "SkyEQ · Club · On · Protect idle".
- **Closing the window keeps SkyEQ running** in the menu bar or tray. The first time, a
  one-line notice says so. **Quit** (in the panel and in the main menu) stops it.
- **Settings** (menu → Settings, already listed there): "Show icon in menu bar / tray"
  (on), "Closing the window keeps SkyEQ running" (on), "Start at login, in the tray" (off).
- **Built from:**
  - `skyeq-app`: a `TrayModel` view-model (icon state, tooltip, panel rows). Panel actions
    are the existing **commands** (Bypass, ApplyPreset, SetOutput), plus two app actions
    (Open window, Quit) that never change the sound.
  - `skyeq-qt` (P5): Qt's `QSystemTrayIcon` shows the icon on all three desktops, and a
    small frameless Qt Quick window is the panel.
  - **No OS code in SkyEQ's crates.** Qt carries the per-OS work.

**2. Why this way**
- A system-wide EQ runs all day, but you adjust it only now and then. The icon is where
  you check it and flip it, without a full window open.
- `QSystemTrayIcon` has been part of Qt since Qt 4, and is mature on all three desktops.
  It uses StatusNotifierItem on Linux, with an XEmbed fallback on X11. The alternatives are
  writing three native icons ourselves, which breaks D9, or Qt's `Qt.labs.platform`
  tray, which is a "labs" (experimental) API. Neither is as reliable.
- Panel actions reuse the existing commands, so the tray adds no second way to change the
  sound.

**3. Why it is reliable**
- **Never running invisibly.** Some Linux desktops have no tray (GNOME without the
  AppIndicator extension). There Qt reports that no tray is available. The close button then
  minimises SkyEQ to the taskbar instead of hiding it, so a running SkyEQ always has
  something on screen to reach it by.
- **The icon shows what is really playing, not what the UI intends.** The icon state comes
  from the audio thread's meter report: bypass, the generation in sync, and faults. If audio
  is being passed through, the icon says so even when the window is closed. A fault also
  raises one notification, at most once a minute.
- **Every tray action is logged and undoable** (P1-9). A preset switched by mistake from
  the tray is one Ctrl+Z, or one click in the activity log.
- **Quit always leaves sound playing, unprocessed**, on every OS. On Linux the virtual sink
  goes away and sound goes straight to the device (P1-8). Each OS door's phase card states
  its own mechanism, and its tests check it.
- **No idle cost.** No animation. The panel's meters update only while the panel is open.

**4. How it surpasses existing EQs**
- Tray icons of EQ apps are commonly a launcher with a menu. Some EQs have one only on one
  OS, and some run in the background with no icon at all.
- SkyEQ's icon behaves the same on macOS, Linux and Windows. Its state comes from the
  audio thread, so it can show a fault or a bypass the window never saw. Every action taken
  from it can be undone. SkyEQ is never left running with nothing on screen.

---

# Phase 1 — Declarations (cards P1-1 … P1-9)

**What Phase 1 produces** (discipline stage 2, docs/05 §1). Rust code that compiles and
contains only declarations:
- types and error enums;
- traits with full signatures, whose doc comments state units, ranges, invariants and
  real-time rules;
- the names of constants.

There are **no function bodies**: behaviour is declared as trait methods and filled in at
stages 3–4 (P2 onwards).

**Exit check.** `cargo check`, `clippy` (lints below) and `cargo doc` pass for Linux,
Windows, macOS and iOS. The OS-agnostic check passes, and you approve the declarations
(read in the generated docs).

**Result:** all checks passed on the four targets and you approved the declarations on
2026-12-07. Phase 1 is complete.

---

## P1-1 · Workspace, layers and lints

**Status: Approved 2026-12-07**

**1. Concept** — one Cargo workspace at the top of the SkyEQ folder:

| Crate | Kind | Holds | May depend on |
|---|---|---|---|
| `skyeq-core` | `no_std`, **no alloc**, `forbid(unsafe_code)` | DSP: units, filters, cascade, smoothing, crossfade, Protect | `skyeq-rt` |
| `skyeq-rt` | `no_std`, the **only** crate with `unsafe` in the audio path, kept small | real-time primitives: denormal guard (FTZ/DAZ), latest-value cell, SPSC ring | — |
| `skyeq-engine` | `std`, `forbid(unsafe_code)` | layouts, solver, presets, device profiles, simulations | core |
| `skyeq-backend-api` | `std`, `forbid(unsafe_code)` | the `AudioBackend` trait and its device and event types | core |
| `skyeq-app` | `std`, `forbid(unsafe_code)`, **no Qt yet** | commands, session, undo and activity log, view-models | engine, backend-api |
| `skyeq-ffi` | C ABI, `unsafe` only at the boundary | entry points for hosts inside the OS audio process (Windows APO, macOS HAL plug-in); `include/skyeq.h` sketch | core, engine |
| `skyeq-cli` | `std` | offline tool: print a preset's response and accuracy, run a file through the chain | engine |

- **OS backends** (PipeWire, Windows, Core Audio, iOS) are **not created in P1**. Each
  arrives in its own phase (P4, P7, P6, P8) and implements `AudioBackend`.
- **Qt binding** (`skyeq-qt`, CXX-Qt) arrives in P5, so `skyeq-app` stays testable without a
  UI.
- **Lints, set once for the workspace:**
  - forbid unsafe (except in `skyeq-rt` and `skyeq-ffi`);
  - deny `clippy::pedantic`, `indexing_slicing`, `panic`, `unwrap_used`, `expect_used` and
    `missing_docs`;
  - `float_cmp` warns.
- **Pinned toolchain:** `rust-toolchain.toml` = 1.100.1, the version on this PC.
  - *Change 2026-12-07 (cleanup):* the project now uses the installed "stable" (which is
    1.100.1) instead of a second, identical 1.9 GB copy; `tools/check.sh` stops with a clear
    message if stable is ever not 1.100.1, so the pin still holds.
- **No external dependencies in P1.** `libm` arrives in P2; the TOML library in P3, chosen
  then.
- **`tools/check.sh` runs every check:**
  - fmt, clippy, doc and test;
  - the OS-agnostic check (fails on any `cfg(target_os …)` in an agnostic crate);
  - `cargo check` for `x86_64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`,
    `aarch64-apple-darwin` and `aarch64-apple-ios`.
  - The iOS target is not installed yet. It needs `rustup target add aarch64-apple-ios`, a
    download from the official Rust servers, which needs your OK.
- **Docs to update on approval:** the roadmap in docs/05 still lists the old crate set and a
  SwiftUI UI.

**2. Why this way**
- The layers are ADR-002's.
- The real-time primitives need a few lines of `unsafe` (CPU flags, lock-free cells).
  Putting them in one tiny crate keeps `skyeq-core` provably safe.
- A separate app layer means every behaviour can be tested with no window.
- The CLI gives every later phase a deterministic, scriptable harness.

**3. Why it is reliable**
- **The compiler enforces the rules, not reviewers:**
  - Cargo enforces the dependency direction, and cycles are impossible.
  - `no_std` without `alloc` makes allocation in the DSP impossible.
  - The lints make panics and unchecked indexing build errors.
- **Proven OS independence:** the OS-agnostic claim is shown by building for four targets on
  every check.
- **Repeatable builds:** a pinned toolchain and zero dependencies mean the same build today
  and in a year.
- **Small, checkable `unsafe`:** it is confined to two small crates, and `skyeq-rt` is also
  run under **Miri**, Rust's undefined-behaviour checker.
  - *Correction 2026-12-07:* Miri was **not** installed. It runs only on the nightly toolchain
    (about 1.7 GB with Miri). A nightly copy downloaded by mistake was removed. Miri tests
    wait for your OK to install it.

**4. How it surpasses existing EQs**
- System-wide EQs usually tie their DSP to one OS's driver or plug-in model, or to their UI.
- SkyEQ's DSP is one `no_std` crate that compiles unchanged for all four targets. Its
  `unsafe` code can be counted in two small files. Both claims can be checked by anyone with
  one script.

---

## P1-2 · Units and numbers

**Status: Approved 2026-12-07**

**1. Concept**
- **Unit types** in `skyeq-core::units`: `Hertz`, `Decibels`, `LinearGain`, `Q`, `Seconds`,
  `Samples` and `SampleRate`. All are `f64`, except `Samples`, a frame count.
- **One generic trait gives a single way in:** `Unit::try_new(raw) -> Result<Self,
  UnitError>`. It rejects NaN, infinities and out-of-range values, and names the field and
  the limits.
- **Ranges:**
  - gain −60…+30 dB (the UI uses ±12/±24);
  - Q 0.1…40;
  - frequency 1 Hz up to just below Nyquist;
  - sample rate 44.1…384 kHz, as a closed list.
- **Explicit conversions only:** `Decibels → LinearGain`, `Hertz + SampleRate →`
  normalized frequency. Nothing converts implicitly.

**2. Why this way**
- Mixing dB with linear gain, or Hz with radians, is the commonest EQ math bug. Distinct
  types make it a compile error.
- Validating once, at the boundary, means the DSP never checks again and never has to
  decide what to do with a bad value.

**3. Why it is reliable**
- After construction an invalid value cannot exist: every function receives values that are
  already valid.
- Checks run in the engine, off the audio thread.
- The types compile away to plain `f64`, so they cost nothing at run time.

**4. How it surpasses existing EQs**
- EQ engines typically pass raw floats, so a corrupt preset or an out-of-range value can
  reach the filters as NaN or an extreme Q.
- In SkyEQ such a value is refused at load time, with a message naming the field and the
  allowed range.

---

## P1-3 · Filter design and realization (core)

**Status: Approved 2026-12-07**

**1. Concept**
- **`FilterKind`:** Bell, LowShelf, HighShelf, HighPass, LowPass, Notch.
- **`BandDesign`:** kind, frequency, gain, Q and sample rate → `Coeffs`.
  - Implementations: **`Matched`** (Vicanek's matched design, the default) and **`Bilinear`**
    (RBJ, kept only as a test reference).
- **`Section`:** `set(&Coeffs)`, `tick(f64) -> f64`, `reset()`.
  - Implementations: **`Svf`** (Simper trapezoidal state-variable filter, the default) and
    **`Tdf2`** (test reference).
- **`Cascade<S: Section, const N: usize>`** and **`Equalizer<const N: usize, const C:
  usize>`**:
  - 12 and 31 bands are `Equalizer<12, 2>` and `Equalizer<31, 2>`, the **same code**;
  - sizes are fixed at compile time.

**2. Why this way**
- **Matched design.** Measured in E1 at 48 kHz, +12 dB bells: the usual bilinear design
  misses its gain by **4.74 dB at 16 kHz** and **7.04 dB at 20 kHz**. The matched design
  misses by 0.47 and 0.97 dB, in closed form, with no extra cost.
- **SVF in float64.** Measured in E3: the lowest error of every structure tested, **−287 dB**
  against −225 dB for TDF2 and −46 dB for a float32 Direct Form I. It also stays stable when
  its settings move.
- **Const generics.** One code path for both layouts, and no heap.

**3. Why it is reliable**
- The design is closed form: no iteration, and the same inputs give the same coefficients
  (pure-Rust `libm` from P2).
- Cost per sample is fixed at bands × channels.
- Array sizes are compile-time constants, so the DSP cannot allocate.
- The two reference implementations stay in the test suite and cross-check the defaults.

**4. How it surpasses existing EQs**
- Common bilinear EQs lose gain and narrow their top-octave bands near 20 kHz at 44.1 and
  48 kHz, as E1 measures.
- SkyEQ's top bands land within ~1 dB at 20 kHz and ≤ 0.5 dB up to 16 kHz.
- Every state and coefficient is 64-bit; 32-bit paths are common elsewhere.

---

## P1-4 · Real-time contract (core + rt)

**Status: Approved 2026-12-07**

**1. Concept**
- **`Processor` trait:** `process(&mut self, block: &mut Block<'_>)`. Its contract: **no
  allocation, no lock, no system call, no panic, cost fixed per frame**.
- **Parameters** arrive as one immutable **`ParamSnapshot`** through a **`LatestCell`**
  (`skyeq-rt`). It is a triple buffer: it never blocks, never allocates, and always holds
  the newest setting.
- **Meters** go back the same way.
- **Smoothing:**
  - each change glides per sample over a fixed **20 ms** (`Smoother`);
  - a preset change is a fixed **50 ms** equal-power crossfade between two chains
    (`Crossfade`).
- **`DenormalGuard`** sets flush-to-zero (FTZ/DAZ on x86, FZ on ARM) on every callback
  entry.
- **`Sanitizer`:** if a NaN, infinity or denormal ever appears at the output, the block
  passes through unprocessed and a fault flag is raised.
  - The **watchdog** (engine side) reports the fault in the activity log.

**2. Why this way**
- Dropouts come from variable work on the audio thread. C8's rules remove every source of
  it.
- "Latest value wins" matches what the audio thread needs: the current setting, not a
  backlog.

**3. Why it is reliable**
- Allocation and panics are compile-time impossible in `skyeq-core` (P1-1).
- The cell has a fixed size and never waits, so the audio thread can never be blocked by
  the UI.
- `skyeq-rt` is tested under Miri.
- A fault leads to pass-through, never noise.

**4. How it surpasses existing EQs**
- Measured in E4, 31 bands on denormal-level input:
  - without the guard: **28.4× slower**, 40 % of a core at 48 kHz and **160 % at 192 kHz**,
    a certain dropout;
  - with it: **1.4 %**.
- Every kind of change is click-free by construction.
- A numerical fault never reaches the speaker.

---

## P1-5 · Protect, always on (core)

**Status: Approved 2026-12-07**

**1. Concept** — a fixed output stage, **`Protect`**, that every `Chain` ends with. The
`Chain` type has **no constructor without it**. In order:

1. **Subsonic / DC blocker:** a fixed high-pass near 15 Hz.
2. **Floor guard:** a high-pass at the device's speaker floor; off when the floor is 0.
3. **Boost ceiling:** total boost is held at or below the device's maximum (e.g. +6 dB on
   laptop speakers).
4. **True-peak limiter:** −1 dBTP ceiling, 4× oversampled peak detection, fixed look-ahead.
5. **Long-term guard:** a slow RMS limiter working over seconds to minutes.
6. **Sanitizer.**

`latency()` returns a constant. Protect's settings come only from the `DeviceProfile` and
are bounded.

**2. Why this way**
- D11 says "safe on the audio driver, keeps the device healthy", and docs/08 §4 lists these
  guards.
- Making Protect part of the chain's type means no setting, preset or bug can leave it out.

**3. Why it is reliable**
- It is a type-level guarantee, not a setting.
- Latency is fixed, so timing never shifts.
- The ceiling is a hard limit. It runs after everything else, so nothing before it can push
  past it.
- Each guard gets a test that drives it past its limit: the output must stay within.

**4. How it surpasses existing EQs**
- System EQs usually leave clipping to the OS or the DAC, and volume boosters raise gain.
- SkyEQ's output **never exceeds −1 dBTP**, and the boost **never exceeds the device's
  limit**.
- Both are testable claims, shown live in the status bar.

---

## P1-6 · Layouts and graphic solver (engine)

**Status: Approved 2026-12-07**

**1. Concept**
- **`Layout`:**
  - **31** = exact ISO third-octave centers, 1000·10^(n/10) Hz;
  - **12** = log-uniform 20·1000^((k+0.5)/12) Hz (option A, approved);
  - display labels are kept apart from the exact centers.
- **`Target`:** the curve you want, in dB at any frequency (slider points, interpolated on
  log-frequency).
- **`GraphicSolver`:** `solve(&Target, &Layout, SampleRate) -> Solution`.
  - `Solution` = gains, widths, the achieved response on a fixed grid, **the maximum error
    in dB**, and the iteration count.
- **Implementations in P3**, all behind the trait and chosen by measurement:
  - `MinimaxAdaptive` (ours, E2b);
  - `Ramo2020` (the published 0.81 dB design);
  - `Naive` (reference).
- **Fixed iteration counts, fixed candidate widths, no randomness.** It runs off the audio
  thread.

**2. Why this way**
- Neighbouring bands overlap, so "slider = band gain" misses the curve.
- Solving for the gains, then **showing the achieved accuracy**, makes what you set what you
  get, and proves it.

**3. Why it is reliable**
- Deterministic and time-bounded.
- One harness runs every solver on the same fixed cases from E2, so the choice is made by
  measured worst-case error.
- Golden-file hashes catch any change in results.

**4. How it surpasses existing EQs**
- Measured in E2/E2b, 31 bands at 48 kHz:

| Case | Naive (typical) | SkyEQ |
|---|---|---|
| All bands +12 dB | **8.95 dB** off | **0.50 dB** |
| Random ±12 dB | 3.7–5.7 dB | **0.66–1.55 dB** |

- SkyEQ also displays its accuracy; typical EQs do not.

---

## P1-7 · Presets, device profiles and simulations (engine)

**Status: Approved 2026-12-07**

**1. Concept**
- **`Preset`:** `schema_version`, name, kind (Standard / Simulation / Yours), a **`Curve`**
  (parametric elements [type, Hz, dB, Q] or points [Hz, dB]), optional **`SimLayers`**
  (voicing, bass extension, dynamics, space, stereo), and meta.
  - It **never stores slider positions**.
- **`DeviceProfile`:** floor Hz, max boost dB, long-term limit, and an optional measured
  correction curve.
- **`PresetCodec`** trait, one per format: SkyEQ TOML; Equalizer APO; AutoEQ (parametric
  and graphic); CSV. WAV impulse responses come later.
- **Parsing is strict:**
  - `schema_version` is required and unknown keys are rejected;
  - every number passes through the unit types (P1-2);
  - each schema change ships with an explicit migration.

**2. Why this way**
- A preset is a sound, not a slider layout. Stored as a curve, the same preset renders on
  12 bands, 31 bands or Parametric, on every platform.
- Importing APO and AutoEQ brings in widely used headphone-correction data.

**3. Why it is reliable**
- Strict parsing means a bad file fails loudly at load, never quietly at play time.
- Round-trip tests (read → write → read gives an equal result) run for every codec.
- Versioned schema with tested migrations.

**4. How it surpasses existing EQs**
- Slider-position presets break or need re-tuning when the band count changes.
- SkyEQ presets move between layouts, are validated field by field, and read the formats
  people already have.

---

## P1-8 · Backend boundary and C ABI

**Status: Approved 2026-12-07**

**1. Concept**
- **`AudioBackend`** (in `skyeq-backend-api`): list devices, open a stream with a
  `Processor`, close it, and a stream of **`DeviceEvent`s** (added, removed, default
  changed, format changed, overrun). Backends move samples and events only.
- **Two host shapes**, one core:
  - **Stream host:** SkyEQ's own process runs the loop (Linux PipeWire sink, iOS app). It
    uses `AudioBackend`.
  - **In-process host:** the OS audio process loads SkyEQ (Windows APO, macOS HAL
    plug-in). It calls **`skyeq-ffi`**:
    - `skyeq_abi_version`;
    - `skyeq_create`;
    - `skyeq_set_params`;
    - `skyeq_process`;
    - `skyeq_destroy`.

    These are plain C functions that return error codes and never unwind.
- `include/skyeq.h` is sketched in P1 and generated from the Rust declarations later.

**2. Why this way**
- ADR-002: one trait is the only door to the OS.
- The two shapes are what the four approved OS entry points actually need: L1 and I1 are
  stream hosts, W1 and M2 are in-process hosts.

**3. Why it is reliable**
- Every host calls the **same core**, so the same settings give the same samples on every
  OS (C17).
- On Linux, a crash removes only the SkyEQ sink and the sound falls back to the hardware.
- The C ABI is versioned, null-checked and panic-free at the boundary.

**4. How it surpasses existing EQs**
- System-wide EQs are typically one codebase per OS, or one OS only.
- SkyEQ runs one DSP core, bit for bit, behind four thin entry points, and isolates failure
  where the OS allows.

---

## P1-9 · App layer: commands, undo and the activity log

**Status: Approved 2026-12-07**

**1. Concept** — in `skyeq-app`:
- **Commands:** every user action is a **`Command`**, for example SetGain, Draw, Nudge,
  ApplyPreset, SetLayout, ToggleModule, SetOutput, Bypass and AB.
- **`Session`** applies a command and produces the new state. The engine then solves, and
  the core receives one `ParamSnapshot`.
- **Activity log:** each entry holds the time, the command, and the before and after
  values. That log **is** the undo/redo history: click a line to return to it (D12 "log").
- **View-models** mirror the parts declared in docs/07, for example:
  - the EQ panel;
  - the band axis;
  - the readout line;
  - the menu;
  - the status bar.
  - They are plain Rust; the CXX-Qt binding comes in P5.

**2. Why this way**
- One path for every change means one place to validate, log and undo.
- The UI stays a thin view, so all behaviour can be tested without Qt.

**3. Why it is reliable**
- State changes only through commands, so the same sequence of commands always gives the
  same state and the same sound. This is tested by replaying recorded sequences.
- Undo is exact, because each entry stores the "before" values.

**4. How it surpasses existing EQs**
- EQ apps commonly offer a reset button or a single undo.
- SkyEQ keeps a timestamped history of every change. Any earlier state is one click away,
  and any session can be replayed exactly.

---

## P1-4a · Crossfade law and placement (correction to P1-4, found while declaring)

**Status: Approved 2026-12-07.** `FADE_LAW` is now `EqualGain`; E5 in P2 confirms it by
measurement.

**1. Concept**
- **Law:** the 50 ms crossfade between the old and new setting uses **equal-gain** (old =
  1 − t, new = t) instead of equal-power (old = cos, new = sin).
- **Placement:** the fade happens **inside** the chain, between two EQ halves, **before** a
  single Protect: `EQ A / EQ B → fade → Protect`. Card P1-4 described it as a fade between
  two whole chains.
- `FadeLaw` stays an enum, so experiment **E5** in P2 can measure both laws on real preset
  changes before the choice is fixed.

**2. Why this way**
- Equal-power is right for two *unrelated* signals. Here both halves carry the *same* music
  through two EQ settings, so they are correlated. Wherever the two curves agree (most of
  the spectrum on a typical preset change), equal-power adds up to cos 45° + sin 45° =
  **1.41× (+3 dB) half-way** through the fade: an audible swell on every switch.
- Equal-gain sums to exactly 1 for identical signals. Where the curves differ, it moves
  smoothly from one to the other.
- One Protect after the fade, instead of one per chain:
  - The −1 dBTP ceiling then holds *during* the fade too. Mixing two separately limited
    signals with equal-power could exceed it.
  - Only one look-ahead limiter runs, not two, so the cost stays fixed.

**3. Why it is reliable**
- With identical halves (for example, bypassing a flat preset) the output level does not
  move at all, to within rounding.
- The ceiling is enforced once, last, whatever the fade does.
- E5 makes the choice by a measured worst-case level deviation, not by opinion.

**4. How it surpasses existing EQs**
- Switching presets in EQ apps usually either jumps (a click) or fades with a level bump.
- SkyEQ's switch has **no click and no bump**, and E5 is there to prove it.

---

## R-1 · One living app, growing each phase (D21)

**Status: Approved 2026-12-07** (D22: "start with next implementation", after installing the Listen packages)

**1. Concept** — from P2 on there is always **one runnable SkyEQ app**, built from the product
code. Each phase adds working features to it, so you see and hear progress as it happens
instead of all at once at the end.

- **The real app:**
  - Qt Quick UI + Rust through CXX-Qt (`skyeq-qt`), over `skyeq-app`, Linux first.
  - It is the app that ships. The QML prototype stays only as the design reference.
- **Only what works is shown:**
  - No mock data. A number on screen was computed by the product code.
  - A feature not built yet does not appear.
  - Menu → More → **Progress** lists what each version added and what comes next.
- **Every version is handed over the same way:**
  - `tools/run.sh` builds and opens it.
  - `progress/` gets a changelog entry and fresh screenshots.
  - The folder becomes a local **git** repository (nothing is pushed anywhere). Each
    version is a tagged commit, so any earlier one can be rebuilt and compared.

| Version | Phase | What you can do in it |
|---|---|---|
| **0.2** | P2 | The real window and panel. Moving a handle moves the curve computed by `skyeq-core`, with real per-band numbers. **Listen:** play a test track or your own WAV through the real chain and Protect, with bypass and A/B to hear click-free switching. Sound comes only from SkyEQ's own window, not system-wide. |
| **0.3** | P3 | The real solver and its accuracy figure; built-in presets; import from Equalizer APO and AutoEQ; save your own. |
| **0.4** | P4 | **System-wide on Linux:** SkyEQ appears as an output and every app plays through it. Live meters and Protect status; device profiles. |
| **0.5** | P5 | Complete UI: all five editors, themes, keyboard, the activity log and undo, the tray icon (UI-4). |
| 0.6+ | P6–P9 | The same app on macOS, Windows and iOS; simulations and measurement. |

- **Roadmap change this needs:**
  - The Qt binding moves from P5 to P2. P5 becomes "complete the UI".
  - Linux playback starts in P2, as a plain PipeWire playback stream. In P4 the same backend
    becomes the system-wide sink, so nothing is thrown away.

**2. Why this way**
- You judge real behaviour (the sound, the feel of the handles, the accuracy numbers) as
  soon as it exists. A wrong turn is found in days, not after P5.
- The thin-UI rule (P1-9) is tested from the first day: the Qt layer sits over `skyeq-app`
  from 0.2 and never computes sound itself.

**3. Why it is reliable**
- **Checked before you get it.** Every version passes `tools/check.sh` and the UI build.
- **Exact rebuilds.** Dependency versions are pinned in `Cargo.lock`, which is committed, so
  a tagged version rebuilds the same way later.
- **No reach into system audio before P4.** Until then the app only plays its own preview
  stream. System-wide routing arrives in P4, with its own card and your approval. If SkyEQ
  crashes, PipeWire falls back to the hardware.

**4. How it surpasses existing EQs**
- You don't have to trust a final release. Each claim can be checked yourself, in the app,
  in the version where it lands:
  - ≤ 1 dB accuracy, shown live;
  - no clicks on preset changes;
  - output never above −1 dBTP.

**What it needs from you (checked on this PC, Ubuntu 24.04):**
- **Downloads from crates.io:** CXX-Qt (`cxx-qt`, `cxx-qt-lib`, `cxx-qt-build`) and its
  build dependencies, plus `libm`, already planned for P2. All are pinned.
- **Already here:** Qt 6.11.3 (Core, Gui, Qml, Quick, Widgets), g++ 13, CMake 3.28 and git.
- **Not here:** Qt Multimedia and the PipeWire development headers, so the app has no way to
  play sound yet. For **Listen** in 0.2, one install:
  `sudo apt install libpipewire-0.3-dev libclang-dev`.
  - Without it, 0.2 writes a processed WAV that you play in any player. Live A/B in the
    app then waits until P4.

---

## P1-4b · Denormal protection without touching the CPU mode (correction to P1-4)

**Status: Approved 2026-12-07** (D24).

**1. Concept**
- Drop `DenormalGuard`, which was meant to set the CPU's flush-to-zero mode for each callback.
- Instead, once per 128-frame chunk, every filter state and level detector smaller than
  1e-150 is set to exactly 0. A value that small is −3000 dB: it cannot be heard.
- Samples written back to the host are already stored as 0 when they fall below the
  normal `f32` range (done in P2).

**2. Why this way**
- Rust's own documentation says that changing the CPU's denormal or rounding mode from Rust
  code is **undefined behaviour**: the compiler assumes the default mode. So the approved
  guard cannot be written safely.
- Denormals come from decay. In silence a filter's state shrinks a little every sample and,
  after minutes, reaches the denormal range. A state that decays slowly is caught by the
  per-chunk check long before it gets there. A state that decays fast passes through the
  range in a few samples.

**3. Why it is reliable**
- It needs no `unsafe`, no assembly and no CPU-specific code, and it works the same on x86,
  ARM and any operating system.
- It never changes the host's floating-point settings, which a mode switch would.
- A test can check it on every target: run 10 minutes of silence after a burst and assert
  that no state is ever subnormal.
- The sanitizer stays as the backstop.

**4. How it surpasses existing EQs**
- Plug-ins usually rely on the host, or on a CPU-mode switch, to avoid denormals. When
  that is missing, CPU use jumps 28× (E4).
- SkyEQ's protection is in its own arithmetic: always on and testable. It costs about
  130 comparisons per chunk, under 0.1 % of a core.

---

## R-2 · Version 0.3 (solver and presets), and one approval per version

**Status: Approved 2026-12-07** (D28: "go ahead with R-2", with the recommended choices:
A, presets named by what they do; B, `Ramo2020` moved to P9).
**Built 2026-12-07** as version 0.3. Two numbers missed at first and were settled by your
choices (D29): parallel widths, and the width 1.6. Measured results are in
[progress/CHANGELOG.md](../progress/CHANGELOG.md). Waiting for your listening test.

**1. Concept**
- **What 0.3 builds.** All of it already rests on approved cards: P1-6 (solver), P1-7
  (presets and codecs), UI-3 (features in the menu) and R-1 (the 0.3 row).
  - **`MinimaxAdaptive` solver** in `skyeq-engine`, ported from experiment E2b:
    - reweighted least squares (Lawson) on 8 points per band;
    - band gains bounded to ±30 dB;
    - 40 fixed iterations at each of 3 fixed widths (0.8, 1.0 and 1.3 × the spacing Q),
      keeping the best;
    - a small dense least-squares solve written in the crate (31 unknowns), with no new
      dependency.

    It replaces `Naive` in the window, and the accuracy figure becomes the real one.
  - **Presets as curves:**
    - **SkyEQ TOML:** strict. `schema_version` is required and unknown keys are refused.
      It uses `serde` and `toml`, which are already in `Cargo.lock` and on disk, so nothing
      is downloaded.
    - **Equalizer APO:** `Preamp`, `Filter … PK/LS/HS/LSC/HSC`, `GraphicEQ`. This also covers
      AutoEQ's ParametricEQ and GraphicEQ files.
    - **AutoEQ CSV.**

    Every reader refuses a bad line and names it, for example "line 7: Q must be above 0".
    Every codec gets a round-trip test (read → write → read gives an equal result). An
    imported preamp is applied as given; it can only lower the level.
  - **Built-in presets.** Eight, named by what they do and stored as parametric curves.
    Every boost stays within Protect's +6 dB ceiling for an unknown device.
    - Flat
    - Bass boost / Bass cut (low shelf ±5 dB)
    - Treble boost / Treble cut (high shelf ±4 dB)
    - Vocal clarity (−2 dB at 250 Hz, +3 dB at 3 kHz)
    - Loudness for low volume (+6 dB below 80 Hz, +3 dB above 10 kHz)
    - Speech (low shelf −6 dB at 100 Hz, +3 dB at 2.5 kHz)
  - **Your presets** are saved in `~/.config/skyeq/presets/` (`$XDG_CONFIG_HOME` is
    respected). Each save writes a temporary file and renames it, so a crash never leaves
    half a preset. Export writes SkyEQ TOML or Equalizer APO.
  - **Window:** a **Presets ▾** menu in the header holds Built-in, Yours, Save as…,
    Import… and Export…. The header shows the loaded preset's name, with a • once you
    change it.
- **Two choices, with my recommendation first:**
  - **A. Built-in preset names:** by what they do (above), or by genre (Rock, Pop, Jazz,
    Classical…). Genre curves are a matter of taste, not of any measurement.
  - **B. `Ramo2020`** (the published 0.81 dB design that P1-6 lists for comparison):
    move it to P9 measurement, or build it in 0.3. It is a comparison only and is never
    shipped as the solver. Building it now delays 0.3.
- **One approval per version (how we go faster).** You approve a version's card once.
  - I then build the whole version without stopping. I stop only for:
    - an exit number that fails;
    - a download;
    - a choice the card did not settle.
  - Each stage passes `tools/check.sh` before the next one starts.
  - The hand-over is the same as R-1: the changelog, a screenshot, your listening test and
    a git tag.
  - While you listen to 0.3, I write the 0.4 card (system-wide on Linux), so 0.4 starts as
    soon as you approve it.
  - No parallel agents: your standing rule holds.

**2. Why this way**
- **Speed:** the stops were the slow part, not the building. One approval per version
  removes the stops between features and keeps the stop that matters: you hearing the
  result.
- **No sudden jump in quality:** every 0.3 part was already designed and approved in
  Phase 1, and the solver was already measured in Python (E2b). 0.3 ports and checks it;
  it does not invent anything.

**3. Why it is reliable**
- **0.3's exit numbers are tests, not claims:**
  - **Accuracy:** at most 1.0 dB worst-case error on smooth curves at 48 kHz, and at most
    0.5 dB at 96 kHz (the roadmap's P3 row).
  - **Same as the experiment:** every E2b case matches the Python result to within
    0.01 dB.
  - **Unchanged results:** golden-file hashes catch any change in solver output.
- **Solve time is measured.** The target is under 16 ms (one screen frame) in release on
  this PC, so a drag never waits. If it misses, I stop and show you options before building
  around it.
- **Strict readers and atomic saves:** a bad file fails at load with its line number,
  never quietly at play time.

**4. How it surpasses existing EQs**
- **Accuracy:** with all bands at +12 dB, the achieved curve is **0.50 dB** off instead of
  **8.95 dB** (E2b), and the window shows the figure.
- **Presets that move between layouts:** a preset made on 31 bands plays the same on 12,
  where slider-position presets break.
- **Import errors name the line:** typical EQs import APO and AutoEQ files loosely or
  silently; SkyEQ says which line is wrong.

---

## R-3 · Version 0.4 (system-wide on Linux)

**Status: Approved 2026-12-07** (D31: "Approve R-3", with the recommended choices:
A, closing the window stops SkyEQ; B, per-output sound; C, EasyEffects installed with apt).

**1. Concept**
- **What 0.4 builds.** It rests on approved cards: P1-5 (Protect), P1-7 (device
  profiles), P1-8 (backend boundary; the L1 virtual sink), R-1 (the 0.4 row), and the
  roadmap's P4 row.
  - **The SkyEQ output (L1).** While SkyEQ runs, PipeWire lists an output called
    **SkyEQ**. Apps play into it. SkyEQ runs the same chain you hear in Listen (your curve,
    then Protect) and sends the result to your real device.
    - It is built the way PipeWire builds its own virtual outputs (filter-chain and
      loopback): one stream that is an output for apps (`media.class = Audio/Sink`) and one
      playback stream to the device.
    - Both live in `skyeq-backend-pipewire`, which grows from 0.2's Listen stream rather
      than being replaced.
    - The `pipewire` 0.10.1 binding already on this PC has what this needs (streams,
      metadata, registry), so **nothing is downloaded for SkyEQ itself**.
  - **A System-wide switch** in the header.
    - **On:** SkyEQ becomes the default output, so every app plays through it: browser,
      music, video calls.
    - **Off, or when SkyEQ quits:** your previous default output comes back.
    - SkyEQ remembers the switch between launches.
  - **Following your outputs.**
    - SkyEQ sends to the output you had chosen. On this PC that is the built-in card,
      with its speaker and headphone-jack routes.
    - It follows when that changes: headphones plugged in, Bluetooth connected, another
      output picked in Settings.
    - It never sends to itself, which would feed back.
  - **Rate and channels:**
    - SkyEQ runs at PipeWire's rate: 48 kHz here, and anything from 44.1 to 192 kHz
      works. At a rate the chain does not support, PipeWire converts.
    - Stereo in 0.4. A surround device gets stereo, mapped by PipeWire as it is today.
  - **Volume keys** set the SkyEQ output's volume, applied before the EQ (EasyEffects
    does the same). Your device's own volume stays where you left it.
  - **Listen plays once.** With System-wide on, Listen plays into the SkyEQ output like any
    app, so its sound is equalised once, never twice.
  - **Device profiles.**
    - SkyEQ reads from PipeWire which kind of output is playing: laptop speakers,
      headphones, Bluetooth headphones, and so on. The status line names it.
    - It remembers your sound for each output (choice B). Unplug the headphones and the
      speakers get their own sound back; plug them in and the headphones' sound returns.
      Each switch is one undo step.
    - Protect's limits stay at the safe unknown-device values (+6 dB ceiling) for every
      kind of output, until that kind has its own measurement (rule of P1-7).
  - **Live meters and Protect status** for the system-wide sound, in the same row as
    Listen:
    - peak, limiter, boost ceiling, long-term level;
    - dropouts (xruns) counted;
    - SkyEQ's added latency, as PipeWire reports it.
- **What 0.4 does not do:**
  - Run with the window closed, or start at login. That comes with the tray in 0.5.
  - Reach apps you have pointed at a specific device in their own settings. They keep that
    device; choose SkyEQ there.
- **Three choices, with my recommendation first:**
  - **A. Closing the window:** stop SkyEQ, and the sound returns to your device without EQ
    until you open SkyEQ again. The alternative is to keep running hidden, but with no tray
    until 0.5 there would be no visible way to stop it.
  - **B. Per-output sound:** remember a sound for each output (above), or keep one sound
    for all outputs.
  - **C. The EasyEffects comparison** (section 4) needs EasyEffects on this PC:
    - **apt:** `sudo apt install easyeffects`. That installs version 7.1.6 from Ubuntu's
      own archive: 24 packages, a 50.6 MB download. You run the command, because it asks
      for your password. `sudo apt remove --autoremove easyeffects` takes it away
      afterwards.
    - **Flatpak** from Flathub: a newer version, but a larger download for its runtime.
    - **Skip the comparison:** 0.4 then reports only SkyEQ's own numbers.

**2. Why this way**
- **A crash cannot silence your PC.**
  - SkyEQ is an ordinary PipeWire client (L1). If it stops or crashes, PipeWire removes
    the SkyEQ output.
  - WirePlumber then moves every app back to your device. This PC runs version 0.4.17,
    with `follow = true`.
  - A bug in SkyEQ cannot take down the sound server; a plug-in inside it (L2) could.
- **What you tuned is what apps get:** the system-wide stream runs the same `Processor` as
  Listen and the tests.
- **Nothing is thrown away:** 0.2's playback stream becomes the output half.

**3. Why it is reliable: 0.4's exit numbers are tests**
- **Tests stay silent:**
  - They make their own temporary silent output and play into it, so your speakers play
    nothing unless you press Play.
  - They do not touch your real default output.
- **Crash falls back** (roadmap P4): kill SkyEQ (`kill -9`) while audio plays. Apps must
  be playing on your device again within 1 s, and your device must be the default again.
  Timed by a script you can rerun.
- **Never feeds itself:** after every step of a scripted run of device changes (outputs
  appearing, disappearing, becoming default), SkyEQ's output stream is linked only to a
  real output.
- **The same samples as Listen:**
  - A test signal through the system-wide path matches the offline chain. Differences
    must stay below −120 dBFS (rounding only).
  - This proves the system-wide path adds nothing of its own.
- **No dropouts:**
  - A 1-hour soak (silent, into the test output) with zero xruns caused by SkyEQ.
  - Then the roadmap's 24-hour soak, during your normal use, counted on screen. P4 closes
    only when that count is zero.
- **Added latency:** at most one PipeWire period on top of what the device already has.
  At the default of 1024 frames that is 21.3 ms at 48 kHz, as PipeWire reports it.
- **CPU:** under 2% of one core of this PC at 48 kHz, with 31 bands and Protect, measured
  while playing.
- **Clean changes:**
  - Presets, A/B, Bypass and band moves stay crossfaded, as in 0.2.
  - Turning the switch itself moves apps between outputs, which is PipeWire's job. It may
    make one small click, like any output change on Linux. Measured and reported.
- **Nothing left behind:**
  - The SkyEQ output exists only while SkyEQ runs.
  - SkyEQ writes no PipeWire or WirePlumber configuration file. The one setting it changes
    is the default output, through PipeWire's own metadata, and it puts yours back.
- **If a number misses, I stop and show you options**, as in R-2.

**4. How it surpasses existing EQs: measured, not claimed**
- **The comparison with EasyEffects** (choice C), the main system-wide EQ on Linux. It uses
  the same L1 design.
  - Both run on this PC with the same PipeWire, measured by the same script, from what
    each one actually outputs:
    - **Curve accuracy:** the 0.3 test curves, set on SkyEQ's 31 bands and on EasyEffects'
      equalizer with the closest band set it offers.
    - **Clipping:** a full-scale track with a +12 dB boost, with true peak measured at the
      output. SkyEQ's Protect holds −1 dBTP; EasyEffects is measured with its default
      effects.
    - **Added latency and CPU**, as PipeWire and the system report them.
    - **Dropouts** over the same 1-hour soak.
    - **Clicks when a preset changes:** the largest sample jump at the change.
  - Every number goes into the changelog as measured, **including any that EasyEffects
    wins**.
  - EasyEffects has many more effects (compressor, reverb and others); 0.4 is not trying
    to match those.
- **Already different by design** (to be confirmed by the measurements above):
  - Protect is always on: a true-peak limiter and a boost ceiling.
  - The window shows the achieved accuracy.
  - Import errors name the line.
  - Per-output sound works without setup. EasyEffects can autoload a preset for each
    device, but you set it up yourself.

**5. How 0.4 is built and handed over** (as R-2). Each stage passes `tools/check.sh`
before the next one starts:
1. The SkyEQ output and the device stream, and the silent tests.
2. Default output, following outputs, the loop guard, and the crash test.
3. Device kinds and per-output sound.
4. The window: the switch, meters and status.
5. The 1-hour soak and the measurements. The EasyEffects comparison runs after you install
   it.

The hand-over is the changelog, a screenshot, your listening test and a git tag:
- Play music from any app.
- Turn System-wide on and off.
- Plug headphones in and out.

---

## R-4 · Version 0.5 (the complete window, Linux first)

**Status: Self-approved 2026-12-07 under D34** (you review; any choice can be reversed).
**Built 2026-12-08:** all six stages and every exit number pass (progress/CHANGELOG.md,
0.5). One correction: choice B now follows UI-4's close rule as you approved it. Where
the desktop has no tray, closing **minimises** SkyEQ, so it is never running with nothing
on screen. Earlier wording here said closing stops it.

**1. Concept**
- **What 0.5 builds.** The roadmap's P5 row on approved cards UI-1 … UI-4 and docs/07: the
  clickable prototype in `design/qml` becomes the product, bound to `skyeq-app`'s
  view-models. Nothing in the audio path changes.
  - **Chrome:** header (tabs Equalizer · Simulate, output, System-wide, Bypass, A/B),
    menu drawer (Outputs, Sound chain, Presets, Device health, More), title row (preset,
    ‹ ›, editor tabs, Save), readout line and status bar; focus mode.
  - **Five editors:** Simple (five macros), Graphic 12, Graphic 31, Parametric (filters you
    place: add, remove, drag, type, Q) and Spectrum (a live analyzer behind the curve, with
    short-term loudness, true peak and correlation).
  - **History:** undo and redo for every edit, A/B, and the activity log in the menu (every
    change, output switch and fault, with its time).
  - **Themes and keys:** Manifest's twelve colour presets in a theme drawer; the keyboard
    map of docs/07 §6.
  - **Tray (UI-4):** the icon and quick panel, closing keeps SkyEQ running in the tray, start
    at login off by default.
  - **Simulate:** the simulation presets as cards; their voicing plays through the EQ. Their
    other layers (bass extension, space, stereo) are DSP and come in P9.
- **Choices, recommended one taken (D34):**
  - **A. Analyzer:** SkyEQ's own FFT (radix-2, 4096 points, Hann), checked against a direct
    DFT; no new dependency. The alternative was the `rustfft` crate.
  - **B. Closing the window:** UI-4's defaults: SkyEQ keeps running in the tray; where the
    desktop has no tray, closing stops it, as in 0.4.
  - **C. Start at login:** off; turning it on writes `~/.config/autostart/skyeq.desktop`,
    turning it off removes it.

**2. Why this way**
- The prototype already settled the layout, sizes and behaviour rules (docs/07 §4.7) and
  the app layer already has the commands and view-models (P1-9): 0.5 connects them.
- The analyzer reads a copy of the output taken on the audio thread by a lock-free ring
  (`skyeq-rt`); its FFT runs on the UI side, so the audio thread does no more work.

**3. Why it is reliable: 0.5's exit numbers are tests**
- **The window never blocks the sound:** the UI thread is stalled for 2 s while the
  system-wide path plays a tone; the tone stays smooth (no glitch, as in the soak's check).
- **Undo is exact:** 1 000 random edits, undone to the start, give the starting state;
  redone, the final state, both equal field by field.
- **The analyzer reads true:** the FFT matches a direct DFT within 10⁻⁹; a −20 dBFS tone at
  a band centre reads −20 ± 0.5 dB.
- **Every state of docs/07 §8 renders** in `tools/run.sh --shot` (offscreen, isolated) and
  is saved under `progress/`.
- **The UI side is quick:** building every view-model after an edit takes under 2 ms
  (31 bands, release).
- `tools/check.sh` passes after each stage.

**4. How it surpasses other EQs**
- Five editors over one engine: what Simple or Parametric does shows exactly on the 31
  bands, with the achieved accuracy.
- The activity log doubles as undo history and records faults; Boom 3D and `EasyEffects`
  keep neither.
- The tray icon shows when Protect is limiting, even with the window closed.

**5. Stages:** chrome, themes and keys → editors → history and A/B → tray → Simulate →
hand-over (changelog, screenshots).

## R-5 · Windows, part one: the C ABI, built and checked here (P7a)

**Status: Self-approved 2026-12-08 under D34** (you review; any choice can be reversed).
**Built 2026-12-08**, with these changes:
- **Six functions, not five:** `skyeq_latency_frames` reports the chain's added latency
  (111 frames at 48 kHz: Protect's look-ahead and its true-peak interpolator). An APO
  must tell the audio engine its latency. Version 1 is not released, so it stays 1.
- **The exported functions are the declaration.** P1-8's `Abi` trait was a stand-in
  while Phase 1 had no bodies. They are `unsafe extern "C"`, because they read raw
  pointers. Each one's `# Safety` section states what its C caller guarantees. That
  replaces the `// SAFETY:` comments P1-8 asked for, since D32 rules out `//` comments.
- **`skyeq-ffi` now depends on `skyeq-rt`** directly, for the same wait-free cells the
  Linux host uses.
- **Choice A, as built:** `tools/check.sh` compiles the C test with `cc -Wall -Wextra
  -Werror`, links it to the static library, and runs it. `cargo test` cannot build a C
  program against a static library it is still building.

**1. Concept**
- **The Windows path is the roadmap's P7 row and concept W1** (docs/01): an APO, a
  user-mode DLL that the audio engine (`audiodg.exe`) loads for the outputs you choose,
  as Equalizer APO does. It is a thin C++ COM shell (`IAudioProcessingObject`,
  `IAudioProcessingObjectRT`, `IAudioSystemEffects`) that forwards each block to SkyEQ's
  C ABI (P1-8). P7 splits in two:
  - **P7a, now, on this PC:** the C ABI itself. It holds the same `Live` processor as
    Linux, so Windows plays the same sound, Protect included. It is checked from Rust
    and from a C program, and built for both Windows targets.
  - **P7b, needs a Windows 11 PC:**
    - the APO shell;
    - the installer, which registers the APO for chosen outputs, and repairs that after
      a driver or Windows update;
    - the first check: whether `audiodg` loads an unsigned APO (D27);
    - the soak test on 24H2/25H2;
    - the Qt app on Windows (the window and tray are already Qt).
- **The five functions (P1-8), implemented:**
  - `skyeq_abi_version`.
  - `skyeq_create`: the format checked, the instance flat, Protect at the unknown-device
    defaults.
  - `skyeq_set_params`: C numbers checked through the unit types, sealed, then handed to
    the audio side through the same wait-free latest-value cell Linux uses.
  - `skyeq_process`: interleaved `f32`, processed in place, real-time safe.
  - `skyeq_destroy`.
- **How SkyEQ's app reaches the APO (P7b, named now so the ABI fits it):** a named
  shared-memory block holding one `SkyeqParams` and a sequence number, plus a named
  event.
  - A control thread inside the APO waits on the event and calls `skyeq_set_params`.
  - The audio thread only ever calls `skyeq_process`.
- **`include/skyeq.h`** is the C side of the same declarations. A C test program
  includes it and links the library, so the header and the Rust side cannot drift apart.

**2. Why this way**
- The APO is the only user-mode way to process every app's sound on Windows with no
  kernel driver and no added latency. Equalizer APO, the widely used free equalizer,
  proves it works.
- A C ABI keeps the C++ shell tiny: COM glue only. Every sound decision stays in Rust,
  tested once for all systems. macOS's HAL plug-in (P6) calls the same five functions.
- Building the ABI on Linux first means P7b starts on a library that is already tested,
  so a Windows PC is needed only for the parts that are truly Windows.

**3. Why it is reliable**
- **Never unwinds into the audio engine.** Each function body runs in `catch_unwind`. A
  panic becomes `Panicked`, and that instance passes audio through untouched until it is
  destroyed. A test forces a panic and checks both.
- **Bad input changes nothing.** Null pointers, a wrong `abi_version`, an unsupported
  format, and out-of-range or non-finite parameters are each refused with their own code.
  The sound already playing stays. One test per refusal.
- **Same sound as Linux:** a block run through the C ABI equals the same block run
  through `Live` directly, sample for sample.
- **Real-time:** `skyeq_process` allocates nothing and takes no lock. A test counts
  allocations on the audio side (the P1-4 rule) and checks it is zero.
- **Built for Windows here:** `cargo build` of the library for `x86_64-pc-windows-gnu`
  and `-msvc` (as a static library, which needs no Windows linker), every time
  `tools/check.sh` runs.

**4. How it surpasses other EQs**
- Equalizer APO's processing is C++ configured by a text file. SkyEQ's APO runs the same
  tested Rust chain as every other system, with Protect always on and a refusal for every
  bad value.
- An EQ that crashes inside `audiodg` takes every app's sound with it. SkyEQ's never
  unwinds there, and falls back to passing the sound through.

**5. Choices, recommended one taken (D34):**
- **A. Where the ABI is checked from C:** a C test program built with the system `cc`
  and linked to the static library, run by `cargo test` (recommended). The alternative,
  `bindgen` against the header, needs libclang and checks less, since it only
  regenerates Rust.
- **B. Windows tests:** cross-built and type-checked here. Running the unit tests under
  Wine needs a MinGW linker and Wine; neither is on this PC, and installing them needs
  sudo, which tonight's rules exclude. So the Wine run waits for your go-ahead, or for
  the Windows PC.

**6. Stages:** the five functions and their tests → `include/skyeq.h` and the C test →
Windows builds in `tools/check.sh` → hand-over (changelog).

## R-6 · Simulations that sound, and sweep measurement, part one (P9a)

**Status: Self-approved 2026-12-08 under D34** (you review; any choice can be reversed).
**Built 2026-12-08**, with these changes:
- **Dynamics, gentler than planned:**
  - soft knee 10 dB wide from −20 dBFS peak;
  - ratio 1:1 to 2:1 (not 4:1);
  - make-up gain returns the reduction at a loud passage (−12 dBFS peak), not at
    −20 dBFS.
  At 100 % a −3 dBFS peak comes out at −7.5 dBFS, and a −40 dBFS passage at −36 dBFS.
- **The virtual-bass corner is the output's floor, not the simulation's.** The
  simulation stores how low the real system reaches. Harmonics play only where the
  output's floor is higher than that: measured if known, else typical for its class
  (built-in speakers 150 Hz, sound bar 80 Hz, speakers 50 Hz). This class floor places
  harmonics only; Protect's floor guard, which removes sound, still waits for a
  measurement.
- **The sound remembers its simulation** (`Sound::sim`). Editing the curve keeps the
  layers and Flat removes them. Saving as yours keeps them, and so does each output's
  own sound.
- **Measurement keeps up to 0.1 s before time zero** (half the gap to the 2nd harmonic),
  not 2 ms. The band taper rings for about 100 ms, and cutting that bent 40 Hz by
  0.2 dB.
- **`Layers` is a `Stage`,** like every element of the chain. It adds no latency.

**1. Concept**
- **Today a simulation is only its voicing** (an EQ curve). Its other layers are stored
  in the preset but play nothing. P9a makes the layers that C11 recommends for v1 play,
  and builds the measurement method C10 needs. All of it is in Rust and tested on this PC.
- **Four layers, in `skyeq-core::layers`, after the EQ and before Protect:**
  - **Virtual bass (C11 layer 2).** The sound below the corner (the speaker's floor) is
    split off with a 4th-order low-pass. Its envelope is followed, and the band is
    divided by it, giving a signal of amplitude 1. Chebyshev polynomials of that signal
    give exactly its 2nd, 3rd and 4th harmonics, since `Tₙ(cos θ) = cos nθ`. They are
    scaled back by the envelope, band-passed to corner…4 × corner, and mixed in. The ear
    hears the missing fundamental from its harmonics.
  - **Dynamics (layer 3).** A gentle, stereo-linked compressor:
    - soft knee;
    - 10 ms attack, 150 ms release;
    - ratio from 1:1 up to 4:1 as the amount goes from 0 to 100 %;
    - make-up gain equal to its own reduction at a typical music level (−20 dBFS), so
      loudness stays about the same and an A/B compares character, not volume.
  - **Stereo width (layer 5, speakers).** Mid/side. Narrowing scales the side. Widening
    adds side only above 150 Hz, so bass stays centred.
  - **Crossfeed (layer 5, headphones).** Each ear hears the other channel low-passed
    (700 Hz) and lowered, as it would from speakers. The sum is normalised, so a centred
    (mono) sound keeps its level.
- **Which one plays is decided off the audio thread.** The engine turns the preset's
  layers into a `LayerDraft`, and `seal` designs it with the bands.
  - On headphones and earbuds, a simulation's stereo layer becomes crossfeed (the
    speakers you hear are in front of you, not inside your head).
  - On speakers it is width.
  - Space (layer 4) and crosstalk cancellation or HRTF (5-XTC) stay stored and silent
    until v2, as C11 recommends. The Simulate screen says so.
- **Sweep measurement (C10), in `skyeq-engine::measure`:**
  - the exponential sine sweep (Farina) and its inverse filter;
  - deconvolution by FFT, which separates the speaker's linear response from its
    distortion;
  - windowing, then the response smoothed to fractional octaves.
  - It is pure math here. Capturing a microphone and the Measure screen come in P9b.

**2. Why this way**
- **Chebyshev harmonics** keep each harmonic's level fixed whatever the input level,
  without the rectifier's buzz or a phase vocoder's smearing. The cost is a few
  multiplies per sample.
- **Layers live inside each half of the chain.** A simulation change then rides the same
  50 ms crossfade as a preset change. A layer can never switch abruptly, and needs no
  glide logic of its own.
- **Protect stays last,** so whatever a layer adds (harmonics, width, make-up gain) is
  still held under the device's limits.
- **The ESS** is what REW and the room-correction literature use. One sweep gives the
  linear response with harmonic distortion pushed to negative time, where a window
  removes it.

**3. Why it is reliable**
- **Off means bit-exact:** a layer at its neutral setting is skipped. The chain's
  output with all layers off is the same samples as before P9a (a test).
- **Real-time:** fixed-size state, no allocation, no lock, IIR only. The latency stays
  111 frames at 48 kHz.
- **A layer change is always a crossfade,** even if the request asked for a glide (a
  test).
- **Bounded:**
  - the harmonics never exceed the band they come from;
  - the compressor's make-up is limited to 6 dB;
  - widening is limited to 200 %;
  - Protect holds every peak.
- **Tested numbers:**
  - Virtual bass: 40 Hz in gives 80, 120 and 160 Hz out, with nothing between them, and
    nothing added to a 1 kHz tone.
  - Dynamics: the static curve within 0.25 dB; attack and release time constants within
    10 %.
  - Width: 0 % gives L = R; 200 % adds no side below the corner.
  - Crossfeed: mono keeps its level within 0.1 dB.
  - Measurement: a known EQ measured through noise matches its true response within
    ±0.5 dB from 40 Hz to 16 kHz, repeatable over five noise seeds within ±0.5 dB (the
    P9 exit number); a distorting speaker does not bend the measured response.

**4. How it surpasses other EQs**
- Peace/Equalizer APO, Wavelet and Boom 3D offer "bass boost", "3D" or "surround" as
  separate black boxes with no limit. SkyEQ's layers come from the simulation you pick,
  and are shaped by the device you play on (crossfeed for headphones, width for
  speakers). Protect guards them, and each one is tested to a number.
- Measuring usually means REW, a calibrated mic and exporting a file to an EQ. SkyEQ's
  measurement uses the same method and will write the correction straight into the
  device profile (P9b).

**5. Choices, recommended one taken (D34):**
- **A. Virtual bass method:** Chebyshev harmonics on an envelope-normalised band
  (recommended). The alternatives:
  - a rectifier is cheaper but buzzes on music;
  - a phase vocoder costs latency and smears transients.
- **B. Headphones:** crossfeed in v1 (recommended); HRTF virtual speakers in v2.
- **C. Where measurement runs:** the engine (off the audio thread, any length, with
  allocation allowed). The audio side only plays and records the sweep.

**6. Stages:**
1. the four layers and their tests (core);
2. into the chain: in `Draft` and `ParamSnapshot`, inside each half, with the
   neutrality and crossfade tests;
3. the engine maps a simulation and the device class to layers, and the Simulate
   screen plays them;
4. sweep measurement and its tests;
5. hand-over (changelog).

**Left for P9b:**
- recording the microphone (PipeWire capture);
- the Measure screen;
- phone-as-mic;
- the loopback self-test (C13);
- the blind A/B panel (the exit's listening half, which needs you);
- Space, and 5-XTC/HRTF, in v2.

## R-7 · macOS (P6) and iOS (P8): the plan, and what is built here first (P6a/P8a)

**Status: Self-approved 2026-12-08 under D34** (you review; any choice can be reversed).
**Built 2026-12-08**, with these changes:
- **Apple's symbols are read from the archive's own index** (`__.SYMDEF`, through `ar`).
  This PC's `nm` cannot read Mach-O, and the index lists exactly the defined globals.
- **The same-bits hash is `0x60d2_99d6_2920_3c0d`.** It is 100 blocks of 480 frames of
  noise at 48 kHz, through a 4-filter curve with every layer on. It is the same in
  debug, release and a build for this CPU's own instructions (FMA available), which
  shows no fused operation slips in.
- **The no-allocation test now runs with every layer on.**

**1. Concept**
- **macOS (P6), the door M2 (docs/01 C1):** a HAL plug-in (AudioServerPlugIn) makes a
  "SkyEQ" output. It is a plain loopback, as BlackHole is: it does no DSP. The app
  plays every app's sound through SkyEQ, as on Linux:
  - it reads the loopback;
  - it runs the same Rust chain (`Live`), directly;
  - it plays to the real device.
  A new backend crate, `skyeq-backend-coreaudio`, holds the IOProcs and the device
  following, behind the same `skyeq-backend-api` traits as PipeWire. The window and tray
  are the same Qt app.
  - Settings reach the chain through the same wait-free cell as on Linux.
  - Process taps (M1, macOS 14.2+) get a spike: they would need no install, but they
    are young and fail silently.
- **iOS (P8):**
  - **The in-app player (I2):** the same Qt app on your own iPhone, with a free Apple ID.
    Listen plays your files through the same chain.
  - **System-wide (I1), only if Apple ever grants the media-device capability:** a Media
    Device Extension in Swift, which calls SkyEQ's C ABI.
- **What only Apple hardware can do:**
  - Xcode builds;
  - the HAL install and the coreaudiod restart;
  - the soak test and device switching;
  - running on the iPhone.
- **What this PC can do now (P6a/P8a):**
  - **The C ABI carries the simulation layers** (`SkyeqLayers` inside `SkyeqParams`).
    Without them the Windows APO and the iOS extension would play a simulation's tone
    only. The ABI is not released, so it stays version 1.
  - **Static libraries for `aarch64-apple-darwin`, `x86_64-apple-darwin` and
    `aarch64-apple-ios`,** built by `tools/check.sh` with the six functions checked, as
    for Windows.
  - **One test for "the same bits on every system" (C17).** A fixed signal goes through
    the C ABI at 48 kHz with a fixed curve and every layer on, and its output must have
    one fixed hash. This makes the P8 exit number ("bit-identical to desktop at 48 kHz")
    a test that runs unchanged on a Mac, an iPhone and Windows.

**2. Why this way**
- **The app processing, not the driver,** is what eqMac does. It is also SkyEQ's Linux
  model.
  - Code inside coreaudiod cannot open other devices safely.
  - A crash in the app leaves the loopback playing silence, never a broken system audio
    server. The tray says so, and the backend falls back to the real device, as on
    Linux.
- **Layers in the ABI now** keep every host's sound the same before any host is written.
  Each new field has its own refusal for a bad value.
- **The hash test** is cheap. It catches the one way determinism breaks across systems:
  a floating-point function that differs between them. All of SkyEQ's DSP uses the
  pure-Rust `libm`, never the system's.

**3. Why it is reliable**
- **The layers through the ABI are the same chain as `Live`:** a test compares them
  sample for sample, with every layer on.
- **A bad layer is refused, and the sound playing stays:**
  - a corner outside 20–500 Hz;
  - an amount that is not a number or is out of range;
  - an unknown stereo mode.
  One test per refusal.
- **Apple builds every run:** both Mac targets and the iPhone build as static
  libraries, and each must export the six functions.

**4. How it surpasses other EQs**
- eqMac and SoundSource are Mac-only. Equalizer APO is Windows-only. SkyEQ's sound on
  every system comes from one tested chain, and a test proves it is bit for bit the
  same.

**5. Choices, recommended one taken (D34):**
- **A. macOS door:** the HAL loopback (M2) for v1 (recommended); process taps as a
  spike.
- **B. Settings to the macOS chain:** in-process, the same cell as Linux (recommended).
  A custom HAL property would only be needed if the driver did the DSP, which it does
  not.
- **C. Hash:** FNV-1a 64 over the output's `f32` bits (recommended): simple, and the
  same everywhere.

**6. Stages here:**
1. `SkyeqLayers` in the ABI, the header and the C test;
2. Apple static libraries in `tools/check.sh`;
3. the same-bits test;
4. hand-over.

**On a Mac (P6b):**
- the HAL loopback driver;
- `skyeq-backend-coreaudio`;
- the Qt app;
- install and uninstall;
- the soak test;
- the taps spike.

**On an iPhone (P8b):**
- the Qt app with the player;
- the same-bits test on the device;
- I1 if the capability is granted.

## R-8 · Measurement, part two: correction and the loopback self-test (P9b-1)

**Status: Self-approved 2026-12-08 under D34** (you review; any choice can be reversed).
**Built 2026-12-08**, with these changes:
- **The correction is a few bells, not points.** The Parametric editor refuses a curve of
  points, so a points correction would have broken it. At most 8 bells are fitted:
  - a greedy pass places each one at the largest difference left;
  - a pattern search then moves every bell's frequency, gain and Q;
  - a last check scales the gains back if the bells together pass a limit.
  It works in every editor.
- **The levelling is of the difference** (measurement minus target) over 200 Hz–2 kHz.
  A correction that would only change the volume is not made.
- **A bug fixed on the way:** a graphic curve entering Parametric took its bells from a
  solution that already held the device's correction, so the correction played twice
  (39 filters where 31 fit). The bells are now solved for the curve alone.
- **The live self-test measures the absolute level too**, not only the shape: within
  0.1 dB, tighter than the card's 0.5 dB.

**1. Concept**
- **Correction (C10), `skyeq-engine::correct`:** a measured response becomes the
  device's correction curve, the `correction` that every device profile already holds
  and every render already applies:
  - the measurement is levelled, so its mean from 200 Hz to 2 kHz is 0 dB;
  - the correction is the target minus the measurement;
  - it is bounded:
    - boost at most the device's maximum boost, cut at most 12 dB;
    - nothing below the device's floor (or 40 Hz if it is not known) nor above 16 kHz,
      faded over a third of an octave at each end. It never chases what the speaker
      cannot play, or a room's narrow dips.
  The target is flat, or any curve.
- **Closed loop (a test, offline):** a simulated speaker is measured with the sweep. The
  correction goes into its device profile, and the sweep runs again through SkyEQ's
  real effect (`listen::open_effect`) and the same speaker. The result must be flat.
- **The loopback self-test (C13), live through PipeWire:** SkyEQ's real system path
  (its sink, the chain with a known curve, a silent test output) is measured with the
  sweep. The result must be the curve. It proves that what you set is what plays,
  through the operating system, by SkyEQ's own method. It is run by hand, like the
  other PipeWire tests, and is silent: only test sinks, no speaker.

**2. Why this way**
- Correcting from a smoothed, levelled measurement, within limits, is what REW and
  AutoEQ do. It keeps the correction gentle, and safe for the speaker.
- Testing the loop closed, and the system path live, measures the claim instead of
  assuming it.

**3. Why it is reliable**
- **Bounded:** every correction point stays within the device's boost and the cut
  limit (a test with a −20 dB dip).
- **Closed loop:** the speaker plus its correction measures flat within ±1 dB, 60 Hz to
  12 kHz.
- **Live:** the system path measures as its curve within ±0.5 dB, 40 Hz to 16 kHz.

**4. How it surpasses other EQs**
- Peace, Wavelet and eqMac import a correction made elsewhere. SkyEQ measures, corrects
  within the device's limits, and checks the result with the same method.

**5. Choices, recommended one taken (D34):**
- **A. Levelling band:** 200 Hz–2 kHz (recommended), where speakers are most reliable
  and the ear most sensitive to level.
- **B. Cut limit:** 12 dB (recommended); deeper dips are usually room nulls, which EQ
  cannot fill.

**6. Stages:**
1. `correct` and its tests;
2. the closed-loop test;
3. the loopback self-test, run here;
4. hand-over.

**Next (P9b-2):**
- the microphone capture;
- the Measure screen;
- phone-as-mic.

## R-9 · Measurement, part three: the microphone and the Measure screen (P9b-2)

**Status: Self-approved 2026-12-08 under D34** (you review; any choice can be reversed).

**1. Concept**
- **Capture** (`skyeq-backend-pipewire::record`): a capture stream from the input you
  choose (the system's default if none), stereo `f32` at 48 kHz, held at unity. Its
  samples go to a callback, off the audio thread's hard path, like the analyzer's tap.
- **The run** (`skyeq-app::measuring`), what one measurement plays and records:
  - one second of silence first: the room's noise floor;
  - three sweeps of 3 s, each followed by a second of silence for the room's tail;
  - the band runs from half the output's floor (20 Hz if unknown) to 20 kHz, at
    −18 dBFS peak, played straight to the output device, around SkyEQ's chain. It
    measures the speaker, not SkyEQ.
- **The reading:**
  - each sweep's arrival is found from its impulse's peak, so any latency works
    (Bluetooth included);
  - the three responses are averaged in power, smoothed to a 12th of an octave;
  - it is refused, with the reason, if:
    - it is too quiet: the sweep is less than 20 dB above the noise floor in the band;
    - it is too loud: the recording clips (above −1 dBFS);
    - it is not repeatable: the sweeps differ by more than 3 dB at a point, meaning
      something moved or made a noise.
- **The correction** is fitted from the reading (card R-8), within the output's limits.
- **Corrections are kept per output** (`skyeq-app::corrections`): a SkyEQ TOML file per
  output, like each output's sound. Every render plays it, on every editor. "Remove
  correction" takes it away.
- **The Measure screen** (in the menu):
  1. place the mic at your listening position, and pick it;
  2. check the level: one sweep, the margin above the noise shown;
  3. measure: three sweeps;
  4. the result: measured, correction and predicted curves; Apply or Discard.
  "Stop" ends the sound at once.

**2. Why this way**
- Three sweeps with a measured noise floor and a repeatability check is REW's practice
  for a measurement you can trust. The checks catch a clap or a door, instead of
  correcting for it.
- Finding the arrival from the impulse needs no loopback cable, and any latency works.
- Playing around the chain means the measurement is of the speaker alone, whatever
  preset plays.

**3. Why it is reliable**
- **Speaker-safe:** −18 dBFS, a fade-in, the band starting at half the floor, Stop at
  once.
- **Offline tests:** a simulated speaker, delay, noise and a clap. The reading is within
  0.5 dB of the truth; each refusal fires on its own case.
- **Live, silent:** a sweep through a test virtual microphone is recorded and reads
  0 dB within 0.1 dB.

**4. How it surpasses other EQs**
- Peace, eqMac and Wavelet need REW or a file made elsewhere. SkyEQ measures, checks and
  corrects in one screen, and keeps the correction for that output only.

**5. Choices, recommended one taken (D34):**
- **A. Three sweeps** (recommended), against one: each costs 4 s. Three give the
  repeatability check and 4.8 dB more noise rejection.
- **B. Level −18 dBFS** (recommended): loud enough at a normal volume, gentle on small
  speakers.

**6. Stages:**
1. capture, and its live test;
2. the run, the reading and the store, and their tests;
3. the Measure screen;
4. hand-over.

**Later (P9b-3):** phone-as-mic.

**Built 2026-12-08**, with these changes:
- **The silence before the sweeps is 4 s**, one sweep period, not 1 s. The noise floor is
  read the same way as each sweep, over the same length. A run takes about 17 s.
- **A clap is not what the repeatability check catches.** The sweep's deconvolution
  rejects a short clap by itself: a clap in a sweep moves the reading by under 1 dB. The
  check catches a change between sweeps, such as a moved mic or a volume change (a test
  halves the level from the third sweep, and the run is refused).
- **The live test records a test output's monitor** (`record` takes
  `Source::Monitor`), not a virtual microphone. PipeWire links playback only to sinks,
  so a sweep aimed at a virtual source never plays. It reads its sweep within 0.031 dB.
- **The screen is a header tab**, Measure, beside Simulate, not in the menu.
- **It uses the system's default input.** Picking an input, and a separate level check
  before the run, are not built. A run that is too quiet is refused with its margin
  instead. Both come with phone-as-mic (P9b-3).

## R-10 · macOS, part one: one result on every system, and the window on the Mac (P6b stages 0–1)

**Status: Approved 2026-12-08 (D38)**, with the recommended choices A, B and C.

**1. Concept**
- **Stage 0, one result on every system.** The first run on the Mac and on GitHub's
  Windows runner found the solver's golden hash different on each system (31 bands:
  `0x7be2…` on Linux, `0x0cc6…` on the Mac, `0x234b…` on Windows). The cause:
  `skyeq-engine` and `skyeq-app` call Rust's own `ln`, `exp`, `powf`, `sin` … and these
  call each system's C maths library, which may differ in the last bit. `skyeq-core`
  already uses the pure-Rust `libm` for this reason (C17). So:
  - every such call in the product code of `skyeq-engine` and `skyeq-app` goes through
    `libm`;
  - `sqrt` and `mul_add` stay: IEEE 754 rounds them exactly, so they give the same bits
    on every system;
  - a lint (`disallowed-methods` in `clippy.toml`) refuses the system's versions in
    product code, so the mistake cannot come back;
  - the golden hashes are recorded again once, and the test must give the one value on
    Linux, Windows and the Mac.
- **Stage 1, the window builds on the Mac** (docs/10 stage 1):
  - the window's shared types (`OutputInfo`, the system-wide `Report`, `Target`,
    `Source`) move, unchanged, from the PipeWire crate into `skyeq-backend-api`, and
    the PipeWire crate uses them from there;
  - the window reaches the audio system through one module, `platform.rs`: PipeWire on
    Linux; on the Mac and Windows, until their backends exist, Listen, System-wide and
    Measure say "not available on this system yet";
  - the settings folder is each system's own: `~/.config/skyeq` on Linux (unchanged),
    `~/Library/Application Support/SkyEQ` on the Mac, `%APPDATA%\SkyEQ` on Windows.
    `XDG_CONFIG_HOME`, when set, still wins on every system, so the screenshot run never
    touches your settings;
  - start at login stays Linux's autostart file; the Mac's LaunchAgent is stage 4;
  - `tools/check.sh` gets a Mac mode.

**2. Why this way**
- A preset is solved on the system that plays it. Without stage 0, the same preset gives
  slightly different filters on each system, and "the same sound everywhere" holds only
  for the chain, not for what feeds it.
- Nothing Mac-specific can be tried until the window builds there. Stage 1 is the
  smallest step that makes every later stage testable, and it changes nothing on Linux.

**3. Why it is reliable**
- One golden hash on three systems, checked on every push (Linux and Windows on GitHub
  Actions) and on the Mac.
- Linux's `tools/check.sh` passes as before; only the solver's golden values change,
  with the reason in the changelog.
- No new download: `libm` is already in `Cargo.lock`.
- "Not available yet" is said, not faked: no part of the window pretends to play.

**4. How it surpasses other EQs**
- eqMac and SoundSource run only on the Mac, Equalizer APO only on Windows. None of them
  can show that a preset gives the same filters on every system; SkyEQ tests it on every
  push.

**5. Choices (recommended, approved):**
- **A. Maths:** `libm` everywhere in product code, against keeping a golden hash per
  system (different filters per system).
- **B. Windows too (D36):** the window also builds on Windows, with "not available on
  this system yet" in place of its audio, and the Windows runner builds it and runs its
  tests on every push. The C ABI check there runs even when an earlier test fails.
- **C. CoreAudio, for stage 3:** SkyEQ's own `extern "C"` declarations, not
  `coreaudio-sys` (which needs libclang to generate its bindings).

**6. Stages:**
1. maths through `libm`, the lint, the golden values, all tests;
2. the shared types into `skyeq-backend-api`;
3. `platform.rs` and each system's settings folder;
4. the window built and opened on the Mac; `tools/check.sh`'s Mac mode;
5. CI: the window on Windows; hand-over.

## R-11 · The app icon and the tray glyph, per system

**1. Concept.** Your two drawings (`art/SkyEQ.png`, `art/SkyEQ_tray.png`, both 1240
square) become every icon SkyEQ shows. The colour drawing is the app icon on all three
systems and the Windows tray icon; the plate with the sliders cut out is the macOS menu
bar icon and the Linux tray icon. One script, `tools/icons/make_icons.swift`, makes
all of them on the Mac with Apple's command-line tools only (D37).

**2. Why.** Each system has its own outline and sizes, and an icon made to another
system's rules looks foreign or, on macOS 26 and later, is shrunk onto a grey tile.

**3. Reliable and predictable.** The drawings are flat rectangles; the script rebuilds
them from their measured geometry, which reproduces `art/SkyEQ.png` with no pixel
changed. It draws at exactly twice the size, where every edge is on a whole pixel, and
reduces by area averaging, so no size has seams. Two slips are corrected and nothing
else: the right handle moves 4 units left onto its track, and the drawing moves 33.5
units down, so the sliders sit in the middle both ways (the background moves with them,
because its edges line up with the tracks).

**4. Per system.**

| | App icon | Tray |
|---|---|---|
| macOS | 824 of 1024, 100 margins, the corner curve measured from macOS 27.0.1's own icons; nothing outside it, the system adds its shadow. `packaging/macos/SkyEQ.icns` (16 to 512, @1x and @2x, by `iconutil`), in `SkyEQ.app` by `tools/bundle-macos.sh`. Checked: macOS draws it full size, not on the grey tile | template image: 16 pt plate on the 22 pt bar (this Mac's bar is 22 pt), `icon.mask` |
| Windows | 42 of 48 with 3 margins (whole pixels at every size) and 2-of-48 corners, transparent outside (Microsoft's grid). `packaging/windows/skyeq.ico`, 16 to 256; `build.rs` links it into `skyeq.exe` as `IDI_ICON1`, which Qt's windows use | the app icon, 16 to 64: on; at 35 %: bypassed; with a red dot: fault |
| Linux | the macOS outline for now: GNOME asks for its template's square, which could not be read here. hicolor PNGs 16 to 512, symbolic SVG (the tray glyph), `packaging/linux/skyeq.desktop` | 22 px SVG, white, 16 px plate, as before |

**5. Choices taken (D40: "Do it").** The two slips corrected; the rims (32 by 36) and
the two dark greys left as drawn; tray states as above; the plate's corners square, as
drawn.

**6. Open.** The Linux outline, once GNOME's template is read; whether the smallest sizes
(16 to 24) want a simpler drawing.

## R-12 · Presets you can overwrite with one way back; a simpler window (1.0)

**1. Concept.**

- **Overwrite.** Save asks for a name; a name that is already a preset (built-in or
  yours, case ignored) saves over it, and the hint under the field says so before you
  press Enter.
- **One way back.** Each preset keeps one original:
  - a built-in preset as SkyEQ ships it;
  - one of yours as it was before its first overwrite.

  Overwrite as often as you like; the versions in between are not kept. **Restore**, on
  the preset's row, brings the original back and loads it. The original is then the
  preset again, so the next overwrite keeps it again.
- **Save leads to Presets.** Save (the button, or Ctrl+S) opens the menu with Presets at
  the top. The name field is focused and filled with the preset you are on, so saving
  over it is one Enter, and typing a new name makes a new one.
- **A simpler window.**
  - The menu reads Presets, Output, Listen, Settings. Sound chain, Device health and
    Activity fold under **Details**, closed until you open them.
  - The readout under the editor shows the band, its frequency and its gain; the solver's
    band gain, the curve value and the accuracy are gone from it. The accuracy stays at
    the plot's top right.
  - The status line names the system-wide state and what plays. Protect, the boost
    ceiling and the solver are under Details.
  - The version shown is the app's own version.

**2. Why.** Saving over a preset is what people expect from Save, and a built-in preset is
a starting point you tune. Keeping only the original keeps the way back simple and
certain: there is one thing to restore to, never a list to pick from. The menu showed
the technical parts first and Presets halfway down, so Save opened the menu where the
name field could not be seen.

**3. Reliable and predictable.**

- Every write is atomic (a flushed temporary file, then a rename).
- The original of one of yours is copied before the first overwrite, so a crash leaves
  either the old preset or the original and the new one.
- Restore moves the original back with one rename. For a built-in preset it removes your
  edit file, and the shipped preset comes from SkyEQ itself, so it can never be lost.
- Save as still never overwrites; overwrite is its own call and only reaches a preset
  that exists.
- Tests cover:
  - many overwrites then one restore, for yours and for a built-in preset;
  - reopening at each step;
  - a second restore refused;
  - an unknown name refused.

**4. Beyond other EQs.** Most EQs either refuse to touch built-in presets or overwrite
them for good. SkyEQ lets you tune any of them and always keeps the way back to the
original, with no history to manage.

**5. Files.**

- Your presets' folder holds `built-in/`, your edits of built-in presets, and
  `originals/`, the originals of yours, under their own file names.
- Neither is a preset folder of its own: a file there that matches no preset is reported
  and skipped.

## R-13 · macOS, part two: system-wide sound through Apple's audio tap (P6b stages 2–3)

**Status: Approved 2026-12-08 (D42):** you chose the audio tap over R-7's driver.

**1. Concept.**

- **The door.** A Core Audio process tap (macOS 14.2 and later) replaces R-7's HAL
  driver (M2). The tap takes every app's sound to the default output, with SkyEQ's own
  sound left out so it never hears itself. While SkyEQ reads it, the sound is muted at
  the output.
- **The stream.** The tap and the real output form a private aggregate device, which
  no other app sees. Its audio callback hands each block to the same Rust chain as on
  Linux, which plays the result on that output.
- **Off, quitting or a crash** end the tap, and the apps play straight to the output
  again at once. Nothing is installed, and the default output is never changed behind
  your back.
- **Following the output.** The new crate `skyeq-backend-coreaudio` looks at the outputs
  five times a second:
  - The tap moves when the default output changes.
  - Picking an output in SkyEQ makes it the default, as Sound settings does.
  - Each output keeps its own sound, as on Linux.
  - An output at another rate than the chain makes the window start SkyEQ's output
    again at that rate. A rate SkyEQ does not play at is said, and System-wide turns
    off.
- **Listen and Measure** play through Apple's output unit, which converts the rate.
  Listen uses its own chain, because SkyEQ's sound is left out of the tap. Measure
  records the microphone through the same unit; macOS cannot record an output's
  monitor.
- **Code.** The Core Audio calls are one Objective-C file, compiled by the command-line
  tools' clang (D37). The class that describes a tap exists only in Objective-C. Rust
  reaches the file through a few C functions; all `unsafe` is in one module.

**2. Why.**

- No install, no admin password, and no restart of the audio service.
- The volume keys stay on the real output.
- A crash can never leave the Mac silent.
- The tap runs on the output's own clock, and Apple corrects drift. A driver runs on
  an invented clock that has to be matched to the output.

**3. Reliable and predictable.**

- The tap is Apple's API.
- It is muted only while SkyEQ reads it, so SkyEQ stopping in any way gives the sound
  back.
- SkyEQ's own process is left out by its Core Audio process id. If that id cannot be
  read, the tap is refused rather than risk a feedback loop.
- If macOS has not allowed SkyEQ to hear the apps (System Audio Recording), the tap
  gives silence. If it gives only silence for 3 seconds while another app plays, in its
  first 12 seconds, System-wide turns off and says where to allow it.
- The audio callback does no allocation and takes no lock. It converts the output's
  layout (mono, stereo, more channels, separate buffers) to and from interleaved
  stereo.
- Tests cover:
  - the kinds of output;
  - the supported rates;
  - every listed output read back whole.

**4. Beyond other EQs.** eqMac and SoundSource need a driver installed with your
password. SkyEQ needs none, and its sound on the Mac is the same tested chain, bit for
bit, as on Linux.

**5. Open.**

- Start at login on the Mac (stage 4, a LaunchAgent).
- A soak test on this Mac.

## R-14 · Louder and fuller on small speakers: Preamp with Lift, Max boost, Bass

**Status: Approved 2026-12-08 (D43).**

**1. Concept.**

- **Preamp, one dial from −12 to +12 dB,** in the bottom bar of every editor.
  Double-click sets it back to 0.
  - **Below 0** it is the sound's preamp, as before: plain gain before the EQ, kept
    with the sound and in your presets. It is undoable.
  - **Above 0** it is **Lift**, a new stage just before Protect. Lift is not plain
    gain:
    1. It measures the music's level over 50 ms (mean square, both channels
       together).
    2. Quiet music is raised by the full Lift. Louder music is raised less, so that
       its level after Lift stays at or below −14 dBFS. The true-peak limiter then
       has almost nothing to do: no bursting, no squashing.
    3. Below −55 dBFS nothing is raised: hiss, room noise and the silence between
       tracks stay where they were.
    4. The gain falls within 20 ms and rises over 400 ms, so it never clicks or
       pumps.
  - Lift is kept per output: more for the laptop's speakers, none on headphones.
- **Max boost per output, from +6 to +12 dB,** in the menu's Output section. Protect's
  boost ceiling holds every curve to it. +6 dB stays the start for an output that was
  never set.
- **Bass, a switch per output,** in the menu's Output section: SkyEQ's virtual bass
  (card R-6) on its own, without a simulation. It adds the 2nd to 4th harmonics of
  what lies below the speaker's floor (measured, or its class's typical one: 150 Hz
  for laptop speakers). You hear bass the speaker cannot play, and nothing is taken
  away. It is offered only where the output has a floor.

**2. Why.** Measured on a MacBook Air with a +12 dB bass curve: the bass played at
+6 dB, because Protect's ceiling lowered the whole curve by 6 dB. The speaker plays
almost nothing below about 150 Hz anyway, so most of that boost only used up
headroom.

**3. Reliable and predictable.**

- Protect is unchanged and always last. Its true-peak ceiling (−1 dBTP), long-term
  guard and sanitizer hold whatever Lift and Max boost do.
- Max boost cannot pass Protect's own limit (+12 dB).
- Lift at 0 is the identity: not one sample changes.
- Bypass turns Lift and Bass off with the EQ, for an honest before and after.

**4. Not included.** No loudness maximiser, no multiband compression, and no change
to presets' files: Lift, Max boost and Bass are the output's, not the preset's.

## R-15 · Bass: a slider of its own that stacks on top of the EQ

**1. What.** A **Bass** slider in the bottom bar, from 0 to 10, beside the Preamp. It is
the output's, kept with its Lift and Max boost, and it replaces R-14's Bass switch.

- **It stacks on the EQ and never touches it.** Bass is its own stage, right after the
  EQ: EQ → Bass → layers → Lift → Protect. Moving it never moves a band, and moving a
  band never moves it. Its boost is not counted by Max boost, so raising Bass never
  lowers the rest of the sound.
- **A shelf.** Each step is +1 dB of a low shelf at the output's bass corner: 100 Hz,
  or 1.5 × the speaker's floor where that is higher (225 Hz on a laptop's speakers,
  where the shelf lifts the low notes the speaker *can* play).
- **Harmonics where the speaker stops.** On an output with a floor of 60 Hz or more
  (a laptop's speakers, a sound bar), each step also adds 10 % of SkyEQ's virtual bass
  (R-6), up to 100 % at 10: you hear the bass below the floor.
- **No bursting, no booming.** Bass watches the level of the bass it is given. Quiet
  bass gets the whole boost; bass that is already loud gets less, so the bass after it
  stays at or below −10 dBFS. Nothing below −60 dBFS is raised. The boost falls in
  50 ms and rises over 400 ms, gliding across each chunk.

**2. Why.** Asked for: "a separate option which can be adjusted by user using a
slider … extra bass only stacks on top, not influence or interfere in the eq sliders",
as on Sony's app. The EQ shapes the sound, and Bass adds to whatever it hands on.

**3. Reliable and predictable.**

- Bass at 0 is the identity: not one sample changes.
- Protect is unchanged and always last: the true-peak ceiling, the long-term guard and
  the sanitizer hold whatever Bass does.
- Bypass turns Bass off with the EQ and Lift.
- An output's Bass switch from R-14, if it was on, becomes Bass 5.

**4. Not included.** No cut (Bass starts at 0), no Bass in presets' files, and no
change to the EQ, its bands or its boost ceiling.

## R-16 · Windows, part two: system-wide sound through an APO (P7b)

**1. What.** SkyEQ processes every app's sound on Windows 10 and 11, as Equalizer APO
does, with the same engine as Linux and the Mac.

- **The APO** (`SkyEqApo.dll`): a small C++ COM object that Windows' audio engine
  (`audiodg.exe`) loads as each output's endpoint effect. It hands every block to
  SkyEQ's C ABI (R-5). If the output already had an endpoint effect (a driver's), the
  APO runs it first, so the driver's processing stays.
- **Settings:** the APO creates a shared block, `Global\SkyEQ.Params`: a sequence
  number, an on/off flag and one `skyeq_params`. The window writes each new sound
  there. A control thread in each APO reads it every 20 ms and calls
  `skyeq_set_params`; the audio thread only calls `skyeq_process`.
- **The C ABI, version 2,** also carries Bass (R-15) and Lift (R-14).
- **Install:** `install-apo.cmd`, run once as administrator, registers the APO and puts
  it on every active output, keeping each output's original effect, so
  `uninstall-apo.cmd` puts it back. It turns on audio enhancements for those outputs,
  allows unsigned effects (`DisableProtectedAudioDG`) and restarts Windows Audio.
- **The window:** System-wide on Windows means the APO is installed; off makes it pass
  the sound through untouched. Without the APO, the window says how to install it.

**2. Why.** Asked for: Windows "does not capture the output". An APO is the only way to
process every app's sound without a kernel driver.

**3. Reliable and predictable.** Formats other than 32-bit float stereo pass through
untouched. The APO never allocates or blocks on the audio thread. Every C ABI call is
panic-safe (R-5). Uninstall restores each output's original effect.

**4. Not included yet.** Listen and Measure on Windows, picking outputs in SkyEQ on
Windows, start at login, and a signed APO.

## Card R-17 · Windows sets itself up, every failure is said, and SkyEQ recovers by itself

**Asked for** (D47): Windows still showed "No output"; every failure must be shown with its
reason; no installer on any system; a full audit; a list of what is missing.

**1. The concept.** You unpack the folder and open SkyEQ. The first time System-wide is on,
SkyEQ adds its audio effect to Windows by itself, behind one Windows question (Yes or No).
Whatever keeps it from working is said in a banner: the step, and Windows' own reason.

**2. Why it is done this way.**

- *Where the effect sits.* 1.1 used the endpoint slot, which Windows did not load on the
  test machines. It is now a **mode effect**, which hears every app mixed together.
- *A driver's own effects* run first, inside SkyEQ's, in their order. Beside them, SkyEQ
  was left out on Windows Server 2025 when one of them did not start. SkyEQ leaves out
  only the one that fails.
- *The registry.* Windows refuses ordinary administrator writes to an output's effect
  settings. The set-up uses the backup and restore right, which administrators have.
- *One question, not none.* Changing audio settings for the whole computer needs an
  administrator, and only Windows may ask.

**3. Why it is reliable.**

- Every value SkyEQ changes is stored beside it. **Remove from Windows** in the menu gives
  each output exactly what it had, and 1.1's leftovers are undone.
- The effect listens for SkyEQ's sign of life. If SkyEQ ends without a word, the sound
  passes untouched 3 seconds later, with a 20 ms fade.
- Sound that did not start, or stopped, is started again every 5 seconds: the Windows Audio
  service, PipeWire, or an output that was being changed.
- A Bluetooth headset in a call no longer turns System-wide off on the Mac: SkyEQ waits.
- Only one SkyEQ runs. Opening it again shows the window of the first.
- A changed sound is kept 2 seconds after the last change, not only on quitting.
- Every change is tested with a tone through Windows' own audio engine on Windows Server
  2022 and 2025, and the packaged app is opened there as a person would open it.

**4. Edge over other equalizers.** Nothing to install or configure per output, and a reason
in plain words when it does not work.

**5. Not included yet.** A signed effect, and everything in
[the gap list](11_gap_list.md). Not tested on a Windows 10 or 11 PC with a real sound card.

## Card R-18 · Every slider works up to +12 dB, and your presets can be removed

**1. What.**

- **Sliders reach +12 dB and work all the way**, on every output. Until now an output
  allowed +6 dB unless you raised its Max boost. A slider past that turned **the whole
  sound** down by the rest: 5.5 dB for one slider at +12.
- **Max boost is gone** (it was R-14's). There is nothing to find and raise.
- **The low bass of a speaker is spared.** Below 150 Hz on a laptop's speakers, 80 Hz on
  a sound bar or an output SkyEQ does not know, and 50 Hz on desktop speakers, the sliders
  stop at +6 dB, as before. The panel marks the area. Headphones have none.
- **A preset past the limit is held, band by band**, on the output that has the limit. The
  rest keeps its level, and the preset keeps its own values for outputs that allow them.
- **Parametric** filters add up, so their sum can still pass the limit. SkyEQ then turns
  the sound down, as before, and the panel says by how much.
- **Remove** beside each of your presets, in the menu. It asks once, then deletes the file
  and its kept original. Built-in presets have no Remove. If you are hearing the preset, its
  sound plays on, unsaved.

**2. Why.** Asked for: "why the EQ dial is given above 6 when nothing above that works…
sound becomes lesser", "if you provide higher range than current EQ apps, it better work",
"I hope you do not [damage] the speakers", and "provide option to remove the existing user
saved preset (not the ones already available)".

**3. Safe for the speaker.**

- Protect is unchanged and always last. No slider sends a peak above −1 dBTP, which any
  loud song already reaches, and the long-term guard still limits the average level.
- A small speaker cannot play the lowest notes; a boost there only moves its cone further.
  That is the part that stays at +6 dB.
- A measured correction is still held to +6 dB.

**4. Measured.** Noise with a drum beat, 90 seconds, at −18, −12 and −9 dBFS, with five
groups of sliders raised (15 cases): never quieter than flat. The test `louder.rs` keeps it
so on loud noise, for 24 cases: at worst −0.02 dB, and no sample passes −1 dBFS.

**5. Not included yet.** On music already at full level, a big bass boost leaves the limiter
no room: the bass grows, but on each beat the rest dips (item 34 in
[the gap list](11_gap_list.md)).

## Approval log

| Card | Status | Date |
|---|---|---|
| UI-1 Readable grid and numbers | **Approved** | 2026-12-07 |
| UI-2 Spaced handles | **Approved** | 2026-12-07 |
| UI-3 Minimal layout, features in the menu | **Approved** | 2026-12-07 |
| P1-1 Workspace, layers and lints | **Approved** | 2026-12-07 |
| P1-2 Units and numbers | **Approved** | 2026-12-07 |
| P1-3 Filter design and realization | **Approved** | 2026-12-07 |
| P1-4 Real-time contract | **Approved** | 2026-12-07 |
| P1-5 Protect, always on | **Approved** | 2026-12-07 |
| P1-6 Layouts and graphic solver | **Approved** | 2026-12-07 |
| P1-7 Presets, device profiles and simulations | **Approved** | 2026-12-07 |
| P1-8 Backend boundary and C ABI | **Approved** | 2026-12-07 |
| P1-9 App layer: commands, undo, activity log | **Approved** | 2026-12-07 |
| UI-4 Menu-bar and tray icon (D20) | **Approved** | 2026-12-07 |
| P1-4a Crossfade law and placement (correction) | **Approved** | 2026-12-07 |
| **Phase 1 exit: declarations approved** | **Done** | 2026-12-07 |
| R-1 One living app, growing each phase (D21) | **Approved** (D22) | 2026-12-07 |
| P1-4b Denormal protection without the CPU mode (correction) | **Approved** (D24) | 2026-12-07 |
| R-2 Version 0.3, and one approval per version | **Approved** (D28) | 2026-12-07 |
| R-3 Version 0.4, system-wide on Linux | **Approved** (D31) | 2026-12-07 |
| R-4 Version 0.5, the complete window | **Self-approved** (D34), for your review; built 2026-12-08 | 2026-12-07 |
| R-5 Windows, part one: the C ABI (P7a) | **Self-approved** (D34), for your review; built 2026-12-08 | 2026-12-08 |
| R-6 Simulations that sound, and sweep measurement, part one (P9a) | **Self-approved** (D34), for your review; built 2026-12-08 | 2026-12-08 |
| R-7 macOS (P6) and iOS (P8): the plan, and what is built here first | **Self-approved** (D34), for your review; built 2026-12-08 | 2026-12-08 |
| R-8 Measurement, part two: correction and the loopback self-test | **Self-approved** (D34), for your review; built 2026-12-08 | 2026-12-08 |
| R-9 Measurement, part three: the microphone and the Measure screen | **Self-approved** (D34), for your review; built 2026-12-08 | 2026-12-08 |
| R-10 macOS, part one: one result on every system, and the window on the Mac | **Approved** (D38) | 2026-12-08 |
| R-11 The app icon and the tray glyph, per system | **Approved** (D40) | 2026-12-08 |
| R-12 Presets you can overwrite with one way back; a simpler window | **Approved** (D41) | 2026-12-08 |
| R-13 macOS, part two: system-wide sound through Apple's audio tap | **Approved** (D42) | 2026-12-08 |
| R-14 Louder and fuller on small speakers: Preamp with Lift, Max boost, Bass | **Approved** (D43) | 2026-12-08 |
| R-15 Bass: a slider of its own that stacks on top of the EQ | **Approved** (D44) | 2026-12-08 |
| R-16 Windows, part two: system-wide sound through an APO | **Approved** (D45) | 2026-12-09 |
| R-17 Windows sets itself up, every failure is said, SkyEQ recovers by itself | **Approved** (D47) | 2026-12-23 |
| R-18 Every slider works up to +12 dB, and your presets can be removed | **Asked for** (D48); replaces R-14's Max boost | 2026-12-23 |
