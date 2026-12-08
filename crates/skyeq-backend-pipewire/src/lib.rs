//! # skyeq-backend-pipewire — SkyEQ's Linux audio (card R-1)
//!
//! Version 0.2: one PipeWire **playback** stream for Listen. It plays what
//! SkyEQ's own window gives it and nothing else; system audio is untouched
//! until the system-wide sink of P4, which grows from this crate.
//!
//! ```text
//! play() ── thread "skyeq-pipewire": main loop ── stream (stereo f32, RT_PROCESS)
//!                                                   └─ process: fill(&mut [f32]) on PipeWire's audio thread
//! Playback (drop or stop) ── quit message ──→ main loop quits, thread joins
//! record() ── the same, a capture stream: take(&[f32]) per buffer (card R-9)
//! ```
//!
//! The process callback does no allocation and takes no lock: it copies the
//! frames `fill` wrote into PipeWire's buffer.
#![forbid(unsafe_code)]
#![cfg_attr(
    test,
    allow(
        clippy::disallowed_methods,
        reason = "tests build their signals with std maths; product code uses libm (card R-10)"
    )
)]

use std::sync::mpsc;
use std::thread::JoinHandle;

use pipewire as pw;
use pw::properties::properties;
use pw::spa;
use spa::pod::Pod;

/// Most frames handed to `fill` at once (170 ms at 48 kHz, more than any
/// PipeWire quantum SkyEQ runs with). A larger request gets this many.
pub const MAX_FRAMES: usize = 8192;

/// Frames per callback SkyEQ asks for: 512, about 11 ms at 48 kHz.
pub const LATENCY_FRAMES: u32 = 512;

/// Listen and the system-wide sound are stereo.
pub(crate) const CHANNELS: usize = 2;

/// Bytes per frame: two `f32`.
pub(crate) const STRIDE: usize = CHANNELS * size_of::<f32>();

pub mod system;

/// Why the stream did not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StreamError {
    /// The playback thread could not start or ended before reporting.
    Thread,
    /// PipeWire refused (not running, or the stream could not connect).
    PipeWire(String),
}

impl From<pw::Error> for StreamError {
    fn from(e: pw::Error) -> Self {
        Self::PipeWire(e.to_string())
    }
}

/// A running playback stream. Dropping it stops the stream and waits for its
/// thread.
pub struct Playback {
    /// Tells the main loop to quit.
    quit: pw::channel::Sender<()>,
    /// The thread running the main loop.
    thread: Option<JoinHandle<()>>,
}

impl core::fmt::Debug for Playback {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Playback")
            .field("running", &self.thread.is_some())
            .finish_non_exhaustive()
    }
}

impl Playback {
    /// Stops the stream and waits for its thread.
    pub fn stop(mut self) {
        self.shut();
    }

    /// Sends the quit message once and joins the thread.
    fn shut(&mut self) {
        if let Some(thread) = self.thread.take() {
            // If the loop already ended, there is no one to tell.
            let _ = self.quit.send(());
            let _ = thread.join();
        }
    }
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.shut();
    }
}

/// Where a playback stream plays, if not to the default output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// The output's `node.name`.
    pub name: String,
    /// Never play anywhere else: if the output is missing or goes away,
    /// PipeWire ends the stream instead of moving it to the default output.
    /// Tests use this, so a test signal can never reach your speakers.
    pub only: bool,
    /// Plays at exactly its own level: any volume or mute set on the stream,
    /// such as one `WirePlumber` restores from its memory, is put back to
    /// unity at once. Such a stream has no media role, because `WirePlumber`
    /// remembers volumes per role: holding a "Music" stream at unity would
    /// change the volume it remembers for every music app. Tests use this,
    /// so a volume you set for other apps never changes their signal.
    pub unity: bool,
}

/// Starts a stereo `f32` playback stream at `rate` Hz, shown in the system
/// as `name`, to `target` (or the default output). PipeWire calls `fill` on
/// its audio thread for every buffer, with interleaved stereo samples to
/// write. Returns once the stream is connected.
///
/// # Errors
/// [`StreamError`] if PipeWire is not running or the stream cannot connect.
pub fn play<F>(
    name: &str,
    rate: u32,
    target: Option<Target>,
    fill: F,
) -> Result<Playback, StreamError>
where
    F: FnMut(&mut [f32]) + Send + 'static,
{
    on_thread(name, move |name, quit, started| {
        let stream = Playing {
            name,
            rate,
            target: target.as_ref(),
        };
        run(&stream, fill, quit, started)
    })
}

