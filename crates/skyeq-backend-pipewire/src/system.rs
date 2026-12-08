//! The system-wide sound on Linux (card R-3).
//!
//! ```text
//! window ── set_default(on) ──→ thread "skyeq-system": main loop
//!        ←── reports ──────────┤  registry, links, devices, default output
//!                               └─ routing rules ──→ PipeWire's "default" metadata
//! apps ──→ SkyEQ (sink) ──→ effect ──→ your device     (PipeWire's data thread)
//! ```
//!
//! While SkyEQ runs, PipeWire lists an output called **SkyEQ**. If SkyEQ
//! stops or crashes, PipeWire removes it with SkyEQ's connection, and
//! `WirePlumber` moves every app back to your device. SkyEQ writes no
//! configuration file: the one setting it changes is the default output,
//! through PipeWire's own metadata, and it gives yours back when it stops.

mod graph;
pub(crate) mod path;
mod router;
#[cfg(test)]
mod tests;

pub use skyeq_backend_api::host::{OutputChoice, OutputInfo, Report};

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use pipewire as pw;
use pw::spa;
use pw::types::ObjectType;
use spa::pod::Value;

use crate::{StreamError, connect};
use graph::{Device, Graph, Port, PortSwitch, Route, Sink, name_in, name_value};
use router::{Action, Router};

/// SkyEQ's output's `node.name`.
pub const SINK_NAME: &str = "skyeq_sink";

/// SkyEQ's output's name in Settings.
pub const SINK_DESCRIPTION: &str = "SkyEQ";

/// PipeWire's metadata holding the default output.
pub const DEFAULT_METADATA: &str = "default";

/// The key holding your chosen default output.
const CONFIGURED: &str = "default.configured.audio.sink";

/// The key holding the default output in use.
const EFFECTIVE: &str = "default.audio.sink";

/// Longest wait for the default output to be given back when stopping.
const STOP_WAIT: Duration = Duration::from_secs(2);

/// How the system-wide sound is set up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// SkyEQ's output's `node.name`.
    pub sink: String,
    /// Its name in Settings.
    pub description: String,
    /// The stream rate, Hz.
    pub rate: u32,
    /// Send only to this output: SkyEQ's stream is never moved, ends if the
    /// output goes away, and is never remembered (tests).
    pub target: Option<String>,
    /// The metadata whose default output SkyEQ takes and gives back:
    /// [`DEFAULT_METADATA`]. Tests name one that does not exist, so they can
    /// never change yours. (A stand-in cannot be made: PipeWire drops writes
    /// to a metadata a client creates unless that client implements it.)
    pub metadata: String,
}

impl Config {
    /// SkyEQ's output at `rate` Hz, following the routing rules.
    #[must_use]
    pub fn new(rate: u32) -> Self {
        Self {
            sink: SINK_NAME.to_owned(),
            description: SINK_DESCRIPTION.to_owned(),
            rate,
            target: None,
            metadata: DEFAULT_METADATA.to_owned(),
        }
    }
}

/// What the window asks of the loop.
enum Request {
    /// System-wide on or off.
    Default(bool),
    /// Send to this output (an [`OutputChoice::id`]).
    Choose(String),
    /// Give the default back and stop.
    Quit,
}

/// The running system-wide sound. Dropping it gives the default output back
/// and stops.
pub struct System {
    /// To the loop.
    requests: pw::channel::Sender<Request>,
    /// From the loop.
    reports: mpsc::Receiver<Report>,
    /// Dropouts SkyEQ caused so far.
    gaps: Arc<AtomicU32>,
    /// The loop's thread.
    thread: Option<JoinHandle<()>>,
    /// Closed by the thread as it ends.
    finished: mpsc::Receiver<()>,
}

impl core::fmt::Debug for System {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("System")
            .field("gaps", &self.gaps())
            .finish_non_exhaustive()
    }
}

