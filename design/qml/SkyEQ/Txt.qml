import QtQuick

// Body text. One family, weights for hierarchy, tabular lining figures.
Text {
    property real tracking: 0                    // in em, like the CSS letter-spacing
    readonly property real px: font.pixelSize   // breaks the font -> letterSpacing binding loop
    font.family: Theme.sans
    font.pixelSize: 15
    font.letterSpacing: tracking * px
    font.features: { "tnum": 1, "lnum": 1 }
    color: Theme.fg
    textFormat: Text.PlainText
    Behavior on color { ColorAnimation { duration: Theme.fast; easing.type: Easing.OutQuad } }
}
