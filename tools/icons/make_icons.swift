/// Makes every SkyEQ icon from the two drawings in `art/` (card R-11).
///
/// Run on a Mac from the repository's root, with Apple's command-line tools
/// only (compiled, it takes seconds; interpreted, minutes):
/// `swiftc -O -o target/make_icons tools/icons/make_icons.swift && target/make_icons [preview.png]`.
///
/// The drawings are rectangles of flat colour on a 1240-unit square. They are
/// rebuilt here from their measured geometry, which redraws `art/SkyEQ.png`
/// with no pixel changed, and two slips are corrected: the right handle moves
/// 4 units left onto its track, and the whole drawing moves 33.5 units down,
/// so the sliders sit in the middle both ways. Edges that touched the top are
/// extended to it; the bottom 33.5 units fall outside every icon's shape.
///
/// The drawing is drawn exactly at 2480 pixels, where every edge falls on a
/// whole pixel, then reduced to each size by area averaging and cut by each
/// system's outline:
///
/// | System | Outline | Files |
/// |---|---|---|
/// | macOS | 824 of 1024 with 100 margins, corners measured from macOS 27's own icons (`macos-outline.txt`) | `packaging/macos/SkyEQ.icns` |
/// | Windows | 42 of 48 with 3 margins, 2-unit corners (Microsoft's grid) | `packaging/windows/skyeq.ico`, tray `.ico`s |
/// | Linux | the macOS outline, until GNOME's template is read | hicolor PNGs, symbolic SVG |
///
/// The tray glyph (macOS menu bar and Linux tray) is written as SVG: a
/// 16-unit plate on a 22-unit canvas with the sliders cut out.

import CoreGraphics
import CoreText
import Foundation
import ImageIO
import UniformTypeIdentifiers

/// One filled rectangle of the drawing, in drawing units.
struct Block {
    let colour: UInt32
    let x: Double
    let y: Double
    let w: Double
    let h: Double
}

/// A slider: its track's left edge, and its handle's corner and rim colour.
struct Slider {
    let track: Double
    let handleX: Double
    let handleY: Double
    let colour: UInt32
}

/// The drawing's side.
let side = 1240.0
/// How far the whole drawing moves down to sit in the middle.
let drop = 33.5
/// Where the tracks start and how long they are.
let trackTop = 185.0
let trackLength = 803.0
let trackWidth = 80.0
/// A handle's size and its rim on each side.
let handleWidth = 144.0
let handleHeight = 228.0
let rimSide = 32.0
let rimEnd = 36.0

/// The three sliders, the right handle already moved onto its track.
let sliders = [
    Slider(track: 356, handleX: 324, handleY: 344, colour: 0xf7ff00),
    Slider(track: 580, handleX: 548, handleY: 506, colour: 0x64ff00),
    Slider(track: 804, handleX: 772, handleY: 344, colour: 0x00baff),
]

/// The background, bottom first, as measured from `art/SkyEQ.png`.
let background = [
    Block(colour: 0x6f6f6f, x: 0, y: 0, w: 580, h: 572 + drop),
    Block(colour: 0xd9d9d9, x: 580, y: 0, w: 660, h: 668 + drop),
    Block(colour: 0x939393, x: 660, y: 272 + drop, w: 144, h: 300),
    Block(colour: 0x939393, x: 0, y: 572 + drop, w: 296, h: 296),
    Block(colour: 0xd9d9d9, x: 0, y: 868 + drop, w: 668, h: 372),
    Block(colour: 0x6f6f6f, x: 668, y: 668 + drop, w: 572, h: 572),
    Block(colour: 0xb6b6b6, x: 296, y: 572 + drop, w: 584, h: 584),
]

/// Every block of the app icon's drawing, bottom first.
func artBlocks() -> [Block] {
    var blocks = background
    for s in sliders {
        blocks.append(Block(colour: 0x2c2c2c, x: s.track, y: trackTop + drop, w: trackWidth, h: trackLength))
    }
    for s in sliders {
        let y = s.handleY + drop
        blocks.append(Block(colour: s.colour, x: s.handleX, y: y, w: handleWidth, h: handleHeight))
        blocks.append(Block(colour: 0x2e2e2e, x: s.handleX + rimSide, y: y + rimEnd,
                            w: handleWidth - 2 * rimSide, h: handleHeight - 2 * rimEnd))
    }
    return blocks
}

