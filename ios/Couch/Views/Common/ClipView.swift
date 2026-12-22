// A muted scene clip that loops behind the artwork (couch Pro). It fades in
// over the backdrop once it's actually playing, and pauses off screen.

import AVFoundation
import SwiftUI

/// Whether scene clips play with their sound (they start muted; the speaker
/// button on a billboard, a title's page and in Clips switches it).
@MainActor @Observable
final class ClipSound {
    static let shared = ClipSound()
    var on = false
    /// a clip is on screen and running (the speaker button shows)
    var live = 0
    /// the one clip that may play: the last one to come on screen. Any other
    /// (the page underneath, another tab) holds still, so two never play at once.
    var owner: UUID?
    /// seconds left of the clip that's playing (nil: none is)
    var left: Double?
}

/// The speaker on a clip: sound on or off, for every clip until you change it.
struct ClipSoundButton: View {
    @State private var sound = ClipSound.shared
    var always = false
    /// a smaller one, for the corner of a preview
    var compact = false

    var body: some View {
        if always || sound.live > 0 {
            Button { sound.on.toggle() } label: {
                Image(systemName: sound.on ? "speaker.wave.2.fill" : "speaker.slash.fill")
                    .font(.system(size: compact ? 12 : 13, weight: .semibold))
                    .frame(width: compact ? 28 : 36, height: compact ? 28 : 36)
                    .glass(Circle())
                    .contentTransition(.symbolEffect(.replace))
                    // (small to look at, a full fingertip to press)
                    .frame(width: 48, height: 48)
                    .contentShape(Rectangle())
                    .padding(compact ? -10 : -6)
            }
            .buttonStyle(PressScale())
            .foregroundStyle(.white)
            .accessibilityLabel(sound.on ? "Mute" : "Unmute")
            .sensoryFeedback(.selection, trigger: sound.on)
            .transition(.opacity)
        }
    }
}

struct ClipBackdrop: View {
    let meta: MetaPreview
    var active = true
    /// what's being said, written at the foot of the picture
    var subs = false
    @State private var lines: [ClipLine] = []
    @State private var url: URL?
    @State private var playing = false
    @State private var sound = ClipSound.shared
    @State private var counted = false
    @State private var me = UUID()
    @State private var shown = false
    @State private var playback = Playback.shared
    /// plays only while it's the page in front, and never under the player
    @State private var retried = false
    private var on: Bool { active && shown && front && sound.owner == me && !playback.isOpen }
    /// where it was put: which tab, how deep (it's in front only while that's where you are)
    /// (and how many title cards were open over it: a card opened on top means it's no longer in front)
    @State private var home: (tab: AppTab, level: Int, search: Bool, cards: Int)?
    private static var cards: Int { Router.shared.titles.filter { !$0.leaving }.count }
    private var front: Bool {
        guard let home else { return true }
        let r = Router.shared
        return Self.cards == home.cards && r.searching == home.search && r.level == home.level && (home.search || r.tab == home.tab)
    }

    var body: some View {
        ZStack {
            CleanArt(meta: meta, px: 1400, under: true)
            if let url {
                LoopingVideo(url: url, active: on, playing: $playing, muted: !sound.on, left: { l, _ in if on { sound.left = l } }, lines: lines, failed: { bad in
                    guard bad == self.url, !retried else { return }
                    retried = true
                    let title = meta
                    self.url = nil
                    Task {
                        await ClipFiles.shared.discard(title.id, ifMatching: bad)
                        let fresh = await ClipFiles.shared.best(title)
                        if self.meta.id == title.id && self.url == nil { self.url = fresh }
                    }
                })
                    .opacity(playing ? 1 : 0)
                    .animation(.easeInOut(duration: 0.8), value: playing)
            }
        }
        // (one scene plays at a time: the one that's in view takes the floor, and gives it up when it leaves)
        .onAppear {
            let r = Router.shared
            if home == nil { home = (r.tab, r.level, r.searching, Self.cards) }
            shown = true
            if active, front { sound.owner = me }
        }
        .onChange(of: front) { _, f in
            if f, active, shown { sound.owner = me } else if !f, sound.owner == me { sound.owner = nil }
        }
        .onChange(of: active) { _, a in
            if a, shown, front { sound.owner = me } else if !a, sound.owner == me { sound.owner = nil }
        }
        .onChange(of: sound.owner) { _, o in if o == nil, active, shown, front { sound.owner = me } }
        // (tells the speaker button there's a clip running)
        .onChange(of: playing && on) { _, now in
            guard now != counted else { return }
            counted = now
            sound.live += now ? 1 : -1
            if !now { sound.left = nil }
        }
        .onDisappear {
            shown = false
            if sound.owner == me { sound.owner = nil }
            if counted { counted = false; sound.live -= 1; sound.left = nil }
        }
        .task(id: meta.id) {
            retried = false
            playing = false
            url = nil
            // Settings → Accessibility → Motion → Auto-Play Video Previews off: artwork only
            guard UIAccessibility.isVideoAutoplayEnabled else { return }
            let got = await ClipFiles.shared.best(meta)
            guard !Task.isCancelled else { return }
            url = got
            if subs, url != nil, UserDefaults.standard.object(forKey: "pref.previewSubs") as? Bool ?? true { lines = await Clips.shared.subs(for: meta) }
        }
    }
}

