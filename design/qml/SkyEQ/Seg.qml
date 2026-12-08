import QtQuick

// Staged loading segment: lit for the first fifth of a 2.5 s cycle.
Rectangle {
    id: seg
    property int delay: 0
    width: 4
    height: 4
    color: "#FFFFFF"
    opacity: 1
    Timer { interval: Math.max(1, seg.delay); running: !Theme.reducedMotion; onTriggered: loop.start() }
    SequentialAnimation {
        id: loop
        loops: Animation.Infinite
        PropertyAction { target: seg; property: "opacity"; value: 1 }
        PauseAnimation { duration: 500 }
        NumberAnimation { target: seg; property: "opacity"; to: 0.2; duration: 125 }
        PauseAnimation { duration: 1875 }
    }
    Connections {
        target: Theme
        function onReducedMotionChanged() { if (Theme.reducedMotion) { loop.stop(); seg.opacity = 1 } else loop.start() }
    }
}
