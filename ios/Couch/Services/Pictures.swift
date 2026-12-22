// Pictures, fast: every poster and backdrop is fetched once (kept on disk by
// the network cache), shrunk to about the size it's shown at off the main
// thread, and the decoded result kept in memory. Scrolling back to a row
// shows it at once instead of loading and decoding it again, and a 4K
// backdrop doesn't sit in memory at full size behind a small card.

import ImageIO
import SwiftUI
import UIKit

actor Pictures {
    static let shared = Pictures()

    private nonisolated(unsafe) static let kept: NSCache<NSString, UIImage> = {
        let c = NSCache<NSString, UIImage>()
        c.totalCostLimit = 160 << 20
        return c
    }()
    private var loading: [String: Task<UIImage?, Never>] = [:]

    private static func key(_ url: URL, _ px: Int) -> String { "\(px)|\(url.absoluteString)" }

    /// already decoded? (no waiting: for the first frame of a view)
    nonisolated static func ready(_ url: URL, _ px: Int) -> UIImage? { kept.object(forKey: key(url, px) as NSString) }

    nonisolated static func clear() { kept.removeAllObjects() }

    func image(_ url: URL, px: Int) async -> UIImage? {
        let k = Self.key(url, px)
        if let hit = Self.kept.object(forKey: k as NSString) { return hit }
        if let t = loading[k] { return await t.value }
        let t = Task<UIImage?, Never>.detached(priority: .userInitiated) {
            guard let (d, r) = try? await Net.session.data(from: url), (r as? HTTPURLResponse).map({ (200..<300).contains($0.statusCode) }) ?? true,
                  let src = CGImageSourceCreateWithData(d as CFData, [kCGImageSourceShouldCache: false] as CFDictionary) else { return nil }
            let opts: [CFString: Any] = [
                kCGImageSourceCreateThumbnailFromImageAlways: true,
                kCGImageSourceCreateThumbnailWithTransform: true,
                kCGImageSourceShouldCacheImmediately: true,
                kCGImageSourceThumbnailMaxPixelSize: px,
            ]
            guard let cg = CGImageSourceCreateThumbnailAtIndex(src, 0, opts as CFDictionary) else { return nil }
            let img = UIImage(cgImage: cg)
            Self.kept.setObject(img, forKey: k as NSString, cost: cg.bytesPerRow * cg.height)
            return img
        }
        loading[k] = t
        let img = await t.value
        loading[k] = nil
        return img
    }
}

/// Is this logo too dark to read on couch's black pages? (A black or
/// near-black wordmark, made for a light poster.) Worked out once per
/// picture from its solid pixels: mostly dark and mostly colourless means
/// yes, and it's then drawn in white instead.
enum LogoTone {
    private nonisolated(unsafe) static let known = NSCache<UIImage, NSNumber>()

    private static let lightInk = NSCache<UIImage, NSNumber>()

    /// Estimate legibility against the darkened foot of the Home artwork.
    /// Weight by coverage so thin lettering counts but faint shadows don't.
    static func needsLightInk(_ image: UIImage) -> Bool {
        if let cached = lightInk.object(forKey: image) { return cached.boolValue }
        guard let cg = image.cgImage, let space = CGColorSpace(name: CGColorSpace.sRGB) else { return dark(image) }
        let width = 160, height = 48
        var pixels = [UInt8](repeating: 0, count: width * height * 4)
        let rendered = pixels.withUnsafeMutableBytes { buffer -> Bool in
            guard let ctx = CGContext(data: buffer.baseAddress, width: width, height: height,
                                      bitsPerComponent: 8, bytesPerRow: 4 * width, space: space,
                                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.byteOrder32Big.rawValue)
            else { return false }
            ctx.interpolationQuality = .medium
            ctx.draw(cg, in: CGRect(x: 0, y: 0, width: width, height: height))
            return true
        }
        guard rendered else { return dark(image) }
        func linear(_ channel: UInt8, _ alpha: Double) -> Double {
            let s = min(1, Double(channel) / alpha)
            return s <= 0.04045 ? s / 12.92 : pow((s + 0.055) / 1.055, 2.4)
        }
        var total = 0.0, low = 0.0, bright = 0.0
        for i in stride(from: 0, to: pixels.count, by: 4) {
            let alpha = Double(pixels[i + 3])
            guard alpha >= 64 else { continue }
            let luminance = 0.2126 * linear(pixels[i], alpha)
                + 0.7152 * linear(pixels[i + 1], alpha)
                + 0.0722 * linear(pixels[i + 2], alpha)
            let contrast = (luminance + 0.05) / (0.03 + 0.05)
            total += alpha
            if contrast < 3 { low += alpha }
            if contrast >= 4.5 { bright += alpha }
        }
        // Preserve bright details on outlined or multicolored marks.
        let tint = total > 0 && low > total * 0.8 && bright < total * 0.08
        lightInk.setObject(NSNumber(value: tint), forKey: image)
        return tint
    }

