import QtQuick

Item {
    id: rb
    height: 72
    Rule { width: parent.width }
    Loader {
        anchors.fill: parent
        sourceComponent: Store.layout === "param" ? nodeC : Store.layout === "simple" ? simpleC : bandC
    }

    Component {
        id: bandC
        Item {
            id: b
            readonly property int i: Store.selected
            readonly property bool spectrum: Store.layout === "spectrum"
            readonly property var band: Store.bands[i] || ({ hz: 1000, gain: 0, solved: 0, region: "Body" })
            Row {
                anchors.verticalCenter: parent.verticalCenter
                spacing: 32
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 4
                    Mono { text: Store.pad2(b.i + 1) + " / " + Store.centers.length }
                    Row { spacing: 6
                        Rectangle { anchors.verticalCenter: parent.verticalCenter; width: 8; height: 8; color: Theme.catColor(b.band.region) }
                        Cap { text: b.band.region + (Store.group.length > 0 ? " · " + Store.group.length + " linked" : "") } }
                }
                Txt { anchors.verticalCenter: parent.verticalCenter; text: Store.fmtHz(b.band.hz); font.pixelSize: 24; font.weight: Font.Medium }
                Row {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 6
                    Txt { objectName: "bandGain"; text: Store.fmtDb(b.band.gain, Store.fine ? 2 : 1); font.pixelSize: 40; font.weight: Font.Light; tracking: -0.03; lineHeightMode: Text.FixedHeight; lineHeight: 40 }
                    Cap { anchors.bottom: parent.bottom; anchors.bottomMargin: 4; text: "dB"; font.capitalization: Font.MixedCase; color: Theme.sub }
                }
                Field { anchors.verticalCenter: parent.verticalCenter; ink: Theme.fg; subInk: Theme.sub; label: "Band gain"; value: Store.fmtDb(b.band.solved, 2) + " dB" }
                Field { visible: !b.spectrum; anchors.verticalCenter: parent.verticalCenter; ink: Theme.fg; subInk: Theme.sub; label: "Curve here"; value: Store.fmtDb(Store.achievedAt(b.band.hz), 2) + " dB" }
                Field { visible: !b.spectrum; anchors.verticalCenter: parent.verticalCenter; ink: Theme.fg; subInk: Theme.sub; label: "Curve accuracy"; value: "±" + Store.accuracy.toFixed(2) + " dB" }
                Field { visible: b.spectrum; anchors.verticalCenter: parent.verticalCenter; ink: Theme.fg; subInk: Theme.sub; label: "Short-term"; value: Store.analysis && Store.level > -119.9 ? Store.fmtDb(Store.level, 1) + " LUFS" : "—" }
                Field { visible: b.spectrum; anchors.verticalCenter: parent.verticalCenter; ink: Theme.fg; subInk: Theme.sub; label: "True peak"; value: Store.analysis && Store.truePeak > -119.9 ? Store.fmtDb(Store.truePeak, 1) + " dBTP" : "—" }
                Field { visible: b.spectrum; anchors.verticalCenter: parent.verticalCenter; ink: Theme.fg; subInk: Theme.sub; label: "Correlation"; value: Store.analysis ? (Store.correlation >= 0 ? "+" : "−") + Math.abs(Store.correlation).toFixed(2) : "—" }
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
                Item { width: 10; height: 1 }
                Ul { anchors.verticalCenter: parent.verticalCenter; text: "Flat"; onClicked: Store.flatten() }
            }
        }
    }

    Component {
        id: nodeC
        Item {
            id: nd
            readonly property bool any: Store.nodes.length > 0
            readonly property var n: any ? Store.nodes[Store.node] : ({ type: "pk", f: 1000, g: 0, q: 1 })
            readonly property bool hasGain: n.type === "pk" || n.type === "ls" || n.type === "hs"
            Row {
                anchors.verticalCenter: parent.verticalCenter
                spacing: 28
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 4
                    Mono { text: nd.any ? "Filter " + Store.pad2(Store.node + 1) + " / " + Store.pad2(Store.nodes.length) : "No filters yet" }
                    Row { spacing: 6
                        Rectangle { anchors.verticalCenter: parent.verticalCenter; width: 8; height: 8; color: Theme.catColor(Store.regionOf(nd.n.f)) }
                        Cap { text: Store.regionOf(nd.n.f) } }
                }
                Row {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 4
                    enabled: nd.any
                    Repeater {
                        model: Store.nodeTypes
                        Ctl { text: modelData.label; size: 12; height: 32; on: nd.any && nd.n.type === modelData.key; ink: Theme.fg; paper: Theme.bg; rule: Theme.line; onClicked: Store.setNode(Store.node, { type: modelData.key }) }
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
                enabled: nd.any
                Ctl { text: "Q −"; minW: 52; height: 40; ink: Theme.fg; paper: Theme.bg; rule: Theme.line; onClicked: Store.setNode(Store.node, { q: nd.n.q / 1.1 }) }
                Ctl { text: "Q +"; minW: 52; height: 40; ink: Theme.fg; paper: Theme.bg; rule: Theme.line; onClicked: Store.setNode(Store.node, { q: nd.n.q * 1.1 }) }
                Ctl { text: "−0.1"; minW: 52; height: 40; ink: Theme.fg; paper: Theme.bg; rule: Theme.line; onClicked: Store.setNode(Store.node, { g: nd.n.g - 0.1 }) }
                Ctl { text: "+0.1"; minW: 52; height: 40; ink: Theme.fg; paper: Theme.bg; rule: Theme.line; onClicked: Store.setNode(Store.node, { g: nd.n.g + 0.1 }) }
                Item { width: 10; height: 1 }
                Ul { anchors.verticalCenter: parent.verticalCenter; text: "Remove"; onClicked: Store.removeNode(Store.node) }
            }
        }
    }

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
                    Cap { text: "4 filters onto 31 bands" }
                }
                Repeater {
                    model: 4
                    Field { anchors.verticalCenter: parent.verticalCenter; ink: Theme.fg; subInk: Theme.sub; label: Store.macros[index].name + " · " + Store.macros[index].wrote; value: Store.fmtDb(Store.macros[index].v) + " dB" }
                }
            }
        }
    }
}
