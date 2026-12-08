import QtQuick

// One sound-system simulation: its curve in a small black instrument, its
// name and traits, and Apply.
Item {
    id: card
    property int index: 0
    readonly property var p: Store.presets[index]
    readonly property bool current: index === Store.preset
    height: 196
    Rectangle {
        id: hud
        width: parent.width; height: card.height - 80
        color: Theme.media
        border.width: card.current ? 2 : 1
        border.color: card.current ? Theme.panelAccent : Qt.rgba(1, 1, 1, 0.2)
        Canvas {
            id: c
            anchors.fill: parent
            anchors.margins: 14
            anchors.bottomMargin: 26                 // keep the curve clear of the axis labels
            onWidthChanged: requestPaint()
            onHeightChanged: requestPaint()
            onPaint: {
                const ctx = getContext("2d")
                ctx.reset()
                ctx.strokeStyle = "rgba(255,255,255,0.25)"
                ctx.beginPath(); ctx.moveTo(0, height / 2 + 0.5); ctx.lineTo(width, height / 2 + 0.5); ctx.stroke()
                ctx.strokeStyle = "#FFFFFF"; ctx.lineWidth = 1.5
                ctx.beginPath()
                for (let i = 0; i <= 100; i++) {
                    const f = 20 * Math.pow(1000, i / 100)
                    const d = Math.max(-15, Math.min(15, Store.curveDb(f, card.p.curve)))
                    const x = i / 100 * width, y = height / 2 - d / 15 * (height / 2)
                    if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y)
                }
                ctx.stroke()
            }
        }
        Mono { x: 14; y: hud.height - 22; text: "20 Hz"; color: "#FFFFFF"; opacity: 0.5; font.pixelSize: 9 }
        Mono { anchors.right: parent.right; anchors.rightMargin: 14; y: hud.height - 22; text: "20 kHz"; color: "#FFFFFF"; opacity: 0.5; font.pixelSize: 9 }
    }
    Txt { y: hud.height + 12; width: parent.width; elide: Text.ElideRight; text: card.p.name; font.pixelSize: 17; font.weight: Font.Medium }
    Mono { y: hud.height + 36; width: parent.width; elide: Text.ElideRight; text: card.p.tags.join(" · ") }
    Row {
        y: hud.height + 58
        spacing: 6
        Rectangle { visible: card.current; anchors.verticalCenter: parent.verticalCenter; width: 6; height: 6; color: Theme.accent }
        Ul { kind: "cap"; text: card.current ? "Playing now" : "Apply ↗"; color: card.current ? Theme.fg : Theme.sub; onClicked: Store.applyPreset(card.index) }
    }
    MouseArea { anchors.fill: hud; cursorShape: Qt.PointingHandCursor; onClicked: Store.applyPreset(card.index) }
}
