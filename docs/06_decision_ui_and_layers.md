# Decision 002 — UI framework, and the OS-agnostic layering rule

Status: **Accepted in principle by you (2026-12-07); details below for approval**
Supersedes: the UI recommendation in C15 (SwiftUI + Slint).

## 1. The rule (yours)

> Keep code primarily OS-agnostic, with OS-specific code only where necessary. If audio
> control needs OS dependencies, those live separately from the agnostic core.

How the rule is enforced, not just intended:

1. **Agnostic crates never mention an OS.** `skyeq-core`, `skyeq-engine`, `skyeq-app` and the
   QML UI contain no `cfg(target_os)`, no `#[cfg(windows)]`, no OS crate dependencies.
   A CI check greps those crates for `target_os`, `windows`, `macos`, `ios`, `linux` in
   `cfg` attributes and fails the build if one appears.
2. **One trait is the only door to the OS.** The agnostic side declares `AudioBackend`
   (devices, start/stop, callback registration, device-change events). Each OS gets its own
   crate that implements it. Nothing else touches OS audio APIs.
3. **Every agnostic crate builds for every target** in CI: x86-64 Linux, x86-64 Windows,
   ARM64 macOS, ARM64 iOS. A crate that fails on one target is not agnostic.
4. **The backends are thin.** They move samples and events. They contain no DSP, no
   presets and no UI logic.

## 2. Layers

```
 ┌──────────────────────────────────────────────────────────────────────────┐
 │  OS-AGNOSTIC                                                             │
 │                                                                          │
 │  ui/ (QML, Qt Quick)        the whole interface, one code base           │
 │      ▲  properties, signals                                              │
 │  skyeq-app (Rust + CXX-Qt)  view-models exposed to QML, commands, undo   │
 │      ▲                                                                   │
 │  skyeq-engine (Rust, std)   solver, presets, profiles, measurement       │
 │      ▲  lock-free queues                                                 │
 │  skyeq-core (Rust, no_std)  DSP: filters, cascade, smoothing, limiter    │
 │      ▲                                                                   │
 │  trait AudioBackend         declared here, implemented below             │
 └──────┼───────────────────────────────────────────────────────────────────┘
        │
 ┌──────┴───────────────────────────────────────────────────────────────────┐
 │  OS-SPECIFIC (separate crates / shells, thin)                            │
 │                                                                          │
 │  skyeq-backend-pipewire     Linux: virtual sink                          │
 │  skyeq-backend-windows      Windows: APO shell (thin C++ COM) + WASAPI   │
 │  skyeq-backend-coreaudio    macOS: HAL virtual output                    │
 │  skyeq-backend-ios          iOS 27: media device extension (Swift glue)  │
 │  packaging/<os>             installers, signing, tray/menu-bar glue      │
 └──────────────────────────────────────────────────────────────────────────┘
```

Small OS touches inside the UI are allowed only through Qt's own abstractions, never by
our own `if os == …`. Examples: Qt's `StandardKey` shortcuts, and `Qt.platform.os` for the
⌘/Ctrl glyph, which your Manifest design already does.

## 3. UI framework: Qt Quick (QML) + Rust

You already use Rust and Qt for Manifest, and the SkyEQ design follows Manifest's design
language. One UI code base then runs on all four platforms.

| Point | Choice | Why |
|---|---|---|
| UI | **Qt 6 Quick (QML)**, Qt 6.11.3 is installed here | One code base for Linux, Windows, macOS and iOS; GPU scene graph; your existing design system ports directly |
| Rust ↔ QML bridge | **CXX-Qt** (KDAB; MIT/Apache) — *to confirm what Manifest uses* | Rust types exposed as QObjects; no hand-written C++ |
| Modules used | Qt Quick, Qt Quick Shapes, Qt Quick Effects only | All LGPLv3. GPL-only modules (Charts, Quick 3D …) are avoided |
| Drawing the EQ | Qt Quick Shapes + Canvas for the response curve; plain Items for handles | Handles stay ordinary, hit-testable Items |

**Risks to settle before the iOS phase:**
- Qt on iOS links statically. Under the LGPL that means letting users relink with their own
  Qt (shipping object files). Whether that fits App Store distribution needs a legal check.
  The alternatives are a commercial Qt licence for iOS only, or a SwiftUI shell on iOS that
  copies the same design. *To verify.*
- The iOS 27 media device extension is Swift and has no UI. Only the host app's UI is QML.

## 4. What the design prototype is (and is not)

`design/qml/` holds a **design prototype** in the same form as `manifest-design/qml`: pure
QML with mock data and the engine's response math in JavaScript, no audio, no Rust. It
exists to judge the design by using it. Product UI code is written later, through the
discipline (concept → declarations → definitions → code), with the prototype as the visual
reference.
