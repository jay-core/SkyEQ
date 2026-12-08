# SkyEQ — Design Prototype

A clickable **design prototype** of the SkyEQ window, in Qt Quick (QML), in a minimal design
*similar to* the Manifest file manager's (D17). It runs on mock data: there is no audio
engine behind it. The layout follows the approved concept cards UI-1, UI-2 and UI-3
(`docs/09_concept_cards.md`).
It exists so the layout, handles and interactions can be seen and judged before Phase 1.

It is **not product code** (docs/06 ADR-002). The product UI will be rebuilt from the
declarations in docs/07, with the Rust engine behind it.

## Run it

Needs Qt 6 with the `qml` tool (Qt Quick, no extra modules).

```bash
cd ~/Desktop/SkyEQ/design/qml && qml -I . main.qml
```

Render every screenshot offscreen into `design/shots/`:

```bash
cd ~/Desktop/SkyEQ/design/qml && QT_QPA_PLATFORM=offscreen qml -I . main.qml -- --shots=../shots
```

Add `--only=04` to render one shot. The plan is in `qml/shots.js`.

## Try these

| Do | What happens |
|---|---|
| Drag a handle | adjusts that band; the whole column is the hit area |
| Hold **Shift** while dragging | fine mode, 0.01 dB steps, the tag says "fine" |
| Drag across empty panel space | draws: every band you cross takes the pointer's level |
| Double-click a column | resets that band to 0 dB |
| Wheel over a column | ±0.1 dB (Shift: ±0.01 dB) |
| Region chips (panel's top line: All, Low, Body, Presence, Air) | link a region's bands; dragging one moves all |
| Title row: Simple · Graphic 12 · Graphic 31 · Parametric · Spectrum | the five editors, on one instrument frame |
| Title row: ‹ › | previous / next preset |
| **Menu** (the three lines beside SKYEQ) or the output name | outputs, sound chain, presets, device health, theme, more |
| Parametric: drag a node / wheel / double-click / Delete | frequency and gain / Q / add a filter / remove it |
| Spectrum: LOG / LIN | log or linear frequency axis |
| **←/→** · **↑/↓** (Shift ±1, Alt ±0.01) · **0** | choose band · nudge ±0.1 dB · reset band |
| **Ctrl+1…5** · **B** · **X** · **F** | editors · bypass · A/B · focus mode (full list in docs/07 §6) |
| Menu → Theme | 12 colour presets, accent and region colours |
| **Escape** | closes the theme drawer, then the menu, then focus mode |

## What is real and what is mock

| Real (computed live) | Mock |
|---|---|
| Response curves: analog bell, shelf, pass and notch formulas | the analyzer (a slow random walk) |
| Graphic-EQ band solver: damped, 30 fixed iterations, deterministic | loudness, true peak, correlation numbers |
| Shown accuracy: worst error at band centres and midpoints | the output level meters and CPU figure |
| Auto preamp (−peak of the curve) | Save / Save as (no files are written) |
| | the Measure and Library screens, and the menu's ↗ links |

The solver's shown accuracy is honest for its simple method (Club preset ±1.50 dB on 31 bands,
±1.34 dB on 12). The product solver (docs/01 C5, E2b) does better.

## Files

```
design/
├── README.md            this file
├── shots/               rendered screenshots (01–14 screens and menu, 20–25 colour presets)
└── qml/
    ├── main.qml         window, layout, keyboard shortcuts, screenshot runner
    ├── shots.js         the screenshot plan
    └── SkyEQ/           the module (qmldir lists every type)
```

### Components taken from Manifest

| Origin | Files |
|---|---|
| **Copied unchanged** | Txt, Cap, Mono, Btn, Rule, Ul, Nudge, Brackets, Hatch, Swatch, ToolTipLite, Ctl, Grow, Seg |
| **Adapted** | Theme (regions as categories, `panelAccent`, `handle`), ThemeDrawer (plain Flickable, "Region colours"), Wordmark ("SKYEQ"; its three lines are the menu button) |
| **New for SkyEQ** | Store (state and math), Header, StatusBar, MenuDrawer, OutputList, PresetList, DeviceHealth, Tag, BoxBtn, Field, PresetTitle, EqScreen, PanelFrame, DbScale, GraphicEditor, BandAxis, ParamEditor, SpectrumView, FreqAxis, SimpleEditor, MacroFader, ReadoutBar, SimulateScreen, SimCard |
| **Removed by UI-3** | Rail, Inspector (and its Band/Node/Meter/Simple parts), SignalBar, ChainStrip: their content moved to the menu, the title row and the readout line |

## Layout rules checked in the renders (also in docs/07 §4.7, §5, §5a)

1. **Grid and numbers (UI-1):** a line per band (decades stronger), a line per 3 dB (6 dB
   and 0 dB stronger), dB numbers outside the panel on both sides, one row of frequencies
   when bands are ≥ 38 px wide. Spectrum bars are translucent so the grid shows through.
2. **Spaced handles (UI-2):** handle = band width − gap (14 px on 31 bands, 24 px on 12),
   within fixed limits; the hit area is the whole column.
3. **Minimal layout (UI-3):** fixed-height regions (header, title row, axis, readout line,
   status bar); the panel takes the rest. Protect's status, Bypass, A/B and the output are
   always on screen.
4. Simple's faders and Simulate's rows share the space left, so they always fit.
5. Switching 31 ↔ 12 bands keeps the selection on the nearest band by frequency.
6. The mock solver is damped (0.7): plain iteration overshot on alternating ±12 dB curves
   (4.45 dB error); damped it reaches 0.25 dB.
