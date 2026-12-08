# 10 · macOS: what to build for SkyEQ to work fully (P6b)

Written 2026-12-08 on the Linux PC, for the work on your Mac. It turns card R-7 (docs/09)
into the complete list of work, in order, each part with where it goes and how it is
checked. Rule D18 still holds: each stage below starts with its concept card, and
code follows your approval. D34 (self-approval) ended at 07:00 on 2026-12-08.

## 1. Where things stand

| Part | On Linux | On the Mac today |
|---|---|---|
| Sound chain (`skyeq-core`, `skyeq-engine`, `skyeq-app`) | built, tested | builds: it is OS-agnostic by design (D9) |
| The C library (`skyeq-ffi`) | built, tested | static library checked for `aarch64-apple-darwin` and `x86_64-apple-darwin` on every `tools/check.sh` run |
| The window and tray (`skyeq-qt`) | built | **does not build**: it depends on `skyeq-backend-pipewire` without a condition |
| System-wide sound | `skyeq-backend-pipewire` (L1) | **not written**: needs the HAL driver and `skyeq-backend-coreaudio` |
| Listen, Measure | through PipeWire | **not written**: need CoreAudio playback and capture |
| Start at login | XDG autostart file | **not written** |

The same-bits test (`0x60d2_99d6_2920_3c0d`, card R-7) already runs in `cargo test`. On
the Mac it must pass unchanged: that proves the Mac plays exactly what Linux plays.

## 2. The design on the Mac (card R-7, choice A: the HAL loopback, door M2)

```text
apps ──→ "SkyEQ" output (HAL driver: loopback only, no DSP)
                │ its input side
                ▼
SkyEQ app: one IOProc on a private aggregate device
   [SkyEQ loopback input] ──→ Live (the same Rust chain) ──→ [your real output]
```

- The driver does no processing. Everything you hear comes from the same `Live` chain
  as on Linux, so presets, Protect, simulations and corrections behave the same.
- **One IOProc on a private aggregate device**, made by the app from the SkyEQ device and
  your real output:
  - the loopback (input) and your device (output) arrive in the same callback;
  - CoreAudio's drift correction is turned on for the SkyEQ subdevice, so the two
    clocks never drift apart. Without it, a separate ring buffer would slowly over- or
    under-run: a click every few minutes;
  - the aggregate is created private (`kAudioAggregateDeviceIsPrivateKey` = 1), so it
    appears nowhere in Settings and dies with the app.
- Settings reach the chain through the same wait-free cell as on Linux (choice B).

## 3. Set up the Mac

1. **Apple's command-line tools:** `xcode-select --install` (clang, the macOS SDK,
   `codesign`). Xcode itself is not used (D37).
2. **Rust:** install `rustup`. The project's `rust-toolchain.toml` picks the pinned version
   by itself.
3. **Qt 6.11.3 for macOS** from the Qt online installer (the same version as Linux).
4. **Point the build at the Mac's Qt.** `.cargo/config.toml` names this PC's Qt path and
   lets an exported variable win:
   ```bash
   export QMAKE="$HOME/Qt/6.11.3/macos/bin/qmake6"
   ```
5. **Clone** the repository (D35):
   ```bash
   git clone https://github.com/jay-core/SkyEQ.git
   ```
6. **First check:**
   ```bash
   cargo test -p skyeq-core -p skyeq-engine -p skyeq-app -p skyeq-ffi
   ```
   Everything must pass, the same-bits test included. `tools/check.sh` needs stage 1
   first, because it also cross-builds Windows targets and checks the PipeWire crate.

## 4. The work, in order

### Stage 1: the workspace builds on the Mac

- **The shared contract moves into `skyeq-backend-api`.** Today the window imports
  these from the PipeWire crate:
  - `OutputInfo` (id, label, kind);
  - the system-wide `Report` (`Output`, `Default`, `GaveUp`) and `Config`;
  - `Target`, `Source`, `StreamError`, `Playback` and `Recording` handles;
  - `SINK_NAME`, `graph_rate()`.

  Move the types, unchanged, into `skyeq-backend-api`, and let both backends use them.
  Linux behaviour must not change: every Linux test passes as before.
