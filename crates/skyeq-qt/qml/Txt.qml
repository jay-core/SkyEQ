import QtQuick

Text {
    property real tracking: 0
    readonly property real px: font.pixelSize
    font.family: Theme.sans
    font.pixelSize: 15
    font.letterSpacing: tracking * px
    font.features: { "tnum": 1, "lnum": 1 }
    color: Theme.fg
    textFormat: Text.PlainText
    Behavior on color { ColorAnimation { duration: Theme.fast; easing.type: Easing.OutQuad } }
}