/// A running capture stream. Dropping it stops the stream and waits for its
/// thread.
#[derive(Debug)]
pub struct Recording(Playback);

impl Recording {
    /// Stops the stream and waits for its thread.
    pub fn stop(self) {
        self.0.stop();
    }
}

/// What a capture stream records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// The system's default input.
    DefaultInput,
    /// The input (a microphone) with this `node.name`.
    Input(Target),
    /// What plays on the output with this `node.name`: its monitor. Needs no
    /// microphone.
    Monitor(Target),
}

/// Starts a stereo `f32` capture stream at `rate` Hz, shown in the system as
/// `name`, from `source`. PipeWire calls `take` on its audio thread with
/// each buffer's interleaved stereo samples. The stream has no media role
/// and is held at unity, so a volume set on it never changes what is
/// recorded. Returns once the stream is connected.
///
/// # Errors
/// [`StreamError`] if PipeWire is not running or the stream cannot connect.
pub fn record<F>(name: &str, rate: u32, source: Source, take: F) -> Result<Recording, StreamError>
where
    F: FnMut(&[f32]) + Send + 'static,
{
    on_thread(name, move |name, quit, started| {
        capture(name, rate, &source, take, quit, started)
    })
    .map(Recording)
}

/// Runs `body` on a new thread and waits until it reports that its stream
/// started.
fn on_thread<B>(name: &str, body: B) -> Result<Playback, StreamError>
where
    B: FnOnce(
            &str,
            pw::channel::Receiver<()>,
            &mpsc::Sender<Result<(), StreamError>>,
        ) -> Result<(), StreamError>
        + Send
        + 'static,
{
    let (started_tx, started_rx) = mpsc::channel();
    let (quit, quit_rx) = pw::channel::channel::<()>();
    let name = name.to_owned();
    let thread = std::thread::Builder::new()
        .name("skyeq-pipewire".to_owned())
        .spawn(move || {
            if let Err(e) = body(&name, quit_rx, &started_tx) {
                let _ = started_tx.send(Err(e));
            }
        })
        .map_err(|_| StreamError::Thread)?;
    let mut playback = Playback {
        quit,
        thread: Some(thread),
    };
    match started_rx.recv() {
        Ok(Ok(())) => Ok(playback),
        Ok(Err(e)) => {
            playback.shut();
            Err(e)
        }
        Err(_) => {
            playback.shut();
            Err(StreamError::Thread)
        }
    }
}

/// What the process callback owns.
struct Callback<F> {
    /// The source of samples.
    fill: F,
    /// Room for [`MAX_FRAMES`] frames, allocated once before the stream starts.
    scratch: Vec<f32>,
}

/// The stream format: `f32` little-endian, stereo (front left, front right)
/// at `rate`, as a serialized pod.
pub(crate) fn format(rate: u32) -> Result<Vec<u8>, StreamError> {
    let mut info = spa::param::audio::AudioInfoRaw::new();
    info.set_format(spa::param::audio::AudioFormat::F32LE);
    info.set_rate(rate);
    info.set_channels(2);
    let mut position = [0; spa::param::audio::MAX_CHANNELS];
    let [left, right, ..] = &mut position;
    *left = spa::sys::SPA_AUDIO_CHANNEL_FL;
    *right = spa::sys::SPA_AUDIO_CHANNEL_FR;
    info.set_position(position);
    let object = spa::pod::Value::Object(spa::pod::Object {
        type_: spa::sys::SPA_TYPE_OBJECT_Format,
        id: spa::sys::SPA_PARAM_EnumFormat,
        properties: info.into(),
    });
    let bytes =
        spa::pod::serialize::PodSerializer::serialize(std::io::Cursor::new(Vec::new()), &object)
            .map_err(|e| StreamError::PipeWire(format!("{e:?}")))?;
    Ok(bytes.0.into_inner())
}

/// Writes one buffer: asks `fill` for the frames PipeWire requested.
fn process<F: FnMut(&mut [f32])>(stream: &pw::stream::Stream, state: &mut Callback<F>) {
    let Some(mut buffer) = stream.dequeue_buffer() else {
        return;
    };
    let requested = usize::try_from(buffer.requested()).unwrap_or(0);
    let room = buffer
        .datas_mut()
        .first_mut()
        .and_then(|d| d.data())
        .map_or(0, |bytes| bytes.len() / STRIDE);
    let frames = if requested > 0 {
        requested.min(room)
    } else {
        room
    }
    .min(MAX_FRAMES);
    if let Some(out) = state.scratch.get_mut(..frames * CHANNELS) {
        (state.fill)(out);
        write(&mut buffer, out);
    }
}

