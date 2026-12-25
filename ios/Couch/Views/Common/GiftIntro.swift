// The launch at Christmas: a real-looking present rattles, its lid comes off, couch pops up out of the tissue paper
// and flies to its place in Home's top bar. The box is a film (gift.mp4, drawn by scripts/gift, with its sound in
// it); from the moment couch hangs still in the air it's the app's own picture, laid exactly over the film's.

import AVFoundation
import SwiftUI

struct GiftIntro: View {
    var done: () -> Void
    @State private var player = AVPlayer()
    @State private var over = false

    // seconds into the film: couch is up and still; it's gone from the film; the box has gone dark
    private static let up = 134.0 / 60, letGo = 137.0 / 60, dark = 166.0 / 60, flight = 0.84
    /// where couch is in the film then, as shares of the picture (desktop/assets/brand/gift-at.txt has the same)
    static let from = CGRect(x: 0.325, y: 0.18333, width: 0.35, height: 0.22870)
    /// its dark outline stands out this far past the mark's own shapes on each side (shares of the picture)
    private static let rim = CGSize(width: 0.032, height: 0.048)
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
                        let r = Self.place(t, box: box)
                        Image("GiftCouch").resizable()
                            .frame(width: r.width, height: r.height)
                            .offset(x: r.minX, y: r.minY)
                            .opacity(1 - Self.step(0.80, 1, (t - Self.letGo) / Self.flight))
                        // (it turns into the bar's own mark over the last stretch)
                        Image("Mark").resizable()
                            .frame(width: r.width * (1 - 2 * Self.rim.width), height: r.height * (1 - 2 * Self.rim.height))
                            .offset(x: r.minX + r.width * Self.rim.width, y: r.minY + r.height * Self.rim.height)
                            .opacity(Self.step(0.66, 0.96, (t - Self.letGo) / Self.flight))
                    }
                }
            }
        }
        .ignoresSafeArea()
        .allowsHitTesting(!over)
        .accessibilityHidden(true)
        .task { await open() }
    }

    /// Couch, from the air over the box to its corner: up first, then across.
    private static func place(_ t: Double, box: CGRect) -> CGRect {
        let u = min(1, max(0, (t - letGo) / flight))
        let a = CGRect(x: box.minX + from.minX * box.width, y: box.minY + from.minY * box.height, width: from.width * box.width, height: from.height * box.height)
        let m = Landing.mark ?? CGRect(x: 18, y: Screen.top + 8, width: 32, height: 32)
        // (the mark is a square place with couch, 720 by 482, across the middle of it)
        let tall = m.width * 482 / 720
        let bw = m.width / (1 - 2 * rim.width), bh = tall / (1 - 2 * rim.height)
        let b = CGRect(x: m.midX - bw / 2, y: m.midY - bh / 2, width: bw, height: bh)
        let ease = { (u: Double) -> CGFloat in CGFloat(u * u * u * (u * (u * 6 - 15) + 10)) }
        let ex = ease(pow(u, 1.18)), ey = ease(pow(u, 0.98))
        let w = a.width + (b.width - a.width) * ex, h = a.height + (b.height - a.height) * ex
        let x = a.midX + (b.midX - a.midX) * ex, y = a.midY + (b.midY - a.midY) * ey
        return CGRect(x: x - w / 2, y: y - h / 2, width: w, height: h)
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
