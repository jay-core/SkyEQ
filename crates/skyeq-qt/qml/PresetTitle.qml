import QtQuick

Item {
    id: t
    height: 56
    readonly property string kindWord: Store.cur.kind === "SIM" ? "Simulation" : Store.cur.kind === "USER" ? (Store.cur.edited ? "Yours · edited" : "Yours") : Store.preset < 0 ? "No preset" : Store.cur.edited ? "Built-in · edited" : "Built-in"
    signal saveAs()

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
                objectName: "presetName"
                text: Store.cur.name
                font.pixelSize: 32
                font.weight: Font.Bold
                tracking: -0.02
                lineHeightMode: Text.FixedHeight
                lineHeight: 36
            }
            Row {
                anchors.verticalCenter: name.verticalCenter
                spacing: 4
                BoxBtn { text: "‹"; onClicked: Store.stepPreset(-1) }
                BoxBtn { text: "›"; onClicked: Store.stepPreset(1) }
            }
        }
    }

    Row {
        id: tabs
        anchors.right: actions.left
        anchors.rightMargin: 32
        anchors.verticalCenter: parent.verticalCenter
        spacing: 24
        Repeater {
            model: Store.layouts
            Ul {
                objectName: "tab_" + modelData.key
                anchors.verticalCenter: parent.verticalCenter
                text: modelData.label
                active: Store.layout === modelData.key
                color: active ? Theme.fg : Theme.sub
                onClicked: Store.setLayout(modelData.key)
            }
        }
    }
    Row {
        id: actions
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        spacing: 8
        BoxBtn { anchors.verticalCenter: parent.verticalCenter; text: "Undo"; enabled: Store.canUndo; onClicked: Store.undo() }
        BoxBtn { anchors.verticalCenter: parent.verticalCenter; text: "Redo"; enabled: Store.canRedo; onClicked: Store.redo() }
        Btn {
            anchors.verticalCenter: parent.verticalCenter
            text: "Save"
            variant: Store.dirty ? "fill" : "outline"
            onClicked: t.saveAs()
        }
    }
}
