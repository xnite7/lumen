// The loading couch: the same wobbling couch the PC app shows while a film
// loads. One sheet of frames (11 across, 121 in all, 50 a second), cut up
// once and played on a loop.

import SwiftUI
import UIKit

enum Wobble {
    static let frames: [UIImage] = {
        guard let sheet = UIImage(named: "Wobble")?.cgImage else { return [] }
        let cols = 11, count = 121
        let w = sheet.width / cols, h = sheet.height / 11
        return (0..<count).compactMap { i in
            sheet.cropping(to: CGRect(x: (i % cols) * w, y: (i / cols) * h, width: w, height: h)).map { UIImage(cgImage: $0, scale: 2, orientation: .up) }
        }
    }()
    static let seconds = 2.42
    /// (the frames are 223 × 160)
    static let shape: CGFloat = 223.0 / 160.0
}

/// For UIKit (the player): starts and stops like an activity indicator.
final class CouchLoaderView: UIImageView {
    init() {
        super.init(frame: .zero)
        contentMode = .scaleAspectFit
        animationImages = Wobble.frames
        animationDuration = Wobble.seconds
        image = Wobble.frames.first
        isHidden = true
        isUserInteractionEnabled = false
    }
    required init?(coder: NSCoder) { fatalError() }

    func start() {
        isHidden = false
        if !isAnimating { startAnimating() }
    }
    func stop() {
        stopAnimating()
        isHidden = true
    }
    // (UIKit stops image animations when the view leaves the window: pick it up again)
    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window != nil, !isHidden, !isAnimating { startAnimating() }
    }
}

/// For SwiftUI: where a page or a stream is loading.
struct CouchLoader: View {
    var width: CGFloat = 84
    var body: some View {
        Spin().frame(width: width, height: width / Wobble.shape).accessibilityLabel("Loading")
    }
    private struct Spin: UIViewRepresentable {
        func makeUIView(context: Context) -> CouchLoaderView {
            let v = CouchLoaderView()
            v.setContentHuggingPriority(.defaultLow, for: .horizontal)
            v.setContentHuggingPriority(.defaultLow, for: .vertical)
            v.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
            v.setContentCompressionResistancePriority(.defaultLow, for: .vertical)
            v.start()
            return v
        }
        func updateUIView(_ v: CouchLoaderView, context: Context) { v.start() }
    }
}
