import QtQuick

// The Equalizer screen (UI-3): title row, the instrument with a dB scale on
// each side (UI-1), its frequency axis, and one readout line. Every region has
// a fixed height; the instrument takes the rest. Focus mode (F) hides the
// title row and the readout line.
Item {
    id: eq
    readonly property bool graphic: Store.layout === "g12" || Store.layout === "g31"
    readonly property bool scaled: Store.layout !== "simple"           // Simple draws its own small panel
    readonly property real gutter: 48                                   // room for a dB scale

    PresetTitle {
        id: title
        x: Theme.margin; y: 16
        width: parent.width - Theme.margin * 2
        visible: !Store.focusMode
        height: Store.focusMode ? 0 : 56
    }
    Loader {
        id: editor
        objectName: "editor"
        x: Theme.margin + (eq.scaled ? eq.gutter : 0)
        y: title.y + title.height + (Store.focusMode ? 0 : 12)
        width: parent.width - 2 * x
        height: parent.height - y - below.height - readout.height - 6
        sourceComponent: Store.layout === "param" ? paramC : Store.layout === "spectrum" ? spectrumC : Store.layout === "simple" ? simpleC : graphicC
    }
    DbScale { visible: eq.scaled; frame: editor.item; x: editor.x - width; y: editor.y; height: editor.height; width: eq.gutter }
    DbScale { visible: eq.scaled; frame: editor.item; onRight: true; x: editor.x + editor.width; y: editor.y; height: editor.height; width: eq.gutter }
    Loader {
        id: below
        x: editor.x
        y: editor.y + editor.height
        width: editor.width
        height: item ? item.height : 0
        sourceComponent: eq.graphic ? axisC : Store.layout === "simple" ? null : freqC
    }
    ReadoutBar {
        id: readout
        x: Theme.margin
        width: parent.width - Theme.margin * 2
        anchors.bottom: parent.bottom
        visible: !Store.focusMode
        height: Store.focusMode ? 12 : 72
    }

    Component { id: graphicC; GraphicEditor { objectName: "graphic" } }
    Component { id: paramC; ParamEditor {} }
    Component { id: spectrumC; SpectrumView {} }
    Component { id: simpleC; SimpleEditor {} }
    Component { id: axisC; BandAxis {} }
    Component { id: freqC; FreqAxis { linear: Store.layout === "spectrum" && !Store.axisLog } }
}
