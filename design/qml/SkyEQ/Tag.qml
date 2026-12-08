import QtQuick

// Boxed mono tag (Manifest's P2P / LAN tags).
Rectangle {
    property string text
    property color ink: Theme.sub
    implicitWidth: t.implicitWidth + 8
    implicitHeight: 16
    color: "transparent"
    border.width: 1
    border.color: Theme.alpha(ink, 0.6)
    Mono { id: t; anchors.centerIn: parent; text: parent.text; font.pixelSize: 9; color: parent.ink }
}
