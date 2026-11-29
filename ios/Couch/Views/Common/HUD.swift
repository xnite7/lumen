// A small box in the middle of the screen that says what just happened
// ("Removed from My List") with a symbol that moves, then goes away.

import SwiftUI

struct HUDMessage: Equatable {
    var symbol: String
    var text: String
    var stamp = Date()
}

enum HUD {
    @MainActor static func show(_ symbol: String, _ text: String) {
        Router.shared.hud = HUDMessage(symbol: symbol, text: text)
    }
}

struct HUDOverlay: View {
    @State private var router = Router.shared
    @State private var bounce = 0

    var body: some View {
        ZStack {
            if let m = router.hud {
                VStack(spacing: 12) {
                    Image(systemName: m.symbol)
                        .font(.system(size: 46, weight: .semibold))
                        .symbolEffect(.bounce, value: bounce)
                        .contentTransition(.symbolEffect(.replace))
                        .frame(height: 56)
                    Text(m.text).font(.subheadline.weight(.semibold)).multilineTextAlignment(.center).lineLimit(3)
                }
                .foregroundStyle(.white)
                .padding(20)
                .frame(width: 190)
                .frame(minHeight: 170)
                .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 26, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 26, style: .continuous).strokeBorder(.white.opacity(0.12), lineWidth: 0.5))
                .shadow(color: .black.opacity(0.4), radius: 24, y: 8)
                .transition(.scale(scale: 0.85).combined(with: .opacity))
                .id(m.stamp)
                .accessibilityAddTraits(.isStaticText)
                .task(id: m.stamp) {
                    try? await Task.sleep(for: .milliseconds(120))
                    bounce += 1
                    try? await Task.sleep(for: .seconds(1.5))
                    if router.hud?.stamp == m.stamp { withAnimation(.easeIn(duration: 0.2)) { router.hud = nil } }
                }
            }
        }
        .animation(.spring(duration: 0.3, bounce: 0.35), value: router.hud)
        .allowsHitTesting(false)
        .sensoryFeedback(.success, trigger: router.hud?.stamp)
    }
}
