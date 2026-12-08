import QtQuick

// Spectrum: third-octave analyzer after SkyEQ (bars, peak hold) and before it
// (dashed), on a log or linear axis.
PanelFrame {
    id: sv
    mode: "spectrum"
    showColumns: false
    linear: !Store.axisLog
    labelLeft: "Spectrum · after SkyEQ (bars) · before (dashed) · peak hold"
    labelRight: ""
    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        onPositionChanged: (m) => sv.hoverX = m.x
        onExited: sv.hoverX = -1
    }
    Row {
        anchors.right: parent.right; anchors.rightMargin: 32
        y: 17
        spacing: 14
        Mono { text: "1/3-octave RTA · dBFS · axis"; color: "#FFFFFF"; opacity: 0.7 }
        Repeater {
            model: ["Log", "Lin"]
            Text {
                text: modelData.toUpperCase()
                font.family: Theme.mono; font.pixelSize: 10; font.letterSpacing: 0.4
                color: (Store.axisLog === (index === 0)) ? "#010101" : "#FFFFFF"
                leftPadding: 5; rightPadding: 5; topPadding: 1; bottomPadding: 1
                Rectangle { z: -1; anchors.fill: parent; color: "#FFFFFF"; visible: Store.axisLog === (index === 0) }
                MouseArea { anchors.fill: parent; anchors.margins: -4; cursorShape: Qt.PointingHandCursor; onClicked: Store.axisLog = index === 0 }
            }
        }
    }
}
