// Christmas in couch: the gift that opens as it starts (Views/Common/GiftIntro.swift), a little snow at the very
// top of Home, and the icon in its Santa hat. It comes and goes by the phone's own calendar. The computer's side
// is desktop/src/season.rs: keep the days the same.

import SwiftUI
import UIKit

@MainActor enum Season {
    /// 15 December to 2 January
    static let christmas: Bool = {
        #if DEBUG
        let a = ProcessInfo.processInfo.arguments
        if a.contains("-christmas") { return true }
        #endif
        let c = Calendar(identifier: .gregorian).dateComponents([.month, .day], from: .now)
        return during(month: c.month ?? 0, day: c.day ?? 0)
    }()
    nonisolated static func during(month: Int, day: Int) -> Bool { (month == 12 && day >= 15) || (month == 1 && day <= 2) }

    static let icon = "IconChristmas"

    /// The icon puts its hat on, and takes it off again after the holidays (back to the one you had).
    /// Once a season: change it by hand and it stays how you like it. (iOS says so itself each time.)
    static func dress() async {
        let app = UIApplication.shared, d = UserDefaults.standard, a = ProcessInfo.processInfo.arguments
        guard app.supportsAlternateIcons, !a.contains("-demo"), !a.contains("-pretend"), !a.contains("-open") else { return }
        if christmas {
            let c = Calendar(identifier: .gregorian).dateComponents([.year, .month], from: .now)
            let year = (c.year ?? 0) - (c.month == 1 ? 1 : 0)
            guard d.integer(forKey: "season.icon.year") != year, app.alternateIconName != icon else { return }
            let before = app.alternateIconName ?? ""
            guard (try? await app.setAlternateIconName(icon)) != nil else { return }
            d.set(before, forKey: "season.icon.before")
            d.set(year, forKey: "season.icon.year")
        } else if app.alternateIconName == icon {
            let before = d.string(forKey: "season.icon.before") ?? ""
            try? await app.setAlternateIconName(before.isEmpty ? nil : before)
        }
    }
}

/// Couch's logo at Christmas: the bauble out of the gift, hanging in the bar where the mark goes. It sways a little while
/// the snow falls, swings when it lands, and when you tap it.
struct HangingMark: View {
    var on: Bool
    @Environment(\.accessibilityReduceMotion) private var still
    @State private var pushes: [Push] = []
    @State private var taps = 0

    /// how wide the ball is, how far its middle is below the bar's, and how far up the thread goes before it's gone
    static let ball: CGFloat = 36, down: CGFloat = 4
    private static let thread: CGFloat = 46
    private struct Push { let at: Date, far: Double }

    var body: some View {
        let d = Self.ball
        // (the picture is the ball with its ring on top: 1.029 balls wide, 1.203 tall, its middle 0.683 down)
        let tall = d * 1.203, middle = d * 0.683
        TimelineView(.animation(minimumInterval: 1 / 60, paused: still || !on)) { tl in
            VStack(spacing: -1) {
                LinearGradient(colors: [Self.gold.opacity(0), Self.gold.opacity(0.9)], startPoint: .top, endPoint: .bottom)
                    .frame(width: 1, height: Self.thread)
                Image("HangBauble").resizable().frame(width: d * 1.029, height: tall)
            }
            .rotationEffect(.degrees(still ? 0 : angle(tl.date)), anchor: .top)
            .offset(y: -(Self.thread - 1 + middle) + 22 + Self.down)
        }
        .frame(width: d, height: 44, alignment: .top)
        .contentShape(Rectangle())
        .onTapGesture {
            push(taps % 2 == 0 ? 5 : -5)
            taps += 1
        }
        .sensoryFeedback(.impact(weight: .light, intensity: 0.6), trigger: taps)
        .onChange(of: LandingState.shared.markIn) { _, there in
            // (it came in from the right)
            if there { push(7.5) }
        }
        .accessibilityHidden(true)
    }

    private static let gold = Color(red: 0.80, green: 0.66, blue: 0.45)

    private func push(_ far: Double) {
        let now = Date.now
        pushes = pushes.filter { now.timeIntervalSince($0.at) < 14 }.suffix(3) + [Push(at: now, far: far)]
    }
    /// To the left is more than 0. A pendulum with a little friction for each push, and the air.
    private func angle(_ now: Date) -> Double {
        let t = now.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 86_400)
        var a = 1.0 * sin(t * 0.83) + 0.6 * sin(t * 1.37 + 1)
        for p in pushes {
            let s = max(0, now.timeIntervalSince(p.at))
            a += p.far * exp(-0.36 * s) * sin(4.83 * s)
        }
        return min(12, max(-12, a))
    }
}

/// A few flakes at the very top of Home: small, soft, slow, and gone before they reach anything.
struct Snow: View {
    /// (nothing's drawn for it while you're further down, or somewhere else)
    var on: Bool
    @Environment(\.accessibilityReduceMotion) private var still
    static let fall: CGFloat = 170

    var body: some View {
        if !still {
            TimelineView(.animation(minimumInterval: 1 / 30, paused: !on)) { tl in
                let t = tl.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 86_400)
                Canvas { g, size in Self.draw(&g, size, t) }
            }
            .frame(height: Self.fall)
            .frame(maxWidth: .infinity)
            .opacity(on ? 1 : 0)
            .animation(.easeInOut(duration: 0.5), value: on)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
        }
    }

    private static func draw(_ g: inout GraphicsContext, _ size: CGSize, _ t: Double) {
        let n = min(46, max(15, Int(size.width / 24)))
        for i in 0..<n {
            let r = { (k: Double) -> Double in
                let v = sin(Double(i) * 12.9898 + k * 78.233) * 43758.547
                return v - v.rounded(.down)
            }
            // near ones are bigger, softer and quicker; most are far
            let near = pow(r(1), 3)
            let life = (Double(fall) + 12) / (9 + 7 * r(2) + 11 * near)
            let at = t / life + r(3)
            let turn = at.rounded(.down), u = at - turn
            // (another place across the top each time round)
            let place = Double(i) * 0.618034 + turn * 0.381966 + r(4) * 0.07
            let x = (place - place.rounded(.down)) * (Double(size.width) + 40) - 20
                + sin(t * (0.35 + 0.4 * r(5)) + r(6) * 6.3) * (4 + 7 * r(7)) + sin(t * 0.13) * 14 * (0.4 + near)
            let y = -8 + u * (Double(fall) + 12)
            let gone = step(0, 0.12, u) * (1 - step(0.35, 1, u))
            let a = (1 - 0.45 * near) * (0.6 + 0.4 * r(8)) * gone * 0.9
            guard a > 0.01 else { continue }
            let d = 1.7 + 1.0 * r(9) + 2.4 * near + 1.4 + 2.6 * near
            let box = CGRect(x: x - d, y: y - d, width: d * 2, height: d * 2)
            let light = Gradient(stops: [.init(color: .white.opacity(a), location: 0), .init(color: .white.opacity(a * 0.55), location: 0.35), .init(color: .white.opacity(0), location: 1)])
            g.fill(Path(ellipseIn: box), with: .radialGradient(light, center: CGPoint(x: x, y: y), startRadius: 0, endRadius: d))
        }
    }
    private static func step(_ a: Double, _ b: Double, _ x: Double) -> Double {
        let u = min(1, max(0, (x - a) / (b - a)))
        return u * u * (3 - 2 * u)
    }
}
