import QtQuick

// Protect, always on: what keeps the speaker and the driver safe (docs/08 §4).
Column {
    id: dh
    spacing: 12
    property color ink: Theme.cardFg              // card colours by default; the menu passes page colours
    property color subInk: Theme.cardSub
    property color lineInk: Theme.cardLine
    Item {
        width: parent.width; height: 16
        Cap { text: "Device health"; color: dh.ink }
        Mono { anchors.right: parent.right; text: "Protect · always on"; color: dh.subInk }
    }
    Repeater {
        model: [
            { k: "Speaker floor", v: Store.out.floor > 0 ? Store.out.floor + " Hz · guarded" : "full range" },
            { k: "Peak limiter", v: "idle · −1 dBTP ceiling" },
            { k: "Max boost", v: "+" + Store.out.boost + " dB on this output" }
        ]
        Item {
            width: dh.width; height: 20
            Txt { text: modelData.k; font.pixelSize: 14; color: dh.ink }
            Mono { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; text: modelData.v; color: dh.subInk }
        }
    }
    Item {
        width: dh.width; height: 30
        Txt { text: "Long-term level"; font.pixelSize: 14; color: dh.ink }
        Mono { anchors.right: parent.right; y: 3; text: Math.round(Store.longTerm * 100) + " % of safe"; color: dh.subInk }
        Rectangle {
            y: 26; width: parent.width; height: 2; color: dh.lineInk
            Rectangle { width: parent.width * Store.longTerm; height: 2; color: dh.ink }
        }
    }
}
