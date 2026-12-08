import QtQuick
import QtQuick.Window
import SkyEQ.App

Window {
    id: panel
    signal openWindow()
    signal quit()
    width: 320
    height: 268
    color: Theme.bg
    title: "SkyEQ"
    flags: Qt.Tool | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint

    function showAt(area) {
        const s = panel.screen
        if (area && area.width > 0) {
            const below = area.y < s.height / 2
            x = Math.max(8, Math.min(area.x + area.width / 2 - width / 2, s.width - width - 8))
            y = below ? area.y + area.height + 6 : area.y - height - 6
        } else {
            x = s.virtualX + s.width - width - 12
            y = s.virtualY + 40
        }
        show()
        raise()
        requestActivate()
    }

    onActiveChanged: if (!active) panel.hide()

    Shortcut { sequence: "Escape"; onActivated: panel.hide() }

    Rectangle {
        anchors.fill: parent
        color: "transparent"
        border.width: 1
        border.color: Theme.line
    }

    Column {
        x: 18
        y: 14
        width: parent.width - 36
        spacing: 10

        Item {
            width: parent.width
            height: 28
            Wordmark { anchors.verticalCenter: parent.verticalCenter; height: 28 }
            Mono { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; text: EqPanel.trayState === "fault" ? "Fault" : (EqPanel.bypass ? "Bypassed" : "On") }
        }
        Rule { width: parent.width }

        Item {
            width: parent.width
            height: 32
            Cap { anchors.verticalCenter: parent.verticalCenter; text: "SkyEQ"; color: Theme.sub }
            BoxBtn { anchors.right: parent.right; width: 96; text: EqPanel.bypass ? "Off" : "On"; on: !EqPanel.bypass; onClicked: EqPanel.toggleBypass() }
        }
        Item {
            width: parent.width
            height: 32
            Cap { anchors.verticalCenter: parent.verticalCenter; text: "Preset"; color: Theme.sub }
            Row {
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: 10
                Ul { text: "‹"; size: 16; onClicked: EqPanel.stepPreset(-1) }
                Txt { width: 150; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; text: EqPanel.presetName; font.weight: Font.Medium }
                Ul { text: "›"; size: 16; onClicked: EqPanel.stepPreset(1) }
            }
        }
        Item {
            width: parent.width
            height: 20
            Cap { anchors.verticalCenter: parent.verticalCenter; text: "Output"; color: Theme.sub }
            Mono { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; width: 190; horizontalAlignment: Text.AlignRight; elide: Text.ElideRight; text: EqPanel.output.length > 0 ? EqPanel.output : "Not running" }
        }
        Item {
            width: parent.width
            height: 20
            Cap { anchors.verticalCenter: parent.verticalCenter; text: "Protect"; color: Theme.sub }
            Mono { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; text: EqPanel.protectLine.replace(/^Protect:? /, "") }
        }
        Rule { width: parent.width }
        Row {
            spacing: 8
            BoxBtn { text: "Open SkyEQ"; onClicked: { panel.hide(); panel.openWindow() } }
            BoxBtn { text: "Quit"; onClicked: panel.quit() }
        }
    }
}
