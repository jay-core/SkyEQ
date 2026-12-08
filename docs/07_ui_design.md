# SkyEQ — UI Design (concept and declarations)

Status: **Concept + declarations, revised 2026-12-07 for D15–D17 (concept cards UI-1, UI-2,
UI-3 in `09_concept_cards.md`, approved). A design prototype is in `design/qml/`.**
Design language: a *similar idea* to your **Manifest** design study, not a copy (D17):
Swiss grid, ink-and-bone colour with one signal accent, hairlines, no shadows, rounded cards
or gradients, a black instrument panel, one motion curve. SkyEQ is more minimal: no corner
brackets, fewer capital labels, a 32 px title.

## 1. Concept

An equalizer is an **instrument**, so the window is almost all one large black instrument
panel. Its handles sit on the same axis as the response they produce. Everything used only
now and then (outputs, presets, the sound chain, device-health details, theme, settings)
lives in **one hamburger menu** (UI-3). What must always be in reach stays on screen: the
tabs, the output, Bypass, A/B, Protect's status and the achieved accuracy.

Five ideas carry the design:

1. **One axis.** Band columns, the frequency axis and the response curve share one
   log-frequency x-axis. Handles sit *on* the graph, and the achieved curve passes through
   them. Accuracy is shown by alignment, not just by a number.
2. **Large targets.** A band's hit area is its **whole column**, top to bottom. The visible
   handle is large too, and **spaced** (UI-2): handle = band width − a fixed gap, so on 31
   bands it is 12–24 × 44 px with at least 14 px between handles, and on 12 bands 32–48 ×
   56 px with at least 24 px between. Nothing that can be grabbed is shorter than 44 px.
3. **Coarse and fine with the same hand.** Drag for 0.1 dB steps, hold Shift for 0.01 dB.
   The wheel nudges one step. Typed values are always possible. A drag across empty panel
   space *draws* the curve over every band it crosses.
4. **Honest, readable instrument** (UI-1). Every band has its own line, every 3 dB has a
   line, and every line has a number outside the panel. The panel shows the achieved curve,
   the accuracy ("±0.42 dB"), and a hatched zone where the speaker physically cannot play.
5. **Same skin, twelve themes.** Manifest's twelve colour presets apply unchanged. Its four
   file categories become SkyEQ's four **frequency regions**: Low, Body, Presence, Air.

## 2. Grid and window

Baseline, type scale and motion follow Manifest. The window has fixed-height regions; the
instrument takes the rest (UI-3).

| Part | Size (1440 × 900 window) |
|---|---|
| Header | 57 px: menu button + wordmark, tabs, output, Bypass, A/B |
| Title row | 56 px: preset name (32 px), ‹ ›, editor tabs, Save |
| dB scale | 48 px on **each side** of the panel |
| Instrument panel | 1288 px wide → **41.5 px per band at 31 bands**, 107 px at 12 |
| Band axis | 36 px (one row) · 50 px (two rows, when bands < 38 px) · 58 px (12 bands, with gains) |
| Readout line | 72 px |
| Status bar | 41 px |
| Menu drawer | 420 px, slides in from the left over a scrim |
| Minimum window | 1180 × 720 → 33 px per band at 31 bands, handle gap still ≥ 14 px |
| Focus mode (`F`) | hides the title row and the readout line |

## 3. Screens

| Screen | Header tab | Content |
|---|---|---|
| **Equalizer** | `Equalizer` | Editor tabs in the title row: **Simple · Graphic 12 · Graphic 31 · Parametric · Spectrum** |
| **Simulate** | `Simulate` | The 12 sound-system simulations as cards, each with its curve |
| Measure | `Measure` | Sweep measurement and correction (later phase, declared only) |
| Library | `Library` | All presets, import and export (later phase, declared only) |

Overlays: **Menu drawer** (the hamburger), **Theme drawer** (from the menu), toast.

## 4. Parts and subparts (declarations)

Each part is one QML file. Properties and signals listed here are the part's contract. The
prototype implements them with mock data; the product binds them to `skyeq-app`
view-models.

### 4.1 Window chrome

