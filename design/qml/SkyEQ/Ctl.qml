import QtQuick

// Toggle chip used by toolbars (reading options, density, motion).
// Pressed state inverts the surface: ink fill, paper text.
Rectangle {
    id: root
    property string text
    property bool on: false
    property color ink: Theme.cardFg
    property color paper: Theme.card
    property color rule: Theme.cardLine
    property int size: 13
    property int weight: Font.Normal
    property bool italic: false
    property bool mono: false
    property int minW: 44
    property string tip: ""
    signal clicked()

    implicitHeight: 36
    implicitWidth: Math.max(minW, label.implicitWidth + 16)
    color: on ? ink : (ma.containsMouse ? Theme.alpha(ink, 0.10) : Theme.alpha(ink, 0))
    border.width: on ? 0 : 1
    border.color: rule
    Behavior on color { ColorAnimation { duration: Theme.fast; easing.type: Easing.OutQuad } }

    Text {
        id: label
        anchors.centerIn: parent
        text: root.text
        color: root.on ? root.paper : root.ink
        font.family: root.mono ? Theme.mono : Theme.sans
        font.pixelSize: root.mono ? 10 : root.size
        font.capitalization: root.mono ? Font.AllUppercase : Font.MixedCase
        font.letterSpacing: root.mono ? 0.4 : 0
        font.weight: root.weight
        font.italic: root.italic
        font.features: { "tnum": 1 }
        Behavior on color { ColorAnimation { duration: Theme.fast } }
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
