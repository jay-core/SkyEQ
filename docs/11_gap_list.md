# SkyEQ: what a complete equalizer has, and what SkyEQ still lacks

Surveyed on 2026-12-23 (D47): every line about SkyEQ was checked in the code, not taken
from the plans. An item leaves this list only once it is built **and** tested. Each needs
its concept card first (D18).

**Compared with:** Equalizer APO [1], Easy Effects [2], SoundSource [3], FabFilter Pro-Q 4
[4], and SkyEQ's own [catalog](02_feature_catalog.md), where several of these are marked
"v1".

## 1. In SkyEQ, but not right or not complete

| # | What | Today | Should be |
|---|---|---|---|
| 1 | More than two channels | Stereo only. A 5.1 or 7.1 output passes untouched on Windows; on the Mac only the front pair plays | Every channel equalized, or the output mixed to stereo by choice |
| 2 | Rates below 44.1 kHz | A Bluetooth headset in a call (16, 24 or 32 kHz) is not equalized; SkyEQ waits until the call ends | Equalized at the headset's rate |
| 3 | Listen, Measure, the live spectrum and Protect's meter on Windows | Not built: the window says so | As on Linux and the Mac |
| 4 | Start at login | Linux only | All three |
| 5 | Picking the output on Windows | Opens Windows' Sound settings | Picked in SkyEQ |
| 6 | Equalizer APO files | Read: filters, `GraphicEQ`, a preamp up to 0 dB. Refused with the reason: `Channel`, `Device`, `Include`, `Convolution`, shelves given by dB per octave or with no Q, a preamp above 0 dB | All of them read, or the unreadable lines skipped by choice |
| 7 | High-pass and low-pass | One slope, 12 dB per octave | 6 to 48 dB per octave |
| 8 | "Space" | Shown, marked v2; does nothing | Built, or not shown |
| 9 | The A/B switch | Swaps two sounds at their own loudness, so the louder one seems better | Matched in loudness (catalog: v1) |
| 10 | Simple macros | When the sum of macro and preset passes ±24 dB, the part beyond is lost on switching back | Kept |
| 11 | The Mac's "only silence" check | An app that plays pure silence for 6 s at the start looks the same as a missing permission, and System-wide turns off with a message | Told apart, by listening without muting |
| 34 | A big boost on music already at full level | The limiter lowers everything on each beat, so the rest dips while the bass grows | Only the boosted bands give way |
| 12 | The Windows effect is unsigned | It loads because Windows is told to allow unsigned effects; the first start can show a SmartScreen warning | Signed (needs a paid certificate) |

## 2. Expected of any equalizer, and missing

| # | What | Who has it |
|---|---|---|
| 13 | **Typing a value** for a band, frequency or Q: only dragging, the wheel and keys work now (catalog: v1) | 4 |
| 14 | **Headphone corrections to search by model**: files can be imported, there is no list | 3 |
| 15 | **A bypass key that works while another app is in front**: B works only in SkyEQ's window (catalog: v1) | catalog |
| 16 | **Left and right equalized separately**, and a balance control | 1, 3, 4 |
| 17 | **Loudness compensation**: more bass and treble at low volume (catalog: v1) | 1 |
| 18 | **A sound per app**, or leaving an app out | 3 |
| 19 | **Presets that change by themselves for an app** (a sound per output is there) | — |
| 20 | **Impulse responses** (convolution) for room and headphone correction | 1, 2 |
| 21 | **Other languages**: the window is in English only | — |
| 22 | **A microphone's calibration file** in Measure | catalog |
| 23 | **A command line** to switch presets: declared, not shipped (catalog: v1) | catalog |
| 24 | **Screen readers**: no control has a spoken name | — |
| 25 | **Word of a new version** | — |

## 3. For experts

| # | What | Who has it |
|---|---|---|
| 26 | Linear-phase mode | 4 |
| 27 | Dynamic bands, which act only when the sound is loud there | 4 |
| 28 | Mid and side equalized separately | 4 |
| 29 | More shapes: band-pass, all-pass, tilt | 1, 4 |
| 30 | Matching the tone of another recording | 4 |
| 31 | Compressor and night mode | 2 |
| 32 | Plug-ins (VST, Audio Units) | 1, 3 |
| 33 | Equalizing the microphone | 1, 2 |

## 4. Not possible, or left out on purpose

- Windows apps in exclusive mode or on ASIO pass every audio effect by.
- Bass below a speaker's floor at real loudness: only virtual bass is possible.
- An account, telemetry or ads: never.

## The order I propose

1. **Typing a value (13), loudness-matched A/B (9), the bypass key (15).** Small, used daily.
2. **Low rates (2) and more than two channels (1).** The two cases where SkyEQ does nothing
   on an output people do use.
3. **Windows level with the other two (3, 4, 5).**
4. **Headphone search (14), left and right (16), loudness compensation (17).**

## Sources

1. [Equalizer APO, configuration reference](https://sourceforge.net/p/equalizerapo/wiki/Configuration%20reference/);
   [1.4.2 release](https://sourceforge.net/projects/equalizerapo/files/1.4.2/) (loudness correction);
   [plug-ins, a forum thread](https://sourceforge.net/p/equalizerapo/discussion/general/thread/fc7e51287e/)
2. [Easy Effects](https://github.com/wwmm/easyeffects);
   [its effects](https://omgubuntu.co.uk/2023/05/easy-effects-ubuntu)
3. [SoundSource](https://www.rogueamoeba.com/soundsource/)
4. [FabFilter Pro-Q 4](https://www.fabfilter.com/news/1733994000/fabfilter-releases-pro-q-4-equalizer-plug-in)
