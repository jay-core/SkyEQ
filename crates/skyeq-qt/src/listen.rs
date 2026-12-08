//! Listen in the window (card R-1). The Qt side only starts and stops the
//! PipeWire stream and shows its meters; the sound comes from
//! `skyeq_app::listen` (source, chain, Protect) and the panel's snapshots.
//!
//! While SkyEQ's output runs (card R-3), Listen plays the source dry into
//! it, so you hear exactly what your apps hear. Only when that output cannot
//! run does Listen play through a chain of its own, as in 0.3.

use core::pin::Pin;
use std::sync::Arc;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QUrl};
use skyeq_app::listen::{self, Feed, Source, Track};
use skyeq_backend_pipewire::system::SINK_NAME;
use skyeq_backend_pipewire::{self as backend, Playback, Target};
use skyeq_core::params::Transition;
use skyeq_core::processor::{Fault, Report};
use skyeq_core::units::{Rate, SampleRate, Samples, Unit};
use skyeq_engine::analyzer::{Analyzer, Frame};
use skyeq_engine::layout::{Bands, Layout};

use crate::bridge::qobject;

/// The name the system's sound settings show for Listen's stream.
const STREAM_NAME: &str = "SkyEQ Listen";

/// The window's side of a running chain: its cells, latency, faults and
/// analyzer.
pub(crate) struct Chain {
    /// The window's side of the cells.
    feed: Feed,
    /// The chain's added latency, ms.
    latency_ms: f64,
    /// Faults caught on the audio thread so far.
    faults: u32,
    /// The latest one.
    last_fault: Option<Fault>,
    /// The latest one not handed to the tray yet.
    fresh_fault: Option<Fault>,
    /// The latest meter report.
    report: Option<Report<{ listen::CHANNELS }>>,
    /// The analyzer (card R-4), on the frames the audio thread copies.
    analyzer: Analyzer,
    /// Frames taken from the tap, reused.
    frames: Vec<Frame>,
}

impl Chain {
    /// The window's side of a chain that adds `latency`.
    pub(crate) fn new(feed: Feed, latency: Samples) -> Self {
        let rate = feed.rate();
        let latency_ms = f64::from(latency.0) / rate.hz() * 1000.0;
        let centres: Vec<f64> = (0..Layout::Bands31.count())
            .filter_map(|i| Layout::Bands31.band(i))
            .map(|b| b.center.get())
            .collect();
        let hz = rate as u32;
        Self {
            feed,
            latency_ms,
            faults: 0,
            last_fault: None,
            fresh_fault: None,
            report: None,
            analyzer: Analyzer::new(hz, &centres),
            frames: Vec::with_capacity(listen::TAP_SLOTS),
        }
    }

    /// The analyzer's reading after the frames copied since the last call,
    /// as the JSON the window draws (levels in dB to 0.1), and whether
    /// anything was heard in the last 3 s.
    pub(crate) fn analysis(&mut self) -> (String, bool) {
        self.feed.tapped(&mut self.frames);
        self.analyzer.take(&self.frames);
        let r = self.analyzer.reading();
        let heard = r.true_peak > skyeq_engine::analyzer::FLOOR;
        let tenth = |x: f64| (x * 10.0).round() / 10.0;
        let bands = |v: &[f64]| v.iter().map(|x| tenth(*x)).collect::<Vec<f64>>();
        let json = serde_json::json!({
            "pre": bands(&r.pre),
            "post": bands(&r.post),
            "hold": bands(&r.hold),
            "lufs": tenth(r.loudness),
            "truePeak": tenth(r.true_peak),
            "correlation": (r.correlation * 100.0).round() / 100.0,
        });
        (json.to_string(), heard)
    }

    /// Hands a new sound to the audio thread.
    pub(crate) fn send(&mut self, snap: &listen::Snap) {
        self.feed.send(*snap);
    }

    /// The chain's rate.
    pub(crate) const fn rate(&self) -> SampleRate {
        self.feed.rate()
    }

    /// The chain's added latency, ms.
    pub(crate) const fn latency_ms(&self) -> f64 {
        self.latency_ms
    }

    /// Reads the latest report and the faults caught since the last read,
    /// and returns the report.
    fn hear(&mut self) -> Report<{ listen::CHANNELS }> {
        let report = self.feed.report();
        while let Some(fault) = self.feed.fault() {
            self.faults = self.faults.saturating_add(1);
            self.last_fault = Some(fault);
            self.fresh_fault = Some(fault);
        }
        self.report = Some(report);
        report
    }

