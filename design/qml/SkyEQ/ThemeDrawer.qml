import QtQuick

// Manifest's theme drawer: twelve presets, accent, a colour per frequency
// region, density and motion. Slides in from the right over a scrim.
Item {
    id: drawer
    anchors.fill: parent
    visible: Store.themeOpen || panel.x < drawer.width

    Rectangle {
        anchors.fill: parent
        color: Theme.scrim
        opacity: Store.themeOpen ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: Theme.travel; easing.type: Easing.OutQuad } }
        MouseArea { anchors.fill: parent; enabled: Store.themeOpen; onClicked: Store.themeOpen = false }
    }

    Rectangle {
        id: panel
        width: 440
        height: parent.height
        x: Store.themeOpen ? drawer.width - width : drawer.width + 20
        color: Theme.bg
        Behavior on x { NumberAnimation { duration: Theme.travel; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.curve } }
        Behavior on color { ColorAnimation { duration: Theme.slow } }
        Rule { vertical: true; height: parent.height }
        MouseArea { anchors.fill: parent }        // keep clicks inside the panel

        Flickable {
            anchors.fill: parent
            anchors.leftMargin: 1
            clip: true
            contentHeight: col.implicitHeight + 40

            Column {
                id: col
                x: Theme.margin
                width: panel.width - Theme.margin * 2 - 1
                spacing: 32

                Item {
                    width: parent.width; height: 57
                    Cap { anchors.verticalCenter: parent.verticalCenter; text: "Theme" }
                    Ul { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; kind: "cap"; text: "Close ×"; onClicked: Store.themeOpen = false }
                    Rule { anchors.bottom: parent.bottom; width: parent.width }
                }

                // ---- Presets ------------------------------------------------
                Column {
                    width: parent.width
                    spacing: 12
                    Item {
                        width: parent.width; height: 16
                        Cap { text: "Presets"; color: Theme.sub }
                        Cap { anchors.right: parent.right; text: Theme.presets.length; color: Theme.sub }
                    }
                    Grid {
                        columns: 2
                        spacing: 8
                        Repeater {
                            model: Theme.presets
                            Rectangle {
                                readonly property bool on: index === Theme.presetIndex
                                width: (col.width - 8) / 2
                                height: 58
                                color: pma.containsMouse ? Theme.hover : Theme.alpha(Theme.fg, 0)
                                border.width: 1
                                border.color: on ? Theme.fg : Theme.line
                                Row {
                                    x: 8; y: 8
                                    width: parent.width - 16
                                    height: 24
                                    Repeater {
                                        model: [modelData.bg, modelData.fg, modelData.accent].concat(modelData.cats)
                                        Rectangle { width: (parent.width) / 7; height: 24; color: modelData }
                                    }
                                }
                                Rectangle { x: 8; y: 8; width: parent.width - 16; height: 24; color: "transparent"; border.width: 1; border.color: Theme.line }
                                Txt { x: 8; y: 38; text: modelData.name; font.pixelSize: 13 }
                                Mono { anchors.right: parent.right; anchors.rightMargin: 8; y: 37; text: modelData.mode }
                                MouseArea { id: pma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Theme.applyPreset(index) }
                            }
                        }
                    }
                }

                // ---- Accent -------------------------------------------------
                Column {
                    width: parent.width
                    spacing: 12
                    Cap { text: "Accent — selection and focus only"; color: Theme.sub }
                    Flow {
                        width: parent.width
                        spacing: 6
                        Repeater {
                            model: [Theme.preset.accent].concat(Theme.palette.filter(c => c !== Theme.preset.accent))
                            Swatch {
                                swatch: modelData
                                on: Theme.accent.toString().toUpperCase() === Qt.color(modelData).toString().toUpperCase()
                                tip: index === 0 ? "Preset accent" : modelData
                                onClicked: Theme.accentOverride = index === 0 ? "" : modelData
                            }
                        }
                    }
                }

                // ---- Category colours ---------------------------------------
                Column {
                    width: parent.width
                    spacing: 16
                    Cap { text: "Region colours"; color: Theme.sub }
                    Repeater {
                        model: Theme.categories
                        Column {
                            id: catRow
                            readonly property string cat: modelData
                            readonly property string base: Theme.preset.cats[index]
                            width: col.width
                            spacing: 8
                            Row {
                                spacing: 8
                                Rectangle { anchors.verticalCenter: parent.verticalCenter; width: 10; height: 10; color: Theme.catColor(catRow.cat); border.width: 1; border.color: Theme.line }
                                Txt { text: catRow.cat; font.pixelSize: 14 }
                            }
                            Flow {
                                width: parent.width
                                spacing: 6
                                Repeater {
                                    model: [catRow.base].concat(Theme.palette.filter(c => c !== catRow.base))
                                    Swatch {
                                        size: 28
                                        swatch: modelData
                                        on: Qt.color(Theme.catColor(catRow.cat)).toString().toUpperCase() === Qt.color(modelData).toString().toUpperCase()
                                        tip: index === 0 ? "Preset colour" : modelData
                                        onClicked: Theme.setCat(catRow.cat, modelData)
                                    }
                                }
                            }
                        }
                    }
                }

                // ---- Density and motion -------------------------------------
                Column {
                    width: parent.width
                    spacing: 12
                    Cap { text: "Density and motion"; color: Theme.sub }
                    Row {
                        spacing: 6
                        Repeater {
                            model: ["Comfortable", "Compact"]
                            Ctl { text: modelData; size: 14; height: 40; on: Theme.density === modelData; ink: Theme.fg; paper: Theme.bg; rule: Theme.line; onClicked: Theme.density = modelData }
                        }
                    }
                    Row {
                        spacing: 6
                        Repeater {
                            model: ["Full motion", "Reduced"]
                            Ctl { text: modelData; size: 14; height: 40; on: Theme.reducedMotion === (index === 1); ink: Theme.fg; paper: Theme.bg; rule: Theme.line; onClicked: Theme.reducedMotion = index === 1 }
                        }
                    }
                }
                Ul { kind: "cap"; text: "Reset colours to preset"; onClicked: Theme.resetColours() }
            }
        }
    }
}
