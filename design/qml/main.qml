import QtQuick
import SkyEQ
import "shots.js" as Shots

// SkyEQ — equalizer design prototype (mock data and mock analyzer, no audio).
// Run:   qml -I . main.qml
// Shots: QT_QPA_PLATFORM=offscreen qml -I . main.qml -- --shots=../shots
Window {
    id: win
    width: 1440
    height: 900
    minimumWidth: 1180                 // UI-2 gaps are guaranteed down to this width
    minimumHeight: 720
    visible: true
    color: Theme.bg
    title: "SkyEQ — " + Store.cur.name

    readonly property var args: Qt.application.arguments
    function arg(name) {
        const a = args.find(x => x.indexOf("--" + name + "=") === 0)
        return a ? a.slice(name.length + 3) : ""
    }

    Rectangle {
        id: app
        anchors.fill: parent
        color: Theme.bg
        Behavior on color { ColorAnimation { duration: Theme.slow; easing.type: Easing.OutQuad } }

        Header { id: header; width: parent.width; z: 2 }

        // UI-3: no rail, no inspector card, no path bar — the instrument gets the
        // width; everything else is in the hamburger menu (MenuDrawer).
        Item {
            id: body
            y: header.height
            width: parent.width
            height: parent.height - y - status.height
            Loader {
                id: centre
                width: parent.width
                height: parent.height
                sourceComponent: Store.screen === "simulate" ? simC : eqC
                transform: Translate { id: shift }
                onLoaded: enter.restart()
                ParallelAnimation {
                    id: enter
                    NumberAnimation { target: centre; property: "opacity"; from: 0; to: 1; duration: Theme.travel; easing.type: Easing.OutQuad }
                    NumberAnimation { target: shift; property: "y"; from: 12; to: 0; duration: Theme.travel; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.curve }
                }
            }
        }
        StatusBar { id: status; anchors.bottom: parent.bottom; width: parent.width }
    }
    Component { id: eqC; EqScreen {} }
    Component { id: simC; SimulateScreen {} }

    MenuDrawer { z: 29 }
    ThemeDrawer { z: 30 }

    // ---- Keyboard (docs/07 §6) ------------------------------------------------
    readonly property bool editing: Store.screen === "eq" && !Store.themeOpen && !Store.menuOpen
    readonly property bool graphic: Store.layout === "g12" || Store.layout === "g31"
    Shortcut { sequence: "Left"; enabled: win.editing && win.graphic; onActivated: Store.select(Store.selected - 1) }
    Shortcut { sequence: "Right"; enabled: win.editing && win.graphic; onActivated: Store.select(Store.selected + 1) }
    Shortcut { sequence: "Up"; enabled: win.editing && win.graphic; onActivated: Store.nudge(Store.selected, 0.1) }
    Shortcut { sequence: "Down"; enabled: win.editing && win.graphic; onActivated: Store.nudge(Store.selected, -0.1) }
    Shortcut { sequence: "Shift+Up"; enabled: win.editing && win.graphic; onActivated: Store.nudge(Store.selected, 1) }
    Shortcut { sequence: "Shift+Down"; enabled: win.editing && win.graphic; onActivated: Store.nudge(Store.selected, -1) }
    Shortcut { sequence: "Alt+Up"; enabled: win.editing && win.graphic; onActivated: Store.nudge(Store.selected, 0.01) }
    Shortcut { sequence: "Alt+Down"; enabled: win.editing && win.graphic; onActivated: Store.nudge(Store.selected, -0.01) }
    Shortcut { sequence: "0"; enabled: win.editing && win.graphic; onActivated: Store.setMany([Store.selected], 0) }
    Shortcut { sequence: "Ctrl+1"; onActivated: Store.setLayout("simple") }
    Shortcut { sequence: "Ctrl+2"; onActivated: Store.setLayout("g12") }
    Shortcut { sequence: "Ctrl+3"; onActivated: Store.setLayout("g31") }
    Shortcut { sequence: "Ctrl+4"; onActivated: Store.setLayout("param") }
    Shortcut { sequence: "Ctrl+5"; onActivated: Store.setLayout("spectrum") }
    Shortcut { sequence: "B"; onActivated: { Store.bypassed = !Store.bypassed; Store.recompute() } }
    Shortcut { sequence: "X"; onActivated: Store.ab = Store.ab === "A" ? "B" : "A" }
    Shortcut { sequence: "F"; onActivated: Store.focusMode = !Store.focusMode }
    Shortcut { sequence: "Delete"; enabled: Store.layout === "param" && Store.nodes.length > 0
        onActivated: { Store.nodes = Store.nodes.filter((n, k) => k !== Store.node); Store.node = 0; Store.dirty = true; Store.recompute() } }
    Shortcut {
        sequence: "Escape"
        onActivated: { if (Store.themeOpen) Store.themeOpen = false; else if (Store.menuOpen) Store.menuOpen = false; else if (Store.focusMode) Store.focusMode = false }
    }

    // ---- Screenshot runner (testing), as in Manifest ----------------------------
    property var plan: []
    property int planAt: -1
    function reset() {
        Store.themeOpen = false; Store.menuOpen = false; Store.focusMode = false; Store.bypassed = false; Store.ab = "A"
        Store.screen = "eq"; Store.output = 0; Store.axisLog = true
        Store.dragging = -1; Store.fine = false
        Store.layout = "g31"
        Store.applyPreset(0)
        Store.select(21)
    }
    function nextShot() {
        planAt++
        if (planAt >= plan.length) { Qt.quit(); return }
        const st = plan[planAt]
        st.run()
        shotTimer.interval = st.wait || 1500
        shotTimer.restart()
    }
    Timer {
        id: shotTimer
        onTriggered: {
            const st = win.plan[win.planAt]
            app.parent.grabToImage(r => { r.saveToFile(win.arg("shots") + "/" + st.name + ".png"); console.log("shot", st.name); win.nextShot() })
        }
    }
    Component.onCompleted: {
        if (arg("preset") !== "") Theme.applyPreset(parseInt(arg("preset")))
        if (arg("shots") === "") return
        const only = arg("only")
        plan = Shots.plan(win).filter(s => only === "" || s.name.startsWith(only))
        Qt.callLater(nextShot)
    }
}
