import AppKit
import QuartzCore

/// Small immutable textures. No per-shot rasterization or desktop sampling.
enum RangeArtwork {
    static let ink = NSColor(srgbRed: 0.042, green: 0.063, blue: 0.094, alpha: 1)
    static let ground = NSColor(srgbRed: 0.102, green: 0.125, blue: 0.16, alpha: 1)
    static let mint = NSColor(srgbRed: 0.35, green: 1, blue: 0.83, alpha: 1)
    static let coral = NSColor(srgbRed: 1, green: 0.25, blue: 0.21, alpha: 1)
    static let aqua = NSColor(srgbRed: 0.03, green: 0.82, blue: 0.96, alpha: 1)
    static let amber = NSColor(srgbRed: 1, green: 0.68, blue: 0.29, alpha: 1)
    static let sightSide: CGFloat = 32
    static let markerSide: CGFloat = 36

    static func image(_ side: CGFloat, scale: CGFloat, draw: (CGContext) -> Void) -> CGImage? {
        makeImage(pixelSize: CGSize(width: side, height: side), scale: scale) { ctx in
            ctx.translateBy(x: side / 2, y: side / 2)
            draw(ctx)
        }
    }

    static func circle(_ radius: CGFloat) -> CGRect {
        CGRect(x: -radius, y: -radius, width: radius * 2, height: radius * 2)
    }

    /// Both contrast edges are inside the actual hit circle. No specular hotspot or glow.
    static func target(scale: CGFloat, cool: Bool) -> CGImage? {
        image(96, scale: scale) { ctx in
            let color = cool ? aqua : coral
            for (radius, fill) in [(48.0, ink), (44.5, NSColor.white), (42.0, color)] {
                ctx.setFillColor(fill.cgColor)
                ctx.fillEllipse(in: circle(radius))
            }
            ctx.setFillColor(ink.withAlphaComponent(0.28).cgColor)
            ctx.fillEllipse(in: circle(8))
        }
    }

    static func sight(scale: CGFloat, dot: Bool, size: CGFloat) -> CGImage? {
        image(sightSide, scale: scale) { ctx in
            let factor = min(size, dot ? 4 : 1.75)
            ctx.scaleBy(x: factor, y: factor)
            if dot {
                ctx.setFillColor(ink.cgColor)
                ctx.fillEllipse(in: circle(3.25))
                ctx.setFillColor(NSColor.white.cgColor)
                ctx.fillEllipse(in: circle(2))
                return
            }
            for _ in 0..<4 {
                ctx.setFillColor(ink.cgColor)
                ctx.fill(CGRect(x: 2, y: -2, width: 7, height: 4))
                ctx.setFillColor(NSColor.white.cgColor)
                ctx.fill(CGRect(x: 3, y: -1, width: 5, height: 2))
                ctx.rotate(by: .pi / 2)
            }
        }
    }

    /// Hits leave a broken circle at the precise click. A miss has four diagonal strokes.
    static func marker(scale: CGFloat, hit: Bool) -> CGImage? {
        image(markerSide, scale: scale) { ctx in
            ctx.setLineCap(.round)
            for _ in 0..<4 {
                let path = CGMutablePath()
                if hit {
                    path.addArc(center: .zero, radius: 13, startAngle: 0.31, endAngle: 1.26, clockwise: false)
                } else {
                    path.move(to: CGPoint(x: 5, y: 5))
                    path.addLine(to: CGPoint(x: 9, y: 9))
                }
                for (width, color) in [(3.5, ink.withAlphaComponent(0.86)), (1.8, hit ? mint : amber)] {
                    ctx.addPath(path)
                    ctx.setStrokeColor(color.cgColor)
                    ctx.setLineWidth(width)
                    ctx.strokePath()
                }
                ctx.rotate(by: .pi / 2)
            }
        }
    }

    static func progressPath(center: CGPoint, fraction: CGFloat = 1) -> CGPath {
        let path = CGMutablePath()
        path.addArc(center: center, radius: 25, startAngle: .pi / 2,
                    endAngle: .pi / 2 - fraction * 2 * .pi, clockwise: true)
        return path
    }

    /// 56 pt face in an 80 pt transparent canvas. The shadow is baked into this image once.
    static func dwell(scale: CGFloat, previewProgress: CGFloat = 0) -> CGImage? {
        image(80, scale: scale) { ctx in
            ctx.saveGState()
            ctx.setShadow(offset: CGSize(width: 0, height: -2), blur: 6,
                          color: NSColor.black.withAlphaComponent(0.34).cgColor)
            ctx.setFillColor(ink.withAlphaComponent(0.94).cgColor)
            ctx.fillEllipse(in: circle(28))
            ctx.restoreGState()
            ctx.setStrokeColor(NSColor.white.withAlphaComponent(0.34).cgColor)
            ctx.setLineWidth(1)
            ctx.strokeEllipse(in: circle(27.5))
            ctx.setStrokeColor(NSColor.white.withAlphaComponent(0.21).cgColor)
            ctx.setLineWidth(3)
            ctx.strokeEllipse(in: circle(25))
            ctx.setLineCap(.round)
            ctx.setStrokeColor(NSColor.white.cgColor)
            ctx.setLineWidth(2)
            for _ in 0..<4 {
                ctx.addArc(center: .zero, radius: 10, startAngle: 0.35, endAngle: 1.22, clockwise: false)
                ctx.strokePath()
                ctx.rotate(by: .pi / 2)
            }
            ctx.setFillColor(coral.cgColor)
            ctx.fillEllipse(in: circle(3.5))
            if previewProgress > 0 {
                ctx.addPath(progressPath(center: .zero, fraction: previewProgress))
                ctx.setStrokeColor(mint.cgColor)
                ctx.setLineWidth(3)
                ctx.strokePath()
            }
        }
    }
}

/// Reused across rounds and all target slots until the display scale changes.
struct RangeTextures {
    let scale: CGFloat
    let warm, cool, cross, dot, hit, miss: CGImage?

    init(scale: CGFloat, sightScale: CGFloat) {
        self.scale = scale
        warm = RangeArtwork.target(scale: scale, cool: false)
        cool = RangeArtwork.target(scale: scale, cool: true)
        cross = RangeArtwork.sight(scale: scale, dot: false, size: sightScale)
        dot = RangeArtwork.sight(scale: scale, dot: true, size: sightScale)
        hit = RangeArtwork.marker(scale: scale, hit: true)
        miss = RangeArtwork.marker(scale: scale, hit: false)
    }
}

struct RangeStyle: Equatable {
    var dot = false
    var cool = false
    var solid = false

    static func load() -> Self {
        let defaults = UserDefaults.standard
        return Self(dot: defaults.bool(forKey: "range.dot"), cool: defaults.bool(forKey: "range.cool"),
                    solid: defaults.bool(forKey: "range.solid"))
    }

    func save() {
        let defaults = UserDefaults.standard
        defaults.set(dot, forKey: "range.dot")
        defaults.set(cool, forKey: "range.cool")
        defaults.set(solid, forKey: "range.solid")
    }
}
