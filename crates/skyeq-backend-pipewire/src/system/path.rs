//! The audio path (card R-3), built the way PipeWire builds its own virtual
//! outputs (filter-chain, loopback):
//!
//! ```text
//! apps ──→ [sink: "SkyEQ", class Audio/Sink] ── process: trigger ──┐
//!                                                                   ▼
//!          [output stream, TRIGGER] ── process: take the sink's newest buffer,
//!                                      run the effect, write ──→ your device
//! ```
//!
//! Both streams share a `node.group`, so one driver runs both in the same
//! cycle (without it every other trigger is refused and half the buffers
//! are lost), and a `node.link-group`, so `WirePlumber` never links the
//! output stream back into SkyEQ's own sink. The output stream is passive:
//! it does not keep your device awake when nothing plays.
//!
//! The output stream plays after the EQ and Protect, so it is held at
//! exactly unity: a volume or mute set on it (one `WirePlumber` restores
//! from its memory, or one set in a mixer) is put back at once, and SkyEQ
//! alone chooses where it goes. SkyEQ's own volume is the sink's, before
//! the EQ, remembered like any output's. With a fixed target (tests) the
//! output stream ends instead of moving to your default output, and the
//! sink is held at unity too.
//!
//! Both process callbacks run on PipeWire's one data thread, one after the
//! other. Each holds the other stream only to call it from there; the
//! reference counts are never touched on that thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use pipewire as pw;
use pw::properties::properties;
use pw::spa::pod::Pod;
use pw::stream::{Stream, StreamFlags, StreamListener, StreamRc};

use crate::{CHANNELS, MAX_FRAMES, STRIDE, StreamError, format, hold_unity, write};

/// The effect the output stream runs on every buffer, in place.
pub(crate) type Effect = Box<dyn FnMut(&mut [f32]) + Send>;

/// What the sink's process callback holds.
struct Sink {
    /// The output stream it triggers.
    output: StreamRc,
    /// Buffers given back unplayed: dropouts SkyEQ caused.
    gaps: Arc<AtomicU32>,
}

/// What the output stream's process callback holds.
struct Pass {
    /// The sink it reads from.
    sink: StreamRc,
    /// The chain and Protect.
    effect: Effect,
    /// Room for [`MAX_FRAMES`] frames, allocated before the stream starts.
    scratch: Vec<f32>,
    /// Buffers with no input or no room, and input buffers skipped:
    /// dropouts SkyEQ caused.
    gaps: Arc<AtomicU32>,
}

/// The two streams and their listeners. Dropping it disconnects both.
pub(crate) struct Path {
    /// SkyEQ's output, as apps see it.
    pub(crate) sink: StreamRc,
    /// The stream to your device.
    pub(crate) output: StreamRc,
    /// Keeps the sink's callback registered.
    _sink_listener: StreamListener<Sink>,
    /// Keeps the output's callback registered.
    _output_listener: StreamListener<Pass>,
}

impl Drop for Path {
    fn drop(&mut self) {
        // Stops both callbacks before their data is dropped.
        let _ = self.output.disconnect();
        let _ = self.sink.disconnect();
    }
}

/// How the path is named and where it sends.
pub(crate) struct Names<'a> {
    /// The sink's `node.name`.
    pub(crate) sink: &'a str,
    /// The sink's name in Settings.
    pub(crate) description: &'a str,
    /// The output stream's `node.name`.
    pub(crate) output: &'a str,
    /// A fixed output to send to (tests), instead of the routing rules.
    pub(crate) target: Option<&'a str>,
}