/// One slider's outline (track and handle together), in drawing units.
func sliderOutline(_ s: Slider) -> [(Double, Double)] {
    let t0 = trackTop + drop
    let t1 = t0 + trackLength
    let tx = s.track
    let tr = s.track + trackWidth
    let hy = s.handleY + drop
    let hb = hy + handleHeight
    let hx = s.handleX
    let hr = s.handleX + handleWidth
    return [(tx, t0), (tr, t0), (tr, hy), (hr, hy), (hr, hb), (tr, hb),
            (tr, t1), (tx, t1), (tx, hb), (hx, hb), (hx, hy), (tx, hy)]
}

/// An RGBA picture, 8 bits a channel, alpha premultiplied.
struct Picture {
    let size: Int
    var data: [UInt8]

    init(size: Int) {
        self.size = size
        data = [UInt8](repeating: 0, count: size * size * 4)
    }

    func image() -> CGImage {
        let provider = CGDataProvider(data: Data(data) as CFData)!
        return CGImage(width: size, height: size, bitsPerComponent: 8, bitsPerPixel: 32,
                       bytesPerRow: size * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                       bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
                       provider: provider, decode: nil, shouldInterpolate: false,
                       intent: .defaultIntent)!
    }

    func png() -> Data {
        let out = NSMutableData()
        let dest = CGImageDestinationCreateWithData(out, UTType.png.identifier as CFString, 1, nil)!
        CGImageDestinationAddImage(dest, image(), nil)
        CGImageDestinationFinalize(dest)
        return out as Data
    }
}

/// The scale at which the drawing's edges all fall on whole pixels.
let fine = 2
/// The drawing's side at that scale.
let fineSide = Int(side) * fine

/// The app icon's drawing at 2480 pixels: RGB, opaque.
func fineArt() -> [UInt8] {
    var rgb = [UInt8](repeating: 0, count: fineSide * fineSide * 3)
    for b in artBlocks() {
        let x0 = max(0, Int(b.x * Double(fine)))
        let y0 = max(0, Int(b.y * Double(fine)))
        let x1 = min(fineSide, Int((b.x + b.w) * Double(fine)))
        let y1 = min(fineSide, Int((b.y + b.h) * Double(fine)))
        let r = UInt8((b.colour >> 16) & 0xff)
        let g = UInt8((b.colour >> 8) & 0xff)
        let bl = UInt8(b.colour & 0xff)
        guard x0 < x1, y0 < y1 else { continue }
        for y in y0..<y1 {
            var k = (y * fineSide + x0) * 3
            for _ in x0..<x1 {
                rgb[k] = r
                rgb[k + 1] = g
                rgb[k + 2] = bl
                k += 3
            }
        }
    }
    return rgb
}

/// Area weights that lay `n` source pixels over destination pixels `0..<m`,
/// the whole source spanning `span` destination pixels from `start`.
func weights(n: Int, m: Int, start: Double, span: Double) -> [[(Int, Float)]] {
    let k = Double(n) / span
    return (0..<m).map { i in
        let a = min(Double(n), max(0, (Double(i) - start) * k))
        let b = min(Double(n), max(0, (Double(i + 1) - start) * k))
        if b <= a {
            let j = min(n - 1, max(0, Int((Double(i) + 0.5 - start) * k)))
            return [(j, 1)]
        }
        var list: [(Int, Float)] = []
        var j = Int(a.rounded(.down))
        while Double(j) < b, j < n {
            let part = min(b, Double(j + 1)) - max(a, Double(j))
            if part > 0 {
                list.append((j, Float(part / (b - a))))
            }
            j += 1
        }
        return list
    }
}

/// `src` (a `fineSide`-square picture of `channels` channels) reduced into
/// an `m`-square picture, where it covers the square at `origin` of side
/// `span`.
func reduce(_ src: [UInt8], channels: Int, m: Int, origin: Double, span: Double) -> [Float] {
    let w = weights(n: fineSide, m: m, start: origin, span: span)
    var rows = [Float](repeating: 0, count: fineSide * m * channels)
    for y in 0..<fineSide {
        for x in 0..<m {
            for (j, f) in w[x] {
                let s = (y * fineSide + j) * channels
                let d = (y * m + x) * channels
                for c in 0..<channels {
                    rows[d + c] += Float(src[s + c]) * f
                }
            }
        }
    }
    var out = [Float](repeating: 0, count: m * m * channels)
    for y in 0..<m {
        for (j, f) in w[y] {
            for x in 0..<m {
                let s = (j * m + x) * channels
                let d = (y * m + x) * channels
                for c in 0..<channels {
                    out[d + c] += rows[s + c] * f
                }
            }
        }
    }
    return out
}

