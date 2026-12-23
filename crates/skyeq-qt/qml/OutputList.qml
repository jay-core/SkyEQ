import QtQuick

Item {
    id: list
    property Item anchorItem: null
    property real below: 56
    visible: Store.outputsOpen

    onVisibleChanged: {
        if (!visible || !anchorItem) return
        const p = anchorItem.mapToItem(list, anchorItem.width, 0)
        panel.x = Math.max(Theme.margin, Math.min(list.width - panel.width - Theme.margin, p.x - panel.width))
    }

    MouseArea { anchors.fill: parent; onClicked: Store.outputsOpen = false }

    Rectangle {
        id: panel
        objectName: "outputList"
        y: list.below
        width: 380
        height: col.implicitHeight + 24
        color: Theme.bg
        border.width: 1
        border.color: Theme.line
        MouseArea { anchors.fill: parent }

        Column {
            id: col
            x: 16; y: 12
            width: parent.width - 32
            spacing: 4
            Cap { text: "Output"; color: Theme.sub }
            Mono {
                width: parent.width
                wrapMode: Text.WordWrap
                text: Store.system === "Windows"
                    ? "Pick the output in Windows' Sound settings: a click here opens them. Each one keeps its own sound."
                    : "SkyEQ plays to the output you pick, as Settings would. Each one keeps its own sound."
                color: Theme.sub
                bottomPadding: 6
            }
            Mono { visible: Store.outputs.length === 0; text: "No outputs found"; color: Theme.sub }
            Repeater {
                model: Store.outputs
                Rectangle {
                    readonly property bool canPick: modelData.usable && !modelData.current
                    width: col.width
                    height: 50
                    color: modelData.current ? Theme.alpha(Theme.fg, 0.08) : (ma.containsMouse && canPick ? Theme.hover : "transparent")
                    opacity: modelData.usable ? 1 : 0.45
                    Rectangle { x: 10; anchors.verticalCenter: parent.verticalCenter; width: 6; height: 6; color: modelData.current ? Theme.accent : Theme.sub; visible: modelData.current }
                    Column {
                        x: 26
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - x - tag.width - 16
                        spacing: 2
                        Txt { width: parent.width; elide: Text.ElideRight; text: modelData.label; font.pixelSize: 14; font.weight: modelData.current ? Font.Medium : Font.Normal }
                        Mono { width: parent.width; elide: Text.ElideRight; text: modelData.kind + (modelData.device.length > 0 ? " · " + modelData.device : ""); color: Theme.sub }
                    }
                    Mono {
                        id: tag
                        anchors.right: parent.right; anchors.rightMargin: 10
                        anchors.verticalCenter: parent.verticalCenter
                        text: modelData.current ? "PLAYING" : (modelData.usable ? "" : "NOT CONNECTED")
                        color: modelData.current ? Theme.fg : Theme.sub
                    }
                    MouseArea {
                        id: ma
                        anchors.fill: parent
                        hoverEnabled: true
                        enabled: parent.canPick
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Store.chooseOutput(modelData.id)
                    }
                }
            }
        }
    }
}
