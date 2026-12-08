import QtQuick

// Manifest's wordmark: three ruled lines and the name, letterspaced +12 %.
Row {
    id: mark
    property string section: ""
    property color color: Theme.fg
    spacing: 10
    height: 56
    Item {
        width: 20; height: 20
        anchors.verticalCenter: parent.verticalCenter
        Rectangle { x: 2; y: 3.75; width: 16; height: 1.5; color: mark.color }
        Rectangle { x: 2; y: 9.25; width: 16; height: 1.5; color: mark.color }
        Rectangle { x: 2; y: 14.75; width: 9; height: 1.5; color: mark.color }
    }
    Txt {
        anchors.verticalCenter: parent.verticalCenter
        text: "SKYEQ"
        font.pixelSize: 14
        font.weight: Font.Bold
        tracking: 0.12
        color: mark.color
    }
    Mono {
        visible: mark.section.length > 0
        anchors.verticalCenter: parent.verticalCenter
        leftPadding: 6
        text: mark.section
    }
}
