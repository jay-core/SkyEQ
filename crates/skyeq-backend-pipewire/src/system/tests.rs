//! Tests of the system-wide sound with a real PipeWire (card R-3). Run by
//! hand: `cargo test -p skyeq-backend-pipewire -- --ignored --test-threads 1`.
//!
//! They are silent and never touch your default output. Each makes its own
//! temporary outputs (null sinks, which play nothing) and sends to them with
//! `node.dont-reconnect`, so a test signal is never moved to your speakers.
//! The one exception is the crash test's app, which must be free to move: it
//! plays digital silence only.

use std::cell::RefCell;
use std::collections::HashMap;
use std::process::{Child, Command};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pipewire as pw;
use pw::properties::properties;
use pw::spa::pod::Pod;
use pw::types::ObjectType;

use super::path::read;
use super::{Config, System, start};
use crate::{
    CHANNELS, Connection, MAX_FRAMES, Playback, StreamError, Target, connect, format, hold_unity,
    play,
};

mod easyeffects;
mod loopback;

/// The test rate.
const RATE: u32 = 48_000;

/// A test node that plays to nothing.
const SINK: &str = "Audio/Sink";

/// A test node that records from nothing.
const SOURCE: &str = "Audio/Source/Virtual";

/// A test node's name. Fixed from run to run: `WirePlumber` 0.4 remembers
/// every node's volume by name, so its memory of SkyEQ's tests stays a
/// handful of entries however often they run.
fn unique(what: &str) -> String {
    format!("skyeq_test_{what}")
}

