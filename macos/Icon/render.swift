// Run from the project root with swift macos/Icon/render.swift
import AppKit

let folder = URL(fileURLWithPath: "target/Sezi.iconset")
try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
for points in [16, 32, 128, 256, 512] {
    for scale in [1, 2] {
        let size = points * scale
        let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: size, pixelsHigh: size,
                                      bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true,
                                      isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
        NSGraphicsContext.saveGraphicsState()
        let context = NSGraphicsContext(bitmapImageRep: bitmap)!
        NSGraphicsContext.current = context
        let factor = CGFloat(size) / 1024
        context.cgContext.scaleBy(x: factor, y: factor)
        let tile = NSBezierPath(roundedRect: NSRect(x: 100, y: 100, width: 824, height: 824),
                                xRadius: 190, yRadius: 190)
        let shadow = NSShadow()
        shadow.shadowOffset = NSSize(width: 0, height: -16)
        shadow.shadowBlurRadius = 29
        shadow.shadowColor = NSColor.black.withAlphaComponent(0.28)
        NSGraphicsContext.saveGraphicsState()
        shadow.set()
        NSColor.systemIndigo.setFill()
        tile.fill()
        NSGraphicsContext.restoreGraphicsState()
        NSGradient(colors: [
            NSColor(srgbRed: 0.24, green: 0.13, blue: 0.77, alpha: 1),
            NSColor(srgbRed: 0.47, green: 0.28, blue: 1, alpha: 1),
            NSColor(srgbRed: 0.86, green: 0.27, blue: 0.93, alpha: 1)
        ])!.draw(in: tile, angle: 52)
        NSColor.white.withAlphaComponent(0.32).setStroke()
        tile.lineWidth = 5
        tile.stroke()
        // A pair of offset waveform peaks around a continuous center stroke.
        for (i, span) in [(451,573),(466,687),(372,793),(272,752),(231,652),(337,558),(451,573)].enumerated() {
            let x = 512 + (i - 3) * 86
            let bar = NSBezierPath()
            bar.move(to: NSPoint(x: x, y: span.0))
            bar.line(to: NSPoint(x: x, y: span.1))
            bar.lineWidth = 55
            bar.lineCapStyle = .round
            NSColor.white.withAlphaComponent(i == 0 || i == 6 ? 0.68 : 1).setStroke()
            bar.stroke()
        }
        NSGraphicsContext.restoreGraphicsState()
        let suffix = scale == 1 ? "" : "@2x"
        try bitmap.representation(using: .png, properties: [:])!.write(
            to: folder.appendingPathComponent("icon_\(points)x\(points)\(suffix).png"))
    }
}