impl System {
    /// System-wide on (SkyEQ becomes the default output) or off (yours comes
    /// back).
    pub fn set_default(&self, on: bool) {
        let _ = self.requests.send(Request::Default(on));
    }

    /// Sends SkyEQ's sound to the output `id` (an [`OutputChoice::id`]),
    /// switching its device to that port, as picking it in Settings does.
    /// Nothing happens for an output with nothing connected, or with a
    /// fixed target (tests).
    pub fn choose(&self, id: &str) {
        let _ = self.requests.send(Request::Choose(id.to_owned()));
    }

    /// Reports since the last call, oldest first.
    #[must_use]
    pub fn reports(&self) -> Vec<Report> {
        self.reports.try_iter().collect()
    }

    /// Dropouts SkyEQ caused so far: buffers it had no input or no room for.
    #[must_use]
    pub fn gaps(&self) -> u32 {
        self.gaps.load(Ordering::Relaxed)
    }

    /// Gives the default output back and stops.
    pub fn stop(mut self) {
        self.shut();
    }

    /// Asks the loop to stop, and waits for it at most [`STOP_WAIT`].
    fn shut(&mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = self.requests.send(Request::Quit);
            // A loop that does not end in time is left to end on its own,
            // rather than hanging the window.
            if !matches!(
                self.finished.recv_timeout(STOP_WAIT),
                Err(mpsc::RecvTimeoutError::Timeout)
            ) {
                let _ = thread.join();
            }
        }
    }
}

impl Drop for System {
    fn drop(&mut self) {
        self.shut();
    }
}

/// Starts the system-wide sound: SkyEQ's output appears in PipeWire, and
/// `effect` runs on every buffer apps play into it (interleaved stereo, in
/// place, on PipeWire's audio thread). System-wide starts off; see
/// [`System::set_default`].
///
/// # Errors
/// [`StreamError`] if PipeWire is not running or the streams cannot connect.
pub fn start<F>(config: Config, effect: F) -> Result<System, StreamError>
where
    F: FnMut(&mut [f32]) + Send + 'static,
{
    let (started_tx, started_rx) = mpsc::channel();
    let (finished_tx, finished) = mpsc::channel::<()>();
    let (reports_tx, reports) = mpsc::channel();
    let (requests, requests_rx) = pw::channel::channel::<Request>();
    let gaps = Arc::new(AtomicU32::new(0));
    let audio_gaps = Arc::clone(&gaps);
    let thread = std::thread::Builder::new()
        .name("skyeq-system".to_owned())
        .spawn(move || {
            let _finished = finished_tx;
            let effect: path::Effect = Box::new(effect);
            let channels = Channels {
                requests: requests_rx,
                reports: reports_tx,
                started: &started_tx,
            };
            if let Err(e) = run(&config, effect, audio_gaps, channels) {
                let _ = started_tx.send(Err(e));
            }
        })
        .map_err(|_| StreamError::Thread)?;
    let mut system = System {
        requests,
        reports,
        gaps,
        thread: Some(thread),
        finished,
    };
    match started_rx.recv() {
        Ok(Ok(())) => Ok(system),
        Ok(Err(e)) => {
            system.shut();
            Err(e)
        }
        Err(_) => {
            system.shut();
            Err(StreamError::Thread)
        }
    }
}

/// The metadata holding PipeWire's clock settings.
const SETTINGS_METADATA: &str = "settings";

/// What the clock settings say.
#[derive(Default)]
struct Rates {
    /// `clock.rate`.
    rate: Option<u32>,
    /// `clock.force-rate`, when set (not 0).
    forced: Option<u32>,
}

