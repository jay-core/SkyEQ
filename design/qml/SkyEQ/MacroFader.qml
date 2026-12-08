import QtQuick

// A full-width macro fader with a 64 px handle and a large numeral (Simple).
Item {
    id: mf
    property int index: 0
    readonly property var m: Store.macros[index]
    height: 72
    readonly property real trackX: 250
    readonly property real trackW: width - trackX - 190
    readonly property real frac: (m.v - m.min) / (m.max - m.min)

    Txt { y: mf.height / 2 - 26; text: mf.m.name; font.pixelSize: 24; font.weight: Font.Medium; tracking: -0.01 }
    Mono { y: mf.height / 2 + 8; text: mf.m.explain }

    Item {
        x: mf.trackX; width: mf.trackW; height: parent.height
        Rectangle { anchors.verticalCenter: parent.verticalCenter; width: parent.width; height: 1; color: Theme.bar }
        Rectangle {                                    // zero mark
            visible: mf.m.min < 0
            x: parent.width * (0 - mf.m.min) / (mf.m.max - mf.m.min)
            anchors.verticalCenter: parent.verticalCenter; width: 1; height: 16; color: Theme.sub
        }
        Rectangle {                                    // filled span from zero
            readonly property real zf: mf.m.min < 0 ? (0 - mf.m.min) / (mf.m.max - mf.m.min) : 0
            x: parent.width * Math.min(zf, mf.frac)
            width: parent.width * Math.abs(mf.frac - zf)
            anchors.verticalCenter: parent.verticalCenter; height: 2; color: Theme.fg
        }
        Rectangle {                                    // the handle
            x: parent.width * mf.frac - 14
            anchors.verticalCenter: parent.verticalCenter
            width: 28; height: Math.min(64, mf.height - 12)
            color: ma.pressed ? Theme.accent : Theme.fg
            Behavior on x { enabled: !ma.pressed; NumberAnimation { duration: Theme.travel; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.curve } }
            Rectangle { anchors.centerIn: parent; width: 2; height: 24; color: ma.pressed ? Theme.onAccent : Theme.bg }
        }
        MouseArea {
            id: ma
            anchors.fill: parent
            anchors.margins: -8
            cursorShape: Qt.SizeHorCursor
            function set(x) { Store.setMacro(mf.index, mf.m.min + Store.clamp((x - 8) / mf.trackW, 0, 1) * (mf.m.max - mf.m.min)) }
            onPressed: (e) => set(e.x)
            onPositionChanged: (e) => { if (pressed) set(e.x) }
            onDoubleClicked: Store.setMacro(mf.index, mf.m.min < 0 ? 0 : 20)
        }
    }
    Row {
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        spacing: 8
        Txt {
            text: mf.m.unit === "%" ? "" + Math.round(mf.m.v) : Store.fmtDb(mf.m.v)
            font.pixelSize: 56; font.weight: Font.Light; tracking: -0.03
            lineHeightMode: Text.FixedHeight; lineHeight: 56
        }
        Cap { anchors.bottom: parent.bottom; anchors.bottomMargin: 6; text: mf.m.unit; color: Theme.sub }
    }
    Rule { anchors.bottom: parent.bottom; width: parent.width }
}