    /// The meter line: the latest report, and the faults caught so far.
    pub(crate) fn meter(&mut self) -> String {
        let report = self.hear();
        meter_line(&report, self.faults, self.last_fault)
    }

    /// For the tray: the latest report, and the newest fault not handed
    /// over yet. Reads the audio thread's side first if `fresh`.
    pub(crate) fn heard(
        &mut self,
        fresh: bool,
    ) -> Option<(Report<{ listen::CHANNELS }>, Option<Fault>)> {
        if fresh {
            self.hear();
        }
        Some((self.report?, self.fresh_fault.take()))
    }
}

/// A running listening session.
pub(crate) struct Listening {
    /// Listen's own chain; `None` when it plays through SkyEQ's output.
    chain: Option<Chain>,
    /// The stream's rate.
    rate: SampleRate,
    /// The stream; dropping it stops playback.
    _playback: Playback,
}

/// What Listen plays, and whether it plays.
#[derive(Default)]
pub(crate) struct ListenState {
    /// The loaded file; `None` plays pink noise.
    pub(crate) track: Option<Track>,
    /// The session, while playing.
    pub(crate) running: Option<Listening>,
}

impl ListenState {
    /// Hands a new sound to Listen's own chain, if it plays through one.
    pub(crate) fn send(&mut self, snap: &listen::Snap) {
        if let Some(chain) = self.running.as_mut().and_then(|l| l.chain.as_mut()) {
            chain.send(snap);
        }
    }

    /// The source's name.
    pub(crate) fn source_name(&self) -> String {
        self.track.as_ref().map_or_else(
            || "Pink noise".to_owned(),
            |t| format!("{} ({:.0} s)", t.name, listen::seconds(t)),
        )
    }

    /// What plays, for the status line; `None` when stopped.
    pub(crate) fn describe(&self) -> Option<String> {
        let l = self.running.as_ref()?;
        let khz = l.rate.hz() / 1000.0;
        let source = self.source_name();
        Some(l.chain.as_ref().map_or_else(
            || format!("Listening: {source} · {khz:.1} kHz into SkyEQ"),
            |c| {
                format!(
                    "Listening: {source} · {khz:.1} kHz · chain latency {:.1} ms",
                    c.latency_ms()
                )
            },
        ))
    }

    /// The meters of Listen's own chain, if it plays through one.
    pub(crate) fn meter(&mut self) -> Option<String> {
        Some(self.running.as_mut()?.chain.as_mut()?.meter())
    }

    /// The analyzer of Listen's own chain, if it plays through one.
    pub(crate) fn analysis(&mut self) -> Option<(String, bool)> {
        Some(self.running.as_mut()?.chain.as_mut()?.analysis())
    }
}

/// A gain in dB (silence shows as −200 dB).
fn db(gain: f64) -> f64 {
    20.0 * libm::log10(gain.max(1e-10))
}

/// The meter line for one report.
fn meter_line(r: &Report<{ listen::CHANNELS }>, faults: u32, last: Option<Fault>) -> String {
    let peak = r.peak_out.iter().map(|g| g.get()).fold(0.0, f64::max);
    let faults = last.map_or_else(String::new, |f| format!(" · faults {faults} (last {f:?})"));
    format!(
        "out {:.1} dBFS · limiter {:.1} dB · boost ceiling {:.1} dB · long-term {:.1} dB{faults}",
        db(peak),
        db(r.limiter.get()),
        db(r.ceiling.get()),
        db(r.long_term.get()),
    )
}

/// Reads a WAV file for Listen, in plain words if it cannot.
fn load(url: &QUrl) -> Result<Track, String> {
    let path = url
        .to_local_file()
        .map(|p| String::from(&p))
        .ok_or_else(|| "Listen plays local files only".to_owned())?;
    let name = std::path::Path::new(&path)
        .file_name()
        .map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
    let bytes = std::fs::read(&path).map_err(|e| format!("Cannot read {name}: {e}"))?;
    listen::read_wav(&name, &bytes).map_err(|e| format!("Cannot play {name}: {e:?}"))
}

/// A PipeWire error, in the status line's words.
pub(crate) fn pipewire(e: &backend::StreamError) -> String {
    format!("PipeWire: {e:?}")
}

impl qobject::EqPanel {
    /// Listen is playing (the `playing` property).
    pub(crate) fn is_playing(&self) -> bool {
        self.rust().listen.running.is_some()
    }