/// The rate PipeWire's graph runs at: `clock.force-rate` if set, else
/// `clock.rate`; `None` if its settings say neither. SkyEQ's output runs at
/// this rate, so PipeWire converts nothing on the way through (card R-3).
///
/// # Errors
/// [`StreamError`] if PipeWire is not running.
pub fn graph_rate() -> Result<Option<u32>, StreamError> {
    let (mainloop, _context, core) = connect()?;
    let registry = core.get_registry_rc()?;
    let rates: Rc<RefCell<Rates>> = Rc::default();
    let bound: Rc<RefCell<Option<(pw::metadata::Metadata, pw::metadata::MetadataListener)>>> =
        Rc::default();
    let _registry_listener = registry
        .add_listener_local()
        .global({
            let (rates, bound, registry) =
                (Rc::clone(&rates), Rc::clone(&bound), registry.downgrade());
            move |obj| {
                let is_settings = obj.type_ == ObjectType::Metadata
                    && obj.props.and_then(|p| p.get("metadata.name")) == Some(SETTINGS_METADATA);
                let Some(registry) = registry.upgrade().filter(|_| is_settings) else {
                    return;
                };
                let Ok(metadata) = registry.bind::<pw::metadata::Metadata, _>(obj) else {
                    return;
                };
                let rates = Rc::clone(&rates);
                let listener = metadata
                    .add_listener_local()
                    .property(move |subject, key, _kind, value| {
                        let hz = value.and_then(|v| v.parse().ok());
                        let mut r = rates.borrow_mut();
                        match (subject, key) {
                            (0, Some("clock.rate")) => r.rate = hz,
                            (0, Some("clock.force-rate")) => r.forced = hz.filter(|f| *f != 0),
                            _ => {}
                        }
                        0
                    })
                    .register();
                *bound.borrow_mut() = Some((metadata, listener));
            }
        })
        .register();
    let first = core.sync(0)?.seq();
    let second = Rc::new(std::cell::Cell::new(None));
    let _core_listener = core
        .add_listener_local()
        .done({
            let (core, mainloop) = (core.clone(), mainloop.clone());
            move |id, seq| {
                if id != pw::core::PW_ID_CORE {
                    return;
                }
                if seq.seq() == first {
                    match core.sync(0) {
                        Ok(next) => second.set(Some(next.seq())),
                        Err(_) => mainloop.quit(),
                    }
                } else if second.get() == Some(seq.seq()) {
                    mainloop.quit();
                }
            }
        })
        .register();
    mainloop.run();
    let r = rates.borrow();
    Ok(r.forced.or(r.rate))
}

/// The loop thread's ends of the channels.
struct Channels<'a> {
    /// From the window.
    requests: pw::channel::Receiver<Request>,
    /// To the window.
    reports: mpsc::Sender<Report>,
    /// Says once whether the streams started.
    started: &'a mpsc::Sender<Result<(), StreamError>>,
}

