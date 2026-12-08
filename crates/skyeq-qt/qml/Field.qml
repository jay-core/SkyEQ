import QtQuick

Column {
    property string label
    property string value
    property color ink: Theme.cardFg
    property color subInk: Theme.cardSub
    spacing: 4
    Cap { text: parent.label; color: parent.subInk }
    Txt { text: parent.value; color: parent.ink }
}
