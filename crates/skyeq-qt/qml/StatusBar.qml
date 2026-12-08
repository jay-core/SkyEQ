import QtQuick

Item {
    id: sb
    height: 41
    readonly property bool bands: Store.layout === "g12" || Store.layout === "g31"
    Rule { width: parent.width }
    Mono {
        id: left
        x: Theme.margin
        anchors.verticalCenter: parent.verticalCenter
        color: Store.bypassed ? Theme.fg : Theme.sub
        text: Store.bypassed ? "Bypassed · Protect stays on" :
              (sb.bands ? Store.centers.length + " bands · accuracy ±" + Store.accuracy.toFixed(2) + " dB"
                        : Store.layout === "param" ? Store.nodes.length + " filters · exact curve"
                        : Store.layout === "spectrum" ? "Analyzer · 31 bands under the curve"
                        : "Macros on 31 bands · accuracy ±" + Store.accuracy.toFixed(2) + " dB")
              + " · preamp " + Store.fmtDb(Store.preamp) + " dB"
    }
    Mono {
        x: left.x + left.implicitWidth + Math.max(24, (right.x - left.x - left.implicitWidth - implicitWidth) / 2)
        visible: right.x - left.x - left.implicitWidth > implicitWidth + 48
        anchors.verticalCenter: parent.verticalCenter
        text: Store.screen === "simulate" ? "Click a card to apply"
            : Store.screen === "measure" ? "Measure plays straight to the output · Stop any time"
            : sb.bands ? "Shift fine · drag across to draw · double-click reset"
            : Store.layout === "param" ? "Drag node · wheel Q · double-click add · Del remove"
            : Store.layout === "spectrum" ? "Edits as Graphic 31 · hover to read"
            : "Shift fine · double-click reset"
    }
    Row {
        id: right
        anchors.right: parent.right
        anchors.rightMargin: Theme.margin
        anchors.verticalCenter: parent.verticalCenter
        spacing: 8
        Rectangle { anchors.verticalCenter: parent.verticalCenter; width: 6; height: 6; color: Theme.accent }
        Mono { objectName: "status"; text: Store.status; color: Theme.fg; elide: Text.ElideLeft; width: Math.min(implicitWidth, sb.width * 0.6) }
    }
}
