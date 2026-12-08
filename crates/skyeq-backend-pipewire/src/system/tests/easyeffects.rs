//! SkyEQ against `EasyEffects` (card R-3 §4): both measured by the same
//! code, from what each one outputs. Run by hand, one test at a time, in
//! release:
//! `cargo test --release -p skyeq-backend-pipewire --lib -- --ignored --test-threads 1 --nocapture easyeffects`.
//!
//! `EasyEffects` runs isolated. Its settings live in a private keyfile in a
//! temporary folder, so yours are never read or written. It processes no
//! app, listens only to a silent test input and sends only to a silent test
//! output. Every step checks that your default output and input stay as they
//! were and that nothing outside the test is linked to `EasyEffects`.

use std::f64::consts::{PI, TAU};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use skyeq_app::command::Command as Edit;
use skyeq_app::listen::{self, Feed, PinkNoise, SECTIONS};
use skyeq_app::state::{Sound, State, graphic_curve};
use skyeq_app::studio::Studio;
use skyeq_core::params::Transition;
use skyeq_core::units::{SampleRate, Unit};
use skyeq_engine::device::{ClassDefaults, DeviceClass, DeviceProfile};
use skyeq_engine::layout::{Bands, Layout};
use skyeq_engine::solver::MinimaxAdaptive;

use super::{
    CHANNELS, Graph, RATE, SINK, System, TestOutput, assert_sends_only_to, cpu_of, player_into,
    pulse_delays, skyeq_with, wait,
};

/// `EasyEffects`' own sink, where the test players play.
const EE_SINK: &str = "easyeffects_sink";

/// The rate as a SkyEQ unit.
const SKYEQ_RATE: SampleRate = SampleRate::Hz48000;

/// Frames in one second.
const SECOND: usize = RATE as usize;

/// Frames skipped after a signal arrives, so every filter has settled.
const SETTLE: usize = SECOND * 3 / 2;

/// Frames each accuracy measurement looks at.
const WINDOW: usize = 4 * SECOND;

/// Level of each accuracy tone (−45 dBFS): no limiter or guard acts on 61
/// of them at once, even with +12 dB everywhere.
const TONE: f64 = 0.005_623;

/// Level of the click and soak tone (−20 dBFS).
const LOUD_TONE: f64 = 0.1;

/// A departure from a smooth sine counted as a glitch (−80 dBFS).
const GLITCH: f64 = 1e-4;

/// SkyEQ's 31 band centres, Hz.
fn centres() -> Vec<f64> {
    (0..Layout::Bands31.count())
        .filter_map(|i| Layout::Bands31.band(i))
        .map(|b| b.center.get())
        .collect()
}

/// The 0.3 accuracy curves on 31 bands (experiment E2's smooth cases), and
/// flat.
fn curves() -> Vec<(&'static str, Vec<f64>)> {
    let bands = 0..31_u32;
    vec![
        ("flat", bands.clone().map(|_| 0.0).collect()),
        ("all +12", bands.clone().map(|_| 12.0).collect()),
        (
            "smile",
            bands
                .clone()
                .map(|k| 1.0 + 5.0 * (TAU * f64::from(k) / 30.0).cos())
                .collect(),
        ),
        (
            "one band +12",
            bands.map(|k| if k == 15 { 12.0 } else { 0.0 }).collect(),
        ),
    ]
}

/// Where accuracy is measured (E2's metric): every band centre and the
/// midpoint between neighbours on a log scale, with the curve's value there.
fn probes(gains: &[f64]) -> Vec<(f64, f64)> {
    let c = centres();
    let mut out = Vec::new();
    for (i, (f, g)) in c.iter().zip(gains).enumerate() {
        out.push((*f, *g));
        if let (Some(next), Some(next_gain)) = (c.get(i + 1), gains.get(i + 1)) {
            out.push(((f * next).sqrt(), (g + next_gain) / 2.0));
        }
    }
    out
}

/// A test SkyEQ running its real chain.
struct Skyeq {
    /// Its sink and output.
    system: System,
    /// Its sink's name.
    sink: String,
    /// Sends it new sounds.
    feed: Feed,
    /// Turns edits into sounds, as the window does.
    studio: Studio<MinimaxAdaptive>,
}

