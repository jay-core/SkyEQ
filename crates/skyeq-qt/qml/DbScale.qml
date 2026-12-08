import QtQuick

Item {
    id: sc
    property var frame: null
    property bool onRight: false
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
    function major(x) { return spec ? x % 12 === 0 : x % 6 === 0 }

    Mono {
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
