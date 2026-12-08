import QtQuick
import SkyEQ.App

Item {
    id: sim
    Mono { x: Theme.margin; y: 22; text: "Simulate · " + Store.sims.length + " sound systems" }
    Txt { id: head; x: Theme.margin; y: 40; text: "Sound systems"; font.pixelSize: 32; font.weight: Font.Bold; tracking: -0.02; lineHeightMode: Text.FixedHeight; lineHeight: 36 }
    Txt {
        id: desc
        x: Theme.margin
        y: head.y + head.height + 8
        width: Math.min(760, sim.width - Theme.margin * 2)
        wrapMode: Text.WordWrap
        font.pixelSize: 14
        color: Theme.sub
        text: "Each simulation is a sound system's tone, low end, dynamics and stereo image, played through the EQ and kept safe by Protect. Each card says what plays on this output: harmonics stand in for bass your speaker cannot reach, and headphones hear speakers through crossfeed. Room space comes in v2."
    }
    Grid {
        id: grid
        x: Theme.margin
        y: desc.y + desc.height + 20
        columns: 4
        columnSpacing: 20
        rowSpacing: 16
        readonly property real cw: (sim.width - Theme.margin * 2 - columnSpacing * 3) / 4
        readonly property real ch: Math.max(150, (sim.height - y - 24 - rowSpacing * 2) / 3)
        Repeater {
            model: Store.sims.length
            SimCard { width: grid.cw; height: grid.ch; index: modelData }
        }
    }
}
