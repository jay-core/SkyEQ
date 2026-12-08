import QtQuick

Item {
    id: eq
    readonly property bool bands: Store.layout === "g12" || Store.layout === "g31" || Store.layout === "spectrum"
    readonly property bool scaled: Store.layout !== "simple"
    readonly property real gutter: 48
    signal saveAs()

    PresetTitle {
        id: title
        x: Theme.margin; y: 16
        width: parent.width - Theme.margin * 2
        visible: !Store.focusMode
        height: Store.focusMode ? 0 : 56
        onSaveAs: eq.saveAs()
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
        sourceComponent: eq.bands ? axisC : Store.layout === "simple" ? null : freqC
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
    Component { id: spectrumC; GraphicEditor { objectName: "spectrum"; strong: true } }
    Component { id: simpleC; SimpleEditor {} }
    Component { id: axisC; BandAxis {} }
    Component { id: freqC; FreqAxis {} }
}