struct LoopingVideo: UIViewRepresentable {
    let url: URL
    var active: Bool
    @Binding var playing: Bool
    var muted = true
    /// fill the frame (cropping), or show the whole picture
    var fill = true
    /// told how many seconds of the clip are left (and how long it is), as it plays
    var left: ((Double, Double) -> Void)? = nil
    /// the scene's subtitles (shown over the foot of the picture as they're said), and how far up from the foot
    var lines: [ClipLine] = []
    var lift: CGFloat = 12
    var failed: ((URL) -> Void)? = nil

    func makeUIView(context: Context) -> PlayerView {
        let v = PlayerView()
        v.lift = lift
        v.lines = lines
        v.onPlaying = { playing = $0 }
        v.onLeft = left
        v.onFailure = failed
        v.load(url)
        return v
    }

    func updateUIView(_ v: PlayerView, context: Context) {
        v.onFailure = failed
        if v.url != url { v.load(url) }
        v.onLeft = left
        if v.lines != lines { v.lines = lines }
        v.caption.alpha = active ? 1 : 0
        v.player.isMuted = muted || !active
        (v.layer as? AVPlayerLayer)?.videoGravity = fill ? .resizeAspectFill : .resizeAspect
        v.wantsPlayback = active
        active ? v.player.play() : v.player.pause()
    }

    static func dismantleUIView(_ v: PlayerView, coordinator: ()) {
        v.onFailure = nil
        v.stopTicker()
        v.player.pause()
        v.player.removeAllItems()
    }

    final class PlayerView: UIView {
        override class var layerClass: AnyClass { AVPlayerLayer.self }
        let player = AVQueuePlayer()
        var looper: AVPlayerLooper?
        var url: URL?
        var onFailure: ((URL) -> Void)?
        private var preparation: Task<Void, Never>?
        private var loopWatch: NSKeyValueObservation?
        var onPlaying: ((Bool) -> Void)?
        var onLeft: ((Double, Double) -> Void)?
        private var ticker: Any?
        private var words: Any?
        private var watch: NSKeyValueObservation?
        let caption = CaptionLabel()
        var lift: CGFloat = 12
        var lines: [ClipLine] = [] { didSet { say(player.currentTime().seconds) } }

        /// the line being said right now (none between lines)
        private func say(_ now: Double) {
            var text: String?
            if !lines.isEmpty, now.isFinite {
                var t = now
                if let d = player.currentItem?.duration.seconds, d.isFinite, d > 0 { t = now.truncatingRemainder(dividingBy: d) }
                text = lines.first { t >= $0.s && t < $0.e }?.t
            }
            guard text != caption.text else { return }
            caption.text = text
            caption.isHidden = text == nil
            setNeedsLayout()
        }
        override func layoutSubviews() {
            super.layoutSubviews()
            let fit = caption.sizeThatFits(CGSize(width: max(40, bounds.width - 36), height: 200))
            caption.frame = CGRect(x: (bounds.width - fit.width) / 2, y: bounds.height - lift - fit.height, width: fit.width, height: fit.height)
        }

