import QtQuick

// Decade frequency labels under a free (non-band) panel, log or linear.
Item {
    id: fa
    property bool linear: false
    height: 32
    readonly property real c0: Store.centers31[0]
    readonly property real r: Math.pow(10, 0.1)
    readonly property real pitch: width / 31
    readonly property real fLo: c0 / Math.sqrt(r)
    readonly property real fHi: Store.centers31[30] * Math.sqrt(r)
    function xOfF(f) { return linear ? (f - fLo) / (fHi - fLo) * width : pitch * (Math.log(f / c0) / Math.log(r) + 0.5) }
    Rectangle { width: parent.width; height: 1; color: Theme.line }
    // D15: every 1-2-5 step labelled (log), every 1 kHz ticked (linear)
    Repeater {
        model: fa.linear ? [1000, 2000, 3000, 4000, 5000, 6000, 7000, 8000, 9000, 10000, 11000, 12000, 13000, 14000, 15000, 16000, 17000, 18000, 19000, 20000]
                         : [20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000]
        Item {
            readonly property bool major: fa.linear ? modelData % 5000 === 0 : [100, 1000, 10000].indexOf(modelData) >= 0
            x: fa.xOfF(modelData)
            Rectangle { width: 1; height: 6; color: Theme.fg; opacity: 0.6 }
            Text {
                visible: !fa.linear || modelData % 2000 === 0 || modelData === 1000
                x: -implicitWidth / 2; y: 10
                text: modelData >= 1000 ? (modelData / 1000) + "K" : "" + modelData
                font.family: Theme.mono
                font.pixelSize: 11
                font.weight: parent.major ? Font.Bold : Font.Normal
                color: Theme.fg
                opacity: parent.major ? 1 : 0.82
            }
        }
    }
}