- **The window chooses its backend by OS.**
  - In `crates/skyeq-qt/Cargo.toml`, `skyeq-backend-pipewire` goes under
    `[target.'cfg(target_os = "linux")'.dependencies]` and the new
    `skyeq-backend-coreaudio` under `cfg(target_os = "macos")`.
  - One module, `crates/skyeq-qt/src/platform.rs`, re-exports the right backend's
    `play`, `record` and `system::start`.
  - `listen.rs`, `measure.rs` and `system.rs` import from `platform` only. Today they
    import `skyeq_backend_pipewire` directly (`system.rs:19`, `listen.rs:15-16`,
    `measure.rs:20-21`).
- **`tools/check.sh` gets a Mac mode** (`uname` = Darwin):
  - it builds and tests the Mac backend;
  - it skips the PipeWire crate and the Windows cross-builds, unless their toolchains
    are installed.
- **Done when:** `cargo build -p skyeq-qt` succeeds on the Mac, the window opens with
  Listen and System-wide shown as "not available yet", and Linux's `tools/check.sh`
  still passes.

### Stage 2: the HAL loopback driver, `drivers/macos/SkyEQ.driver`

An AudioServerPlugIn bundle, loaded by `coreaudiod` from
`/Library/Audio/Plug-Ins/HAL/`, written in C. It is small and does no DSP.

- **Start from Apple's own sample.** Use Apple's "Creating an Audio Server Driver
  Plug-in" sample (the NullAudio driver), which comes under Apple's permissive sample
  license. Do not copy BlackHole: it is GPL-3, and copying it would put SkyEQ under the
  GPL.
- **One device, "SkyEQ":**
  - a stable UID, `com.skyeq.loopback`;
  - one output stream and one input stream, 2 channels, 32-bit float;
  - rates 44 100, 48 000, 88 200, 96 000, 176 400 and 192 000 Hz. The app sets the
    rate to match your real device.
- **The loopback:**
  - a ring buffer of a few periods;
  - `WriteMix` on the output writes into it at the sample time;
  - `ReadInput` on the input reads the same sample time back;
  - the zero timestamp comes from the host clock (`mach_absolute_time`), with the ring
    length as its period.
- **A volume and a mute control on the output.**
  - This is what makes the keyboard's volume keys work while SkyEQ is the default.
    Without them macOS shows "cannot change volume".
  - The driver only stores the values and does nothing with them. The app reads them
    and applies them (stage 4).
- **A hidden second device, "SkyEQ Test"** (`kAudioDevicePropertyIsHidden` = 1), for
  silent tests, as Linux tests use their own silent output.
- **Crash safety, decided on the Mac first.** If the app dies, the SkyEQ device would
  stay the default and play silence. That breaks R-3's rule: crash falls back within
  1 s. Two ways, in order:
  1. **The driver removes the device when the SkyEQ app's client leaves.**
     `RemoveDeviceClient` arrives with the dead process's ID and bundle ID; the driver
     drops the device from its device list, and macOS moves the default to another
     device by itself. The app asks for the device back when it starts (a custom
     property on the plug-in object).
  2. If (1) proves unreliable, **a tiny watchdog LaunchAgent** puts your device back
     when the app's heartbeat stops.
- **Signing:** ad-hoc (`codesign --sign -`), for local use only (D27). **Check first,
  before anything else in this stage,** that your macOS loads an ad-hoc-signed HAL
  plug-in. Locally built loopback drivers commonly do; if yours refuses, stop and
  decide with you.
- **Install** (`tools/mac/install-driver.sh`):
  ```bash
  sudo cp -R SkyEQ.driver /Library/Audio/Plug-Ins/HAL/ && sudo killall coreaudiod
  ```
  Sound stops for about a second while `coreaudiod` restarts. **Uninstall** removes the
  bundle and restarts `coreaudiod` the same way.
- **Done when:** "SkyEQ" appears in Sound settings, a tone played into it reads back from
  its input sample for sample (a test using "SkyEQ Test"), and uninstall leaves nothing.

