import QtQuick
import QtQuick.Window
import QtQuick.Dialogs
import Qt.labs.platform as Labs
import SkyEQ.App

Window {
    id: win
    readonly property int frame: 32
    readonly property int roomWide: shooting ? Number(arg("wide") || 1440) : Screen.desktopAvailableWidth
    readonly property int roomHigh: shooting ? Number(arg("high") || 900) : Screen.desktopAvailableHeight - frame
    width: Math.min(1440, roomWide)
    height: Math.min(900, roomHigh)
    minimumWidth: Math.min(1180, roomWide)
    minimumHeight: Math.min(720, roomHigh)
    visible: false
    color: Theme.bg
    title: "SkyEQ — " + Store.cur.name + (Store.dirty ? " •" : "")

    readonly property var args: Qt.application.arguments
    function arg(name) {
        const i = args.indexOf("--" + name)
        return i >= 0 && i + 1 < args.length ? args[i + 1] : ""
    }

    readonly property bool shooting: shotFile !== "" || shotDir !== ""
    readonly property bool trayShown: tray.visible && tray.available
    property bool quitting: false

    function openWindow() {
        win.show()
        win.raise()
        win.requestActivate()
    }
    function quitSkyEQ() {
        quitting = true
        trayPanel.hide()
        EqPanel.shutdown()
        Qt.quit()
    }

    Component.onCompleted: {
        const inTray = args.indexOf("--tray") >= 0
        if (!inTray || shooting) win.show()
        else if (!trayShown) win.showMinimized()
    }

    onClosing: (close) => {
        if (quitting || shooting) { EqPanel.shutdown(); return }
        const how = EqPanel.closeOutcome(tray.available)
        if (how === "tray") {
            close.accepted = false
            win.hide()
            EqPanel.closedToTray()
        } else if (how === "minimise") {
            close.accepted = false
            win.showMinimized()
        } else {
            EqPanel.shutdown()
        }
    }

    Labs.SystemTrayIcon {
        id: tray
        visible: EqPanel.showIcon && !win.shooting
        icon.source: Qt.platform.os === "windows"
            ? "qrc:/qt/qml/SkyEQ/App/icons/win/tray-" + EqPanel.trayState + ".ico"
            : Qt.platform.os === "osx" || Qt.platform.os === "macos"
            ? "qrc:/qt/qml/SkyEQ/App/icons/mac/tray-" + EqPanel.trayState + ".svg"
            : "qrc:/qt/qml/SkyEQ/App/icons/tray-" + EqPanel.trayState + ".svg"
        icon.mask: true
        tooltip: EqPanel.tooltip
        menu: Labs.Menu {
            Labs.MenuItem { text: EqPanel.bypass ? "Turn SkyEQ on" : "Bypass SkyEQ"; onTriggered: EqPanel.toggleBypass() }
            Labs.MenuItem { text: "Previous preset"; onTriggered: EqPanel.stepPreset(-1) }
            Labs.MenuItem { text: "Next preset"; onTriggered: EqPanel.stepPreset(1) }
            Labs.MenuItem { text: EqPanel.protectLine; enabled: false }
            Labs.MenuSeparator {}
            Labs.MenuItem { text: "Open SkyEQ"; onTriggered: win.openWindow() }
            Labs.MenuItem { text: "Quit"; onTriggered: win.quitSkyEQ() }
        }
        onActivated: (reason) => {
            if (reason === Labs.SystemTrayIcon.Context) return
            if (trayPanel.visible) trayPanel.hide()
            else trayPanel.showAt(tray.geometry)
        }
        onMessageClicked: win.openWindow()
    }
    TrayPanel {
        id: trayPanel
        onOpenWindow: win.openWindow()
        onQuit: win.quitSkyEQ()
    }
    Connections {
        target: EqPanel
        function onCalled() { win.openWindow() }
        function onAlert(title, body) {
            if (win.trayShown && tray.supportsMessages) tray.showMessage(title, body)
        }
    }

    FileDialog {
        id: wavDialog
        title: "Play a WAV file through SkyEQ"
        nameFilters: ["WAV files (*.wav *.wave *.WAV)"]
        onAccepted: EqPanel.openFile(selectedFile)
    }
    FileDialog {
        id: importDialog
        title: "Import a preset"
        nameFilters: ["Presets: SkyEQ, Equalizer APO, AutoEQ, CSV (*.toml *.txt *.csv)", "All files (*)"]
        onAccepted: EqPanel.importPreset(selectedFile)
    }
    FileDialog {
        id: exportDialog
        title: "Export the sound as a preset"
        fileMode: FileDialog.SaveFile
        nameFilters: ["Equalizer APO (*.txt)", "SkyEQ preset (*.skyeq.toml)", "CSV, graphic curves only (*.csv)"]
        defaultSuffix: ["txt", "skyeq.toml", "csv"][Math.max(0, selectedNameFilter.index)]
        onAccepted: EqPanel.exportPreset(selectedFile)
    }
    DropArea {
        anchors.fill: parent
        onDropped: (d) => { if (d.hasUrls) EqPanel.openFile(d.urls[0]) }
    }
    Timer {
        interval: win.visible || trayPanel.visible ? 50 : 250
        repeat: true
        running: true
        onTriggered: EqPanel.poll(win.visible)
    }

    Rectangle {
        id: app
        anchors.fill: parent
        color: Theme.bg
        Behavior on color { ColorAnimation { duration: Theme.slow; easing.type: Easing.OutQuad } }

        Header { id: header; width: parent.width; z: 2 }
        Trouble { id: trouble; what: win.shooting ? "" : Store.trouble; y: header.height; width: parent.width }
        Item {
            id: body
            y: header.height + trouble.height
            width: parent.width
            height: parent.height - y - status.height
            EqScreen {
                anchors.fill: parent
                visible: Store.screen === "eq"
                onSaveAs: menu.startNaming()
            }
            SimulateScreen {
                anchors.fill: parent
                visible: Store.screen === "simulate"
            }
            MeasureScreen {
                anchors.fill: parent
                visible: Store.screen === "measure"
            }
        }
        StatusBar { id: status; anchors.bottom: parent.bottom; width: parent.width }
    }

    OutputList {
        anchors.fill: parent
        z: 28
        anchorItem: header.outputAnchor
        below: header.height - 1
    }
    MenuDrawer {
        id: menu
        z: 29
        onOpenWav: wavDialog.open()
        onImportPreset: importDialog.open()
        onExportPreset: exportDialog.open()
        onQuit: win.quitSkyEQ()
    }
    ThemeDrawer { z: 30 }
    KeysSheet { z: 31 }

    readonly property bool editing: Store.screen === "eq" && !Store.themeOpen && !Store.menuOpen && !Store.keysOpen
    readonly property bool bandKeys: editing && Store.layout !== "param" && Store.layout !== "simple"
    Shortcut { sequence: "Left"; enabled: win.editing && Store.layout !== "simple"; onActivated: Store.select(Store.selected - 1) }
    Shortcut { sequence: "Right"; enabled: win.editing && Store.layout !== "simple"; onActivated: Store.select(Store.selected + 1) }
    Shortcut { sequence: "Up"; enabled: win.bandKeys; onActivated: Store.nudge(Store.selected, 0.1) }
    Shortcut { sequence: "Down"; enabled: win.bandKeys; onActivated: Store.nudge(Store.selected, -0.1) }
    Shortcut { sequence: "Shift+Up"; enabled: win.bandKeys; onActivated: Store.nudge(Store.selected, 1) }
    Shortcut { sequence: "Shift+Down"; enabled: win.bandKeys; onActivated: Store.nudge(Store.selected, -1) }
    Shortcut { sequence: "Alt+Up"; enabled: win.bandKeys; onActivated: Store.nudge(Store.selected, 0.01) }
    Shortcut { sequence: "Alt+Down"; enabled: win.bandKeys; onActivated: Store.nudge(Store.selected, -0.01) }
    Shortcut { sequence: "0"; enabled: win.bandKeys; onActivated: Store.setMany([Store.selected], 0) }
    Shortcut { sequence: "Ctrl+0"; enabled: win.editing; onActivated: Store.flatten() }
    Shortcut { sequences: [StandardKey.Undo]; onActivated: Store.undo() }
    Shortcut { sequences: [StandardKey.Redo, "Ctrl+Y"]; onActivated: Store.redo() }
    Shortcut { sequence: "Ctrl+1"; onActivated: Store.setLayout("simple") }
    Shortcut { sequence: "Ctrl+2"; onActivated: Store.setLayout("g12") }
    Shortcut { sequence: "Ctrl+3"; onActivated: Store.setLayout("g31") }
    Shortcut { sequence: "Ctrl+4"; onActivated: Store.setLayout("param") }
    Shortcut { sequence: "Ctrl+5"; onActivated: Store.setLayout("spectrum") }
    Shortcut { sequence: "Ctrl+K"; onActivated: Store.menuOpen = true }
    Shortcut { sequences: Qt.platform.os === "osx" ? [StandardKey.Quit, "Meta+Q"] : [StandardKey.Quit]; onActivated: win.quitSkyEQ() }
    Shortcut { sequences: [StandardKey.Save]; onActivated: menu.startNaming() }
    Shortcut { sequence: "B"; enabled: win.editing; onActivated: Store.toggleBypass() }
    Shortcut { sequence: "X"; enabled: win.editing; onActivated: Store.switchAb() }
    Shortcut { sequence: "F"; enabled: win.editing; onActivated: Store.focusMode = !Store.focusMode }
    Shortcut { sequence: "Delete"; enabled: win.editing && Store.layout === "param" && Store.nodes.length > 0; onActivated: Store.removeNode(Store.node) }
    Shortcut {
        sequence: "Escape"
        onActivated: {
            if (Store.outputsOpen) Store.outputsOpen = false
            else if (Store.keysOpen) Store.keysOpen = false
            else if (Store.themeOpen) Store.themeOpen = false
            else if (menu.removing !== "") menu.removing = ""
            else if (Store.menuOpen) { Store.menuOpen = false; menu.naming = false }
            else if (Store.focusMode) Store.focusMode = false
        }
    }

    readonly property string shotDir: arg("shots")
    readonly property string shotFile: arg("shot")
    property int planAt: -1
    readonly property var plan: [
        { name: "01-default-31", run: () => { EqPanel.applyBuiltin(6); EqPanel.setGain(17, -3); EqPanel.select(17) } },
        { name: "02-12-bands", run: () => Store.setLayout("g12") },
        { name: "03-simple", run: () => { Store.setLayout("simple"); Store.setMacro(0, 4); Store.setMacro(2, 2) } },
        { name: "04-parametric", run: () => { Store.flatten(); Store.setLayout("param"); Store.addNode("ls", 90, 4, 0.7); Store.addNode("pk", 2500, -3, 1.4); Store.addNode("hs", 8000, 3, 0.7) } },
        { name: "05-spectrum", run: () => { EqPanel.applyBuiltin(6); Store.setLayout("spectrum"); EqPanel.analyseOffline() } },
        { name: "06-region-linked", run: () => { Store.setLayout("g31"); Store.chooseRegion("Presence"); EqPanel.select(22) } },
        { name: "07-fine-drag", run: () => { Store.chooseRegion("All"); Store.dragging = 22; Store.fine = true } },
        { name: "08-bypassed", run: () => { Store.dragging = -1; Store.fine = false; Store.toggleBypass() } },
        { name: "09-ab-slot-b", run: () => { Store.toggleBypass(); Store.switchAb() } },
        { name: "10-menu", run: () => { Store.switchAb(); Store.menuOpen = true } },
        { name: "11-theme-drawer", run: () => { Store.menuOpen = false; Store.themeOpen = true } },
        { name: "12-light-theme", run: () => { Theme.applyPreset(4); Store.themeOpen = false } },
        { name: "13-keys", run: () => { Theme.applyPreset(0); Store.keysOpen = true } },
        { name: "14-focus", run: () => { Store.keysOpen = false; Store.focusMode = true } },
        { name: "15-tray-panel", run: () => { Store.focusMode = false; EqPanel.applyBuiltin(6); trayPanel.showAt(null) }, item: () => trayPanel.contentItem },
        { name: "16-simulate", run: () => { trayPanel.hide(); Store.screen = "simulate"; Store.applySim(4) } },
        { name: "17-measure", run: () => { Store.screen = "measure"; EqPanel.measureOffline() } },
        { name: "18-g12-edges", run: () => { Store.setLayout("g12"); Store.flatten(); EqPanel.setGain(2, 12); EqPanel.setGain(3, 12); EqPanel.setGain(8, -12); EqPanel.select(2) } },
        { name: "19-g31-edges", run: () => { Store.setLayout("g31"); Store.flatten(); EqPanel.setGain(5, 12); EqPanel.setGain(24, -12); EqPanel.select(24) } },
        { name: "20-output-list", run: () => { Store.outputsOpen = true } },
        { name: "21-save-over", run: () => { Store.outputsOpen = false; Store.setLayout("g31"); EqPanel.applyBuiltin(6); EqPanel.setGain(3, 4); menu.startNaming() } },
        { name: "22-edited", run: () => { menu.commit() } },
        { name: "23-preamp-down", run: () => { Store.menuOpen = false; EqPanel.setPreamp(-4) } },
        { name: "24-preamp-lift", run: () => { EqPanel.setPreamp(6) } },
        { name: "25-output-lift", run: () => { Store.menuOpen = true } },
        { name: "26-trouble", run: () => { Store.menuOpen = false; trouble.what = "System-wide is off: SkyEQ could not write its effect into an output's registry settings. Windows says: Access is denied. (os error 5)" } },
        { name: "27-remove-asks", run: () => { trouble.what = ""; EqPanel.savePreset("Mine"); Store.menuOpen = true; menu.removing = "Mine" } },
        { name: "28-removed", run: () => { menu.removing = ""; EqPanel.removePreset("Mine") } },
        { name: "29-spared-bass", run: () => { Store.menuOpen = false; Store.flatten(); for (let i = 0; i < 31; i++) EqPanel.setGain(i, 12); EqPanel.select(9) } },
        { name: "30-filters-add-up", run: () => { Store.flatten(); Store.setLayout("param"); Store.addNode("pk", 1000, 12, 0.7); Store.addNode("pk", 1200, 9, 0.7) } }
    ]
    function nextShot() {
        planAt++
        if (planAt >= plan.length) { Qt.quit(); return }
        plan[planAt].run()
        shotTimer.restart()
    }
    Timer {
        id: shotTimer
        interval: 900
        onTriggered: {
            const st = win.plan[win.planAt]
            const item = st.item ? st.item() : win.contentItem
            item.grabToImage(r => { r.saveToFile(win.shotDir + "/" + st.name + ".png"); win.nextShot() })
        }
    }
    Timer {
        running: win.shotFile !== "" || win.shotDir !== ""
        interval: 700
        onTriggered: {
            if (win.shotDir !== "") { win.nextShot(); return }
            win.plan[0].run()
            oneShot.start()
        }
    }
    Timer {
        id: oneShot
        interval: 600
        onTriggered: win.contentItem.grabToImage(r => { r.saveToFile(win.shotFile); Qt.quit() })
    }
}
