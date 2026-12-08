import QtQuick

// Technical labels: monospaced capitals, 10/16, +4 %.
Text {
    font.family: Theme.mono
    font.pixelSize: 10
    font.letterSpacing: 0.4
    font.capitalization: Font.AllUppercase
    font.features: { "tnum": 1 }
    lineHeightMode: Text.FixedHeight
    lineHeight: 16
    color: Theme.sub
    textFormat: Text.PlainText
    Behavior on color { ColorAnimation { duration: Theme.fast; easing.type: Easing.OutQuad } }
}