### Stage 3: `crates/skyeq-backend-coreaudio`

The Mac's version of `skyeq-backend-pipewire`, behind the shared contract from stage 1.
It calls CoreAudio's C API through `coreaudio-sys` (bindings only). As in `skyeq-ffi`,
all `unsafe` code lives in one module, and each function's contract is in its `///`
docs. `unsafe_code` stays denied everywhere else (the workspace lints), and rule D32
(no comments) holds.

- **Devices** (`devices.rs`):
  - the list of outputs, with live updates from property listeners on
    `kAudioHardwarePropertyDevices` and `kAudioHardwarePropertyDefaultOutputDevice`;
  - each output's `OutputInfo`:
    - `id` is the device UID plus its data source, so the built-in jack's headphones
      and the speakers are two outputs, as on Linux;
    - `label` is the device name, and the data source's name when there is one;
    - `kind` comes from `kAudioDevicePropertyTransportType`:

      | Transport | `DeviceKind` |
      |---|---|
      | built-in | `BuiltIn` (or `Headphones` when the data source is headphones, `'hdpn'`) |
      | Bluetooth, Bluetooth LE | `Bluetooth` |
      | USB | `Usb` |
      | HDMI, DisplayPort | `Display` |
      | anything else (AirPlay, aggregate, virtual) | `Other` |
  - the SkyEQ devices are never listed as outputs, and never chosen as SkyEQ's own
    output. This is the Mac's "never feeds itself" rule.
- **Playback** (`play`, for Listen and the measurement sweep): an IOProc on the
  chosen device, or on the default one. `Target::unity` plays straight to your device,
  around SkyEQ, as the Measure run needs.
- **Capture** (`record`, for Measure): an IOProc on the default input or a named one.
  It needs the microphone permission (stage 5).
- **System-wide** (`system::start(Config, effect)`), the same contract as Linux:
  - it creates the private aggregate (SkyEQ loopback + your output, drift correction on
    the loopback);
  - one IOProc runs `effect` on the loopback's samples and writes them to your output;
  - `set_default(true)` remembers your default output by UID and makes "SkyEQ" the
    default; `set_default(false)` and `stop()` give yours back;
  - **following outputs:** when you pick another output in Control Center, or plug in
    headphones, or Bluetooth connects and macOS switches to it:
    - SkyEQ moves its aggregate's output to that device;
    - it makes "SkyEQ" the default again;
    - it reports `Report::Output`, so that output's own sound and correction load, as on
      Linux;
  - **rate following:** when your device's nominal rate changes, the SkyEQ device is
    set to match, and the chain gets the new rate;
  - **dropouts:** the IOProc's overload notification
    (`kAudioDeviceProcessorOverload`) is counted in `gaps()`.
- **The real-time rules** are the same as Linux's: the IOProc never locks, allocates,
  logs or waits. `Live` already meets them, and its no-allocation test runs with every
  layer on.
- **Done when:**
  - a sweep through the system-wide path (into "SkyEQ Test") matches the offline chain
    within −120 dBFS;
  - the output follows a scripted list of device changes;
  - SkyEQ's output never lands on a SkyEQ device.

### Stage 4: the window on the Mac

- **Volume keys and mute:** the backend listens to the SkyEQ device's volume and mute
  and applies them to your real device's own volume, so the volume keys work as before
  and the chain keeps its full resolution. If a device has no hardware volume, the gain
  is applied in the chain after Protect.
- **The menu-bar icon (D20):** Qt Labs Platform's tray icon is native on macOS (the
  status bar). It is given as a template image (`icon.mask: true`), so macOS draws it
  white on a dark menu bar and black on a light one, like the Claude app's icon.
