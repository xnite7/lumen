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

/// A cinema projector's beam: a cone of light from the top of the screen
/// with dust drifting through it. Home shows it as you pull down.
struct ProjectorBeam: View {
    /// 0…1: how far the pull has gone
    var strength: Double
    @Environment(\.accessibilityReduceMotion) private var still

    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 30, paused: strength <= 0.01 || still)) { tl in
            Canvas { ctx, size in
                let t = tl.date.timeIntervalSinceReferenceDate
                let top = CGPoint(x: size.width / 2, y: -30)
                // the cone
                var cone = Path()
                cone.move(to: CGPoint(x: top.x - 10, y: top.y))
                cone.addLine(to: CGPoint(x: top.x + 10, y: top.y))
                cone.addLine(to: CGPoint(x: size.width * 1.15, y: size.height))
                cone.addLine(to: CGPoint(x: -size.width * 0.15, y: size.height))
                cone.closeSubpath()
                let flicker = 0.9 + 0.1 * sin(t * 23) * sin(t * 7.3)
                ctx.fill(cone, with: .linearGradient(Gradient(colors: [Color(red: 1, green: 0.95, blue: 0.82).opacity(0.55 * strength * flicker), Color(red: 1, green: 0.9, blue: 0.7).opacity(0.0)]),
                                                     startPoint: top, endPoint: CGPoint(x: top.x, y: size.height)))
                // a few brighter rays inside it
                for i in 0..<5 {
                    let a = (Double(i) - 2) * 0.16 + sin(t * 0.6 + Double(i)) * 0.02
                    var ray = Path()
                    ray.move(to: top)
                    ray.addLine(to: CGPoint(x: top.x + tan(a - 0.025) * size.height, y: size.height))
                    ray.addLine(to: CGPoint(x: top.x + tan(a + 0.025) * size.height, y: size.height))
                    ray.closeSubpath()
                    ctx.fill(ray, with: .linearGradient(Gradient(colors: [Color.white.opacity(0.16 * strength), .clear]), startPoint: top, endPoint: CGPoint(x: top.x, y: size.height)))
                }
                // dust: the same motes every frame, drifting (lit only inside the cone)
                for i in 0..<46 {
                    let s = Double(i)
                    let fy = (s * 0.137 + t * (0.012 + 0.004 * sin(s))).truncatingRemainder(dividingBy: 1)
                    let spread = (sin(s * 12.9898) * 0.5) * (0.25 + fy) // wider further down
                    let x = top.x + spread * size.width + sin(t * 0.5 + s) * 6
                    let y = fy * size.height
                    let r = 0.8 + (sin(s * 3.1) + 1) * 0.9
                    let twinkle = 0.35 + 0.65 * abs(sin(t * (0.7 + s.truncatingRemainder(dividingBy: 3) * 0.3) + s))
                    ctx.fill(Path(ellipseIn: CGRect(x: x - r, y: y - r, width: r * 2, height: r * 2)),
                             with: .color(Color(red: 1, green: 0.96, blue: 0.86).opacity(0.75 * strength * twinkle * (1 - fy * 0.6))))
                }
            }
        }
        .blur(radius: 0.6)
        .blendMode(.plusLighter)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/// The projector's beam as a looping film (made for couch), laid over the
/// page so only its light shows; the drawn beam stands in if the film isn't there.
struct BeamLoop: View {
    var strength: Double
    @State private var playing = false
    @Environment(\.accessibilityReduceMotion) private var still
    private static let film = Bundle.main.url(forResource: "beam", withExtension: "mp4")

    var body: some View {
        Group {
            if let u = Self.film, !still {
                // (kept alive at zero so it's already rolling when you pull)
                LoopingVideo(url: u, active: strength > 0.01, playing: $playing)
                    .mask(LinearGradient(stops: [.init(color: .black, location: 0), .init(color: .black, location: 0.6), .init(color: .clear, location: 1)],
                                         startPoint: .top, endPoint: .bottom))
                    .blendMode(.screen)
                    .opacity(playing ? strength : 0)
            } else {
                ProjectorBeam(strength: strength)
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}
