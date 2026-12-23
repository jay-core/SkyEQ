pragma Singleton
import QtQuick
import SkyEQ.App

QtObject {
    id: s

    readonly property var v: JSON.parse(EqPanel.view)

    property string screen: "eq"
    property bool focusMode: false
    property bool themeOpen: false
    property bool menuOpen: false
    property bool keysOpen: false
    property bool outputsOpen: false
    property bool axisLog: true
    property int dragging: -1
    property bool fine: false

    readonly property var layouts: [
        { key: "simple", label: "Simple" }, { key: "g12", label: "Graphic 12" },
        { key: "g31", label: "Graphic 31" }, { key: "param", label: "Parametric" },
        { key: "spectrum", label: "Spectrum" }
    ]
    readonly property string layout: v.editor
    readonly property bool graphic: layout === "g12" || layout === "g31" || layout === "spectrum"
    readonly property bool twelve: layout === "g12"

    readonly property var centers31: (function () { const a = []; for (let n = -17; n <= 13; n++) a.push(1000 * Math.pow(10, n / 10)); return a })()
    readonly property var bands: v.bands
    readonly property var centers: bands.length > 0 ? bands.map(b => b.hz) : centers31
    readonly property var labels: bands.map(b => b.label)
    readonly property var gains: bands.map(b => b.gain)
    readonly property var solved: bands.map(b => b.solved)
    readonly property real ratio: centers.length > 1 ? centers[1] / centers[0] : Math.pow(10, 0.1)
    readonly property real q: Math.sqrt(ratio) / (ratio - 1)
    readonly property int selected: v.selected
    readonly property string region: v.linked
    readonly property var group: region === "All" ? [] : bands.map((b, i) => b.region === region ? i : -1).filter(i => i >= 0)

    readonly property var achieved: v.curve
    readonly property real accuracy: v.accuracy
    readonly property real range: v.range
    readonly property real turnedDown: v.turnedDown || 0
    readonly property bool bypassed: v.bypass
    readonly property string ab: v.side
    readonly property bool dirty: v.preset.modified
    readonly property var presets: v.presets
    readonly property int preset: v.preset.index === null || v.preset.index === undefined ? -1 : v.preset.index
    readonly property var picked: presets[preset] || ({ kind: "STD", edited: false })
    readonly property var cur: ({ name: v.preset.name, kind: picked.kind, edited: picked.edited === true })
    readonly property string version: (v.version || "").split(".").slice(0, 2).join(".")
    readonly property string system: Qt.platform.os === "windows" ? "Windows" : Qt.platform.os === "osx" || Qt.platform.os === "macos" ? "macOS" : "Linux"
    readonly property var sims: JSON.parse(EqPanel.simulations)
    readonly property var measure: JSON.parse(EqPanel.measurement)
    readonly property int sim: v.simulation === null || v.simulation === undefined ? -1 : v.simulation
    readonly property var simLayers: v.simLayers || []
    readonly property var chainLayers: v.layers || ({ bass: "", dyn: "", stereo: "" })
    function applySim(i) { EqPanel.applySimulation(i) }
    readonly property real preamp: v.preamp
    readonly property real dial: v.preamp + (v.lift || 0)
    readonly property var log: v.log
    readonly property bool canUndo: v.canUndo
    readonly property bool canRedo: v.canRedo

    readonly property var nodes: v.filters
    readonly property int node: layout === "param" ? Math.min(selected, Math.max(0, nodes.length - 1)) : 0
    readonly property var nodeTypes: [
        { key: "pk", label: "Bell" }, { key: "ls", label: "Low shelf" }, { key: "hs", label: "High shelf" },
        { key: "hp", label: "High-pass" }, { key: "lp", label: "Low-pass" }, { key: "nt", label: "Notch" }
    ]

    readonly property var macroInfo: [
        { min: -12, max: 12, unit: "dB", explain: "Lifts 40–160 Hz · low shelf", wrote: "Low shelf · 100 Hz" },
        { min: -12, max: 12, unit: "dB", explain: "Adds body at 200–500 Hz", wrote: "Bell · 300 Hz" },
        { min: -12, max: 12, unit: "dB", explain: "Brings voices forward at 2–4 kHz", wrote: "Bell · 3 kHz" },
        { min: -12, max: 12, unit: "dB", explain: "Opens the top above 10 kHz · high shelf", wrote: "High shelf · 10 kHz" },
        { min: 0, max: 100, unit: "%", explain: "Room size and stage width · comes with room space (v2)", wrote: "" }
    ]
    readonly property var macros: v.macros.map((m, i) => Object.assign({}, macroInfo[i], { name: m.name, v: m.v, ready: m.ready }))

    readonly property var out: ({ name: v.output.length > 0 ? v.output : "No output", floor: 0, spared: v.spared || 0, sparedBoost: v.sparedBoost, bass: v.bass || 0, bassFloor: v.bassFloor || 0 })
    readonly property var outputs: v.outputs || []
    function chooseOutput(id) { EqPanel.chooseOutput(id); outputsOpen = false }
    readonly property bool systemWide: v.systemWide
    readonly property bool live: v.live
    readonly property string trouble: v.trouble || ""
    readonly property bool playing: v.playing
    readonly property string source: v.source
    readonly property string meter: EqPanel.meter
    readonly property string status: EqPanel.status

    readonly property var modules: [
        { key: "preamp", name: "Preamp", on: true, ready: true },
        { key: "eq", name: "EQ", on: true, ready: true },
        { key: "bass", name: "Bass", on: chainLayers.bass !== "", ready: true },
        { key: "dyn", name: "Dynamics", on: chainLayers.dyn !== "", ready: true },
        { key: "space", name: "Space", on: false, ready: false },
        { key: "stereo", name: "Stereo", on: chainLayers.stereo !== "", ready: true },
        { key: "protect", name: "Protect", on: true, ready: true }
    ]

    readonly property var analysis: EqPanel.analysis.length > 0 ? JSON.parse(EqPanel.analysis) : null
    readonly property var spectrumPre: analysis ? analysis.pre : []
    readonly property var spectrumPost: analysis ? analysis.post : []
    readonly property var peakHold: analysis ? analysis.hold : []
    readonly property real level: analysis ? analysis.lufs : -99
    readonly property real truePeak: analysis ? analysis.truePeak : -99
    readonly property real correlation: analysis ? analysis.correlation : 0

    function clamp(x, lo, hi) { return Math.max(lo, Math.min(hi, x)) }
    function round(x, step) { return Math.round(x / step) * step }
    function regionOf(f) { return f < 180 ? "Low" : f < 900 ? "Body" : f < 5600 ? "Presence" : "Air" }
    function fmtHz(f) {
        if (f >= 1000) { const k = f / 1000; return (k >= 10 ? k.toFixed(1) : k.toFixed(2)).replace(/\.?0+$/, "") + " kHz" }
        return Math.round(f) + " Hz"
    }
    function fmtDb(x, digits) {
        const d = digits === undefined ? 1 : digits
        const r = Number(x).toFixed(d)
        return (Number(r) > 0 ? "+" : Number(r) < 0 ? "−" : "") + Math.abs(Number(r)).toFixed(d)
    }
    function pad2(n) { return n < 10 ? "0" + n : "" + n }
    function achievedAt(f) {
        const pts = achieved
        if (pts.length < 2) return 0
        if (f <= pts[0][0]) return pts[0][1]
        for (let i = 1; i < pts.length; i++) {
            if (f <= pts[i][0]) {
                const k = Math.log(f / pts[i - 1][0]) / Math.log(pts[i][0] / pts[i - 1][0])
                return pts[i - 1][1] * (1 - k) + pts[i][1] * k
            }
        }
        return pts[pts.length - 1][1]
    }
    function moduleValue(k) {
        switch (k) {
        case "preamp": return fmtDb(preamp) + " dB"
        case "eq": return layout === "param" ? nodes.length + " filters" : layout === "simple" ? "4 macros on 31 bands" : centers.length + " bands"
        case "protect": return "−1 dBTP peak limiter · always on"
        case "bass": return chainLayers.bass || "off · a simulation turns it on"
        case "dyn": return chainLayers.dyn || "off · a simulation turns it on"
        case "stereo": return chainLayers.stereo || "off · a simulation turns it on"
        }
        return "room space comes in v2"
    }

    function select(i) { EqPanel.select(clamp(i, 0, Math.max(0, (layout === "param" ? nodes.length : centers.length) - 1))) }
    function beginDrag() { EqPanel.beginDrag() }
    function endDrag() { EqPanel.endDrag() }
    function setGain(i, x, step) { EqPanel.setGain(i, round(clamp(x, -range, range), step === undefined ? 0.1 : step)) }
    function setMany(list, x) {
        if (list.length === 0) return
        EqPanel.draw(Math.min.apply(null, list), Math.max.apply(null, list), round(clamp(x, -range, range), 0.1))
    }
    function nudge(i, d) { EqPanel.nudge(i, d) }
    function setLayout(k) { screen = "eq"; EqPanel.setEditor(k) }
    function chooseRegion(name) { EqPanel.link(name) }
    function applyPreset(i) {
        if (i < 0 || i >= presets.length) return
        if (presets[i].kind === "USER") EqPanel.applyYours(i - EqPanel.builtinCount)
        else EqPanel.applyBuiltin(i)
    }
    function stepPreset(by) {
        const n = presets.length
        if (n === 0) return
        applyPreset(((preset < 0 ? 0 : preset + by) % n + n) % n)
    }
    function setNode(i, patch) {
        const n = Object.assign({}, nodes[i], patch)
        EqPanel.setFilter(i, n.type, n.f, round(n.g, 0.1), round(n.q, 0.01))
    }
    function addNode(type, f, g, q) { EqPanel.addFilter(type, f, round(g, 0.1), q) }
    function removeNode(i) { EqPanel.removeFilter(i) }
    function setMacro(i, x) { EqPanel.setMacro(i, round(x, macros[i].unit === "%" ? 1 : 0.1)) }
    function toggleBypass() { EqPanel.toggleBypass() }
    function switchAb() { EqPanel.switchAb() }
    function undo() { EqPanel.undo() }
    function redo() { EqPanel.redo() }
    function flatten() { EqPanel.flatten() }
    function restore(id) { EqPanel.restore(id) }
    function timeOf(ms) { return new Date(ms).toLocaleTimeString(Qt.locale(), "HH:mm:ss") }
}
