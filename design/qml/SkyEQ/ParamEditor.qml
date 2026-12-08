import QtQuick

// Parametric EQ: numbered filter nodes on the curve. Drag sets frequency and
// gain, the wheel sets Q, double-click adds a bell. Each filter's own effect is
// drawn faintly under the sum (docs/08 §5).
PanelFrame {
    id: ed
    showColumns: false
    labelLeft: Store.bypassed ? "Response · bypassed" : "Response · " + Store.nodes.length + " filters · exact"
    labelRight: "Range ±" + Store.range + " dB · log axis · 64-bit"

    Canvas {
        id: parts
        anchors.fill: parent
        Connections { target: Store; function onNodesChanged() { parts.requestPaint() } function onNodeChanged() { parts.requestPaint() } }
        onPaint: {
            const ctx = getContext("2d")
            ctx.reset()
            for (let k = 0; k < Store.nodes.length; k++) {
                const n = Store.nodes[k], e = [n.type, n.f, n.g, n.q]
                const sel = k === Store.node
                ctx.strokeStyle = sel ? Qt.rgba(Theme.panelAccent.r, Theme.panelAccent.g, Theme.panelAccent.b, 0.9) : "rgba(255,255,255,0.22)"
                ctx.lineWidth = sel ? 1.5 : 1
                ctx.beginPath()
                for (let i = 0; i <= 160; i++) {
                    const f = ed.fLo * Math.pow(ed.fHi / ed.fLo, i / 160)
                    const d = Math.max(-ed.range - 2, Math.min(ed.range + 2, Store.elemDb(f, e)))
                    const x = ed.xOfF(f), y = ed.yOf(d)
                    if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y)
                }
                ctx.stroke()
            }
        }
    }

    Repeater {
        model: Store.nodes
        Item {
            readonly property bool sel: index === Store.node
            readonly property bool hasGain: modelData.type === "pk" || modelData.type === "ls" || modelData.type === "hs"
            x: ed.xOfF(modelData.f) - 16
            y: ed.yOf(hasGain ? modelData.g : 0) - 16
            width: 32; height: 32
            Rectangle { anchors.fill: parent; color: parent.sel ? Theme.panelAccent : Theme.handle; opacity: Store.bypassed ? 0.45 : 1 }
            Mono { anchors.centerIn: parent; text: "" + (index + 1); font.pixelSize: 12; color: parent.sel ? Theme.onPanelAccent : "#010101" }
            Rectangle {
                visible: parent.sel
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.bottom: parent.top; anchors.bottomMargin: 6
                width: nt.implicitWidth + 12; height: 20
                color: Theme.panelAccent
                Mono { id: nt; anchors.centerIn: parent; color: Theme.onPanelAccent
                       text: Store.fmtHz(modelData.f) + (parent.parent.hasGain ? " · " + Store.fmtDb(modelData.g) + " dB" : "") + " · Q " + modelData.q.toFixed(2) }
            }
        }
    }

    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        property int grab: -1
        property real refX; property real refY; property real refF; property real refG
        function hit(x, y) {
            for (let k = Store.nodes.length - 1; k >= 0; k--) {
                const n = Store.nodes[k], hasG = n.type === "pk" || n.type === "ls" || n.type === "hs"
                if (Math.abs(x - ed.xOfF(n.f)) <= 20 && Math.abs(y - ed.yOf(hasG ? n.g : 0)) <= 20) return k
            }
            return -1
        }
        onPressed: (m) => {
            grab = hit(m.x, m.y)
            if (grab < 0) return
            Store.node = grab
            refX = m.x; refY = m.y; refF = Store.nodes[grab].f; refG = Store.nodes[grab].g
            Store.dragging = grab
        }
        onPositionChanged: (m) => {
            ed.hoverX = m.x
            if (!pressed || grab < 0) return
            const s = (m.modifiers & Qt.ShiftModifier) ? 0.1 : 1
            const f = refF * Math.pow(ed.fOfX(refX + 1) / ed.fOfX(refX), (m.x - refX) * s)
            const g = refG - (m.y - refY) * s * 2 * ed.range / ed.trackH
            Store.setNode(grab, { f: f, g: g })
        }
        onReleased: { grab = -1; Store.dragging = -1 }
        onExited: ed.hoverX = -1
        onDoubleClicked: (m) => {
            if (hit(m.x, m.y) >= 0 || Store.nodes.length >= 10) return
            Store.nodes = Store.nodes.concat([{ type: "pk", f: ed.fOfX(m.x), g: Store.round(ed.dbOf(m.y), 0.1), q: 1.0 }])
            Store.node = Store.nodes.length - 1
            Store.dirty = true
            Store.recompute()
        }
        onWheel: (w) => {
            const k = Store.node
            if (k < 0 || k >= Store.nodes.length) return
            Store.setNode(k, { q: Store.nodes[k].q * (w.angleDelta.y > 0 ? 1.05 : 1 / 1.05) })
        }
    }
}