    static func dark(_ img: UIImage) -> Bool {
        if let k = known.object(forKey: img) { return k.boolValue }
        let side = 40
        var px = [UInt8](repeating: 0, count: side * side * 4)
        var dark = false
        if let cg = img.cgImage,
           let ctx = CGContext(data: &px, width: side, height: side, bitsPerComponent: 8, bytesPerRow: side * 4, space: CGColorSpaceCreateDeviceRGB(),
                               bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) {
            ctx.interpolationQuality = .medium
            ctx.draw(cg, in: CGRect(x: 0, y: 0, width: side, height: side))
            var solid = 0.0, lum = 0.0, darkish = 0.0, bright = 0.0
            for i in stride(from: 0, to: px.count, by: 4) {
                let a = Double(px[i + 3]) / 255
                guard a > 0.35 else { continue }
                // (un-premultiply, then how light it looks)
                let l = (0.2126 * Double(px[i]) + 0.7152 * Double(px[i + 1]) + 0.0722 * Double(px[i + 2])) / 255 / a
                solid += 1
                lum += l
                if l < 0.2 { darkish += 1 }
                if l > 0.55 { bright += 1 }
            }
            // most of what's there is dark, and hardly any of it is light (so a white logo with a black outline stays as it is)
            if solid > 20 { dark = lum / solid < 0.24 && darkish / solid > 0.7 && bright / solid < 0.08 }
        }
        known.setObject(NSNumber(value: dark), forKey: img)
        return dark
    }
}

/// A logo without the empty margin its file came with (so it lines up with what's beside it).
enum LogoTrim {
    private nonisolated(unsafe) static let known = NSCache<UIImage, UIImage>()

    static func cut(_ img: UIImage) -> UIImage {
        if let k = known.object(forKey: img) { return k }
        var out = img
        if let cg = img.cgImage, cg.width > 4, cg.height > 4, cg.width * cg.height <= 1_200_000 {
            let w = cg.width, h = cg.height
            var px = [UInt8](repeating: 0, count: w * h * 4)
            if let ctx = CGContext(data: &px, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: CGColorSpaceCreateDeviceRGB(),
                                   bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) {
                ctx.draw(cg, in: CGRect(x: 0, y: 0, width: w, height: h))
                var x0 = w, x1 = -1, y0 = h, y1 = -1
                for y in 0..<h {
                    let row = y * w * 4
                    for x in 0..<w where px[row + x * 4 + 3] > 20 {
                        if x < x0 { x0 = x }
                        if x > x1 { x1 = x }
                        if y < y0 { y0 = y }
                        if y > y1 { y1 = y }
                    }
                }
                // (the bitmap's rows run top to bottom, as the image's do)
                if x1 > x0, y1 > y0, (x0 > 1 || y0 > 1 || x1 < w - 2 || y1 < h - 2),
                   let part = cg.cropping(to: CGRect(x: x0, y: y0, width: x1 - x0 + 1, height: y1 - y0 + 1)) {
                    out = UIImage(cgImage: part, scale: img.scale, orientation: img.imageOrientation)
                }
            }
        }
        known.setObject(out, forKey: img)
        return out
    }
}

extension Image {
    /// a title's logo, turned white when it's one of the dark ones
    @ViewBuilder static func logo(_ whole: UIImage) -> some View {
        let img = LogoTrim.cut(whole)
        if LogoTone.dark(img) {
            Image(uiImage: img).renderingMode(.template).resizable().foregroundStyle(.white)
        } else {
            Image(uiImage: img).resizable()
        }
    }
}

/// One picture from the web (nil while it loads, `failed` when it can't be had).
struct Pic<Content: View>: View {
    let url: URL?
    /// the longest side it's kept at, in pixels
    var px: Int = 900
    @ViewBuilder var content: (UIImage?, Bool) -> Content
    @State private var image: UIImage?
    @State private var failed = false

    var body: some View {
        let now = image ?? url.flatMap { Pictures.ready($0, px) }
        content(now, failed)
            .task(id: url) {
                failed = false
                guard let url else {
                    image = nil
                    return
                }
                if let hit = Pictures.ready(url, px) {
                    image = hit
                    return
                }
                image = nil
                let got = await Pictures.shared.image(url, px: px)
                if Task.isCancelled { return }
                if let got {
                    withAnimation(.easeOut(duration: 0.2)) { image = got }
                } else {
                    failed = true
                }
            }
    }
}
