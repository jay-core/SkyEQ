import QtQuick

Item {
    id: axis
    property real pitch: width / Math.max(1, Store.centers.length)
    readonly property bool oneRow: Store.twelve || pitch >= 38
    height: Store.twelve ? 58 : (oneRow ? 36 : 50)
    Repeater {
        model: Store.bands.length
        Item {
            id: cell
            readonly property string reg: Store.bands[index] ? Store.bands[index].region : "Low"
            readonly property bool sel: index === Store.selected
            readonly property bool lit: sel || Store.group.indexOf(index) >= 0
            x: index * axis.pitch
            width: axis.pitch
            height: axis.height
            Rectangle { x: 1; y: 0; width: parent.width - 2; height: 3; color: Theme.catColor(cell.reg); opacity: cell.lit ? 1 : 0.5 }
            Rectangle { anchors.horizontalCenter: parent.horizontalCenter; y: 3; width: 1; height: 5; color: Theme.fg; opacity: 0.6 }
            Rectangle {
                visible: cell.sel
                anchors.horizontalCenter: lbl.horizontalCenter
                y: lbl.y
                width: lbl.implicitWidth + 8
                height: 16
                color: Theme.fg
            }
            Text {
                id: lbl
                anchors.horizontalCenter: parent.horizontalCenter
                y: axis.oneRow ? 12 : (index % 2 === 0 ? 12 : 30)
                height: 16
                verticalAlignment: Text.AlignVCenter
                text: Store.labels[index] || ""
                font.family: Theme.mono
                font.pixelSize: 11
                font.features: { "tnum": 1 }
                color: cell.sel ? Theme.bg : Theme.fg
                opacity: cell.lit ? 1 : 0.82
            }
            Txt {
                visible: Store.twelve
                anchors.horizontalCenter: parent.horizontalCenter
                y: 34
                text: Store.fmtDb(Store.gains[index] || 0)
                font.pixelSize: 14
                color: Theme.fg
                opacity: cell.lit ? 1 : 0.7
            }
        }
    }
}