/// The loop: the path, the registry, the routing rules. Runs until asked to
/// quit, then gives the default output back before returning.
fn run(
    config: &Config,
    effect: path::Effect,
    gaps: Arc<AtomicU32>,
    channels: Channels<'_>,
) -> Result<(), StreamError> {
    let (mainloop, _context, core) = connect()?;
    let registry = core.get_registry_rc()?;
    let output_name = format!("{}_output", config.sink);
    let names = path::Names {
        sink: &config.sink,
        description: &config.description,
        output: &output_name,
        target: config.target.as_deref(),
    };
    let path = path::open(&core, &names, config.rate, effect, gaps)?;
    let watch = Rc::new(RefCell::new(Watch::new(
        config,
        path.output.clone(),
        channels.reports,
    )));

    let _registry_listener = registry
        .add_listener_local()
        .global({
            let watch = Rc::downgrade(&watch);
            let registry = registry.downgrade();
            move |obj| {
                if let (Some(watch), Some(registry)) = (watch.upgrade(), registry.upgrade()) {
                    global(&watch, &registry, obj);
                }
            }
        })
        .global_remove({
            let watch = Rc::downgrade(&watch);
            move |id| {
                if let Some(watch) = watch.upgrade() {
                    watch.borrow_mut().remove(id);
                }
            }
        })
        .register();

    // Ready after two round trips: the first brings every object, the second
    // the default output's settings of the objects bound in between.
    let first = core.sync(0)?.seq();
    let _core_listener = core
        .add_listener_local()
        .done({
            let watch = Rc::downgrade(&watch);
            let core = core.clone();
            let mainloop = mainloop.clone();
            move |id, seq| {
                if id != pw::core::PW_ID_CORE {
                    return;
                }
                let Some(watch) = watch.upgrade() else {
                    return;
                };
                let step = watch.borrow_mut().done(seq.seq(), first);
                match step {
                    Step::SyncAgain => {
                        if let Ok(next) = core.sync(0) {
                            watch.borrow_mut().second = Some(next.seq());
                        }
                    }
                    Step::Quit => mainloop.quit(),
                    Step::Wait => {}
                }
            }
        })
        .error({
            let mainloop = mainloop.clone();
            move |id, _seq, _res, _message| {
                // The connection to PipeWire is gone: nothing left to run.
                if id == pw::core::PW_ID_CORE {
                    mainloop.quit();
                }
            }
        })
        .register();

    let _requests = channels.requests.attach(mainloop.loop_(), {
        let watch = Rc::downgrade(&watch);
        let core = core.clone();
        let mainloop = mainloop.clone();
        move |request| {
            let Some(watch) = watch.upgrade() else {
                return;
            };
            match request {
                Request::Default(on) => watch.borrow_mut().request(on),
                Request::Choose(id) => watch.borrow_mut().choose(&id),
                Request::Quit => {
                    watch.borrow_mut().quit();
                    // Quits once PipeWire has the default back.
                    match core.sync(0) {
                        Ok(seq) => watch.borrow_mut().quitting = Some(seq.seq()),
                        Err(_) => mainloop.quit(),
                    }
                }
            }
        }
    });

    let _ = channels.started.send(Ok(()));
    mainloop.run();
    drop(path);
    Ok(())
}

/// What a finished round trip means.
enum Step {
    /// Ask for the second round trip.
    SyncAgain,
    /// Stop the loop.
    Quit,
    /// Nothing.
    Wait,
}

/// A bound PipeWire object and its listener, kept alive together.
enum Bound {
    /// An output's node (for its route).
    Node(
        #[expect(dead_code, reason = "kept alive for its listener")] pw::node::Node,
        #[expect(dead_code, reason = "kept alive for its events")] pw::node::NodeListener,
    ),
    /// An audio device (for its routes, and to switch its port).
    Device(
        pw::device::Device,
        #[expect(dead_code, reason = "kept alive for its events")] pw::device::DeviceListener,
    ),
}

/// The loop's state.
struct Watch {
    /// SkyEQ's output's name.
    own: String,
    /// The name of the metadata holding the default output.
    metadata_name: String,
    /// A fixed target (tests): SkyEQ's stream is never moved.
    fixed: bool,
    /// The graph.
    graph: Graph,
    /// The routing rules.
    router: Router,
    /// SkyEQ's stream to your device.
    output: pw::stream::StreamRc,
    /// To the window.
    reports: mpsc::Sender<Report>,
    /// The default output's metadata and its listener.
    metadata: Option<(u32, pw::metadata::Metadata, pw::metadata::MetadataListener)>,
    /// Bound nodes and devices, by global id.
    bound: HashMap<u32, Bound>,
    /// The default output in use.
    effective: Option<String>,
    /// Where SkyEQ should send.
    target: Option<String>,
    /// The target last set, and for which node.
    sent: Option<(u32, String)>,
    /// The second round trip.
    second: Option<i32>,
    /// Ready: the graph and the default output are known.
    ready: bool,
    /// A request that came before ready.
    pending: Option<bool>,
    /// The round trip to wait for before quitting.
    quitting: Option<i32>,
    /// An output has been reported at least once.
    reported: bool,
    /// The output last reported.
    shown: Option<OutputInfo>,
    /// The default state last reported.
    shown_default: Option<bool>,
    /// The outputs last reported.
    shown_choices: Option<Vec<OutputChoice>>,
}

