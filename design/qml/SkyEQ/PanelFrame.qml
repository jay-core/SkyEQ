import QtQuick

// The instrument frame shared by the Graphic, Parametric and Spectrum editors.
// Black in every preset (Manifest's media rule). Layers, bottom to top:
// grid, speaker-floor hatch, analyzer, response curve, editor content, HUD.
Rectangle {
    id: frame
    color: Theme.media
    clip: true

    // ---- Axis --------------------------------------------------------------
    // Log axis aligned to band columns: column i is centred on centers[i].
    property var axisCenters: Store.centers31
    property real axisRatio: Math.pow(10, 0.1)
    property bool linear: false                      // Spectrum may switch to linear
    property bool showColumns: true
    property string mode: "eq"                       // eq | spectrum
    readonly property int cols: axisCenters.length
    readonly property real pitch: width / cols
    readonly property real padTop: 44
    readonly property real padBottom: 14
    readonly property real trackH: height - padTop - padBottom
    readonly property real range: Store.range
    readonly property real fLo: axisCenters[0] / Math.sqrt(axisRatio)
    readonly property real fHi: axisCenters[cols - 1] * Math.sqrt(axisRatio)

    function xOfF(f) {
        if (linear) return (f - fLo) / (fHi - fLo) * width
        return pitch * (Math.log(f / axisCenters[0]) / Math.log(axisRatio) + 0.5)
    }
    function fOfX(x) {
        if (linear) return fLo + x / width * (fHi - fLo)
        return axisCenters[0] * Math.pow(axisRatio, x / pitch - 0.5)
    }
    function yOf(db) { return padTop + (range - db) / (2 * range) * trackH }
    function dbOf(y) { return range - (y - padTop) / trackH * 2 * range }
    function yOfFs(dbfs) { return padTop + (-dbfs) / 72 * trackH }          // spectrum: 0..-72 dBFS

    // ---- HUD text -----------------------------------------------------------
    property string labelLeft: ""
    property string labelRight: ""
    property real hoverX: -1
    property real hoverY: -1
    default property alias content: slot.data

    // ---- Grid (D15: clearly visible, for accuracy and speed) -------------------
    // Every band centre has its own line; 100 Hz, 1 kHz and 10 kHz are stronger.
    // dB lines every 3 dB, stronger every 6 dB, 0 dB strongest. The numbers sit
    // outside the panel (DbScale, BandAxis), so handles never cover them.
    function isDecade(f) { const l = Math.log10(f); return Math.abs(l - Math.round(l)) < 0.01 }
    Canvas {
        id: grid
        anchors.fill: parent
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        Connections { target: frame; function onLinearChanged() { grid.requestPaint() } function onModeChanged() { grid.requestPaint() } }
        Connections { target: Store; function onLayoutChanged() { grid.requestPaint() } }
        onPaint: {
            const ctx = getContext("2d")
            ctx.reset()
            ctx.lineWidth = 1
            const top = frame.padTop, bot = frame.padTop + frame.trackH
            function hline(y, a) { ctx.strokeStyle = "rgba(255,255,255," + a + ")"; ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(width, y); ctx.stroke() }
            function vline(x, a) { ctx.strokeStyle = "rgba(255,255,255," + a + ")"; ctx.beginPath(); ctx.moveTo(x, top); ctx.lineTo(x, bot); ctx.stroke() }
            if (frame.mode === "spectrum") {
                for (let d = 0; d <= 72; d += 6)
                    hline(Math.round(frame.yOfFs(-d)) + 0.5, d % 12 === 0 ? 0.2 : 0.09)
            } else {
                for (let d = -frame.range; d <= frame.range; d += 3)
                    hline(Math.round(frame.yOf(d)) + 0.5, d === 0 ? 0.62 : (d % 6 === 0 ? 0.22 : 0.1))
            }
            if (frame.showColumns && !frame.linear) {
                for (let i = 0; i < frame.cols; i++)
                    vline(Math.round((i + 0.5) * frame.pitch) + 0.5, frame.isDecade(frame.axisCenters[i]) ? 0.34 : 0.17)
            } else {
                // log grid: 1-2-5 per decade, decades strongest; linear: every 1 kHz
                if (frame.linear) {
                    for (let f = 1000; f <= 20000; f += 1000)
                        vline(Math.round(frame.xOfF(f)) + 0.5, f % 5000 === 0 ? 0.3 : 0.14)
                } else {
                    for (let dec = 10; dec <= 10000; dec *= 10)
                        for (let m = 1; m <= 9; m++) {
                            const f = dec * m
                            if (f < frame.fLo || f > frame.fHi) continue
                            vline(Math.round(frame.xOfF(f)) + 0.5, m === 1 ? 0.34 : (m === 2 || m === 5) ? 0.17 : 0.07)
                        }
                }
            }
        }
    }

    // ---- Speaker floor: what this speaker cannot play --------------------------
    Item {
        id: floorZone
        visible: Store.out.floor > 0 && frame.mode === "eq"
        x: 0
        y: frame.padTop
        width: Math.max(0, frame.xOfF(Store.out.floor))
        height: frame.trackH
        Hatch { anchors.fill: parent; ink: "#FFFFFF"; gap: 7; opacity: 0.35 }
        Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: "#FFFFFF"; opacity: 0.5 }
        Mono {
            anchors.left: parent.left; anchors.leftMargin: 28
            anchors.bottom: parent.bottom; anchors.bottomMargin: 8
            text: "Below " + Store.out.floor + " Hz · virtual bass"
            color: "#FFFFFF"
            Rectangle { z: -1; anchors.fill: parent; anchors.margins: -4; color: Theme.media }
        }
    }

    // ---- Analyzer ------------------------------------------------------------------
    Canvas {
        id: analyzer
        anchors.fill: parent
        Connections { target: Store; function onSpectrumPostChanged() { analyzer.requestPaint() } }
        onPaint: {
            const ctx = getContext("2d")
            ctx.reset()
            const cs = Store.centers31, post = Store.spectrumPost, pre = Store.spectrumPre, hold = Store.peakHold
            if (post.length !== 31) return
            const spec = frame.mode === "spectrum"
            const base = frame.padTop + frame.trackH
            for (let i = 0; i < 31; i++) {
                const x0 = frame.xOfF(cs[i] / Math.pow(10, 0.05)), x1 = frame.xOfF(cs[i] * Math.pow(10, 0.05))
                const w = Math.max(1, x1 - x0 - (spec ? 3 : 2))
                const y = spec ? frame.yOfFs(post[i]) : base - (post[i] + 72) / 72 * frame.trackH * 0.55
                ctx.fillStyle = spec ? "rgba(255,255,255,0.42)" : "rgba(255,255,255,0.07)"   // translucent so the grid shows through (UI-1)
                ctx.fillRect(x0 + 1, y, w, base - y)
                if (spec) {
                    const yh = frame.yOfFs(hold[i])
                    ctx.fillStyle = "rgba(255,255,255,0.9)"
                    ctx.fillRect(x0 + 1, yh - 2, w, 2)
                }
            }
            if (spec) {                                     // input, before SkyEQ, as a line
                ctx.strokeStyle = "rgba(255,255,255,0.5)"
                ctx.setLineDash([3, 3])
                ctx.lineWidth = 1
                ctx.beginPath()
                for (let i = 0; i < 31; i++) {
                    const x = frame.xOfF(cs[i]), y = frame.yOfFs(pre[i])
                    if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y)
                }
                ctx.stroke()
            }
        }
    }

    // ---- Response curve -----------------------------------------------------------------
    Canvas {
        id: curve
        anchors.fill: parent
        visible: frame.mode === "eq"
        Connections { target: Store; function onAchievedChanged() { curve.requestPaint() } function onBypassedChanged() { curve.requestPaint() } }
        Connections { target: frame; function onWidthChanged() { curve.requestPaint() } function onHeightChanged() { curve.requestPaint() } }
        onPaint: {
            const ctx = getContext("2d")
            ctx.reset()
            const pts = Store.achieved
            if (pts.length < 2) return
            ctx.lineWidth = 2
            ctx.lineJoin = "round"
            const floor = Store.out.floor
            ctx.strokeStyle = Store.bypassed ? "rgba(255,255,255,0.28)" : "#FFFFFF"
            // solid where the speaker can play, dashed below its floor
            for (let pass = 0; pass < 2; pass++) {
                ctx.setLineDash(pass === 0 ? [] : [4, 4])
                ctx.beginPath()
                let open = false
                for (let i = 0; i < pts.length; i++) {
                    const f = pts[i][0]
                    const below = floor > 0 && f < floor
                    if ((pass === 0) === below) { open = false; continue }
                    const x = frame.xOfF(f), y = frame.yOf(Math.max(-frame.range - 2, Math.min(frame.range + 2, pts[i][1])))
                    if (!open) { ctx.moveTo(x, y); open = true } else ctx.lineTo(x, y)
                }
                ctx.stroke()
            }
        }
    }

    // ---- Editor content (handles, nodes) -------------------------------------------------
    Item { id: slot; anchors.fill: parent }

    // ---- Cursor crosshair and readout ---------------------------------------------------------
    Item {
        visible: frame.hoverX >= 0
        anchors.fill: parent
        Rectangle { x: Math.round(frame.hoverX); y: frame.padTop; width: 1; height: frame.trackH; color: "#FFFFFF"; opacity: 0.35 }
        Rectangle {
            x: Math.min(frame.width - width - 8, frame.hoverX + 10)
            y: frame.padTop + 6
            width: ro.implicitWidth + 12; height: 20
            color: "#FFFFFF"
            Mono {
                id: ro
                anchors.centerIn: parent
                color: "#010101"
                text: Store.fmtHz(frame.fOfX(frame.hoverX)) + " · " +
                      (frame.mode === "spectrum" ? "" : Store.fmtDb(Store.achievedAt(frame.fOfX(frame.hoverX)), 1) + " dB")
            }
        }
    }

    // ---- HUD ---------------------------------------------------------------------------------
    Mono { x: 16; y: 15; text: frame.labelLeft; color: "#FFFFFF"; opacity: 0.85 }
    Mono { anchors.right: parent.right; anchors.rightMargin: 16; y: 15; text: frame.labelRight; color: "#FFFFFF"; opacity: 0.85 }
    Mono {
        visible: Store.bypassed
        anchors.horizontalCenter: parent.horizontalCenter
        y: 17
        text: "Bypassed · you hear the original"
        color: "#010101"
        Rectangle { z: -1; anchors.fill: parent; anchors.margins: -5; color: "#FFFFFF" }
    }
}