/// Copies `samples` (interleaved stereo) into `buffer` as little-endian
/// `f32`, as many whole frames as fit, and marks them valid.
pub(crate) fn write(buffer: &mut pw::buffer::Buffer<'_>, samples: &[f32]) {
    let Some(data) = buffer.datas_mut().first_mut() else {
        return;
    };
    let mut written = 0;
    if let Some(bytes) = data.data() {
        for (dst, sample) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(samples) {
            *dst = sample.to_le_bytes();
            written += 1;
        }
    }
    let frames = written / CHANNELS;
    let chunk = data.chunk_mut();
    *chunk.offset_mut() = 0;
    *chunk.stride_mut() = i32::try_from(STRIDE).unwrap_or(0);
    *chunk.size_mut() = u32::try_from(frames * STRIDE).unwrap_or(0);
}

/// Keeps a stream at exactly unity. Called from its `param_changed`: when
/// its volume or mute changes (`WirePlumber` restoring a remembered volume,
/// or anyone else), puts them back. `WirePlumber` 0.4 ignores
/// `state.restore-props = false` on a node (it compares the text "false"
/// with a boolean), so this is the hold that works on every version.
pub(crate) fn hold_unity(stream: &pw::stream::Stream, id: u32, param: Option<&Pod>) {
    if id != spa::sys::SPA_PARAM_Props || param.is_none_or(is_unity) {
        return;
    }
    let _ = stream.set_control(spa::sys::SPA_PROP_volume, &[1.0]);
    let _ = stream.set_control(spa::sys::SPA_PROP_mute, &[0.0]);
    let _ = stream.set_control(spa::sys::SPA_PROP_channelVolumes, &[1.0; CHANNELS]);
}

/// True if `props` sets no volume other than 1 and no mute.
fn is_unity(props: &Pod) -> bool {
    use spa::pod::{Value, ValueArray, deserialize::PodDeserializer};
    let Ok((_, Value::Object(object))) = PodDeserializer::deserialize_any_from(props.as_bytes())
    else {
        return true;
    };
    let one = |v: f32| (v - 1.0).abs() <= f32::EPSILON;
    object.properties.iter().all(|p| match (p.key, &p.value) {
        (spa::sys::SPA_PROP_volume, Value::Float(v)) => one(*v),
        (spa::sys::SPA_PROP_mute, Value::Bool(muted)) => !muted,
        (spa::sys::SPA_PROP_channelVolumes, Value::ValueArray(ValueArray::Float(v))) => {
            v.iter().copied().all(one)
        }
        _ => true,
    })
}

/// One thread's connection to PipeWire: its main loop, context and core.
/// All three must live as long as anything made through them.
pub(crate) type Connection = (
    pw::main_loop::MainLoopRc,
    pw::context::ContextRc,
    pw::core::CoreRc,
);

/// The client settings that make PipeWire's audio thread real-time. On
/// `PipeWire` 1.0 the default `client.conf` leaves it at normal priority, so
/// a busy system can make it miss a cycle; later versions fold these
/// settings into `client.conf`, and there the default is used.
const REAL_TIME_CONFIG: &str = "client-rt.conf";

/// Connects this thread to PipeWire, with a real-time audio thread where
/// the system grants one.
///
/// # Errors
/// [`StreamError::PipeWire`] if PipeWire is not running.
pub(crate) fn connect() -> Result<Connection, StreamError> {
    pw::init();
    let mainloop = pw::main_loop::MainLoopRc::new(None)?;
    let real_time = properties! { *pw::keys::CONFIG_NAME => REAL_TIME_CONFIG };
    let context = pw::context::ContextRc::new(&mainloop, Some(real_time))
        .or_else(|_| pw::context::ContextRc::new(&mainloop, None))?;
    let core = context.connect_rc(None)?;
    Ok((mainloop, context, core))
}

/// A playback stream's name, rate and target.
struct Playing<'a> {
    /// Shown in the system.
    name: &'a str,
    /// Hz.
    rate: u32,
    /// Where it plays.
    target: Option<&'a Target>,
}