impl Skyeq {
    /// A test SkyEQ called `what` with `gains` on its 31 bands, for an
    /// unknown device (Protect's defaults: at most +6 dB of boost,
    /// −1 dBTP), sending only to `output`.
    fn start(what: &str, output: &str, gains: &[f64]) -> Self {
        let mut state = State::start();
        state.sound.curve = graphic_curve(Layout::Bands31, gains);
        let device = DeviceProfile::defaults(DeviceClass::Unknown, "comparison");
        let mut studio = Studio::new(state, MinimaxAdaptive, device, SKYEQ_RATE);
        let sound = studio
            .snapshot::<SECTIONS>(SKYEQ_RATE, Transition::Crossfade)
            .unwrap();
        let (feed, mut effect) = listen::open_effect(sound, SKYEQ_RATE).unwrap();
        let (system, sink) = skyeq_with(what, output, move |io: &mut [f32]| effect.process(io));
        assert_sends_only_to(&sink, output);
        Self {
            system,
            sink,
            feed,
            studio,
        }
    }

    /// Loads `gains` as a preset.
    fn load(&mut self, gains: &[f64]) {
        let mut sound = Sound::flat(Layout::Bands31);
        sound.curve = graphic_curve(Layout::Bands31, gains);
        let preset = Edit::ApplyPreset(Box::new(sound.to_preset("comparison")));
        let (_, next) = self
            .studio
            .command::<SECTIONS>(preset, SystemTime::now())
            .unwrap();
        self.feed.send(next);
    }
}

/// `EasyEffects`' limiter at its defaults, from its settings schema.
const LIMITER: &str = r#","limiter#0":{"bypass":false,"input-gain":0.0,"output-gain":0.0,"mode":"Herm Thin","oversampling":"None","dithering":"None","lookahead":5.0,"attack":5.0,"release":5.0,"threshold":0.0,"gain-boost":true,"sidechain-preamp":0.0,"stereo-link":100.0,"alr":false,"alr-attack":5.0,"alr-release":50.0,"alr-knee":0.0,"external-sidechain":false}"#;

