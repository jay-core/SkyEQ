import QtQuick

// The twelve sound-system simulations, as instrument cards.
Item {
    id: sim
    // UI-3: same compact title row as the Equalizer (32 px), no big numeral.
    Mono { x: Theme.margin; y: 22; text: "Simulate · 12 sound systems" }
    Txt { id: head; x: Theme.margin; y: 40; text: "Sound systems"; font.pixelSize: 32; font.weight: Font.Bold; tracking: -0.02; lineHeightMode: Text.FixedHeight; lineHeight: 36 }
    Txt {
        id: desc
        x: Theme.margin; y: head.y + head.height + 8
        width: Math.min(760, sim.width - Theme.margin * 2)
        wrapMode: Text.WordWrap
        font.pixelSize: 14
        color: Theme.sub
        text: "Each simulation shapes tone, bass, dynamics, space and stereo. Below your speaker's floor (" + Store.out.floor + " Hz on " + Store.out.name + "), bass is rendered psychoacoustically."
    }
    Grid {
        id: grid
        x: Theme.margin; y: desc.y + desc.height + 20
        columns: 4
        columnSpacing: 20
        rowSpacing: 16
        readonly property real cw: (sim.width - Theme.margin * 2 - columnSpacing * 3) / 4
        // three rows share the height that is left, so the grid always fits
        readonly property real ch: Math.max(150, (sim.height - y - 24 - rowSpacing * 2) / 3)
        Repeater {
            model: 12
            SimCard { width: grid.cw; height: grid.ch; index: modelData }
        }
    }
}
