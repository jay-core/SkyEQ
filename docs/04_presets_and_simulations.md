# SkyEQ — Presets and Sound-System Simulations

Status: **Proposal** · Curve values are *starting points*, to be tuned in blind listening tests
and checked by measurement before release.

## 1. What a preset is

A preset is a **curve**, not a list of slider positions (C9). The solver (C5) renders the same
curve onto the 12-band, 31-band or parametric engine, so one preset behaves the same in every
mode.

Notation used below: `LS f g` = low shelf at f Hz, g dB · `HS f g` = high shelf · `PK f g q` =
bell · `HP f` / `LP f` = high-pass / low-pass (protective, 12 dB/oct).

Proposed file format (TOML, strict schema, validated before use):

```toml
schema_version = 1
name = "Speech Clarity"
kind = "curve"                 # curve | simulation
preamp_db = "auto"             # auto = from solved peak, or a number

[[curve]]
type = "low_shelf"
freq_hz = 100.0
gain_db = -4.0
q = 0.707

[[curve]]
type = "peak"
freq_hz = 3000.0
gain_db = 4.0
q = 1.0
```

## 2. Built-in presets — everyday use

| Preset | Curve (starting point) | Purpose |
|---|---|---|
| Flat | — | Reference, bypass-equivalent |
| Bass Boost | LS 100 +6 | More low end |
| Bass Reducer | LS 120 −6 | Thin speakers that boom, late night |
| Treble Boost | HS 6k +5 | Dull speakers or recordings |
| Treble Reducer | HS 6k −5 | Harsh speakers, fatigue |
| Speech Clarity | LS 100 −4 · PK 250 −2 1.0 · PK 3k +4 1.0 · PK 7k −1 2.0 | Calls, lectures, audiobooks |
| Podcast | LS 120 −4 · PK 2.5k +3 1.2 · HS 10k −1 | Spoken word on small speakers |
| Loudness (V) | LS 80 +5 · PK 1k −1 0.7 · HS 10k +4 | Low-volume listening |
| Rock | LS 80 +4 · PK 400 −2 1.0 · PK 3k +2 1.0 · HS 10k +3 | |
| Pop | PK 100 +2 1.0 · PK 2.5k +2 1.0 · HS 10k +2 | |
| Jazz | LS 100 +3 · PK 1k +1 0.7 · HS 8k +2 | |
| Classical | LS 70 +2 · PK 2k −1 0.7 · HS 10k +2 | |
| Electronic | LS 60 +6 · PK 300 −2 1.0 · HS 10k +3 | |
| Hip-Hop | LS 60 +6 · PK 1k −1 1.0 · HS 8k +2 | |
| Acoustic | PK 150 +1 1.0 · PK 3k +2 1.0 · HS 12k +2 | |
| Movie | LS 80 +4 · PK 2.5k +3 1.0 · HS 10k +1 | Dialogue and impact |
| Gaming | LS 100 −2 · PK 2.5k +4 1.2 · PK 5k +3 1.5 | Footsteps and cues |
| Late Night | Loudness compensation + gentle compression (C12, C11) | Quiet room |

## 3. Special presets — sound-system simulations

Each simulation is defined by **five layers** (C11). The device's physical-limit model (C10)
decides how much of the bass is real EQ and how much is rendered by virtual bass.

| Simulation | 1. Voicing | 2. Low-end target | 3. Dynamics | 4. Space | 5. Stereo |
|---|---|---|---|---|---|
| **Studio Monitor** (nearfield) | flat | −3 dB at 45 Hz | none | none (dry) | as is |
| **Hi-Fi Floorstanders** | gentle house curve: LS 100 +3, −1 dB per decade tilt | −3 dB at 35 Hz | none | living room, short and low mix | slightly wider |
| **Bookshelf Hi-Fi** | PK 100 +2 0.9 (port bump) | −3 dB at 55 Hz | none | living room | as is |
| **Club Sound System** | sub PK 50 +8 0.8 · PK 100 +3 · PK 400 −3 · PK 3k +2 · HS 10k +3 | −3 dB at 35 Hz | punchy compression | short reflective room | mono bass below 120 Hz |
| **Concert Hall** | LS 150 +2 · HS 8k −3 (distance and air) | −3 dB at 40 Hz | none | large hall (RT60 ≈ 2 s, low mix) | wide stage |
| **Jazz Club** | PK 250 +2 0.7 · HS 9k −2 | −3 dB at 50 Hz | light | small room (≈ 0.6 s) | moderate |
| **Open-Air Festival** | PK 50 +6 · PK 2k +2 · HS 10k −3 (distance) | −3 dB at 40 Hz | medium | none (outdoors) | slightly narrower |
| **Car Audio** | cabin gain: +10 dB below 60 Hz rising 12 dB/oct · PK 250 −2 · HS 8k +2 | −3 dB at 30 Hz | medium | very short cabin | close image |
| **Home Cinema** | PK 2.5k +2 (dialogue) · gentle HF tilt | −3 dB at 30 Hz | light | living room | wide |
| **Vintage Valve Radio** | HP 120 · PK 1k +3 0.7 · LP 5k | n/a | soft tube saturation | small cabinet resonance | mono |
| **Jukebox Diner** | PK 100 +4 · PK 800 −2 · LP 8k | −3 dB at 70 Hz | light | small room | mono-ish |
| **Telephone** (fun) | HP 300 · LP 3.4k | n/a | saturation | none | mono |

Names are **generic on purpose**. Simulations describe a *kind* of system, never a brand or
model. That avoids trademark problems and avoids claiming an identity we cannot prove.

## 4. Device physical-limit models (starting estimates, refined by measurement)

| Device class | Low floor (−10 dB) | Max real boost | Below the floor |
|---|---|---|---|
| Laptop speakers | ~200 Hz | +6 dB | virtual bass only, protective high-pass |
| Small Bluetooth speaker | ~90 Hz | +6 dB | virtual bass |
| TV speakers | ~100 Hz | +6 dB | virtual bass |
| Bookshelf speakers | ~50 Hz | +6 dB | real EQ |
| Closed headphones / IEMs | ~15 Hz | +10 dB | real EQ |
| Open headphones | ~30 Hz | +8 dB | real EQ |

This laptop (HP, Tiger Lake audio): its own floor will be measured in a later phase,
with a calibrated mic or the phone-as-mic feature.

## 5. How a simulation is computed (concept, to be declared formally in Phase 1)

```
target(f)    = voicing(f) + low_end_target(f)               -- what the reference system does
device(f)    = measured or class-model response of this speaker
eq(f)        = clamp( target(f) - device(f), device limits ) -- what real EQ can do safely
deficit(f)   = target(f) - device(f) - eq(f)                 -- what real EQ could not do
deficit below floor  ->  virtual bass (harmonics at 2x-4x, level-matched to perceived loudness)
then dynamics -> space -> stereo image -> safety limiter
```

The UI shows `deficit` as the **physical-limit indicator**: an honest picture of what the
speaker cannot do and how SkyEQ compensates.

## 6. Open items

- Tune every curve in blind, level-matched listening (C14 blind A/B).
- Pick the virtual-bass algorithm by listening and measurement: nonlinear, phase vocoder or
  hybrid.
- Source ISO 226 tables properly (licensing) for Loudness and Late Night.