/// The coverage of `path` on an `m`-square grid, 0 to 1 per pixel.
func coverage(_ path: CGPath, m: Int) -> [Float] {
    var alpha = [UInt8](repeating: 0, count: m * m)
    alpha.withUnsafeMutableBytes { buf in
        let ctx = CGContext(data: buf.baseAddress, width: m, height: m, bitsPerComponent: 8,
                            bytesPerRow: m, space: CGColorSpaceCreateDeviceGray(),
                            bitmapInfo: CGImageAlphaInfo.none.rawValue)!
        ctx.translateBy(x: 0, y: CGFloat(m))
        ctx.scaleBy(x: 1, y: -1)
        ctx.setShouldAntialias(true)
        ctx.setFillColor(gray: 1, alpha: 1)
        ctx.addPath(path)
        ctx.fillPath()
    }
    return alpha.map { Float($0) / 255 }
}

/// The macOS outline's corner, measured from macOS 27.0.1's own icons at
/// 1024 pixels: for each row 62 to 280 below the body's top, how far the
/// edge sits in from the body's side (`macos-outline.txt`).
func macCorner(_ table: [Double]) -> [(Double, Double)] {
    var points: [(Double, Double)] = []
    for (i, x) in table.enumerated().reversed() {
        points.append((x, Double(62 + i)))
    }
    for (i, y) in table.enumerated().dropFirst() {
        points.append((Double(62 + i), y))
    }
    return points
}

/// The macOS icon outline at `m` pixels: an 824-of-1024 body, 100 margins.
func macOutline(m: Int, corner: [(Double, Double)]) -> CGPath {
    let k = Double(m) / 1024
    let body = 824.0
    let o = 100.0
    let path = CGMutablePath()
    func add(_ p: (Double, Double)) {
        let pt = CGPoint(x: (o + p.0) * k, y: (o + p.1) * k)
        if path.isEmpty { path.move(to: pt) } else { path.addLine(to: pt) }
    }
    for p in corner { add(p) }
    for p in corner.reversed() { add((body - p.0, p.1)) }
    for p in corner { add((body - p.0, body - p.1)) }
    for p in corner.reversed() { add((p.0, body - p.1)) }
    path.closeSubpath()
    return path
}

/// The Windows tile at `m` pixels: 42 of 48 with 3 margins rounded to whole
/// pixels, so its edges stay sharp, and 2-of-48 corners.
func windowsTile(m: Int) -> (CGPath, Double, Double) {
    let margin = (Double(m) * 3 / 48).rounded(.toNearestOrAwayFromZero)
    let tile = Double(m) - 2 * margin
    let radius = Double(m) * 2 / 48
    let rect = CGRect(x: margin, y: margin, width: tile, height: tile)
    return (CGPath(roundedRect: rect, cornerWidth: radius, cornerHeight: radius, transform: nil), margin, tile)
}

/// The app icon at `m` pixels inside `outline`, the drawing filling the
/// square at `origin` of side `span`.
func appIcon(_ art: [UInt8], m: Int, outline: CGPath, origin: Double, span: Double) -> Picture {
    let colour = reduce(art, channels: 3, m: m, origin: origin, span: span)
    let cover = coverage(outline, m: m)
    var pic = Picture(size: m)
    for i in 0..<(m * m) {
        let a = cover[i]
        for c in 0..<3 {
            pic.data[i * 4 + c] = UInt8((colour[i * 3 + c] * a).rounded())
        }
        pic.data[i * 4 + 3] = UInt8((a * 255).rounded())
    }
    return pic
}

/// `pic` at `opacity`.
func faded(_ pic: Picture, _ opacity: Float) -> Picture {
    var out = pic
    for i in 0..<out.data.count {
        out.data[i] = UInt8((Float(out.data[i]) * opacity).rounded())
    }
    return out
}