/// Opens the sink and the output stream at `rate` Hz.
///
/// # Errors
/// [`StreamError::PipeWire`] if either stream cannot be made or connected.
pub(crate) fn open(
    core: &pw::core::CoreRc,
    names: &Names<'_>,
    rate: u32,
    effect: Effect,
    gaps: Arc<AtomicU32>,
) -> Result<Path, StreamError> {
    let group = format!("skyeq.{}", names.sink);
    let mut sink_props = properties! {
        *pw::keys::MEDIA_TYPE => "Audio",
        *pw::keys::MEDIA_CLASS => "Audio/Sink",
        *pw::keys::NODE_NAME => names.sink,
        *pw::keys::NODE_DESCRIPTION => names.description,
        "node.group" => group.as_str(),
        "node.link-group" => group.as_str(),
        *pw::keys::AUDIO_CHANNELS => "2",
    };
    let mut output_props = properties! {
        *pw::keys::MEDIA_TYPE => "Audio",
        *pw::keys::MEDIA_CATEGORY => "Playback",
        *pw::keys::NODE_NAME => names.output,
        *pw::keys::NODE_DESCRIPTION => "SkyEQ to your device",
        "node.group" => group.as_str(),
        "node.link-group" => group.as_str(),
        "node.passive" => "true",
        *pw::keys::AUDIO_CHANNELS => "2",
        "state.restore-props" => "false",
        "state.restore-target" => "false",
    };
    if let Some(target) = names.target {
        output_props.insert("target.object", target);
        output_props.insert("node.dont-reconnect", "true");
        sink_props.insert("state.restore-props", "false");
        sink_props.insert("state.restore-target", "false");
    }
    let sink = StreamRc::new(core.clone(), names.sink, sink_props)?;
    let output = StreamRc::new(core.clone(), names.output, output_props)?;

    let sink_listener = sink
        .add_local_listener_with_user_data(Sink {
            output: output.clone(),
            gaps: Arc::clone(&gaps),
        })
        .process(trigger);
    let sink_listener = if names.target.is_some() {
        sink_listener.param_changed(|stream, _, id, param| hold_unity(stream, id, param))
    } else {
        sink_listener
    }
    .register()?;
    let output_listener = output
        .add_local_listener_with_user_data(Pass {
            sink: sink.clone(),
            effect,
            scratch: vec![0.0; MAX_FRAMES * CHANNELS],
            gaps,
        })
        .process(pass)
        .param_changed(|stream, _, id, param| hold_unity(stream, id, param))
        .register()?;

    let bytes = format(rate)?;
    let pod = || {
        Pod::from_bytes(&bytes).ok_or_else(|| StreamError::PipeWire("bad format pod".to_owned()))
    };
    // The sink is a target for apps; it is never linked anywhere itself.
    let asynchronous = StreamFlags::from_bits_retain(pw::sys::pw_stream_flags_PW_STREAM_FLAG_ASYNC);
    sink.connect(
        pw::spa::utils::Direction::Input,
        None,
        StreamFlags::MAP_BUFFERS | StreamFlags::RT_PROCESS | asynchronous,
        &mut [pod()?],
    )?;
    output.connect(
        pw::spa::utils::Direction::Output,
        None,
        StreamFlags::AUTOCONNECT
            | StreamFlags::MAP_BUFFERS
            | StreamFlags::RT_PROCESS
            | StreamFlags::TRIGGER
            | asynchronous,
        &mut [pod()?],
    )?;
    Ok(Path {
        sink,
        output,
        _sink_listener: sink_listener,
        _output_listener: output_listener,
    })
}

/// The sink's callback: the output stream runs now. If it cannot (not
/// linked yet), the sink's buffers are given back unread and counted, so
/// apps never stall and the loss is never hidden.
fn trigger(sink: &Stream, state: &mut Sink) {
    if state.output.trigger_process().is_err() {
        let mut dropped = 0;
        while sink.dequeue_buffer().is_some() {
            dropped += 1;
        }
        state.gaps.fetch_add(dropped, Ordering::Relaxed);
    }
}

/// The output stream's callback: the sink's newest buffer, through the
/// effect, into the device's buffer. Older buffers, if any waited, are
/// given back and counted as dropouts. PipeWire also calls it once a cycle
/// to ask for more; with no new input that call does nothing.
fn pass(output: &Stream, state: &mut Pass) {
    let Pass {
        sink,
        effect,
        scratch,
        gaps,
    } = state;
    let mut input = None;
    while let Some(buffer) = sink.dequeue_buffer() {
        if input.replace(buffer).is_some() {
            gaps.fetch_add(1, Ordering::Relaxed);
        }
    }
    let Some(mut input) = input else {
        return;
    };
    let Some(mut out) = output.dequeue_buffer() else {
        gaps.fetch_add(1, Ordering::Relaxed);
        return;
    };
    let samples = read(&mut input, scratch);
    if let Some(io) = scratch.get_mut(..samples) {
        effect(io);
        write(&mut out, io);
    }
}

/// Copies a buffer's valid frames (up to [`MAX_FRAMES`]) into `into`;
/// returns how many samples were copied.
pub(crate) fn read(buffer: &mut pw::buffer::Buffer<'_>, into: &mut [f32]) -> usize {
    let Some(data) = buffer.datas_mut().first_mut() else {
        return 0;
    };
    let offset = usize::try_from(data.chunk().offset()).unwrap_or(usize::MAX);
    let size = usize::try_from(data.chunk().size()).unwrap_or(0);
    let Some(bytes) = data.data() else {
        return 0;
    };
    let valid = bytes
        .get(offset..)
        .and_then(|b| b.get(..size))
        .unwrap_or(&[]);
    let frames = (valid.len() / STRIDE).min(MAX_FRAMES);
    let mut copied = 0;
    for (dst, src) in into
        .iter_mut()
        .zip(valid.as_chunks::<4>().0)
        .take(frames * CHANNELS)
    {
        *dst = f32::from_le_bytes(*src);
        copied += 1;
    }
    copied
}
