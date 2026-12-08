import QtQuick

// One readout line under the instrument (UI-3), replacing the inspector card.
// It follows the editor: the selected band (Graphic), the selected filter
// (Parametric), the loudness meters (Spectrum), what the macros wrote (Simple).
Item {
    id: rb
    height: 72
    Rule { width: parent.width }
    Loader {
        anchors.fill: parent
        sourceComponent: Store.layout === "param" ? nodeC : Store.layout === "spectrum" ? meterC : Store.layout === "simple" ? simpleC : bandC
    }

    // ---- Graphic: the selected band ---------------------------------------------
    Component {
        id: bandC
        Item {
            id: b
            readonly property int i: Store.selected
            readonly property real f: Store.centers[i] || Store.centers[0]
            readonly property real g: Store.gains[i] || 0
            readonly property string reg: Store.regionOf(f)
            Row {
                anchors.verticalCenter: parent.verticalCenter
                spacing: 32
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 4
                    Mono { text: Store.pad2(b.i + 1) + " / " + Store.centers.length }
                    Row { spacing: 6
                        Rectangle { anchors.verticalCenter: parent.verticalCenter; width: 8; height: 8; color: Theme.catColor(b.reg) }
                        Cap { text: b.reg + (Store.group.length > 0 ? " · " + Store.group.length + " linked" : "") } }
                }
                Txt { anchors.verticalCenter: parent.verticalCenter; text: Store.fmtHz(b.f); font.pixelSize: 24; font.weight: Font.Medium }
                Row {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 6
                    Txt { text: Store.fmtDb(b.g, Store.fine ? 2 : 1); font.pixelSize: 40; font.weight: Font.Light; tracking: -0.03; lineHeightMode: Text.FixedHeight; lineHeight: 40 }
                    Cap { anchors.bottom: parent.bottom; anchors.bottomMargin: 4; text: "dB"; font.capitalization: Font.MixedCase; color: Theme.sub }
                }
                Field { anchors.verticalCenter: parent.verticalCenter; ink: Theme.fg; subInk: Theme.sub; label: "Solved gain"; value: Store.solved.length ? Store.fmtDb(Store.solved[b.i], 2) + " dB" : "—" }
                Field { anchors.verticalCenter: parent.verticalCenter; ink: Theme.fg; subInk: Theme.sub; label: "Band error"; value: Math.abs(Store.achievedAt(b.f) - b.g).toFixed(2) + " dB" }
                Field { anchors.verticalCenter: parent.verticalCenter; ink: Theme.fg; subInk: Theme.sub; label: "Width"; value: "Q " + Store.q.toFixed(2) }
            }
            Row {
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: 6
                Repeater {
                    model: [-1, -0.1, 0.1, 1]
                    Ctl { text: (modelData > 0 ? "+" : "−") + Math.abs(modelData); minW: 52; height: 40; ink: Theme.fg; paper: Theme.bg; rule: Theme.line; onClicked: Store.nudge(b.i, modelData) }
                }
                Item { width: 10; height: 1 }
                Ul { anchors.verticalCenter: parent.verticalCenter; text: "Reset"; onClicked: Store.setMany([b.i], 0) }
            }
        }
    }

    // ---- Parametric: the selected filter -------------------------------------------
    Component {
        id: nodeC
        Item {
            id: nd
            readonly property var n: Store.nodes.length ? Store.nodes[Store.node] : ({ type: "pk", f: 1000, g: 0, q: 1 })
            readonly property bool hasGain: n.type === "pk" || n.type === "ls" || n.type === "hs"
            Row {
                anchors.verticalCenter: parent.verticalCenter
                spacing: 28
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 4
                    Mono { text: "Filter " + Store.pad2(Store.node + 1) + " / " + Store.pad2(Store.nodes.length) }
                    Row { spacing: 6
                        Rectangle { anchors.verticalCenter: parent.verticalCenter; width: 8; height: 8; color: Theme.catColor(Store.regionOf(nd.n.f)) }
                        Cap { text: Store.regionOf(nd.n.f) } }
                }
                Row {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 4
                    Repeater {
                        model: Store.nodeTypes
                        Ctl { text: modelData.label; size: 12; height: 32; on: nd.n.type === modelData.key; ink: Theme.fg; paper: Theme.bg; rule: Theme.line; onClicked: Store.setNode(Store.node, { type: modelData.key }) }
                    }
                }
                Txt { anchors.verticalCenter: parent.verticalCenter; text: Store.fmtHz(nd.n.f); font.pixelSize: 24; font.weight: Font.Medium }
                Row {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 6
                    Txt { text: nd.hasGain ? Store.fmtDb(nd.n.g) : "—"; font.pixelSize: 40; font.weight: Font.Light; tracking: -0.03; lineHeightMode: Text.FixedHeight; lineHeight: 40 }
                    Cap { anchors.bottom: parent.bottom; anchors.bottomMargin: 4; text: nd.hasGain ? "dB" : ""; font.capitalization: Font.MixedCase; color: Theme.sub }
                }
                Field { anchors.verticalCenter: parent.verticalCenter; ink: Theme.fg; subInk: Theme.sub; label: "Width"; value: "Q " + nd.n.q.toFixed(2) }
            }
            Row {
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: 6
                Ctl { text: "Q −"; minW: 52; height: 40; ink: Theme.fg; paper: Theme.bg; rule: Theme.line; onClicked: Store.setNode(Store.node, { q: nd.n.q / 1.1 }) }
                Ctl { text: "Q +"; minW: 52; height: 40; ink: Theme.fg; paper: Theme.bg; rule: Theme.line; onClicked: Store.setNode(Store.node, { q: nd.n.q * 1.1 }) }
                Ctl { text: "−0.1"; minW: 52; height: 40; ink: Theme.fg; paper: Theme.bg; rule: Theme.line; onClicked: Store.setNode(Store.node, { g: nd.n.g - 0.1 }) }
                Ctl { text: "+0.1"; minW: 52; height: 40; ink: Theme.fg; paper: Theme.bg; rule: Theme.line; onClicked: Store.setNode(Store.node, { g: nd.n.g + 0.1 }) }
            }
        }
    }

    // ---- Spectrum: loudness and stereo meters (read-only) ----------------------------
    Component {
        id: meterC
        Item {
            Row {
                anchors.verticalCenter: parent.verticalCenter
                spacing: 36
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 4
                    Mono { text: "Loudness" }
                    Cap { text: "ITU-R BS.1770" }
                }
                Row {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 6
                    Txt { text: "−14.2"; font.pixelSize: 40; font.weight: Font.Light; tracking: -0.03; lineHeightMode: Text.FixedHeight; lineHeight: 40 }
                    Cap { anchors.bottom: parent.bottom; anchors.bottomMargin: 4; text: "LUFS short-term"; color: Theme.sub }
                }
                Field { anchors.verticalCenter: parent.verticalCenter; ink: Theme.fg; subInk: Theme.sub; label: "Momentary"; value: "−12.8 LUFS" }
                Field { anchors.verticalCenter: parent.verticalCenter; ink: Theme.fg; subInk: Theme.sub; label: "Integrated"; value: "−15.1 LUFS" }
                Field { anchors.verticalCenter: parent.verticalCenter; ink: Theme.fg; subInk: Theme.sub; label: "True peak"; value: Store.fmtDb(Store.level + 3) + " dBTP" }
                Field { anchors.verticalCenter: parent.verticalCenter; ink: Theme.fg; subInk: Theme.sub; label: "Correlation"; value: "+0.82" }
            }
        }
    }

    // ---- Simple: what the macros wrote, as filters -----------------------------------
    Component {
        id: simpleC
        Item {
            Row {
                anchors.verticalCenter: parent.verticalCenter
                spacing: 40
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 4
                    Mono { text: "Simple wrote" }
                    Cap { text: "4 filters, 1 curve" }
                }
                Repeater {
                    model: [
                        { m: 0, d: "Low shelf · 100 Hz" }, { m: 1, d: "Bell · 300 Hz" },
                        { m: 2, d: "Bell · 3 kHz" }, { m: 3, d: "High shelf · 10 kHz" }
                    ]
                    Field { anchors.verticalCenter: parent.verticalCenter; ink: Theme.fg; subInk: Theme.sub; label: Store.macros[modelData.m].name + " · " + modelData.d; value: Store.fmtDb(Store.macros[modelData.m].v) + " dB" }
                }
            }
        }
    }
}