/// `pic` with a fault dot in its lower right corner, ringed in white.
func withFault(_ pic: Picture) -> Picture {
    var out = pic
    let m = CGFloat(pic.size)
    out.data.withUnsafeMutableBytes { buf in
        let ctx = CGContext(data: buf.baseAddress, width: pic.size, height: pic.size,
                            bitsPerComponent: 8, bytesPerRow: pic.size * 4,
                            space: CGColorSpace(name: CGColorSpace.sRGB)!,
                            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        let r = m * 0.2
        let c = CGPoint(x: m - r - m * 0.04, y: r + m * 0.04)
        let ring = r + max(1, m * 0.05)
        ctx.setFillColor(red: 1, green: 1, blue: 1, alpha: 1)
        ctx.fillEllipse(in: CGRect(x: c.x - ring, y: c.y - ring, width: 2 * ring, height: 2 * ring))
        ctx.setFillColor(red: 0xc4 / 255.0, green: 0x2b / 255.0, blue: 0x1c / 255.0, alpha: 1)
        ctx.fillEllipse(in: CGRect(x: c.x - r, y: c.y - r, width: 2 * r, height: 2 * r))
    }
    return out
}

/// An ICO file holding `pictures` as PNGs.
func ico(_ pictures: [Picture]) -> Data {
    var head = Data()
    var body = Data()
    func le16(_ v: Int, _ d: inout Data) { d.append(UInt8(v & 0xff)); d.append(UInt8((v >> 8) & 0xff)) }
    func le32(_ v: Int, _ d: inout Data) { le16(v & 0xffff, &d); le16((v >> 16) & 0xffff, &d) }
    le16(0, &head)
    le16(1, &head)
    le16(pictures.count, &head)
    var offset = 6 + 16 * pictures.count
    for p in pictures {
        let png = p.png()
        head.append(UInt8(p.size >= 256 ? 0 : p.size))
        head.append(UInt8(p.size >= 256 ? 0 : p.size))
        head.append(0)
        head.append(0)
        le16(1, &head)
        le16(32, &head)
        le32(png.count, &head)
        le32(offset, &head)
        offset += png.count
        body.append(png)
    }
    return head + body
}

/// `v` as SVG writes it: at most four decimals, no trailing zeros.
func num(_ v: Double) -> String {
    var s = String(format: "%.4f", v)
    while s.contains("."), s.hasSuffix("0") { s.removeLast() }
    if s.hasSuffix(".") { s.removeLast() }
    return s == "-0" ? "0" : s
}

/// The sliders' outlines as SVG path data, the drawing's square mapped onto
/// the square at `origin` of side `span`.
func sliderPathData(origin: Double, span: Double) -> String {
    let k = span / side
    return sliders.map { s in
        let pts = sliderOutline(s).map { "\(num(origin + $0.0 * k)) \(num(origin + $0.1 * k))" }
        return "M" + pts.joined(separator: "L") + "Z"
    }.joined()
}

/// The tray glyph in one state, as SVG: a 16-unit plate at (3, 3).
///
/// Linux gets a 22-unit canvas, 22 pixels, as its trays expect. The Mac
/// gets the 18 units around the plate at 36 pixels: Qt shows a tray image's
/// pixels at the screen's scale, up to the 22 pt bar less its padding, so 36
/// pixels make an 18 pt image with the plate at 16 pt, as large as the
/// system's own menu bar icons.
func traySVG(_ state: String, mac: Bool) -> String {
    let fill = "#ffffff"
    var plate = "M3 3H19V19H3Z"
    var extra = ""
    var opacity = ""
    if state == "fault" {
        let c = mac ? 17.5 : 18.5
        let notch = mac ? 3.0 : 3.75
        let dot = mac ? 2.0 : 2.5
        let meet = c - (notch * notch - (19 - c) * (19 - c)).squareRoot()
        plate = "M3 3H19V\(num(meet))A\(num(notch)) \(num(notch)) 0 0 0 \(num(meet)) 19H3Z"
        extra = "\n  <circle cx=\"\(num(c))\" cy=\"\(num(c))\" r=\"\(num(dot))\" fill=\"\(fill)\"/>"
    }
    if state == "bypassed" {
        opacity = " fill-opacity=\"0.35\""
    }
    let frame = mac ? "width=\"36\" height=\"36\" viewBox=\"2 2 18 18\"" : "width=\"22\" height=\"22\" viewBox=\"0 0 22 22\""
    return """
    <svg xmlns="http://www.w3.org/2000/svg" \(frame)>
      <path fill="\(fill)"\(opacity) fill-rule="evenodd" d="\(plate)\(sliderPathData(origin: 3, span: 16))"/>\(extra)
    </svg>

    """
}

/// GNOME's symbolic app icon: the tray glyph's plate on a 16-unit canvas.
func symbolicSVG() -> String {
    """
    <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">
      <path fill="#2e3436" fill-rule="evenodd" d="M0 0H16V16H0Z\(sliderPathData(origin: 0, span: 16))"/>
    </svg>

    """
}

/// The corrected drawing as SVG, full bleed, in drawing units.
func artSVG() -> String {
    let rects = artBlocks().map { b in
        String(format: "  <rect x=\"%@\" y=\"%@\" width=\"%@\" height=\"%@\" fill=\"#%06x\"/>",
               num(b.x), num(b.y), num(b.w), num(min(b.h, side - b.y)), b.colour)
    }
    return """
    <svg xmlns="http://www.w3.org/2000/svg" width="1240" height="1240" viewBox="0 0 1240 1240">
    \(rects.joined(separator: "\n"))
    </svg>

    """
}

/// The tray glyph's plate at `m` pixels, white, for the preview.
func trayPicture(m: Int, faded opacity: Float) -> Picture {
    let k = Double(m) / 22
    let path = CGMutablePath()
    path.addRect(CGRect(x: 3 * k, y: 3 * k, width: 16 * k, height: 16 * k))
    for s in sliders {
        let pts = sliderOutline(s).map { CGPoint(x: (3 + $0.0 * 16 / side) * k, y: (3 + $0.1 * 16 / side) * k) }
        path.addLines(between: pts)
        path.closeSubpath()
    }
    var alpha = [UInt8](repeating: 0, count: m * m)
    alpha.withUnsafeMutableBytes { buf in
        let ctx = CGContext(data: buf.baseAddress, width: m, height: m, bitsPerComponent: 8,
                            bytesPerRow: m, space: CGColorSpaceCreateDeviceGray(),
                            bitmapInfo: CGImageAlphaInfo.none.rawValue)!
        ctx.translateBy(x: 0, y: CGFloat(m))
        ctx.scaleBy(x: 1, y: -1)
        ctx.setFillColor(gray: 1, alpha: 1)
        ctx.addPath(path)
        ctx.fillPath(using: .evenOdd)
    }
    var pic = Picture(size: m)
    for i in 0..<(m * m) {
        let a = UInt8((Float(alpha[i]) * opacity).rounded())
        pic.data[i * 4] = a
        pic.data[i * 4 + 1] = a
        pic.data[i * 4 + 2] = a
        pic.data[i * 4 + 3] = a
    }
    return pic
}

/// A sheet showing every icon at its real pixels on light and dark ground.
func preview(rows: [(String, [Picture])], to url: URL) {
    let pad = 16
    let label = 150
    let rowHeights = rows.map { ($0.1.map(\.size).max() ?? 16) + pad }
    let rowWidth = rows.map { $0.1.reduce(0) { $0 + $1.size + pad } }.max() ?? 0
    let width = label + rowWidth + pad
    let half = rowHeights.reduce(pad, +)
    let ctx = CGContext(data: nil, width: width, height: half * 2, bitsPerComponent: 8, bytesPerRow: 0,
                        space: CGColorSpace(name: CGColorSpace.sRGB)!,
                        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    ctx.interpolationQuality = .none
    for (ground, base) in [(0.95, half), (0.12, 0)] {
        ctx.setFillColor(gray: ground, alpha: 1)
        ctx.fill(CGRect(x: 0, y: base, width: width, height: half))
        var top = base + half - pad
        for (i, row) in rows.enumerated() {
            let h = rowHeights[i] - pad
            let text = NSAttributedString(string: row.0, attributes: [
                NSAttributedString.Key(kCTForegroundColorAttributeName as String):
                    CGColor(gray: ground > 0.5 ? 0.1 : 0.9, alpha: 1),
                NSAttributedString.Key(kCTFontAttributeName as String):
                    CTFontCreateWithName("Helvetica" as CFString, 12, nil),
            ])
            ctx.textPosition = CGPoint(x: 8, y: top - h / 2 - 4)
            CTLineDraw(CTLineCreateWithAttributedString(text), ctx)
            var x = label
            for p in row.1 {
                ctx.draw(p.image(), in: CGRect(x: x, y: top - p.size, width: p.size, height: p.size))
                x += p.size + pad
            }
            top -= rowHeights[i]
        }
    }
    let dest = CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil)!
    CGImageDestinationAddImage(dest, ctx.makeImage()!, nil)
    CGImageDestinationFinalize(dest)
}

/// Writes `data` to `path` under the repository, making its folder.
func write(_ data: Data, _ path: String) throws {
    let url = URL(fileURLWithPath: path)
    try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
    try data.write(to: url)
}

/// Writes every icon; `preview` is where the review sheet goes, if given.
func main() throws {
    let tableText = try String(contentsOfFile: "tools/icons/macos-outline.txt", encoding: .utf8)
    let table = tableText.split(whereSeparator: { ",\n ".contains($0) }).compactMap { Double($0) }
    guard table.count == 219 else {
        throw NSError(domain: "make_icons", code: 1,
                      userInfo: [NSLocalizedDescriptionKey: "macos-outline.txt: expected 219 values, read \(table.count)"])
    }
    let corner = macCorner(table)
    let art = fineArt()

    try write(Data(artSVG().utf8), "art/skyeq-app.svg")
    for state in ["on", "bypassed", "fault"] {
        try write(Data(traySVG(state, mac: false).utf8), "crates/skyeq-qt/icons/tray-\(state).svg")
        try write(Data(traySVG(state, mac: true).utf8), "crates/skyeq-qt/icons/mac/tray-\(state).svg")
    }
    try write(Data(symbolicSVG().utf8), "packaging/linux/icons/hicolor/symbolic/apps/skyeq-symbolic.svg")

    func mac(_ m: Int) -> Picture {
        appIcon(art, m: m, outline: macOutline(m: m, corner: corner), origin: Double(m) * 100 / 1024,
                span: Double(m) * 824 / 1024)
    }
    func win(_ m: Int) -> Picture {
        let (path, margin, tile) = windowsTile(m: m)
        return appIcon(art, m: m, outline: path, origin: margin, span: tile)
    }

    let iconset = URL(fileURLWithPath: NSTemporaryDirectory()).appendingPathComponent("SkyEQ.iconset")
    try? FileManager.default.removeItem(at: iconset)
    try FileManager.default.createDirectory(at: iconset, withIntermediateDirectories: true)
    for pt in [16, 32, 128, 256, 512] {
        try mac(pt).png().write(to: iconset.appendingPathComponent("icon_\(pt)x\(pt).png"))
        try mac(pt * 2).png().write(to: iconset.appendingPathComponent("icon_\(pt)x\(pt)@2x.png"))
    }
    try FileManager.default.createDirectory(atPath: "packaging/macos", withIntermediateDirectories: true)
    let iconutil = Process()
    iconutil.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
    iconutil.arguments = ["-c", "icns", iconset.path, "-o", "packaging/macos/SkyEQ.icns"]
    try iconutil.run()
    iconutil.waitUntilExit()
    guard iconutil.terminationStatus == 0 else {
        throw NSError(domain: "make_icons", code: 2, userInfo: [NSLocalizedDescriptionKey: "iconutil failed"])
    }

    let winSizes = [16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256]
    try write(ico(winSizes.map(win)), "packaging/windows/skyeq.ico")
    let traySizes = [16, 20, 24, 32, 40, 48, 64]
    let trayOn = traySizes.map(win)
    try write(ico(trayOn), "crates/skyeq-qt/icons/win/tray-on.ico")
    try write(ico(trayOn.map { faded($0, 0.35) }), "crates/skyeq-qt/icons/win/tray-bypassed.ico")
    try write(ico(trayOn.map(withFault)), "crates/skyeq-qt/icons/win/tray-fault.ico")

    for m in [16, 22, 24, 32, 48, 64, 128, 256, 512] {
        try write(mac(m).png(), "packaging/linux/icons/hicolor/\(m)x\(m)/apps/skyeq.png")
    }

    if CommandLine.arguments.count > 1 {
        preview(rows: [
            ("macOS 16-128 pt @1x", [16, 32, 64, 128].map(mac)),
            ("macOS 256", [mac(256)]),
            ("Windows 16-96", [16, 24, 32, 48, 64, 96].map(win)),
            ("Windows 256", [win(256)]),
            ("Windows tray", [16, 24, 32].map(win) + [16, 24, 32].map { faded(win($0), 0.35) }
                + [16, 24, 32].map { withFault(win($0)) }),
            ("Tray 22 pt @1x, @2x", [trayPicture(m: 22, faded: 1), trayPicture(m: 44, faded: 1),
                                     trayPicture(m: 22, faded: 0.35), trayPicture(m: 44, faded: 0.35)]),
        ], to: URL(fileURLWithPath: CommandLine.arguments[1]))
    }
}

do {
    try main()
} catch {
    FileHandle.standardError.write(Data("make_icons: \(error.localizedDescription)\n".utf8))
    exit(1)
}
