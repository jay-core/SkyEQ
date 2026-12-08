import QtQuick

// A bar that grows from the left edge (1.1 s, 0.2 s delay).
Rectangle {
    id: g
    property real fraction: 0.5
    property real p: 0
    width: parent ? parent.width * fraction * p : 0
    height: parent ? parent.height : 2
    function play(delay) {
        if (Theme.reducedMotion) { p = 1; return }
        p = 0
        pause.duration = delay === undefined ? 200 : delay
        anim.restart()
    }
    Component.onCompleted: play()
    SequentialAnimation {
        id: anim
        PauseAnimation { id: pause; duration: 200 }
        NumberAnimation { target: g; property: "p"; to: 1; duration: 1100; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.curve }
    }
    Behavior on color { ColorAnimation { duration: Theme.fast } }
}
