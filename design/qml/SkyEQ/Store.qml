pragma Singleton
import QtQuick

// Mock state and response math for the SkyEQ design prototype. No audio.
// Responses use the analog prototypes the engine matches (docs/01 C3) and a
// fixed-iteration band solver (docs/01 C5), so the curves and the accuracy
// figure on screen are computed, not drawn by hand.
QtObject {
    id: s

    // ---- Navigation and overlays -------------------------------------------
    property string screen: "eq"              // eq | simulate
    property string layout: "g31"             // simple | g12 | g31 | param | spectrum
    property bool focusMode: false
    property bool themeOpen: false
    property bool menuOpen: false             // the hamburger menu (UI-3): every feature beyond the EQ
    property bool bypassed: false
    property string ab: "A"
    property bool dirty: false
    property bool axisLog: true
    property real range: 12
    property string module: "eq"              // chain stage whose editor is open

    readonly property var layouts: [
        { key: "simple", label: "Simple" }, { key: "g12", label: "Graphic 12" },
        { key: "g31", label: "Graphic 31" }, { key: "param", label: "Parametric" },
        { key: "spectrum", label: "Spectrum" }
    ]

    // ---- Outputs -------------------------------------------------------------
    property int output: 0
    readonly property var outputs: [
        { name: "Laptop Speakers", meta: "Built-in · 48 kHz", live: true, floor: 200, boost: 6 },
        { name: "Headphones", meta: "3.5 mm · not connected", live: false, floor: 0, boost: 10 },
        { name: "Living Room TV", meta: "HDMI · 48 kHz", live: false, floor: 100, boost: 6 },
        { name: "Wireless Earbuds", meta: "Bluetooth · AAC", live: false, floor: 0, boost: 10 }
    ]
    readonly property var out: outputs[output]
    property real level: -9.0                 // live peak, dBFS (mock)

    // ---- Presets (a preset is a curve: [type, Hz, dB, Q]) --------------------
    readonly property var presets: [
        { name: "Club Sound System", kind: "SIM", tags: ["Club", "Punch", "Mono bass"], desc: "Sub weight · punchy mids · crisp top · mono bass below 120 Hz",
          curve: [["pk", 50, 8, 0.8], ["pk", 100, 3, 1.0], ["pk", 400, -3, 1.0], ["pk", 3000, 2, 1.0], ["hs", 10000, 3, 0.7]] },
        { name: "Concert Hall", kind: "SIM", tags: ["Hall", "2.0 s", "Wide"], desc: "Large hall · warm low end · air roll-off above 8 kHz",
          curve: [["ls", 150, 2, 0.7], ["hs", 8000, -3, 0.7]] },
        { name: "Studio Monitor", kind: "SIM", tags: ["Nearfield", "Dry", "Flat"], desc: "Neutral nearfield reference · dry · flat to 45 Hz", curve: [] },
        { name: "Hi-Fi Floorstanders", kind: "SIM", tags: ["Living room", "Deep bass"], desc: "House curve · deep bass · gentle downward tilt",
          curve: [["ls", 100, 3, 0.7], ["hs", 4000, -1.5, 0.5]] },
        { name: "Bookshelf Hi-Fi", kind: "SIM", tags: ["Living room", "Port bump"], desc: "Compact speakers · port bump at 100 Hz",
          curve: [["pk", 100, 2, 0.9], ["hs", 12000, 0.5, 0.7]] },
        { name: "Jazz Club", kind: "SIM", tags: ["Small room", "0.6 s"], desc: "Warm midrange · small room · soft top",
          curve: [["pk", 250, 2, 0.7], ["hs", 9000, -2, 0.7]] },
        { name: "Open-Air Festival", kind: "SIM", tags: ["Outdoors", "Distance"], desc: "Sub weight · forward mids · distance roll-off",
          curve: [["pk", 50, 6, 0.8], ["pk", 2000, 2, 1.0], ["hs", 10000, -3, 0.7]] },
        { name: "Car Audio", kind: "SIM", tags: ["Cabin gain", "Close"], desc: "Cabin gain below 60 Hz · scooped low mids · bright top",
          curve: [["ls", 60, 9, 0.7], ["pk", 250, -2, 1.0], ["hs", 8000, 2, 0.7]] },
        { name: "Home Cinema", kind: "SIM", tags: ["Dialogue", "Wide"], desc: "Deep extension · clear dialogue · wide stage",
          curve: [["ls", 60, 3, 0.7], ["pk", 2500, 2, 1.0], ["hs", 8000, -1, 0.7]] },
        { name: "Vintage Valve Radio", kind: "SIM", tags: ["Mono", "Tube"], desc: "Band-limited · midrange bloom · tube warmth",
          curve: [["hp", 120, 0, 0.7], ["pk", 1000, 3, 0.7], ["lp", 5000, 0, 0.7]] },
        { name: "Jukebox Diner", kind: "SIM", tags: ["Small room", "Mono-ish"], desc: "Round bass · soft top · small room",
          curve: [["pk", 100, 4, 0.9], ["pk", 800, -2, 1.0], ["lp", 8000, 0, 0.7]] },
        { name: "Telephone", kind: "SIM", tags: ["Mono", "Narrow"], desc: "300 Hz – 3.4 kHz · mono",
          curve: [["hp", 300, 0, 0.7], ["lp", 3400, 0, 0.7]] },
        { name: "Flat", kind: "STD", tags: [], desc: "No change", curve: [] },
        { name: "Speech Clarity", kind: "STD", tags: [], desc: "Calls · lectures · audiobooks",
          curve: [["ls", 100, -4, 0.7], ["pk", 250, -2, 1.0], ["pk", 3000, 4, 1.0], ["pk", 7000, -1, 2.0]] },
        { name: "Late Night", kind: "STD", tags: [], desc: "Quiet room · loudness compensation",
          curve: [["ls", 80, 3, 0.7], ["hs", 10000, 2, 0.7]] },
        { name: "Bass Boost", kind: "STD", tags: [], desc: "More low end", curve: [["ls", 100, 6, 0.7]] },
        { name: "Treble Boost", kind: "STD", tags: [], desc: "Dull speakers or recordings", curve: [["hs", 6000, 5, 0.7]] },
        { name: "Podcast", kind: "STD", tags: [], desc: "Spoken word on small speakers",
          curve: [["ls", 120, -4, 0.7], ["pk", 2500, 3, 1.2], ["hs", 10000, -1, 0.7]] },
        { name: "Loudness", kind: "STD", tags: [], desc: "Low-volume listening",
          curve: [["ls", 80, 5, 0.7], ["pk", 1000, -1, 0.7], ["hs", 10000, 4, 0.7]] },
        { name: "Movie", kind: "STD", tags: [], desc: "Dialogue and impact",
          curve: [["ls", 80, 4, 0.7], ["pk", 2500, 3, 1.0], ["hs", 10000, 1, 0.7]] },
        { name: "Desk Mix", kind: "USER", tags: [], desc: "Yours · 3 Dec",
          curve: [["pk", 200, -1.5, 1.2], ["pk", 2500, 1.5, 1.0], ["hs", 12000, 1.5, 0.7]] },
        { name: "Evening Vinyl", kind: "USER", tags: [], desc: "Yours · 28 Nov", curve: [["ls", 120, 2, 0.7], ["hs", 9000, -2, 0.7]] },
        { name: "Calls", kind: "USER", tags: [], desc: "Yours · 20 Nov", curve: [["hp", 100, 0, 0.7], ["pk", 3000, 3, 1.0]] },
        { name: "Gym", kind: "USER", tags: [], desc: "Yours · 14 Nov", curve: [["ls", 70, 6, 0.7], ["hs", 9000, 3, 0.7]] }
    ]
    readonly property var railPresets: [0, 1, 2, 7, 13, 14, 20]
    property int preset: 0
    readonly property var cur: presets[preset]

    // ---- Bands -----------------------------------------------------------------
    readonly property var centers31: (function () { const a = []; for (let n = -17; n <= 13; n++) a.push(1000 * Math.pow(10, n / 10)); return a })()
    readonly property var centers12: (function () { const a = []; for (let k = 0; k < 12; k++) a.push(20 * Math.pow(1000, (k + 0.5) / 12)); return a })()
    readonly property var labels31: ["20", "25", "31.5", "40", "50", "63", "80", "100", "125", "160", "200", "250", "315", "400", "500", "630", "800",
                                     "1K", "1.25K", "1.6K", "2K", "2.5K", "3.15K", "4K", "5K", "6.3K", "8K", "10K", "12.5K", "16K", "20K"]
    readonly property var labels12: ["27", "47", "84", "150", "270", "470", "840", "1.5K", "2.7K", "4.7K", "8.4K", "15K"]
    readonly property bool twelve: layout === "g12"
    readonly property var centers: twelve ? centers12 : centers31
    readonly property var labels: twelve ? labels12 : labels31
    readonly property real ratio: twelve ? Math.pow(1000, 1 / 12) : Math.pow(10, 0.1)
    readonly property real q: twelve ? 1.713 : 4.318
    property var gains31: []
    property var gains12: []
    readonly property var gains: twelve ? gains12 : gains31
    property int selected: 21
    property var group: []
    property int dragging: -1
    property bool fine: false
    property string region: "All"

    // ---- Parametric nodes ------------------------------------------------------
    property var nodes: []                    // [{type, f, g, q}]
    property int node: 0
    readonly property var nodeTypes: [
        { key: "pk", label: "Bell" }, { key: "ls", label: "Low shelf" }, { key: "hs", label: "High shelf" },
        { key: "hp", label: "High-pass" }, { key: "lp", label: "Low-pass" }, { key: "nt", label: "Notch" }
    ]

    // ---- Simple macros ---------------------------------------------------------
    property var macros: [
        { name: "Bass", v: 4.0, min: -12, max: 12, unit: "dB", explain: "Lifts 40–160 Hz · low shelf" },
        { name: "Warmth", v: 1.5, min: -12, max: 12, unit: "dB", explain: "Adds body at 200–500 Hz" },
        { name: "Clarity", v: 2.0, min: -12, max: 12, unit: "dB", explain: "Brings voices forward at 2–4 kHz" },
        { name: "Air", v: 1.0, min: -12, max: 12, unit: "dB", explain: "Opens the top above 10 kHz · high shelf" },
        { name: "Space", v: 20, min: 0, max: 100, unit: "%", explain: "Room size and stage width" }
    ]

    // ---- Chain modules (the feature menu) --------------------------------------
    property var modules: [
        { key: "preamp", name: "Preamp", on: true },
        { key: "eq", name: "EQ", on: true },
        { key: "bass", name: "Bass", on: true },
        { key: "dyn", name: "Dynamics", on: true },
        { key: "space", name: "Space", on: false },
        { key: "stereo", name: "Stereo", on: true },
        { key: "protect", name: "Protect", on: true }
    ]

    // ---- Computed response -------------------------------------------------------
    property var solved: []
    property var achieved: []                 // [[Hz, dB]]
    property real accuracy: 0
    property real preamp: 0
    property var spectrumPre: []              // 31 third-octave levels, dBFS
    property var spectrumPost: []
    property var peakHold: []
    property real longTerm: 0.38              // fraction of the speaker's safe long-term level

    // ---- Math ---------------------------------------------------------------------
    function clamp(v, lo, hi) { return Math.max(lo, Math.min(hi, v)) }
    function round(v, step) { return Math.round(v / step) * step }

    // |H(jw)|^2 of an analog biquad (b0 s^2 + b1 s + b2)/(a0 s^2 + a1 s + a2), w = f/f0.
    function biquadDb(w, b, a) {
        const nr = b[2] - b[0] * w * w, ni = b[1] * w
        const dr = a[2] - a[0] * w * w, di = a[1] * w
        return 10 * Math.log10(Math.max(1e-12, (nr * nr + ni * ni) / (dr * dr + di * di)))
    }
    function elemDb(f, e) {
        const type = e[0], f0 = e[1], g = e[2], q = e[3]
        const w = f / f0, A = Math.pow(10, g / 40), sA = Math.sqrt(A)
        switch (type) {
        case "pk": return biquadDb(w, [1, A / q, 1], [1, 1 / (A * q), 1])
        case "ls": return biquadDb(w, [A, A * sA / q, A * A], [A, sA / q, 1])
        case "hs": return biquadDb(w, [A * A, A * sA / q, A], [1, sA / q, A])
        case "hp": return biquadDb(w, [1, 0, 0], [1, 1 / q, 1])
        case "lp": return biquadDb(w, [0, 0, 1], [1, 1 / q, 1])
        case "nt": return biquadDb(w, [1, 0, 1], [1, 1 / q, 1])
        }
        return 0
    }
    function curveDb(f, curve) {
        let d = 0
        for (let i = 0; i < curve.length; i++) d += elemDb(f, curve[i])
        return d
    }
    function bandsDb(f, cs, gs, q) {
        let d = 0
        for (let j = 0; j < cs.length; j++) d += elemDb(f, ["pk", cs[j], gs[j], q])
        return d
    }
    // Fixed-iteration solver (deterministic): band gains whose summed response
    // meets the slider targets at the band centers. Damped (0.7) so steep
    // alternating curves converge too; 30 iterations is a fixed cost.
    // Checked offline: random ±12 dB worst 2.1 dB, alternating ±12 worst 0.25 dB.
    function solve(cs, target, q) {
        let g = target.slice()
        for (let it = 0; it < 30; it++) {
            const next = []
            for (let i = 0; i < cs.length; i++)
                next.push(clamp(g[i] + 0.7 * (target[i] - bandsDb(cs[i], cs, g, q)), -30, 30))
            g = next
        }
        return g
    }
    // Current value of a chain stage, as shown in the menu's Sound chain list.
    function moduleValue(k) {
        switch (k) {
        case "preamp": return fmtDb(preamp) + " dB · auto"
        case "eq": return layout === "param" ? nodes.length + " filters" : layout === "simple" ? "5 macros" : centers.length + " bands"
        case "bass": return out.floor > 0 ? "virtual below " + out.floor + " Hz" : "real"
        case "dyn": return cur.kind === "SIM" ? "punch" : "night"
        case "space": return "hall"
        case "stereo": return "mono bass"
        case "protect": return "−1 dBTP · always on"
        }
        return ""
    }
    function regionOf(f) { return f < 180 ? "Low" : f < 900 ? "Body" : f < 5600 ? "Presence" : "Air" }
    function fmtHz(f) {
        if (f >= 1000) { const k = f / 1000; return (k >= 10 ? k.toFixed(1) : k.toFixed(2)).replace(/\.?0+$/, "") + " kHz" }
        return Math.round(f) + " Hz"
    }
    function fmtDb(v, digits) {
        const d = digits === undefined ? 1 : digits
        const r = Number(v).toFixed(d)
        return (Number(r) > 0 ? "+" : Number(r) < 0 ? "−" : "") + Math.abs(Number(r)).toFixed(d)
    }
    function pad2(n) { return n < 10 ? "0" + n : "" + n }

    function recompute() {
        const pts = []
        let peak = -99
        if (layout === "param" || layout === "simple" || layout === "spectrum") {
            const c = layout === "simple" ? macroCurve() : nodes.map(n => [n.type, n.f, n.g, n.q])
            for (let i = 0; i <= 240; i++) {
                const f = 15 * Math.pow(25000 / 15, i / 240)
                const d = curveDb(f, c)
                pts.push([f, d]); peak = Math.max(peak, d)
            }
            accuracy = 0
            solved = []
        } else {
            const cs = centers, t = gains, qq = q
            const g = solve(cs, t, qq)
            for (let i = 0; i <= 240; i++) {
                const f = 15 * Math.pow(25000 / 15, i / 240)
                const d = bandsDb(f, cs, g, qq)
                pts.push([f, d]); peak = Math.max(peak, d)
            }
            let err = 0
            for (let i = 0; i < cs.length; i++) {
                err = Math.max(err, Math.abs(bandsDb(cs[i], cs, g, qq) - t[i]))
                if (i + 1 < cs.length) {
                    const fm = Math.sqrt(cs[i] * cs[i + 1])
                    err = Math.max(err, Math.abs(bandsDb(fm, cs, g, qq) - 0.5 * (t[i] + t[i + 1])))
                }
            }
            accuracy = err
            solved = g
        }
        achieved = pts
        preamp = -Math.max(0, peak)
    }
    function macroCurve() {
        return [["ls", 100, macros[0].v, 0.7], ["pk", 300, macros[1].v, 0.8], ["pk", 3000, macros[2].v, 0.9], ["hs", 10000, macros[3].v, 0.7]]
    }
    function achievedAt(f) {
        if (achieved.length === 0) return 0
        const t = Math.log(f / 15) / Math.log(25000 / 15) * 240
        const i = clamp(Math.floor(t), 0, 239), k = clamp(t - i, 0, 1)
        return achieved[i][1] * (1 - k) + achieved[i + 1][1] * k
    }

    // ---- Actions ----------------------------------------------------------------------
    function applyPreset(i) {
        preset = i
        const c = presets[i].curve
        gains31 = centers31.map(f => round(clamp(curveDb(f, c), -range, range), 0.1))
        gains12 = centers12.map(f => round(clamp(curveDb(f, c), -range, range), 0.1))
        nodes = c.map(e => ({ type: e[0], f: e[1], g: e[2], q: e[3] }))
        node = 0
        group = []
        region = "All"
        dirty = false
        recompute()
    }
    // Switching 31 <-> 12 keeps the selection on the nearest band (by log
    // distance) and rebuilds the region group, so no index points past the end.
    function nearestBand(cs, f) {
        let b = 0
        for (let i = 1; i < cs.length; i++)
            if (Math.abs(Math.log(cs[i] / f)) < Math.abs(Math.log(cs[b] / f))) b = i
        return b
    }
    function setLayout(k) {
        const f = centers[clamp(selected, 0, centers.length - 1)]
        group = []
        selected = 0
        layout = k
        screen = "eq"
        selected = nearestBand(centers, f)
        chooseRegion(region)
        if (region !== "All") selected = nearestBand(centers, f)
        recompute()
    }
    function setGain(i, v, step) {
        const st = step === undefined ? 0.1 : step
        const val = round(clamp(v, -range, range), st)
        const a = (twelve ? gains12 : gains31).slice()
        const delta = val - a[i]
        if (group.indexOf(i) >= 0) {
            for (let k = 0; k < group.length; k++) a[group[k]] = round(clamp(a[group[k]] + delta, -range, range), st)
        } else {
            a[i] = val
        }
        if (twelve) gains12 = a; else gains31 = a
        dirty = true
        recompute()
    }
    // Draw and reset: set several bands to one value, ignoring the group.
    function setMany(list, v) {
        const a = (twelve ? gains12 : gains31).slice()
        const val = round(clamp(v, -range, range), 0.1)
        for (let k = 0; k < list.length; k++) a[list[k]] = val
        if (twelve) gains12 = a; else gains31 = a
        dirty = true
        recompute()
    }
    function nudge(i, d) { setGain(i, gains[i] + d, Math.abs(d) < 0.1 ? 0.01 : 0.1) }
    function select(i) { selected = clamp(i, 0, centers.length - 1) }
    function chooseRegion(name) {
        region = name
        if (name === "All") { group = []; return }
        const g = []
        for (let i = 0; i < centers.length; i++) if (regionOf(centers[i]) === name) g.push(i)
        group = g
        if (g.length > 0) selected = g[0]
    }
    function setNode(i, patch) {
        const a = nodes.slice()
        a[i] = Object.assign({}, a[i], patch)
        a[i].f = clamp(a[i].f, 16, 22000)
        a[i].g = round(clamp(a[i].g, -range, range), 0.1)
        a[i].q = round(clamp(a[i].q, 0.3, 12), 0.01)
        nodes = a
        dirty = true
        recompute()
    }
    function setMacro(i, v) {
        const a = macros.slice()
        a[i] = Object.assign({}, a[i], { v: round(clamp(v, a[i].min, a[i].max), a[i].unit === "%" ? 1 : 0.1) })
        macros = a
        dirty = true
        recompute()
    }
    function toggleModule(k) {
        modules = modules.map(m => m.key === k && k !== "protect" ? Object.assign({}, m, { on: !m.on }) : m)
    }

    // ---- Mock analyzer: music-like third-octave spectrum with movement -----------------
    property real tick: 0
    function stepSpectrum() {
        tick += 1
        const pre = [], post = [], hold = []
        for (let i = 0; i < 31; i++) {
            const f = centers31[i]
            const shape = -16 - 2.6 * Math.abs(Math.log2(f / 120)) - (f > 4000 ? 4 * Math.log2(f / 4000) : 0)
            const wobble = 3.2 * Math.sin(tick * 0.37 + i * 1.7) * Math.sin(tick * 0.11 + i * 0.6)
            const v = clamp(shape + wobble, -72, 0)
            pre.push(v)
            const p = bypassed ? v : clamp(v + achievedAt(f) + preamp, -72, 0)
            post.push(p)
            const h = peakHold.length === 31 ? Math.max(peakHold[i] - 0.4, p) : p
            hold.push(h)
        }
        spectrumPre = pre; spectrumPost = post; peakHold = hold
        level = clamp(-10 + 2.5 * Math.sin(tick * 0.23) + 1.2 * Math.sin(tick * 0.71), -24, -1)
    }
    property Timer analyzer: Timer { interval: 100; running: true; repeat: true; onTriggered: s.stepSpectrum() }

    Component.onCompleted: { applyPreset(0); stepSpectrum() }
}
