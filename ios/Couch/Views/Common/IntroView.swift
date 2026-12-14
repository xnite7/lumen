// The launch intro, the same one as on the PC: the midnite sign holds,
// redraws itself into the couch, blinks, then rushes at you (a zoom blur)
// and fades into the app. With its sound (Settings → Intro sound), which
// follows the ring switch and plays over your music instead of stopping it.

import AVFoundation
import SwiftUI
import UIKit

enum Intro {
    /// 61 frames, 50 a second, 8 across on one sheet (cut up off the main thread)
    static func frames() async -> [UIImage] {
        await Task.detached(priority: .userInitiated) {
            guard let sheet = UIImage(named: "Intro")?.cgImage else { return [] }
            let cols = 8, count = 61
            let w = sheet.width / cols, h = sheet.height / 8
            return (0..<count).compactMap { i in
                sheet.cropping(to: CGRect(x: (i % cols) * w, y: (i / cols) * h, width: w, height: h)).map { UIImage(cgImage: $0) }
            }
        }.value
    }
    static let hold = 0.35, lead = 0.4, play = 1.22, end = 0.15, fade = 0.7
    static var total: Double { hold + lead + play + end + fade }

    @MainActor private static var player: AVAudioPlayer?
    @MainActor static func sound() {
        guard let u = Bundle.main.url(forResource: "intro", withExtension: "m4a") else { return }
        try? AVAudioSession.sharedInstance().setCategory(.ambient, options: [.mixWithOthers])
        player = try? AVAudioPlayer(contentsOf: u)
        player?.volume = 0.8
        player?.play()
    }

    /// (not for the screenshot runs, which open straight onto a page)
    static var wanted: Bool {
        let a = ProcessInfo.processInfo.arguments
        return !a.contains("-open") && !a.contains("-demo")
    }
}

/// The intro as a film (when the app carries one): it plays once, full
/// screen, and fades into the app as it ends.
struct IntroFilm: View {
    let url: URL
    let done: () -> Void
    @State private var player = AVPlayer()
    @State private var out = false

    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()
            FilmLayer(player: player).ignoresSafeArea()
        }
        .opacity(out ? 0 : 1)
        .accessibilityHidden(true)
        .task {
            try? AVAudioSession.sharedInstance().setCategory(.ambient, options: [.mixWithOthers])
            let item = AVPlayerItem(url: url)
            player.replaceCurrentItem(with: item)
            // (its music is part of the film, so the two can't drift apart; the ring switch still silences it)
            player.isMuted = false
            player.volume = 1
            player.play()
            let length = (try? await item.asset.load(.duration).seconds) ?? 4
            try? await Task.sleep(for: .seconds(max(1, min(8, length) - 0.45)))
            withAnimation(.easeIn(duration: 0.45)) { out = true }
            try? await Task.sleep(for: .seconds(0.5))
            player.pause()
            done()
        }
    }

    private struct FilmLayer: UIViewRepresentable {
        let player: AVPlayer
        final class V: UIView {
            override class var layerClass: AnyClass { AVPlayerLayer.self }
        }
        func makeUIView(context: Context) -> V {
            let v = V()
            v.backgroundColor = .black
            (v.layer as? AVPlayerLayer)?.player = player
            (v.layer as? AVPlayerLayer)?.videoGravity = .resizeAspectFill
            return v
        }
        func updateUIView(_ v: V, context: Context) {}
    }
}

struct IntroView: View {
    let done: () -> Void
    @State private var frames: [UIImage] = []
    @State private var start: Date?
    @State private var sounded = false

    var body: some View {
        TimelineView(.animation(paused: start == nil)) { tl in
            let t = start.map { tl.date.timeIntervalSince($0) } ?? 0
            let p = t - Intro.hold - Intro.lead
            let f = min(1, max(0, (p - Intro.play - Intro.end) / Intro.fade))
            // ease in, then away: slow to start so the zoom doesn't jump
            let e = f < 0.5 ? 4 * f * f * f : 1 - pow(-2 * f + 2, 3) / 2
            ZStack {
                Color.black.opacity(min(1, max(0, 1 - e * 1.05))).ignoresSafeArea()
                if let last = frames.last, f > 0 {
                    // zoom blur: a few copies of the last frame, each further forward and fainter
                    ForEach([3, 2, 1, 0], id: \.self) { k in
                        Image(uiImage: last).resizable().scaledToFit()
                            .frame(width: 240, height: 216)
                            .scaleEffect(1 + e * (0.6 + Double(k) * 0.22))
                            .opacity(min(1, max(0, (1 - e) * (k == 0 ? 1 : 0.38 / Double(k)))))
                    }
                } else if !frames.isEmpty {
                    let i = p <= 0 ? 0 : min(frames.count - 1, Int(p / 0.02))
                    Image(uiImage: frames[i]).resizable().scaledToFit().frame(width: 240, height: 216)
                }
            }
        }
        .allowsHitTesting(true)
        .accessibilityHidden(true)
        .task {
            frames = await Intro.frames()
            guard !frames.isEmpty else { return done() }
            start = .now
            try? await Task.sleep(for: .seconds(Intro.hold))
            Intro.sound()
            try? await Task.sleep(for: .seconds(Intro.total - Intro.hold))
            done()
        }
    }
}

/// The launch: just "midnite™ × couch", in and straight into the app (about a second).
struct QuickIntro: View {
    var done: () -> Void
    @State private var shown = false
    @State private var gone = false

    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()
            HStack(spacing: 18) {
                (Text("mid").fontWeight(.bold) + Text("nite").fontWeight(.regular) + Text("™").font(.system(size: 11)).baselineOffset(14))
                    .font(.system(size: 30))
                    .foregroundStyle(.white)
                Image(systemName: "xmark")
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(.white.opacity(0.45))
                Image("Mark").resizable().scaledToFit().frame(width: 58)
            }
            .opacity(shown ? 1 : 0)
            .scaleEffect(shown ? 1 : 0.96)
        }
        .opacity(gone ? 0 : 1)
        .allowsHitTesting(!gone)
        .task {
            withAnimation(.easeOut(duration: 0.25)) { shown = true }
            try? await Task.sleep(for: .seconds(0.7))
            withAnimation(.easeIn(duration: 0.3)) { gone = true }
            try? await Task.sleep(for: .seconds(0.3))
            done()
        }
    }
}
