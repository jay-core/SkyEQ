# SkyEQ — Research Report

Date: 2026-12-07 · Phase 0 (research) complete · Next: Phase 1 (concept declarations)

## 1. Summary

A system-wide 12- and 31-band equalizer for Linux, Windows, macOS and iOS is **feasible in
2026**. iOS joined the list only recently: iOS 27 introduced a media device extension that
lets an app sit in the system audio path.

The engine can be made measurably more accurate and more predictable than typical EQs:

- **Bands that land where you set them.** Worst-case error is 0.2–0.5 dB on smooth curves and
  up to 1.6 dB on random ±12 dB settings. A naive graphic EQ misses by up to 9 dB.
- **No top-end cramping.** At 44.1 kHz the standard design misses the 20 kHz band by up to
  8.8 dB; the matched design cuts that to 1.6 dB.
- **Numerically clean.** 64-bit state-variable filters keep rounding error at about −287 dB.
- **Cheap and constant.** The full 31-band stereo chain costs about 1.4 % of one laptop
  core, every callback.

All of these figures were measured on this machine (`research/results/`).

The project's first rule is **reliable, predictable implementation**. Every recommendation
below was chosen by that rule first.

## 2. Honest corrections to the original brief

| Brief said | What is actually true | What we do instead |
|---|---|---|
| "Control the audio drivers at maximum sensitivity" | An EQ changes the *digital stream* inside the OS audio graph. It does not change a driver's "sensitivity". Kernel drivers add crash risk for no sound benefit. | Enter the audio path at the most reliable user-space door on each OS (C1). Offer 0.01 dB control resolution and float64 math, which is where "sensitivity" really lives. |
| "World's fastest" | Throughput is trivial (1.4 % of a core). What users feel is **latency** and **dropouts**. | Zero-latency IIR by default, fixed-cost processing, no allocation or locks, denormal protection (C8). Latency is published per platform. |
| iOS system-wide EQ | Only from **iOS 27**. The user must pick the route in Control Center, the app must be running, audio is fixed at 48 kHz, apps with video on screen refuse the route, and a special entitlement is required. | I1 in C1, plus an in-app player fallback. |
| "Simulate a real sound system on ANY speaker" | A small speaker cannot produce bass it is physically unable to move air for, and exact identity is impossible. | Five-layer simulation (voicing, virtual bass, dynamics, space, stereo image) with a visible physical-limit indicator (C11). |

## 3. Platform findings

| | Linux | Windows 11 | macOS | iOS |
|---|---|---|---|---|
| Recommended door | Own PipeWire virtual sink | APO on chosen endpoints | AudioServerPlugIn virtual output | iOS 27 Media Device Extension |
| System-wide | Yes | Yes, except exclusive mode / ASIO | Yes | Yes, once the user selects it |
| Kernel code | No | No | No | No |
| Admin install | No | Yes | Yes (once) | No (App Store) |
| Known risks | Quantum latency | Unsupported by Microsoft; updates can unregister it (mixed 25H2 reports) | One extra buffer of latency | Entitlement approval; video apps refuse; app must run |
| Proven by | EasyEffects, PipeWire filter-chain | Equalizer APO, Pragmatic Audio PEQ | eqMac, BlackHole, Pragmatic Audio PEQ | EffectDeck, Pragmatic Audio PEQ |

This machine: Ubuntu 24.04, PipeWire 1.0.5, Intel i7-1165G7 (AVX2, AVX-512), Rust 1.100.1,
GCC 13. The Linux path can be built and verified here first.

## 4. What the experiments proved

| Experiment | Question | Result |
|---|---|---|
| **E1** cramping | Are high bands accurate at 44.1/48 kHz? | Cookbook design: up to 8.84 dB error at 20 kHz. Matched design: 1.56 dB (44.1k), 0.97 dB (48k), 0.11 dB (96k). |
| **E2** interaction | Do bands land where the sliders say? | Naive: up to 8.95 dB off. Two-pass least squares: 1.8–2.8 dB. |
| **E2b** solver | Can we beat that predictably? | Minimax + adaptive width: 0.15–0.53 dB on smooth curves, 0.66–1.55 dB on random ±12 dB settings, 2.1 dB on an extreme zigzag. Published best: 0.81 dB. |
| **E3** precision | float32 or float64? Which structure? | float32 Direct Form II: −30 dB error (audible). float64 SVF: −287 dB. float32 coefficients alone move a 20 Hz band by 0.2 dB. |
| **E4** speed | Cost, and the denormal trap | 31-band stereo float64: 297 ns/frame (1.4 % of a core @48k). Denormal input without FTZ: **28× slower, 160 % of a core @192k, a guaranteed dropout**. FTZ fixes it fully. |

## 5. What SkyEQ can do better — the answer to "what can we achieve better than any EQ?"

Each item is a *combination* that typical EQ tools do not ship together. Each comes with a
test that **proves** it. No claim stands without its test.

