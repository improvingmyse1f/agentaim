import AgentAimCore
import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

struct CustomTarget {
    private static let storageKey = "customTargetPNG"
    private static let side = 256

    let image: CGImage
    let mask: TargetMask
    let pngData: Data

    enum ImportError: LocalizedError {
        case invalidImage
        case invisibleTarget
        case encodingFailed

        var errorDescription: String? {
            switch self {
            case .invalidImage: "无法读取图片"
            case .invisibleTarget: "图片没有足够的不透明区域"
            case .encodingFailed: "无法保存头像靶"
            }
        }
    }

    static func read(from url: URL) throws -> CustomTarget {
        let sourceOptions = [kCGImageSourceShouldCache: false] as CFDictionary
        let thumbnailOptions = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: 512,
            kCGImageSourceShouldCacheImmediately: true
        ] as CFDictionary
        guard let source = CGImageSourceCreateWithURL(url as CFURL, sourceOptions),
              let decoded = CGImageSourceCreateThumbnailAtIndex(source, 0, thumbnailOptions),
              let originalContext = bitmap(width: decoded.width, height: decoded.height) else {
            throw ImportError.invalidImage
        }

        originalContext.draw(decoded, in: CGRect(x: 0, y: 0, width: decoded.width, height: decoded.height))
        guard let originalAlpha = alphaBytes(originalContext) else {
            throw ImportError.invalidImage
        }
        let isOpaque = originalAlpha.allSatisfy { $0 == 255 }
        // Transparent padding should not shrink the target or move its center.
        let artwork: CGImage
        if isOpaque {
            artwork = decoded
        } else {
            var left = decoded.width, right = -1, top = decoded.height, bottom = -1
            for i in originalAlpha.indices where originalAlpha[i] >= 128 {
                let (y, x) = i.quotientAndRemainder(dividingBy: decoded.width)
                left = min(left, x)
                right = max(right, x)
                top = min(top, y)
                bottom = max(bottom, y)
            }
            guard right >= left,
                  let cropped = decoded.cropping(to: CGRect(x: left, y: top, width: right - left + 1,
                                                           height: bottom - top + 1)) else {
                throw ImportError.invisibleTarget
            }
            artwork = cropped
        }
        guard let context = bitmap(width: side, height: side) else {
            throw ImportError.invalidImage
        }
        let bounds = CGRect(x: 0, y: 0, width: side, height: side)
        let horizontalScale = bounds.width / CGFloat(artwork.width)
        let verticalScale = bounds.height / CGFloat(artwork.height)
        let scale = isOpaque ? max(horizontalScale, verticalScale) : min(horizontalScale, verticalScale)
        let size = CGSize(width: CGFloat(artwork.width) * scale, height: CGFloat(artwork.height) * scale)
        let fitted = CGRect(x: (bounds.width - size.width) / 2, y: (bounds.height - size.height) / 2,
                            width: size.width, height: size.height)
        if isOpaque {
            context.addEllipse(in: bounds)
            context.clip()
        }
        context.interpolationQuality = .high
        context.draw(artwork, in: fitted)
        return try target(from: context)
    }

    static func load() -> CustomTarget? {
        guard let data = UserDefaults.standard.data(forKey: storageKey),
              let source = CGImageSourceCreateWithData(data as CFData, nil),
              let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
              properties[kCGImagePropertyPixelWidth] as? Int == side,
              properties[kCGImagePropertyPixelHeight] as? Int == side,
              let decoded = CGImageSourceCreateImageAtIndex(source, 0, nil),
              let context = bitmap(width: side, height: side) else { return nil }
        context.draw(decoded, in: CGRect(x: 0, y: 0, width: side, height: side))
        return try? target(from: context, pngData: data)
    }

    private static func encodePNG(_ image: CGImage) throws -> Data {
        let data = NSMutableData()
        guard let destination = CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil) else {
            throw ImportError.encodingFailed
        }
        CGImageDestinationAddImage(destination, image, nil)
        guard CGImageDestinationFinalize(destination) else { throw ImportError.encodingFailed }
        return data as Data
    }

    static func store(_ png: Data?) {
        if let png {
            UserDefaults.standard.set(png, forKey: storageKey)
        } else {
            UserDefaults.standard.removeObject(forKey: storageKey)
        }
    }

    private static func bitmap(width: Int, height: Int) -> CGContext? {
        CGContext(data: nil, width: width, height: height, bitsPerComponent: 8,
                  bytesPerRow: width * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.byteOrder32Big.rawValue)
    }

    private static func alphaBytes(_ context: CGContext) -> [UInt8]? {
        guard let data = context.data else { return nil }
        let bytes = data.assumingMemoryBound(to: UInt8.self)
        // The bitmap and its CGImage share top-to-bottom row order.
        return (0..<context.height).flatMap { y in
            (0..<context.width).map { x in bytes[y * context.bytesPerRow + x * 4 + 3] }
        }
    }

    private static func target(from context: CGContext, pngData: Data? = nil) throws -> CustomTarget {
        guard let image = context.makeImage(), let alpha = alphaBytes(context),
              let mask = TargetMask(side: side, alpha: alpha) else {
            throw ImportError.invisibleTarget
        }
        return CustomTarget(image: image, mask: mask, pngData: try pngData ?? encodePNG(image))
    }
}