/// The playback thread: connects the stream, reports, runs until told to quit.
fn run<F>(
    playing: &Playing<'_>,
    fill: F,
    quit: pw::channel::Receiver<()>,
    started: &mpsc::Sender<Result<(), StreamError>>,
) -> Result<(), StreamError>
where
    F: FnMut(&mut [f32]) + Send + 'static,
{
    let (mainloop, _context, core) = connect()?;
    let rate = playing.rate;
    // Ask for LATENCY_FRAMES per callback, so a change is heard about 11 ms
    // after it is made (PipeWire may choose more if another stream needs it).
    let latency = format!("{LATENCY_FRAMES}/{rate}");
    let mut props = properties! {
        *pw::keys::MEDIA_TYPE => "Audio",
        *pw::keys::NODE_NAME => playing.name,
        *pw::keys::MEDIA_CATEGORY => "Playback",
        *pw::keys::AUDIO_CHANNELS => "2",
        *pw::keys::NODE_LATENCY => latency.as_str(),
    };
    let unity = playing.target.is_some_and(|t| t.unity);
    if !unity {
        props.insert(*pw::keys::MEDIA_ROLE, "Music");
    }
    if let Some(target) = playing.target {
        props.insert("target.object", target.name.as_str());
        if target.only {
            props.insert("node.dont-reconnect", "true");
        }
        if target.unity {
            props.insert("state.restore-props", "false");
            props.insert("state.restore-target", "false");
        }
    }
    let stream = pw::stream::StreamBox::new(&core, playing.name, props)?;
    let state = Callback {
        fill,
        scratch: vec![0.0; MAX_FRAMES * CHANNELS],
    };
    let listener = stream
        .add_local_listener_with_user_data(state)
        .process(process);
    let _listener = if unity {
        listener.param_changed(|stream, _, id, param| hold_unity(stream, id, param))
    } else {
        listener
    }
    .register()?;
    serve(
        &stream,
        spa::utils::Direction::Output,
        rate,
        &mainloop,
        quit,
        started,
    )
}

/// Connects `stream` in `direction` at `rate`, says it started, and runs the
/// loop until told to quit.
fn serve(
    stream: &pw::stream::Stream,
    direction: spa::utils::Direction,
    rate: u32,
    mainloop: &pw::main_loop::MainLoopRc,
    quit: pw::channel::Receiver<()>,
    started: &mpsc::Sender<Result<(), StreamError>>,
) -> Result<(), StreamError> {
    let format = format(rate)?;
    let pod = Pod::from_bytes(&format)
        .ok_or_else(|| StreamError::PipeWire("bad format pod".to_owned()))?;
    stream.connect(
        direction,
        None,
        pw::stream::StreamFlags::AUTOCONNECT
            | pw::stream::StreamFlags::MAP_BUFFERS
            | pw::stream::StreamFlags::RT_PROCESS,
        &mut [pod],
    )?;
    let looper = mainloop.clone();
    let _quit = quit.attach(mainloop.loop_(), move |()| looper.quit());
    let _ = started.send(Ok(()));
    mainloop.run();
    Ok(())
}

/// The capture thread: connects the stream, reports, runs until told to quit.
fn capture<F>(
    name: &str,
    rate: u32,
    source: &Source,
    take: F,
    quit: pw::channel::Receiver<()>,
    started: &mpsc::Sender<Result<(), StreamError>>,
) -> Result<(), StreamError>
where
    F: FnMut(&[f32]) + Send + 'static,
{
    let (mainloop, _context, core) = connect()?;
    let latency = format!("{LATENCY_FRAMES}/{rate}");
    let mut props = properties! {
        *pw::keys::MEDIA_TYPE => "Audio",
        *pw::keys::NODE_NAME => name,
        *pw::keys::MEDIA_CATEGORY => "Capture",
        *pw::keys::AUDIO_CHANNELS => "2",
        *pw::keys::NODE_LATENCY => latency.as_str(),
        "state.restore-props" => "false",
        "state.restore-target" => "false",
    };
    let target = match source {
        Source::DefaultInput => None,
        Source::Input(target) => Some(target),
        Source::Monitor(target) => {
            props.insert("stream.capture.sink", "true");
            Some(target)
        }
    };
    if let Some(target) = target {
        props.insert("target.object", target.name.as_str());
        if target.only {
            props.insert("node.dont-reconnect", "true");
        }
    }
    let stream = pw::stream::StreamBox::new(&core, name, props)?;
    let mut scratch = vec![0.0_f32; MAX_FRAMES * CHANNELS];
    let _listener = stream
        .add_local_listener_with_user_data(take)
        .process(move |stream, take| {
            if let Some(mut buffer) = stream.dequeue_buffer() {
                let n = system::path::read(&mut buffer, &mut scratch);
                if let Some(samples) = scratch.get(..n) {
                    take(samples);
                }
            }
        })
        .param_changed(|stream, _, id, param| hold_unity(stream, id, param))
        .register()?;
    serve(
        &stream,
        spa::utils::Direction::Input,
        rate,
        &mainloop,
        quit,
        started,
    )
}
