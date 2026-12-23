# SkyEQ progress

One entry per app version (card R-1). Each entry says what you can try, what is measured,
and what is not there yet. Run it with `tools/run.sh`.

## SkyEQ 1.2 · R-18 Every slider works up to +12 dB (2026-12-23, card R-18, D48)

**Why a slider above +6 made everything quieter.** Each output had a Max boost of +6 dB. A
slider past it turned the whole sound down by the rest: 2.7 dB at +9, 5.5 dB at +12.

- **Sliders work up to +12 dB** on every output, and the Max boost setting is gone.
- **A speaker's low bass stays at +6 dB**: below 150 Hz on a laptop, 80 Hz on a sound bar
  or an unknown output, 50 Hz on desktop speakers. The panel marks it.
- **Presets past the limit** no longer turn the sound down: only the bands past it are held.
- **Parametric** says when its filters add up past the limit, and by how much it turns the
  sound down.
- **Remove** in the menu deletes a preset of yours, after asking once.

**Measured.** In all 15 combinations of music level and sliders tried over 90 seconds, a
raised slider never made the music quieter. A test (`louder.rs`) repeats this on loud music
for 24 combinations: at worst −0.02 dB, and no sample passes −1 dBFS.

**Not there yet.** On music already at full level, the rest dips on each beat when the bass
is raised a lot.

## SkyEQ 1.2 · R-17 Windows sets itself up, and SkyEQ recovers by itself (2026-12-23, card R-17, D47)

**Why Windows was silent.** 1.1 attached its effect where Windows did not load it (the
endpoint slot), the effect refused the way Windows creates it, and the window never heard
which output plays. All three are fixed.

**Built.**

- **No installer.** Open SkyEQ and turn on System-wide: it adds its effect behind one
  Windows question. **Remove from Windows** in the menu takes everything back.
- **A banner** says what keeps SkyEQ from the output: the step, and the system's reason.
- **A driver's own effects** keep running, inside SkyEQ's, one or a whole list.

**The audit: found and fixed.**

- Opening SkyEQ twice started two, which fought over the sound. The second now shows the
  first one's window.
- If the window crashed on Windows, its effect went on. It now lets go after 3 seconds.
- System-wide sound that failed to start, or stopped, never came back. SkyEQ now tries
  again every 5 seconds.
- On the Mac, a Bluetooth call or one failed try while the output changed turned
  System-wide off. SkyEQ now waits.
- A crash or power cut lost the output's sound. It is now kept 2 seconds after a change.
- The Windows effect switched on and off without a fade.
- Presets named like a Windows device (`AUX`, `COM1`) or with long non-Latin names could
  not be saved. A dot in an imported file's name cut the name short.
- A settings file that could not be read was silently replaced by the defaults.
- Some messages showed programmer's text.
- The Windows zip left out Microsoft's C++ runtime, so SkyEQ could not open on a PC
  without it. It is now inside.
- The window was larger than a small screen. It now fits the one it opens on.

**Not verified.** Windows 10 or 11 on a PC with a real sound card, and Windows' own
question there. What is missing is in [the gap list](../docs/11_gap_list.md).

## P7b · R-16 Windows system-wide sound (2026-12-09, card R-16, D45)

**Built.**

- **SkyEqApo.dll**, an endpoint effect that Windows' audio engine runs on every output,
  with SkyEQ's chain through the C ABI. An output's own endpoint effect runs first.
- **install-apo.cmd / uninstall-apo.cmd**: register the APO on every output, or restore
  each output's own effects.
- **The window** sends each sound to the APO through `Global\SkyEQ.Params`; System-wide
  off passes the sound through untouched.
- **C ABI version 2** carries Bass and Lift.

**Not verified yet.** Sound on a real Windows PC.

## SkyEQ 1.1 · R-15 Bass slider (2026-12-08, card R-15, D44)

**Built.**