impl Watch {
    /// The state for `config`.
    fn new(config: &Config, output: pw::stream::StreamRc, reports: mpsc::Sender<Report>) -> Self {
        Self {
            own: config.sink.clone(),
            metadata_name: config.metadata.clone(),
            fixed: config.target.is_some(),
            graph: Graph::default(),
            router: Router::new(&config.sink),
            output,
            reports,
            metadata: None,
            bound: HashMap::new(),
            effective: None,
            target: config.target.clone(),
            sent: None,
            second: None,
            ready: false,
            pending: None,
            quitting: None,
            reported: false,
            shown: None,
            shown_default: None,
            shown_choices: None,
        }
    }

    /// A round trip `seq` finished (`first` is the first one asked for).
    fn done(&mut self, seq: i32, first: i32) -> Step {
        if self.quitting == Some(seq) {
            Step::Quit
        } else if seq == first && self.second.is_none() {
            Step::SyncAgain
        } else if self.second == Some(seq) {
            self.ready = true;
            if let Some(on) = self.pending.take() {
                self.request(on);
            }
            self.refresh();
            Step::Wait
        } else {
            Step::Wait
        }
    }

    /// System-wide on or off.
    fn request(&mut self, on: bool) {
        if !self.ready {
            self.pending = Some(on);
            return;
        }
        let graph = &self.graph;
        let actions = self.router.want(on, |n| graph.real(n));
        self.apply(actions);
        self.refresh();
    }

    /// You picked the output `id`: its device switches to that port, and
    /// SkyEQ sends there. Never with a fixed target (tests).
    fn choose(&mut self, id: &str) {
        if self.fixed {
            return;
        }
        let Some(pick) = self.graph.pick(id) else {
            return;
        };
        if let Some(switch) = pick.port
            && let Some(Bound::Device(device, _)) = self.bound.get(&switch.device)
            && let Some(pod) = route_pod(switch)
            && let Some(pod) = spa::pod::Pod::from_bytes(&pod)
        {
            device.set_param(spa::param::ParamType::Route, 0, pod);
        }
        let graph = &self.graph;
        let actions = self.router.pick(&pick.sink, |n| graph.real(n));
        self.apply(actions);
        self.refresh();
    }

    /// Gives the default output back.
    fn quit(&mut self) {
        let actions = self.router.quit();
        self.apply(actions);
    }

    /// A metadata property changed.
    fn property(&mut self, subject: u32, key: Option<&str>, value: Option<&str>) {
        if subject != 0 {
            return;
        }
        let name = value.and_then(name_in);
        let graph = &self.graph;
        let real = |n: &str| graph.real(n);
        let actions = match key {
            Some(CONFIGURED) => self
                .router
                .configured(name.as_deref(), real, Instant::now()),
            Some(EFFECTIVE) => {
                let actions = self.router.effective(name.as_deref(), real);
                self.effective = name;
                actions
            }
            None => {
                self.effective = None;
                self.router.configured(None, real, Instant::now())
            }
            Some(_) => return,
        };
        self.apply(actions);
        self.refresh();
    }

    /// Carries out the routing rules' actions.
    fn apply(&mut self, actions: Vec<Action>) {
        for action in actions {
            match action {
                Action::Configure(value) => {
                    if let Some((_, metadata, _)) = &self.metadata {
                        let value = value.as_deref().map(name_value);
                        metadata.set_property(
                            0,
                            CONFIGURED,
                            Some("Spa:String:JSON"),
                            value.as_deref(),
                        );
                    }
                }
                Action::Target(name) => {
                    if !self.fixed {
                        self.target = Some(name);
                    }
                }
                Action::GaveUp(why) => {
                    let _ = self.reports.send(Report::GaveUp(why));
                }
            }
        }
    }

