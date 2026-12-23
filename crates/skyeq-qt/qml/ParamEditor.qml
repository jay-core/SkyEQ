import QtQuick

PanelFrame {
    id: ed
    showColumns: false
    labelLeft: Store.bypassed ? "Response · bypassed" : "Response · " + Store.nodes.length + " filters · exact"
    labelRight: Store.turnedDown > 0 ? "The filters add up past the most boost · whole sound " + Store.fmtDb(-Store.turnedDown, 1) + " dB" : "Range ±" + Store.range + " dB · log axis · double-click to add"

    Canvas {
        id: parts
        anchors.fill: parent
        Connections { target: Store; function onNodesChanged() { parts.requestPaint() } function onNodeChanged() { parts.requestPaint() } }
        Connections { target: ed; function onWidthChanged() { parts.requestPaint() } function onHeightChanged() { parts.requestPaint() } }
        onPaint: {
            const ctx = getContext("2d")
            ctx.reset()
            const hz = Store.achieved
            for (let k = 0; k < Store.nodes.length; k++) {
                const c = Store.nodes[k].curve
                const sel = k === Store.node
                ctx.strokeStyle = sel ? Qt.rgba(Theme.panelAccent.r, Theme.panelAccent.g, Theme.panelAccent.b, 0.9) : "rgba(255,255,255,0.22)"
                ctx.lineWidth = sel ? 1.5 : 1
                ctx.beginPath()
                let open = false
                for (let i = 0; i < c.length && i < hz.length; i++) {
                    const f = hz[i][0]
                    if (f < ed.fLo || f > ed.fHi) continue
                    const x = ed.xOfF(f), y = ed.yOf(Math.max(-ed.range - 2, Math.min(ed.range + 2, c[i])))
                    if (!open) { ctx.moveTo(x, y); open = true } else ctx.lineTo(x, y)
                }
                ctx.stroke()
            }
        }
    }

    Repeater {
        model: Store.nodes.length
        Item {
            readonly property var n: Store.nodes[index]
            readonly property bool sel: index === Store.node
            readonly property bool hasGain: n.type === "pk" || n.type === "ls" || n.type === "hs"
            x: ed.xOfF(n.f) - 16
            y: ed.yOf(hasGain ? n.g : 0) - 16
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
                       text: Store.fmtHz(parent.parent.n.f) + (parent.parent.hasGain ? " · " + Store.fmtDb(parent.parent.n.g) + " dB" : "") + " · Q " + parent.parent.n.q.toFixed(2) }
            }
        }
    }

    Mono {
        visible: Store.nodes.length === 0
        anchors.centerIn: parent
        text: "Double-click to place a filter"
        color: "#FFFFFF"
        opacity: 0.7
    }

    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        property int grab: -1
        property real refX
        property real refY
        property real refF
        property real refG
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
            Store.select(grab)
            refX = m.x; refY = m.y; refF = Store.nodes[grab].f; refG = Store.nodes[grab].g
            Store.dragging = grab
            Store.beginDrag()
        }
        onPositionChanged: (m) => {
            ed.hoverX = m.x
            if (!pressed || grab < 0) return
            const s = (m.modifiers & Qt.ShiftModifier) ? 0.1 : 1
            const f = refF * Math.pow(ed.fOfX(refX + 1) / ed.fOfX(refX), (m.x - refX) * s)
            const g = refG - (m.y - refY) * s * 2 * ed.range / ed.trackH
            Store.setNode(grab, { f: f, g: g })
        }
        onReleased: { if (grab >= 0) Store.endDrag(); grab = -1; Store.dragging = -1 }
        onCanceled: { if (grab >= 0) Store.endDrag(); grab = -1; Store.dragging = -1 }
        onExited: ed.hoverX = -1
        onDoubleClicked: (m) => {
            if (hit(m.x, m.y) >= 0) return
            Store.addNode("pk", ed.fOfX(m.x), Store.clamp(ed.dbOf(m.y), -ed.range, ed.range), 1.0)
        }
        onWheel: (w) => {
            const k = Store.node
            if (k < 0 || k >= Store.nodes.length) return
            Store.setNode(k, { q: Store.nodes[k].q * (w.angleDelta.y > 0 ? 1.05 : 1 / 1.05) })
        }
    }
}
