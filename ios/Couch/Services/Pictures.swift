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
