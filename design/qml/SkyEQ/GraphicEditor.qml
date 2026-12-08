import QtQuick

// Graphic EQ (12 or 31 bands) on the instrument frame. Large handles; a band's
// whole column is its hit area; drag across empty space to draw (docs/07 §5).
PanelFrame {
    id: ed
    axisCenters: Store.centers
    axisRatio: Store.ratio
    labelLeft: ""                                    // region chips sit there (below)
    labelRight: Store.bypassed ? "Bypassed" : "Achieved ±" + Store.accuracy.toFixed(2) + " dB · ±" + Store.range + " dB · log"

    // UI-2 (approved): handle = band width − a fixed gap, within limits, so
    // neighbours never touch. The hit area stays the whole column.
    readonly property real gapMin: Store.twelve ? 24 : 14
    readonly property real handleW: Store.twelve ? Math.max(32, Math.min(48, pitch - gapMin))
                                                 : Math.max(12, Math.min(24, pitch - gapMin))
    readonly property real handleH: Store.twelve ? 56 : 44

    Repeater {
        model: Store.centers.length
        Item {
            id: band
            readonly property real g: Store.gains[index] === undefined ? 0 : Store.gains[index]
            readonly property bool sel: index === Store.selected
            readonly property bool grouped: Store.group.indexOf(index) >= 0
            readonly property bool lit: sel || grouped
            x: (index + 0.5) * ed.pitch - ed.handleW / 2
            y: ed.yOf(g) - ed.handleH / 2
            width: ed.handleW
            height: ed.handleH
            Behavior on y { enabled: Store.dragging < 0; NumberAnimation { duration: Theme.travel; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.curve } }

            Rectangle {
                anchors.fill: parent
                color: band.lit ? Theme.panelAccent : Theme.handle
                opacity: Store.bypassed ? 0.45 : 1
                Behavior on color { ColorAnimation { duration: Theme.fast } }
            }
            // grip: a centre notch, plus two short lines on the large 12-band handle
            Rectangle { anchors.centerIn: parent; width: parent.width - 8; height: 2; color: band.lit ? Theme.onPanelAccent : "#010101" }
            Rectangle { visible: Store.twelve; anchors.horizontalCenter: parent.horizontalCenter; y: parent.height / 2 - 9; width: 16; height: 1; color: band.lit ? Theme.onPanelAccent : "#010101"; opacity: 0.5 }
            Rectangle { visible: Store.twelve; anchors.horizontalCenter: parent.horizontalCenter; y: parent.height / 2 + 8; width: 16; height: 1; color: band.lit ? Theme.onPanelAccent : "#010101"; opacity: 0.5 }

            // value tag above the selected handle
            Rectangle {
                visible: band.sel
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.bottom: parent.top
                anchors.bottomMargin: 6
                width: tagText.implicitWidth + 12
                height: 20
                color: Theme.panelAccent
                Mono {
                    id: tagText
                    anchors.centerIn: parent
                    color: Theme.onPanelAccent
                    text: Store.fmtDb(band.g, Store.fine ? 2 : 1) + " dB" + (Store.fine ? " · fine" : "")
                }
            }
        }
    }

    MouseArea {
        id: ma
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: mode === 1 ? Qt.SizeVerCursor : Qt.CrossCursor
        property int mode: 0                      // 0 idle · 1 adjust a handle · 2 draw
        property int band: -1
        property real refY: 0
        property real refDb: 0
        property bool refFine: false
        function col(x) { return Store.clamp(Math.floor(x / ed.pitch), 0, ed.cols - 1) }

        onPressed: (m) => {
            if (m.y < ed.padTop - 6) { m.accepted = false; return }   // the top line holds chips and labels, not bands
            const i = col(m.x)
            Store.select(i)
            band = i
            Store.dragging = i
            Store.fine = (m.modifiers & Qt.ShiftModifier) !== 0
            if (Math.abs(m.y - ed.yOf(Store.gains[i])) <= ed.handleH / 2 + 6) {
                mode = 1; refY = m.y; refDb = Store.gains[i]; refFine = Store.fine
            } else {
                mode = 2
                Store.setMany([i], ed.dbOf(m.y))
            }
        }
        onPositionChanged: (m) => {
            ed.hoverX = m.x; ed.hoverY = m.y
            if (!pressed) return
            const fine = (m.modifiers & Qt.ShiftModifier) !== 0
            if (mode === 1) {
                if (fine !== refFine) { refY = m.y; refDb = Store.gains[band]; refFine = fine }
                Store.fine = fine
                const perPx = 2 * ed.range / ed.trackH * (fine ? 0.1 : 1)
                Store.setGain(band, refDb - (m.y - refY) * perPx, fine ? 0.01 : 0.1)
            } else if (mode === 2) {
                const i = col(m.x), lo = Math.min(i, band), hi = Math.max(i, band), list = []
                for (let k = lo; k <= hi; k++) list.push(k)
                Store.setMany(list, ed.dbOf(m.y))
                band = i
                Store.select(i)
            }
        }
        onReleased: { mode = 0; Store.dragging = -1; Store.fine = false }
        onExited: ed.hoverX = -1
        onDoubleClicked: (m) => Store.setMany([col(m.x)], 0)
        onWheel: (w) => {
            const i = col(w.x)
            const step = (w.modifiers & Qt.ShiftModifier) ? 0.01 : 0.1
            Store.select(i)
            Store.setGain(i, Store.gains[i] + Math.sign(w.angleDelta.y) * step, step)
        }
    }

    // Region chips (UI-3): next to what they affect, in the panel's top line.
    Row {
        x: 16; y: 12
        spacing: 16
        Repeater {
            model: ["All"].concat(Theme.categories)
            Row {
                spacing: 6
                Rectangle { visible: index > 0; anchors.verticalCenter: parent.verticalCenter; width: 8; height: 8; color: index > 0 ? Theme.catColor(modelData) : "transparent" }
                Ul {
                    kind: "mono"
                    text: modelData
                    active: Store.region === modelData
                    color: "#FFFFFF"
                    opacity: Store.region === modelData ? 1 : 0.7
                    onClicked: Store.chooseRegion(modelData)
                }
            }
        }
    }
}
