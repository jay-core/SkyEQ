import QtQuick

// Manifest's boxed mono button (Copy path). `on` inverts it.
Rectangle {
    id: root
    property string text
    property bool on: false
    signal clicked()
    implicitWidth: lbl.implicitWidth + 20
    implicitHeight: 32
    color: on ? Theme.fg : (ma.containsMouse ? Theme.hover : Theme.alpha(Theme.fg, 0))
    border.width: 1
    border.color: on ? Theme.fg : Theme.line
    Behavior on color { ColorAnimation { duration: Theme.fast } }
    Mono { id: lbl; anchors.centerIn: parent; text: root.text; color: root.on ? Theme.bg : Theme.fg }
    MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: root.clicked() }
}
