import QtQuick

Rectangle {
    id: frame
    color: Theme.media
    clip: true

    property var axisCenters: Store.centers31
    property real axisRatio: Math.pow(10, 0.1)
    property bool linear: false
    property bool showColumns: true
    property string mode: "eq"
    property bool strong: false
    readonly property int cols: axisCenters.length
    readonly property real pitch: width / cols
    property real padTop: 44
    property real padBottom: 14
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
    function yOfFs(dbfs) { return padTop + (-dbfs) / 72 * trackH }

    property string labelLeft: ""
    property string labelRight: ""
    property real hoverX: -1
    property real hoverY: -1
    default property alias content: slot.data

    function isDecade(f) { const l = Math.log10(f); return Math.abs(l - Math.round(l)) < 0.01 }
    Canvas {
        id: grid
        anchors.fill: parent
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        Connections { target: frame; function onLinearChanged() { grid.requestPaint() } function onModeChanged() { grid.requestPaint() } function onRangeChanged() { grid.requestPaint() } function onAxisCentersChanged() { grid.requestPaint() } function onPadTopChanged() { grid.requestPaint() } function onTrackHChanged() { grid.requestPaint() } }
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
            } else if (frame.linear) {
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

    Item {
        id: floorZone
        visible: Store.out.floor > 0 && frame.mode === "eq"
        y: frame.padTop
        width: Math.max(0, frame.xOfF(Math.max(1, Store.out.floor)))
        height: frame.trackH
        Hatch { anchors.fill: parent; ink: "#FFFFFF"; gap: 7; opacity: 0.35 }
        Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: "#FFFFFF"; opacity: 0.5 }
        Mono {
            anchors.left: parent.left; anchors.leftMargin: 28
            anchors.bottom: parent.bottom; anchors.bottomMargin: 8
            text: "Below " + Store.out.floor + " Hz · this speaker cannot play it"
            color: "#FFFFFF"
            Rectangle { z: -1; anchors.fill: parent; anchors.margins: -4; color: Theme.media }
        }
    }

    Item {
        id: sparedZone
        visible: Store.out.spared > 0 && frame.mode === "eq" && frame.range > Store.out.sparedBoost
        y: frame.padTop
        width: Math.max(0, frame.xOfF(Math.max(1, Store.out.spared)))
        height: frame.yOf(Store.out.sparedBoost) - frame.padTop
        Hatch { anchors.fill: parent; ink: "#FFFFFF"; gap: 7; opacity: 0.35 }
        Mono {
            x: 28; y: 8
            text: "+" + Store.out.sparedBoost + " dB at most below " + Store.out.spared + " Hz"
            color: "#FFFFFF"
            Rectangle { z: -1; anchors.fill: parent; anchors.margins: -4; color: Theme.media }
        }
    }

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
            const share = frame.strong ? 1 : 0.55
            function level(dbfs) { return spec ? frame.yOfFs(dbfs) : base - (dbfs + 72) / 72 * frame.trackH * share }
            for (let i = 0; i < 31; i++) {
                const x0 = frame.xOfF(cs[i] / Math.pow(10, 0.05)), x1 = frame.xOfF(cs[i] * Math.pow(10, 0.05))
                const w = Math.max(1, x1 - x0 - (spec ? 3 : 2))
                const y = level(post[i])
                ctx.fillStyle = spec ? "rgba(255,255,255,0.42)" : frame.strong ? "rgba(255,255,255,0.22)" : "rgba(255,255,255,0.07)"
                ctx.fillRect(x0 + 1, y, w, base - y)
                if ((spec || frame.strong) && hold.length === 31) {
                    const yh = level(hold[i])
                    ctx.fillStyle = "rgba(255,255,255,0.9)"
                    ctx.fillRect(x0 + 1, yh - 2, w, 2)
                }
            }
            if (spec && pre.length === 31) {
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

    Canvas {
        id: curve
        anchors.fill: parent
        visible: frame.mode === "eq"
        Connections { target: Store; function onAchievedChanged() { curve.requestPaint() } function onBypassedChanged() { curve.requestPaint() } }
        Connections { target: frame; function onWidthChanged() { curve.requestPaint() } function onHeightChanged() { curve.requestPaint() } function onRangeChanged() { curve.requestPaint() } function onAxisCentersChanged() { curve.requestPaint() } function onPadTopChanged() { curve.requestPaint() } function onTrackHChanged() { curve.requestPaint() } }
        onPaint: {
            const ctx = getContext("2d")
            ctx.reset()
            const pts = Store.achieved
            if (pts.length < 2) return
            ctx.lineWidth = 2
            ctx.lineJoin = "round"
            const floor = Store.out.floor
            ctx.strokeStyle = Store.bypassed ? "rgba(255,255,255,0.28)" : "#FFFFFF"
            for (let pass = 0; pass < 2; pass++) {
                ctx.setLineDash(pass === 0 ? [] : [4, 4])
                ctx.beginPath()
                let open = false
                for (let i = 0; i < pts.length; i++) {
                    const f = pts[i][0]
                    if (f < frame.fLo || f > frame.fHi) { open = false; continue }
                    const below = floor > 0 && f < floor
                    if ((pass === 0) === below) { open = false; continue }
                    const x = frame.xOfF(f), y = frame.yOf(Math.max(-frame.range - 2, Math.min(frame.range + 2, pts[i][1])))
                    if (!open) { ctx.moveTo(x, y); open = true } else ctx.lineTo(x, y)
                }
                ctx.stroke()
            }
        }
    }

    Item { id: slot; anchors.fill: parent }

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
