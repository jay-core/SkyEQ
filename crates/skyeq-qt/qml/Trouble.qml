import QtQuick
import SkyEQ.App

Rectangle {
    id: root
    property string what: Store.trouble
    visible: what.length > 0
    height: visible ? words.implicitHeight + 28 : 0
    color: Theme.alpha(Theme.accent, 0.14)
    Rectangle { width: 4; height: parent.height; color: Theme.accent }
    Txt {
        id: words
        objectName: "trouble"
        x: Theme.margin
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width - x - close.width - Theme.margin - 24
        wrapMode: Text.WordWrap
        font.pixelSize: 14
        text: root.what
    }
    Ul {
        id: close
        anchors.right: parent.right
        anchors.rightMargin: Theme.margin
        anchors.verticalCenter: parent.verticalCenter
        text: "Dismiss"
        onClicked: EqPanel.dismissTrouble()
    }
    Rule { anchors.bottom: parent.bottom; width: parent.width }
}