        override init(frame: CGRect) {
            super.init(frame: frame)
            let l = layer as! AVPlayerLayer
            l.player = player
            l.videoGravity = .resizeAspectFill
            player.isMuted = true
            player.preventsDisplaySleepDuringVideoPlayback = false
            // muted previews never interrupt your music
            try? AVAudioSession.sharedInstance().setCategory(.ambient, options: [.mixWithOthers])
            watch = player.observe(\.timeControlStatus) { [weak self] p, _ in
                let on = p.timeControlStatus == .playing
                DispatchQueue.main.async { self?.onPlaying?(on) }
            }
            caption.isHidden = true
            addSubview(caption)
            words = player.addPeriodicTimeObserver(forInterval: CMTime(seconds: 0.15, preferredTimescale: 600), queue: .main) { [weak self] t in
                let now = t.seconds
                MainActor.assumeIsolated { self?.say(now) }
            }
            ticker = player.addPeriodicTimeObserver(forInterval: CMTime(seconds: 0.5, preferredTimescale: 600), queue: .main) { [weak self] t in
                let now = t.seconds
                MainActor.assumeIsolated {
                    guard let self, let d = self.player.currentItem?.duration.seconds, d.isFinite, d > 0 else { return }
                    self.onLeft?(max(0, d - now.truncatingRemainder(dividingBy: d)), d)
                }
            }
        }
        func stopTicker() {
            preparation?.cancel()
            if let ticker { player.removeTimeObserver(ticker) }
            if let words { player.removeTimeObserver(words) }
            ticker = nil; words = nil
        }
        required init?(coder: NSCoder) { fatalError() }

        func load(_ u: URL) {
            preparation?.cancel()
            loopWatch = nil
            looper?.disableLooping()
            player.removeAllItems()
            url = u
            // AVPlayerLooper can synchronously load duration on the main
            // thread. Resolve it first, then recheck the current page.
            preparation = Task { [weak self] in
                let asset = AVURLAsset(url: u)
                let duration = try? await asset.load(.duration)
                guard !Task.isCancelled, let self, self.url == u else { return }
                guard let duration, duration.seconds.isFinite, duration.seconds > 0 else {
                    self.onFailure?(u)
                    return
                }
                self.install(asset, url: u)
            }
        }

        var wantsPlayback = false
        private func install(_ asset: AVURLAsset, url u: URL) {
            let item = AVPlayerItem(asset: asset)
            // (start as soon as there's anything to show, and fill a few seconds ahead even while it waits off screen,
            // so a swipe to it starts at once)
            item.preferredForwardBufferDuration = 2
            player.automaticallyWaitsToMinimizeStalling = false
            looper = AVPlayerLooper(player: player, templateItem: item)
            if wantsPlayback { player.play() }
            loopWatch = looper?.observe(\.status, options: [.initial, .new]) { [weak self] loop, _ in
                guard loop.status == .failed else { return }
                DispatchQueue.main.async {
                    guard let self, self.looper === loop else { return }
                    self.onFailure?(u)
                }
            }
        }
    }
}

/// A subtitle: white words on a dark plate, a line or two.
final class CaptionLabel: UILabel {
    private let pad = UIEdgeInsets(top: 3, left: 7, bottom: 3, right: 7)
    override init(frame: CGRect) {
        super.init(frame: frame)
        font = UIFontMetrics(forTextStyle: .footnote).scaledFont(for: .monospacedSystemFont(ofSize: 13, weight: .medium), maximumPointSize: 20)
        adjustsFontForContentSizeCategory = true
        textColor = .white
        textAlignment = .center
        numberOfLines = 2
        backgroundColor = UIColor.black.withAlphaComponent(0.62)
        layer.cornerRadius = 4
        layer.masksToBounds = true
        isUserInteractionEnabled = false
        // (the picture's label already says what this is)
        isAccessibilityElement = false
    }
    required init?(coder: NSCoder) { fatalError() }
    override func drawText(in rect: CGRect) { super.drawText(in: rect.inset(by: pad)) }
    override func sizeThatFits(_ size: CGSize) -> CGSize {
        let s = super.sizeThatFits(CGSize(width: size.width - pad.left - pad.right, height: size.height))
        return CGSize(width: ceil(s.width) + pad.left + pad.right, height: ceil(s.height) + pad.top + pad.bottom)
    }
}
