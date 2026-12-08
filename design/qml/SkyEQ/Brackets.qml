import QtQuick

// Four HUD corner brackets.
Item {
    id: b
    property int inset: 10
    property int len: 14
    property color color: "#FFFFFF"
    anchors.fill: parent
    Repeater {
        model: 4
        Item {
            readonly property bool isRight: index % 2 === 1
            readonly property bool isBottom: index > 1
            x: isRight ? b.width - b.inset - b.len : b.inset
            y: isBottom ? b.height - b.inset - b.len : b.inset
            width: b.len
            height: b.len
            Rectangle { x: parent.isRight ? b.len - 1 : 0; width: 1; height: b.len; color: b.color }
            Rectangle { y: parent.isBottom ? b.len - 1 : 0; width: b.len; height: 1; color: b.color }
        }
    }
}