/// An `EasyEffects` output preset: its equalizer with `gains` on SkyEQ's 31
/// band centres, each a bell one third-octave wide (Q 4.33, the bands'
/// spacing), followed by its limiter at its defaults if `limiter`.
fn ee_preset(gains: &[f64], limiter: bool) -> String {
    let ratio = 10_f64.powf(0.1);
    let q = ratio.sqrt() / (ratio - 1.0);
    let bands: Vec<String> = centres()
        .iter()
        .zip(gains)
        .enumerate()
        .map(|(i, (f, g))| {
            format!(
                r#""band{i}":{{"frequency":{f},"gain":{g},"q":{q},"type":"Bell","mode":"RLC (BT)","slope":"x1","solo":false,"mute":false,"width":4.0}}"#
            )
        })
        .collect();
    let (count, side) = (bands.len(), bands.join(","));
    let eq = format!(
        r#""equalizer#0":{{"bypass":false,"input-gain":0.0,"output-gain":0.0,"mode":"IIR","num-bands":{count},"split-channels":false,"balance":0.0,"pitch-left":0.0,"pitch-right":0.0,"left":{{{side}}},"right":{{{side}}}}}"#
    );
    let (order, limiter) = if limiter {
        (r#""equalizer#0","limiter#0""#, LIMITER)
    } else {
        (r#""equalizer#0""#, "")
    };
    format!(r#"{{"output":{{"blocklist":[],"plugins_order":[{order}],{eq}{limiter}}}}}"#)
}

/// Your default output and input, as PipeWire's `default` metadata lists
/// them (read only).
fn defaults() -> String {
    let out = Command::new("pw-metadata")
        .args(["-n", "default"])
        .output()
        .unwrap();
    let mut lines: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| l.contains("default.audio.") || l.contains("default.configured.audio."))
        .map(str::to_owned)
        .collect();
    lines.sort();
    lines.join("\n")
}

/// The `easyeffects` command, with its settings, presets, cache and data in
/// `dir`.
fn ee_command(dir: &Path) -> Command {
    let mut command = Command::new("easyeffects");
    command
        .env("GSETTINGS_BACKEND", "keyfile")
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("XDG_STATE_HOME", dir.join("state"))
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

/// True if a node called `name` belongs to `EasyEffects`.
fn is_ee(name: &str) -> bool {
    name.starts_with("ee_") || name.starts_with("easyeffects")
}

/// An isolated `EasyEffects`. It quits, and its folder goes, when dropped.
struct EasyEffects {
    /// Its private folder.
    dir: PathBuf,
    /// Its process.
    child: Child,
    /// Your defaults before it started.
    defaults: String,
}

impl EasyEffects {
    /// Starts `EasyEffects` sending only to `output` and listening only to
    /// `input`, with `presets` (name, JSON) ready to load; waits until its
    /// sink shows, then checks it is isolated.
    fn start(output: &str, input: &str, presets: &[(String, String)]) -> Self {
        let running = Command::new("pgrep")
            .args(["-x", "easyeffects"])
            .stdout(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        assert!(
            !running,
            "EasyEffects is already running: quit it first, the comparison starts its own"
        );
        let defaults = defaults();
        let dir =
            std::env::temp_dir().join(format!("skyeq_test_easyeffects_{}", std::process::id()));
        let settings = dir.join("config/glib-2.0/settings");
        let preset_dir = dir.join("config/easyeffects/output");
        std::fs::create_dir_all(&settings).unwrap();
        std::fs::create_dir_all(&preset_dir).unwrap();
        std::fs::write(
            settings.join("keyfile"),
            format!(
                "[com/github/wwmm/easyeffects]\nprocess-all-outputs=false\nprocess-all-inputs=false\n\n\
                 [com/github/wwmm/easyeffects/streamoutputs]\nuse-default-output-device=false\noutput-device='{output}'\n\n\
                 [com/github/wwmm/easyeffects/streaminputs]\nuse-default-input-device=false\ninput-device='{input}'\n"
            ),
        )
        .unwrap();
        for (name, json) in presets {
            std::fs::write(preset_dir.join(format!("{name}.json")), json).unwrap();
        }
        let before: Vec<String> = Graph::now().names.into_values().collect();
        let child = ee_command(&dir)
            .arg("--gapplication-service")
            .spawn()
            .unwrap();
        let ee = Self {
            dir,
            child,
            defaults,
        };
        assert!(
            wait(Duration::from_secs(10), || Graph::now().has(EE_SINK)).is_some(),
            "EasyEffects did not start"
        );
        std::thread::sleep(Duration::from_secs(1));
        let mut added: Vec<String> = Graph::now()
            .names
            .into_values()
            .filter(|n| !before.contains(n))
            .collect();
        added.sort();
        println!("EasyEffects added these nodes: {added:?}");
        ee.check();
        ee
    }

    /// Loads preset `name` and waits until `EasyEffects` has taken it.
    fn load(&self, name: &str) {
        let status = ee_command(&self.dir).args(["-l", name]).status().unwrap();
        assert!(status.success(), "easyeffects -l {name} failed");
        let keyfile = self.dir.join("config/glib-2.0/settings/keyfile");
        let taken = format!("last-used-output-preset='{name}'");
        let seen = wait(Duration::from_secs(3), || {
            std::fs::read_to_string(&keyfile).is_ok_and(|k| k.contains(&taken))
        });
        if seen.is_none() {
            println!("(EasyEffects did not record loading {name}; measured anyway)");
        }
        std::thread::sleep(Duration::from_millis(500));
        self.check();
    }

    /// Its process id.
    fn pid(&self) -> String {
        self.child.id().to_string()
    }

    /// Checks your defaults are unchanged and `EasyEffects` is linked only to
    /// itself and the test's nodes.
    fn check(&self) {
        assert_eq!(
            defaults(),
            self.defaults,
            "your default output or input changed"
        );
        let graph = Graph::now();
        let ours = |n: &str| is_ee(n) || n.starts_with("skyeq_test_");
        let outside: Vec<String> = graph
            .links
            .iter()
            .filter_map(|(a, b)| {
                let (a, b) = (graph.names.get(a)?, graph.names.get(b)?);
                ((is_ee(a) || is_ee(b)) && !(ours(a) && ours(b))).then(|| format!("{a} → {b}"))
            })
            .collect();
        assert!(
            outside.is_empty(),
            "EasyEffects is linked outside the test: {outside:?}"
        );
    }
}

impl Drop for EasyEffects {
    fn drop(&mut self) {
        let _ = ee_command(&self.dir).arg("-q").status();
        let quit = wait(Duration::from_secs(5), || {
            self.child.try_wait().is_ok_and(|s| s.is_some())
        });
        if quit.is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The frame where sound first arrives in interleaved `recorded`.
pub(super) fn first_sound(recorded: &[f32]) -> Option<usize> {
    recorded
        .iter()
        .position(|x| *x != 0.0)
        .map(|i| i / CHANNELS)
}

/// Forgets what `device` has recorded so far.
fn clear(device: &TestOutput) {
    device.recorded.lock().unwrap().clear();
}

/// `seconds` of every frequency in `freqs` at once, each at [`TONE`], the
/// same on both channels.
fn tones(freqs: &[f64], seconds: u32) -> Vec<f32> {
    let mut out = Vec::new();
    for n in 0..seconds * RATE {
        let t = f64::from(n) / f64::from(RATE);
        let x = freqs
            .iter()
            .zip(0_u32..)
            .map(|(f, k)| (TAU * f * t + PI * f64::from(k * k) / 61.0).sin())
            .sum::<f64>()
            * TONE;
        #[expect(clippy::cast_possible_truncation, reason = "a test signal")]
        out.extend([x as f32; CHANNELS]);
    }
    out
}

/// A sine of `freq` at [`LOUD_TONE`], the same on both channels, sample by
/// sample.
fn tone(freq: f64) -> impl FnMut() -> f32 + Send + 'static {
    let step = TAU * freq / f64::from(RATE);
    let (mut phase, mut channel) = (0.0_f64, 0);
    move || {
        #[expect(clippy::cast_possible_truncation, reason = "a test signal")]
        let x = (LOUD_TONE * phase.sin()) as f32;
        channel += 1;
        if channel == CHANNELS {
            channel = 0;
            phase = (phase + step) % TAU;
        }
        x
    }
}

/// Plays `samples` once, then silence.
pub(super) fn once(samples: Vec<f32>) -> impl FnMut() -> f32 + Send + 'static {
    let mut at = 0;
    move || {
        let s = samples.get(at).copied().unwrap_or(0.0);
        at += 1;
        s
    }
}

/// The level of `freq` in the left channel of `recorded`, over [`WINDOW`]
/// frames from frame `from`, in dB relative to [`TONE`]: a Hann-windowed
/// DFT at that frequency.
fn level_db(recorded: &[f32], freq: f64, from: usize) -> f64 {
    let step = TAU * freq / f64::from(RATE);
    let length = f64::from(u32::try_from(WINDOW).unwrap());
    let (mut re, mut im, mut weight) = (0.0, 0.0, 0.0);
    let part = &recorded[from * CHANNELS..(from + WINDOW) * CHANNELS];
    for (n, frame) in (0_u32..).zip(part.as_chunks::<CHANNELS>().0) {
        let n = f64::from(n);
        let w = 0.5 - 0.5 * (TAU * n / length).cos();
        let x = f64::from(frame[0]) * w;
        re += x * (step * n).cos();
        im -= x * (step * n).sin();
        weight += w;
    }
    20.0 * (2.0 * re.hypot(im) / weight / TONE).log10()
}

/// Plays the tones of `freqs` into `sink` and returns each one's level at
/// `device`, dB relative to what was played.
fn response(what: &str, sink: &str, device: &TestOutput, freqs: &[f64]) -> Vec<f64> {
    clear(device);
    let player = player_into(what, sink, once(tones(freqs, 6)));
    let enough =
        |r: &[f32]| first_sound(r).is_some_and(|s| r.len() / CHANNELS >= s + SETTLE + WINDOW);
    assert!(
        wait(Duration::from_secs(15), || enough(&device.recorded())).is_some(),
        "the tones did not arrive"
    );
    player.stop();
    let recorded = device.recorded();
    let from = first_sound(&recorded).unwrap() + SETTLE;
    freqs
        .iter()
        .map(|f| level_db(&recorded, *f, from))
        .collect()
}

/// How far `measured` is from `wanted`, dB: the worst error; the worst
/// once the one level offset that fits best is taken out (the shape); and
/// that offset.
fn errors(measured: &[f64], wanted: &[f64]) -> [f64; 3] {
    let (lo, hi) = measured
        .iter()
        .zip(wanted)
        .map(|(m, w)| m - w)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), d| {
            (lo.min(d), hi.max(d))
        });
    [
        lo.abs().max(hi.abs()),
        (hi - lo) / 2.0,
        f64::midpoint(hi, lo),
    ]
}

#[test]
#[ignore = "needs PipeWire and EasyEffects; run by hand (silent)"]
fn curve_accuracy() {
    let curves = curves();
    let freqs: Vec<f64> = probes(&[0.0; 31]).iter().map(|p| p.0).collect();
    let wanted = |gains: &[f64]| -> Vec<f64> { probes(gains).iter().map(|p| p.1).collect() };

    let device = TestOutput::new("ee_curve_skyeq_device");
    let mut skyeq = Vec::new();
    for (i, (_, gains)) in curves.iter().enumerate() {
        let skyeq_eq = Skyeq::start(&format!("ee_curve_sink_{i}"), &device.name, gains);
        let measured = response("ee_curve_player", &skyeq_eq.sink, &device, &freqs);
        skyeq_eq.system.stop();
        skyeq.push(errors(&measured, &wanted(gains)));
    }
    drop(device);

    let output = TestOutput::new("ee_curve_device");
    let input = TestOutput::input("ee_mic");
    let presets: Vec<(String, String)> = curves
        .iter()
        .enumerate()
        .map(|(i, (_, g))| (format!("skyeq_curve_{i}"), ee_preset(g, false)))
        .collect();
    let ee = EasyEffects::start(&output.name, &input.name, &presets);
    let mut theirs = Vec::new();
    for (i, (_, gains)) in curves.iter().enumerate() {
        ee.load(&format!("skyeq_curve_{i}"));
        let measured = response("ee_curve_player", EE_SINK, &output, &freqs);
        theirs.push(errors(&measured, &wanted(gains)));
    }
    ee.check();
    drop(ee);

    println!(
        "dB at {} points (centres and midpoints): worst error / shape error / level",
        freqs.len()
    );
    for (((name, _), s), e) in curves.iter().zip(&skyeq).zip(&theirs) {
        println!(
            "{name:>13}: SkyEQ {:.2} / {:.2} / {:+.2}   EasyEffects {:.2} / {:.2} / {:+.2}",
            s[0], s[1], s[2], e[0], e[1], e[2]
        );
    }
    for (s, (name, _)) in skyeq.iter().zip(&curves) {
        assert!(s[1] <= 1.0, "SkyEQ's {name} shape is off by {:.2} dB", s[1]);
    }
}

/// The highest true peak in interleaved `recorded`, dBTP: each channel 4×
/// oversampled with a Blackman-windowed sinc, 16 taps per phase.
fn true_peak_db(recorded: &[f32]) -> f64 {
    let phases: Vec<Vec<f64>> = (1..4_u32)
        .map(|p| {
            let frac = f64::from(p) / 4.0;
            (-7..=8_i32)
                .map(|k| {
                    let t = frac - f64::from(k);
                    let window = 0.42 + 0.5 * (PI * t / 8.0).cos() + 0.08 * (TAU * t / 8.0).cos();
                    (PI * t).sin() / (PI * t) * window
                })
                .collect()
        })
        .collect();
    let mut peak = 0.0_f64;
    for channel in 0..CHANNELS {
        let x: Vec<f64> = recorded
            .iter()
            .skip(channel)
            .step_by(CHANNELS)
            .map(|s| f64::from(*s))
            .collect();
        for w in x.windows(16) {
            peak = peak.max(w[7].abs());
            for taps in &phases {
                peak = peak.max(w.iter().zip(taps).map(|(a, b)| a * b).sum::<f64>().abs());
            }
        }
    }
    20.0 * peak.log10()
}

/// The CPU time every `pipewire` daemon has used so far.
fn pipewire_cpu() -> Duration {
    std::fs::read_dir("/proc")
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| {
            std::fs::read_to_string(e.path().join("comm")).is_ok_and(|c| c.trim() == "pipewire")
        })
        .map(|e| cpu_of(&e.file_name().to_string_lossy()))
        .sum()
}

/// What playing the full-scale track measured.
struct Loud {
    /// True peak at the output, dBTP.
    true_peak: f64,
    /// Share of output samples beyond full scale, %.
    over: f64,
    /// Share of one core: this test process, `EasyEffects`, the `PipeWire`
    /// daemon, %.
    cpu: [f64; 3],
}

/// Plays `track` into `sink` and measures what reaches `device`.
fn loud_run(
    what: &str,
    sink: &str,
    device: &TestOutput,
    track: &[f32],
    ee: Option<&EasyEffects>,
) -> Loud {
    clear(device);
    let ee_cpu = || ee.map_or(Duration::ZERO, |e| cpu_of(&e.pid()));
    let before = [cpu_of("self"), ee_cpu(), pipewire_cpu()];
    let began = Instant::now();
    let player = player_into(what, sink, once(track.to_vec()));
    std::thread::sleep(Duration::from_secs(31));
    let after = [cpu_of("self"), ee_cpu(), pipewire_cpu()];
    let wall = began.elapsed().as_secs_f64();
    player.stop();
    let recorded = device.recorded();
    let over = recorded.iter().filter(|x| x.abs() > 1.0).count();
    #[expect(clippy::cast_precision_loss, reason = "a share, any precision is fine")]
    let over = over as f64 / recorded.len().max(1) as f64 * 100.0;
    let mut cpu = [0.0; 3];
    for ((c, a), b) in cpu.iter_mut().zip(after).zip(before) {
        *c = a.saturating_sub(b).as_secs_f64() / wall * 100.0;
    }
    Loud {
        true_peak: true_peak_db(&recorded),
        over,
        cpu,
    }
}

/// `seconds` of pink noise scaled so its highest sample is exactly full
/// scale, the same on both channels: a loud modern track.
fn full_scale_track(seconds: u32) -> Vec<f32> {
    let mut noise = PinkNoise::new();
    let mono: Vec<f32> = (0..seconds * RATE).map(|_| noise.next_sample()).collect();
    let peak = mono.iter().fold(0.0_f32, |p, x| p.max(x.abs()));
    mono.iter().flat_map(|x| [x / peak; CHANNELS]).collect()
}

/// A latency line: frames and ms after the direct copy.
fn latency_line(delays: &[usize]) -> String {
    let worst = delays.iter().copied().max().unwrap_or(0);
    let ms = f64::from(u32::try_from(worst).unwrap_or(u32::MAX)) * 1000.0 / f64::from(RATE);
    format!("{worst} frames ({ms:.1} ms), pulses {delays:?}")
}

#[test]
#[ignore = "needs PipeWire and EasyEffects; run by hand (silent)"]
fn clipping_latency_and_cpu() {
    let track = full_scale_track(30);
    let flat = vec![0.0; 31];
    let boost = vec![12.0; 31];

    let device = TestOutput::new("ee_loud_skyeq_device");
    let mut skyeq_eq = Skyeq::start("ee_loud_sink", &device.name, &flat);
    let skyeq_delays = pulse_delays("ee_latency_player", &skyeq_eq.sink, &device);
    skyeq_eq.load(&boost);
    std::thread::sleep(Duration::from_millis(500));
    let skyeq = loud_run("ee_loud_player", &skyeq_eq.sink, &device, &track, None);
    let gaps = skyeq_eq.system.gaps();
    skyeq_eq.system.stop();
    drop(device);

    let output = TestOutput::new("ee_loud_device");
    let input = TestOutput::input("ee_mic");
    let presets = [
        ("skyeq_flat".to_owned(), ee_preset(&flat, false)),
        ("skyeq_boost".to_owned(), ee_preset(&boost, false)),
        ("skyeq_boost_limiter".to_owned(), ee_preset(&boost, true)),
    ];
    let ee = EasyEffects::start(&output.name, &input.name, &presets);
    ee.load("skyeq_flat");
    let ee_delays = pulse_delays("ee_latency_player", EE_SINK, &output);
    ee.load("skyeq_boost");
    let plain = loud_run("ee_loud_player", EE_SINK, &output, &track, Some(&ee));
    ee.load("skyeq_boost_limiter");
    let limited = loud_run("ee_loud_player", EE_SINK, &output, &track, Some(&ee));
    ee.check();
    drop(ee);

    println!("added latency, after a direct copy of each pulse:");
    println!("  SkyEQ       {}", latency_line(&skyeq_delays));
    println!("  EasyEffects {}", latency_line(&ee_delays));
    println!(
        "full-scale pink noise, +12 dB on every band, 30 s: true peak, samples beyond full scale, CPU (% of one core: test process / EasyEffects / PipeWire daemon)"
    );
    for (name, l) in [
        ("SkyEQ", &skyeq),
        ("EasyEffects", &plain),
        ("EasyEffects + its limiter", &limited),
    ] {
        println!(
            "  {name:<26} {:+.2} dBTP, {:.3} %, CPU {:.2} / {:.2} / {:.2}",
            l.true_peak, l.over, l.cpu[0], l.cpu[1], l.cpu[2]
        );
    }
    assert_eq!(gaps, 0, "dropouts SkyEQ caused");
    assert!(skyeq.true_peak < -0.5, "SkyEQ let a peak through");
}

/// How far `y` is from what a sine's recurrence `y[n] = k·y[n−1] − y[n−2]`
/// predicts from the two samples before it, `last`.
fn departure(k: f64, last: [f64; 2], y: f64) -> f64 {
    (y - k * last[1] + last[0]).abs()
}

/// The sine recurrence's `k` for `freq`.
fn recurrence(freq: f64) -> f64 {
    2.0 * (TAU * freq / f64::from(RATE)).cos()
}

/// The largest [`departure`] from a smooth sine of `freq` in the left
/// channel of `recorded`, frames `from` to `to`, dBFS. A click, or a lost
/// or repeated frame, shows as a large one.
fn departure_db(recorded: &[f32], freq: f64, from: usize, to: usize) -> f64 {
    let k = recurrence(freq);
    let left: Vec<f64> = recorded
        .iter()
        .step_by(CHANNELS)
        .map(|x| f64::from(*x))
        .collect();
    let worst = left[from - 2..to.min(left.len())]
        .windows(3)
        .map(|w| departure(k, [w[0], w[1]], w[2]))
        .fold(0.0, f64::max);
    20.0 * worst.max(1e-12).log10()
}

/// Plays a tone of `freq` into `sink`, changes the preset twice, two seconds
/// apart (`change(0)`, then `change(1)`), and returns the largest departure
/// from a smooth tone at `device`: before the first change, and across both.
fn click_run(
    what: &str,
    sink: &str,
    device: &TestOutput,
    freq: f64,
    mut change: impl FnMut(usize),
) -> (f64, f64) {
    clear(device);
    let player = player_into(what, sink, tone(freq));
    assert!(
        wait(Duration::from_secs(5), || first_sound(&device.recorded())
            .is_some())
        .is_some(),
        "the tone did not arrive"
    );
    std::thread::sleep(Duration::from_secs(2));
    change(0);
    std::thread::sleep(Duration::from_secs(2));
    change(1);
    std::thread::sleep(Duration::from_secs(2));
    let recorded = device.recorded();
    player.stop();
    let start = first_sound(&recorded).unwrap() + SECOND;
    (
        departure_db(&recorded, freq, start, start + SECOND * 9 / 10),
        departure_db(&recorded, freq, start, recorded.len() / CHANNELS),
    )
}

#[test]
#[ignore = "needs PipeWire and EasyEffects; run by hand (silent)"]
fn clicks_when_the_preset_changes() {
    let freq = centres()[15];
    let flat = vec![0.0; 31];
    let one = curves()[3].1.clone();

    let device = TestOutput::new("ee_click_skyeq_device");
    let mut skyeq_eq = Skyeq::start("ee_click_sink", &device.name, &flat);
    let sink = skyeq_eq.sink.clone();
    let skyeq = click_run("ee_click_player", &sink, &device, freq, |i| {
        skyeq_eq.load(if i == 0 { &one } else { &flat });
    });
    let gaps = skyeq_eq.system.gaps();
    skyeq_eq.system.stop();
    drop(device);

    let output = TestOutput::new("ee_click_device");
    let input = TestOutput::input("ee_mic");
    let presets = [
        ("skyeq_flat".to_owned(), ee_preset(&flat, false)),
        ("skyeq_one".to_owned(), ee_preset(&one, false)),
    ];
    let ee = EasyEffects::start(&output.name, &input.name, &presets);
    ee.load("skyeq_flat");
    let theirs = click_run("ee_click_player", EE_SINK, &output, freq, |i| {
        ee.load(if i == 0 { "skyeq_one" } else { "skyeq_flat" });
    });
    ee.check();
    drop(ee);

    println!(
        "a {freq:.0} Hz tone at −20 dBFS, flat → one band +12 → flat: largest departure from a smooth tone, before any change / across the changes"
    );
    println!("  SkyEQ       {:.1} / {:.1} dBFS", skyeq.0, skyeq.1);
    println!("  EasyEffects {:.1} / {:.1} dBFS", theirs.0, theirs.1);
    assert_eq!(gaps, 0, "dropouts SkyEQ caused");
    assert!(skyeq.1 < -60.0, "SkyEQ clicked: {:.1} dBFS", skyeq.1);
}

/// Checks, as it arrives, that a tone stays a smooth sine (see
/// [`departure`]): lost, repeated or inserted frames break it.
struct Smooth {
    /// The tone's recurrence.
    k: f64,
    /// The two samples before.
    last: [f64; 2],
    /// Frames since the tone arrived.
    frames: u64,
    /// Frames that departed by more than [`GLITCH`].
    glitches: u64,
    /// The first of them.
    first: Option<u64>,
    /// The largest departure.
    worst: f64,
}

impl Smooth {
    /// A check for a tone of `freq`.
    fn new(freq: f64) -> Self {
        Self {
            k: recurrence(freq),
            last: [0.0; 2],
            frames: 0,
            glitches: 0,
            first: None,
            worst: 0.0,
        }
    }

    /// Checks the next samples received (interleaved, left channel).
    fn take(&mut self, samples: &[f32]) {
        for frame in samples.as_chunks::<CHANNELS>().0 {
            let y = f64::from(frame[0]);
            if self.frames == 0 && y == 0.0 {
                continue;
            }
            self.frames += 1;
            if self.frames > SECOND as u64 {
                let d = departure(self.k, self.last, y);
                self.worst = self.worst.max(d);
                if d > GLITCH {
                    self.glitches += 1;
                    self.first.get_or_insert(self.frames);
                }
            }
            self.last = [self.last[1], y];
        }
    }

    /// A report line.
    fn line(&self, wall: Duration) -> String {
        #[expect(clippy::cast_precision_loss, reason = "a share, any precision is fine")]
        let arrived = self.frames as f64 / (wall.as_secs_f64() * f64::from(RATE)) * 100.0;
        format!(
            "{} frames, {} glitches (first at {:?}), largest departure {:.1} dBFS, {arrived:.3} % of the frames played arrived",
            self.frames,
            self.glitches,
            self.first,
            20.0 * self.worst.max(1e-12).log10()
        )
    }
}

/// A silent test output checking a tone of `freq` with `check`.
fn smooth_output(what: &str, check: &Arc<Mutex<Smooth>>) -> TestOutput {
    let check = Arc::clone(check);
    TestOutput::start(
        what,
        SINK,
        Arc::default(),
        Box::new(move |samples| {
            if let Ok(mut c) = check.lock() {
                c.take(samples);
            }
        }),
    )
}

#[test]
#[ignore = "needs PipeWire and EasyEffects; run by hand (silent); SKYEQ_SOAK_SECONDS sets the length, 3600 by default"]
fn an_hour_side_by_side() {
    let seconds = std::env::var("SKYEQ_SOAK_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3600);
    let freq = centres()[15];
    let smile = curves()[2].1.clone();
    let ours = Arc::new(Mutex::new(Smooth::new(freq)));
    let theirs = Arc::new(Mutex::new(Smooth::new(freq)));
    let skyeq_device = smooth_output("ee_soak_skyeq_device", &ours);
    let ee_device = smooth_output("ee_soak_device", &theirs);
    let input = TestOutput::input("ee_mic");

    let skyeq_eq = Skyeq::start("ee_soak_sink", &skyeq_device.name, &smile);
    let (system, sink) = (skyeq_eq.system, skyeq_eq.sink);
    let ee = EasyEffects::start(
        &ee_device.name,
        &input.name,
        &[("skyeq_smile".to_owned(), ee_preset(&smile, false))],
    );
    ee.load("skyeq_smile");
    let skyeq_player = player_into("ee_soak_skyeq_player", &sink, tone(freq));
    let ee_player = player_into("ee_soak_player", EE_SINK, tone(freq));

    let before = [cpu_of("self"), cpu_of(&ee.pid()), pipewire_cpu()];
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(seconds) {
        std::thread::sleep(Duration::from_secs(60).min(Duration::from_secs(seconds)));
        ee.check();
        let wall = began.elapsed();
        println!(
            "{:>5} s: SkyEQ {}, {} dropouts SkyEQ counted; EasyEffects {}",
            wall.as_secs(),
            ours.lock().unwrap().line(wall),
            system.gaps(),
            theirs.lock().unwrap().line(wall)
        );
    }
    let wall = began.elapsed();
    let after = [cpu_of("self"), cpu_of(&ee.pid()), pipewire_cpu()];
    let (skyeq_line, skyeq_glitches) = {
        let c = ours.lock().unwrap();
        (c.line(wall), c.glitches)
    };
    let ee_line = theirs.lock().unwrap().line(wall);
    let gaps = system.gaps();
    skyeq_player.stop();
    ee_player.stop();
    system.stop();
    drop(ee);

    let share =
        |i: usize| after[i].saturating_sub(before[i]).as_secs_f64() / wall.as_secs_f64() * 100.0;
    println!(
        "after {wall:?}:\n  SkyEQ       {skyeq_line}, {gaps} dropouts SkyEQ counted\n  EasyEffects {ee_line}\n  CPU, % of one core: this test (both players, SkyEQ, both checkers) {:.2}, EasyEffects {:.2}, PipeWire daemon {:.2}",
        share(0),
        share(1),
        share(2)
    );
    assert_eq!(skyeq_glitches, 0, "SkyEQ's output was not smooth");
    assert_eq!(gaps, 0, "dropouts SkyEQ caused");
}

/// Card R-4's exit test: the window never blocks the sound. SkyEQ's real
/// chain plays a tone; the thread holding the window's side (the feed and
/// the analyzer's tap) is kept busy for 2 s, reading nothing. The tone must
/// stay smooth, and the tap must fill and drop rather than wait.
#[test]
#[ignore = "needs PipeWire; run by hand (silent)"]
fn a_stalled_window_never_blocks_the_sound() {
    let freq = centres()[15];
    let smile = curves()[2].1.clone();
    let ours = Arc::new(Mutex::new(Smooth::new(freq)));
    let device = smooth_output("stall_device", &ours);
    let mut skyeq = Skyeq::start("stall_sink", &device.name, &smile);
    let player = player_into("stall_player", &skyeq.sink, tone(freq));
    let began = Instant::now();
    std::thread::sleep(Duration::from_secs(2));
    let mut frames = Vec::new();
    skyeq.feed.tapped(&mut frames);
    let stalled = Instant::now();
    while stalled.elapsed() < Duration::from_secs(2) {
        std::hint::spin_loop();
    }
    skyeq.feed.tapped(&mut frames);
    let held = frames.len();
    std::thread::sleep(Duration::from_secs(2));
    skyeq.feed.tapped(&mut frames);
    let wall = began.elapsed();
    let (line, glitches) = {
        let c = ours.lock().unwrap();
        (c.line(wall), c.glitches)
    };
    let gaps = skyeq.system.gaps();
    player.stop();
    skyeq.system.stop();
    println!("window stalled 2 s: {line}, {gaps} dropouts; the tap held {held} frames");
    assert_eq!(glitches, 0, "the tone was not smooth");
    assert_eq!(gaps, 0, "dropouts SkyEQ caused");
    assert_eq!(
        held,
        listen::TAP_SLOTS,
        "the tap filled and dropped, never waited"
    );
    assert!(!frames.is_empty(), "the tap runs again after the stall");
}