    /// Sets SkyEQ's target, reports what changed, and notices a lost output.
    fn refresh(&mut self) {
        let node = self.output.node_id();
        if let Some(chosen) = self.router.chosen().map(str::to_owned)
            && !self.graph.sinks.values().any(|s| s.name == chosen)
        {
            self.router.lost(&chosen);
            let graph = &self.graph;
            let actions = self
                .router
                .effective(self.effective.as_deref(), |n| graph.real(n));
            self.apply(actions);
        }
        if !self.fixed
            && node != spa::sys::SPA_ID_INVALID
            && let (Some(target), Some((_, metadata, _))) = (&self.target, &self.metadata)
            && self.sent.as_ref() != Some(&(node, target.clone()))
        {
            metadata.set_property(node, "target.object", None, Some(target));
            self.sent = Some((node, target.clone()));
        }
        let output = self.graph.output_of(node);
        if !self.reported || self.shown != output {
            let _ = self.reports.send(Report::Output(output.clone()));
            self.reported = true;
            self.shown = output;
        }
        let ours = self.effective.as_deref() == Some(self.own.as_str());
        if self.shown_default != Some(ours) {
            let _ = self.reports.send(Report::Default(ours));
            self.shown_default = Some(ours);
        }
        let choices = self.graph.choices(node);
        if self.shown_choices.as_ref() != Some(&choices) {
            let _ = self.reports.send(Report::Outputs(choices.clone()));
            self.shown_choices = Some(choices);
        }
    }

    /// An object went away.
    fn remove(&mut self, id: u32) {
        self.graph.sinks.remove(&id);
        self.graph.devices.remove(&id);
        self.graph.links.remove(&id);
        self.bound.remove(&id);
        if self.metadata.as_ref().is_some_and(|(m, _, _)| *m == id) {
            self.metadata = None;
        }
        self.refresh();
    }
}

/// A new object in the registry: outputs, devices and links are recorded;
/// outputs with a device, devices and the default output's metadata are
/// bound.
fn global(
    watch: &Rc<RefCell<Watch>>,
    registry: &pw::registry::RegistryRc,
    obj: &pw::registry::GlobalObject<&spa::utils::dict::DictRef>,
) {
    let Some(props) = obj.props else {
        return;
    };
    let id = obj.id;
    match obj.type_ {
        ObjectType::Node if props.get("media.class") == Some("Audio/Sink") => {
            let Some(name) = props.get("node.name") else {
                return;
            };
            let sink = Sink {
                name: name.to_owned(),
                description: props
                    .get("node.description")
                    .or_else(|| props.get("node.nick"))
                    .unwrap_or(name)
                    .to_owned(),
                device: props.get("device.id").and_then(|d| d.parse().ok()),
                profile_device: None,
            };
            let has_device = sink.device.is_some();
            watch.borrow_mut().graph.sinks.insert(id, sink);
            if has_device {
                bind_node(watch, registry, obj);
            }
            watch.borrow_mut().refresh();
        }
        ObjectType::Device if props.get("media.class") == Some("Audio/Device") => {
            watch
                .borrow_mut()
                .graph
                .devices
                .insert(id, Device::default());
            bind_device(watch, registry, obj);
        }
        ObjectType::Link => {
            let node = |key| props.get(key).and_then(|v: &str| v.parse::<u32>().ok());
            if let (Some(from), Some(to)) = (node("link.output.node"), node("link.input.node")) {
                let mut w = watch.borrow_mut();
                w.graph.links.insert(id, (from, to));
                w.refresh();
            }
        }
        ObjectType::Metadata
            if props.get("metadata.name") == Some(watch.borrow().metadata_name.as_str()) =>
        {
            bind_metadata(watch, registry, obj);
        }
        _ => {}
    }
}