| # | Advantage | How it works | How we prove it |
|---|---|---|---|
| 1 | **What you set is what you get** | Interaction-compensated solver (C5) and cramp-free bands (C3); the UI shows the achieved curve and its maximum deviation ("±0.4 dB") | Response harness in CI; the number shown in the app is computed, not claimed |
| 2 | **Same sound, same bits, on every OS** | Pure-Rust math, no FMA, fixed solver iterations (C17) | Golden-file hashes identical on x86-64 and ARM64 |
| 3 | **Constant CPU cost and no dropouts** | No allocation (compile-time impossible), no locks, FTZ, fixed-cost filters (C8) | Worst-case callback timing and denormal and parameter-storm tests |
| 4 | **Never clips, never pumps** | Preamp from the *solved* response peak; slow smart headroom; true-peak safety limiter (C7) | Clip counter = 0 on a torture-test set |
| 5 | **One preset, every layout** | Presets are curves; 12-band, 31-band and parametric are renderings of the same curve (C9) | The same preset measures within the stated accuracy in every mode |
| 6 | **Honest system simulation** | Voicing + virtual bass + dynamics + space + stereo image, with a physical-limit indicator (C11) | Listening panels (blind A/B); a measured response at the speaker within limits |
| 7 | **Bass that survives low volume** | ISO 226 loudness compensation tied to the volume (C12) | Curve check against the standard tables |
| 8 | **Your phone measures your laptop** | The iOS app acts as a calibrated measurement mic for the desktop speakers (C10) | Repeatability test: the same speaker measured 10 times agrees within ±0.5 dB *(target)* |
| 9 | **Easy and precise at once** | Simple / Graphic / Expert layers, 0.01 dB fine control, typed values, undo, level-matched and blind A/B (C14) | Usability checklist; A/B level match within 0.1 dB |
| 10 | **Completely offline and private** | No account, no network, no telemetry | No network permission requested on any platform |

## 6. Hard limits — what no software can do

1. Reproduce bass below a speaker's physical limit at real loudness. Virtual bass creates the
   *perception* of it, not the air movement.
2. Make a speaker louder than its amplifier and driver allow without distortion.
3. On Windows, process audio from apps that use exclusive mode or ASIO. They bypass every APO.
4. On iOS, insert itself automatically. The user selects the route, the app must be running,
   and the rate is 48 kHz.
5. Override a laptop's own speaker-protection DSP or smart amplifier. This is good: it
   protects the hardware, but it may cap boosts.
6. Make a simulation *identical* to a real system: room, dispersion, tactile bass and level
   all differ.

## 7. Sources

Platform:
- [Microsoft Learn — Windows 11 APIs for Audio Processing Objects](https://learn.microsoft.com/en-gb/windows-hardware/drivers/audio/windows-11-apis-for-audio-processing-objects)
- [Microsoft Learn — Deploying audio processing objects](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/deploying-audio-processing-objects)
- [Equalizer APO releases](https://sourceforge.net/projects/equalizerapo/files/) and user reports: [ticket 332](https://sourceforge.net/p/equalizerapo/tickets/332), [ticket 338](https://sourceforge.net/p/equalizerapo/tickets/338), [ticket 341](https://sourceforge.net/p/equalizerapo/tickets/341)
- [AudioCap — Core Audio process tap sample](https://github.com/insidegui/AudioCap)
- [Apple forums — tap delivers all-zero buffers](https://developer.apple.com/forums/thread/825780)
- [Apple forums — tap attenuation vs output pairs](https://developer.apple.com/forums/thread/806799)
- [Pragmatic Audio PEQ (Oct 2026) — iOS 27 system-wide PEQ, Mac, Windows, Android](https://www.pragmaticaudio.com/articles/2026/10/pragmatic-audio-peq/)
- [ios27-media-device-passthrough — minimal Media Device Extension sample](https://github.com/satomasahiro2005/ios27-media-device-passthrough)
- [EffectDeck — iOS 27 audio output device app](https://github.com/satomasahiro2005/EffectDeck)
- [SoundGuys — iOS 27 AirPods custom EQ](https://www.soundguys.com/apple-airpods-custom-eq-158520/)
- [PipeWire — filter-chain module](https://docs.pipewire.org/page_module_filter_chain.html)
- [PipeWire — parametric equalizer module](https://man.archlinux.org/man/extra/libpipewire/libpipewire-module-parametric-equalizer.7.en)

DSP:
- [Liski & Välimäki — The Quest for the Best Graphic Equalizer (DAFx 2017)](https://dafx.de/paper-archive/details/Ycir51R86FWcfPNqrjV2kQ)
- [Rämö, Liski & Välimäki — Third-octave and Bark graphic-equalizer design with symmetric band filters (2020)](https://aaltodoc.aalto.fi/items/e1a3f9b6-7a2a-4763-a725-b0886ef0424d)
- [Schlecht, Sinjanakhom & Välimäki — Multi-shelf graphic equalizer (Signal Processing, 2024)](https://acris.aalto.fi/ws/portalfiles/portal/154638738/1-s2.0-S0165168424002494-main.pdf)
- [Bruschi et al. — Linear-phase graphic equalizer (2022)](https://acris.aalto.fi/ws/portalfiles/portal/89040683/Bruschi2022_Linear_phase_GEQ.pdf)
- [Vicanek — Matched Second Order Digital Filters (2016)](https://www.vicanek.de/articles/BiquadFits.pdf)
- [NTU — Virtual bass systems for small loudspeakers](https://www3.ntu.edu.sg/home/ewsgan/VBS.html)

Landscape (low-quality listicles, used only for the general picture):
- [itechguides — Windows equalizers 2026](https://www.itechguides.com/10-best-audio-equalizer-software-for-windows-10-11/)

Background references from domain knowledge, **not re-checked in this session** (to verify
when each concept is defined): RBJ Audio EQ Cookbook; Simper/Cytomic trapezoidal SVF papers;
Välimäki & Liski, "Accurate cascade graphic equalizer" (IEEE SPL 2017); Rämö, Välimäki &
Bank, "High-precision parallel graphic equalizer" (2014); Farina, exponential sine sweep (AES
2000); ISO 226:2023 equal-loudness contours; ISO 266 / IEC 61260-1 band centers; Harman
target research (Olive et al.); AutoEQ project; SMPTE ST 202 (X-curve); Cartwright & Pardo,
SocialEQ; Larsen & Aarts, *Audio Bandwidth Extension*; ITU-R BS.1770 true peak.
