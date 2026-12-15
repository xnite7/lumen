// Closing a title's page the way Netflix does: the page lets go of the screen,
// sinks a little, shrinks and melts away, while the screen behind (already
// there) comes into focus. The page is popped at once and a picture of it
// does the leaving, over everything.

import SwiftUI
import UIKit

@MainActor @Observable
final class CloseFX {
    static let shared = CloseFX()
    var picture: UIImage?
    var t: CGFloat = 0

    /// take a picture of the screen as it is now (call this, then pop without animation)
    func begin() {
        guard let w = UIApplication.shared.connectedScenes.compactMap({ ($0 as? UIWindowScene)?.keyWindow }).first else { return }
        let r = UIGraphicsImageRenderer(bounds: w.bounds)
        picture = r.image { _ in w.drawHierarchy(in: w.bounds, afterScreenUpdates: false) }
        t = 0
    }

    func run() {
        guard picture != nil else { return }
        withAnimation(.timingCurve(0.4, 0, 0.6, 1, duration: 0.36)) { t = 1 }
        Task { @MainActor in
            try? await Task.sleep(for: .milliseconds(380))
            picture = nil
            t = 0
        }
    }
}

/// The leaving page, over the whole app.
struct CloseFXLayer: View {
    @State private var fx = CloseFX.shared

    var body: some View {
        if let p = fx.picture {
            Image(uiImage: p)
                .resizable()
                .clipShape(RoundedRectangle(cornerRadius: 38 * min(1, fx.t * 3), style: .continuous))
                .scaleEffect(1 - 0.1 * fx.t)
                .offset(y: 70 * fx.t)
                .blur(radius: 16 * fx.t)
                .brightness(-0.25 * fx.t)
                .opacity(Double(1 - fx.t * fx.t))
                .ignoresSafeArea()
                .allowsHitTesting(false)
                .accessibilityHidden(true)
        }
    }
}
