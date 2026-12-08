import QtQuick

// Manifest's Drives, as outputs: name, live peak numeral, meter, kind.
Column {
    id: list
    spacing: 20
    Item {
        width: parent.width; height: 16
        Row { spacing: 8
            Cap { text: "Outputs"; color: Theme.sub }
            Cap { text: Store.pad2(Store.outputs.length); color: Theme.sub } }
        Ul { anchors.right: parent.right; kind: "mono"; text: "Profiles ↗"; color: Theme.sub }
    }
    Repeater {
        model: Store.outputs
        Item {
            id: o
            readonly property bool on: index === Store.output
            width: list.width
            height: 58
            Item {
                width: parent.width; height: 24
                Txt { anchors.bottom: parent.bottom; anchors.bottomMargin: 2; text: modelData.name; font.weight: Font.Medium; color: o.on ? Theme.fg : Theme.sub }
                Txt {
                    anchors.right: parent.right; anchors.bottom: parent.bottom
                    text: modelData.live ? Store.fmtDb(Store.level, 0) : "—"
                    font.pixelSize: 24; font.weight: Font.Light
                    color: o.on ? Theme.fg : Theme.sub
                }
            }
            Rectangle {
                y: 32; width: parent.width; height: 2; color: Theme.bar
                Rectangle {
                    visible: modelData.live
                    height: 2
                    width: parent.width * Math.max(0, (Store.level + 48) / 48)
                    color: o.on ? Theme.accent : Theme.fg
                    Behavior on width { NumberAnimation { duration: 90 } }
                }
            }
            Mono { y: 42; text: modelData.meta }
            Mono { visible: modelData.live; anchors.right: parent.right; y: 42; text: "dBFS peak" ; color: Theme.fg; opacity: 0.6 }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Store.output = index }
        }
    }
}
