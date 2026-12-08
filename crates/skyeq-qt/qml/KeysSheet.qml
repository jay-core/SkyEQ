import QtQuick

Item {
    id: sheet
    anchors.fill: parent
    visible: Store.keysOpen
    readonly property var keys: [
        ["← →", "previous / next band or filter"],
        ["↑ ↓", "±0.1 dB · Shift ±1 dB · Alt ±0.01 dB"],
        ["0", "reset the selected band"],
        ["Ctrl+0", "flatten (undoable)"],
        ["Ctrl+Z · Ctrl+Shift+Z", "undo · redo"],
        ["Ctrl+1 … Ctrl+5", "Simple · Graphic 12 · Graphic 31 · Parametric · Spectrum"],
        ["Ctrl+K", "open the menu"],
        ["Ctrl+S", "save the sound as a preset"],
        ["B", "bypass (Protect stays on)"],
        ["X", "switch A / B"],
        ["F", "focus mode"],
        ["Delete", "remove the selected filter (Parametric)"],
        ["Esc", "close the top sheet, then leave focus mode"]
    ]
    Rectangle {
        anchors.fill: parent
        color: Theme.scrim
        MouseArea { anchors.fill: parent; onClicked: Store.keysOpen = false }
    }
    Rectangle {
        anchors.centerIn: parent
        width: 620
        height: col.implicitHeight + 64
        color: Theme.bg
        border.width: 1
        border.color: Theme.line
        MouseArea { anchors.fill: parent }
        Column {
            id: col
            x: 32; y: 32
            width: parent.width - 64
            spacing: 0
            Item {
                width: parent.width; height: 40
                Cap { text: "Keyboard"; anchors.verticalCenter: parent.verticalCenter }
                Ul { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; kind: "cap"; text: "Close ×"; onClicked: Store.keysOpen = false }
            }
            Repeater {
                model: sheet.keys
                Item {
                    width: col.width; height: 34
                    Rule { width: parent.width }
                    Mono { anchors.verticalCenter: parent.verticalCenter; text: modelData[0]; color: Theme.fg }
                    Txt { x: 200; anchors.verticalCenter: parent.verticalCenter; text: modelData[1]; font.pixelSize: 14 }
                }
            }
        }
    }
}
