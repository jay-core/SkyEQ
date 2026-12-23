//! The window's view (card R-4): every model the parts show, as one JSON
//! text QML parses once per change. Only copies numbers and words the app
//! layer computed.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use skyeq_app::library::Library;
use skyeq_app::session::Apply;
use skyeq_app::state::{AbSide, Sound};
use skyeq_app::view::EqPanelModel;
use skyeq_app::window::{WindowModel, macro_name};
use skyeq_core::layers::{LayerDraft, StereoImage};
use skyeq_core::units::{SampleRate, Unit};
use skyeq_engine::device::{DeviceProfile, SPARED_BOOST};
use skyeq_engine::preset::{Curve, SimLayers};
use skyeq_engine::render::{bass_floor, layers_for};
use skyeq_engine::solver::{grid_freq, response};

use crate::editors::{editor_key, kind_key};
use crate::panel::{EqPanelRust, region_name};
use crate::presets::{origin, preset_label};

/// Milliseconds since 1970, for QML's clock.
fn millis(at: SystemTime) -> f64 {
    at.duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64() * 1_000.0)
}

/// The presets in the title row's order: the built-in ones, then yours.
fn presets(panel: &EqPanelRust) -> Vec<Value> {
    let builtin =
        panel.library.builtin().iter().map(
            |p| json!({ "name": p.name, "kind": "STD", "edited": panel.library.edited(&p.name) }),
        );
    let yours =
        panel.library.yours().iter().map(
            |s| json!({ "name": s.preset.name, "kind": "USER", "edited": s.original.is_some() }),
        );
    builtin.chain(yours).collect()
}

/// The preset the sound came from, and its place in `presets`. A sound whose
/// preset you removed is one you have not saved.
fn preset_now(sound: &Sound, library: &Library, presets: &[Value]) -> Value {
    let from = origin(sound, library);
    let index = from.and_then(|name| {
        presets
            .iter()
            .position(|p| p.get("name").and_then(Value::as_str) == Some(name))
    });
    json!({
        "name": from.unwrap_or("No preset"),
        "label": preset_label(sound, library),
        "modified": sound.modified || (sound.preset.is_some() && from.is_none()),
        "index": index,
    })
}

/// The simulation cards, in order: name, what it is, tags, and the
/// voicing's response on the panel's grid (dB, drawn at 48 kHz), as JSON.
pub(crate) fn simulations(library: &Library) -> String {
    let cards: Vec<Value> = library
        .simulations()
        .iter()
        .map(|p| {
            let curve = match &p.curve {
                Curve::Parametric(filters) => response(filters, SampleRate::Hz48000).to_vec(),
                Curve::Points(_) => Vec::new(),
            };
            json!({
                "name": p.name,
                "about": p.meta.description,
                "tags": p.meta.tags,
                "curve": curve,
            })
        })
        .collect();
    Value::Array(cards).to_string()
}

/// What `sim` plays on `device`, in a few words: the physical-limit line of
/// research C11 ("bass below 150 Hz by harmonics").
fn layer_line(sim: Option<&SimLayers>, device: &DeviceProfile) -> String {
    let layers = layers_for(sim, device);
    let mut parts = Vec::new();
    if let Some(b) = layers.bass {
        parts.push(format!("Bass below {:.0} Hz by harmonics", b.corner.get()));
    }
    if layers.dynamics.get() > 0.0 {
        parts.push(format!("Dynamics {:.0} %", layers.dynamics.get()));
    }
    match layers.stereo {
        StereoImage::Width(w) if w.get() < 0.5 => parts.push("Mono".to_owned()),
        StereoImage::Width(w) if (w.get() - 100.0).abs() >= 0.5 => {
            parts.push(format!("Width {:.0} %", w.get()));
        }
        StereoImage::Crossfeed(_) => parts.push("Crossfeed".to_owned()),
        StereoImage::Width(_) | StereoImage::Unchanged => {}
    }
    if sim.is_some_and(|s| s.space.is_some()) {
        parts.push("Space in v2".to_owned());
    }
    if parts.is_empty() {
        "Tone only".to_owned()
    } else {
        parts.join(" · ")
    }
}

