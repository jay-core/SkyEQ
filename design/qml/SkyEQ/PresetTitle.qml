import QtQuick

// Title row (UI-3): the preset (kind, name, unsaved mark, step to the previous
// or next preset), then the editor tabs and Save. 32 px title, not 52.
Item {
    id: t
    height: 56
    readonly property string kindWord: Store.cur.kind === "SIM" ? "Simulation" : Store.cur.kind === "USER" ? "Yours" : "Standard"

    Column {
        anchors.verticalCenter: parent.verticalCenter
        width: Math.max(200, tabs.x - 40)
        spacing: 2
        Row {
            spacing: 10
            Mono { text: t.kindWord }
            Row {
                visible: Store.dirty
                spacing: 6
                anchors.verticalCenter: parent.verticalCenter
                Rectangle { anchors.verticalCenter: parent.verticalCenter; width: 6; height: 6; color: Theme.accent }
                Mono { text: "Unsaved"; color: Theme.fg }
            }
        }
        Row {
            spacing: 14
            Txt {
                id: name
                text: Store.cur.name
                font.pixelSize: 32
                font.weight: Font.Bold
                tracking: -0.02
                lineHeightMode: Text.FixedHeight
                lineHeight: 36
            }
            Row {                                  // previous / next preset
                anchors.verticalCenter: name.verticalCenter
                spacing: 4
                BoxBtn { text: "‹"; onClicked: Store.applyPreset((Store.preset + Store.presets.length - 1) % Store.presets.length) }
                BoxBtn { text: "›"; onClicked: Store.applyPreset((Store.preset + 1) % Store.presets.length) }
            }
        }
    }

    Row {
        id: tabs
        anchors.right: save.left
        anchors.rightMargin: 32
        anchors.verticalCenter: parent.verticalCenter
        spacing: 24
        Repeater {
            model: Store.layouts
            Ul {
                anchors.verticalCenter: parent.verticalCenter
                text: modelData.label
                active: Store.layout === modelData.key
                color: active ? Theme.fg : Theme.sub
                onClicked: Store.setLayout(modelData.key)
            }
        }
    }
    Btn {
        id: save
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        text: "Save"
        variant: Store.dirty ? "fill" : "outline"
        onClicked: Store.dirty = false
    }
}
