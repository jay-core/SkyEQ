import QtQuick

// Simple: the response the macros produce, then five large faders that share
// the remaining height equally (so they always fit above the chain strip).
Column {
    id: se
    spacing: 0
    readonly property real panelH: Math.max(160, Math.min(240, se.height * 0.34))
    PanelFrame {
        width: se.width
        height: se.panelH
        showColumns: false
        labelLeft: "Response · from macros · exact"
        labelRight: "Range ±12 dB · log axis"
    }
    Item { width: 1; height: 8 }
    Repeater {
        model: 5
        MacroFader { width: se.width; height: Math.max(56, (se.height - se.panelH - 8) / 5); index: modelData }
    }
}