/// Binds an output's node to learn which of its device's routes is its own.
fn bind_node(
    watch: &Rc<RefCell<Watch>>,
    registry: &pw::registry::RegistryRc,
    obj: &pw::registry::GlobalObject<&spa::utils::dict::DictRef>,
) {
    let Ok(node) = registry.bind::<pw::node::Node, _>(obj) else {
        return;
    };
    let id = obj.id;
    let weak: Weak<RefCell<Watch>> = Rc::downgrade(watch);
    let listener = node
        .add_listener_local()
        .info(move |info| {
            let profile = info
                .props()
                .and_then(|p| p.get("card.profile.device"))
                .and_then(|v| v.parse().ok());
            if let Some(watch) = weak.upgrade() {
                let mut w = watch.borrow_mut();
                if let Some(sink) = w.graph.sinks.get_mut(&id) {
                    sink.profile_device = profile;
                }
                w.refresh();
            }
        })
        .register();
    watch
        .borrow_mut()
        .bound
        .insert(id, Bound::Node(node, listener));
}

/// Binds an audio device to learn its kind and its active routes.
fn bind_device(
    watch: &Rc<RefCell<Watch>>,
    registry: &pw::registry::RegistryRc,
    obj: &pw::registry::GlobalObject<&spa::utils::dict::DictRef>,
) {
    let Ok(device) = registry.bind::<pw::device::Device, _>(obj) else {
        return;
    };
    let id = obj.id;
    let on_info: Weak<RefCell<Watch>> = Rc::downgrade(watch);
    let on_param = on_info.clone();
    let listener = device
        .add_listener_local()
        .info(move |info| {
            let Some(props) = info.props() else {
                return;
            };
            let text = |key| props.get(key).map(str::to_owned);
            if let Some(watch) = on_info.upgrade() {
                let mut w = watch.borrow_mut();
                if let Some(d) = w.graph.devices.get_mut(&id) {
                    d.description = text("device.description");
                    d.api = text("device.api");
                    d.bus = text("device.bus");
                    d.form_factor = text("device.form-factor");
                }
                w.refresh();
            }
        })
        .param(move |_seq, kind, index, _next, param| {
            let Some(watch) = on_param.upgrade() else {
                return;
            };
            let mut w = watch.borrow_mut();
            let Some(d) = w.graph.devices.get_mut(&id) else {
                return;
            };
            if kind == spa::param::ParamType::EnumRoute {
                if index == 0 {
                    d.ports.clear();
                }
                let Some(port) = param.and_then(output_port) else {
                    return;
                };
                d.ports.retain(|p| p.index != port.index);
                d.ports.push(port);
            } else {
                let Some(route) = param.and_then(output_route) else {
                    return;
                };
                d.routes
                    .retain(|r| r.profile_device != route.profile_device);
                d.routes.push(route);
            }
            w.refresh();
        })
        .register();
    device.subscribe_params(&[
        spa::param::ParamType::Route,
        spa::param::ParamType::EnumRoute,
    ]);
    watch
        .borrow_mut()
        .bound
        .insert(id, Bound::Device(device, listener));
}

/// Binds the default output's metadata: the default output, and each
/// stream's target.
fn bind_metadata(
    watch: &Rc<RefCell<Watch>>,
    registry: &pw::registry::RegistryRc,
    obj: &pw::registry::GlobalObject<&spa::utils::dict::DictRef>,
) {
    let Ok(metadata) = registry.bind::<pw::metadata::Metadata, _>(obj) else {
        return;
    };
    let weak: Weak<RefCell<Watch>> = Rc::downgrade(watch);
    let listener = metadata
        .add_listener_local()
        .property(move |subject, key, _kind, value| {
            if let Some(watch) = weak.upgrade() {
                watch.borrow_mut().property(subject, key, value);
            }
            0
        })
        .register();
    watch.borrow_mut().metadata = Some((obj.id, metadata, listener));
}

