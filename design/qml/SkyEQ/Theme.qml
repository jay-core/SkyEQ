pragma Singleton
import QtQuick

// Design tokens for SkyEQ, taken from the Manifest design study. Every colour,
// size and motion value in the prototype comes from here, so a preset switch
// re-skins the whole window. Changes from Manifest: the four categories are
// frequency regions, the side panes are narrower, and the instrument panel
// has its own accent fallback (it is black in every preset).
QtObject {
    id: t

    // ---- Type -----------------------------------------------------------
    // The HTML boards use Inter Tight + Martian Mono from Google Fonts.
    // Locally we use the closest installed faces; change these two lines to swap.
    readonly property string sans: "Helvetica Neue LT Pro"
    readonly property string mono: "JetBrains Mono"

    // ---- Grid (Müller-Brockmann) ----------------------------------------
    readonly property int margin: 32
    readonly property int gutter: 16
    readonly property int baseline: 4
    readonly property int railWidth: 240
    readonly property int previewWidth: 380

    // ---- Presets --------------------------------------------------------
    readonly property var categories: ["Low", "Body", "Presence", "Air"]   // frequency regions
    readonly property var presets: [
        { name: "Ink Signal",      mode: "Dark",  bg: "#010101", fg: "#FFFFFF", sub: "#A3A7A5", card: "#F1F0EA", cardFg: "#010101", cardSub: "#55585A", accent: "#DFF140", cats: ["#DFF140", "#FFFFFF", "#8E9291", "#6F7560"] },
        { name: "Charcoal Ember",  mode: "Dark",  bg: "#1E1F21", fg: "#ECEAE4", sub: "#9C9A94", card: "#2A2B2E", cardFg: "#ECEAE4", cardSub: "#A8A6A0", accent: "#FF7A45", cats: ["#FF7A45", "#F2C14E", "#7FB7BE", "#C3A6E0"] },
        { name: "Charcoal Mint",   mode: "Dark",  bg: "#202324", fg: "#E9EDEA", sub: "#9AA39E", card: "#F3F5F2", cardFg: "#202324", cardSub: "#5A625E", accent: "#9FE2BF", cats: ["#9FE2BF", "#E9EDEA", "#F4B393", "#8FB3E8"] },
        { name: "Graphite Butter", mode: "Dark",  bg: "#2B2B2B", fg: "#F2F0EB", sub: "#A8A6A0", card: "#F2F0EB", cardFg: "#2B2B2B", cardSub: "#5F5D58", accent: "#F6E27A", cats: ["#F6E27A", "#F2A7A0", "#A7C7E7", "#C5E0B4"] },
        { name: "Pastel Paper",    mode: "Light", bg: "#FAF7F2", fg: "#1D1C1A", sub: "#6B6862", card: "#FFFFFF", cardFg: "#1D1C1A", cardSub: "#6B6862", accent: "#C9B8F5", cats: ["#C9B8F5", "#F7C6A3", "#B9E4C9", "#B5D3F2"] },
        { name: "Pastel Night",    mode: "Dark",  bg: "#15161A", fg: "#F1EEF7", sub: "#A19DAB", card: "#1F2026", cardFg: "#F1EEF7", cardSub: "#A9A5B3", accent: "#F5B8D0", cats: ["#F5B8D0", "#F6E3A1", "#A8E6CF", "#B8C4F6"] },
        { name: "Bone Olive",      mode: "Light", bg: "#F1F0EA", fg: "#010101", sub: "#55585A", card: "#FFFFFF", cardFg: "#010101", cardSub: "#55585A", accent: "#505544", cats: ["#505544", "#010101", "#8E9291", "#C9CBBE"] },
        { name: "Lattice",         mode: "Light", bg: "#D8D8D4", fg: "#010101", sub: "#4A4D4F", card: "#010101", cardFg: "#FFFFFF", cardSub: "#A3A7A5", accent: "#010101", cats: ["#010101", "#505544", "#FFFFFF", "#8E9291"] },
        { name: "Arctic Cobalt",   mode: "Light", bg: "#EEF2F5", fg: "#0D1B26", sub: "#56656F", card: "#FFFFFF", cardFg: "#0D1B26", cardSub: "#56656F", accent: "#2457E6", cats: ["#2457E6", "#00A3A3", "#F28C28", "#7A5AF8"] },
        { name: "Desert Rust",     mode: "Light", bg: "#E9E1D3", fg: "#2A2118", sub: "#6A5D4E", card: "#F6F1E7", cardFg: "#2A2118", cardSub: "#6A5D4E", accent: "#B5532A", cats: ["#B5532A", "#2A2118", "#8A9A5B", "#D9A441"] },
        { name: "Sonar",           mode: "Dark",  bg: "#061416", fg: "#DDF3F1", sub: "#86A9A6", card: "#0D2427", cardFg: "#DDF3F1", cardSub: "#86A9A6", accent: "#3EF0D0", cats: ["#3EF0D0", "#DDF3F1", "#F0B53E", "#6C8CF5"] },
        { name: "Infrared",        mode: "Dark",  bg: "#0B0B0B", fg: "#F4F4F4", sub: "#9B9B9B", card: "#F4F4F4", cardFg: "#0B0B0B", cardSub: "#5C5C5C", accent: "#FF3B30", cats: ["#FF3B30", "#F4F4F4", "#FF9F0A", "#8E8E93"] }
    ]
    // Swatches offered in the Theme drawer for accent and category overrides.
    readonly property var palette: ["#DFF140", "#FF7A45", "#F5B8D0", "#C9B8F5", "#9FE2BF", "#B5D3F2",
                                    "#F6E27A", "#3EF0D0", "#2457E6", "#B5532A", "#FFFFFF", "#8E9291", "#010101"]

    property int presetIndex: 0
    property string accentOverride: ""
    property var catOverrides: ({})
    property string density: "Comfortable"
    property bool reducedMotion: false

    readonly property var preset: presets[presetIndex]
    readonly property color bg: preset.bg
    readonly property color fg: preset.fg
    readonly property color sub: preset.sub
    readonly property color card: preset.card
    readonly property color cardFg: preset.cardFg
    readonly property color cardSub: preset.cardSub
    readonly property color accent: accentOverride !== "" ? accentOverride : preset.accent
    readonly property color onAccent: onColor(accent)
    readonly property color line: alpha(fg, 0.14)
    readonly property color bar: alpha(fg, 0.18)
    readonly property color hover: alpha(fg, 0.07)
    readonly property color cardLine: alpha(cardFg, 0.22)
    readonly property color well: alpha(cardFg, 0.05)
    readonly property color scrim: Qt.rgba(0.004, 0.004, 0.004, 0.45)
    // Secondary surfaces derived from the preset, so every preset gets them.
    readonly property color band: mix(cardFg, card, 0.30)          // olive band on bone in Ink Signal
    readonly property color bandFg: onColor(band)
    readonly property color pageWell: mix(fg, bg, 0.06)            // area behind a document page
    // Where the accent sits on the card it must still read; fall back to ink.
    readonly property color markBg: contrast(accent, card) >= 1.5 ? accent : cardFg
    readonly property color markFg: onColor(markBg)
    readonly property color media: "#010101"                       // viewers stay black in every preset
    readonly property color mediaWell: "#121310"
    // On the black panel the accent must still read (Lattice's accent is black).
    readonly property color panelAccent: contrast(accent, media) >= 1.5 ? accent : "#FFFFFF"
    readonly property color onPanelAccent: onColor(panelAccent)
    readonly property color handle: "#F1F0EA"                      // bone, on black in every preset

    // ---- Motion (measured from the reference site) ----------------------
    // 0.3 s ease-out for transform/opacity/colour, 0.5 s for colour washes,
    // cubic-bezier(0.215, 0.62, 0.34, 1) for anything that travels.
    readonly property int fast: reducedMotion ? 0 : 300
    readonly property int slow: reducedMotion ? 0 : 500
    readonly property int travel: reducedMotion ? 0 : 450
    readonly property int reveal: reducedMotion ? 0 : 900
    readonly property var curve: [0.215, 0.62, 0.34, 1.0, 1.0, 1.0]

    readonly property int rowH: density === "Compact" ? 44 : 56
    // Shortcut glyph for the platform: ⌘ on macOS, Ctrl+ elsewhere.
    readonly property string mod: Qt.platform.os === "osx" ? "⌘" : "Ctrl+"

    // ---- Helpers --------------------------------------------------------
    function alpha(c, a) {
        const k = Qt.lighter(c, 1.0)
        return Qt.rgba(k.r, k.g, k.b, a)
    }
    function lin(v) { return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4) }
    function luminance(c) {
        const k = Qt.lighter(c, 1.0)
        return 0.2126 * lin(k.r) + 0.7152 * lin(k.g) + 0.0722 * lin(k.b)
    }
    function mix(a, b, t) {
        const x = Qt.lighter(a, 1.0), y = Qt.lighter(b, 1.0)
        return Qt.rgba(x.r * t + y.r * (1 - t), x.g * t + y.g * (1 - t), x.b * t + y.b * (1 - t), 1)
    }
    function contrast(a, b) {
        const la = luminance(a), lb = luminance(b)
        return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05)
    }
    // Pick ink (#010101) or white for text on a fill, whichever contrasts more.
    function onColor(c) {
        const L = luminance(c)
        return (L + 0.05) / 0.0503 >= 1.05 / (L + 0.05) ? "#010101" : "#FFFFFF"
    }
    // Colour as a CSS rgba() string, for rich text spans.
    function css(c, a) {
        const k = Qt.lighter(c, 1.0)
        return "rgba(" + Math.round(k.r * 255) + "," + Math.round(k.g * 255) + "," + Math.round(k.b * 255) + "," + (a === undefined ? k.a : a) + ")"
    }
    function catColor(name) {
        const o = catOverrides[name]
        if (o)
            return o
        return preset.cats[categories.indexOf(name)]
    }
    function setCat(name, c) {
        const o = Object.assign({}, catOverrides)
        o[name] = c
        catOverrides = o
    }
    function applyPreset(i) {
        presetIndex = i
        accentOverride = ""
        catOverrides = ({})
    }
    function resetColours() {
        accentOverride = ""
        catOverrides = ({})
    }
}
