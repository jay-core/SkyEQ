import QtQuick

// The arrow glyph that steps up and right twice when its control is hovered.
Text {
    id: arr
    property bool play: false
    text: "↗"
    font.family: Theme.sans
    color: Theme.fg
    transform: Translate { id: tr }
    onPlayChanged: if (play && !Theme.reducedMotion) anim.restart()
    SequentialAnimation {
        id: anim
        ParallelAnimation {
            NumberAnimation { target: tr; property: "x"; to: 3; duration: 250; easing.type: Easing.InOutQuad }
            NumberAnimation { target: tr; property: "y"; to: -3; duration: 250; easing.type: Easing.InOutQuad }
        }
        ParallelAnimation {
            NumberAnimation { target: tr; property: "x"; to: 0; duration: 250; easing.type: Easing.InOutQuad }
            NumberAnimation { target: tr; property: "y"; to: 0; duration: 250; easing.type: Easing.InOutQuad }
        }
        ParallelAnimation {
            NumberAnimation { target: tr; property: "x"; to: 3; duration: 250; easing.type: Easing.InOutQuad }
            NumberAnimation { target: tr; property: "y"; to: -3; duration: 250; easing.type: Easing.InOutQuad }
        }
        ParallelAnimation {
            NumberAnimation { target: tr; property: "x"; to: 0; duration: 250; easing.type: Easing.InOutQuad }
            NumberAnimation { target: tr; property: "y"; to: 0; duration: 250; easing.type: Easing.InOutQuad }
        }
    }
}
