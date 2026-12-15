// A fine film grain, like the PC app's: light and dark specks, one per screen
// pixel, laid over big pictures so they feel less flat (and dark gradients don't band).

import SwiftUI
import UIKit

struct Grain: View {
    var amount: Double = 1

    var body: some View {
        Rectangle()
            .fill(ImagePaint(image: Image(uiImage: Self.tile), scale: 1 / UIScreen.main.scale))
            .opacity(amount)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }

    /// a 256×256 tile of specks, made once
    static let tile: UIImage = {
        let n = 256
        var px = [UInt8](repeating: 0, count: n * n * 4)
        var v: UInt32 = 0x9E37_79B9
        for i in 0..<(n * n) {
            v ^= v << 13; v ^= v >> 17; v ^= v << 5
            let r = Int(v & 0xff)
            // half light, half dark, faint (premultiplied)
            let a = UInt8(r < 128 ? 10 + r % 6 : 14 + r % 6)
            let c: UInt8 = r < 128 ? a : 0
            px[i * 4] = c; px[i * 4 + 1] = c; px[i * 4 + 2] = c; px[i * 4 + 3] = a
        }
        let ctx = CGContext(data: &px, width: n, height: n, bitsPerComponent: 8, bytesPerRow: n * 4,
                            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        guard let cg = ctx?.makeImage() else { return UIImage() }
        return UIImage(cgImage: cg)
    }()
}