/// The sound's layers on the output playing, for the menu's sound chain;
/// an empty text is off. Bypass turns them all off.
fn chain_layers(panel: &EqPanelRust) -> Value {
    let state = Apply::state(panel.studio.session());
    let layers = if state.bypass {
        LayerDraft::OFF
    } else {
        layers_for(state.sound.sim.as_ref(), panel.studio.device())
    };
    let bass = layers.bass.map_or_else(String::new, |b| {
        format!("below {:.0} Hz by harmonics", b.corner.get())
    });
    let dynamics = if layers.dynamics.get() > 0.0 {
        format!("{:.0} % · soft knee, up to 2:1", layers.dynamics.get())
    } else {
        String::new()
    };
    let stereo = match layers.stereo {
        StereoImage::Width(w) if w.get() < 0.5 => "mono".to_owned(),
        StereoImage::Width(w) if (w.get() - 100.0).abs() >= 0.5 => {
            format!("width {:.0} %", w.get())
        }
        StereoImage::Crossfeed(_) => "crossfeed, for headphones".to_owned(),
        StereoImage::Width(_) | StereoImage::Unchanged => String::new(),
    };
    json!({ "bass": bass, "dyn": dynamics, "stereo": stereo })
}

/// Each simulation's [`layer_line`] on the output playing, in card order.
fn simulation_layers(panel: &EqPanelRust) -> Vec<String> {
    let device = panel.studio.device();
    panel
        .library
        .simulations()
        .iter()
        .map(|p| layer_line(p.sim.as_ref(), device))
        .collect()
}

/// The simulation the sound is now, unchanged since it was applied.
fn simulation_playing(panel: &EqPanelRust) -> Option<usize> {
    let sound = &Apply::state(panel.studio.session()).sound;
    let name = sound.preset.as_deref().filter(|_| !sound.modified)?;
    panel
        .library
        .simulations()
        .iter()
        .position(|p| p.name == name)
}

/// The models of `panel` with its EQ panel's `model`, as JSON.
pub(crate) fn view(panel: &EqPanelRust, model: &EqPanelModel) -> String {
    let session = panel.studio.session();
    let window: WindowModel = session.window();
    let state = Apply::state(session);
    let bands: Vec<Value> = model
        .bands
        .iter()
        .map(|b| {
            json!({
                "hz": b.center.get(),
                "label": b.label,
                "gain": b.gain.get(),
                "solved": b.solved.get(),
                "region": region_name(b.region),
            })
        })
        .collect();
    let curve: Vec<[f64; 2]> = model
        .achieved
        .iter()
        .enumerate()
        .map(|(i, &db)| [grid_freq(i), db])
        .collect();
    let rate = panel.studio.rate();
    let filters: Vec<Value> = window
        .filters
        .iter()
        .map(|f| {
            json!({
                "type": kind_key(f.kind),
                "f": f.freq.get(),
                "g": f.gain.get(),
                "q": f.q.get(),
                "curve": response(core::slice::from_ref(f), rate).to_vec(),
            })
        })
        .collect();
    let macros: Vec<Value> = window
        .macros
        .iter()
        .map(|m| json!({ "name": macro_name(m.which), "v": m.value, "ready": m.ready }))
        .collect();
    let log: Vec<Value> = window
        .log
        .iter()
        .map(|l| {
            json!({
                "id": l.id.0,
                "ms": millis(l.at),
                "text": l.text,
                "current": l.current,
                "undone": l.undone,
            })
        })
        .collect();
    let presets = presets(panel);
    json!({
        "editor": editor_key(window.editor),
        "bands": bands,
        "curve": curve,
        "accuracy": model.accuracy.get(),
        "range": model.range.get(),
        "bypass": model.bypassed,
        "selected": window.selected,
        "linked": window.linked.map_or("All", region_name),
        "filters": filters,
        "macros": macros,
        "preset": preset_now(&state.sound, &panel.library, &presets),
        "presets": presets,
        "simulation": simulation_playing(panel),
        "simLayers": simulation_layers(panel),
        "layers": chain_layers(panel),
        "preamp": window.preamp.get(),
        "side": if window.side == AbSide::A { "A" } else { "B" },
        "canUndo": window.can_undo,
        "canRedo": window.can_redo,
        "log": log,
        "spared": panel.studio.device().spared_below().unwrap_or(0.0),
        "sparedBoost": SPARED_BOOST.get(),
        "turnedDown": model.turned_down.get(),
        "lift": panel.studio.device().lift.get(),
        "bass": panel.studio.device().bass.get(),
        "bassFloor": bass_floor(panel.studio.device()).map_or(0.0, Unit::get),
        "output": panel.system.output_text(),
        "outputs": panel.system.outputs_json(),
        "systemWide": panel.system.switch(),
        "live": panel.system.live(),
        "trouble": panel.system.trouble(),
        "playing": panel.listen.running.is_some(),
        "source": panel.listen.source_name(),
        "version": env!("CARGO_PKG_VERSION"),
    })
    .to_string()
}
