# Decision 001 — Implementation language

Status: **Proposed — awaiting your approval** · Date: 2026-12-07

## Context

SkyEQ needs maximum control (no garbage collector, direct memory layout, SIMD), speed, and
above all **reliable, predictable behavior** on four operating systems. The audio thread must
never allocate, lock or panic, and output should be bit-identical across platforms (C17).
The code base must be strongly generic: one algorithm, many types and sizes.

## Options considered

| Criterion | **Rust** | C++20 | C | Zig | Ada / SPARK | Swift |
|---|---|---|---|---|---|---|
| Memory safety by default | **Yes** (compiler-checked) | No | No | Partial | Yes (SPARK: proven) | Yes (ARC) |
| No GC, predictable timing | Yes | Yes | Yes | Yes | Yes | ARC refcounting can stall |
| No hidden fast-math / FMA contraction | **Yes** (strict IEEE by default) | Compiler-dependent (`-ffp-contract`) | Compiler-dependent | Yes | Yes | Mostly |
| Compile-time "cannot allocate" (`no_std` without `alloc`) | **Yes** | No | By convention | Yes (allocator passing) | Yes (profiles) | No |
| Generics (traits, const generics) | **Strong** | Strong (concepts, templates) | None | comptime | Generics | Strong |
| Linux / Windows / macOS / iOS targets | Yes / Yes / Yes / Yes | Yes all | Yes all | Yes all (young) | Weak on iOS | Apple only (Linux partial, Windows weak) |
| OS audio bindings | PipeWire, CoreAudio, WASAPI crates; C ABI for the rest | Native everywhere | Native everywhere | via C | via C | Native on Apple |
| Safety-critical track record | Qualified compiler exists (Ferrocene, *to verify scope*) | MISRA C++ | MISRA C | None | **Long** (avionics, rail) | None |
| Ecosystem for audio DSP | Good, growing | **Largest** | Large | Small | Small | Apple only |
| Tooling (tests, fuzzing, lints, benchmarks) | Excellent (cargo, clippy, miri) | Fragmented | Fragmented | Young | Good (GNATprove) | Good |

## Decision (proposed)

**Rust (stable, 2024 edition) for everything that computes:** DSP core, solver, presets,
profiles, measurement and analysis. The machine already has Rust 1.100.1.

- `skyeq-core`: `#![no_std]`, **no `alloc`**, `#![forbid(unsafe_code)]`. Pure DSP, generic
  over sample type and band count (`const N: usize`).
- `skyeq-engine`: `std`, solver, presets (TOML), device profiles. Never on the audio thread.
- `skyeq-ffi`: a small, versioned **C ABI**, the only boundary to other languages.
- Native code only where the OS demands it, kept **thin** (glue, no DSP):
  - Windows APO: a thin C++ COM shell that forwards to the C ABI.
  - Apple: Swift for the app and the iOS extension. The macOS HAL plug-in's C interface is
    implemented in Rust (or a thin C shell, decided in that phase).
  - Linux: pure Rust.

## Why not the others

- **C++20** is the strongest alternative: largest audio ecosystem, native APIs. It loses on
  compile-time safety and on guaranteed no-fast-math/no-allocation. Both can only be held by
  discipline in C++, while Rust enforces them by construction.
- **Ada/SPARK** gives the best proofs, but platform audio and UI bindings, especially iOS,
  would cost more than they save. SPARK-style discipline is borrowed instead: contracts as
  `debug_assert!`s plus property tests.
- **C / Zig:** less safety or ecosystem than Rust for the same control.
- **Swift:** Apple-only in practice.

## Consequences

- A C ABI layer must be designed and versioned carefully. This is a separate concept.
- Some platform glue is not Rust (C++ COM on Windows, Swift on Apple). It stays thin and
  reviewed.
- Lints become policy in the core crate: `clippy::pedantic`, `clippy::indexing_slicing`,
  `clippy::panic`, `clippy::unwrap_used`, `clippy::expect_used` are denied, so the audio path
  has no hidden panic points.
