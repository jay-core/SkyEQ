import QtQuick

// Text link whose underline wipes in from the left on hover (0.3 s ease-out),
// and stays drawn while the link is the active one.
Item {
    id: root
    property alias text: label.text
    property bool active: false
    property color color: Theme.fg
    property string kind: "body"                 // body | cap | mono
    property int size: 14
    property int weight: Font.Normal
    readonly property alias hovered: ma.containsMouse
    signal clicked()

    implicitWidth: label.implicitWidth
    implicitHeight: label.implicitHeight

    Text {
        id: label
        anchors.verticalCenter: parent.verticalCenter
        color: root.color
        textFormat: Text.PlainText
        font.family: root.kind === "mono" ? Theme.mono : Theme.sans
        font.pixelSize: root.kind === "mono" ? 10 : root.kind === "cap" ? 11 : root.size
        font.weight: root.kind === "cap" ? Font.Medium : root.weight
        font.letterSpacing: root.kind === "mono" ? 0.4 : root.kind === "cap" ? 0.77 : 0
        font.capitalization: root.kind === "body" ? Font.MixedCase : Font.AllUppercase
        font.features: { "tnum": 1 }
        Behavior on color { ColorAnimation { duration: Theme.fast } }
    }
    Rectangle {
        x: label.x
        y: label.y + label.height + 2
        height: 1
        width: label.width * ((root.active || (ma.containsMouse && root.enabled)) ? 1 : 0)
        color: label.color
        Behavior on width { NumberAnimation { duration: Theme.fast; easing.type: Easing.OutQuad } }
    }
    MouseArea {
        id: ma
        anchors.fill: parent
        anchors.margins: -8
        hoverEnabled: true
        enabled: root.enabled
        cursorShape: Qt.PointingHandCursor
        onClicked: root.clicked()
    }
}
