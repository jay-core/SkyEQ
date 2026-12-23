import QtQuick
import SkyEQ.App

Item {
    id: menu
    anchors.fill: parent
    visible: Store.menuOpen || panel.x > -panel.width - 20
    signal openWav()
    signal importPreset()
    signal exportPreset()
    signal quit()
    property bool naming: false
    property bool details: false
    property string removing: ""
    readonly property string existing: naming ? EqPanel.presetNamed(nameInput.text) : ""

    function startNaming() {
        Store.menuOpen = true
        removing = ""
        flick.contentY = 0
        naming = true
        nameInput.text = Store.preset >= 0 ? Store.presets[Store.preset].name : ""
        nameInput.selectAll()
        nameInput.forceActiveFocus()
    }
    function commit() { if (EqPanel.savePreset(nameInput.text)) naming = false }

    Rectangle {
        anchors.fill: parent
        color: Theme.scrim
        opacity: Store.menuOpen ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: Theme.travel; easing.type: Easing.OutQuad } }
        MouseArea { anchors.fill: parent; enabled: Store.menuOpen; onClicked: { Store.menuOpen = false; menu.naming = false } }
    }

    Rectangle {
        id: panel
        width: 420
        height: parent.height
        x: Store.menuOpen ? 0 : -width - 20
        color: Theme.bg
        Behavior on x { NumberAnimation { duration: Theme.travel; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.curve } }
        Behavior on color { ColorAnimation { duration: Theme.slow } }
        Rule { anchors.right: parent.right; vertical: true; height: parent.height }
        MouseArea { anchors.fill: parent }

        Item {
            id: top
            x: Theme.margin
            width: panel.width - Theme.margin * 2
            height: 57
            Wordmark { section: Store.version }
            Ul { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; kind: "cap"; text: "Close ×"; onClicked: { Store.menuOpen = false; menu.naming = false } }
            Rule { anchors.bottom: parent.bottom; width: parent.width }
        }

        Flickable {
            id: flick
            objectName: "menuFlick"
            y: top.height
            width: panel.width - 1
            height: panel.height - y
            clip: true
            contentHeight: col.implicitHeight + 48
            boundsBehavior: Flickable.StopAtBounds

            Column {
                id: col
                x: Theme.margin
                y: 28
                width: panel.width - Theme.margin * 2 - 1
                spacing: 36

                Column {
                    id: presetCol
                    objectName: "presetSection"
                    width: parent.width
                    spacing: 4
                    Item {
                        width: parent.width; height: 20
                        Row { spacing: 8
                            Cap { text: "Presets"; color: Theme.sub }
                            Cap { text: "" + Store.presets.length; color: Theme.sub } }
                    }
                    Row {
                        spacing: 8
                        visible: !menu.naming
                        BoxBtn { text: "Save…"; onClicked: menu.startNaming() }
                        BoxBtn { text: "Import…"; onClicked: menu.importPreset() }
                        BoxBtn { text: "Export…"; onClicked: menu.exportPreset() }
                    }
                    Rectangle {
                        visible: menu.naming
                        width: parent.width
                        height: 36
                        color: Theme.hover
                        border.width: 1
                        border.color: Theme.fg
                        TextInput {
                            id: nameInput
                            objectName: "presetNameInput"
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            verticalAlignment: TextInput.AlignVCenter
                            maximumLength: 80
                            selectByMouse: true
                            clip: true
                            color: Theme.fg
                            font.family: Theme.mono
                            font.pixelSize: 13
                            Keys.onReturnPressed: menu.commit()
                            Keys.onEnterPressed: menu.commit()
                            Keys.onEscapePressed: menu.naming = false
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                visible: nameInput.text === ""
                                text: "Name this sound"
                                color: Theme.sub
                                font: nameInput.font
                            }
                        }
                    }
                    Mono {
                        objectName: "saveHint"
                        visible: menu.naming
                        width: parent.width
                        wrapMode: Text.WordWrap
                        topPadding: 4
                        bottomPadding: 4
                        text: nameInput.text.trim() === "" ? "Type a name · Enter saves · Esc cancels"
                            : menu.existing !== "" ? "Enter saves over \u201c" + menu.existing + "\u201d · its original is kept, Restore brings it back"
                            : "Enter saves a new preset · Esc cancels"
                        color: menu.existing !== "" ? Theme.fg : Theme.sub
                    }
                    Item { width: 1; height: 4 }
                    Repeater {
                        model: Store.presets.length
                        Rectangle {
                            id: row
                            readonly property var p: Store.presets[index] || ({ name: "", kind: "STD", edited: false })
                            readonly property bool on: index === Store.preset
                            readonly property bool asking: row.p.kind === "USER" && menu.removing === row.p.name
                            x: -8
                            width: presetCol.width + 16
                            height: 36
                            color: pma.containsMouse ? Theme.hover : Theme.alpha(Theme.fg, 0)
                            Behavior on color { ColorAnimation { duration: Theme.fast } }
                            MouseArea { id: pma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; enabled: !row.asking; onClicked: { menu.removing = ""; Store.applyPreset(index) } }
                            Rectangle { x: -6; y: 15; width: 6; height: 6; color: Theme.accent; visible: row.on }
                            Txt {
                                x: 8; anchors.verticalCenter: parent.verticalCenter
                                width: (row.asking ? sure.x : restore.visible ? restore.x : remove.visible ? remove.x : tag.x) - x - 8
                                elide: Text.ElideRight
                                text: row.asking ? "Remove “" + row.p.name + "” for good?" : row.p.name
                                font.weight: row.on ? Font.Medium : Font.Normal
                                color: row.on ? Theme.fg : Theme.sub
                            }
                            Ul {
                                id: restore
                                objectName: "restore_" + index
                                visible: row.p.edited === true && !row.asking
                                anchors.right: remove.visible ? remove.left : tag.left; anchors.rightMargin: 12
                                anchors.verticalCenter: parent.verticalCenter
                                kind: "cap"
                                text: "Restore"
                                onClicked: EqPanel.restorePreset(row.p.name)
                            }
                            Ul {
                                id: remove
                                objectName: "remove_" + index
                                visible: row.p.kind === "USER" && !row.asking
                                anchors.right: tag.left; anchors.rightMargin: 12
                                anchors.verticalCenter: parent.verticalCenter
                                kind: "cap"
                                text: "Remove"
                                onClicked: menu.removing = row.p.name
                            }
                            Row {
                                id: sure
                                visible: row.asking
                                anchors.right: parent.right; anchors.rightMargin: 8
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 14
                                Ul { objectName: "remove_yes"; kind: "cap"; text: "Remove"; onClicked: { menu.removing = ""; EqPanel.removePreset(row.p.name) } }
                                Ul { objectName: "remove_no"; kind: "cap"; text: "Keep"; onClicked: menu.removing = "" }
                            }
                            Tag { id: tag; visible: !row.asking; anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter; text: (row.p.kind === "USER" ? "Yours" : "Built-in") + (row.p.edited === true ? " · edited" : ""); ink: row.on ? Theme.fg : Theme.sub }
                        }
                    }
                }

                Column {
                    width: parent.width
                    spacing: 12
                    Cap { text: "Output"; color: Theme.sub }
                    Item {
                        width: parent.width; height: 24
                        Txt { anchors.bottom: parent.bottom; text: Store.out.name; font.weight: Font.Medium }
                        Mono { anchors.right: parent.right; anchors.bottom: parent.bottom; text: Store.live ? "SkyEQ running" : "stopped" }
                    }
                    Mono { width: parent.width; wrapMode: Text.WordWrap; text: Store.meter.length > 0 ? Store.meter : "No sound playing through SkyEQ" }
                    Row {
                        spacing: 8
                        BoxBtn { text: Store.systemWide ? "System-wide on" : "System-wide off"; on: Store.systemWide; onClicked: EqPanel.toggleSystemWide() }
                    }
                    Mono { width: parent.width; wrapMode: Text.WordWrap; text: "On: every app plays through SkyEQ. Each output keeps its own sound." }
                    Mono { width: parent.width; wrapMode: Text.WordWrap; text: "Preamp and Bass in the bottom bar are kept for this output. Bass stacks on the EQ and never moves its bands." }
                }

                Column {
                    width: parent.width
                    spacing: 12
                    Cap { text: "Listen"; color: Theme.sub }
                    Item {
                        width: parent.width; height: 24
                        Txt { anchors.bottom: parent.bottom; text: Store.source; font.weight: Font.Medium }
                        Mono { anchors.right: parent.right; anchors.bottom: parent.bottom; text: Store.playing ? "playing" : "stopped" }
                    }
                    Row {
                        spacing: 8
                        BoxBtn { text: Store.playing ? "Stop" : "Play"; on: Store.playing; onClicked: Store.playing ? EqPanel.stop() : EqPanel.play() }
                        BoxBtn { text: "Open WAV…"; onClicked: menu.openWav() }
                        BoxBtn { text: "Pink noise"; onClicked: EqPanel.useNoise() }
                    }
                }

                Column {
                    width: parent.width
                    spacing: 0
                    Cap { text: "Settings"; color: Theme.sub; height: 28 }
                    Repeater {
                        model: [
                            { key: "showIcon", label: "Show icon in the tray", on: EqPanel.showIcon },
                            { key: "keepRunning", label: "Closing the window keeps SkyEQ running", on: EqPanel.keepRunning },
                            { key: "startAtLogin", label: "Start at login, in the tray", on: EqPanel.startAtLogin }
                        ]
                        Item {
                            width: col.width
                            height: 44
                            Rule { width: parent.width }
                            Txt { anchors.verticalCenter: parent.verticalCenter; text: modelData.label; font.pixelSize: 14 }
                            BoxBtn { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; width: 64; text: modelData.on ? "On" : "Off"; on: modelData.on; onClicked: EqPanel.setSetting(modelData.key, !modelData.on) }
                        }
                    }
                    Rule { width: parent.width }
                }

                Column {
                    width: parent.width
                    spacing: 24
                    Item {
                        objectName: "detailsFold"
                        width: parent.width; height: 28
                        Rule { width: parent.width }
                        Cap { anchors.bottom: parent.bottom; text: "Details"; color: Theme.sub }
                        Ul { anchors.right: parent.right; anchors.bottom: parent.bottom; kind: "cap"; text: menu.details ? "Hide" : "Show"; onClicked: menu.details = !menu.details }
                        MouseArea { anchors.fill: parent; z: -1; cursorShape: Qt.PointingHandCursor; onClicked: menu.details = !menu.details }
                    }
                    Mono { visible: !menu.details; width: parent.width; wrapMode: Text.WordWrap; text: "Sound chain, device health and every change you made" }
                    Column {
                        visible: menu.details
                        width: parent.width
                        spacing: 36
                    Column {
                        width: parent.width
                        spacing: 0
                        Item {
                            width: parent.width; height: 28
                            Cap { text: "Sound chain"; color: Theme.sub }
                            Mono { anchors.right: parent.right; text: "in → out" }
                        }
                        Repeater {
                            model: Store.modules
                            Item {
                                width: col.width
                                height: 40
                                Rule { width: parent.width }
                                Rectangle {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 10; height: 10
                                    color: modelData.on ? Theme.fg : "transparent"
                                    border.width: 1
                                    border.color: modelData.on ? Theme.fg : Theme.sub
                                }
                                Txt { x: 22; anchors.verticalCenter: parent.verticalCenter; text: modelData.name; color: modelData.on ? Theme.fg : Theme.sub; font.weight: Font.Medium }
                                Mono { x: 120; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 120; elide: Text.ElideRight; text: Store.moduleValue(modelData.key) }
                            }
                        }
                        Rule { width: parent.width }
                    }

                    Column {
                        width: parent.width
                        spacing: 12
                        Item {
                            width: parent.width; height: 16
                            Cap { text: "Device health" }
                            Mono { anchors.right: parent.right; text: "Protect · always on" }
                        }
                        Repeater {
                            model: [
                                { k: "Peak limiter", v: "−1 dBTP ceiling, true peak" },
                                { k: "Most boost", v: "+12 dB" + (Store.out.spared > 0 ? " · +" + Store.out.sparedBoost + " below " + Store.out.spared + " Hz" : "") },
                                { k: "Speaker floor", v: Store.out.floor > 0 ? Store.out.floor + " Hz · guarded" : "full range" }
                            ]
                            Item {
                                width: col.width; height: 20
                                Txt { text: modelData.k; font.pixelSize: 14 }
                                Mono { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; text: modelData.v }
                            }
                        }
                    }

                    Column {
                        width: parent.width
                        spacing: 0
                        Item {
                            width: parent.width; height: 28
                            Cap { text: "Activity"; color: Theme.sub }
                            Mono { anchors.right: parent.right; text: "click a line to return to it" }
                        }
                        Mono { visible: Store.log.length === 0; text: "Nothing changed yet"; height: 28 }
                        Repeater {
                            model: Math.min(Store.log.length, 60)
                            Rectangle {
                                id: line
                                objectName: "logLine"
                                readonly property var l: Store.log[index]
                                x: -8
                                width: col.width + 16
                                height: 32
                                color: lma.containsMouse ? Theme.hover : Theme.alpha(Theme.fg, 0)
                                Rectangle { x: -6; y: 13; width: 6; height: 6; color: Theme.accent; visible: line.l.current }
                                Mono { x: 8; anchors.verticalCenter: parent.verticalCenter; text: Store.timeOf(line.l.ms) }
                                Txt {
                                    x: 82; anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - 90
                                    elide: Text.ElideRight
                                    text: line.l.text
                                    font.pixelSize: 14
                                    font.strikeout: line.l.undone
                                    color: line.l.current ? Theme.fg : Theme.sub
                                }
                                MouseArea { id: lma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Store.restore(line.l.id) }
                            }
                        }
                    }

                    }
                }

                Column {
                    width: parent.width
                    spacing: 0
                    Cap { text: "More"; color: Theme.sub; height: 28 }
                    Repeater {
                        model: [
                            { label: "Theme", note: Theme.preset.name, act: "theme" },
                            { label: "Keyboard shortcuts", note: "B · X · F · ←→ · ↑↓ · Ctrl+Z", act: "keys" },
                            { label: "About SkyEQ", note: "version " + Store.version + " · " + Store.system, act: "" },
                            { label: "Quit SkyEQ", note: "sound plays on, unprocessed", act: "quit" }
                        ].concat(Store.system === "Windows" ? [{ label: "Remove from Windows", note: "takes SkyEQ's audio effect off every output", act: "remove" }] : [])
                        Item {
                            width: col.width
                            height: 40
                            Rule { width: parent.width }
                            Ul { anchors.verticalCenter: parent.verticalCenter; text: modelData.label
                                onClicked: {
                                    if (modelData.act === "theme") { Store.menuOpen = false; Store.themeOpen = true }
                                    else if (modelData.act === "keys") { Store.menuOpen = false; Store.keysOpen = true }
                                    else if (modelData.act === "quit") menu.quit()
                                    else if (modelData.act === "remove") { Store.menuOpen = false; EqPanel.removeEffect() }
                                } }
                            Mono { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; text: modelData.note }
                        }
                    }
                    Rule { width: parent.width }
                }
            }
        }
    }
}
