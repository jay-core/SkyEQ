import QtQuick

// The hamburger menu (UI-3): every feature beyond the EQ, in one place on every
// platform. Slides in from the left over a scrim; Escape or a click outside
// closes it. Opening or closing it never changes the sound — it only navigates.
Item {
    id: menu
    anchors.fill: parent
    visible: Store.menuOpen || panel.x > -panel.width - 20

    Rectangle {
        anchors.fill: parent
        color: Theme.scrim
        opacity: Store.menuOpen ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: Theme.travel; easing.type: Easing.OutQuad } }
        MouseArea { anchors.fill: parent; enabled: Store.menuOpen; onClicked: Store.menuOpen = false }
    }

    Rectangle {
        id: panel
        width: 420
        height: parent.height
        x: Store.menuOpen ? 0 : -width - 20
        color: Theme.bg
        Behavior on x { NumberAnimation { duration: Theme.travel; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.curve } }
        Behavior on color { ColorAnimation { duration: Theme.slow } }
        Rule { anchors.right: parent.right; vertical: true; height: parent.height }
        MouseArea { anchors.fill: parent }        // keep clicks inside the panel

        Item {
            id: top
            x: Theme.margin
            width: panel.width - Theme.margin * 2
            height: 57
            Wordmark { }
            Ul { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; kind: "cap"; text: "Close ×"; onClicked: Store.menuOpen = false }
            Rule { anchors.bottom: parent.bottom; width: parent.width }
        }

        Flickable {
            objectName: "menuFlick"
            y: top.height
            width: panel.width - 1
            height: panel.height - y
            clip: true
            contentHeight: col.implicitHeight + 48
            boundsBehavior: Flickable.StopAtBounds

            Column {
                id: col
                x: Theme.margin
                y: 28
                width: panel.width - Theme.margin * 2 - 1
                spacing: 36

                OutputList { width: parent.width }
                // ---- Sound chain: the stages after the EQ, in signal order ----------
                Column {
                    width: parent.width
                    spacing: 0
                    Item {
                        width: parent.width; height: 28
                        Cap { text: "Sound chain"; color: Theme.sub }
                        Mono { anchors.right: parent.right; text: "in → out" }
                    }
                    Repeater {
                        model: Store.modules
                        Item {
                            id: stage
                            width: col.width
                            height: 40
                            readonly property bool locked: modelData.key === "protect"
                            Rule { width: parent.width }
                            Rectangle {                    // on/off square; Protect is always on
                                x: 0; anchors.verticalCenter: parent.verticalCenter
                                width: 10; height: 10
                                color: modelData.on ? Theme.fg : "transparent"
                                border.width: 1
                                border.color: modelData.on ? Theme.fg : Theme.sub
                                MouseArea { anchors.fill: parent; anchors.margins: -10; enabled: !stage.locked; cursorShape: Qt.PointingHandCursor; onClicked: Store.toggleModule(modelData.key) }
                            }
                            Txt { x: 22; anchors.verticalCenter: parent.verticalCenter; text: modelData.name; color: modelData.on ? Theme.fg : Theme.sub; font.weight: Font.Medium }
                            Mono { x: 120; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 150; elide: Text.ElideRight; text: modelData.on ? Store.moduleValue(modelData.key) : "off" }
                            Mono { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; text: stage.locked ? "" : "↗"; color: Theme.fg }
                        }
                    }
                    Rule { width: parent.width }
                }

                PresetList { width: parent.width }

                DeviceHealth { width: parent.width; ink: Theme.fg; subInk: Theme.sub; lineInk: Theme.line }

                // ---- Everything else -----------------------------------------------------
                Column {
                    width: parent.width
                    spacing: 0
                    Cap { text: "More"; color: Theme.sub; height: 28 }
                    Repeater {
                        model: [
                            { label: "Theme", note: Theme.preset.name, act: "theme" },
                            { label: "Measure and correct", note: "sweep · mic · phone", act: "" },
                            { label: "Import and export", note: "APO · AutoEQ · CSV · WAV", act: "" },
                            { label: "Keyboard shortcuts", note: "B · X · F · ←→ · ↑↓", act: "" },
                            { label: "Settings", note: "startup · tray · updates", act: "" },
                            { label: "About SkyEQ", note: "prototype", act: "" }
                        ]
                        Item {
                            width: col.width
                            height: 40
                            Rule { width: parent.width }
                            Ul { anchors.verticalCenter: parent.verticalCenter; text: modelData.label
                                onClicked: if (modelData.act === "theme") { Store.menuOpen = false; Store.themeOpen = true } }
                            Mono { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; text: modelData.note + "  ↗" }
                        }
                    }
                    Rule { width: parent.width }
                }
            }
        }
    }
}