- **The Dock:** the Dock icon shows while the window is open. When the window closes to
  the menu bar, the app becomes an accessory app (`NSApplication`'s activation policy)
  and leaves the Dock.
- **The settings folder:** `~/Library/Application Support/SkyEQ`, in place of
  `~/.config/skyeq` (`crates/skyeq-qt/src/presets.rs`, `config_dir`). It holds settings,
  presets, each output's sound and corrections.
- **Start at login** (`crates/skyeq-qt/src/login.rs`):
  - one file, `~/Library/LaunchAgents/com.skyeq.app.plist` (`RunAtLoad`, starts the app
    in the menu bar), written when the setting is on and removed when it is off, as the
    Linux autostart file is;
  - `SMAppService` is avoided because it needs a properly signed app.
- **Notifications** (a lost output, a fault) use the tray icon's message, as on Linux.

### Stage 5: the app bundle, install and uninstall

- **`SkyEQ.app`**, built by `tools/mac/bundle.sh`:
  - a release build, then `macdeployqt` to copy in Qt, then `codesign --sign -
    --deep`;
  - `Info.plist` has `CFBundleIdentifier` `com.skyeq.app` and
    `NSMicrophoneUsageDescription` (for Measure). If the taps spike is used, it also has
    `NSAudioCaptureUsageDescription`.
- **`tools/mac/install.sh`:** the driver (stage 2) and the app copied to
  `/Applications`.
- **`tools/mac/uninstall.sh`:**
  - removes the driver and restarts `coreaudiod`;
  - removes the app and the LaunchAgent;
  - asks before removing your settings folder.

### Stage 6: the measured exit (the same numbers as Linux's R-3)

| Check | Target |
|---|---|
| Same bits | `cargo test` same-bits hash `0x60d2_99d6_2920_3c0d` on the Mac |
| Same samples as Listen | system-wide path vs offline chain, difference below −120 dBFS |
| Crash falls back | `kill -9` the app while music plays: music on your device within 1 s, your device the default again |
| Never feeds itself | after each step of a scripted device-change run, SkyEQ plays only to a real device |
| Dropouts | 1-hour silent soak into "SkyEQ Test": zero; then 24 hours of your normal use, counted on screen: zero |
| Added latency | measured and reported; target at most one buffer on top of the device's own (about 10 ms at 512 frames, 48 kHz) |
| CPU | under 2% of one core at 48 kHz, 31 bands and Protect |
| Device changes | headphones in and out, Bluetooth on and off, a USB DAC, an HDMI display: each gets its own sound back |
| Rate changes | 44.1, 48 and 96 kHz devices: correct pitch, no clicks beyond the switch |
| Sleep and wake | sound continues after waking; the default is still right |
| Volume keys | change the level and mute; the on-screen volume matches |
| Nothing left behind | turning System-wide off restores your default; uninstall removes every file it made |

### Stage 7: the process-taps spike (choice A's alternative, macOS 14.2+)

A comparison, not a replacement. Build a second, experimental path with no driver:
- `AudioHardwareCreateProcessTap` with a global stereo tap that excludes SkyEQ itself;
- the tap's mute behaviour set to muted-when-tapped, so you hear only SkyEQ's output;
- the tap read in a private aggregate with your output, through the same `Live`.

Measure it against the driver on the stage 6 table. Its strongest point is crash
safety: when the app dies, the tap dies with it and normal sound returns by itself.
Report the numbers, and decide with you whether v2 switches to it.

## 5. What does not change

- The chain, presets, simulations, solver, measurement and correction code: no Mac
  code goes into them (D9).
- The C ABI (`skyeq-ffi`): the Mac app calls `Live` directly, as on Linux. The driver
  does no DSP, so it does not use the ABI either.
- Phone-as-microphone and the blind A/B test are part of P9 on every system. They are
  not Mac work.

## 6. Order and size

| Stage | Needs | Rough size |
|---|---|---|
| 1 Workspace builds | the Mac | small |
| 2 HAL driver | the Mac, admin password for install | medium: the riskiest part (signing, crash safety) |
| 3 CoreAudio backend | stage 1 and 2 | large |
| 4 Window on the Mac | stage 3 | medium |
| 5 Bundle, install, uninstall | stages 2–4 | small |
| 6 Measured exit | all of the above; 24 h of use | testing time |
| 7 Taps spike | stage 3 | medium, optional |

Do stage 2's ad-hoc signing check on day one. If `coreaudiod` will not load the
driver, the plan changes, and the taps spike (stage 7) becomes the main path.
