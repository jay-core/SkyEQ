import QtQuick
import SkyEQ.App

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
              (sb.bands ? Store.centers.length + " bands"
                        : Store.layout === "param" ? Store.nodes.length + " filters"
                        : Store.layout === "spectrum" ? "Analyzer"
                        : "Simple")
    }
    Row {
        id: pre
        anchors.left: left.right
        anchors.leftMargin: 20
        anchors.verticalCenter: parent.verticalCenter
        spacing: 24
        Dial {
            label: "Preamp"; value: Store.dial; from: -12; to: 12; step: 0.5
            readout: Store.fmtDb(value) + " dB" + (value > 0 ? " · Lift" : "")
            onPicked: (v) => EqPanel.setPreamp(v)
        }
        Dial {
            label: "Bass"; value: Store.out.bass; from: 0; to: 10; step: 1; span: 80
            readout: value > 0 ? "+" + value : "Off"
            onPicked: (v) => EqPanel.setBass(v)
        }
    }
    Mono {
        x: pre.x + pre.implicitWidth + Math.max(24, (right.x - pre.x - pre.implicitWidth - implicitWidth) / 2)
        visible: right.x - pre.x - pre.implicitWidth > implicitWidth + 48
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