/// Polls `ok` every 20 ms until it holds or `limit` passes; returns how long
/// it took.
fn wait(limit: Duration, mut ok: impl FnMut() -> bool) -> Option<Duration> {
    let start = Instant::now();
    while start.elapsed() < limit {
        if ok() {
            return Some(start.elapsed());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

/// Waits until PipeWire has handled everything sent on `core` so far.
fn sync(mainloop: &pw::main_loop::MainLoopRc, core: &pw::core::CoreRc) {
    let done = core.sync(0).unwrap();
    let _listener = core
        .add_listener_local()
        .done({
            let mainloop = mainloop.clone();
            move |id, seq| {
                if id == pw::core::PW_ID_CORE && seq == done {
                    mainloop.quit();
                }
            }
        })
        .register();
    mainloop.run();
}

/// One port in PipeWire's graph.
struct Port {
    /// Its global id.
    id: u32,
    /// Its node's id.
    node: u32,
    /// It sends (else it receives).
    out: bool,
    /// Its channel, such as `FL`.
    channel: String,
}

/// PipeWire's graph now.
#[derive(Default)]
struct Graph {
    /// Node names by id.
    names: HashMap<u32, String>,
    /// Links, from node id to node id.
    links: Vec<(u32, u32)>,
    /// Ports, monitors left out.
    ports: Vec<Port>,
}

impl Graph {
    /// Reads the graph with one round trip.
    fn now() -> Self {
        let (mainloop, _context, core) = connect().unwrap();
        let registry = core.get_registry_rc().unwrap();
        let graph: Rc<RefCell<Self>> = Rc::default();
        let _listener = registry
            .add_listener_local()
            .global({
                let graph = Rc::clone(&graph);
                move |obj| {
                    let Some(props) = obj.props else { return };
                    graph.borrow_mut().add(&obj.type_, obj.id, props);
                }
            })
            .register();
        sync(&mainloop, &core);
        graph.take()
    }

    /// Records one object from the registry.
    fn add(&mut self, kind: &ObjectType, id: u32, props: &pw::spa::utils::dict::DictRef) {
        let number = |k| props.get(k).and_then(|v: &str| v.parse().ok());
        match kind {
            ObjectType::Node => {
                if let Some(name) = props.get("node.name") {
                    self.names.insert(id, name.to_owned());
                }
            }
            ObjectType::Link => {
                if let (Some(a), Some(b)) = (number("link.output.node"), number("link.input.node"))
                {
                    self.links.push((a, b));
                }
            }
            ObjectType::Port if props.get("port.monitor") != Some("true") => {
                if let (Some(node), Some(channel)) = (number("node.id"), props.get("audio.channel"))
                {
                    self.ports.push(Port {
                        id,
                        node,
                        out: props.get("port.direction") == Some("out"),
                        channel: channel.to_owned(),
                    });
                }
            }
            _ => {}
        }
    }

    /// True if a node called `name` exists.
    fn has(&self, name: &str) -> bool {
        self.names.values().any(|n| n == name)
    }

    /// The node id and port id of the node called `name`'s `channel` port,
    /// sending or receiving.
    fn port(&self, name: &str, out: bool, channel: &str) -> Option<(u32, u32)> {
        let node = self
            .names
            .iter()
            .find(|(_, n)| *n == name)
            .map(|(id, _)| *id)?;
        self.ports
            .iter()
            .find(|p| p.node == node && p.out == out && p.channel == channel)
            .map(|p| (node, p.id))
    }

    /// The nodes the node called `from` sends to, by name.
    fn peers(&self, from: &str) -> Vec<String> {
        let mut out: Vec<String> = self
            .links
            .iter()
            .filter(|(a, _)| self.names.get(a).is_some_and(|n| n == from))
            .filter_map(|(_, b)| self.names.get(b).cloned())
            .collect();
        out.sort();
        out.dedup();
        out
    }
}

/// The nodes the node called `from` sends to now.
fn peers(from: &str) -> Vec<String> {
    Graph::now().peers(from)
}

/// A link the test made between two ports. It goes away when dropped.
struct TestLink {
    /// The link.
    _link: pw::link::Link,
    /// The connection that owns it.
    _connection: Connection,
}

impl TestLink {
    /// Links port `from` to port `to` (node id, port id).
    fn new(from: (u32, u32), to: (u32, u32)) -> Self {
        let (mainloop, context, core) = connect().unwrap();
        let link = core
            .create_object::<pw::link::Link>(
                "link-factory",
                &properties! {
                    *pw::keys::LINK_OUTPUT_NODE => from.0.to_string(),
                    *pw::keys::LINK_OUTPUT_PORT => from.1.to_string(),
                    *pw::keys::LINK_INPUT_NODE => to.0.to_string(),
                    *pw::keys::LINK_INPUT_PORT => to.1.to_string(),
                    "object.linger" => "false",
                },
            )
            .unwrap();
        sync(&mainloop, &core);
        Self {
            _link: link,
            _connection: (mainloop, context, core),
        }
    }
}

/// What a test output does with what it receives (interleaved stereo).
type Consume = Box<dyn FnMut(&[f32]) + Send>;

/// A temporary silent output (a null sink) that records what reaches it,
/// or a silent input (a virtual source). It and its recorder go away when
/// dropped.
struct TestOutput {
    /// Its `node.name`.
    name: String,
    /// What it received, interleaved stereo.
    recorded: Arc<Mutex<Vec<f32>>>,
    /// Frames in the latest buffer it received: the graph's period.
    period: Arc<AtomicUsize>,
    /// Stops its thread.
    quit: pw::channel::Sender<()>,
    /// Its thread.
    thread: Option<std::thread::JoinHandle<()>>,
}

impl TestOutput {
    /// Makes the output, recording everything, and waits until PipeWire
    /// shows it.
    fn new(what: &str) -> Self {
        let recorded: Arc<Mutex<Vec<f32>>> = Arc::default();
        let store = Arc::clone(&recorded);
        Self::start(
            what,
            SINK,
            recorded,
            Box::new(move |samples| {
                if let Ok(mut all) = store.lock() {
                    all.extend_from_slice(samples);
                }
            }),
        )
    }

    /// Makes the output, handing what it receives to `check` instead of
    /// keeping it.
    fn checking(what: &str, check: Arc<Mutex<Check>>) -> Self {
        Self::start(
            what,
            SINK,
            Arc::default(),
            Box::new(move |samples| {
                if let Ok(mut check) = check.lock() {
                    check.take(samples);
                }
            }),
        )
    }

    /// Makes a temporary silent input (a virtual source playing nothing) and
    /// waits until PipeWire shows it.
    fn input(what: &str) -> Self {
        Self::start(what, SOURCE, Arc::default(), Box::new(|_| {}))
    }

    /// Makes the node, of media class `class`, with `consume`, and waits
    /// until PipeWire shows it.
    fn start(
        what: &str,
        class: &'static str,
        recorded: Arc<Mutex<Vec<f32>>>,
        mut consume: Consume,
    ) -> Self {
        let name = unique(what);
        let period = Arc::new(AtomicUsize::new(0));
        let (quit, quit_rx) = pw::channel::channel::<()>();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let thread = std::thread::spawn({
            let name = name.clone();
            let period = Arc::clone(&period);
            let consume = Box::new(move |samples: &[f32]| {
                period.fetch_max(samples.len() / CHANNELS, Ordering::Relaxed);
                consume(samples);
            });
            move || {
                if let Err(e) = host(&name, class, consume, quit_rx, &ready_tx) {
                    let _ = ready_tx.send(Err(e));
                }
            }
        });
        ready_rx.recv().unwrap().unwrap();
        let output = Self {
            name,
            recorded,
            period,
            quit,
            thread: Some(thread),
        };
        assert!(
            wait(Duration::from_secs(5), || Graph::now().has(&output.name)).is_some(),
            "the test output never appeared"
        );
        output
    }

    /// Everything recorded so far.
    fn recorded(&self) -> Vec<f32> {
        self.recorded.lock().unwrap().clone()
    }
}

impl Drop for TestOutput {
    fn drop(&mut self) {
        let _ = self.quit.send(());
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The test node's thread: a null node of media class `class`, and a stream
/// recording it (a sink's monitor, or what a source sends). The stream is
/// connected only once the node has its ports: before that `WirePlumber`
/// has not set the node up, finds no target and ends the stream.
fn host(
    name: &str,
    class: &'static str,
    consume: Consume,
    quit: pw::channel::Receiver<()>,
    ready: &std::sync::mpsc::Sender<Result<(), StreamError>>,
) -> Result<(), StreamError> {
    let (mainloop, _context, core) = connect()?;
    let sink = class == SINK;
    let _null_node: pw::node::Node = core.create_object(
        "adapter",
        &properties! {
            "factory.name" => "support.null-audio-sink",
            *pw::keys::NODE_NAME => name,
            *pw::keys::NODE_DESCRIPTION => if sink { "SkyEQ test output (silent)" } else { "SkyEQ test input (silent)" },
            *pw::keys::MEDIA_CLASS => class,
            *pw::keys::AUDIO_CHANNELS => "2",
            "audio.position" => "FL,FR",
            "object.linger" => "false",
            "state.restore-props" => "false",
            "state.restore-target" => "false",
        },
    )?;
    sync(&mainloop, &core);
    let configured = wait(Duration::from_secs(5), || {
        Graph::now().port(name, false, "FL").is_some()
    });
    if configured.is_none() {
        return Err(StreamError::PipeWire(format!("{name} never got its ports")));
    }
    let monitor = pw::stream::StreamBox::new(
        &core,
        &format!("{name}_recorder"),
        properties! {
            *pw::keys::MEDIA_TYPE => "Audio",
            *pw::keys::MEDIA_CATEGORY => "Capture",
            "stream.capture.sink" => if sink { "true" } else { "false" },
            "target.object" => name,
            "node.dont-reconnect" => "true",
            "state.restore-props" => "false",
            "state.restore-target" => "false",
        },
    )?;
    let mut scratch = vec![0.0_f32; MAX_FRAMES * CHANNELS];
    let _listener = monitor
        .add_local_listener_with_user_data(consume)
        .process(move |stream, consume| {
            if let Some(mut buffer) = stream.dequeue_buffer() {
                let n = read(&mut buffer, &mut scratch);
                if let Some(samples) = scratch.get(..n) {
                    consume(samples);
                }
            }
        })
        .param_changed(|stream, _, id, param| hold_unity(stream, id, param))
        .register()?;
    let bytes = format(RATE)?;
    let pod = Pod::from_bytes(&bytes).ok_or_else(|| StreamError::PipeWire("pod".into()))?;
    monitor.connect(
        pw::spa::utils::Direction::Input,
        None,
        pw::stream::StreamFlags::AUTOCONNECT | pw::stream::StreamFlags::MAP_BUFFERS,
        &mut [pod],
    )?;
    let looper = mainloop.clone();
    let _quit = quit.attach(mainloop.loop_(), move |()| looper.quit());
    let _ = ready.send(Ok(()));
    mainloop.run();
    Ok(())
}

/// A stateful test effect (a one-pole filter per side): any lost, repeated
/// or reordered frame changes every sample after it.
fn effect() -> impl FnMut(&mut [f32]) + Send + 'static {
    let mut state = [0.0_f32; CHANNELS];
    move |io: &mut [f32]| {
        for frame in io.as_chunks_mut::<CHANNELS>().0 {
            for (x, y) in frame.iter_mut().zip(state.iter_mut()) {
                *y = 0.5 * *x + 0.5 * *y;
                *x = *y;
            }
        }
    }
}

/// Test noise at about −12 dBFS, never exactly zero, the same every run.
struct Noise(u32);

impl Default for Noise {
    fn default() -> Self {
        Self(0x9e37_79b9)
    }
}

impl Noise {
    /// The next sample.
    fn next_sample(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        #[expect(clippy::cast_precision_loss, reason = "test noise, any value is fine")]
        let x = (self.0 as f32 / u32::MAX as f32 - 0.5) * 0.5;
        if x == 0.0 { 0.1 } else { x }
    }
}

/// `frames` frames of test noise.
fn signal(frames: usize) -> Vec<f32> {
    let mut noise = Noise::default();
    (0..frames * CHANNELS)
        .map(|_| noise.next_sample())
        .collect()
}

/// Checks, as it arrives, that a test output receives the test noise
/// exactly: every sample, in order, none lost or repeated.
#[derive(Default)]
struct Check {
    /// The noise expected next.
    noise: Noise,
    /// The noise has started arriving.
    started: bool,
    /// Samples checked.
    samples: u64,
    /// Samples that were not the expected ones.
    wrong: u64,
    /// The first of them.
    first_wrong: Option<u64>,
}

impl Check {
    /// Checks the next samples received.
    fn take(&mut self, samples: &[f32]) {
        for s in samples {
            if !self.started && *s == 0.0 {
                continue;
            }
            self.started = true;
            if s.to_bits() != self.noise.next_sample().to_bits() {
                self.wrong += 1;
                self.first_wrong.get_or_insert(self.samples);
            }
            self.samples += 1;
        }
    }
}

/// The CPU time process `pid` (or `self`) has used so far (user and system),
/// read from `/proc` in ticks of 10 ms.
fn cpu_of(pid: &str) -> Duration {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let after_name = stat.rsplit_once(')').map_or("", |(_, rest)| rest);
    let field = |i| {
        after_name
            .split_whitespace()
            .nth(i)
            .and_then(|f: &str| f.parse::<u64>().ok())
            .unwrap_or(0)
    };
    Duration::from_millis((field(11) + field(12)) * 10)
}

/// Describes how `got` differs from `expected` from sample `at` on: the
/// frame shift that matches the next 256 samples best, if one does.
fn shift(got: &[f32], expected: &[f32], at: usize) -> String {
    let probe = at + 128;
    let error = |offset: isize| {
        (0..256)
            .map(|i| {
                let g = got.get(probe + i);
                let e = probe
                    .checked_add_signed(offset)
                    .and_then(|p| expected.get(p + i));
                g.zip(e).map_or(1.0, |(g, e)| (g - e).abs())
            })
            .fold(0.0_f32, f32::max)
    };
    let frames = isize::try_from(MAX_FRAMES).unwrap_or(0);
    let channels = isize::try_from(CHANNELS).unwrap_or(1);
    let best = (-frames..=frames)
        .map(|f| (f, error(f * channels)))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    match best {
        Some((frames, error)) if error < 1e-6 => {
            format!("then matches {frames} frames later in the signal (frames lost or repeated)")
        }
        Some((frames, error)) => format!("no shift matches (best {frames} frames, error {error})"),
        None => "nothing to compare".to_owned(),
    }
}

/// A test SkyEQ called `sink`, sending only to `output`. Its default output
/// lives in a private metadata named after it, so it can never change yours.
fn test_config(sink: &str, output: &str) -> Config {
    Config {
        sink: sink.to_owned(),
        description: "SkyEQ test (silent)".to_owned(),
        rate: RATE,
        target: Some(output.to_owned()),
        metadata: format!("{sink}_default"),
    }
}

/// Starts a SkyEQ sink sending only to `output`, with the test effect.
fn skyeq(what: &str, output: &str) -> (System, String) {
    skyeq_with(what, output, effect())
}

/// Starts a SkyEQ sink sending only to `output`, with `effect`.
fn skyeq_with<F>(what: &str, output: &str, effect: F) -> (System, String)
where
    F: FnMut(&mut [f32]) + Send + 'static,
{
    let sink = unique(what);
    (start(test_config(&sink, output), effect).unwrap(), sink)
}

/// A test player's target: SkyEQ's sink `sink` and nothing else, held at
/// unity.
fn only_into(sink: &str) -> Target {
    Target {
        name: sink.to_owned(),
        only: true,
        unity: true,
    }
}

/// A test player called `what`, playing `next` sample by sample into
/// SkyEQ's sink `sink` and nothing else.
fn player_into(what: &str, sink: &str, mut next: impl FnMut() -> f32 + Send + 'static) -> Playback {
    play(&unique(what), RATE, Some(only_into(sink)), move |out| {
        for s in out.iter_mut() {
            *s = next();
        }
    })
    .unwrap()
}

/// Waits until the output of SkyEQ's sink `sink` sends only to `device`.
fn assert_sends_only_to(sink: &str, device: &str) {
    let output = format!("{sink}_output");
    assert!(
        wait(Duration::from_secs(3), || peers(&output)
            == [device.to_owned()])
        .is_some(),
        "SkyEQ's output is linked to {:?}",
        peers(&output)
    );
}

#[test]
#[ignore = "needs PipeWire; run by hand (silent)"]
fn the_path_adds_nothing_of_its_own() {
    let device = TestOutput::new("device");
    let (system, sink) = skyeq("sink", &device.name);
    assert_sends_only_to(&sink, &device.name);

    let source = signal(RATE as usize);
    let mut at = 0;
    let feed = source.clone();
    let player = player_into("player", &sink, move || {
        let s = feed.get(at).copied().unwrap_or(0.0);
        at += 1;
        s
    });
    let mut expected = source;
    effect()(&mut expected);
    let arrived = |recorded: &[f32]| {
        recorded
            .iter()
            .position(|s| *s != 0.0)
            .is_some_and(|first| recorded.len() >= first + expected.len())
    };
    assert!(
        wait(Duration::from_secs(10), || arrived(&device.recorded())).is_some(),
        "the signal did not arrive: {} samples recorded",
        device.recorded().len()
    );
    player.stop();

    let recorded = device.recorded();
    let first = recorded.iter().position(|s| *s != 0.0).unwrap();
    let got = recorded.get(first..first + expected.len()).unwrap();
    let worst = got
        .iter()
        .zip(&expected)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    let worst_db = 20.0 * f64::from(worst.max(1e-30)).log10();
    let gaps = system.gaps();
    println!(
        "{} samples through SkyEQ: worst difference {worst_db:.1} dBFS, {gaps} dropouts",
        expected.len()
    );
    if let Some(at) = got
        .iter()
        .zip(&expected)
        .position(|(a, b)| (a - b).abs() > 1e-6)
    {
        println!(
            "first difference at frame {}: {}",
            at / CHANNELS,
            shift(got, &expected, at)
        );
        let ratios: Vec<String> = got
            .iter()
            .zip(&expected)
            .skip(at)
            .take(8)
            .map(|(g, e)| format!("{:.4}", g / e))
            .collect();
        println!("recorded ÷ expected from there: {}", ratios.join(" "));
    }
    system.stop();
    assert!(
        worst_db < -120.0,
        "the path changed the sound: {worst_db:.1} dBFS"
    );
    assert_eq!(gaps, 0, "dropouts SkyEQ caused");
}

#[test]
#[ignore = "needs PipeWire; run by hand (silent)"]
fn skyeq_never_sends_to_itself() {
    // Told to send to its own sink, SkyEQ must not be linked there.
    let own = unique("self");
    let system = start(test_config(&own, &own), effect()).unwrap();
    std::thread::sleep(Duration::from_secs(1));
    let linked = peers(&format!("{own}_output"));
    println!("SkyEQ's output, told to feed its own sink, is linked to {linked:?}");
    system.stop();
    assert!(!linked.contains(&own), "SkyEQ feeds itself");
}

/// The child process of the crash test: holds a SkyEQ sink, sending to its
/// own test output, until it is killed.
#[test]
#[ignore = "started by a_crash_moves_apps_back"]
fn crash_child() {
    let Ok(sink) = std::env::var("SKYEQ_CRASH_SINK") else {
        return;
    };
    let device = TestOutput::new("crash_device");
    let _system = start(test_config(&sink, &device.name), |_: &mut [f32]| {}).unwrap();
    std::thread::sleep(Duration::from_secs(30));
}

/// Kills the child when the test ends, whatever happens.
struct Kill(Child);

impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "needs PipeWire; run by hand (silent)"]
fn a_crash_moves_apps_back() {
    let sink = unique("crash");
    let child = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "system::tests::crash_child"])
        .env("SKYEQ_CRASH_SINK", &sink)
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    assert!(
        wait(Duration::from_secs(10), || Graph::now().has(&sink)).is_some(),
        "the child's sink never appeared"
    );
    // An app playing digital silence into SkyEQ, free to move like any app.
    let app = unique("app");
    let player = play(
        &app,
        RATE,
        Some(Target {
            name: sink.clone(),
            only: false,
            unity: true,
        }),
        |out| out.fill(0.0),
    )
    .unwrap();
    assert!(
        wait(Duration::from_secs(5), || peers(&app) == [sink.clone()]).is_some(),
        "the app never reached SkyEQ: {:?}",
        peers(&app)
    );
    child.0.kill().unwrap();
    let moved = wait(Duration::from_secs(5), || {
        let now = peers(&app);
        !now.is_empty() && !now.contains(&sink)
    });
    println!(
        "after SkyEQ was killed, the app was playing on {:?} after {moved:?}",
        peers(&app)
    );
    player.stop();
    let moved = moved.expect("the app was not moved to a device");
    assert!(moved < Duration::from_secs(1), "took {moved:?}");
}

/// Pulses the latency test sends.
const PULSES: usize = 5;

/// Frames between them (0.1 s).
const PULSE_EVERY: usize = 4_800;

/// How long after its direct copy each pulse arrived through SkyEQ, in
/// frames, from the test output's left channel. A pulse that arrived both
/// ways at once shows as one sample of twice the height.
fn delays(recorded: &[f32]) -> Vec<usize> {
    let hits: Vec<(usize, f32)> = recorded
        .iter()
        .step_by(CHANNELS)
        .enumerate()
        .filter(|(_, x)| x.abs() > 0.25)
        .map(|(i, x)| (i, *x))
        .collect();
    let mut delays = Vec::new();
    let mut i = 0;
    while let Some(&(at, height)) = hits.get(i) {
        if height > 0.75 {
            delays.push(0);
            i += 1;
        } else if let Some(&(through, _)) = hits.get(i + 1) {
            delays.push(through - at);
            i += 2;
        } else {
            break;
        }
    }
    delays
}

/// Sends [`PULSES`] pulses from a test player called `what` into `sink`,
/// and a direct copy of each from the player straight to `device`, which
/// `sink`'s output also reaches; returns each pulse's [`delays`].
fn pulse_delays(what: &str, sink: &str, device: &TestOutput) -> Vec<usize> {
    let armed = Arc::new(AtomicBool::new(false));
    let player_name = unique(what);
    let player = play(&player_name, RATE, Some(only_into(sink)), {
        let armed = Arc::clone(&armed);
        let mut since = 0;
        move |out| {
            for frame in out.as_chunks_mut::<CHANNELS>().0 {
                let on = armed.load(Ordering::Relaxed);
                let pulse = on && since % PULSE_EVERY == 0 && since / PULSE_EVERY < PULSES;
                *frame = [if pulse { 0.5 } else { 0.0 }, 0.0];
                if on {
                    since += 1;
                }
            }
        }
    })
    .unwrap();
    assert!(
        wait(Duration::from_secs(3), || peers(&player_name)
            == [sink.to_owned()])
        .is_some(),
        "the player is linked to {:?}",
        peers(&player_name)
    );
    let graph = Graph::now();
    let from = graph.port(&player_name, true, "FL").unwrap();
    let to = graph.port(&device.name, false, "FL").unwrap();
    let _direct = TestLink::new(from, to);
    assert!(
        wait(Duration::from_secs(3), || peers(&player_name).len() == 2).is_some(),
        "the direct link did not appear"
    );
    std::thread::sleep(Duration::from_millis(200));
    armed.store(true, Ordering::Relaxed);
    let _ = wait(Duration::from_secs(5), || {
        delays(&device.recorded()).len() >= PULSES
    });
    std::thread::sleep(Duration::from_millis(200));
    player.stop();
    delays(&device.recorded())
}

#[test]
#[ignore = "needs PipeWire; run by hand (silent)"]
fn the_path_adds_at_most_one_period() {
    let device = TestOutput::new("latency_device");
    let (system, sink) = skyeq_with("latency_sink", &device.name, |_: &mut [f32]| {});
    assert_sends_only_to(&sink, &device.name);

    let delays = pulse_delays("latency_player", &sink, &device);
    let recorded = device.recorded();
    let period = device.period.load(Ordering::Relaxed);
    let gaps = system.gaps();
    system.stop();
    let ms = |frames: usize| {
        f64::from(u32::try_from(frames).unwrap_or(u32::MAX)) * 1000.0 / f64::from(RATE)
    };
    let worst = delays.iter().copied().max().unwrap_or(usize::MAX);
    let peak = recorded.iter().map(|x| x.abs()).fold(0.0_f32, f32::max);
    println!(
        "{} frames recorded, peak {peak:.3}; through SkyEQ, each pulse arrived {delays:?} frames after its direct copy: at most {worst} frames ({:.1} ms); the period was {period} frames ({:.1} ms); {gaps} dropouts",
        recorded.len() / CHANNELS,
        ms(worst),
        ms(period)
    );
    assert_eq!(delays.len(), PULSES, "pulses measured");
    assert!(worst <= period, "SkyEQ added more than one period");
    assert_eq!(gaps, 0, "dropouts SkyEQ caused");
}

/// This process's `PipeWire` audio threads: their ids and whether each runs
/// real-time (`SCHED_FIFO` or `SCHED_RR`).
fn audio_threads() -> Vec<(String, bool)> {
    let Ok(tasks) = std::fs::read_dir("/proc/self/task") else {
        return Vec::new();
    };
    tasks
        .filter_map(Result::ok)
        .filter(|task| {
            std::fs::read_to_string(task.path().join("comm"))
                .is_ok_and(|name| name.trim() == "pw-data-loop")
        })
        .filter_map(|task| {
            let stat = std::fs::read_to_string(task.path().join("stat")).ok()?;
            let policy: u32 = stat
                .rsplit_once(')')?
                .1
                .split_whitespace()
                .nth(38)?
                .parse()
                .ok()?;
            Some((
                task.file_name().to_string_lossy().into_owned(),
                matches!(policy, 1 | 2),
            ))
        })
        .collect()
}

#[test]
#[ignore = "needs PipeWire; run by hand (silent)"]
fn the_audio_thread_runs_real_time() {
    let before: Vec<String> = audio_threads().into_iter().map(|(id, _)| id).collect();
    let device = TestOutput::new("real_time_device");
    let (system, _sink) = skyeq_with("real_time_sink", &device.name, |_: &mut [f32]| {});
    std::thread::sleep(Duration::from_millis(500));
    let started: Vec<(String, bool)> = audio_threads()
        .into_iter()
        .filter(|(id, _)| !before.contains(id))
        .collect();
    system.stop();
    println!("audio threads started (id, real-time): {started:?}");
    assert!(
        started.len() >= 2,
        "SkyEQ's and the test output's audio threads"
    );
    assert!(
        started.iter().all(|(_, real_time)| *real_time),
        "an audio thread at normal priority misses cycles when the system is busy"
    );
}

#[test]
#[ignore = "needs PipeWire; run by hand (silent); SKYEQ_SOAK_SECONDS sets the length, 3600 by default"]
fn an_hour_without_a_dropout() {
    let seconds = std::env::var("SKYEQ_SOAK_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3600);
    let check: Arc<Mutex<Check>> = Arc::default();
    let device = TestOutput::checking("soak_device", Arc::clone(&check));
    let (system, sink) = skyeq_with("soak_sink", &device.name, |_: &mut [f32]| {});
    let mut noise = Noise::default();
    let player = player_into("soak_player", &sink, move || noise.next_sample());

    let cpu_before = cpu_of("self");
    let began = Instant::now();
    let report = |check: &Check, gaps: u32| {
        format!(
            "{:>5} s: {} frames checked, {} wrong (first at {:?}), {gaps} dropouts SkyEQ counted",
            began.elapsed().as_secs(),
            check.samples / CHANNELS as u64,
            check.wrong,
            check.first_wrong.map(|s| s / CHANNELS as u64),
        )
    };
    while began.elapsed() < Duration::from_secs(seconds) {
        std::thread::sleep(Duration::from_secs(60).min(Duration::from_secs(seconds)));
        println!("{}", report(&check.lock().unwrap(), system.gaps()));
    }
    let cpu = cpu_of("self").saturating_sub(cpu_before);
    let wall = began.elapsed();
    let (samples, wrong, line) = {
        let check = check.lock().unwrap();
        (check.samples, check.wrong, report(&check, system.gaps()))
    };
    let gaps = system.gaps();
    player.stop();
    system.stop();
    let frames = samples / CHANNELS as u64;
    #[expect(clippy::cast_precision_loss, reason = "a share, any precision is fine")]
    let arrived = frames as f64 / (wall.as_secs_f64() * f64::from(RATE));
    println!(
        "{line}\n{:.3} % of the frames played arrived; this test's CPU (player, SkyEQ's path, checker): {cpu:?} in {wall:?}, {:.2} % of one core",
        arrived * 100.0,
        cpu.as_secs_f64() / wall.as_secs_f64() * 100.0
    );
    assert_eq!(wrong, 0, "samples lost, repeated or changed");
    assert_eq!(gaps, 0, "dropouts SkyEQ caused");
    assert!(arrived > 0.99, "frames went missing");
}

#[test]
fn a_port_switch_names_the_port_and_keeps_it() {
    use pw::spa::pod::deserialize::PodDeserializer;
    use pw::spa::pod::{Value, ValueArray};
    let switch = super::PortSwitch {
        device: 50,
        index: 3,
        profile_device: 4,
    };
    let bytes = super::route_pod(switch).unwrap();
    let (_, Value::Object(object)) = PodDeserializer::deserialize_any_from(&bytes).unwrap() else {
        panic!("not an object");
    };
    assert_eq!(object.type_, pw::spa::sys::SPA_TYPE_OBJECT_ParamRoute);
    assert_eq!(object.id, pw::spa::sys::SPA_PARAM_Route);
    let values: Vec<(u32, Value)> = object
        .properties
        .into_iter()
        .map(|p| (p.key, p.value))
        .collect();
    assert_eq!(
        values,
        [
            (pw::spa::sys::SPA_PARAM_ROUTE_index, Value::Int(3)),
            (pw::spa::sys::SPA_PARAM_ROUTE_device, Value::Int(4)),
            (pw::spa::sys::SPA_PARAM_ROUTE_save, Value::Bool(true)),
        ]
    );
    let property = |key, value| pw::spa::pod::Property {
        key,
        flags: pw::spa::pod::PropertyFlags::empty(),
        value,
    };
    let route = |direction, available| {
        let object = Value::Object(pw::spa::pod::Object {
            type_: pw::spa::sys::SPA_TYPE_OBJECT_ParamRoute,
            id: pw::spa::sys::SPA_PARAM_EnumRoute,
            properties: vec![
                property(pw::spa::sys::SPA_PARAM_ROUTE_index, Value::Int(2)),
                property(
                    pw::spa::sys::SPA_PARAM_ROUTE_direction,
                    Value::Id(pw::spa::utils::Id(direction)),
                ),
                property(
                    pw::spa::sys::SPA_PARAM_ROUTE_name,
                    Value::String("[Out] HDMI1".to_owned()),
                ),
                property(
                    pw::spa::sys::SPA_PARAM_ROUTE_description,
                    Value::String("HDMI 1".to_owned()),
                ),
                property(
                    pw::spa::sys::SPA_PARAM_ROUTE_available,
                    Value::Id(pw::spa::utils::Id(available)),
                ),
                property(
                    pw::spa::sys::SPA_PARAM_ROUTE_devices,
                    Value::ValueArray(ValueArray::Int(vec![2])),
                ),
            ],
        });
        let (cursor, _) = pw::spa::pod::serialize::PodSerializer::serialize(
            std::io::Cursor::new(Vec::new()),
            &object,
        )
        .unwrap();
        super::output_port(Pod::from_bytes(&cursor.into_inner()).unwrap())
    };
    let port = route(
        pw::spa::sys::SPA_DIRECTION_OUTPUT,
        pw::spa::sys::SPA_PARAM_AVAILABILITY_no,
    )
    .unwrap();
    assert_eq!(
        (port.index, port.name.as_str(), port.description.as_str()),
        (2, "[Out] HDMI1", "HDMI 1")
    );
    assert!(!port.usable);
    assert_eq!(port.devices, [2]);
    let unknown = route(
        pw::spa::sys::SPA_DIRECTION_OUTPUT,
        pw::spa::sys::SPA_PARAM_AVAILABILITY_unknown,
    );
    assert!(unknown.is_some_and(|p| p.usable));
    let input = route(
        pw::spa::sys::SPA_DIRECTION_INPUT,
        pw::spa::sys::SPA_PARAM_AVAILABILITY_yes,
    );
    assert_eq!(input, None);
}

/// The names of the outputs with a device behind them, read with one round
/// trip.
fn real_sinks() -> Vec<String> {
    let (mainloop, _context, core) = connect().unwrap();
    let registry = core.get_registry_rc().unwrap();
    let names: Rc<RefCell<Vec<String>>> = Rc::default();
    let _listener = registry
        .add_listener_local()
        .global({
            let names = Rc::clone(&names);
            move |obj| {
                let Some(props) = obj.props else { return };
                if obj.type_ == ObjectType::Node
                    && props.get("media.class") == Some(SINK)
                    && props.get("device.id").is_some()
                    && let Some(name) = props.get("node.name")
                {
                    names.borrow_mut().push(name.to_owned());
                }
            }
        })
        .register();
    sync(&mainloop, &core);
    names.take()
}

#[test]
#[ignore = "needs PipeWire; run by hand (silent, reads only)"]
fn every_real_output_is_listed() {
    let device = TestOutput::new("list_device");
    let (system, _sink) = skyeq("list", &device.name);
    let mut choices = Vec::new();
    wait(Duration::from_secs(5), || {
        for report in system.reports() {
            if let super::Report::Outputs(list) = report {
                choices = list;
            }
        }
        !choices.is_empty()
    });
    let sinks = real_sinks();
    assert!(!sinks.is_empty(), "this PC has no real output");
    for sink in &sinks {
        assert!(
            choices
                .iter()
                .any(|c| c.id == *sink || c.id.starts_with(&format!("{sink}#"))),
            "{sink} is not offered: {choices:?}"
        );
    }
    // The test output has no device: it is never offered.
    assert!(choices.iter().all(|c| !c.id.starts_with(&device.name)));
    system.choose(&choices[0].id);
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !system
            .reports()
            .iter()
            .any(|r| matches!(r, super::Report::Output(_))),
        "a test SkyEQ must never move"
    );
}
