import QtQuick
import SkyEQ.App

Item {
    id: screen
    readonly property var m: Store.measure
    readonly property var r: m.result
    readonly property bool running: m.phase === "running"

    Mono { x: Theme.margin; y: 22; text: "Measure · " + (m.output.length > 0 ? m.output : "no output") + (m.has ? " · corrected" : "") }
    Txt { id: head; x: Theme.margin; y: 40; text: "Your speakers, measured"; font.pixelSize: 32; font.weight: Font.Bold; tracking: -0.02; lineHeightMode: Text.FixedHeight; lineHeight: 36 }
    Txt {
        id: desc
        x: Theme.margin
        y: head.y + head.height + 8
        width: Math.min(760, screen.width - Theme.margin * 2)
        wrapMode: Text.WordWrap
        font.pixelSize: 14
        color: Theme.sub
        text: "Put your microphone where you listen, set a moderate volume and keep the room quiet. Three sweeps play straight to this output, around SkyEQ, for about 17 seconds. SkyEQ then fits a gentle correction within the output's limits, and plays it for this output only."
    }

    Row {
        id: actions
        x: Theme.margin
        y: desc.y + desc.height + 20
        spacing: 10
        BoxBtn { visible: !screen.running; text: m.phase === "result" ? "Measure again" : "Measure"; on: m.phase !== "result"; onClicked: EqPanel.measureStart() }
        BoxBtn { visible: screen.running; text: "Stop"; on: true; onClicked: EqPanel.measureStop() }
        BoxBtn { visible: m.phase === "result"; text: "Apply correction"; on: true; onClicked: EqPanel.measureApply() }
        BoxBtn { visible: m.phase === "result"; text: "Discard"; onClicked: EqPanel.measureDiscard() }
        BoxBtn { visible: m.has && !screen.running; text: "Remove correction"; onClicked: EqPanel.correctionRemove() }
    }

    Rectangle {
        id: track
        visible: screen.running
        x: Theme.margin
        y: actions.y + actions.height + 14
        width: Math.min(760, screen.width - Theme.margin * 2)
        height: 4
        color: Theme.line
        Rectangle { width: parent.width * m.progress; height: parent.height; color: Theme.accent }
    }

    Txt {
        id: message
        x: Theme.margin
        y: actions.y + actions.height + 26
        width: Math.min(760, screen.width - Theme.margin * 2)
        wrapMode: Text.WordWrap
        font.pixelSize: 14
        text: m.text
    }

    Rectangle {
        id: hud
        x: Theme.margin
        y: message.y + Math.max(message.height, 20) + 18
        width: screen.width - Theme.margin * 2
        height: Math.max(200, screen.height - y - 24)
        color: Theme.media
        border.width: 1
        border.color: Qt.rgba(1, 1, 1, 0.2)
        readonly property real span: 15
        Canvas {
            id: plot
            anchors.fill: parent
            anchors.margins: 18
            anchors.topMargin: 34
            anchors.bottomMargin: 28
            readonly property var result: screen.r
            onResultChanged: requestPaint()
            onWidthChanged: requestPaint()
            onHeightChanged: requestPaint()
            function xOf(f) { return Math.log(f / 20) / Math.log(1000) * width }
            function yOf(d) { return height / 2 - Math.max(-hud.span, Math.min(hud.span, d)) / hud.span * (height / 2) }
            function line(ctx, hz, db, color, w) {
                ctx.strokeStyle = color
                ctx.lineWidth = w
                ctx.beginPath()
                for (let i = 0; i < hz.length; i++) {
                    const x = xOf(hz[i]), y = yOf(db[i])
                    if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y)
                }
                ctx.stroke()
            }
            onPaint: {
                const ctx = getContext("2d")
                ctx.reset()
                ctx.strokeStyle = "rgba(255,255,255,0.12)"
                ctx.lineWidth = 1
                for (const f of [50, 100, 200, 500, 1000, 2000, 5000, 10000]) {
                    const x = Math.round(xOf(f)) + 0.5
                    ctx.beginPath(); ctx.moveTo(x, 0); ctx.lineTo(x, height); ctx.stroke()
                }
                for (const d of [-10, -5, 5, 10]) {
                    const y = Math.round(yOf(d)) + 0.5
                    ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(width, y); ctx.stroke()
                }
                ctx.strokeStyle = "rgba(255,255,255,0.35)"
                ctx.beginPath(); ctx.moveTo(0, Math.round(yOf(0)) + 0.5); ctx.lineTo(width, Math.round(yOf(0)) + 0.5); ctx.stroke()
                if (!result) return
                line(ctx, result.hz, result.measured, "rgba(255,255,255,0.45)", 1.5)
                line(ctx, result.hz, result.correction, Theme.panelAccent, 1.5)
                line(ctx, result.hz, result.predicted, "#FFFFFF", 2)
            }
        }
        Row {
            x: 18; y: 10
            spacing: 18
            visible: screen.r !== null
            Row { spacing: 6; Rectangle { anchors.verticalCenter: parent.verticalCenter; width: 14; height: 2; color: Qt.rgba(1, 1, 1, 0.45) } Mono { text: "Measured"; color: "#FFFFFF"; opacity: 0.75; font.pixelSize: 10 } }
            Row { spacing: 6; Rectangle { anchors.verticalCenter: parent.verticalCenter; width: 14; height: 2; color: Theme.panelAccent } Mono { text: "Correction" + (screen.r ? " · " + screen.r.bells + " filters" : ""); color: "#FFFFFF"; opacity: 0.75; font.pixelSize: 10 } }
            Row { spacing: 6; Rectangle { anchors.verticalCenter: parent.verticalCenter; width: 14; height: 2; color: "#FFFFFF" } Mono { text: "With correction"; color: "#FFFFFF"; opacity: 0.75; font.pixelSize: 10 } }
        }
        Mono { anchors.right: parent.right; anchors.rightMargin: 18; y: 10; text: "±15 dB"; color: "#FFFFFF"; opacity: 0.5; font.pixelSize: 10 }
        Repeater {
            model: [10, 5, 0, -5, -10]
            Mono {
                x: 22
                y: plot.y + plot.yOf(modelData) - height
                text: (modelData > 0 ? "+" : modelData < 0 ? "−" : "") + Math.abs(modelData)
                color: "#FFFFFF"
                opacity: 0.4
                font.pixelSize: 9
            }
        }
        Repeater {
            model: [[20, "20"], [100, "100"], [1000, "1k"], [10000, "10k"], [20000, "20k"]]
            Mono {
                x: 18 + plot.xOf(modelData[0]) - (modelData[0] === 20000 ? width : 0)
                y: hud.height - 22
                text: modelData[1]
                color: "#FFFFFF"
                opacity: 0.5
                font.pixelSize: 9
            }
        }
        Mono {
            visible: screen.r === null
            anchors.centerIn: parent
            text: screen.running ? "Listening…" : "No measurement yet"
            color: "#FFFFFF"
            opacity: 0.5
        }
    }
}
