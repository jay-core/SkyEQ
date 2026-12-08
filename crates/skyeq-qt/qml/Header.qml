import QtQuick
import SkyEQ.App

Item {
    id: hdr
    height: 57
    property bool simulateReady: true
    readonly property Item outputAnchor: outName
    readonly property var tabs: [
        { key: "eq", label: "Equalizer", ready: true },
        { key: "simulate", label: "Simulate", ready: hdr.simulateReady },
        { key: "measure", label: "Measure", ready: true }
    ]

    Wordmark { id: mark; x: Theme.margin; section: Store.version }
    MouseArea {
        objectName: "menuButton"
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
                anchors.verticalCenter: parent.verticalCenter
                text: modelData.label
                enabled: modelData.ready
                active: modelData.key === Store.screen
                color: active ? Theme.fg : Theme.sub
                onClicked: Store.screen = modelData.key
            }
        }
    }

    Row {
        anchors.right: parent.right
        anchors.rightMargin: Theme.margin
        height: 56
        spacing: 14
        BoxBtn {
            objectName: "systemWide"
            anchors.verticalCenter: parent.verticalCenter
            text: Store.systemWide ? "System-wide on" : "System-wide off"
            on: Store.systemWide
            onClicked: EqPanel.toggleSystemWide()
        }
        Row {
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8
            Rectangle { anchors.verticalCenter: parent.verticalCenter; width: 6; height: 6; color: Store.live ? Theme.accent : Theme.sub }
            Ul { id: outName; objectName: "outputButton"; anchors.verticalCenter: parent.verticalCenter; text: Store.out.name + " ↓"; active: Store.outputsOpen; onClicked: Store.outputsOpen = !Store.outputsOpen }
        }
        Item { width: 10; height: 1 }
        BoxBtn { anchors.verticalCenter: parent.verticalCenter; text: Store.bypassed ? "Bypassed" : "Bypass"; on: Store.bypassed; onClicked: Store.toggleBypass() }
        Row {
            anchors.verticalCenter: parent.verticalCenter
            BoxBtn { text: "A"; on: Store.ab === "A"; onClicked: if (Store.ab !== "A") Store.switchAb() }
            BoxBtn { text: "B"; on: Store.ab === "B"; onClicked: if (Store.ab !== "B") Store.switchAb() }
        }
    }
    Rule { anchors.bottom: parent.bottom; width: parent.width }
}