| Part | Declares | Notes |
|---|---|---|
| `Header` | `tabs`, `currentTab`, `output`, `bypassed`, `abSlot`; signals `tabChosen(i)`, `menuToggled()`, `bypassToggled()`, `abChosen(slot)` | Menu button (the wordmark's three lines), tabs, `■ Laptop Speakers ↓` (opens the menu at Output), Bypass, A/B |
| `StatusBar` | `summary`, `hints`, `protect`, `engine` | Left: bands, accuracy, preamp. Middle: short hints, shown only if they fit. Right: **`■ Protect OK · limiter idle`** (always), output, rate, precision |

### 4.2 Menu drawer (UI-3: every feature beyond the EQ)

| Part | Declares | Notes |
|---|---|---|
| `MenuDrawer` | `open`; signal `closed()` | Slides in from the left; Escape or a click outside closes it. Never changes the sound — it only navigates |
| `OutputList` | `outputs: [{name, meta, live, level, preset}]`; signal `outputChosen(i)` | Name, live peak numeral (`dBFS peak`), meter bar, `BUILT-IN · 48 KHZ` |
| `SoundChain` | `stages: [{key, name, value, on}]`; signals `toggled(key)`, `opened(key)` | Preamp → EQ → Bass → Dynamics → Space → Stereo → Protect, each with an on/off square, its value, and ↗ to open it. **Protect cannot be switched off** |
| `PresetList` | `presets: [{name, kind, meta}]`, `current`; signals `presetChosen(i)`, `presetPinned(i, output)` | Kind tags `SIM` · `STD` · `USER`. Drag a preset onto an output to pin it |
| `DeviceHealth` | `floorHz`, `limiter`, `maxBoostDb`, `longTerm` | Speaker floor, peak limiter, max boost, long-term level bar (docs/08 §4) |
| `MoreList` | `items: [{label, note}]` | Theme · Measure and correct · Import and export · Keyboard shortcuts · Settings · About |

### 4.3 Equalizer screen

| Part | Declares | Notes |
|---|---|---|
| `PresetTitle` | `kind`, `name`, `dirty`, `layout`; signals `presetStepped(±1)`, `layoutChosen(name)`, `save()` | Kind in small mono, name 32 px bold, ‹ › to step presets, editor tabs, **Save** (filled when unsaved) |
| `RegionChips` | `regions: [All, Low, Body, Presence, Air]`, `active`; signal `regionChosen(name)` | In the **panel's top line**, next to what they affect. Choosing a region links its bands |
| **`EqPanel`** | `bands: [{f, gain}]`, `selected`, `group: [int]`, `range` (12 / 24 dB), `floorHz`, `achieved: [point]`, `accuracyDb`, `spectrum: [real]`; signals `gainChanged(i, dB)`, `bandSelected(i)`, `drawn([i, dB])` | Black instrument: grid (§5a), analyzer bars, achieved curve, speaker-floor hatch, cursor readout. Top line: region chips left, `Achieved ±x dB · ±12 dB · log` right |
| `BandHandle` | `gain`, `width`, `selected`, `grouped` | Bone body, ink centre notch. Selected: accent fill + value tag above. Width from UI-2's formula |
| `DbScale` | `frame`, `side` | dB numbers outside the panel, one per 3 dB line, both sides (§5a) |
| `BandAxis` | `bands`, `selected` | Region strip, a tick per band, frequency per band in one row when bands ≥ 38 px; selected label inverted; gains under them on 12 bands |
| `ReadoutBar` | follows the editor | Graphic: `22/31 ■ Presence · 2.51 kHz · +1.7 dB · solved · error · Q` + steppers `−1 −0.1 +0.1 +1` and Reset. Parametric: filter number, type buttons, frequency, gain, Q steppers. Spectrum: LUFS (short-term, momentary, integrated), true peak, correlation. Simple: the four filters the macros wrote |

### 4.4 Centre — Simple layout

| Part | Declares | Notes |
|---|---|---|
| `MacroFader` | `label`, `value`, `min`, `max`, `unit`, `explain`; signal `moved(v)` | Full-width horizontal fader, **64 px handle**, a huge light numeral on the right, one plain-words line ("Lifts 60–250 Hz") |
| `MacroSet` | `faders: [Bass, Warmth, Clarity, Air, Space]` | Each macro writes a curve that the solver renders on the real bands. Switching back to 31 Band shows exactly what Simple did |
| layout rule | — | A response panel on top (34 % of the height, 160–240 px); the five faders **share the remaining height equally** (minimum 56 px each), so they always fit above the readout line |

### 4.5 Inspector → readout line (UI-3)

The right inspector card is removed. Its content moved to `ReadoutBar` (§4.3), the Device
health block to the menu (§4.2), and Save / Revert to the title row. `SimulationLayers`
(Voicing · Bass extension · Dynamics · Space · Stereo) opens from the menu's Sound chain.

### 4.6 Simulate screen

| Part | Declares | Notes |
|---|---|---|
| `SimCard` | `name`, `tags`, `curve`, `floorNote`, `current`; signal `apply()` | Black HUD mini-panel with the curve, name, tags `HALL · 2.0 S · WIDE`, **Apply ↗** |
| layout rule | — | 32 px title like the Equalizer. 4 × 3 grid; the three rows **share the height below the description**, so the grid always fits. Cards have a hairline edge (accent when playing); the curve stays above the axis labels |

### 4.7 Behaviour rules found in the prototype renders (2026-12-07)

1. Switching between 31 and 12 bands keeps the selection on the **nearest band by
   frequency** (log distance) and rebuilds the region group; no index may point past the end.
2. The preset description ends 32 px before the region chips (or the numeral when chips are
   hidden); numbers keep their units on one line.
3. The menu's active-preset mark sits in the gutter, so names keep their full width.
4. Every number shown has its unit next to it (the output's live level reads `dBFS peak`).
5. The status bar's hints follow the screen and editor, and are hidden when they would
   touch either side of the bar.
6. Presses in the panel's top line go to the chips and labels there, never to a band.
7. Spectrum bars are translucent (42 %) so the grid stays readable through them.

## 5. The handle in detail

| Gesture | Effect | Resolution |
|---|---|---|
| Press anywhere in a band's column | selects the band; the handle jumps to the pointer | — |
| Vertical drag | sets the gain | 0.1 dB steps |
| Shift + drag | fine | 0.01 dB steps, 10× less travel per dB |
| Drag across empty panel space | **draw**: every band crossed takes the pointer's gain | 0.1 dB |
| Wheel / trackpad on a column | ±0.1 dB per notch (Shift ±0.01); trackpad pixel-precise | — |
| Double-click | reset the band to 0 dB | — |
| Region chip, then drag one handle | moves every band in the region by the same amount | — |
| Click on the gain numeral in the readout line | type an exact value | 0.01 dB |

Travel: the panel's height spans the range. At 900 px window height, ±12 dB covers 546 px,
so 1 dB ≈ 23 px and one 0.1 dB step ≈ 2.3 px. In fine mode, one 0.01 dB step ≈ 2.3 px as
well, because travel per dB grows tenfold.

**Spacing (UI-2).** `handleWidth = clamp(bandWidth − gap, min, max)`: 31 bands gap 14,
12–24 px; 12 bands gap 24, 32–48 px. At 1440 px: 24 px handles 17 px apart (31), 48 px
handles 59 px apart (12). The hit area is the whole column regardless.

## 5a. Grid and numbers (UI-1, D15)

| Element | Rule |
|---|---|
| Band lines | one per band, full panel height, 17 % white; 100 Hz, 1 kHz, 10 kHz at 34 % |
| Free-axis lines (Parametric, Spectrum) | 1-2-5 per decade: decades 34 %, 2 and 5 at 17 %, others 7 % |
| dB lines | every 3 dB at 10 %, every 6 dB at 22 %, 0 dB at 62 % (Spectrum: every 6 dBFS, 12 dBFS stronger) |
| dB numbers | `DbScale`, outside the panel on both sides, one per line; ±6/±12 brighter, 0 bold; unit above |
| Frequency numbers | 11 px mono at near-full contrast, a tick per line, one row when bands ≥ 38 px wide; selected inverted |
| Source of truth | every line, number and handle uses the panel's `xOfF` / `yOf`, so they cannot drift apart |

## 6. Keyboard

| Key | Action |
|---|---|
| `←` `→` | previous / next band |
| `↑` `↓` | ±0.1 dB · with `Shift` ±1 dB · with `Alt` ±0.01 dB |
| `0` | reset the selected band |
| `Ctrl+0` | flatten all bands (undoable) |
| `Ctrl+Z` / `Ctrl+Shift+Z` | undo / redo |
| `Ctrl+1` – `Ctrl+4` | Simple · 12 Band · 31 Band · Parametric |
| `Ctrl+K` | Open the menu at Presets (planned; not in the prototype) |
| `Ctrl+S` | save preset |
| `B` | bypass (click-free crossfade) |
| `X` | switch A / B |
| `F` | focus mode (hide the title row and the readout line) |
| `Esc` | close the top overlay, then leave focus mode |

On macOS the shortcuts use ⌘, through Qt's `StandardKey` and Manifest's `Theme.mod`.

## 7. Colour and themes

- Manifest's twelve presets, unchanged. The accent is still for **selection and focus only**:
  the selected handle, the live output's meter, the current preset marker and focus rings.
- The instrument panel stays black in every preset, as Manifest's media viewers do.
- Region colours (Low, Body, Presence, Air) come from each preset's four category colours.
  They appear only as small squares (region dots, chips, axis ticks), never as large fills.

## 8. States the design must cover

Default (31 bands) · 12 bands · Simple · band dragging with readout · drawing across bands ·
region group selected · fine mode · bypassed (the curve greys, the panel shows `BYPASSED`) ·
A/B on slot B · unsaved changes (dot on the title, Save enabled) · no live output
("Nothing is playing to SkyEQ" with **Choose output ↗**) · output disconnected · limiter
active · physical-limit hatch · theme drawer · every preset light and dark · reduced motion.

## 9. What is OS-specific in the UI

Nothing in the QML except through Qt's abstractions: the ⌘/Ctrl glyph, standard shortcuts.
The tray (Windows, Linux) and menu-bar (macOS) quick panels are separate small shells in
`packaging/<os>` that reuse the same QML components.
