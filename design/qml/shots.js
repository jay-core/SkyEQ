// Screenshot plan for testing the prototype offscreen. Each step sets a state,
// waits for motion to settle, and main.qml saves the frame.
function find(item, name) {
    if (!item) return null
    if (item.objectName === name) return item
    const kids = item.children || []
    for (let i = 0; i < kids.length; i++) {
        const hit = find(kids[i], name)
        if (hit) return hit
    }
    return null
}

function plan(win) {
    return [
        { name: "01-graphic-31", run: () => win.reset(), wait: 1800 },
        { name: "02-graphic-31-fine-drag", run: () => {
            win.reset(); Store.select(23); Store.setGain(23, 3.47, 0.01); Store.dragging = 23; Store.fine = true
            const g = find(win.contentItem, "graphic"); if (g) { g.hoverX = (23 + 0.5) * g.pitch; }
          }, wait: 1200 },
        { name: "03-graphic-31-region", run: () => { win.reset(); Store.chooseRegion("Presence"); Store.setGain(Store.selected, Store.gains[Store.selected] + 1.5) }, wait: 1400 },
        { name: "04-graphic-12", run: () => { win.reset(); Store.setLayout("g12"); Store.select(8) }, wait: 1600 },
        { name: "05-parametric", run: () => { win.reset(); Store.setLayout("param"); Store.node = 3 }, wait: 1600 },
        { name: "06-spectrum", run: () => { win.reset(); Store.setLayout("spectrum") }, wait: 2200 },
        { name: "07-spectrum-linear", run: () => { Store.axisLog = false }, wait: 1400 },
        { name: "08-simple", run: () => { win.reset(); Store.setLayout("simple") }, wait: 1600 },
        { name: "09-simulate", run: () => { win.reset(); Store.screen = "simulate" }, wait: 1800 },
        { name: "10-bypassed", run: () => { win.reset(); Store.bypassed = true; Store.recompute() }, wait: 1400 },
        { name: "11-theme-drawer", run: () => { win.reset(); Store.themeOpen = true }, wait: 1400 },
        { name: "12-focus-mode", run: () => { win.reset(); Store.focusMode = true }, wait: 1600 },
        { name: "13-menu", run: () => { win.reset(); Store.menuOpen = true }, wait: 1400 },
        { name: "14-menu-scrolled", run: () => { const f = find(win.contentItem, "menuFlick"); if (f) f.contentY = f.contentHeight - f.height }, wait: 900 },
        { name: "20-preset-sonar", run: () => { Theme.applyPreset(10); win.reset() }, wait: 1800 },
        { name: "21-preset-pastel-paper", run: () => { Theme.applyPreset(4); win.reset() }, wait: 1800 },
        { name: "22-preset-arctic-cobalt-parametric", run: () => { Theme.applyPreset(8); win.reset(); Store.setLayout("param") }, wait: 1800 },
        { name: "23-preset-charcoal-ember-simulate", run: () => { Theme.applyPreset(1); win.reset(); Store.screen = "simulate" }, wait: 1800 },
        { name: "24-preset-desert-rust-12", run: () => { Theme.applyPreset(9); win.reset(); Store.setLayout("g12") }, wait: 1800 },
        { name: "25-preset-ink-signal-concert-hall", run: () => { Theme.applyPreset(0); win.reset(); Store.applyPreset(1) }, wait: 1800 }
    ]
}
