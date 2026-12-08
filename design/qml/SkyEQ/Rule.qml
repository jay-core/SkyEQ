import QtQuick

// One-pixel hairline.
Rectangle {
    property bool vertical: false
    implicitWidth: vertical ? 1 : 100
    implicitHeight: vertical ? 100 : 1
    color: Theme.line
    Behavior on color { ColorAnimation { duration: Theme.slow } }
}
