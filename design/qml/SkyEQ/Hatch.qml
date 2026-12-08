import QtQuick

// Diagonal hatching for free space.
Canvas {
    id: c
    property color ink: Theme.fg
    property real gap: 6
    onInkChanged: requestPaint()
    onWidthChanged: requestPaint()
    onHeightChanged: requestPaint()
    onPaint: {
        const ctx = getContext("2d")
        ctx.reset()
        ctx.strokeStyle = Qt.rgba(ink.r, ink.g, ink.b, 0.45)
        ctx.lineWidth = 1
        ctx.beginPath()
        for (let x = -height; x < width; x += gap) {
            ctx.moveTo(x, height)
            ctx.lineTo(x + height, 0)
        }
        ctx.stroke()
    }
}
