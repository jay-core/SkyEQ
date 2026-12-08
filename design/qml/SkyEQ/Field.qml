import QtQuick

// Label over value (Manifest's Size / Kind / Modified fields). Card colours by
// default; the readout line passes the page colours.
Column {
    property string label
    property string value
    property color ink: Theme.cardFg
    property color subInk: Theme.cardSub
    spacing: 4
    Cap { text: parent.label; color: parent.subInk }
    Txt { text: parent.value; color: parent.ink }
}
