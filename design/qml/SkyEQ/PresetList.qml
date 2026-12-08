import QtQuick

// Manifest's Nearby, as presets: name, kind tag, one line about it.
Column {
    id: list
    spacing: 4
    Item {
        width: parent.width; height: 20
        Row { spacing: 8
            Cap { text: "Presets"; color: Theme.sub }
            Cap { text: "" + Store.presets.length; color: Theme.sub } }
        Ul { anchors.right: parent.right; kind: "mono"; text: "Library ↗"; color: Theme.sub }
    }
    Repeater {
        model: Store.railPresets
        Rectangle {
            id: row
            readonly property var p: Store.presets[modelData]
            readonly property bool on: modelData === Store.preset
            x: -8
            width: list.width + 16
            height: 52
            color: ma.containsMouse ? Theme.hover : Theme.alpha(Theme.fg, 0)
            Behavior on color { ColorAnimation { duration: Theme.fast } }
            // active mark sits in the rail's gutter, so the name keeps its full width
            Rectangle { x: -6; y: 15; width: 6; height: 6; color: Theme.accent; visible: row.on }
            Txt {
                x: 8; y: 8
                width: tag.x - x - 8
                elide: Text.ElideRight
                text: row.p.name
                font.weight: row.on ? Font.Medium : Font.Normal
                color: row.on ? Theme.fg : Theme.sub
            }
            Tag { id: tag; anchors.right: parent.right; anchors.rightMargin: 8; y: 9; text: row.p.kind; ink: row.on ? Theme.fg : Theme.sub }
            Mono { x: 8; y: 29; width: parent.width - 16; elide: Text.ElideRight; text: row.p.kind === "SIM" ? row.p.tags.join(" · ") : row.p.desc }
            MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Store.applyPreset(modelData) }
        }
    }
    Mono {
        topPadding: 16
        width: parent.width
        wrapMode: Text.WordWrap
        text: "Drag a preset onto an output to pin it"
    }
}