- **Bass** in the bottom bar, 0 to 10, kept per output. Its own stage after the EQ: it
  never moves a band, and Max boost does not count it. A level-aware low shelf (100 Hz,
  or 1.5 × a speaker's floor), plus virtual bass below a laptop's or sound bar's floor.
  Loud bass gets less, so it does not burst; rumble below −60 dBFS is left alone.
- **Preamp** is a slider with − and +, and works with System-wide off.
- Fixed: the bottom bar could not reach the engine (a missing import).

**Measured.** Bass's tests: the whole boost on quiet bass, none on loud bass, treble
or rumble, and not one sample changed at 0. 191 tests pass on the Mac.

## R-14 — Preamp with Lift, Max boost and Bass per output (2026-12-08, card R-14, D43)

**Built.**

- **Preamp** in the bottom bar: drag it, scroll it, double-click for 0.
  - From −12 to 0 dB it is the sound's preamp (undoable).
  - From 0 to +12 dB it is **Lift**: quiet music is raised, louder music less, so it
    stays at or below −14 dBFS. Nothing below −55 dBFS is raised.
- **Max boost** (+6 to +12 dB) and **Bass** (virtual bass below the speaker's floor) in
  the menu's Output section. They are kept for each output, with its Lift.
- Graphic → Parametric → Graphic gives back the exact bands and the ±12 dB scale.
- On the Mac:
  - ⌘Q, the Dock's Quit and logging out quit SkyEQ.
  - A tap opened before you allowed it is opened again.
  - Debug builds optimise the chain, so they no longer glitch.

**Measured.**

- Lift's tests pass: the full Lift on quiet music, none on loud music or noise, and
  not one sample changed at 0.
- 184 tests pass on the Mac.

## P6b-2/3 — system-wide sound on the Mac, through Apple's audio tap (2026-12-08, card R-13, D42)

**Built.** On macOS 14.2 and later, System-wide equalises every app's sound on the
default output, with nothing installed.

- The first time, macOS asks to let SkyEQ "record this computer's audio". SkyEQ reads
  the sound only to process it.
- SkyEQ follows the default output. Picking an output in SkyEQ makes it the default.
  Each output keeps its own sound.
- Off, quitting or a crash give the apps' sound back at once. The volume keys stay on
  your output.
- Listen and Measure play on the Mac. Measure uses the microphone.
- Not yet: start at login on the Mac (stage 4).

| Check | Target | Measured | |
|---|---|---|---|
| Kinds of output, supported rates | as Sound settings says them; 44.1 to 192 kHz | as expected | pass |
| This Mac's outputs | each read back whole: id, UID, name, rate; SkyEQ's own never listed | as expected | pass |
| The permission | macOS asks for SkyEQ (not Terminal) to hear the apps | tccd log: `kTCCServiceAudioCapture` for `io.github.jay-core.skyeq.dev` | pass |
| Your listening test | the EQ heard on every app | waiting for you | — |

## 1.0 — overwrite presets with one way back; Save leads to Presets; a simpler window (2026-12-08, card R-12, D41)

**Done.**

- **Overwrite any preset.** Save, then give a name that is already a preset (built-in or
  yours). Before you press Enter, the hint says which preset it saves over. Overwrite as
  often as you like.
- **One restore.** Each preset keeps one original:
  - a built-in preset as SkyEQ ships it;
  - one of yours as it was before its first overwrite.

  Its row says **edited** and has **Restore**, which brings the original back and loads
  it. The versions in between are not kept.
- **Save leads to Presets.** Save and Ctrl+S open the menu with Presets at the top and
  the name field ready, filled with the preset you are on.
- **Simpler.**
  - The menu reads Presets, Output, Listen, Settings. Sound chain, Device health and
    Activity are under **Details**, closed at first.
  - The readout shows band, frequency and gain.
  - The status line names only the system-wide state and what plays.
  - The version shown is the app's own, 1.0.

| Check | Target | Measured | |
|---|---|---|---|
| Yours: many overwrites, one restore | the first version comes back; a second restore is refused; the next overwrite keeps the original again | as expected, also after reopening | pass |
| Built-in: overwrite and restore | your edit replaces it in the list and the tray; restore gives the shipped preset; save as still refuses its name | as expected, also after reopening | pass |
| The window | the field opens on top of the menu, filled, with the save-over hint; the edited row shows Restore | shots `21-save-over`, `22-edited` | pass |

## P9b-2b — pick the output in SkyEQ (2026-12-08, approved by you)

**Done.** The output name at the top of the window (the "↓") now opens a list of every
real output on each of its ports. On this laptop that is Speaker, Headphones and three
HDMI outputs. The one playing is marked, and ports with nothing connected are greyed
out.

- **Picking one** switches the sound card to that port and sends SkyEQ there, which is
  what picking it in Settings does. The port is kept across restarts, as Settings keeps
  it. That output's own sound comes back.
- **With System-wide on,** SkyEQ stays the default output while you switch, so apps never
  play around it, not even for a moment. Turning it off or quitting gives back the output
  you picked last.
- **With System-wide off,** the output you pick becomes your default output.
- SkyEQ never sends to a virtual output (another EQ, a recorder) and never to a port with
  nothing connected. A test SkyEQ never switches anything.

| Check | Target | Measured | |
|---|---|---|---|
| The list, from a model laptop | each real output on each port, playing one marked, nothing-connected ones last | ids, labels, kinds, marks and order as expected; the playing one has the identity its sound is kept by | pass |
| A pick | switches the port only when it is not active; refuses nothing-connected, virtual or unknown ones | as expected | pass |
| The routing rules | on: SkyEQ stays the default and gives back the pick; off: the pick becomes the default | as expected | pass |
| The port message | the port's index and profile device, kept across restarts | read back from the serialized message | pass |
| This PC, live, read only | every real output listed | all 4 outputs listed; default untouched | pass |
| The window | the list renders | shot `20-output-list`: Speaker, Headphones (playing), 3 HDMI not connected | pass |
| `tools/check.sh` | everything | all checks passed | pass |

## P9b-2a — handles at ±12 dB drawn whole (2026-12-08, from your screenshot)

**Fixed:** in the 12- and 31-band editors, a band at +12 dB pushed its handle into the
All / Low / Body / Presence / Air row, and cut its value tag in half at the panel's top
edge. A band at −12 dB ran past the bottom edge.

- The plot now keeps room for half a handle under the region row and at the bottom. The
  plot is 30 px shorter in 12-band and 18 px shorter in 31-band.
- The value tag moves below the handle when there is no room above it.
- The dB scale, the grid and dragging follow the new plot edges, so every gain still sits
  on its own grid line.
- The Simple and Parametric editors keep their size.

| Check | Target | Measured | |
|---|---|---|---|
| A band at +12 dB, 12- and 31-band | the handle clears the region row; the tag reads in full | new shots `18-g12-edges` and `19-g31-edges`: handle whole, tag below it | pass |
| A band at −12 dB | the handle is drawn whole | both shots: whole, tag above it | pass |
| The other screens | unchanged | Simple, Parametric, tray panel, Simulate and Measure pixel-identical to before | pass |
| `tools/check.sh` | everything | all checks passed | pass |

## P9b-2 — the microphone and the Measure screen (2026-12-08, card R-9, self-approved under D34)

**Done: all four stages.** SkyEQ measures your speakers with your microphone, and
corrects them for that output only.

- **Try it:** the Measure tab, beside Simulate.
  1. Put the mic where you listen, set a moderate volume and press Measure.
  2. Three sweeps play straight to the output, around SkyEQ, for about 17 s, at
     −18 dBFS.
  3. The result shows three curves: what was measured, the correction, and what you
     will hear.
  4. Apply keeps the correction for that output only, and plays it on every editor.
     "Remove correction" takes it away.
- **Capture** (`skyeq-backend-pipewire::record`): the default input, an input, or an
  output's monitor, held at unity.
- **The run and the reading** (`skyeq-app::measuring`):
  - 4 s of silence for the noise floor, then three 3 s sweeps, each with 1 s for the
    room's tail;
  - each arrival is found from the impulse peak, so any latency up to 1 s works;
  - the three sweeps are averaged in power, smoothed to a 12th of an octave;
  - it is refused, with the reason, when it is too quiet (under 20 dB above the
    noise), too loud (clipping at −1 dBFS), or not repeatable (sweeps more than 3 dB
    apart).
- **Kept per output** (`skyeq-app::corrections`): one SkyEQ preset file per output, in
  the config folder's `corrections`. It is read again when that output comes back.
- **Fixed:** when its window failed to load, the app waited forever with no window. It
  now exits with status 1, so the screenshot run fails at once instead of hanging.
- **Tidied:** 13 copied blocks found by the clean-code check are now shared. The
  changes:
  - `Report::quiet`, `FilterKind::ALL` and `BandSpec::try_new` are in the core crate;
  - each editor's and filter kind's key and name are in one table (`window::EDITORS`,
    `window::KINDS`);
  - one runner serves both PipeWire streams;
  - one writer serves both per-output folders.

  Nothing changes in what you hear or see: all 17 screenshots are identical, pixel for
  pixel.

| Check | Target | Measured | |
|---|---|---|---|
| Reading, a simulated speaker, 0.23 s late, in a quiet room | within ±0.5 dB of the truth | within the bound; latency found to 1 ms; margin over 40 dB; sweeps under 0.5 dB apart | pass |
| Refusals | each fires on its own case | a noisy room is too quiet; 8× gain is too loud; halving the level at the third sweep is not repeatable; silence and a short recording are refused | pass |
| A short clap during a sweep | not refused, barely moved | sweeps under 1 dB apart | pass |
| Live capture through PipeWire, silent | a sweep reads 0 dB within 0.1 dB | +0.031 dB worst, 40 Hz–16 kHz | pass |
| The window | every state renders, the Measure screen with a result | 17 shots, no QML error; `progress/p9b/17-measure.png`, a simulated built-in speaker | pass |
| A window that cannot load | the app stops with an error | exit status 1 at once, with Qt's reason | pass |
| `tools/check.sh` | everything | all checks passed | pass |

**Not there yet (P9b-3):**
- picking an input, and a separate level check before the run;
- phone-as-mic.

## P9b-1 — correction from a measurement, and the loopback self-test (2026-12-08, card R-8, self-approved under D34)

**Done: all four stages.** A measured response now becomes the device's correction, and
SkyEQ's own path is measured through PipeWire by the same method.

- **Correction** (`skyeq-engine::correct`):
  - the measurement minus the target, levelled from 200 Hz to 2 kHz;
  - held within the device's limits: boost at most its maximum, cut at most 12 dB;
  - faded out below the device's floor (40 Hz if unknown) and above 16 kHz;
  - fitted as at most 8 bells, so it plays the same in the graphic editors and in
    Parametric.
- **Fixed:** with a device correction, switching a graphic curve to Parametric played
  the correction twice (and needed 39 filters, more than the chain holds). The bells are
  now solved for your curve alone.
- **Closed loop** (`crates/skyeq-app/tests/closed_loop.rs`): a simulated speaker is
  measured, corrected, played through SkyEQ's real effect and the speaker, and measured
  again.
- **Loopback self-test** (`loopback` in the PipeWire system tests, run by hand, silent):
  a sweep through SkyEQ's test sink, the chain with a known curve, and a test output
  that plays nothing.

| Check | Target | Measured | |
|---|---|---|---|
| Fit, a speaker made flat | within ±0.5 dB, 60 Hz–12 kHz | 0.18 dB worst (a 180 Hz peak, a 2 kHz bell, a high shelf) | pass |
| Fit, a speaker made to a target curve | within ±0.5 dB | 0.07 dB worst | pass |
| Bounded | at most +6 dB into a −20 dB dip, at most −12 dB on an +18 dB peak | +5.89 dB at most; the deepest cut between −12.05 and −11 dB (the test's bounds) | pass |
| Floor | nothing below a 150 Hz floor | within the test's ±1 dB at 75 Hz and below | pass |
| Closed loop, graphic (31 bands) | flat within ±1 dB, 60 Hz–12 kHz | speaker alone 5.54 dB off; with SkyEQ 0.75 dB off at worst | pass |
| Closed loop, Parametric | flat within ±1 dB | 0.40 dB off at worst | pass |
| Live through PipeWire | the curve within ±0.5 dB, 40 Hz–16 kHz | +0.009 dB worst, absolute level included (test bound 0.1 dB) | pass |
| `tools/check.sh` | everything | all checks passed | pass |

**Not there yet (P9b-2):**
- the microphone capture;
- the Measure screen;
- phone-as-mic.

## P6a / P8a — macOS and iOS, prepared on this PC (2026-12-08, card R-7, self-approved under D34)

The Mac and the iPhone need Apple hardware and Xcode. What they will run is built and
checked here first.

- **The plan (R-7):**
  - **macOS:** a loopback HAL driver with no DSP. The app runs the same Rust chain
    between it and the real device, as on Linux, with process taps as a spike.
  - **iOS:** the same Qt app with its player on your own iPhone. System-wide (the Media
    Device Extension) only if Apple ever grants the capability.
- **The C ABI carries the simulation layers** (`skyeq_layers` in `skyeq_params`). The
  Windows APO and the iOS extension will play a simulation's bass, dynamics and stereo
  image, not just its tone. All zero is off, and it is still version 1 (unreleased).
- **Apple builds:** the static library for both Macs and the iPhone, every
  `tools/check.sh` run.

| Check | Target | Measured | |
|---|---|---|---|
| Same sound as `Live`, layers on | the C ABI equals `Live` sample for sample, every layer on | equal bit for bit over 40 blocks | pass |
| Bad layers refused | each bad value refused; the sound playing stays | 10 Hz corner, NaN amount, 300 % dynamics, stereo mode 3, −1 %: each refused | pass |
| From C | the new struct read the same from C | width 0 % plays a left-only tone in both ears alike (within 10⁻⁶); bad mode and corner refused | pass |
| Real-time, layers on | no allocation in process or set params | 0 over 2 000 blocks and 20 new settings | pass |
| Same bits everywhere (the P8 exit, as a test) | one hash for a fixed input at 48 kHz | `0x60d2_99d6_2920_3c0d`, the same in debug, release and native-CPU builds | pass here; to run on a Mac, an iPhone and Windows |
| Apple builds | `aarch64-apple-darwin`, `x86_64-apple-darwin`, `aarch64-apple-ios` export the 6 functions | all three | pass |

**Not there yet:**
- **P6b (needs a Mac):** the loopback driver, `skyeq-backend-coreaudio`, the Qt app on
  macOS, install and uninstall, the soak test, the taps spike.
- **P8b (needs a Mac and an iPhone):** the Qt app with its player; the same-bits test on
  the phone.

## P9a — simulations that sound, and sweep measurement (2026-12-08, card R-6, self-approved under D34)

**Done: all five stages.** Before this, a simulation played only its tone. Now its low
end, dynamics and stereo image play too, shaped by the output you play on. Measurement
has its method; the microphone and the Measure screen come in P9b.

- **Four layers** (`skyeq-core::layers`). Each half of the chain runs them after its EQ,
  and Protect stays last.
  - **Virtual bass:** harmonics 2, 3 and 4 of what lies below the speaker's floor. They
    come from Chebyshev polynomials of the envelope-normalised low band, so each is
    exact for a tone and fixed in level whatever the input level.
  - **Dynamics:** soft knee from −20 dBFS, up to 2:1, 10 ms attack, 150 ms release,
    stereo-linked. Its make-up gain returns its own reduction at −12 dBFS, at most 6 dB.
  - **Width:** speakers, 0–200 %. Widening touches only the side above 150 Hz.
  - **Crossfeed:** headphones. The low side (under 700 Hz) is fed across, and a centred
    sound passes exactly.
- **Per output** (`skyeq-engine::render::layers_for`):
  - Virtual bass plays only where the simulated system reaches lower than the output.
    Its corner is the output's floor: measured if known, else typical for its class
    (built-in speakers 150 Hz, sound bar 80 Hz, speakers 50 Hz). Protect's floor guard
    is unchanged.
  - On headphones a simulation of speakers becomes crossfeed, unless it narrows the
    image (the telephone stays mono).
  - Space waits for v2.
- **A layer change always crossfades** (50 ms), even if the edit asked for a glide. A
  change asked for during a fade gets a fade of its own afterwards.
- **The sound remembers its simulation:**
  - editing the curve keeps the layers, and Flat removes them;
  - saving as yours keeps them, in the preset file;
  - each output's own sound keeps them.
- **Simulate screen:** each card says what plays on this output, for example "Bass below
  150 Hz by harmonics · Dynamics 75 % · Space in v2" (the physical-limit line of C11).
- **Sweep measurement** (`skyeq-engine::measure`):
  - the exponential sine sweep (Farina) with fades;
  - deconvolution by spectral division, with a raised-cosine band taper;
  - a window that keeps the linear response and leaves the harmonic distortion out;
  - the response in dB at any frequencies, smoothed to a fraction of an octave.

| Check | Target | Measured | |
|---|---|---|---|
| Off is exact | all layers off: the chain is its EQ then Protect, sample for sample | equal bit for bit over 60 chunks of noise | pass |
| Virtual bass | 40 Hz in → 80, 120, 160 Hz out, nothing between; a 1 kHz tone untouched | the three harmonics present, 60/100/140/180 Hz below 10⁻⁶; 1 kHz changed by < 10⁻⁴ | pass |
| Dynamics | static curve within 0.25 dB; attack and release within 10 % | six levels from −40 to −3 dBFS within 0.25 dB; 10 ms and 150 ms within 10 % | pass |
| Width | 0 % is mono; 200 % adds no side bass | L = R bit for bit at 0 %; at 200 % side within 0.3 dB of +6.02 dB at 2 kHz, within 1 dB of unchanged at 40 Hz; a centred sound passes exactly | pass |
| Crossfeed | mono keeps its level; lows reach the other ear, highs do not | mono passes bit for bit; 100 Hz reaches the other ear between −12 and −9 dB (designed −10.5), 8 kHz below −30 dB | pass |
| Silence | every layer on, silence in → silence out | exactly 0 | pass |
| A layer change | always a crossfade; one asked for mid-fade gets its own fade after | both | pass |
| Cost | every layer on, stereo, 48 kHz | 0.47 % of one core (the whole chain: 1.72 %) | pass |
| Latency | unchanged | 111 frames (2.3 ms) at 48 kHz | pass |
| Measurement, the P9 exit number | a known EQ through noise within ±0.5 dB, 40 Hz–16 kHz, repeatable over five noise seeds within ±0.5 dB | worst error 0.048 dB, worst spread ±0.009 dB | pass |
| Measurement, loopback | the sweep recorded straight reads 0 dB | within 0.05 dB, 40 Hz–16 kHz | pass |
| Measurement, distortion | a clipping speaker does not bend the measured response | shape within 0.5 dB, the harmonics windowed out | pass |

Shot: `progress/p9a/simulate.png` (built-in speakers).

**Try it:** `tools/run.sh`, open Simulate, play music, and apply Club Sound System, then
Studio Monitor, then Telephone. On the laptop's speakers the bass harmonics are the
clearest difference. On headphones, crossfeed brings the image forward from inside your
head.

**Not there yet (P9b):**
- recording the microphone (PipeWire capture);
- the Measure screen, and writing the correction into the device profile;
- phone-as-mic;
- the loopback self-test (C13);
- the blind A/B panel, the exit's listening half, which needs you.

Space, and crosstalk cancellation or HRTF, are v2.

## P7a — Windows, part one: the C ABI (2026-12-08, card R-5, self-approved under D34)

Windows plays every app through SkyEQ with an APO: a small C++ shell, loaded by the
Windows audio engine, that hands each block to SkyEQ's C ABI. P7a builds and checks that
ABI on this PC. The shell, the installer and the first load test need a Windows 11 PC
(P7b).

- **Six C functions** (`include/skyeq.h`): version, create, set params, process,
  latency, destroy. They run the same `Live` chain as Linux, so Windows plays the same
  sound, with Protect always on.
- **Two halves:** settings are checked and sealed on the control thread, and reach the
  audio thread through the same wait-free cell Linux uses.

| Check | Target | Measured | |
|---|---|---|---|
| Same sound as Linux | a block through the C ABI equals the same block through `Live` | equal bit for bit over 40 blocks of noise through a 4-filter curve | pass |
| Bad input changes nothing | each refusal has its own code; the sound playing stays | null pointers, wrong version, 5 bad formats, 9 bad parameters: each refused, nothing sealed | pass |
| Never unwinds into the host | a panic stops at the boundary; the block comes back as it went in; audio then passes through | `Panicked`, block unchanged, later blocks untouched | pass |
| Real-time | no allocation in process or set params | 0 allocations over 2 000 blocks and 20 new settings (counting allocator) | pass |
| From C | `include/skyeq.h` compiled with `-Wall -Wextra -Werror`, linked to the static library | a 1 kHz tone reads −12.00 dB through a −12 dB bell; refusals as specified | pass |
| Built for Windows | static library for `x86_64-pc-windows-gnu` and `-msvc` exports the 6 functions | both, checked by `tools/check.sh` every run | pass |

**Not there yet (P7b, needs a Windows 11 PC):**
- the APO shell;
- the installer, with repair after driver updates;
- whether `audiodg` loads an unsigned APO;
- the soak test;
- the Qt app on Windows.

The unit tests have not run on Windows itself: running them under Wine needs a MinGW
linker and Wine. Neither is on this PC, and installing them needs sudo.

## 0.5 — the complete window (2026-12-08, card R-4, self-approved under D34)

**Done: all six stages.** The window, themes and keys, the five editors and the analyzer,
history and A/B, the tray, and the Simulate screen.
The design prototype is now the product window, bound to the app layer: QML only draws,
formats and rounds; every number comes from Rust.

- **Window:** header (Equalizer · Simulate, System-wide, output, Bypass, A/B), title row
  (preset, ‹ ›, editor tabs, Undo/Redo, Save), readout line, status bar, focus mode (F).
  Menu (Ctrl+K): output and its meter, Listen, the sound chain, presets (Save as, Import,
  Export), device health, the activity log (click a line to return to it), theme, keys.
- **Five editors:** Simple (five faders; Space waits for P9 and says so), Graphic 12,
  Graphic 31 (regions link: a drag moves the whole region), Parametric (add with a
  double-click, drag, wheel for Q, type, Delete) and Spectrum.
- **Analyzer (choice A):** SkyEQ's own FFT, 4096 points, Hann, third-octave bands before
  and after the chain, held peaks; short-term loudness (BS.1770), true peak (4×) and
  correlation. The audio thread hands each frame to the window through a lock-free ring
  and does nothing more; when the window does not read, the ring drops.
- **Keys:** the whole map of docs/07 §6 (←→, ↑↓ with Shift/Alt, 0, Ctrl+0, Ctrl+Z,
  Ctrl+Shift+Z/Ctrl+Y, Ctrl+1–5, Ctrl+K, Ctrl+S, B, X, F, Delete, Esc).
- **Themes:** the twelve presets, accent and region colours, density, reduced motion.

| Exit number (R-4) | Target | Measured | |
|---|---|---|---|
| The window never blocks the sound | tone smooth while the window's thread is stalled 2 s | 0 glitches, 0 dropouts, largest departure −149.9 dBFS; the tap filled (8 192 frames) and dropped | pass |
| Undo is exact | 1 000 random edits undone to the start and redone, equal field by field | equal both ways (gains, draws, filters, macros, editors, bypass, A/B, flatten) | pass |
| Analyzer: FFT | equals a direct DFT within 10⁻⁹ | equal (4 096 points) | pass |
| Analyzer: band level | −20 dBFS tone at each band centre reads −20 ± 0.5 dB | worst 0.029 dB at 48 kHz, 0.005 dB at 44.1 kHz, all 31 bands | pass |
| Analyzer: meters | BS.1770 reference reads −3.01 LUFS; true peak between samples within 0.2 dB | −3.01 ± 0.05 LUFS; true peak within 0.2 dB at 1, 5, 12 and 15 kHz | pass |
| The UI side is quick | every model after an edit under 2 ms (31 bands, release) | 0.05 ms at the 99th percentile (panel 0.03, window 0.07 with a 1 500-line log) | pass |
| Every state renders | the states of docs/07 §8, offscreen | 16 shots with the tray panel and Simulate, no QML error (`tools/run.sh --shots DIR`) | pass |

- The render after an edit (the minimax solver) is unchanged from 0.3: 11.7 ms median,
  16.5 ms at the 99th percentile, against its own 16 ms frame target (card P1-6).
- The Spectrum shot shows a real reading: 2 s of pink noise run through the sound in
  memory, with no audio device, by the same analyzer.

![Graphic 31](0.5/01-default-31.png)
![Spectrum](0.5/05-spectrum.png)

All 16 states are in `progress/0.5/`.

**Found and fixed on the way:**
- The selection now follows the layout: switching 31 → 12 bands (or undo, A/B, a preset)
  keeps it on the nearest band; it stayed on an index the new layout did not have.
- Refusals read as plain words ("Parametric holds 31 filters at most: remove one first"),
  not as Rust names.
- The window's model keeps only the 60 newest log lines (the menu shows 60). It used to
  carry the whole log, up to 10 000 lines, and mark undone ones by a linear search per
  line, so long sessions would have slowed every edit.

**Changes to Phase 1 declarations made in 0.5** (each one small, and needed to build what
was asked):
- `skyeq-engine`: new module `analyzer` (`Fft`, `Analyzer`, `Reading`, `Frame`).
- `skyeq-app`: `listen::Effect` hands each frame to a tap (`TAP_SLOTS`, `TAP_BLOCK`,
  `Feed::tapped`); `window` module (`WindowModel`, plain-words text, `refusal`,
  `LOG_SHOWN`); `Session::band_command` (a linked region moves together); a drag's edits
  fold into one log line; the selection is carried between layouts.
- `skyeq-qt`: `EqPanel` is a QML singleton with a JSON `view` and an `analysis` property,
  and invokables for editors, filters, macros, regions and the log.
- `skyeq-app`, tray (UI-4): `TrayWatch` (new), `Route` replaces
  `Result<Command, AppAction>` in `Resolve`, `TrayContext`, `Notices::new`, and keys and
  words for the icon and the close outcome. `ProtectStatus::of(report)` and `line()`.
  `Settings` gains the tray settings and the one-time notice (schema 2, which still reads
  schema 1).
- `skyeq-engine`: `builtin::simulations()`. `skyeq-app`: `Library::simulations()`.
- `skyeq-qt`: tray properties (`trayState`, `tooltip`, `protectLine`, `showIcon`,
  `keepRunning`, `startAtLogin`), the `alert` signal, `simulations`, and `poll(shown)`.
  Modules `tray` and `login`.

**Stage 3, history and A/B:** no new code was needed, and one new check was added. A
returned log line gives exactly the state right after that edit, is one undo away, and
redoes: 200 random returns over 300 random edits, field by field. With the 1 000-edit
undo check (which includes A/B and bypass), history is covered both ways.

**Stage 4, the tray (card UI-4):**
- **Icon:** a monochrome glyph with three states. Filled is on, outline is bypassed, and
  a dot is a fault. The state comes from the audio thread's reports, not from the window.
  Bypassed shows once the bypassed sound is heard. The fault dot stays a minute after a
  pass-through, and while the output is lost. The tooltip reads, for example,
  "SkyEQ · Club · On · Protect idle".
- **Click → panel** (320 × 268): on/off, preset ‹ name ›, output, the Protect line,
  Open SkyEQ, Quit. Esc or a click outside closes it.
- **Right-click → menu** with the same items.
- **Closing the window** keeps SkyEQ running in the tray, and the first time ever a
  notice says so. With no tray (or the icon turned off) it minimises instead, so SkyEQ is
  never running with nothing on screen. Quit (panel, menu, Ctrl+Q) stops it, and sound
  goes straight to the device.
- **Faults and a lost output** raise a notification, at most once a minute.
- **Menu → Settings:** Show icon in the tray (on), Closing the window keeps SkyEQ running
  (on), Start at login, in the tray (off). Start at login writes or removes one file,
  `~/.config/autostart/skyeq.desktop`.
- **While hidden,** the window reads only what the icon needs, 4 times a second. No
  analyzer, no meters.
- Tested: the close rule, bypass-when-heard, the fault minute and the notice rate,
  output loss, the one-time notice, Protect's deepest stage, ‹ › wrapping, settings
  (schema 2 reads schema 1), and the autostart entry (written, escaped, removed). Shot
  15 is the panel.

![Tray panel](0.5/15-tray-panel.png)

**Stage 5, Simulate:** the twelve sound-system simulations of docs/04 §3 (Studio Monitor
… Telephone) are cards. Each card shows its voicing's curve (computed in Rust, sent once)
and three tags. Click a card and its voicing plays through the EQ, through the same
command as a preset, so it is logged and undoable. The card playing is marked. A
simulation's other layers (bass extension, dynamics, space, stereo) are stored with it,
and are covered by tests for valid values and a file round trip. Their sound processing
is P9, and the screen says so plainly. Voicings that boost more than +6 dB (the club's
sub, the car's cabin gain) are held by Protect's boost ceiling, like any curve.

![Simulate](0.5/16-simulate.png)

**Not there yet:**
- The simulations' bass extension, dynamics, space and stereo (P9).
- Choosing the output from the window or the tray: SkyEQ follows the default output.
- Windows, macOS and iOS: their tray, start at login and system-wide paths come with
  P7, P6 and P8.

**Try it:** `tools/run.sh`. Ctrl+K opens the menu, and **Simulate** is in the header.
Close the window and SkyEQ stays in the tray; click the icon for the panel.

**Listening test for 0.5** (yours: SkyEQ cannot hear your speakers):
1. Play music with System-wide on. Open Spectrum (Ctrl+5): the bars should move with the
   music, and "after" should follow the curve you set.
2. Close the window: the music should go on through SkyEQ, and the tray icon should
   appear. Click it, press Bypass in the panel, then On again. The music should change at
   once, with no click.
3. In the panel, step presets with ‹ ›, then reopen the window: Ctrl+Z should undo each
   step.
4. In Simulate, try Club Sound System, then Telephone: you should hear the sub and the
   narrow phone band. Concert Hall and the other room presets have only their tone so far.
5. Quit from the tray: the music should keep playing, unprocessed.

## 0.4 — system-wide on Linux (2026-12-08, card R-3)

**Done:** all five stages. Every exit number passes but one: CPU is about 0.2% of a core
over the 2% target, accepted (D33). The 1-hour soak passed side by side with `EasyEffects`
once SkyEQ's audio thread ran real-time. The listening test below is yours.

Stage 1 of 5 done: the SkyEQ output and the stream to your device, with silent live tests
(`cargo test -p skyeq-backend-pipewire -- --ignored --test-threads 1`).

| Exit test (R-3) | Measured |
|---|---|
| Same samples as the offline chain (< −120 dBFS) | identical, bit for bit (difference 0) over 1 s of noise through a stateful effect; 0 dropouts |
| A crash moves apps back within 1 s | 95–264 ms over 4 runs |
| Never feeds itself | told to send to its own sink, SkyEQ is linked nowhere |
| Silent, never touches your default | test outputs are null sinks; test streams use `node.dont-reconnect`, so they end instead of moving to your speakers |

What the live tests found and fixed:

- **Half the buffers were lost.** SkyEQ's two streams lacked `node.group` and
  `PW_STREAM_FLAG_ASYNC`, which PipeWire's own loopback uses; every other buffer was
  dropped inside PipeWire. Both added; the path is now exact.
- **Dropouts were not counted** when the sink's buffers were given back unplayed. They are now,
  and PipeWire's once-a-cycle request with no new input is no longer miscounted as one.
- **`WirePlumber` 0.4 ignores `state.restore-props = false` on a node** (it compares the text
  "false" with a boolean). So a remembered volume could land on SkyEQ's stream to your device,
  after the EQ and Protect, where a gain above 1 would undo Protect. That stream is now held at
  exactly unity: any volume or mute set on it is put back at once.
- **Test names are now fixed**, because `WirePlumber` remembers every node's volume by name;
  its memory of SkyEQ's tests stays a handful of entries.

Stage 2 (default output, following): the routing rules are pure and unit-tested (7 tests:
on/off, quitting, no configured default, following your pick, stepping back for another
virtual output, never fighting, a lost output). Taking and giving back the real default
cannot be tested silently: PipeWire drops writes to a metadata a client creates unless that
client implements it, which the safe binding cannot do, so no private stand-in exists. It is
checked in your listening test instead. SkyEQ moves its stream with `target.object` in the
default metadata, which `WirePlumber` 0.4.17 resolves by `node.name` (checked in its
`policy-node.lua`).

Stages 3–4 (outputs and the window): SkyEQ's output starts with the window at the graph's
own rate (read from PipeWire's `settings` metadata, 48 kHz here), so nothing is resampled
on its way through. The Listen row gains **System-wide · on/off** and the output the sound
goes to, named by kind ("Built-in speakers · Speaker" on this laptop). The switch is kept in
`~/.config/skyeq/settings.toml`. When the sound moves to another output, the old output's
sound is kept in `~/.config/skyeq/outputs/`, the new output's Protect values apply, and its
own sound comes back if it has played before (an `OutputSound` command, so undo covers it).
Listen now plays dry into SkyEQ's output, so you hear exactly what your apps hear; it uses
its own chain only when that output cannot start. The meter shows SkyEQ's dropouts first;
the status line shows the switch, the rate and the chain latency (2.3 ms). Closing the
window keeps the current output's sound and gives your default output back.
- Found: Qt 6 closes the window on quit, so the screenshot run saved a sound for this
  laptop's speakers. `tools/run.sh --shot` now uses an empty settings folder, and my
  leftover folder was removed.

Stage 5 (measurements, silent, release build, i7-1165G7):

| Exit number | Target | Measured | |
|---|---|---|---|
| Added latency | ≤ one period (21.3 ms at 1024) | path 0 frames (3 runs, 5 pulses each); chain lookahead 111 frames = 2.3 ms | pass |
| CPU, chain | < 2% of one core, with the path | chain 1.88% on music-loud audio (2.15% with the limiter busy), was 4.9%; with the path about 2.2% | **miss by ~0.2, accepted (D33)** |
| Soak | 1 h, 0 dropouts | third run, with the real-time thread: 3 600 s, 172 815 248 frames, 0 glitches, 0 dropouts, largest departure from the expected signal −148.9 dBFS (rounding only). The first two runs each lost one cycle (628 s, 543 s) before the fix below | pass |

- Latency: one impulse goes two ways at once, straight to the test output and through
  SkyEQ, and the gap between the two arrivals is the added latency. Every pulse arrived in
  the same frame both ways, so SkyEQ adds only the chain's lookahead.
- CPU: two causes. Both halves of the chain run all the time, though the second is needed
  only while a change crossfades. Each filter waits on the one before it, one channel after
  the other, and Protect's peak finder sums 7 × 32 taps per sample in a single chain, after
  shifting 32 values.
- CPU work, every step proved to give the same output bit for bit by a new fingerprint
  test (`the_chain_sounds_as_it_did_bit_for_bit`: hot noise, crossfades, a glide, a
  crossfade arriving mid-fade, odd block sizes):

  | Step | One EQ half | Protect | Chain | As SkyEQ runs it |
  |---|---|---|---|---|
  | 0.3 | 1.77 | 1.29 | 4.67 | 4.91 |
  | The second half runs only while fading (its work was always discarded) | | | 2.8 | |
  | Both channels side by side in every filter | 0.97 | 1.22 | 2.2 | |
  | Peak finder: phases side by side, ring buffer instead of shifting | 0.98 | 0.91 | 1.94 | |
  | Protect's input filters side by side | ~1.0 | ~0.9 | ~1.9 | **2.05** |

  % of one core, release build, ±10% (the soak runs at the same time). With SkyEQ's path
  (about 0.3%) the total is about 2.35%: still over 2%.
- Then, as you chose: the limiter skips its peak check while no sample of the last 32 is
  loud enough to reach its threshold (threshold ÷ the interpolator's largest gain, with a
  10⁻⁹ margin, far above any rounding), so its answer, no reduction, is the same. NaN
  always takes the full path. A second fingerprint input swells from −34 to +3.5 dBFS so
  the limiter keeps starting and stopping; both fingerprints still match 0.3.
- Measured as SkyEQ runs it, after a warm-up, median of 5 runs of 60 s, boosted curve:
  **1.88%** on pink noise as loud as modern music (−14 dBFS RMS; 1.83–1.90), **2.15%** with
  the limiter busy (−6 dBFS RMS, down to −8.2 dB). With the path (about 0.3%, final figure
  from the soak) the total is about 2.2%: still over 2% by about 0.2.
- Soak, first run: one frame was lost or repeated somewhere between the test player, SkyEQ,
  the test output and its recorder, 628 s in; from there every sample was off by that one
  frame. SkyEQ's own counter saw no dropout, and the check cannot say where it happened or
  whether it happened again. The rerun counts each glitch separately, on SkyEQ's path and on
  `EasyEffects`' path at the same time: if both glitch together, the cause is the system.
- Soak, second run, side by side: at 543 s SkyEQ's output skipped one cycle (512 frames:
  its frame count fell 512 behind `EasyEffects`' for the rest of the run, and the tone
  jumped, −28.3 dBFS) while `EasyEffects`' output stayed smooth for 1 320 s. SkyEQ's counter
  saw nothing because the cycle was lost before SkyEQ's code ran: PipeWire's own counter
  showed one xrun on SkyEQ's sink. **Cause: SkyEQ's audio thread ran at normal priority**
  (`ps`: class TS), while `EasyEffects`' runs real-time (RR 20). On PipeWire 1.0 a client
  gets a real-time audio thread only if it loads `client-rt.conf`; the default
  `client.conf` does not, so on a busy system SkyEQ's thread was sometimes late by more
  than one 10.7 ms cycle. This was a real fault in the app, not only in the test: Listen
  and System-wide used the same connection. **Fixed:** every SkyEQ connection now loads
  `client-rt.conf` (and the default where a newer PipeWire has folded it into
  `client.conf`). New live test `the_audio_thread_runs_real_time`: every audio thread
  SkyEQ starts runs real-time (both did, RR, after the fix; all were TS before). The second
  run was stopped at 1 320 s, as its answer was known; the third runs with the fix.
- Soak, third run, first try: SkyEQ's side measured nothing (0 frames for 18 minutes), and
  two other live tests failed the same way. The fault was in the tests' own recorder, not in
  SkyEQ: the recorder asked to be linked to the test output right after creating it, before
  `WirePlumber` had set the output up, so `WirePlumber` found no target and ended it
  (PipeWire's log: "target not found"). The real-time connection made that race lose every
  time. The test output now waits until its ports exist before its recorder connects; all
  nine live tests pass again (the three `EasyEffects` comparisons included), and the soak
  was restarted.

**SkyEQ against `EasyEffects` 7.1.6** (card R-3 §4), both on this PC and the same PipeWire,
measured by the same code from what each one outputs
(`cargo test --release -p skyeq-backend-pipewire --lib -- --ignored --test-threads 1 --nocapture easyeffects`).
`EasyEffects` ran isolated: private settings in a temporary folder, no app processed, a
silent test input and output; every step checked that your default output and input were
unchanged and that nothing outside the test was linked to it. Its equalizer got the closest
band set it offers: 31 bells at SkyEQ's centres, one third-octave wide (Q 4.33), IIR.

| Measurement | SkyEQ | `EasyEffects` | Better |
|---|---|---|---|
| Curve shape error, all +12 (61 points: centres and midpoints) | 0.42 dB | 12.45 dB | SkyEQ |
| Curve shape error, smile | 0.33 dB | 4.22 dB | SkyEQ |
| Curve shape error, one band +12 | 0.44 dB | 2.77 dB | SkyEQ |
| Flat | 0.42 dB down at 20 Hz | exact | `EasyEffects` |
| Full-scale track, +12 dB on every band: true peak | −1.07 dBTP, nothing beyond full scale | +30.0 dBTP, 86% of samples beyond full scale | SkyEQ |
| The same with `EasyEffects`' limiter added (its defaults) | | +0.62 dBTP, no sample beyond full scale | SkyEQ |
| Added latency | 2.3 ms (Protect's lookahead) | 0 | `EasyEffects` |
| CPU, % of one core, 30 s of that track | about 2.1 (test process 2.77 minus 0.68 for the player and recorder alone) | 1.71 (1.84 with its limiter) | `EasyEffects` |
| Click when a preset changes (631 Hz tone, flat → one band +12 → flat) | −80.5 dBFS: none | −25.2 dBFS, nearly as loud as the tone | SkyEQ |
| Dropouts over 1 h (side by side, the same tone, 2026-12-08) | 0 glitches, 0 dropouts; output equal to the expected signal within −148.9 dBFS | 0 glitches; within −110.1 dBFS | both clean; SkyEQ closer to exact |

- Shape error is the worst error once the one level offset that fits best is taken out.
  SkyEQ also lowers the whole curve so no point boosts more than +6 dB (Protect's boost
  ceiling for an unknown device): −6.4 dB on all +12, −5.6 dB on one band +12. In
  `EasyEffects` the bells add up where they overlap: all +12 reaches about +33 dB in the
  middle (21 dB over what was asked), which is also why its true peak reaches +30 dBTP.
- `EasyEffects` wins on latency, on CPU by about 0.3% of a core, and on flat: SkyEQ's
  Protect takes 0.42 dB off at 20 Hz.
- Over the soak hour the test process (both players, SkyEQ and both checkers) used 3.65%
  of a core, `EasyEffects` 2.16% and the PipeWire daemon 1.54%. The first figure includes
  the test's own work, so it is not SkyEQ's alone; the 30 s row above separates them.

![0.4 panel](0.4-panel.png)

**Try it:** `tools/run.sh`, then **System-wide · off** to turn it on.

**Listening test for 0.4** (SkyEQ cannot hear your speakers, so these are yours):
1. Play music in your browser (YT Music), turn System-wide on and move a few bands: the
   music should follow at once, with no clicks. Turn it off: the music should go back to
   your output with no gap you notice.
2. With System-wide on, quit SkyEQ: the music should keep playing, unequalized.
3. Plug headphones in and out while it plays: SkyEQ should follow, and each output should
   keep its own sound (set a curve on each, switch back, and it returns).
4. The meter should keep showing **dropouts 0**.

**Not there yet:**
- The complete window: menu, Simple, Parametric and Spectrum editors, themes, tray. That
  is 0.5.
- Windows, macOS and iOS system-wide.

**Left on this PC by the tests:** `WirePlumber` remembers a volume for every stream it has
seen, so its file `~/.local/state/wireplumber/restore-stream` holds about 100 old SkyEQ
test entries (from before test names were fixed) and `EasyEffects`' own. They do nothing.
SkyEQ does not edit `WirePlumber`'s files. To remove them yourself:

```bash
systemctl --user stop wireplumber && sed -i '/skyeq_test_/d' ~/.local/state/wireplumber/restore-stream && systemctl --user start wireplumber
```

**Build warning, yours to fix if you like:** Rust warns that the gold linker is deprecated.
`qt-build-utils` picks gold because `lld` is not installed; `sudo apt install lld` makes it
use lld instead.

## 0.3 — accurate bands and presets (2026-12-07)

![0.3 panel](0.3-panel.png)

**Try it:** `tools/run.sh`

- **The curve you hear is the curve you set.** 0.3 uses the minimax solver (cards P1-6
  and R-2). It chooses each band's gain and width so that the sum of all the bands follows
  your curve. In 0.2 neighbouring bands simply added up. The top right still shows the
  honest worst-case error. With the screenshot's settings it reads ±0.17 dB.
- **Presets ▾** in the header holds:
  - **Built-in:** Flat, Bass boost, Bass cut, Treble boost, Treble cut, Vocal clarity,
    Loudness and Speech. Each is named by what it does.
  - **Yours.**
  - **Save as…:** type a name, then Enter. A name that is already used is refused, so
    nothing is ever overwritten.
  - **Import…** and **Export…**

  The button shows the loaded preset's name, with **•** once you change the sound.
  Applying a preset is one undo step.
- **Formats:**
  - SkyEQ's own `.skyeq.toml`, which is lossless.
  - Equalizer APO (`Preamp`, `Filter` and `GraphicEQ` lines), AutoEQ's `ParametricEQ.txt`
    and `GraphicEQ.txt`, and CSV.

  Export picks the format from the file name: `.txt` is Equalizer APO, `.skyeq.toml` is
  SkyEQ's own, and `.csv` is CSV (graphic curves only). Every reader is strict. A file
  SkyEQ cannot read exactly is refused, and the status line names the line or key and the
  reason. Nothing is guessed.
- **Preamp:** an imported preset's preamp (0 dB or below) is applied, and the status line
  shows it. Flat removes it.
- **Your presets' folder:** `~/.config/skyeq/presets/` (or `$XDG_CONFIG_HOME/skyeq/presets/`).
  Each one is a `.skyeq.toml` file, written atomically: a crash can never leave half a file.
  A file in the folder that cannot be read is reported in the status line at start and
  left alone.

**Measured.** "Worst error" is the largest gap between your curve and the achieved one,
between the lowest and highest band:

| 31 bands, worst error (dB) | 0.2 (naive) at 48 kHz | 0.3 at 48 kHz | 0.3 at 96 kHz |
|---|---|---|---|
| all bands +12 | 8.95 | **0.21** | **0.21** |
| smile (bass and treble up) | 3.33 | **0.17** | **0.10** |
| one band +12 | 2.67 | **0.46** | **0.46** |
| three random curves, ±12 | 3.58–5.55 | 0.70–1.56 | 0.70–1.02 |
| zigzag, ±12 on alternate bands | 5.52 | 2.53 | 0.70 |

On 12 bands, at 48 and 96 kHz:
- all bands +12: 0.24 and 0.22 dB;
- smile: 0.16 and 0.14 dB;
- one band +12: 0.51 dB at both rates;
- random curves: 0.69–1.54 and 0.61–0.71 dB;
- zigzag: 2.68 and 0.84 dB.

- **Targets met (card R-2):**
  - Smooth curves at 48 kHz are within 1.0 dB.
  - At 96 kHz they are within 0.5 dB, except a single +12 dB band on 12 bands, at
    0.51 dB. That exception is recorded, per your choice D29.
  - Random and zigzag curves are not smooth. A bell filter cannot rise 24 dB between two
    neighbouring bands, so those errors are larger, and the panel shows them as they are.
- **Same as the experiment:** all 14 E2b cases match the Python results to within
  0.0000001 dB. The target was 0.01 dB.
- **Unchanged results:** golden hashes of the solver's output, identical in debug and
  release builds, fail a test if any result changes.
- **Solve time (release, this PC, 4 widths in parallel):**
  - 31 bands: 11.7–12.1 ms median, and 14.8–16.5 ms worst over 15 runs per curve, with
    Chrome open.
  - 12 bands: 1.4 ms median, 2.1 ms worst.

  The median is well under the 16 ms target (one screen frame). The slowest runs can
  touch it, so on a busy PC one drag frame in many may be late. The sound is never
  affected: the audio thread never waits for the solver.
- **Built-in presets on graphic bands:** 0.07–0.20 dB from their curves, and peaks of at
  most +6 dB.
- **Tests:** core 38, engine 25 (+1 report run by hand), app 13 and window 2, all passing.
  Lints, docs, format, the OS-agnostic check, and builds for Windows, macOS and iOS also
  pass. The formats have round-trip and refusal tests. The library has tests for save,
  name clashes, import copies (" 2", " 3" …) and unreadable files.

**Nothing was downloaded for 0.3.** The TOML reader (`toml` 1.2.3) was already on this PC
and is built offline.

**Not there yet:**
- Hearing it yourself: your listening test of 0.3 (below).
- System-wide EQ: that is 0.4.
- The Parametric and Simple editors, the menu, device profiles.

**Listening test for 0.3:**
1. Play pink noise or your own WAV.
2. Step through the built-in presets. Each one should change the sound in the way its
   name says, without clicks.
3. Import an AutoEQ file for your headphones, then Export, then Import again: the sound
   should not change.

**Changes to Phase 1 declarations made in 0.3** (each one small, and needed to build what
was approved):
- `Preset.preamp` and `Sound.preamp`: the gain before the curve, at most 0 dB. Equalizer
  APO and AutoEQ files carry one.
- `CodecError::WrongType`: a key with a value of the wrong kind names its dotted path.
- `Probe` and `Coeffs::magnitude_db_at` in the core: the solver measures a filter at a
  prepared frequency, which is faster and gives the same numbers.
- Solver accuracy is measured between the lowest and highest band. That is where the bands
  can act; below and above it, no graphic EQ can follow a curve.
- Minimax tries 4 widths (0.8, 1.0, 1.3 and 1.6 × the band spacing), each on its own
  thread (your choices D29), and keeps the most accurate.
- `Sound::to_preset`: saving, exporting and playing all build a preset the same way.
- Debug builds compile the DSP crates optimised, so tests and `tools/run.sh` run at real
  speed.

## 0.2 — the real panel and Listen (2026-12-07)

![0.2 panel](0.2-panel.png)

**Try it:** `tools/run.sh`

- **The panel is real.** Every handle position, the curve and the numbers come from the Rust
  engine (`skyeq-engine` renders, `skyeq-core` designs the filters); the Qt layer only draws
  them and sends commands.
- **Moving a band:** drag a handle (Shift = 10× finer, 0.01 dB steps), drag across empty
  space to draw over several bands, mouse wheel ±0.1 dB, double-click = 0 dB.
  Keys: ←/→ select, ↑/↓ ±0.1 dB (Shift ±0.01), PgUp/PgDn ±1 dB, 0 resets the band.
- **12 / 31 bands:** switching keeps your curve exactly; 31 → 12 → 31 loses nothing.
- **A/B, Bypass, Flat.**
- **Undo / Redo** (Ctrl+Z, Ctrl+Shift+Z): exact, and **one drag = one undo step**.
- **Honest accuracy:** the top right shows how far the achieved curve is from what you set.
  0.2 uses the simple "slider = band gain" solver, so neighbouring bands add up: with the
  screenshot's settings the curve overshoots by up to 2.08 dB, and the panel says so. The
  minimax solver (card P1-6, measured 0.50 dB worst case) is the next step.
- **Protect is always on** (boost ceiling +6 dB for an unknown device, true-peak limiter at
  −1 dBTP); the status bar says so.
- **Listen:** ▶ Play (or Space) plays pink noise through the real chain and Protect; *Open
  WAV…* or dropping a file on the window plays your own file (looped). Every change you
  make is heard about 11 ms later (PipeWire asked for 512 frames per call). A/B, Bypass,
  Undo and band moves reach the sound through a glide or a crossfade, so they should not
  click: that is what to listen for. While playing, the
  second row shows the output peak, the limiter, the boost ceiling and the long-term level,
  plus any fault the audio thread caught. Sound plays only from SkyEQ's own window, as a
  stream called "SkyEQ Listen"; other apps are not touched.
- **WAV files Listen reads:** PCM 16/24/32-bit or float 32/64-bit, mono or stereo, at a rate
  SkyEQ supports, up to 10 minutes. Anything else is refused with the reason in the status
  bar.

**Measured (tests):** core 38+, engine 10, app 10 (4 new for Listen: WAV formats read, files
refused, pink-noise level, the player running the chain and taking a new sound) pass. A band gets exactly the gain you set at its centre
(test `the_target_is_exact_at_band_centres`). A refused command changes nothing, and a
command whose sound cannot be rendered is not committed. A real PipeWire stream (ignored
test, run by hand with silence) ran 1 s in 70 calls of at most 512 frames and stopped
cleanly.

**Fetched for 0.2 (your OK, D26):** the `pipewire` 0.10.1 binding and its dependencies,
24 crates, 1.2 MB, in the new crate `skyeq-backend-pipewire` (Linux only; the core crates
stay OS-agnostic).

**Not there yet:**
- Hearing it yourself: the tests used silence, so no sound was played on your speakers.
- The minimax solver, the Parametric and Simple editors, presets, the menu.

**Changes to Phase 1 declarations made in 0.2** (each one small, and needed to build what
was approved):
- `Command::Undo` / `Command::Redo` added. Undo now returns exactly to the state before
  the last change, including the first change of a session, which `Restore` could not
  express.
- `CommandError::Unsupported`: a command whose feature is not built yet is refused, not
  faked.
- `RenderError::Target` and `RenderError::NotParametric`: a bad points curve, or a points
  curve sent to the Parametric editor, is refused with its reason.
- `Command::SetEditor` keeps the curve as it is, instead of re-sampling it, so switching
  layouts loses nothing.
- `Render::render` takes one `Job` (preset, realization, device, rate, transition) instead
  of five arguments.
