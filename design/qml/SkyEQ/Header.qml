import QtQuick

// Top bar (UI-3): the menu button (the wordmark's three lines), the screen
// tabs, and what must always be one click away: the output, Bypass and A/B.
Item {
    id: hdr
    height: 57
    readonly property var tabs: [
        { key: "eq", label: "Equalizer" },
        { key: "simulate", label: "Simulate" },
        { key: "measure", label: "Measure" },
        { key: "library", label: "Library" }
    ]

    Wordmark { id: mark; x: Theme.margin }
    MouseArea {                                    // the whole wordmark opens the menu
        x: mark.x - 8; width: 30 + 8; height: 56
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: Store.menuOpen = !Store.menuOpen
        Rectangle { anchors.fill: parent; anchors.margins: 10; color: Theme.hover; visible: parent.containsMouse || Store.menuOpen; z: -1 }
    }

    Row {
        x: mark.x + mark.width + 48
        height: 56
        spacing: 28
        Repeater {
            model: hdr.tabs
            Ul {
                readonly property bool ready: modelData.key === "eq" || modelData.key === "simulate"
                anchors.verticalCenter: parent.verticalCenter
                text: modelData.label
                active: modelData.key === Store.screen
                color: active ? Theme.fg : Theme.sub
                onClicked: if (ready) Store.screen = modelData.key
            }
        }
    }

    Row {
        anchors.right: parent.right
        anchors.rightMargin: Theme.margin
        height: 56
        spacing: 14
        Row {                                      // current output; opens the menu at Output
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8
            Rectangle { anchors.verticalCenter: parent.verticalCenter; width: 6; height: 6; color: Theme.accent }
            Ul { anchors.verticalCenter: parent.verticalCenter; text: Store.out.name + " ↓"; onClicked: Store.menuOpen = true }
        }
        Item { width: 10; height: 1 }
        BoxBtn { anchors.verticalCenter: parent.verticalCenter; text: Store.bypassed ? "Bypassed" : "Bypass"; on: Store.bypassed; onClicked: { Store.bypassed = !Store.bypassed; Store.recompute() } }
        Row {
            anchors.verticalCenter: parent.verticalCenter
            BoxBtn { text: "A"; on: Store.ab === "A"; onClicked: Store.ab = "A" }
            BoxBtn { text: "B"; on: Store.ab === "B"; onClicked: Store.ab = "B" }
        }
    }
    Rule { anchors.bottom: parent.bottom; width: parent.width }
}
