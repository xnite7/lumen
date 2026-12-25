// The launch at Christmas: a real-looking present rattles, its lid comes off, and a glass bauble with couch printed on
// it is pulled up out of the tissue paper by its thread, then flies to Home's top bar, to hang there (HangingMark).
// The box is a film (gift.mp4, drawn by scripts/gift, with its sound in it); from the moment the bauble hangs still in the
// air it's the app's own picture, laid exactly over the film's.

import AVFoundation
import SwiftUI

struct GiftIntro: View {
    var done: () -> Void
    @State private var player = AVPlayer()
    @State private var over = false

    // seconds into the film: the bauble is up and still; it's gone from the film; the box has gone dark
    private static let up = 142.0 / 60, letGo = 145.0 / 60, dark = 172.0 / 60, flight = 0.84
    /// where the bauble is in the film then (its ball, and the ring on top), as shares of the picture
    /// (desktop/assets/brand/gift-at.txt has the same)
    static let whole = CGRect(x: 0.36019, y: 0.12685, width: 0.27870, height: 0.32963)
    /// (its last bell rings on after the app has taken over)
    private static var ringing: AVPlayer?

    static var film: URL? { Bundle.main.url(forResource: "gift", withExtension: "mp4") }

    var body: some View {
        GeometryReader { g in
            let side = min(g.size.width * 1.15, g.size.height * 0.8, 720)
            let box = CGRect(x: (g.size.width - side) / 2, y: (g.size.height - side) / 2, width: side, height: side)
            TimelineView(.animation(paused: over)) { _ in
                let t = player.currentTime().seconds
                ZStack(alignment: .topLeading) {
                    Color.black.opacity(1 - Self.step(Self.dark - 0.06, Self.dark + 0.42, t))
                    Film(player: player)
                        .frame(width: side, height: side)
                        .offset(x: box.minX, y: box.minY)
                        .opacity(t < Self.dark - 0.02 ? 1 : 0)
                    if t >= Self.up {
                        let u = (t - Self.letGo) / Self.flight
                        let b = Self.ball(t, box: box), tall = b.width * Self.whole.height / Self.whole.width
                        // (the one that hangs there has come up under it by the time it goes)
                        Image("GiftBauble").resizable()
                            .frame(width: b.width, height: tall)
                            .offset(x: b.minX, y: b.maxY - tall)
                            .opacity(1 - Self.step(0.90, 1, u))
                    }
                }
            }
        }
        .ignoresSafeArea()
        .allowsHitTesting(!over)
        .accessibilityHidden(true)
        .task { await open() }
    }

    /// Where the ball is, from the air over the box to the corner: up first, then across.
    private static func ball(_ t: Double, box: CGRect) -> CGRect {
        let u = min(1, max(0, (t - letGo) / flight))
        let d = whole.width * box.width
        let a = CGRect(x: box.minX + whole.minX * box.width, y: box.minY + whole.maxY * box.height - d, width: d, height: d)
        let b = Landing.mark ?? CGRect(x: 18, y: Screen.top + 8, width: HangingMark.ball, height: HangingMark.ball)
        let ease = { (u: Double) -> CGFloat in CGFloat(u * u * u * (u * (u * 6 - 15) + 10)) }
        let ex = ease(pow(u, 1.18)), ey = ease(pow(u, 0.98))
        let w = a.width + (b.width - a.width) * ex
        let x = a.midX + (b.midX - a.midX) * ex, y = a.midY + (b.midY - a.midY) * ey
        return CGRect(x: x - w / 2, y: y - w / 2, width: w, height: w)
    }

    static func step(_ a: Double, _ b: Double, _ x: Double) -> Double {
        let u = min(1, max(0, (x - a) / (b - a)))
        return u * u * (3 - 2 * u)
    }

    private func open() async {
        if let u = Self.film {
            let quiet = !Prefs.introSound || AVAudioSession.sharedInstance().isOtherAudioPlaying
            if !quiet { try? AVAudioSession.sharedInstance().setCategory(.ambient, options: [.mixWithOthers]) }
            player.isMuted = quiet
            player.volume = 0.8
            player.actionAtItemEnd = .pause
            player.replaceCurrentItem(with: AVPlayerItem(url: u))
            player.play()
            #if DEBUG
            // (held at one moment, for the pictures GitHub's Macs take of it: everything goes by the film's own clock)
            let a = ProcessInfo.processInfo.arguments
            if let i = a.firstIndex(of: "-holdGift"), i + 1 < a.count, let s = Double(a[i + 1]) {
                player.rate = 0.05
                await player.seek(to: CMTime(seconds: s, preferredTimescale: 600), toleranceBefore: .zero, toleranceAfter: .zero)
                player.rate = 0
            }
            #endif
            // (a film that won't start never keeps anyone out)
            let asked = Date.now
            while player.currentTime().seconds < 0.05, Date.now.timeIntervalSince(asked) < 2.5 { try? await Task.sleep(for: .milliseconds(15)) }
            if player.currentTime().seconds >= 0.05 {
                await reach(Self.dark - 0.30)
                withAnimation(.spring(duration: 0.75, bounce: 0.08)) { LandingState.shared.landed = true }
                await reach(Self.letGo + Self.flight * 0.9)
                withAnimation(.linear(duration: 0.07)) { LandingState.shared.markIn = true }
                await reach(Self.letGo + Self.flight)
            }
        }
        LandingState.shared.landed = true
        LandingState.shared.markIn = true
        over = true
        Self.ringing = player
        done()
        Task { @MainActor in
            try? await Task.sleep(for: .seconds(2))
            Self.ringing = nil
        }
    }

    private func reach(_ s: Double) async {
        let asked = Date.now
        while player.currentTime().seconds < s, Date.now.timeIntervalSince(asked) < (player.rate < 0.5 ? 60 : 6) { try? await Task.sleep(for: .milliseconds(8)) }
    }

    private struct Film: UIViewRepresentable {
        let player: AVPlayer
        final class V: UIView { override class var layerClass: AnyClass { AVPlayerLayer.self } }
        func makeUIView(context: Context) -> V {
            let v = V()
            (v.layer as? AVPlayerLayer)?.player = player
            (v.layer as? AVPlayerLayer)?.videoGravity = .resizeAspect
            return v
        }
        func updateUIView(_ v: V, context: Context) {}
    }
}