/// One of a device's `EnumRoute` parameters, if it is an output route.
fn output_port(pod: &spa::pod::Pod) -> Option<Port> {
    let (_, value) =
        spa::pod::deserialize::PodDeserializer::deserialize_any_from(pod.as_bytes()).ok()?;
    let Value::Object(object) = value else {
        return None;
    };
    let mut output = false;
    let mut port = Port {
        index: -1,
        name: String::new(),
        description: String::new(),
        usable: true,
        devices: Vec::new(),
    };
    for property in object.properties {
        match (property.key, property.value) {
            (spa::sys::SPA_PARAM_ROUTE_direction, Value::Id(direction)) => {
                output = direction.0 == spa::sys::SPA_DIRECTION_OUTPUT;
            }
            (spa::sys::SPA_PARAM_ROUTE_index, Value::Int(i)) => port.index = i,
            (spa::sys::SPA_PARAM_ROUTE_name, Value::String(s)) => port.name = s,
            (spa::sys::SPA_PARAM_ROUTE_description, Value::String(s)) => port.description = s,
            (spa::sys::SPA_PARAM_ROUTE_available, Value::Id(a)) => {
                port.usable = a.0 != spa::sys::SPA_PARAM_AVAILABILITY_no;
            }
            (
                spa::sys::SPA_PARAM_ROUTE_devices,
                Value::ValueArray(spa::pod::ValueArray::Int(d)),
            ) => {
                port.devices = d;
            }
            _ => {}
        }
    }
    (output && port.index >= 0 && !port.name.is_empty()).then_some(port)
}

/// The `Route` parameter that switches a device to a port, kept across
/// restarts as Settings keeps it.
fn route_pod(switch: PortSwitch) -> Option<Vec<u8>> {
    let property = |key, value| spa::pod::Property {
        key,
        flags: spa::pod::PropertyFlags::empty(),
        value,
    };
    let object = Value::Object(spa::pod::Object {
        type_: spa::sys::SPA_TYPE_OBJECT_ParamRoute,
        id: spa::sys::SPA_PARAM_Route,
        properties: vec![
            property(spa::sys::SPA_PARAM_ROUTE_index, Value::Int(switch.index)),
            property(
                spa::sys::SPA_PARAM_ROUTE_device,
                Value::Int(switch.profile_device),
            ),
            property(spa::sys::SPA_PARAM_ROUTE_save, Value::Bool(true)),
        ],
    });
    spa::pod::serialize::PodSerializer::serialize(std::io::Cursor::new(Vec::new()), &object)
        .ok()
        .map(|(cursor, _)| cursor.into_inner())
}

/// A device's `Route` parameter, if it is an output route.
fn output_route(pod: &spa::pod::Pod) -> Option<Route> {
    let (_, value) =
        spa::pod::deserialize::PodDeserializer::deserialize_any_from(pod.as_bytes()).ok()?;
    let Value::Object(object) = value else {
        return None;
    };
    let (mut output, mut name, mut description, mut device) = (false, None, None, None);
    for property in object.properties {
        match (property.key, property.value) {
            (spa::sys::SPA_PARAM_ROUTE_direction, Value::Id(direction)) => {
                output = direction.0 == spa::sys::SPA_DIRECTION_OUTPUT;
            }
            (spa::sys::SPA_PARAM_ROUTE_device, Value::Int(d)) => device = Some(d),
            (spa::sys::SPA_PARAM_ROUTE_name, Value::String(s)) => name = Some(s),
            (spa::sys::SPA_PARAM_ROUTE_description, Value::String(s)) => description = Some(s),
            _ => {}
        }
    }
    if !output {
        return None;
    }
    Some(Route {
        name: name?,
        description: description.unwrap_or_default(),
        profile_device: device?,
    })
}
