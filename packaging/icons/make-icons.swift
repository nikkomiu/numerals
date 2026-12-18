// Draws the Numerals app icon (the same mark as `icons::logo` in the editor) at every size the
// platforms want. macOS only (CoreGraphics); the outputs are committed, so builds don't need it.
//
//   swift packaging/icons/make-icons.swift packaging/icons
//
// Writes png/numerals-<size>.png (Windows and Linux: the mark nearly fills the square) and
// macos/numerals-<size>.png (macOS: Apple's grid, the mark 824/1024 of the canvas with a soft
// shadow) and ios/numerals-1024.png (iOS: opaque to the edges, as the system cuts the corners
// itself). make-icons.sh turns them into numerals.icns and numerals.ico.
import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

func rgb(_ r: Int, _ g: Int, _ b: Int) -> CGColor {
    CGColor(srgbRed: CGFloat(r) / 255, green: CGFloat(g) / 255, blue: CGFloat(b) / 255, alpha: 1)
}
func mix(_ a: (Int, Int, Int), _ b: (Int, Int, Int), _ t: Double) -> CGColor {
    func l(_ x: Int, _ y: Int) -> Int { Int((Double(x) + Double(y - x) * t).rounded()) }
    return rgb(l(a.0, b.0), l(a.1, b.1), l(a.2, b.2))
}

let purple = rgb(0x6F, 0x42, 0xC1)
let purpleLight = rgb(0x8C, 0x68, 0xCD)
let white = (255, 255, 255)
// Degree colours 5 (blue) and 3 (yellow), lightened as in the editor's logo.
let bars = [mix((0x0D, 0x6E, 0xFD), white, 0.35), mix((0xFF, 0xC1, 0x07), white, 0.35), rgb(255, 255, 255)]

/// The mark in `rect` (CoreGraphics coordinates, y up).
func drawMark(_ ctx: CGContext, _ rect: CGRect, corner: CGFloat = 0.28) {
    let radius = rect.height * corner
    let tile = CGPath(roundedRect: rect, cornerWidth: radius, cornerHeight: radius, transform: nil)
    ctx.saveGState()
    ctx.addPath(tile)
    ctx.clip()
    // A gentle top-to-bottom sheen keeps the flat colour of the editor's mark.
    let grad = CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB), colors: [purpleLight, purple] as CFArray, locations: [0, 0.55])!
    ctx.drawLinearGradient(grad, start: CGPoint(x: rect.midX, y: rect.maxY), end: CGPoint(x: rect.midX, y: rect.minY), options: [.drawsAfterEndLocation])
    ctx.restoreGState()

    let inner = rect.insetBy(dx: rect.height * 0.22, dy: rect.height * 0.22)
    let h = inner.height / 5
    for i in 0..<3 {
        // Rows 0, 2, 4 from the top.
        let top = inner.maxY - h * CGFloat(i * 2)
        let x0 = inner.minX + inner.width * 0.12 * CGFloat(i)
        let x1 = inner.maxX - inner.width * 0.12 * CGFloat(2 - i)
        let bar = CGRect(x: x0, y: top - h, width: x1 - x0, height: h)
        ctx.addPath(CGPath(roundedRect: bar, cornerWidth: h * 0.5, cornerHeight: h * 0.5, transform: nil))
        ctx.setFillColor(bars[i])
        ctx.fillPath()
    }
}

func render(size: Int, mac: Bool) -> CGImage {
    let ctx = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
                        space: CGColorSpace(name: CGColorSpace.sRGB)!,
                        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    ctx.interpolationQuality = .high
    let s = CGFloat(size)
    if mac {
        let side = s * 824 / 1024
        let rect = CGRect(x: (s - side) / 2, y: (s - side) / 2 + s * 0.01, width: side, height: side)
        ctx.saveGState()
        ctx.setShadow(offset: CGSize(width: 0, height: -s * 0.012), blur: s * 0.03,
                      color: CGColor(srgbRed: 0, green: 0, blue: 0, alpha: 0.35))
        ctx.addPath(CGPath(roundedRect: rect, cornerWidth: side * 0.28, cornerHeight: side * 0.28, transform: nil))
        ctx.setFillColor(purple)
        ctx.fillPath()
        ctx.restoreGState()
        drawMark(ctx, rect)
    } else {
        let pad = max(1, s / 32)
        drawMark(ctx, CGRect(x: pad, y: pad, width: s - 2 * pad, height: s - 2 * pad))
    }
    return ctx.makeImage()!
}

func renderIOS(size: Int) -> CGImage {
    let ctx = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
                        space: CGColorSpace(name: CGColorSpace.sRGB)!,
                        bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
    ctx.interpolationQuality = .high
    drawMark(ctx, CGRect(x: 0, y: 0, width: size, height: size), corner: 0)
    return ctx.makeImage()!
}

func write(_ img: CGImage, _ path: String) {
    let d = CGImageDestinationCreateWithURL(URL(fileURLWithPath: path) as CFURL, UTType.png.identifier as CFString, 1, nil)!
    CGImageDestinationAddImage(d, img, nil)
    precondition(CGImageDestinationFinalize(d), "could not write \(path)")
}

let out = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "."
let fm = FileManager.default
for dir in ["png", "macos", "ios"] {
    try! fm.createDirectory(atPath: "\(out)/\(dir)", withIntermediateDirectories: true)
}
for size in [16, 24, 32, 48, 64, 128, 256, 512, 1024] {
    write(render(size: size, mac: false), "\(out)/png/numerals-\(size).png")
}
for size in [16, 32, 64, 128, 256, 512, 1024] {
    write(render(size: size, mac: true), "\(out)/macos/numerals-\(size).png")
}
write(renderIOS(size: 1024), "\(out)/ios/numerals-1024.png")
