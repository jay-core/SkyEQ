import QtQuick

Rectangle {
    id: root
    property string text
    property string arrow: ""
    property string variant: "outline"
    property color ink: Theme.fg
    property color paper: Theme.bg
    property int size: 15
    property bool active: false
    property int padding: variant === "fill" ? 20 : 16
    signal clicked()

    implicitHeight: 44
    implicitWidth: row.implicitWidth + padding * 2
    opacity: enabled ? 1 : 0.4
    color: variant === "fill" ? ink
         : (active ? ink : (ma.containsMouse ? Theme.alpha(ink, 0.10) : Theme.alpha(ink, 0)))
    border.width: variant === "outline" ? 1 : 0
    border.color: ink
    Behavior on color { ColorAnimation { duration: Theme.fast; easing.type: Easing.OutQuad } }

    property color labelInk: ink
    readonly property color labelColor: variant === "fill" || active ? paper : labelInk

    Row {
        id: row
        anchors.centerIn: parent
        spacing: 6
        Txt {
            text: root.text
            color: root.labelColor
            font.pixelSize: root.size
            font.weight: root.variant === "fill" ? Font.Medium : Font.Normal
            font.underline: root.variant === "bare"
        }
        Nudge {
            visible: root.arrow.length > 0
            text: root.arrow
            color: root.labelColor
            font.pixelSize: root.size
            play: ma.containsMouse
        }
    }
    MouseArea {
        id: ma
        anchors.fill: parent
        hoverEnabled: true
        enabled: root.enabled
        cursorShape: Qt.PointingHandCursor
        onClicked: root.clicked()
    }
}
