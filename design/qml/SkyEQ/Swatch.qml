import QtQuick

// Colour choice. The chosen swatch gets a 2 px ring with a 2 px gap.
Item {
    id: root
    property color swatch
    property bool on: false
    property int size: 32
    property string tip: ""
    signal clicked()
    implicitWidth: size
    implicitHeight: size
    Rectangle {
        anchors.fill: parent
        anchors.margins: -4
        color: "transparent"
        border.width: 2
        border.color: Theme.fg
        opacity: root.on ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: Theme.fast } }
    }
    Rectangle {
        anchors.fill: parent
        color: root.swatch
        border.width: 1
        border.color: Theme.line
        Behavior on color { ColorAnimation { duration: Theme.slow } }
    }
    MouseArea {
        id: ma
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: root.clicked()
    }
    ToolTipLite { text: root.tip; shown: ma.containsMouse && root.tip.length > 0 }
}
