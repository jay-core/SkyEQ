import QtQuick

// dB numbers beside the panel, one per grid line (D15). Placed outside the
// panel on both sides so a handle never covers a number. 0 dB is bold;
// ±6/±12 are brighter than the 3 dB steps between them.
Item {
    id: sc
    property var frame: null                      // the PanelFrame it labels
    property bool onRight: false                  // which side of the panel
    width: 44
    readonly property bool ready: frame !== null && frame !== undefined && frame.yOf !== undefined
    readonly property bool spec: ready && frame.mode === "spectrum"
    readonly property var values: {
        if (!ready) return []
        if (spec) return [0, -6, -12, -18, -24, -30, -36, -42, -48, -54, -60, -66, -72]
        const out = []
        for (let d = frame.range; d >= -frame.range; d -= 3) out.push(d)
        return out
    }
    function major(v) { return spec ? v % 12 === 0 : v % 6 === 0 }

    Mono {                                         // unit, above the scale
        visible: sc.ready
        x: sc.onRight ? 10 : sc.width - 10 - implicitWidth
        y: sc.ready ? sc.frame.padTop - 30 : 0
        text: sc.spec ? "dBFS" : "dB"
        font.capitalization: Font.MixedCase
        color: Theme.sub
    }
    Repeater {
        model: sc.values
        Item {
            y: sc.spec ? sc.frame.yOfFs(modelData) : sc.frame.yOf(modelData)
            width: sc.width
            Rectangle { x: sc.onRight ? 0 : sc.width - 6; width: 6; height: 1; color: Theme.fg; opacity: sc.major(modelData) ? 0.8 : 0.4 }
            Text {
                x: sc.onRight ? 10 : sc.width - 10 - implicitWidth
                y: -8
                height: 16
                verticalAlignment: Text.AlignVCenter
                visible: !sc.spec || sc.major(modelData)
                text: modelData === 0 ? "0" : (modelData > 0 ? "+" : "−") + Math.abs(modelData)
                font.family: Theme.mono
                font.pixelSize: sc.major(modelData) ? 12 : 11
                font.weight: modelData === 0 ? Font.Bold : Font.Normal
                font.features: { "tnum": 1 }
                color: Theme.fg
                opacity: modelData === 0 ? 1 : (sc.major(modelData) ? 0.9 : 0.55)
            }
        }
    }
}
