import QtQuick

Row {
    id: dial
    property string label
    property string readout
    property real value
    property real from
    property real to
    property real step: 1
    property real origin: 0
    property int span: 110
    signal picked(real v)
    function put(v) { dial.picked(Math.max(from, Math.min(to, Math.round(v / step) * step))) }
    spacing: 10
    Mono { anchors.verticalCenter: parent.verticalCenter; text: dial.label; color: Theme.sub }
    Ul { anchors.verticalCenter: parent.verticalCenter; text: "−"; onClicked: dial.put(dial.value - dial.step) }
    Item {
        id: track
        width: dial.span; height: 20
        anchors.verticalCenter: parent.verticalCenter
        function px(v) { return (v - dial.from) / (dial.to - dial.from) * width }
        readonly property real at: px(dial.value)
        readonly property real zero: px(dial.origin)
        Rectangle { width: parent.width; height: 2; anchors.verticalCenter: parent.verticalCenter; color: Theme.line }
        Rectangle { x: track.zero - 1; width: 2; height: 8; anchors.verticalCenter: parent.verticalCenter; color: Theme.sub }
        Rectangle {
            x: Math.min(track.at, track.zero); width: Math.abs(track.at - track.zero); height: 2
            anchors.verticalCenter: parent.verticalCenter
            color: dial.value > dial.origin ? Theme.accent : Theme.fg
        }
        Rectangle {
            x: track.at - width / 2; width: 8; height: 14
            anchors.verticalCenter: parent.verticalCenter
            color: drag.pressed || drag.containsMouse ? Theme.accent : Theme.fg
        }
        MouseArea {
            id: drag
            anchors.fill: parent
            anchors.margins: -6
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            function pick(x) { return dial.from + (x - 6) / track.width * (dial.to - dial.from) }
            onPressed: (m) => dial.put(pick(m.x))
            onPositionChanged: (m) => { if (pressed) dial.put(pick(m.x)) }
            onDoubleClicked: dial.put(dial.origin)
            onWheel: (w) => dial.put(dial.value + (w.angleDelta.y + w.angleDelta.x > 0 ? dial.step : -dial.step))
        }
    }
    Ul { anchors.verticalCenter: parent.verticalCenter; text: "+"; onClicked: dial.put(dial.value + dial.step) }
    Mono {
        anchors.verticalCenter: parent.verticalCenter
        text: dial.readout
        color: dial.value > dial.origin ? Theme.accent : Theme.fg
    }
}