    /// Starts playing the loaded file, or pink noise.
    pub(crate) fn play(mut self: Pin<&mut Self>) {
        if self.rust().listen.running.is_none() {
            let outcome = self.as_mut().start();
            self.as_mut().rust_mut().notice = outcome.err();
        }
        self.refresh();
    }

    /// Stops playing.
    pub(crate) fn stop(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().listen.running = None;
        self.refresh();
    }

    /// Loads a WAV file to play (and plays it if Listen was playing).
    pub(crate) fn open_file(mut self: Pin<&mut Self>, url: &QUrl) {
        match load(url) {
            Ok(track) => self.as_mut().switch_to(Some(track)),
            Err(why) => self.as_mut().rust_mut().notice = Some(why),
        }
        self.refresh();
    }

    /// Plays pink noise instead of the file.
    pub(crate) fn use_noise(mut self: Pin<&mut Self>) {
        self.as_mut().switch_to(None);
        self.refresh();
    }

    /// Runs 2 s of pink noise through the current sound in memory (no
    /// stream, no sound) and shows the analyzer's reading of it, held until
    /// something plays.
    pub(crate) fn analyse_offline(mut self: Pin<&mut Self>) {
        let rate = SampleRate::Hz48000;
        let rendered = self
            .as_mut()
            .rust_mut()
            .studio
            .snapshot::<{ listen::SECTIONS }>(rate, Transition::Crossfade);
        let Some((feed, mut effect)) = rendered
            .ok()
            .and_then(|snap| listen::open_effect(snap, rate))
        else {
            return;
        };
        let mut chain = Chain::new(feed, effect.latency());
        let mut noise = listen::PinkNoise::new();
        let mut block = vec![0.0_f32; 1_024 * listen::CHANNELS];
        let mut reading = String::new();
        for _ in 0..(2 * 48_000 / 1_024) {
            for frame in block.as_chunks_mut::<{ listen::CHANNELS }>().0 {
                frame.fill(noise.next_sample());
            }
            effect.process(&mut block);
            reading = chain.analysis().0;
        }
        self.as_mut().rust_mut().reading_from = crate::panel::ReadingFrom::Offline;
        self.as_mut().set_analysis(QString::from(reading.as_str()));
    }

    /// Changes the source; playback restarts on it if it was running.
    fn switch_to(mut self: Pin<&mut Self>, track: Option<Track>) {
        let was_playing = self.as_mut().rust_mut().listen.running.take().is_some();
        self.as_mut().rust_mut().listen.track = track;
        self.as_mut().rust_mut().notice = None;
        if was_playing {
            let outcome = self.as_mut().start();
            self.as_mut().rust_mut().notice = outcome.err();
        }
    }

    /// Starts the stream: dry into SkyEQ's output while it runs (it ends,
    /// rather than playing elsewhere, if that output goes away); otherwise
    /// through Listen's own chain, rendered for the source's rate.
    fn start(mut self: Pin<&mut Self>) -> Result<(), String> {
        let (rate, source) = self
            .rust()
            .listen
            .track
            .as_ref()
            .map_or((SampleRate::Hz48000, Source::Noise), |t| {
                (t.rate, Source::Track(Arc::clone(&t.samples)))
            });
        let (chain, playback) = if self.rust().system.live() {
            let mut dry = listen::Dry::new(source);
            let target = Target {
                name: SINK_NAME.to_owned(),
                only: true,
                unity: false,
            };
            let playback = backend::play(STREAM_NAME, rate as u32, Some(target), move |out| {
                dry.fill(out);
            })
            .map_err(|e| pipewire(&e))?;
            (None, playback)
        } else {
            let snap = self
                .as_mut()
                .rust_mut()
                .studio
                .snapshot::<{ listen::SECTIONS }>(rate, Transition::Crossfade)
                .map_err(|e| format!("Cannot render for {:.0} Hz: {e:?}", rate.hz()))?;
            let (feed, mut player) = listen::open(snap, rate, source)
                .ok_or_else(|| "Listen could not set up".to_owned())?;
            let chain = Chain::new(feed, player.latency());
            let playback = backend::play(STREAM_NAME, rate as u32, None, move |out| {
                player.fill(out);
            })
            .map_err(|e| pipewire(&e))?;
            (Some(chain), playback)
        };
        self.as_mut().rust_mut().listen.running = Some(Listening {
            chain,
            rate,
            _playback: playback,
        });
        Ok(())
    }
}
