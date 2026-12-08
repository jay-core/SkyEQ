import QtQuick

Column {
    id: se
    spacing: 0
    readonly property real panelH: Math.max(160, Math.min(240, se.height * 0.34))
    PanelFrame {
        width: se.width
        height: se.panelH
        showColumns: false
        labelLeft: "Response · the macros on 31 bands · ±" + Store.accuracy.toFixed(2) + " dB"
        labelRight: "Range ±" + Store.range + " dB · log axis"
    }
    Item { width: 1; height: 8 }
    Repeater {
        model: 5
        MacroFader { width: se.width; height: Math.max(56, (se.height - se.panelH - 8) / 5); index: modelData }
    }
}
