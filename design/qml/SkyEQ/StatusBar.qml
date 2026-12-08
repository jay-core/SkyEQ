import QtQuick

// Footer: what the engine is doing, key hints, where the sound goes.
Item {
    id: sb
    height: 41
    readonly property bool graphic: Store.layout === "g12" || Store.layout === "g31"
    Rule { width: parent.width }
    Mono {
        id: left
        x: Theme.margin
        anchors.verticalCenter: parent.verticalCenter
        color: Store.bypassed ? Theme.fg : Theme.sub
        text: Store.bypassed ? "Bypassed · output unchanged" :
              (sb.graphic ? Store.centers.length + " bands · accuracy ±" + Store.accuracy.toFixed(2) + " dB"
                          : Store.layout === "param" ? Store.nodes.length + " filters · exact curve"
                          : Store.layout === "spectrum" ? "Analyzer · 1/3 octave · peak hold"
                          : "5 macros · exact curve")
              + " · preamp " + Store.fmtDb(Store.preamp) + " dB"
    }
    Mono {
        // short hints, centred in the space between the two sides so they never collide
        x: left.x + left.implicitWidth + Math.max(24, (right.x - left.x - left.implicitWidth - implicitWidth) / 2)
        visible: right.x - left.x - left.implicitWidth > implicitWidth + 48
        anchors.verticalCenter: parent.verticalCenter
        text: Store.screen === "simulate" ? "Click a card to apply"
            : sb.graphic ? "Shift fine · drag across to draw · double-click reset"
            : Store.layout === "param" ? "Drag node · wheel Q · double-click add · Del remove"
            : Store.layout === "spectrum" ? "Hover to read"
            : "Shift fine · double-click reset"
    }
    // Always visible (UI-3): Protect's state and where the sound goes.
    Row {
        id: right
        anchors.right: parent.right
        anchors.rightMargin: Theme.margin
        anchors.verticalCenter: parent.verticalCenter
        spacing: 8
        Rectangle { anchors.verticalCenter: parent.verticalCenter; width: 6; height: 6; color: Theme.accent }
        Mono { text: "Protect OK · limiter idle"; color: Theme.fg }
        Mono { text: "·  " + Store.out.name + " · 48 kHz · F64" }
    }
}
