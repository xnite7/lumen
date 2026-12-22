// Plays the first N seconds of a scene, then goes dark again (a blink, 1 s,
// 3 s, 5 s, or the whole thing). With sound: famous lines are half the fun.

import AVFoundation
import Observation
import SwiftUI

@MainActor @Observable
final class Snippet {
    let player = AVPlayer()
    private(set) var showing = false
    private(set) var ready = false
    private(set) var failed = false
    /// the scene's length in seconds, once it's ready (0 until then)
    private(set) var length: Double = 0
    private var request = 0
    private var end: NSObjectProtocol?
    private var durationWatch: NSKeyValueObservation?
    private var status: NSKeyValueObservation?
    private var pending: Double??
    private var watchdog: Task<Void, Never>?

    func load(_ url: URL) {
        resetItem()
        failed = false
        length = 0
        try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .moviePlayback)
        try? AVAudioSession.sharedInstance().setActive(true)
        let item = AVPlayerItem(url: url)
        item.preferredForwardBufferDuration = 3
        player.automaticallyWaitsToMinimizeStalling = false
        durationWatch = item.observe(\.duration, options: [.initial, .new]) { [weak self] item, _ in
            let seconds = item.duration.seconds
            Task { @MainActor in
                guard let self, self.player.currentItem === item, seconds.isFinite, seconds > 0 else { return }
                self.length = seconds
                if seconds < 8 { self.reject() }
            }
        }
        status = item.observe(\.status) { [weak self] i, _ in
            let s = i.status
            let d = i.duration.seconds
            Task { @MainActor in
                guard let self, self.player.currentItem === i, !self.failed else { return }
                if s == .readyToPlay {
                    self.watchdog?.cancel()
                    self.ready = true
                    if d.isFinite && d > 0 {
                        self.length = d
                        if d < 8 { self.reject(); return }
                    }
                    if let p = self.pending { self.pending = nil; self.play(p) }
                } else if s == .failed {
                    self.reject()
                }
            }
        }
        player.replaceCurrentItem(with: item)
        // still not ready after 12 s: count it as not loading (so the round can move on)
        watchdog = Task { [weak self] in
            try? await Task.sleep(for: .seconds(12))
            guard let self, !Task.isCancelled, !self.ready else { return }
            self.reject()
        }
    }

    // AVPlayer enforces the cut on its media clock. Clear the previous limit
    // before seeking, including when moving from the blink to the full clip.
    func play(_ seconds: Double?) {
        guard !failed else { return }
        guard ready, let item = player.currentItem else { pending = .some(seconds); return }
        request += 1
        let id = request
        player.pause()
        showing = false
        if let end { NotificationCenter.default.removeObserver(end) }
        item.cancelPendingSeeks()
        item.forwardPlaybackEndTime = seconds.map { CMTime(seconds: $0, preferredTimescale: 600) } ?? .invalid
        player.seek(to: .zero, toleranceBefore: .zero, toleranceAfter: .zero) { [weak self] finished in
            Task { @MainActor in
                guard let self, self.request == id, self.player.currentItem === item else { return }
                guard finished else { self.reject(); return }
                self.end = NotificationCenter.default.addObserver(forName: .AVPlayerItemDidPlayToEndTime, object: item, queue: .main) { [weak self] _ in
                    Task { @MainActor in
                        guard let self, self.request == id else { return }
                        self.showing = false
                    }
                }
                self.showing = true
                self.player.play()
            }
        }
    }

    private func reject() {
        resetItem()
        failed = true
    }

    private func resetItem() {
        request += 1
        pending = nil
        ready = false
        showing = false
        watchdog?.cancel()
        status = nil
        durationWatch = nil
        if let end { NotificationCenter.default.removeObserver(end) }
        end = nil
        player.pause()
        player.replaceCurrentItem(with: nil)
    }

    func close() {
        resetItem()
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }
}

struct SnippetView: UIViewRepresentable {
    let player: AVPlayer
    func makeUIView(context: Context) -> V {
        let v = V()
        (v.layer as! AVPlayerLayer).player = player
        (v.layer as! AVPlayerLayer).videoGravity = .resizeAspect
        return v
    }
    func updateUIView(_ v: V, context: Context) {}
    final class V: UIView { override class var layerClass: AnyClass { AVPlayerLayer.self } }
}
