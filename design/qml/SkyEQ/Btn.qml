import QtQuick

// Command button. Filled = primary (one per surface), outlined = secondary,
// bare = tertiary text button. 44 px tall so it is an easy target.
Rectangle {
    id: root
    property string text
    property string arrow: ""                    // "↗", "→" or ""
    property string variant: "outline"           // fill | outline | bare
    property color ink: Theme.fg                  // fill or border colour
    property color paper: Theme.bg                // text colour on the fill
    property int size: 15
    property bool active: false
    property int padding: variant === "fill" ? 20 : 16
    signal clicked()

    implicitHeight: 44
    implicitWidth: row.implicitWidth + padding * 2
    color: variant === "fill" ? ink
         : (active ? ink : (ma.containsMouse ? Theme.alpha(ink, 0.10) : Theme.alpha(ink, 0)))
    border.width: variant === "outline" ? 1 : 0
    border.color: ink
    Behavior on color { ColorAnimation { duration: Theme.fast; easing.type: Easing.OutQuad } }

    property color labelInk: ink                  // text colour when not filled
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
        cursorShape: Qt.PointingHandCursor
        onClicked: root.clicked()
    }
}
