import QtQuick

// Minimal tooltip: an ink label that clips in under its control after 0.6 s.
Item {
    id: tip
    property string text
    property bool shown: false
    anchors.horizontalCenter: parent.horizontalCenter
    anchors.top: parent.bottom
    anchors.topMargin: 6
    width: box.width
    height: box.height
    z: 100
    visible: opacity > 0
    opacity: 0
    states: State { when: tip.shown && delay.done; PropertyChanges { tip.opacity: 1 } }
    transitions: Transition { NumberAnimation { property: "opacity"; duration: Theme.fast } }
    Timer { id: delay; property bool done: false; interval: 600; running: tip.shown; onTriggered: done = true; onRunningChanged: if (!running && !tip.shown) done = false }
    Rectangle {
        id: box
        width: lbl.implicitWidth + 16
        height: 24
        color: Theme.fg
        Mono { id: lbl; anchors.centerIn: parent; text: tip.text; color: Theme.bg }
    }
}
