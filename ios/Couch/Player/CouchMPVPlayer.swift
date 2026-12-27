// couch's own video player on iPhone: mpv (via MPVKit) rendering through
// Metal, with couch's controls in Liquid Glass. Plays what Apple's player
// can't: MKV, HEVC/AV1 in any container, Dolby Vision, styled (ASS)
// subtitles, multiple audio tracks.
//
// The app presents it with a config dictionary (Playback.swift) and listens
// for these notifications:
//   couch.player.progress  { pos, duration, paused }
//   couch.player.ended     {}
//   couch.player.closed    { pos, duration }
//   couch.player.failed    { message }
//   couch.player.rate      { value: -1 meh | 1 liked | 2 loved | 0 cleared }
//   couch.player.episode   { id }   picked from the Episodes list
//   couch.player.next      {}       the Next Episode button
// and it listens for couch.player.load (a new config) to switch episodes
// without closing.

import AVFoundation
import AVKit
import Libmpv
import MediaPlayer
import SwiftUI
import UIKit
import UniformTypeIdentifiers

private enum Note {
    static let progress = Notification.Name("couch.player.progress")
    static let ended = Notification.Name("couch.player.ended")
    static let closed = Notification.Name("couch.player.closed")
    static let failed = Notification.Name("couch.player.failed")
    static let rate = Notification.Name("couch.player.rate")
    static let episode = Notification.Name("couch.player.episode")
    static let next = Notification.Name("couch.player.next")
    static let load = Notification.Name("couch.player.load")
    /// { path, name }: a subtitle file to add and switch on (the host's, on a watch party)
    static let addSub = Notification.Name("couch.player.addsub")
    static let control = Notification.Name("couch.player.control")
    /// { id, type }: a title picked from "watch next" at the credits
    static let pick = Notification.Name("couch.player.pick")
    /// { start, end }: a moment kept from the Clip panel
    static let clip = Notification.Name("couch.player.clip")
    /// { action: pause | play | seek, pos }: what the person did by hand
    /// (watch together passes it on to the host)
    static let user = Notification.Name("couch.player.user")
}

/// couch's colours (match the app's tokens)
private extension UIColor {
    // no neon: white accents, like Apple TV
    static let lamp = UIColor.white
    static let neon = UIColor.white
    static let warmWhite = UIColor(red: 0.957, green: 0.918, blue: 0.941, alpha: 1)
}

/// CAMetalLayer with MoltenVK's 1x1 drawable workaround (mpv PR 13651) and
/// EDR activation on the main thread for HDR.
private final class MPVMetalLayer: CAMetalLayer {
    override var drawableSize: CGSize {
        get { super.drawableSize }
        set {
            if Int(newValue.width) > 1 && Int(newValue.height) > 1 { super.drawableSize = newValue }
        }
    }

    override var wantsExtendedDynamicRangeContent: Bool {
        get { super.wantsExtendedDynamicRangeContent }
        set {
            if Thread.isMainThread {
                super.wantsExtendedDynamicRangeContent = newValue
            } else {
                DispatchQueue.main.sync { super.wantsExtendedDynamicRangeContent = newValue }
            }
        }
    }
}

/// mpv, and the layer it draws in. mpv is only told where the layer is, it doesn't keep it: when the player
/// closed while mpv was starting its picture again (a turn of the iPad, coming back to the app, another copy),
/// the layer was gone before mpv was, and the app crashed. So the layer lives in here until mpv has really
/// finished, however the player goes away.
private final class MPVHold {
    let ctx: OpaquePointer
    private let layer: CALayer
    private let queue: DispatchQueue
    private let pipQueue: DispatchQueue
    /// what draws the floating picture, while there is one
    var drawer: OpaquePointer?

    init(_ ctx: OpaquePointer, layer: CALayer, queue: DispatchQueue, pipQueue: DispatchQueue) {
        self.ctx = ctx
        self.layer = layer
        self.queue = queue
        self.pipQueue = pipQueue
    }

    deinit {
        let (ctx, layer, drawer, pip) = (ctx, layer, drawer, pipQueue)
        mpv_set_wakeup_callback(ctx, nil, nil)
        queue.async {
            if let drawer {
                // (after the frame it's on)
                pip.sync {
                    mpv_render_context_set_update_callback(drawer, nil, nil)
                    mpv_render_context_free(drawer)
                }
            }
            mpv_terminate_destroy(ctx)
            DispatchQueue.main.async { withExtendedLifetime(layer) {} }
        }
    }
}

private struct Track {
    let id: Int
    let type: String
    let title: String
    let selected: Bool
    /// the second language, at the top of the picture
    var second = false
    var lang = ""
}

@objc(CouchMPVPlayer)
final class CouchMPVPlayer: UIViewController {
    /// url, title, subtitle, artwork, startAt, headers, subLangs, audioLangs
    @objc var config: NSDictionary = [:]

    /// the player on screen (watch together reads the moment from it)
    private(set) static weak var current: CouchMPVPlayer?
    /// where it is right now: fresher than the once-a-second progress note
    var moment: (pos: Double, duration: Double, paused: Bool, buffering: Bool) { (pos, duration, paused, buffering) }

    private var metalLayer = MPVMetalLayer()
    private var mpv: OpaquePointer?
    private var hold: MPVHold?
    private let queue = DispatchQueue(label: "couch.mpv", qos: .userInitiated)

    // state (main thread)
    private var pos: Double = 0
    private var duration: Double = 0
    private var paused = false
    private var buffering = true
    private var lastReport: Double = -10
    private(set) var closing = false
    private var scrubbing = false
    private var fill = false
    private var chromeVisible = true
    private var hideTimer: Timer?
    private var lockedMask: UIInterfaceOrientationMask?
    private var rating = 0 // -1 meh, 1 liked, 2 loved
    private var episodesOpen = false

    // UI
    private let chrome = UIView()
    private let topBar = UIStackView()
    private let titleLabel = UILabel()
    private let closeButton = UIButton(type: .system)
    private let lockButton = UIButton(type: .system)
    private let rateStack = UIStackView()
    private var rateButtons: [Int: UIButton] = [:]
    private let playButton = UIButton(type: .system)
    private let backButton = UIButton(type: .system)
    private let fwdButton = UIButton(type: .system)
    private let slider = SlimSlider()
    private let remainLabel = UILabel()
    private let speedButton = UIButton(type: .system)
    private let episodesButton = UIButton(type: .system)
    private let tracksButton = UIButton(type: .system)
    private let songButton = UIButton(type: .system)
    /// leave a moment for your friends
    private let momentButton = UIButton(type: .system)
    private let momentMarks = MomentMarks()
    private let momentStack = UIStackView()
    private var songCard: UIViewController?
    private let nextButton = UIButton(type: .system)
    private let optionsRow = UIStackView()
    private weak var centreStack: UIStackView?
    // Picture in Picture: while it's on, mpv draws small frames on the CPU
    // into a layer the system can float (its Metal picture can't be floated)
    private let pipButton = UIButton(type: .system)
    private var pipLayer: AVSampleBufferDisplayLayer?
    private var pipController: AVPictureInPictureController?
    private var pipCtx: OpaquePointer?
    private var pipWatch: NSKeyValueObservation?
    private var pipWanted = false
    private var pipW = 854
    private var pipH = 480
    private let pipQueue = DispatchQueue(label: "couch.pip", qos: .userInteractive)
    private let pipAPI = strdup("sw")
    private let pipFormat = strdup("bgr0")
    /// the floating picture's clock: where the film is, running or stopped
    private var pipClock: CMTimebase?
    private var pipFrames = 0
    /// drawn the floatable way for the whole film (not just while floating)
    private var pipAuto = false
    private let clipButton = UIButton(type: .system)
    /// Skip Intro / Skip Recap
    private var skips: [(kind: String, start: Double, end: Double)] = []
    private let skipSegButton = UIButton(type: .system)
    private var skipSegEnd: Double = 0
    /// sleep timer: pause after a while, or at the end of this episode (no next one)
    private let sleepButton = UIButton(type: .system)
    private var sleepTimer: Timer?
    private var sleepAtEnd = false
    /// the panels laid over the film: Audio & Subtitles, Speed, the clip editor
    private let panels = PlayerPanels()
    private var panelHost: UIViewController?
    private var clipFrom: Double = 0
    private let brightness = UISlider()
    private let brightnessBox = UIView()
    private let spinner = CouchLoaderView()
    private let errorLabel = UILabel()
    private let episodesPanel = UIView()
    /// "watch next", at the credits of a film or the last episode out
    private let finalePanel = UIView()
    private let finaleRow = UIStackView()
    private var finaleShown = false
    private var stayTold = false
    /// off in Settings: there, but not shown
    private var subsHidden = false
    /// subtitles up for a moment, until the film's at `until`
    private var peek: (until: Double, hidden: Bool)?
    /// seconds the skip buttons jump (Settings)
    private var skipBy: Int { config["skip"] as? Int ?? 10 }
    private var finaleItems: [[String: Any]] { (config["watchNext"] as? [[String: Any]]) ?? [] }
    private let episodesTable = UITableView(frame: .zero, style: .plain)
    private var episodesTrailing: NSLayoutConstraint?
    private var landscapeRate: [NSLayoutConstraint] = []
    private var portraitRate: [NSLayoutConstraint] = []

    private var episodes: [[String: Any]] { config["episodes"] as? [[String: Any]] ?? [] }

    // MARK: lifecycle

    override var prefersStatusBarHidden: Bool { !chromeVisible }
    override var prefersHomeIndicatorAutoHidden: Bool { true }
    // always on its side: turning to portrait meant restarting the picture (a stall, and a frame drawn off the screen)
    // (on the way out: upright, so the app comes back the right way up)
    // (iPad: the app turns any way it likes outside the player, so on the way out it's let go, not stood upright)
    override var supportedInterfaceOrientations: UIInterfaceOrientationMask {
        closing ? (Screen.roomy ? .all : .portrait) : (lockedMask ?? .landscape)
    }
    override var preferredInterfaceOrientationForPresentation: UIInterfaceOrientation { .landscapeRight }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        metalLayer.frame = view.bounds
        metalLayer.contentsScale = UIScreen.main.nativeScale
        metalLayer.framebufferOnly = true
        metalLayer.backgroundColor = UIColor.black.cgColor
        view.layer.addSublayer(metalLayer)

        buildUI()
        buildFinale()
        startAudioSession()
        setupMpv()
        setupRemoteCommands()
        loadArtwork()
        if let url = config["url"] as? String, !url.isEmpty { load(url) } else {
            // opened before the stream is found: the title's picture, softly, under the spinner
            pendingArt.contentMode = .scaleAspectFill
            pendingArt.clipsToBounds = true
            pendingArt.alpha = 0.45
            pendingArt.frame = view.bounds
            pendingArt.autoresizingMask = [.flexibleWidth, .flexibleHeight]
            view.insertSubview(pendingArt, belowSubview: chrome)
            buffering = true
            updateSpinner()
        }
        scheduleHide()

        NotificationCenter.default.addObserver(self, selector: #selector(didEnterBackground), name: UIApplication.didEnterBackgroundNotification, object: nil)
        NotificationCenter.default.addObserver(self, selector: #selector(willEnterForeground), name: UIApplication.willEnterForegroundNotification, object: nil)
        NotificationCenter.default.addObserver(self, selector: #selector(loadNew(_:)), name: Note.load, object: nil)
        NotificationCenter.default.addObserver(forName: .init("couch.player.nomore"), object: nil, queue: .main) { [weak self] _ in
            self?.noneLeft()
        }
        NotificationCenter.default.addObserver(self, selector: #selector(addSubNote(_:)), name: Note.addSub, object: nil)
        NotificationCenter.default.addObserver(self, selector: #selector(control(_:)), name: Note.control, object: nil)
        Self.current = self
        buildCouch()
        NotificationCenter.default.post(name: .init("couch.player.ready"), object: nil)
        openMoments(again: true)
        rating = config["rating"] as? Int ?? 0
        updateRating()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        rotate(to: .landscape)
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        metalLayer.frame = view.bounds
        pipLayer?.frame = view.bounds
        // the swapchain must follow the view, or portrait comes out squashed
        // into the old landscape size
        let scale = metalLayer.contentsScale
        metalLayer.drawableSize = CGSize(width: view.bounds.width * scale, height: view.bounds.height * scale)
        CATransaction.commit()
        // mpv (MPVKit's MoltenVK output) only reads the layer size when its
        // video output starts, so after a rotation it kept drawing the old
        // shape, cropped into a corner. Restart the video output once the
        // size settles (audio and position carry on).
        let px = metalLayer.drawableSize
        if px.width > 1, px.height > 1, px != renderedSize {
            let first = renderedSize == .zero
            renderedSize = px
            if !first {
                resizeWork?.cancel()
                let w = DispatchWorkItem { [weak self] in
                    guard let self = self, self.mpv != nil, self.hadVideo, self.pipCtx == nil else { return }
                    self.set("vid", "no")
                    self.set("vid", "auto")
                }
                resizeWork = w
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.2, execute: w)
            }
        }
    }

    // titles and constraints change BEFORE the layout pass, so the bottom
    // options are measured with their labels (they came out clipped, icons
    // pushed out, when this happened after layout)
    override func viewWillLayoutSubviews() {
        super.viewWillLayoutSubviews()
        let portrait = view.bounds.height > view.bounds.width
        guard portrait != laidOutPortrait else { return }
        laidOutPortrait = portrait
        NSLayoutConstraint.deactivate(portrait ? landscapeRate : portraitRate)
        NSLayoutConstraint.activate(portrait ? portraitRate : landscapeRate)
        // back and forward sit a quarter of the screen either side of play
        centreStack?.spacing = portrait ? 34 : max(56, view.bounds.width * 0.25 - 84)
        // labels drop off the bottom options when there isn't room for them
        for b in [clipButton, speedButton, episodesButton, tracksButton, nextButton] {
            b.configuration?.title = portrait ? nil : b.accessibilityLabel
            b.invalidateIntrinsicContentSize()
        }
        updateSpeedTitle()
        speedButton.invalidateIntrinsicContentSize()
        optionsRow.setNeedsLayout()
    }
    private var laidOutPortrait: Bool?
    private var renderedSize = CGSize.zero
    private var hadVideo = false
    private var resizeWork: DispatchWorkItem?
    private var lastTouch = Date()

    // MARK: skip intro / recap

    private func showSkipSeg() {
        let on = skips.first { $0.kind != "outro" && pos >= $0.start && pos < $0.end - 1 }
        // set to skip these by itself: straight over, with a word to say so
        if let on, config[on.kind == "recap" ? "autoRecap" : "autoIntro"] as? Bool == true {
            command(["seek", String(format: "%.2f", on.end), "absolute"])
            skips.removeAll { abs($0.end - on.end) < 0.5 }
            note(on.kind == "recap" ? "Skipped the recap" : "Skipped the intro")
            return
        }
        let want = on != nil
        if want, let on {
            skipSegEnd = on.end
            let title = on.kind == "recap" ? "Skip Recap" : "Skip Intro"
            if skipSegButton.configuration?.title != title { skipSegButton.configuration?.title = title }
        }
        guard want != !skipSegButton.isHidden else { return }
        if skipSegButton.superview == nil { buildSkipSeg() }
        if want { skipSegButton.isHidden = false; skipSegButton.alpha = 0 }
        UIView.animate(withDuration: 0.25, animations: { self.skipSegButton.alpha = want ? 1 : 0 }) { _ in
            if !want { self.skipSegButton.isHidden = true }
        }
    }

    private func buildSkipSeg() {
        var c = UIButton.Configuration.filled()
        c.baseBackgroundColor = UIColor.white
        c.baseForegroundColor = .black
        c.cornerStyle = .capsule
        c.image = UIImage(systemName: "forward.fill", withConfiguration: UIImage.SymbolConfiguration(pointSize: 12, weight: .bold))
        c.imagePlacement = .trailing
        c.imagePadding = 8
        c.contentInsets = NSDirectionalEdgeInsets(top: 11, leading: 18, bottom: 11, trailing: 16)
        c.titleTextAttributesTransformer = UIConfigurationTextAttributesTransformer { a in
            var a = a; a.font = .systemFont(ofSize: 15, weight: .bold); return a
        }
        skipSegButton.configuration = c
        skipSegButton.isHidden = true
        skipSegButton.translatesAutoresizingMaskIntoConstraints = false
        skipSegButton.addTarget(self, action: #selector(skipSegTapped), for: .touchUpInside)
        // (over the picture, not part of the controls: it's there whether they're showing or not)
        view.addSubview(skipSegButton)
        let b = skipSegButton.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor, constant: chromeVisible ? -92 : -26)
        cornerBottoms.append(b)
        NSLayoutConstraint.activate([
            skipSegButton.trailingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.trailingAnchor, constant: -20), b,
        ])
    }

    @objc private func skipSegTapped() {
        haptic(.light)
        command(["seek", String(format: "%.2f", skipSegEnd), "absolute"])
        skips.removeAll { abs($0.end - skipSegEnd) < 0.5 }
        showSkipSeg()
    }

    // MARK: sleep timer

    private func sleepMenu() -> UIMenu {
        let on = sleepTimer != nil || sleepAtEnd
        let names: [(Int, String)] = [(15, "15 minutes"), (30, "30 minutes"), (45, "45 minutes"), (60, "1 hour"), (90, "1½ hours")]
        var items: [UIMenuElement] = []
        for (m, name) in names {
            items.append(UIAction(title: name) { [weak self] _ in self?.setSleep(TimeInterval(m * 60)) })
        }
        let hasNext: Bool = (config["hasNext"] as? Bool) ?? false
        let what: String = hasNext || !episodes.isEmpty ? "episode" : "film"
        items.append(UIAction(title: "End of this \(what)", image: UIImage(systemName: "flag.checkered")) { [weak self] _ in
            self?.setSleep(nil); self?.sleepAtEnd = true; self?.sleepChanged("at the end")
        })
        if on { items.append(UIAction(title: "Turn off", image: UIImage(systemName: "xmark"), attributes: .destructive) { [weak self] _ in self?.setSleep(nil); self?.sleepAtEnd = false; self?.sleepChanged(nil) }) }
        return UIMenu(title: on ? "Sleep timer is on" : "Pause playing after…", children: items)
    }

    private var sleepEnds: Date?
    private func setSleep(_ after: TimeInterval?) {
        sleepTimer?.invalidate()
        sleepTimer = nil
        sleepEnds = nil
        if let after {
            sleepAtEnd = false
            sleepEnds = Date().addingTimeInterval(after)
            sleepTimer = Timer.scheduledTimer(withTimeInterval: after, repeats: false) { [weak self] _ in
                Task { @MainActor in
                    guard let self else { return }
                    self.command(["set", "pause", "yes"])
                    self.sleepTimer = nil
                    self.sleepEnds = nil
                    self.sleepChanged(nil)
                    self.showChrome()
                }
            }
            let m = Int(after / 60)
            sleepChanged(m < 60 ? "\(m)m" : "\(m / 60)h\(m % 60 == 0 ? "" : "\(m % 60)")")
        }
    }

    /// the button shows it's set (filled moon, and how long)
    private func sleepChanged(_ label: String?) {
        haptic(.light)
        let portrait = view.bounds.height > view.bounds.width
        _ = portrait
        sleepButton.configuration?.image = UIImage(systemName: label == nil ? "moon.zzz" : "moon.zzz.fill",
                                                   withConfiguration: UIImage.SymbolConfiguration(pointSize: 20, weight: .semibold))
        sleepButton.accessibilityLabel = label.map { "Sleep · \($0)" } ?? "Sleep"
        sleepButton.menu = sleepMenu()
    }

    /// "are u still on the couch?" after a run of episodes nobody touched
    private func askStill() {
        guard presentedViewController == nil else { return }
        command(["set", "pause", "yes"])
        showChrome()
        let a = UIAlertController(title: "are u still on the couch?", message: "the next episode is waiting", preferredStyle: .alert)
        a.overrideUserInterfaceStyle = .dark
        a.view.tintColor = .lamp
        a.addAction(UIAlertAction(title: "still here", style: .default) { [weak self] _ in
            self?.lastTouch = Date()
            NotificationCenter.default.post(name: Notification.Name("couch.player.still"), object: nil, userInfo: ["stay": true])
        })
        a.addAction(UIAlertAction(title: "i'm done", style: .cancel) { [weak self] _ in
            NotificationCenter.default.post(name: Notification.Name("couch.player.still"), object: nil, userInfo: ["stay": false])
            self?.close()
        })
        a.preferredAction = a.actions.first
        present(a, animated: true)
    }

    deinit {
        NotificationCenter.default.removeObserver(self)
    }

    private func rotate(to mask: UIInterfaceOrientationMask) {
        if #available(iOS 16.0, *) {
            setNeedsUpdateOfSupportedInterfaceOrientations()
            view.window?.windowScene?.requestGeometryUpdate(.iOS(interfaceOrientations: mask)) { _ in }
        }
    }

    // MARK: mpv

    private func setupMpv() {
        guard let ctx = mpv_create() else {
            fail("The player couldn't start.")
            return
        }
        mpv = ctx
        hold = MPVHold(ctx, layer: metalLayer, queue: queue, pipQueue: pipQueue)
        #if DEBUG
        mpv_request_log_messages(ctx, ProcessInfo.processInfo.arguments.contains("-playCheck") ? "v" : "no")
        #else
        mpv_request_log_messages(ctx, "no")
        #endif
        mpv_set_option(ctx, "wid", MPV_FORMAT_INT64, &metalLayer)
        set("vo", "gpu-next")
        set("gpu-api", "vulkan")
        set("gpu-context", "moltenvk")
        set("hwdec", "videotoolbox")
        set("video-rotate", "no")
        set("keep-open", "yes")
        set("ytdl", "no")
        set("cache", "yes")
        set("demuxer-max-bytes", "300MiB")
        set("demuxer-readahead-secs", "90")
        set("network-timeout", "30")
        set("target-colorspace-hint", "yes")
        set("sub-auto", "fuzzy")
        set("subs-fallback", "yes")
        // subtitles as set in Settings (size, and outline / shadow / a dark box)
        set("sub-font-size", ["small": "36", "large": "54"][config["subSize"] as? String ?? ""] ?? "44")
        switch config["subStyle"] as? String {
        case "shadow":
            set("sub-border-size", "0")
            set("sub-shadow-offset", "2.5")
            set("sub-shadow-color", "#C0000000")
        case "box":
            set("sub-border-style", "opaque-box")
            set("sub-border-size", "6")
            set("sub-back-color", "#A0000000")
            set("sub-shadow-offset", "0")
        default:
            set("sub-border-size", "2.4")
            set("sub-shadow-offset", "1")
        }
        if let sp = config["speed"] as? Double, sp > 0, sp != 1 { set("speed", String(format: "%.2f", sp)) }
        set("sub-margin-y", "40")
        set("user-agent", "couch/1.0")
        set("audio-channels", "7.1,5.1,stereo") // keep surround for Spatial Audio; stereo outputs get a downmix
        if let s = config["subLangs"] as? [String], !s.isEmpty { set("slang", s.joined(separator: ",")) }
        if let a = config["audioLangs"] as? [String], !a.isEmpty { set("alang", a.joined(separator: ",")) }
        if config["subsOff"] as? Bool == true {
            set("sub-visibility", "no")
            subsHidden = true
        }
        if let h = config["headers"] as? [String: String], !h.isEmpty {
            set("http-header-fields", h.map { "\($0.key): \($0.value.replacingOccurrences(of: ",", with: "\\,"))" }.joined(separator: ","))
        }
        guard mpv_initialize(ctx) >= 0 else {
            fail("The player couldn't start.")
            return
        }
        // an addon's name or a site's advert in the subtitles: left out
        for rule in SubtitleAds.rules { command(["change-list", "sub-filter-regex", "append", rule]) }
        mpv_observe_property(ctx, 1, "time-pos", MPV_FORMAT_DOUBLE)
        mpv_observe_property(ctx, 2, "duration", MPV_FORMAT_DOUBLE)
        mpv_observe_property(ctx, 3, "pause", MPV_FORMAT_FLAG)
        mpv_observe_property(ctx, 4, "paused-for-cache", MPV_FORMAT_FLAG)
        mpv_observe_property(ctx, 5, "eof-reached", MPV_FORMAT_FLAG)
        mpv_observe_property(ctx, 6, "core-idle", MPV_FORMAT_FLAG)
        mpv_observe_property(ctx, 7, "audio-params/channels", MPV_FORMAT_STRING)
        mpv_set_wakeup_callback(ctx, { raw in
            guard let raw = raw else { return }
            let me = Unmanaged<CouchMPVPlayer>.fromOpaque(raw).takeUnretainedValue()
            me.drain()
        }, Unmanaged.passUnretained(self).toOpaque())
    }

    private func set(_ name: String, _ value: String) {
        guard let ctx = mpv else { return }
        mpv_set_option_string(ctx, name, value)
    }

    private func command(_ args: [String]) {
        guard let ctx = mpv else { return }
        var cargs: [UnsafePointer<CChar>?] = args.map { UnsafePointer(strdup($0)) }
        cargs.append(nil)
        defer { for p in cargs where p != nil { free(UnsafeMutablePointer(mutating: p!)) } }
        mpv_command(ctx, &cargs)
    }

    private func setFlag(_ name: String, _ on: Bool) {
        guard let ctx = mpv else { return }
        var v: Int32 = on ? 1 : 0
        mpv_set_property(ctx, name, MPV_FORMAT_FLAG, &v)
    }

    private func getString(_ name: String) -> String? {
        guard let ctx = mpv, let c = mpv_get_property_string(ctx, name) else { return nil }
        defer { mpv_free(c) }
        return String(cString: c)
    }

    private func getInt(_ name: String) -> Int {
        guard let ctx = mpv else { return 0 }
        var v: Int64 = 0
        mpv_get_property(ctx, name, MPV_FORMAT_INT64, &v)
        return Int(v)
    }

    /// The title's picture shown while the stream was being found: gone for good once there's a stream
    /// (and it can't come back if its download lands late).
    private var pendingDone = false
    private func dropPendingArt() {
        pendingDone = true
        guard pendingArt.superview != nil else { return }
        UIView.animate(withDuration: 0.4, animations: { self.pendingArt.alpha = 0 }) { _ in self.pendingArt.removeFromSuperview() }
    }

    private func load(_ url: String) {
        if !url.isEmpty { dropPendingArt() }
        var opts: [String] = []
        if let s = config["startAt"] as? Double, s > 1 {
            opts.append("start=\(Int(s))")
        } else if let p = config["startPct"] as? Double, p > 0.01 {
            opts.append(String(format: "start=%.2f%%", p * 100))
        }
        // loadfile <url> replace <index> <options>  (mpv >= 0.38)
        command(opts.isEmpty ? ["loadfile", url, "replace"] : ["loadfile", url, "replace", "-1", opts.joined(separator: ",")])
    }

    /// Runs on mpv's wakeup thread; read everything queued.
    private func drain() {
        queue.async { [weak self] in
            guard let self = self else { return }
            while let ctx = self.mpv {
                guard let ev = mpv_wait_event(ctx, 0) else { break }
                let id = ev.pointee.event_id
                if id == MPV_EVENT_NONE { break }
                switch id {
                case MPV_EVENT_PROPERTY_CHANGE:
                    guard let data = ev.pointee.data else { continue }
                    let prop = data.assumingMemoryBound(to: mpv_event_property.self).pointee
                    let name = String(cString: prop.name)
                    var dbl: Double?
                    var flag: Bool?
                    if prop.format == MPV_FORMAT_DOUBLE, let p = prop.data { dbl = p.assumingMemoryBound(to: Double.self).pointee }
                    if prop.format == MPV_FORMAT_FLAG, let p = prop.data { flag = p.assumingMemoryBound(to: Int32.self).pointee != 0 }
                    DispatchQueue.main.async { self.property(name, dbl, flag) }
                #if DEBUG
                case MPV_EVENT_LOG_MESSAGE:
                    if let m = ev.pointee.data?.assumingMemoryBound(to: mpv_event_log_message.self).pointee {
                        NSLog("COUCH-MPV %@: %@", String(cString: m.prefix), String(cString: m.text).trimmingCharacters(in: .newlines))
                    }
                #endif
                case MPV_EVENT_END_FILE:
                    guard let data = ev.pointee.data else { continue }
                    let end = data.assumingMemoryBound(to: mpv_event_end_file.self).pointee
                    if end.reason == MPV_END_FILE_REASON_ERROR {
                        let msg = String(cString: mpv_error_string(end.error))
                        DispatchQueue.main.async { self.versionFailed(msg) }
                    }
                case MPV_EVENT_FILE_LOADED:
                    DispatchQueue.main.async {
                        self.dropPendingArt()
                        self.hadVideo = true
                        self.buffering = false
                        self.updateSpinner()
                        self.rebuildMenus()
                        self.fixAudioLanguage()
                        self.checkSound()
                        self.applySecond()
                        self.findSubs()
                        // ready to float from the start, so leaving the app just works
                        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { [weak self] in self?.pipReadyIfWanted() }
                    }
                case MPV_EVENT_SHUTDOWN:
                    return
                default:
                    break
                }
            }
        }
    }

    private func property(_ name: String, _ d: Double?, _ f: Bool?) {
        // (a source's "not ready" video, on its way out: nothing about it counts)
        if isCard, name == "time-pos" || name == "eof-reached" { return }
        switch name {
        case "time-pos":
            pos = d ?? pos
            // cutting a clip: the frame plays what's picked, round and round
            if panels.open == .clip {
                panels.at = pos
                if pos >= panels.end || pos < panels.start - 1.5 { command(["seek", String(format: "%.2f", panels.start), "absolute+exact"]) }
                return
            }
            // a clip plays its moment and stops there (carry on from it with Play)
            if let u = until, pos >= u {
                until = nil
                if !paused { togglePause() }
                note("That's the clip. Press play to keep watching.")
            }
            pipSync()
            showSkipSeg()
            if !scrubbing { Moments.shared.tick(pos, speed: speed) }
            if let p = peek, pos >= p.until + 0.4 || pos < p.until - 90 { endPeek() }
            if !scrubbing, duration > 0 { slider.value = Float(pos / duration) }
            updateTimes()
            report(force: false)
        case "duration":
            duration = d ?? duration
            if let d, notTheFilm(d) { return }
            momentMarks.duration = duration
            updateTimes()
            updateNowPlaying()
        case "audio-params/channels":
            applyVoices()
        case "pause":
            paused = f ?? paused
            pipSync()
            pipController?.invalidatePlaybackState()
            updatePlayButton()
            updateNowPlaying()
            report(force: true)
        case "paused-for-cache":
            buffering = f ?? false
            updateSpinner()
        case "eof-reached":
            if f == true {
                report(force: true)
                // (sleep at the end of this one: it stops here, nothing plays next)
                if sleepAtEnd {
                    sleepAtEnd = false
                    setSleep(nil)
                    command(["set", "pause", "yes"])
                    showChrome()
                    return
                }
                NotificationCenter.default.post(name: Note.ended, object: nil, userInfo: ["idle": Date().timeIntervalSince(self.lastTouch)])
            }
        default:
            break
        }
    }

    private func report(force: Bool) {
        if !force && abs(pos - lastReport) < 1 { return }
        lastReport = pos
        // the credits: offer what to watch next (once; not when another episode follows)
        let stay = config["stay"] as? String
        // a scene after the credits: say so as they start, and don't cover it
        if let stay, !stayTold, duration > 300, pos >= duration * 0.955, !paused {
            stayTold = true
            note(stay == "during" ? "Don't leave yet: there's a scene during the credits" : "Don't leave yet: there's a scene after the credits")
        }
        let end = stay == nil ? duration * 0.955 : duration - 2
        if !finaleShown, duration > 300, pos >= end, !finaleItems.isEmpty, config["hasNext"] as? Bool != true { showFinale() }
        checkNextUp()
        NotificationCenter.default.post(name: Note.progress, object: nil, userInfo: ["pos": pos, "duration": duration, "paused": paused])
        if force { updateNowPlaying() }
    }

    // MARK: a source's own little video, where the film should be

    /// Some sources answer with a short clip ("not ready yet", "try again later") instead of the film: with a
    /// spot to carry on from it's over at once, and the next episode comes on, and the one after that.
    private var isCard = false
    /// `long`: how long the title says it is, in seconds (0: nobody knows). The computer's rule is the same (`is_a_card`).
    static func card(_ length: Double, for long: Double) -> Bool {
        guard length > 0 else { return false }
        if long >= 20 * 60 { return length < 240 }
        return long > 0 ? length < 90 && length < long * 0.3 : length < 90
    }
    private func notTheFilm(_ length: Double) -> Bool {
        guard !isCard, let long = config["long"] as? Double, (config["url"] as? String)?.hasPrefix("http") == true, Self.card(length, for: long) else { return isCard }
        isCard = true
        hadVideo = false
        subsRun += 1
        pos = 0
        duration = 0
        command(["stop"])
        versionFailed("not ready", say: "That one isn't ready, trying another…", card: true)
        return true
    }

    #if DEBUG
    func checkTracks() -> String {
        subItems(tracks()).map { "\($0.title)\($0.on ? " (on)" : "")" }.joined(separator: ", ") + "; voices: \(voicesFor.isEmpty ? "off" : voicesFor); filters: \(getString("af") ?? "")"
    }
    #endif

    // MARK: clearer voices

    private var voicesFor = ""
    /// In a 5.1 or 7.1 mix people talk from the middle speaker: that one comes up and the rest step back. In stereo,
    /// what's the same on both sides (nearly always the voices) comes up over what isn't. Measured: about 6.7 dB more
    /// voice over the rest in surround, 2.3 in stereo. (The computer's stereo one needs filters this engine hasn't got.)
    static func voices(_ layout: String) -> String {
        let speakers = ["5.0": "FL FR FC BL BR", "5.0(side)": "FL FR FC SL SR", "5.1": "FL FR FC LFE BL BR", "5.1(side)": "FL FR FC LFE SL SR",
                        "6.1": "FL FR FC LFE BC SL SR", "7.0": "FL FR FC BL BR SL SR", "7.1": "FL FR FC LFE BL BR SL SR"]
        guard let s = speakers[layout] else {
            return "aformat=channel_layouts=stereo,pan=stereo|FL=0.65*FL+0.35*FR|FR=0.35*FL+0.65*FR,equalizer=f=60:t=o:w=1.2:g=-5"
        }
        let each = s.split(separator: " ").map { "\($0)=\($0 == "FC" ? "1.1" : "0.48")*\($0)" }.joined(separator: "|")
        // (aformat: another track with other speakers is turned into these, instead of there being no sound)
        return "aformat=channel_layouts=\(layout),pan=\(layout)|\(each)"
    }
    private func applyVoices(again: Bool = false) {
        let layout = getString("audio-params/channels") ?? ""
        let want = Prefs.voices && !layout.isEmpty ? layout : ""
        guard again || want != voicesFor else { return }
        if !voicesFor.isEmpty { command(["af", "remove", "@voice"]) }
        voicesFor = want
        guard !want.isEmpty, want != "mono" else { return }
        command(["af", "add", "@voice:lavfi=[\(Self.voices(want))]"])
    }

    // MARK: subtitles from your sources

    /// (its name in the player's own list: with none, that would be the file's)
    private static let sourced = "from your source"
    private var subsRun = 0
    /// in languages you didn't ask for: fetched when you open the list
    private var subsLeft: [AddonSubs.Sub] = []
    /// you've chosen in this film ("Off" stays chosen for the next episode too)
    private var subPicked = false
    private var subOff = false

    private func findSubs() {
        subsRun += 1
        subsLeft = []
        panels.looking = false
        let run = subsRun
        let id = config["shareId"] as? String ?? "", kind = config["shareType"] as? String ?? "movie"
        guard !id.isEmpty, !isCard, !NetPath.offline else { return }
        let file = config["filename"] as? String, size = config["size"] as? Int64
        let want = subWants
        Task { [weak self] in
            let all = await AddonSubs.list(kind: kind, id: id, filename: file, size: size)
            guard let self, self.subsRun == run, !all.isEmpty else { return }
            // your languages now (a few of each), the others once you go looking for them
            var first: [AddonSubs.Sub] = [], count: [String: Int] = [:]
            for s in all {
                let n = count[s.lang, default: 0]
                count[s.lang] = n + 1
                if want.contains(s.lang) { if n < 5 { first.append(s) } } else if n < 2, self.subsLeft.count < 60 { self.subsLeft.append(s) }
            }
            for l in want { await self.addFound(first.filter { $0.lang == l }, run: run) }
            if self.panels.open == .tracks { self.restOfSubs() }
        }
    }
    private var subWants: [String] {
        var out: [String] = []
        for l in config["subLangs"] as? [String] ?? [] where !out.contains(Dubs.code(l)) { out.append(Dubs.code(l)) }
        return out
    }
    private func addFound(_ subs: [AddonSubs.Sub], run: Int) async {
        guard !subs.isEmpty else { return }
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("source-subs", isDirectory: true)
        let files = await AddonSubs.fetch(subs, into: dir)
        // (closed, or on to something else, while they came)
        if subsRun == run, mpv != nil, !closing {
            for f in files { command(["sub-add", f.path, "auto", Self.sourced, f.lang]) }
            pickSub()
            if panels.open == .tracks { panels.subs = subItems(tracks()) }
        }
        // (the player has read them by now)
        for f in files { try? FileManager.default.removeItem(atPath: f.path) }
    }
    /// The one you'd want of what's on the list, if there's none on yet (or only one in a language you didn't ask for).
    private func pickSub() {
        guard !subPicked, !subOff, peek == nil else { return }
        let subs = tracks().filter { $0.type == "sub" && !$0.second }
        let want = subWants
        if let on = subs.first(where: \.selected), on.lang.isEmpty || want.contains(Dubs.code(on.lang)) { return }
        for w in want {
            guard let t = subs.first(where: { Dubs.code($0.lang) == w }) else { continue }
            command(["set", "sid", String(t.id)])
            applySecond()
            return
        }
    }
    private func restOfSubs() {
        guard !subsLeft.isEmpty else { return }
        let left = subsLeft.sorted { Self.language($0.lang) < Self.language($1.lang) }, run = subsRun
        subsLeft = []
        panels.looking = true
        Task { [weak self] in
            await self?.addFound(left, run: run)
            if self?.subsRun == run { self?.panels.looking = false }
        }
    }
    /// The panel's list: several that would read the same are numbered ("English 1", "English 2").
    private func subItems(_ all: [Track]) -> [PlayerPanels.Item] {
        let subs = all.filter { $0.type == "sub" }
        let many = Dictionary(grouping: subs, by: \.title).mapValues(\.count)
        var seen: [String: Int] = [:]
        return subs.map { t in
            seen[t.title, default: 0] += 1
            let title = many[t.title] ?? 1 > 1 ? "\(t.title) \(seen[t.title] ?? 1)" : t.title
            return .init(id: t.id, title: title, on: t.selected && !t.second && !subsHidden, second: t.second)
        }
    }

    /// This version won't play: couch quietly tries the next best one (a few times), and only says so if none do.
    private var fallbackWait: DispatchWorkItem?
    private func versionFailed(_ why: String, say: String = "That version wouldn't play, trying another…", card: Bool = false) {
        errorLabel.text = say
        errorLabel.isHidden = false
        buffering = true
        updateSpinner()
        NotificationCenter.default.post(name: .init("couch.player.streamfailed"), object: nil, userInfo: ["why": why, "card": card])
        fallbackWait?.cancel()
        let w = DispatchWorkItem { [weak self] in self?.noneLeft() }
        fallbackWait = w
        DispatchQueue.main.asyncAfter(deadline: .now() + 10, execute: w)
    }

    private func noneLeft() {
        fail(isCard ? "None of the places couch looks had this one ready to play. Try again in a bit."
                    : "This one won't play right now. Hold Play on its page to pick another version.")
    }

    private func fail(_ message: String) {
        fallbackWait?.cancel()
        buffering = false
        updateSpinner()
        errorLabel.text = message
        errorLabel.isHidden = false
        showChrome()
        NotificationCenter.default.post(name: Note.failed, object: nil, userInfo: ["message": message])
    }

    // MARK: actions

    @objc private func togglePause() {
        haptic(.light)
        did(paused ? "play" : "pause", pos)
        setFlag("pause", !paused)
        scheduleHide()
    }

    // MARK: "What did they say?"

    /// Skipped back a little with the subtitles off: they're up until the film's back where it was.
    private func peekSubs() {
        guard UserDefaults.standard.object(forKey: "subs.peek") as? Bool ?? true else { return }
        if let p = peek { peek = (max(p.until, pos), p.hidden); return }
        if subsHidden {
            guard tracks().contains(where: { $0.type == "sub" }) else { return }
            peek = (pos, true)
            command(["set", "sub-visibility", "yes"])
            return
        }
        let subs = tracks().filter { $0.type == "sub" }
        guard !subs.contains(where: \.selected) else { return }
        let two = { (s: String) in String(s.prefix(2)).lowercased() }
        for want in config["subLangs"] as? [String] ?? [] {
            if let t = subs.first(where: { !$0.lang.isEmpty && two($0.lang) == two(want) }) {
                peek = (pos, false)
                command(["set", "sid", String(t.id)])
                return
            }
        }
    }
    private func endPeek() {
        guard let p = peek else { return }
        peek = nil
        command(p.hidden ? ["set", "sub-visibility", "no"] : ["set", "sid", "no"])
    }

    @objc private func skipBack() {
        haptic(.light)
        peekSubs()
        did("seek", max(0, pos - Double(skipBy)))
        command(["seek", "-\(skipBy)", "relative"])
        scheduleHide()
    }

    @objc private func skipForward() {
        haptic(.light)
        did("seek", pos + Double(skipBy))
        command(["seek", "\(skipBy)", "relative"])
        scheduleHide()
    }

    /// something done by hand (not by the sync)
    private func did(_ action: String, _ at: Double) {
        NotificationCenter.default.post(name: Note.user, object: nil, userInfo: ["action": action, "pos": at])
    }

    // on a couch (watch together): the couch button (react, chat, leave) and hold-to-talk
    private var duckFrom: Double?
    /// where the clip being played ends (nil: playing as usual)
    private var until: Double?
    private let couchStack = UIStackView()
    private func buildCouch() {
        couchStack.axis = .vertical
        couchStack.spacing = 12
        couchStack.isHidden = true
        couchStack.translatesAutoresizingMaskIntoConstraints = false
        func round(_ symbol: String, _ label: String) -> UIButton {
            var c = UIButton.Configuration.plain()
            c.image = UIImage(systemName: symbol, withConfiguration: UIImage.SymbolConfiguration(pointSize: 17, weight: .semibold))
            c.baseForegroundColor = .warmWhite
            c.background.backgroundColor = UIColor.black.withAlphaComponent(0.45)
            c.background.cornerRadius = 23
            let b = UIButton(configuration: c)
            b.accessibilityLabel = label
            b.widthAnchor.constraint(equalToConstant: 46).isActive = true
            b.heightAnchor.constraint(equalToConstant: 46).isActive = true
            return b
        }
        let couch = round("person.2.fill", "The couch: react, say something, leave")
        couch.addTarget(self, action: #selector(couchTapped), for: .touchUpInside)
        let talk = round("mic.fill", "Hold to talk")
        talk.addTarget(self, action: #selector(talkDown(_:)), for: .touchDown)
        talk.addTarget(self, action: #selector(talkUp(_:)), for: [.touchUpInside, .touchUpOutside, .touchCancel])
        couchStack.addArrangedSubview(couch)
        couchStack.addArrangedSubview(talk)
        // (with the other controls: they come and go together, under the brightness button)
        chrome.addSubview(couchStack)
        NSLayoutConstraint.activate([
            couchStack.centerXAnchor.constraint(equalTo: brightnessBox.centerXAnchor),
            couchStack.topAnchor.constraint(equalTo: brightnessBox.bottomAnchor, constant: 12),
        ])
    }
    @objc private func couchTapped() {
        haptic(.light)
        NotificationCenter.default.post(name: .init("couch.player.couch"), object: nil)
    }
    @objc private func talkDown(_ b: UIButton) {
        haptic(.medium)
        b.configuration?.background.backgroundColor = UIColor.white
        b.configuration?.baseForegroundColor = .black
        NotificationCenter.default.post(name: .init("couch.player.talk"), object: nil, userInfo: ["on": true])
    }
    @objc private func talkUp(_ b: UIButton) {
        b.configuration?.background.backgroundColor = UIColor.black.withAlphaComponent(0.45)
        b.configuration?.baseForegroundColor = .warmWhite
        NotificationCenter.default.post(name: .init("couch.player.talk"), object: nil, userInfo: ["on": false])
    }

    /// a line that comes and goes at the top ("watching with Mari")
    private var noteLabel: UILabel?
    private func note(_ text: String) {
        noteLabel?.removeFromSuperview()
        let l = UILabel()
        l.text = "  \(text)  "
        l.font = .systemFont(ofSize: 14, weight: .semibold)
        l.textColor = .warmWhite
        l.backgroundColor = UIColor.black.withAlphaComponent(0.55)
        l.layer.cornerRadius = 15
        l.layer.masksToBounds = true
        l.textAlignment = .center
        l.translatesAutoresizingMaskIntoConstraints = false
        l.alpha = 0
        view.addSubview(l)
        NSLayoutConstraint.activate([
            l.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            l.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 14),
            l.heightAnchor.constraint(equalToConstant: 30),
            l.widthAnchor.constraint(lessThanOrEqualTo: view.widthAnchor, multiplier: 0.7),
        ])
        noteLabel = l
        UIView.animate(withDuration: 0.2) { l.alpha = 1 }
        DispatchQueue.main.asyncAfter(deadline: .now() + 3) { [weak self, weak l] in
            guard let l else { return }
            UIView.animate(withDuration: 0.4, animations: { l.alpha = 0 }) { _ in
                l.removeFromSuperview()
                if self?.noteLabel === l { self?.noteLabel = nil }
            }
        }
    }

    @objc private func close() {
        guard !closing else { return }
        closing = true
        haptic(.light)
        let data: [String: Any] = ["pos": pos, "duration": duration]
        teardown()
        lockedMask = nil
        rotate(to: .portrait)
        let scene = view.window?.windowScene
        // In the background (stopped from another device while the phone is locked) the dismissal's animation
        // doesn't finish until the app is opened again: say it's closed now, so nothing thinks a film is still on here.
        if UIApplication.shared.applicationState != .active {
            NotificationCenter.default.post(name: Note.closed, object: nil, userInfo: data)
            dismiss(animated: false)
            return
        }
        dismiss(animated: true) {
            NotificationCenter.default.post(name: Note.closed, object: nil, userInfo: data)
            // and once it's gone, the app itself turns upright (the player was the only sideways thing)
            if #available(iOS 16.0, *) {
                scene?.keyWindow?.rootViewController?.setNeedsUpdateOfSupportedInterfaceOrientations()
                if !Screen.roomy {
                    scene?.requestGeometryUpdate(.iOS(interfaceOrientations: .portrait)) { _ in }
                }
            }
        }
    }

    // MARK: next episode at the credits (a countdown, or tap)

    /// where corner buttons (skip, next episode) sit: higher while the controls show
    private var cornerBottoms: [NSLayoutConstraint] = []
    private let nextUpButton = UIButton(type: .system)
    private let creditsButton = UIButton(type: .system)
    private var nextUpStack: UIStackView?
    private var nextUpShown = false
    private var nextUpDismissed = false
    private var nextUpLeft = 0
    private var nextUpTimer: Timer?
    /// where the credits start (IntroDB's outro), else the last 40 seconds
    private var creditsStart: Double? {
        if let o = skips.first(where: { $0.kind == "outro" }) { return o.start }
        return duration > 300 ? duration - 40 : nil
    }
    private func checkNextUp() {
        guard config["hasNext"] as? Bool == true, let at = creditsStart, duration > 0 else { return }
        let inCredits = pos >= at && pos < duration - 1
        if inCredits && !nextUpShown && !nextUpDismissed { showNextUp() }
        else if !inCredits && nextUpShown { hideNextUp(); nextUpDismissed = false }
        else if !inCredits { nextUpDismissed = false }
    }
    private func buildNextUp() {
        var c = UIButton.Configuration.filled()
        c.baseBackgroundColor = .white
        c.baseForegroundColor = .black
        c.cornerStyle = .capsule
        c.image = UIImage(systemName: "forward.end.fill", withConfiguration: UIImage.SymbolConfiguration(pointSize: 12, weight: .bold))
        c.imagePlacement = .leading
        c.imagePadding = 8
        c.contentInsets = NSDirectionalEdgeInsets(top: 11, leading: 16, bottom: 11, trailing: 18)
        c.titleTextAttributesTransformer = UIConfigurationTextAttributesTransformer { a in var a = a; a.font = .monospacedDigitSystemFont(ofSize: 15, weight: .bold); return a }
        nextUpButton.configuration = c
        nextUpButton.addTarget(self, action: #selector(nextUpTapped), for: .touchUpInside)
        var w = UIButton.Configuration.plain()
        w.title = "Watch credits"
        w.baseForegroundColor = .warmWhite
        w.background.backgroundColor = UIColor.black.withAlphaComponent(0.45)
        w.cornerStyle = .capsule
        w.contentInsets = NSDirectionalEdgeInsets(top: 11, leading: 16, bottom: 11, trailing: 16)
        w.titleTextAttributesTransformer = UIConfigurationTextAttributesTransformer { a in var a = a; a.font = .systemFont(ofSize: 15, weight: .semibold); return a }
        creditsButton.configuration = w
        creditsButton.addTarget(self, action: #selector(watchCredits), for: .touchUpInside)
        let st = UIStackView(arrangedSubviews: [creditsButton, nextUpButton])
        st.spacing = 10
        st.alignment = .center
        st.translatesAutoresizingMaskIntoConstraints = false
        st.isHidden = true
        view.addSubview(st)
        let b = st.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor, constant: chromeVisible ? -92 : -26)
        cornerBottoms.append(b)
        NSLayoutConstraint.activate([st.trailingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.trailingAnchor, constant: -20), b])
        nextUpStack = st
    }
    private func showNextUp() {
        if nextUpStack == nil { buildNextUp() }
        guard let st = nextUpStack else { return }
        nextUpShown = true
        nextUpLeft = 10
        nextUpButton.configuration?.title = "Next Episode · \(nextUpLeft)"
        st.alpha = 0
        st.isHidden = false
        UIView.animate(withDuration: 0.3) { st.alpha = 1 }
        nextUpTimer?.invalidate()
        nextUpTimer = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self else { return }
                if self.paused { return }
                self.nextUpLeft -= 1
                if self.nextUpLeft <= 0 { self.nextUpTapped() }
                else { self.nextUpButton.configuration?.title = "Next Episode · \(self.nextUpLeft)" }
            }
        }
    }
    private func hideNextUp() {
        nextUpTimer?.invalidate()
        nextUpShown = false
        guard let st = nextUpStack, !st.isHidden else { return }
        UIView.animate(withDuration: 0.25, animations: { st.alpha = 0 }) { _ in st.isHidden = true }
    }
    @objc private func nextUpTapped() {
        hideNextUp()
        nextUpDismissed = true
        nextTapped()
    }
    @objc private func watchCredits() {
        hideNextUp()
        nextUpDismissed = true
    }

    // MARK: watch next (at the credits)

    private func buildFinale() {
        finalePanel.translatesAutoresizingMaskIntoConstraints = false
        finalePanel.backgroundColor = UIColor.black.withAlphaComponent(0.72)
        finalePanel.layer.cornerRadius = 20
        finalePanel.layer.cornerCurve = .continuous
        finalePanel.alpha = 0
        finalePanel.isHidden = true
        let title = UILabel()
        title.text = "Watch next"
        title.font = .preferredFont(forTextStyle: .headline)
        title.textColor = .white
        let x = UIButton(type: .system)
        x.setImage(UIImage(systemName: "xmark"), for: .normal)
        x.tintColor = .white
        x.accessibilityLabel = "Close"
        x.addTarget(self, action: #selector(dismissFinale), for: .touchUpInside)
        let head = UIStackView(arrangedSubviews: [title, UIView(), x])
        head.axis = .horizontal
        let scroll = UIScrollView()
        scroll.showsHorizontalScrollIndicator = false
        finaleRow.axis = .horizontal
        finaleRow.spacing = 10
        finaleRow.translatesAutoresizingMaskIntoConstraints = false
        scroll.addSubview(finaleRow)
        let col = UIStackView(arrangedSubviews: [head, scroll])
        col.axis = .vertical
        col.spacing = 10
        col.translatesAutoresizingMaskIntoConstraints = false
        finalePanel.addSubview(col)
        view.addSubview(finalePanel)
        let safe = view.safeAreaLayoutGuide
        NSLayoutConstraint.activate([
            finalePanel.leadingAnchor.constraint(equalTo: safe.leadingAnchor, constant: 12),
            finalePanel.trailingAnchor.constraint(equalTo: safe.trailingAnchor, constant: -12),
            finalePanel.bottomAnchor.constraint(equalTo: safe.bottomAnchor, constant: -12),
            col.leadingAnchor.constraint(equalTo: finalePanel.leadingAnchor, constant: 14),
            col.trailingAnchor.constraint(equalTo: finalePanel.trailingAnchor, constant: -14),
            col.topAnchor.constraint(equalTo: finalePanel.topAnchor, constant: 12),
            col.bottomAnchor.constraint(equalTo: finalePanel.bottomAnchor, constant: -12),
            scroll.heightAnchor.constraint(equalToConstant: 150),
            finaleRow.leadingAnchor.constraint(equalTo: scroll.contentLayoutGuide.leadingAnchor),
            finaleRow.trailingAnchor.constraint(equalTo: scroll.contentLayoutGuide.trailingAnchor),
            finaleRow.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor),
            finaleRow.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor),
            finaleRow.heightAnchor.constraint(equalTo: scroll.frameLayoutGuide.heightAnchor),
        ])
    }

    private func showFinale() {
        finaleShown = true
        finaleRow.arrangedSubviews.forEach { $0.removeFromSuperview() }
        for (i, it) in finaleItems.prefix(10).enumerated() {
            let b = UIButton(type: .custom)
            b.tag = i
            b.backgroundColor = UIColor(white: 0.16, alpha: 1)
            b.layer.cornerRadius = 8
            b.layer.cornerCurve = .continuous
            b.clipsToBounds = true
            b.imageView?.contentMode = .scaleAspectFill
            b.contentHorizontalAlignment = .fill
            b.contentVerticalAlignment = .fill
            b.accessibilityLabel = it["title"] as? String
            b.addTarget(self, action: #selector(pickedFinale(_:)), for: .touchUpInside)
            b.translatesAutoresizingMaskIntoConstraints = false
            b.widthAnchor.constraint(equalToConstant: 100).isActive = true
            finaleRow.addArrangedSubview(b)
            if let p = it["poster"] as? String, let u = URL(string: p) {
                URLSession.shared.dataTask(with: u) { [weak b] d, _, _ in
                    guard let d, let img = UIImage(data: d) else { return }
                    DispatchQueue.main.async { b?.setImage(img, for: .normal) }
                }.resume()
            }
        }
        finalePanel.isHidden = false
        UIView.animate(withDuration: 0.35) { self.finalePanel.alpha = 1 }
    }

    private func hideFinale() {
        guard !finalePanel.isHidden else { return }
        UIView.animate(withDuration: 0.25) { self.finalePanel.alpha = 0 } completion: { _ in self.finalePanel.isHidden = true }
    }

    @objc private func dismissFinale() {
        haptic(.light)
        hideFinale()
    }

    @objc private func pickedFinale(_ b: UIButton) {
        let items = finaleItems
        guard b.tag < items.count, let id = items[b.tag]["id"] as? String else { return }
        haptic(.light)
        hideFinale()
        report(force: true)
        NotificationCenter.default.post(name: Note.pick, object: nil, userInfo: ["id": id, "type": items[b.tag]["type"] as? String ?? "movie"])
    }

    @objc private func toggleFill() {
        haptic(.light)
        fill.toggle()
        set("panscan", fill ? "1.0" : "0.0")
        command(["set", "panscan", fill ? "1.0" : "0.0"])
        scheduleHide()
    }

    @objc private func sliderBegan() {
        scrubbing = true
        hideTimer?.invalidate()
    }

    @objc private func sliderMoved() {
        guard duration > 0 else { return }
        let t = Double(slider.value) * duration
        remainLabel.text = Self.fmt(t)
    }

    @objc private func sliderEnded() {
        scrubbing = false
        guard duration > 0 else { return }
        did("seek", Double(slider.value) * duration)
        command(["seek", String(Double(slider.value) * duration), "absolute"])
        haptic(.light)
        scheduleHide()
    }

    @objc private func tapped(_ g: UITapGestureRecognizer) {
        if episodesOpen { return closeEpisodes() }
        chromeVisible ? hideChrome() : showChrome()
    }

    @objc private func doubleTapped(_ g: UITapGestureRecognizer) {
        let x = g.location(in: view).x
        if x < view.bounds.width / 3 { skipBack(); seekFlash(forward: false) }
        else if x > view.bounds.width * 2 / 3 { skipForward(); seekFlash(forward: true) }
        // (the middle does nothing: a pause is the button's)
    }

    // the double-tap overlay: a soft arc on that side, chevrons that run, and how far ("20 seconds" on a second double tap)
    private var flashViews: [Bool: UIView] = [:]
    private var flashTotal: [Bool: Int] = [:]
    private var flashWork: [Bool: DispatchWorkItem] = [:]
    private func seekFlash(forward: Bool) {
        haptic(.light)
        let total = (flashViews[forward] != nil ? (flashTotal[forward] ?? 0) : 0) + skipBy
        flashTotal[forward] = total
        let box: UIView
        if let v = flashViews[forward] { box = v } else {
            box = UIView()
            box.isUserInteractionEnabled = false
            box.backgroundColor = UIColor.white.withAlphaComponent(0.12)
            box.translatesAutoresizingMaskIntoConstraints = false
            let icon = UIImageView(image: UIImage(systemName: forward ? "chevron.forward.2" : "chevron.backward.2",
                                                  withConfiguration: UIImage.SymbolConfiguration(pointSize: 26, weight: .light)))
            icon.tintColor = .white
            icon.tag = 1
            let label = UILabel()
            label.tag = 2
            label.font = .systemFont(ofSize: 14, weight: .medium)
            label.textColor = .white
            let col = UIStackView(arrangedSubviews: [icon, label])
            col.axis = .vertical
            col.alignment = .center
            col.spacing = 6
            col.translatesAutoresizingMaskIntoConstraints = false
            box.addSubview(col)
            view.insertSubview(box, belowSubview: chrome)
            NSLayoutConstraint.activate([
                box.topAnchor.constraint(equalTo: view.topAnchor), box.bottomAnchor.constraint(equalTo: view.bottomAnchor),
                box.widthAnchor.constraint(equalTo: view.widthAnchor, multiplier: 0.36),
                forward ? box.trailingAnchor.constraint(equalTo: view.trailingAnchor) : box.leadingAnchor.constraint(equalTo: view.leadingAnchor),
                col.centerYAnchor.constraint(equalTo: box.centerYAnchor),
                col.centerXAnchor.constraint(equalTo: box.centerXAnchor, constant: forward ? 14 : -14),
            ])
            view.layoutIfNeeded()
            // (an arc: the box's inner edge is a wide curve)
            let r = box.bounds.height * 0.9
            let m = CAShapeLayer()
            let path = UIBezierPath()
            if forward {
                path.move(to: CGPoint(x: box.bounds.width, y: 0)); path.addLine(to: CGPoint(x: box.bounds.width * 0.28, y: 0))
                path.addQuadCurve(to: CGPoint(x: box.bounds.width * 0.28, y: box.bounds.height), controlPoint: CGPoint(x: -box.bounds.width * 0.18, y: box.bounds.height / 2))
                path.addLine(to: CGPoint(x: box.bounds.width, y: box.bounds.height))
            } else {
                path.move(to: .zero); path.addLine(to: CGPoint(x: box.bounds.width * 0.72, y: 0))
                path.addQuadCurve(to: CGPoint(x: box.bounds.width * 0.72, y: box.bounds.height), controlPoint: CGPoint(x: box.bounds.width * 1.18, y: box.bounds.height / 2))
                path.addLine(to: CGPoint(x: 0, y: box.bounds.height))
            }
            _ = r
            path.close()
            m.path = path.cgPath
            box.layer.mask = m
            box.alpha = 0
            flashViews[forward] = box
        }
        (box.viewWithTag(2) as? UILabel)?.text = "\(total) seconds"
        UIView.animate(withDuration: 0.15) { box.alpha = 1 }
        if let icon = box.viewWithTag(1) {
            icon.transform = CGAffineTransform(translationX: forward ? -8 : 8, y: 0)
            icon.alpha = 0.4
            UIView.animate(withDuration: 0.35, delay: 0, usingSpringWithDamping: 0.6, initialSpringVelocity: 0) {
                icon.transform = .identity; icon.alpha = 1
            }
        }
        flashWork[forward]?.cancel()
        let w = DispatchWorkItem { [weak self] in
            UIView.animate(withDuration: 0.3, animations: { box.alpha = 0 }) { _ in
                box.removeFromSuperview()
                self?.flashViews[forward] = nil
                self?.flashTotal[forward] = 0
            }
        }
        flashWork[forward] = w
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.8, execute: w)
    }

    // seeking with the buttons: a pill at the top like the 2x one, "+20s" when tapped again
    @objc private func skipBackTapped() { skipBack(); seekToast(-skipBy) }
    @objc private func skipForwardTapped() { skipForward(); seekToast(skipBy) }
    private var toastPill: UIView?
    private var toastTotal = 0
    private var toastWork: DispatchWorkItem?
    private func seekToast(_ by: Int) {
        if toastPill == nil || (toastTotal > 0) != (by > 0) { toastTotal = 0 }
        toastTotal += by
        let label: UILabel
        let icon: UIImageView
        if let row = toastPill as? UIStackView, let l = row.arrangedSubviews.compactMap({ $0 as? UILabel }).first,
           let i = row.arrangedSubviews.compactMap({ $0 as? UIImageView }).first {
            label = l; icon = i
        } else {
            icon = UIImageView()
            icon.tintColor = .white
            label = UILabel()
            label.font = .monospacedDigitSystemFont(ofSize: 15, weight: .semibold)
            label.textColor = .white
            let row = UIStackView(arrangedSubviews: [icon, label])
            row.spacing = 6
            row.alignment = .center
            row.isLayoutMarginsRelativeArrangement = true
            row.layoutMargins = UIEdgeInsets(top: 8, left: 14, bottom: 8, right: 14)
            row.backgroundColor = UIColor.black.withAlphaComponent(0.55)
            row.layer.cornerRadius = 17
            row.isUserInteractionEnabled = false
            row.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(row)
            NSLayoutConstraint.activate([
                row.centerXAnchor.constraint(equalTo: view.centerXAnchor),
                row.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 18),
            ])
            row.alpha = 0
            row.transform = CGAffineTransform(scaleX: 0.9, y: 0.9)
            UIView.animate(withDuration: 0.2) { row.alpha = 1; row.transform = .identity }
            toastPill = row
        }
        icon.image = UIImage(systemName: by > 0 ? "forward.fill" : "backward.fill", withConfiguration: UIImage.SymbolConfiguration(pointSize: 12, weight: .semibold))
        label.text = (toastTotal > 0 ? "+" : "−") + "\(abs(toastTotal))s"
        toastWork?.cancel()
        let w = DispatchWorkItem { [weak self] in
            guard let row = self?.toastPill else { return }
            self?.toastPill = nil
            UIView.animate(withDuration: 0.25, animations: { row.alpha = 0 }) { _ in row.removeFromSuperview() }
        }
        toastWork = w
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.9, execute: w)
    }

    // MARK: hold for 2x

    private var heldFrom: Double?
    private var fastPill: UIView?
    @objc private func held(_ g: UILongPressGestureRecognizer) {
        switch g.state {
        case .began:
            guard !paused, heldFrom == nil else { return }
            heldFrom = speed
            command(["set", "speed", "2"])
            haptic(.medium)
            showFastPill(true)
        case .ended, .cancelled, .failed:
            guard let was = heldFrom else { return }
            heldFrom = nil
            command(["set", "speed", String(format: "%.3f", was)])
            showFastPill(false)
        default: break
        }
    }
    /// "2x ▶▶" at the top while it's held, so it's plain why it's fast
    private func showFastPill(_ on: Bool) {
        if on {
            fastPill?.removeFromSuperview()
            let icon = UIImageView(image: UIImage(systemName: "forward.fill", withConfiguration: UIImage.SymbolConfiguration(pointSize: 12, weight: .semibold)))
            icon.tintColor = .white
            let label = UILabel()
            label.text = "2x"
            label.font = .monospacedDigitSystemFont(ofSize: 15, weight: .semibold)
            label.textColor = .white
            let row = UIStackView(arrangedSubviews: [label, icon])
            row.spacing = 6
            row.alignment = .center
            row.isLayoutMarginsRelativeArrangement = true
            row.layoutMargins = UIEdgeInsets(top: 8, left: 14, bottom: 8, right: 14)
            row.backgroundColor = UIColor.black.withAlphaComponent(0.55)
            row.layer.cornerRadius = 17
            row.isUserInteractionEnabled = false
            row.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(row)
            NSLayoutConstraint.activate([
                row.centerXAnchor.constraint(equalTo: view.centerXAnchor),
                row.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 18),
            ])
            row.alpha = 0
            row.transform = CGAffineTransform(scaleX: 0.9, y: 0.9)
            UIView.animate(withDuration: 0.22) { row.alpha = 1; row.transform = .identity }
            // (the arrow breathes while it's held)
            UIView.animate(withDuration: 0.6, delay: 0, options: [.repeat, .autoreverse, .allowUserInteraction]) { icon.alpha = 0.35 }
            fastPill = row
        } else if let row = fastPill {
            fastPill = nil
            UIView.animate(withDuration: 0.2, animations: { row.alpha = 0 }) { _ in row.removeFromSuperview() }
        }
    }

    @objc private func pinched(_ g: UIPinchGestureRecognizer) {
        guard g.state == .ended else { return }
        if (g.scale > 1.1 && !fill) || (g.scale < 0.9 && fill) { toggleFill() }
    }

    /// A swipe down never quits the film (the X does). If the picture can
    /// float, that's what it does.
    @objc private func swipedDown() {
        if let c = pipController, pipCtx != nil, !c.isPictureInPictureActive, c.isPictureInPicturePossible { c.startPictureInPicture() }
    }

    // MARK: new episode in the same player

    @objc private func loadNew(_ n: Notification) {
        skips = []
        showSkipSeg()
        guard let cfg = n.userInfo?["config"] as? NSDictionary, let url = cfg["url"] as? String else { return }
        fallbackWait?.cancel()
        let wasPending = config["pending"] as? Bool == true
        config = cfg
        dropPendingArt()
        if wasPending { loadArtwork() }
        titleLabel.text = Self.title(cfg)
        rating = cfg["rating"] as? Int ?? 0
        updateRating()
        nextButton.isHidden = !(cfg["hasNext"] as? Bool ?? false)
        hideFinale()
        finaleShown = false
        stayTold = false
        peek = nil
        isCard = false
        subPicked = false
        command(["set", "secondary-sid", "no"])
        openMoments()
        hideNextUp()
        nextUpDismissed = false
        episodesButton.isHidden = episodes.isEmpty
        episodesTable.reloadData()
        errorLabel.isHidden = true
        buffering = true
        pos = 0
        duration = 0
        slider.value = 0
        updateSpinner()
        closeEpisodes()
        let h = cfg["headers"] as? [String: String] ?? [:]
        command(["set", "http-header-fields", h.map { "\($0.key): \($0.value.replacingOccurrences(of: ",", with: "\\,"))" }.joined(separator: ",")])
        load(url)
        updateNowPlaying()
    }

    /// Remote control from the page (watch together follows the host).
    @objc private func control(_ n: Notification) {
        guard let u = n.userInfo, let action = u["action"] as? String else { return }
        switch action {
        case "pause":
            let want = (u["value"] as? Bool) ?? !paused
            command(["set", "pause", want ? "yes" : "no"])
        case "seek":
            if let t = u["value"] as? Double { command(["seek", String(format: "%.3f", t), "absolute"]) }
        case "skip":
            if let by = u["value"] as? Double { command(["seek", String(Int(by)), "relative"]) }
        case "skips":
            // this episode's intro / recap times: Skip buttons while they're on
            skips = ((u["value"] as? [[String: Any]]) ?? []).compactMap { d in
                guard let k = d["kind"] as? String, let a = d["start"] as? Double, let b = d["end"] as? Double else { return nil }
                return (k, a, b)
            }
        case "fail":
            // (opened before a stream was found, and none was)
            fail((u["value"] as? String) ?? "This one won't play right now.")
        case "speed":
            if let v = u["value"] as? Double { command(["set", "speed", String(format: "%.3f", v)]) }
        case "duck":
            // someone's talking on the couch: the film dips, then comes back
            let on = u["value"] as? Bool ?? false
            if on, duckFrom == nil {
                let now = Double(getString("volume") ?? "100") ?? 100
                duckFrom = now
                command(["set", "volume", String(format: "%.0f", now * 0.35)])
            } else if !on, let was = duckFrom {
                duckFrom = nil
                command(["set", "volume", String(format: "%.0f", was)])
            }
        case "session":
            couchStack.isHidden = !(u["value"] as? Bool ?? false)
            setBrightness(open: couchStack.isHidden)
        case "note":
            if let t = u["value"] as? String { note(t) }
        case "until":
            until = u["value"] as? Double
        case "next":
            nextTapped()
        case "still":
            askStill()
        case "stop":
            close()
        default:
            break
        }
    }

    @objc private func rateTapped(_ b: UIButton) {
        let v = b.tag
        rating = rating == v ? 0 : v
        haptic(rating == 2 ? .heavy : .light)
        updateRating()
        UIView.animate(withDuration: 0.12, animations: { b.transform = CGAffineTransform(scaleX: 1.25, y: 1.25) }) { _ in
            UIView.animate(withDuration: 0.35, delay: 0, usingSpringWithDamping: 0.45, initialSpringVelocity: 4) { b.transform = .identity }
        }
        NotificationCenter.default.post(name: Note.rate, object: nil, userInfo: ["value": rating])
        scheduleHide()
    }

    private func updateRating() {
        let syms = [-1: ("hand.thumbsdown", "hand.thumbsdown.fill"), 1: ("hand.thumbsup", "hand.thumbsup.fill"), 2: ("heart", "heart.fill")]
        for (v, b) in rateButtons {
            let on = rating == v
            let (off, fill) = syms[v] ?? ("circle", "circle.fill")
            b.setImage(UIImage(systemName: on ? fill : off, withConfiguration: UIImage.SymbolConfiguration(pointSize: 18, weight: .semibold)), for: .normal)
            b.tintColor = on ? (v == 2 ? .neon : .lamp) : .warmWhite
            b.superview?.backgroundColor = on ? UIColor.white.withAlphaComponent(0.2) : UIColor.white.withAlphaComponent(0.1)
        }
    }

    // MARK: Picture in Picture

    /// Into Picture in Picture. mpv's Metal picture can't be floated by the
    /// system, so for as long as it floats mpv draws on the CPU instead, at
    /// a small size, into a sample-buffer layer (subtitles included).
    /// Settings → "Picture in Picture when you leave": the picture is drawn
    /// the floatable way from the first frame. Not for HDR films (drawn on
    /// the CPU their colours would be wrong): those float from the button.
    private func pipReadyIfWanted() {
        guard config["autoPip"] as? Bool ?? true, pipCtx == nil, mpv != nil, !closing else { return }
        let gamma = getString("video-params/gamma") ?? ""
        guard gamma != "pq", gamma != "hlg" else { return }
        enterPip(float: false)
    }

    @objc private func pipTapped() {
        haptic(.light)
        // already drawn the floatable way: float it
        if let c = pipController, pipCtx != nil {
            if !c.isPictureInPictureActive { c.startPictureInPicture() }
            return
        }
        enterPip(float: true)
    }

    /// `float`: go into Picture in Picture now (the button). Otherwise only
    /// get ready, at full quality, so leaving the app floats it.
    private func enterPip(float: Bool) {
        guard AVPictureInPictureController.isPictureInPictureSupported(), let ctx = mpv, pipCtx == nil, hadVideo else { return }
        let w = getInt("dwidth"), h = getInt("dheight")
        let aspect = w > 0 && h > 0 ? Double(w) / Double(h) : 16.0 / 9
        // small when it only floats; the film's own height (up to 1080) when it's also the full picture
        pipH = float ? 480 : min(1080, max(480, h > 0 ? h : 720))
        pipH -= pipH % 2
        pipW = max(2, Int((Double(pipH) * aspect / 2).rounded()) * 2)
        pipAuto = !float

        var made: OpaquePointer?
        var params = [mpv_render_param(type: MPV_RENDER_PARAM_API_TYPE, data: UnsafeMutableRawPointer(pipAPI)),
                      mpv_render_param(type: MPV_RENDER_PARAM_INVALID, data: nil)]
        guard mpv_render_context_create(&made, ctx, &params) >= 0, let rc = made else { return }
        pipCtx = rc
        hold?.drawer = rc
        mpv_render_context_set_update_callback(rc, { raw in
            guard let raw else { return }
            let me = Unmanaged<CouchMPVPlayer>.fromOpaque(raw).takeUnretainedValue()
            me.pipQueue.async { [weak me] in me?.pipRender() }
        }, Unmanaged.passUnretained(self).toOpaque())

        let layer = AVSampleBufferDisplayLayer()
        // its clock follows the film, so the floating picture shows how far in it is
        var tb: CMTimebase?
        CMTimebaseCreateWithSourceClock(allocator: nil, sourceClock: CMClockGetHostTimeClock(), timebaseOut: &tb)
        if let tb {
            CMTimebaseSetTime(tb, time: CMTime(seconds: pos, preferredTimescale: 600))
            CMTimebaseSetRate(tb, rate: paused ? 0 : 1)
            layer.controlTimebase = tb
        }
        pipClock = tb
        pipFrames = 0
        layer.videoGravity = .resizeAspect
        layer.frame = view.bounds
        layer.backgroundColor = UIColor.black.cgColor
        view.layer.insertSublayer(layer, above: metalLayer)
        pipLayer = layer

        // frames the CPU can read, drawn by mpv's own renderer
        mpv_set_property_string(ctx, "hwdec", "videotoolbox-copy")
        mpv_set_property_string(ctx, "vo", "libmpv")

        let c = AVPictureInPictureController(contentSource: .init(sampleBufferDisplayLayer: layer, playbackDelegate: self))
        c.delegate = self
        // (while it's ready, leaving the app floats it too)
        c.canStartPictureInPictureAutomaticallyFromInline = true
        pipController = c
        pipWanted = float
        pipWatch = c.observe(\.isPictureInPicturePossible, options: [.initial, .new]) { [weak self] c, _ in
            DispatchQueue.main.async {
                guard let self, self.pipWanted, c.isPictureInPicturePossible else { return }
                self.pipWanted = false
                c.startPictureInPicture()
            }
        }
        guard float else { return }
        // it never became possible (no frame came): back to the full picture
        DispatchQueue.main.asyncAfter(deadline: .now() + 5) { [weak self] in
            guard let self, self.pipWanted else { return }
            self.pipWanted = false
            self.endPiP()
        }
        hideChrome()
    }

    /// One frame for the floating picture (on pipQueue).
    private func pipRender() {
        guard let rc = pipCtx, let layer = pipLayer else { return }
        guard mpv_render_context_update(rc) & UInt64(MPV_RENDER_UPDATE_FRAME.rawValue) != 0 else { return }
        var made: CVPixelBuffer?
        CVPixelBufferCreate(nil, pipW, pipH, kCVPixelFormatType_32BGRA, [kCVPixelBufferIOSurfacePropertiesKey: [:] as CFDictionary] as CFDictionary, &made)
        guard let pb = made else { return }
        CVPixelBufferLockBaseAddress(pb, [])
        var size: [Int32] = [Int32(pipW), Int32(pipH)]
        var stride: Int = CVPixelBufferGetBytesPerRow(pb)
        let base = CVPixelBufferGetBaseAddress(pb)
        let drew: Int32 = size.withUnsafeMutableBufferPointer { sp in
            withUnsafeMutablePointer(to: &stride) { st in
                var p = [mpv_render_param(type: MPV_RENDER_PARAM_SW_SIZE, data: UnsafeMutableRawPointer(sp.baseAddress)),
                         mpv_render_param(type: MPV_RENDER_PARAM_SW_FORMAT, data: UnsafeMutableRawPointer(pipFormat)),
                         mpv_render_param(type: MPV_RENDER_PARAM_SW_STRIDE, data: UnsafeMutableRawPointer(st)),
                         mpv_render_param(type: MPV_RENDER_PARAM_SW_POINTER, data: base),
                         mpv_render_param(type: MPV_RENDER_PARAM_INVALID, data: nil)]
                return mpv_render_context_render(rc, &p)
            }
        }
        CVPixelBufferUnlockBaseAddress(pb, [])
        guard drew >= 0 else { return }
        var desc: CMVideoFormatDescription?
        CMVideoFormatDescriptionCreateForImageBuffer(allocator: nil, imageBuffer: pb, formatDescriptionOut: &desc)
        guard let desc else { return }
        var timing = CMSampleTimingInfo(duration: .invalid, presentationTimeStamp: pipClock.map { CMTimebaseGetTime($0) } ?? CMClockGetTime(CMClockGetHostTimeClock()), decodeTimeStamp: .invalid)
        var out: CMSampleBuffer?
        CMSampleBufferCreateReadyWithImageBuffer(allocator: nil, imageBuffer: pb, formatDescription: desc, sampleTiming: &timing, sampleBufferOut: &out)
        guard let sb = out else { return }
        // shown the moment it arrives (mpv already timed it)
        if let all = CMSampleBufferGetSampleAttachmentsArray(sb, createIfNecessary: true), CFArrayGetCount(all) > 0 {
            let d = unsafeBitCast(CFArrayGetValueAtIndex(all, 0), to: CFMutableDictionary.self)
            CFDictionarySetValue(d, Unmanaged.passUnretained(kCMSampleAttachmentKey_DisplayImmediately).toOpaque(), Unmanaged.passUnretained(kCFBooleanTrue).toOpaque())
        }
        if layer.status == .failed { layer.flush() }
        layer.enqueue(sb)
        // the button means "float it now": ask again once there's a picture to float
        pipFrames += 1
        if !pipAuto, pipFrames == 2 || pipFrames == 12 || pipFrames == 40 {
            DispatchQueue.main.async { [weak self] in
                guard let self, let c = self.pipController, self.pipCtx != nil, !c.isPictureInPictureActive else { return }
                c.startPictureInPicture()
            }
        }
    }

    /// The floating picture's clock, set to where the film is.
    private func pipSync() {
        guard let tb = pipClock else { return }
        let rate: Float64 = paused || buffering ? 0 : 1
        if CMTimebaseGetRate(tb) != rate { CMTimebaseSetRate(tb, rate: rate) }
        if abs(CMTimebaseGetTime(tb).seconds - pos) > 0.75 {
            CMTimebaseSetTime(tb, time: CMTime(seconds: pos, preferredTimescale: 600))
            pipController?.invalidatePlaybackState()
        }
    }
    fileprivate var pipRange: CMTimeRange {
        // the whole film, so there's a real progress line (not "LIVE")
        duration > 1 ? CMTimeRange(start: .zero, duration: CMTime(seconds: duration, preferredTimescale: 600)) : CMTimeRange(start: .negativeInfinity, duration: .positiveInfinity)
    }
    /// Back from floating. Drawn the floatable way all along: nothing to
    /// switch (no stall). Floated from the button: back to the Metal picture.
    fileprivate func pipDidEnd() { if pipAuto { showChrome() } else { endPiP() } }
    fileprivate var pipIsPaused: Bool { paused }
    fileprivate func pipSetPlaying(_ on: Bool) { if paused == on { togglePause() } }
    fileprivate func pipSkip(_ by: Double) { if by.isFinite { command(["seek", String(Int(by)), "relative"]) } }

    /// Out of Picture in Picture: mpv goes back to its full Metal picture.
    private func endPiP() {
        guard let rc = pipCtx else { return }
        pipCtx = nil
        hold?.drawer = nil
        pipWanted = false
        pipWatch = nil
        pipController = nil
        pipClock = nil
        if let ctx = mpv {
            mpv_set_property_string(ctx, "vo", "gpu-next")
            mpv_set_property_string(ctx, "hwdec", "videotoolbox")
        }
        let layer = pipLayer
        pipLayer = nil
        pipQueue.async {
            mpv_render_context_set_update_callback(rc, nil, nil)
            mpv_render_context_free(rc)
            DispatchQueue.main.async { layer?.removeFromSuperlayer() }
        }
        // (the Metal output starts clean, at the size the screen has now)
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { [weak self] in
            guard let self, self.mpv != nil, self.pipCtx == nil else { return }
            self.set("vid", "no")
            self.set("vid", "auto")
        }
        showChrome()
    }

    /// "What's this song?": couch listens for a few seconds and says what's playing.
    @objc private func songTapped() {
        haptic(.light)
        if songCard == nil {
            let c = makeSongCard()
            addChild(c)
            c.view.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(c.view)
            NSLayoutConstraint.activate([
                c.view.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 56),
                c.view.trailingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.trailingAnchor, constant: -16),
            ])
            c.didMove(toParent: self)
            songCard = c
        }
        if let v = songCard?.view { view.bringSubviewToFront(v) }
        SongFinder.shared.listen(titleId: config["shareId"] as? String, at: pos)
    }

    /// Clip: a panel to pick where the moment starts and ends (45 seconds at
    /// most), then keep it with your clips or share it. Part of couch Pro.
    @objc private func clipTapped() {
        guard panels.open == .none, duration > 5 else { return }
        guard Account.shared.pro else { note("Clips are part of couch Pro"); return }
        haptic(.medium)
        clipFrom = pos
        // the two minutes around now to cut from; the clip starts as the last 20 seconds
        let lo = max(0, pos - 75), hi = min(duration, pos + 45)
        panels.span = lo ... max(lo + 4, hi)
        panels.start = max(lo, pos - 20)
        panels.end = max(panels.start + PlayerPanels.shortest, pos)
        panels.at = panels.start
        // the film steps back into a frame in the middle of the screen
        let m = PlayerPanels.margins(landscape: view.bounds.width > view.bounds.height)
        set("video-margin-ratio-left", String(format: "%.3f", m.0))
        set("video-margin-ratio-top", String(format: "%.3f", m.1))
        set("video-margin-ratio-right", String(format: "%.3f", m.2))
        set("video-margin-ratio-bottom", String(format: "%.3f", m.3))
        set("sub-visibility", "no")
        command(["seek", String(format: "%.2f", panels.start), "absolute+exact"])
        if paused { togglePause() }
        panels.paused = false
        openPanel(.clip)
    }

    private func clipDone(_ what: String) {
        let a = panels.start, b = panels.end
        for side in ["left", "top", "right", "bottom"] { set("video-margin-ratio-\(side)", "0") }
        set("sub-visibility", subsHidden ? "no" : "yes")
        closePanel()
        if what == "save" || what == "share" {
            // its first frame for the thumbnail: to the start, a moment to land, the picture, then back where you were
            let id = UUID().uuidString
            let shot = Clipbook.thumbs.appendingPathComponent("\(id).jpg").path
            let back = clipFrom
            command(["seek", String(format: "%.2f", a), "absolute+exact"])
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.45) { [weak self] in
                self?.command(["screenshot-to-file", shot, "video"])
                self?.command(["seek", String(format: "%.2f", back), "absolute"])
            }
            NotificationCenter.default.post(name: Note.clip, object: nil, userInfo: ["start": a, "end": b, "id": id])
            haptic(.rigid)
            if what == "save" { note("Saved to your clips") }
        } else {
            command(["seek", String(format: "%.2f", clipFrom), "absolute"])
        }
        if what == "share" {
            if !paused { togglePause() }
            shareMoment(at: Int(a))
        } else if paused { togglePause() }
    }

    // MARK: panels (Audio & Subtitles, Speed, the clip editor)

    private func openPanel(_ which: PlayerPanels.Open) {
        hideTimer?.invalidate()
        if panelHost == nil {
            panels.pickAudio = { [weak self] id in self?.command(["set", "aid", String(id)]) }
            panels.pickSub = { [weak self] id in
                guard let self else { return }
                self.peek = nil
                self.subPicked = true
                self.subOff = id == nil
                // (off in Settings hides them: choosing one here is asking to see it)
                if self.subsHidden, id != nil {
                    self.subsHidden = false
                    self.command(["set", "sub-visibility", "yes"])
                }
                self.command(["set", "sid", id.map(String.init) ?? "no"])
            }
            panels.pickSecond = { [weak self] id in self?.pickSecond(id) }
            panels.leaveMoment = { [weak self] e, t in self?.leaveMoment(e, t) }
            panels.nudgeSubs = { [weak self] by in
                self?.command(["add", "sub-delay", String(by)])
                self?.command(["add", "secondary-sub-delay", String(by)])
            }
            panels.addSubFile = { [weak self] in self?.pickSubFile() }
            panels.setVoices = { [weak self] on in
                Prefs.voices = on
                self?.applyVoices(again: true)
            }
            panels.another = { [weak self] in
                self?.panels.close()
                NotificationCenter.default.post(name: .init("couch.player.another"), object: nil)
            }
            panels.setSpeed = { [weak self] v in
                self?.command(["set", "speed", String(v)])
                self?.speed = v
                self?.updateSpeedTitle()
            }
            panels.seek = { [weak self] t in self?.command(["seek", String(format: "%.2f", t), "absolute+exact"]) }
            panels.togglePause = { [weak self] in
                guard let self else { return }
                self.togglePause()
                self.panels.paused = self.paused
            }
            panels.clipDone = { [weak self] what in self?.clipDone(what) }
            panels.close = { [weak self] in self?.closePanel() }
            let h = UIHostingController(rootView: PlayerPanelsView(model: panels))
            h.view.backgroundColor = .clear
            panelHost = h
        }
        guard let h = panelHost else { return }
        if h.parent == nil {
            addChild(h)
            h.view.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(h.view)
            NSLayoutConstraint.activate([
                h.view.topAnchor.constraint(equalTo: view.topAnchor), h.view.bottomAnchor.constraint(equalTo: view.bottomAnchor),
                h.view.leadingAnchor.constraint(equalTo: view.leadingAnchor), h.view.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            ])
            h.didMove(toParent: self)
        }
        view.bringSubviewToFront(h.view)
        panels.open = which
        chromeVisible = false
        UIView.animate(withDuration: 0.2) { self.chrome.alpha = 0 }
        set("sub-pos", "100")
    }

    private func closePanel() {
        guard panels.open != .none else { return }
        panels.open = .none
        // (after its fade: off the screen, so the film's own controls get their touches back)
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) { [weak self] in
            guard let self, self.panels.open == .none, let h = self.panelHost, h.parent != nil else { return }
            h.willMove(toParent: nil)
            h.view.removeFromSuperview()
            h.removeFromParent()
        }
        showChrome()
    }

    /// Your own subtitles, from Files: copied in, added to the film and switched on.
    private func pickSubFile() {
        let kinds = ["srt", "vtt", "ass", "ssa", "sub"].compactMap { UTType(filenameExtension: $0) } + [.plainText]
        let p = UIDocumentPickerViewController(forOpeningContentTypes: kinds, asCopy: true)
        p.allowsMultipleSelection = false
        p.delegate = subPicker
        subPicker.picked = { [weak self] url in self?.addSub(url) }
        (presentedViewController ?? self).present(p, animated: true)
    }

    private func addSub(_ url: URL) {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("subs", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let to = dir.appendingPathComponent(UUID().uuidString + "-" + url.lastPathComponent)
        do {
            try FileManager.default.copyItem(at: url, to: to)
        } catch {
            note("couldn't open that file")
            return
        }
        let name = url.deletingPathExtension().lastPathComponent
        subsHidden = false
        subPicked = true
        command(["set", "sub-visibility", "yes"])
        command(["sub-add", to.path, "select", String(name.prefix(40))])
        haptic(.light)
        note("Subtitles added")
        // hosting: your guests are asked if they want them too
        if Together.shared.hosting, let data = try? Data(contentsOf: to) {
            let text = String(data: data, encoding: .utf8) ?? String(data: data, encoding: .windowsCP1252) ?? ""
            if !text.isEmpty {
                let file = url.lastPathComponent
                Task { @MainActor in
                    if let err = await Together.shared.shareSubs(name: file, text: text) { self.note(err) } else { self.note("Offered to your guests") }
                }
            }
        }
        // (the panel's list, with the new one on)
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { [weak self] in
            guard let self else { return }
            self.panels.subs = self.subItems(self.tracks())
        }
    }
    private let subPicker = SubPicker()

    @objc private func addSubNote(_ n: Notification) {
        guard let path = n.userInfo?["path"] as? String else { return }
        let name = (n.userInfo?["name"] as? String) ?? "Subtitles"
        subsHidden = false
        subPicked = true
        command(["set", "sub-visibility", "yes"])
        command(["sub-add", path, "select", String(name.prefix(40))])
        note("Subtitles on")
    }

    @objc private func tracksTapped() {
        let all = tracks()
        panels.audio = all.filter { $0.type == "audio" }.map { .init(id: $0.id, title: $0.title, on: $0.selected) }
        panels.subs = subItems(all)
        panels.voices = Prefs.voices
        restOfSubs()
        haptic(.light)
        openPanel(.tracks)
    }

    // MARK: a second language

    /// The one you chose stays on from film to film.
    private func pickSecond(_ id: Int?) {
        command(["set", "secondary-sid", id.map(String.init) ?? "no"])
        let lang = id.flatMap { i in tracks().first { $0.type == "sub" && $0.id == i }?.lang } ?? ""
        UserDefaults.standard.set(lang, forKey: "subs.second")
    }
    private func applySecond() {
        let want = String((UserDefaults.standard.string(forKey: "subs.second") ?? "").prefix(2)).lowercased()
        let subs = tracks().filter { $0.type == "sub" }
        guard !want.isEmpty, !subs.contains(where: \.second), let first = subs.first(where: \.selected),
              String(first.lang.prefix(2)).lowercased() != want,
              let t = subs.first(where: { String($0.lang.prefix(2)).lowercased() == want }) else { return }
        command(["set", "secondary-sid", String(t.id)])
    }

    // MARK: moments

    private func openMoments(again: Bool = false) {
        let m = Moments.shared
        m.changed = { [weak self] in self?.momentMarks.set(Moments.on ? Moments.shared.list : []) }
        m.show = { [weak self] m, left in self?.pop(m, left: left) }
        let id = config["shareId"] as? String ?? ""
        momentButton.isHidden = !Account.shared.crew || !(id.hasPrefix("tt") || id.hasPrefix("kitsu"))
        m.open(id, again: again)
        momentMarks.set(Moments.on ? m.list : [])
    }
    @objc private func momentTapped() {
        haptic(.light)
        // (you press it when it happens, and pick after: that second is the one you mean)
        panels.momentAt = max(0, pos - 0.8)
        openPanel(.moment)
    }
    private func leaveMoment(_ emoji: String, _ text: String) {
        haptic(.rigid)
        let at = panels.momentAt
        closePanel()
        Task { @MainActor [weak self] in
            if let why = await Moments.shared.leave(at: at, emoji: emoji, text: text) { self?.note(why) }
        }
    }
    /// It comes up at the bottom left, stays a few seconds, and goes.
    private func pop(_ m: LeftMoment, left: Bool) {
        weak var me: MomentBubble?
        let b = MomentBubble(m, left: left) { [weak self] in
            Moments.shared.undo(m)
            if let me { self?.drop(me) }
        }
        me = b
        while momentStack.arrangedSubviews.count > 2, let first = momentStack.arrangedSubviews.first { first.removeFromSuperview() }
        momentStack.addArrangedSubview(b)
        view.bringSubviewToFront(momentStack)
        b.alpha = 0
        b.transform = CGAffineTransform(translationX: 0, y: 18)
        UIView.animate(withDuration: 0.5, delay: 0, usingSpringWithDamping: 0.86, initialSpringVelocity: 0) {
            b.alpha = 1
            b.transform = .identity
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 6) { [weak self, weak b] in if let b { self?.drop(b) } }
    }
    private func drop(_ b: UIView) {
        UIView.animate(withDuration: 0.35, animations: {
            b.alpha = 0
            b.transform = CGAffineTransform(translationX: 0, y: 8)
        }) { _ in b.removeFromSuperview() }
    }

    @objc private func speedTapped() {
        panels.speed = speed
        haptic(.light)
        openPanel(.speed)
    }

    /// The link to a spot in this film or episode (it opens couch right there).
    private func shareMoment(at: Int) {
        guard let id = config["shareId"] as? String, let type = config["shareType"] as? String,
              let safe = id.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) else { return }
        var name = URLComponents()
        name.queryItems = [.init(name: "n", value: config["title"] as? String ?? ""), .init(name: "at", value: String(at))]
        guard let link = URL(string: "https://midnite.club/t/\(type)/\(safe)\(name.string ?? "")") else { return }
        let words = "\(Self.title(config)) at \(Self.fmt(Double(at)))"
        let sheet = UIActivityViewController(activityItems: [words, link], applicationActivities: nil)
        sheet.popoverPresentationController?.sourceView = clipButton
        sheet.completionWithItemsHandler = { [weak self] _, _, _, _ in self?.scheduleHide() }
        present(sheet, animated: true)
    }

    @objc private func toggleLock() {
        haptic(.light)
        if lockedMask != nil {
            lockedMask = nil
        } else {
            let o = view.window?.windowScene?.interfaceOrientation ?? .landscapeRight
            lockedMask = o == .landscapeLeft ? .landscapeLeft : .landscapeRight
        }
        if #available(iOS 16.0, *) { setNeedsUpdateOfSupportedInterfaceOrientations() }
        lockButton.setImage(UIImage(systemName: lockedMask != nil ? "lock.rotation" : "lock.rotation.open", withConfiguration: UIImage.SymbolConfiguration(pointSize: 20, weight: .semibold)), for: .normal)
        lockButton.tintColor = lockedMask != nil ? .lamp : .warmWhite
        scheduleHide()
    }

    @objc private func brightnessChanged() {
        UIScreen.main.brightness = CGFloat(brightness.value)
        scheduleHide()
        collapseBrightnessLater()
    }

    // brightness: a sun button that opens into the slider, and closes again on its own
    private lazy var brightnessHeight = brightnessBox.heightAnchor.constraint(equalToConstant: 46)
    private var brightnessOpen = false
    private var brightnessTimer: Timer?
    /// alone (no watch together under it) the slider just stays open with the controls
    private var brightnessStaysOpen: Bool { couchStack.isHidden }
    @objc private func brightnessTapped() {
        if brightnessStaysOpen && brightnessOpen { return }
        setBrightness(open: !brightnessOpen)
    }
    private func setBrightness(open: Bool) {
        guard open != brightnessOpen else { if open { collapseBrightnessLater() }; return }
        brightnessOpen = open
        if open { brightness.value = Float(UIScreen.main.brightness); haptic(.light) }
        brightness.isUserInteractionEnabled = open
        brightnessHeight.constant = open ? 170 : 46
        UIView.animate(withDuration: 0.32, delay: 0, usingSpringWithDamping: 0.86, initialSpringVelocity: 0) {
            self.brightness.alpha = open ? 1 : 0
            self.view.layoutIfNeeded()
        }
        if open { collapseBrightnessLater(); scheduleHide() } else { brightnessTimer?.invalidate() }
    }
    private func collapseBrightnessLater() {
        brightnessTimer?.invalidate()
        if brightnessStaysOpen { return }
        brightnessTimer = Timer.scheduledTimer(withTimeInterval: 3, repeats: false) { [weak self] _ in
            MainActor.assumeIsolated { self?.setBrightness(open: false) }
        }
    }

    @objc private func nextTapped() {
        haptic(.light)
        NotificationCenter.default.post(name: Note.next, object: nil)
    }

    @objc private func episodesTapped() {
        haptic(.light)
        episodesOpen ? closeEpisodes() : openEpisodes()
    }

    private func openEpisodes() {
        episodesOpen = true
        hideTimer?.invalidate()
        episodesTable.reloadData()
        if let i = episodes.firstIndex(where: { ($0["current"] as? Bool) == true }) {
            episodesTable.scrollToRow(at: IndexPath(row: i, section: 0), at: .middle, animated: false)
        }
        episodesTrailing?.constant = 0
        UIView.animate(withDuration: 0.45, delay: 0, usingSpringWithDamping: 0.86, initialSpringVelocity: 0) { self.episodesPanel.alpha = 1; self.view.layoutIfNeeded() }
    }

    private func closeEpisodes() {
        guard episodesOpen else { return }
        episodesOpen = false
        episodesTrailing?.constant = 520
        UIView.animate(withDuration: 0.3) { self.view.layoutIfNeeded() } completion: { _ in if !self.episodesOpen { self.episodesPanel.alpha = 0 } }
        scheduleHide()
    }

    private func teardown() {
        hideTimer?.invalidate()
        UIApplication.shared.isIdleTimerDisabled = false
        MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
        let rc = MPRemoteCommandCenter.shared()
        [rc.playCommand, rc.pauseCommand, rc.togglePlayPauseCommand, rc.skipForwardCommand, rc.skipBackwardCommand, rc.changePlaybackPositionCommand].forEach { $0.removeTarget(nil) }
        guard let ctx = mpv else { return }
        mpv = nil
        mpv_set_wakeup_callback(ctx, nil, nil)
        hold?.drawer = pipCtx
        pipCtx = nil
        pipWatch = nil
        pipController?.stopPictureInPicture()
        pipController = nil
        pipLayer?.removeFromSuperlayer()
        pipLayer = nil
        // (it ends mpv, then lets go of the layer)
        hold = nil
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }

    // Audio keeps playing with the screen off or the app in the background;
    // the picture comes back when you return.
    @objc private func didEnterBackground() {
        // (in Picture in Picture the picture is the point: leave it running)
        guard pipCtx == nil else { return }
        set("vid", "no")
        command(["set", "vid", "no"])
    }

    @objc private func willEnterForeground() {
        guard pipCtx == nil else { return }
        command(["set", "vid", "auto"])
    }

    // MARK: menus (native UIMenu)

    private func tracks() -> [Track] {
        let n = getInt("track-list/count")
        var out: [Track] = []
        for i in 0..<n {
            let type = getString("track-list/\(i)/type") ?? ""
            let id = getInt("track-list/\(i)/id")
            let lang = getString("track-list/\(i)/lang") ?? ""
            var title = getString("track-list/\(i)/title") ?? ""
            if title == Self.sourced { title = "" }
            let codec = getString("track-list/\(i)/codec") ?? ""
            let sel = getString("track-list/\(i)/selected") == "yes"
            // (mpv calls both subtitles selected: the second one is 1)
            let second = type == "sub" && sel && getString("track-list/\(i)/main-selection") == "1"
            let name = [Self.language(lang), title].filter { !$0.isEmpty }.joined(separator: " · ")
            out.append(Track(id: id, type: type, title: name.isEmpty ? (codec.isEmpty ? "Track \(id)" : codec.uppercased()) : name, selected: sel, second: second, lang: lang))
        }
        return out
    }

    /// a release with several sound tracks that starts on a dub (Russian, say) when there's one in a
    /// language you want: switch to that (by the track's language, or its name when it has none)
    private func fixAudioLanguage() {
        let wanted = (config["audioLangs"] as? [String]) ?? ["eng"]
        let names = ["eng": ["english", "eng"], "ara": ["arabic"], "fre": ["french"], "spa": ["spanish"], "ger": ["german"], "ita": ["italian"], "jpn": ["japanese"], "kor": ["korean"]]
        let n = getInt("track-list/count")
        var audio: [(id: Int, lang: String, title: String, sel: Bool)] = []
        for i in 0..<n where getString("track-list/\(i)/type") == "audio" {
            audio.append((getInt("track-list/\(i)/id"), (getString("track-list/\(i)/lang") ?? "").lowercased(),
                          (getString("track-list/\(i)/title") ?? "").lowercased(), getString("track-list/\(i)/selected") == "yes"))
        }
        guard audio.count > 1 else { return }
        func speaks(_ t: (id: Int, lang: String, title: String, sel: Bool), _ w: String) -> Bool {
            t.lang.hasPrefix(String(w.prefix(2))) || (names[w] ?? []).contains { t.title.contains($0) }
        }
        guard let cur = audio.first(where: { $0.sel }), !wanted.contains(where: { speaks(cur, $0) }) else { return }
        for w in wanted {
            if let good = audio.first(where: { speaks($0, w) }) { command(["set", "aid", String(good.id)]); return }
        }
    }

    /// a copy whose sound is all in languages you didn't ask for (a dub that didn't say so in its name):
    /// couch looks for another one
    private func checkSound() {
        guard config["chosen"] as? Bool == true else { return }
        let wanted = Set(((config["audioLangs"] as? [String]) ?? ["eng"]).map { Dubs.code($0) })
        var spoken: [String] = []
        for i in 0..<getInt("track-list/count") where getString("track-list/\(i)/type") == "audio" {
            var l = Dubs.code(getString("track-list/\(i)/lang") ?? "")
            let title = getString("track-list/\(i)/title") ?? ""
            if l.isEmpty || l == "und", title.range(of: "\\p{Script=Cyrillic}", options: .regularExpression) != nil { l = "rus" }
            // (one that doesn't say, or is one of yours: it stays)
            if l.isEmpty || ["und", "mis", "mul", "zxx"].contains(l) || wanted.contains(l) { return }
            if title.lowercased().contains("english") || title.lowercased().contains("original") { return }
            spoken.append(l)
        }
        guard let first = spoken.first else { return }
        NotificationCenter.default.post(name: .init("couch.player.foreign"), object: nil, userInfo: ["lang": first, "name": Self.language(first)])
    }

    private func rebuildMenus() {
        // (panels of couch's own, not the system's menus)
        for (b, act) in [(tracksButton, #selector(tracksTapped)), (speedButton, #selector(speedTapped))] {
            b.menu = nil
            b.showsMenuAsPrimaryAction = false
            b.removeTarget(self, action: act, for: .touchUpInside)
            b.addTarget(self, action: act, for: .touchUpInside)
        }
    }

    private var speed: Double = 1
    private func updateSpeedTitle() {
        let portrait = view.bounds.height > view.bounds.width
        let s = speed == 1 ? "1x" : String(format: "%gx", speed)
        speedButton.configuration?.title = portrait ? nil : "Speed (\(s))"
    }

    // MARK: Now Playing / remote control

    private func startAudioSession() {
        let s = AVAudioSession.sharedInstance()
        try? s.setCategory(.playback, mode: .moviePlayback)
        // surround tracks go out as surround: AirPods Pro / Max (and Beats)
        // turn that into Spatial Audio with head tracking
        try? s.setSupportsMultichannelContent(true)
        try? s.setActive(true)
        let nc = NotificationCenter.default
        nc.addObserver(self, selector: #selector(routeChanged(_:)), name: AVAudioSession.routeChangeNotification, object: nil)
        nc.addObserver(self, selector: #selector(interrupted(_:)), name: AVAudioSession.interruptionNotification, object: nil)
        UIApplication.shared.isIdleTimerDisabled = true
    }

    /// AirPods taken off / headphones unplugged: pause instead of blasting the speaker.
    @objc private func routeChanged(_ n: Notification) {
        guard let r = (n.userInfo?[AVAudioSessionRouteChangeReasonKey] as? UInt).flatMap(AVAudioSession.RouteChangeReason.init(rawValue:)) else { return }
        if r == .oldDeviceUnavailable { DispatchQueue.main.async { self.setFlag("pause", true) } }
    }

    /// A call or Siri: pause, and carry on after if the system says so.
    @objc private func interrupted(_ n: Notification) {
        guard let t = (n.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt).flatMap(AVAudioSession.InterruptionType.init(rawValue:)) else { return }
        DispatchQueue.main.async {
            if t == .began {
                self.setFlag("pause", true)
            } else if let o = n.userInfo?[AVAudioSessionInterruptionOptionKey] as? UInt, AVAudioSession.InterruptionOptions(rawValue: o).contains(.shouldResume) {
                try? AVAudioSession.sharedInstance().setActive(true)
                self.setFlag("pause", false)
            }
        }
    }

    private func setupRemoteCommands() {
        let rc = MPRemoteCommandCenter.shared()
        rc.playCommand.addTarget { [weak self] _ in self?.setFlag("pause", false); return .success }
        rc.pauseCommand.addTarget { [weak self] _ in self?.setFlag("pause", true); return .success }
        rc.togglePlayPauseCommand.addTarget { [weak self] _ in self?.togglePause(); return .success }
        rc.skipForwardCommand.preferredIntervals = [NSNumber(value: skipBy)]
        rc.skipBackwardCommand.preferredIntervals = [NSNumber(value: skipBy)]
        rc.skipForwardCommand.addTarget { [weak self] _ in self?.command(["seek", "\(self?.skipBy ?? 10)", "relative"]); return .success }
        rc.skipBackwardCommand.addTarget { [weak self] _ in self?.command(["seek", "-\(self?.skipBy ?? 10)", "relative"]); return .success }
        // AirPods stem: double press = next episode (or +10 s), triple = back 10 s
        rc.nextTrackCommand.addTarget { [weak self] _ in
            guard let self else { return .commandFailed }
            if self.config["hasNext"] as? Bool == true { self.nextTapped() } else { self.command(["seek", "\(self.skipBy)", "relative"]) }
            return .success
        }
        rc.previousTrackCommand.addTarget { [weak self] _ in self?.command(["seek", "-\(self?.skipBy ?? 10)", "relative"]); return .success }
        // (off, so the Lock Screen shows the back / forward 10 buttons, not track arrows)
        rc.nextTrackCommand.isEnabled = false
        rc.previousTrackCommand.isEnabled = false
        rc.skipForwardCommand.isEnabled = true
        rc.skipBackwardCommand.isEnabled = true
        rc.changePlaybackPositionCommand.isEnabled = true
        rc.changePlaybackPositionCommand.addTarget { [weak self] e in
            guard let e = e as? MPChangePlaybackPositionCommandEvent else { return .commandFailed }
            self?.command(["seek", String(e.positionTime), "absolute"])
            return .success
        }
    }

    private var artwork: MPMediaItemArtwork?
    private let pendingArt = UIImageView()

    private func loadArtwork() {
        guard let s = config["artwork"] as? String, let url = URL(string: s), url.scheme?.hasPrefix("http") == true else { return }
        URLSession.shared.dataTask(with: url) { [weak self] data, _, _ in
            guard let data = data, let img = UIImage(data: data) else { return }
            let tint = Self.chameleon(img)
            DispatchQueue.main.async {
                self?.artwork = MPMediaItemArtwork(boundsSize: img.size) { _ in img }
                self?.updateNowPlaying()
                if let tint { self?.paintBar(tint) }
                if self?.pendingDone == false, self?.pendingArt.superview != nil, self?.pendingArt.image == nil {
                    self?.pendingArt.image = img
                    self?.pendingArt.alpha = 0
                    UIView.animate(withDuration: 0.3) { self?.pendingArt.alpha = 0.45 }
                }
            }
        }.resume()
    }

    /// chameleon, like on PC: the bar runs from one colour of the picture to another
    private func paintBar(_ c: (UIColor, UIColor)) {
        let size = CGSize(width: 64, height: 4)
        let img = UIGraphicsImageRenderer(size: size).image { ctx in
            let g = CGGradient(colorsSpace: CGColorSpaceCreateDeviceRGB(), colors: [c.0.cgColor, c.1.cgColor] as CFArray, locations: [0, 1])!
            UIBezierPath(roundedRect: CGRect(origin: .zero, size: size), cornerRadius: 2).addClip()
            ctx.cgContext.drawLinearGradient(g, start: .zero, end: CGPoint(x: size.width, y: 0), options: [])
        }
        slider.setMinimumTrackImage(img.resizableImage(withCapInsets: UIEdgeInsets(top: 0, left: 2, bottom: 0, right: 2), resizingMode: .stretch), for: .normal)
        slider.setThumbImage(Self.thumb(c.1, 13), for: .normal)
        slider.setThumbImage(Self.thumb(c.1, 22), for: .highlighted)
    }

    /// two colours from the picture: its left and right halves, the bold pixels counting most, made bright enough for a bar
    nonisolated static func chameleon(_ img: UIImage) -> (UIColor, UIColor)? {
        guard let cg = img.cgImage else { return nil }
        let w = 32, h = 18
        var px = [UInt8](repeating: 0, count: w * h * 4)
        guard let ctx = CGContext(data: &px, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: CGColorSpaceCreateDeviceRGB(),
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        ctx.draw(cg, in: CGRect(x: 0, y: 0, width: w, height: h))
        func half(_ from: Int, _ to: Int) -> UIColor {
            var acc = [CGFloat](repeating: 0, count: 3), ws: CGFloat = 0
            for y in 0..<h { for x in from..<to {
                let i = (y * w + x) * 4
                let r = CGFloat(px[i]) / 255, g = CGFloat(px[i + 1]) / 255, b = CGFloat(px[i + 2]) / 255
                let mx = max(r, g, b), mn = min(r, g, b)
                let wt = 0.05 + (mx - mn) * 3 + mx * 0.2
                acc[0] += r * wt; acc[1] += g * wt; acc[2] += b * wt; ws += wt
            } }
            let c = UIColor(red: acc[0] / ws, green: acc[1] / ws, blue: acc[2] / ws, alpha: 1)
            var hu: CGFloat = 0, sa: CGFloat = 0, br: CGFloat = 0, al: CGFloat = 0
            c.getHue(&hu, saturation: &sa, brightness: &br, alpha: &al)
            return UIColor(hue: hu, saturation: min(1, max(sa * 1.35, 0.35)), brightness: max(br, 0.85), alpha: 1)
        }
        return (half(0, w / 2), half(w / 2, w))
    }

    private func updateNowPlaying() {
        var info: [String: Any] = [
            MPMediaItemPropertyTitle: (config["title"] as? String).map { "couch - \($0)" } ?? "couch",
            MPNowPlayingInfoPropertyElapsedPlaybackTime: pos,
            MPNowPlayingInfoPropertyPlaybackRate: paused ? 0.0 : 1.0,
            MPNowPlayingInfoPropertyMediaType: MPNowPlayingInfoMediaType.video.rawValue,
        ]
        if let s = config["subtitle"] as? String, !s.isEmpty { info[MPMediaItemPropertyArtist] = s }
        if duration > 0 { info[MPMediaItemPropertyPlaybackDuration] = duration }
        if let a = artwork { info[MPMediaItemPropertyArtwork] = a }
        MPNowPlayingInfoCenter.default().nowPlayingInfo = info
    }

    // MARK: UI

    private func glass(_ radius: CGFloat) -> UIVisualEffectView {
        let v: UIVisualEffectView
        if #available(iOS 26.0, *) {
            let g = UIGlassEffect()
            g.isInteractive = true
            v = UIVisualEffectView(effect: g)
        } else {
            v = UIVisualEffectView(effect: UIBlurEffect(style: .systemUltraThinMaterialDark))
        }
        v.layer.cornerRadius = radius
        v.layer.cornerCurve = .continuous
        v.clipsToBounds = true
        v.overrideUserInterfaceStyle = .dark
        return v
    }

    private func iconButton(_ b: UIButton, _ symbol: String, point: CGFloat, action: Selector?) {
        b.translatesAutoresizingMaskIntoConstraints = false
        b.setImage(UIImage(systemName: symbol, withConfiguration: UIImage.SymbolConfiguration(pointSize: point, weight: .semibold)), for: .normal)
        b.tintColor = .warmWhite
        if let a = action { b.addTarget(self, action: a, for: .touchUpInside) }
    }

    /// The labelled options along the bottom ("Speed (1x)", "Episodes"…).
    private func option(_ b: UIButton, _ symbol: String, _ title: String, action: Selector?) {
        var c = UIButton.Configuration.plain()
        c.image = UIImage(systemName: symbol, withConfiguration: UIImage.SymbolConfiguration(pointSize: 17, weight: .semibold))
        c.imagePadding = 7
        c.title = title
        c.titleLineBreakMode = .byClipping // one line, never wrapped
        c.baseForegroundColor = .warmWhite
        c.contentInsets = NSDirectionalEdgeInsets(top: 8, leading: 7, bottom: 8, trailing: 7)
        c.titleTextAttributesTransformer = UIConfigurationTextAttributesTransformer { a in
            var a = a
            a.font = .systemFont(ofSize: 14, weight: .semibold)
            return a
        }
        b.configuration = c
        b.setContentCompressionResistancePriority(.required, for: .horizontal)
        b.setContentHuggingPriority(.required, for: .horizontal)
        b.accessibilityLabel = title
        if let a = action { b.addTarget(self, action: a, for: .touchUpInside) }
    }

    private func buildUI() {
        chrome.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(chrome)
        // shade top and bottom so the controls read on any frame
        let shade = CAGradientLayer()
        // (and a slight veil over all of it while they show)
        shade.colors = [UIColor.black.withAlphaComponent(0.62).cgColor, UIColor.black.withAlphaComponent(0.16).cgColor, UIColor.black.withAlphaComponent(0.16).cgColor, UIColor.black.withAlphaComponent(0.72).cgColor]
        shade.locations = [0, 0.28, 0.6, 1]
        let shadeView = GradientView(gradient: shade)
        shadeView.translatesAutoresizingMaskIntoConstraints = false
        shadeView.isUserInteractionEnabled = false
        chrome.addSubview(shadeView)

        // top left: X, then "S1:E3 "Title""
        titleLabel.text = Self.title(config)
        titleLabel.font = .systemFont(ofSize: 17, weight: .bold)
        titleLabel.textColor = .warmWhite
        titleLabel.numberOfLines = 2
        titleLabel.lineBreakMode = .byTruncatingTail
        titleLabel.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)

        // top right: rotation lock, close
        iconButton(lockButton, "lock.rotation.open", point: 20, action: #selector(toggleLock))
        iconButton(closeButton, "xmark", point: 18, action: #selector(CouchMPVPlayer.close))
        closeButton.setPreferredSymbolConfiguration(UIImage.SymbolConfiguration(pointSize: 18, weight: .light), forImageIn: .normal)
        closeButton.accessibilityLabel = "Close"
        for b in [lockButton, closeButton] {
            b.widthAnchor.constraint(equalToConstant: 44).isActive = true
            b.heightAnchor.constraint(equalToConstant: 44).isActive = true
        }
        let spacer = UIView()
        spacer.setContentHuggingPriority(.defaultLow, for: .horizontal)
        // AirPods / AirPlay picker
        let route = AVRoutePickerView()
        route.tintColor = .warmWhite
        route.activeTintColor = .white
        route.prioritizesVideoDevices = false
        route.widthAnchor.constraint(equalToConstant: 44).isActive = true
        route.heightAnchor.constraint(equalToConstant: 44).isActive = true
        iconButton(pipButton, "pip.enter", point: 20, action: #selector(pipTapped))
        pipButton.accessibilityLabel = "Picture in Picture"
        pipButton.isHidden = !AVPictureInPictureController.isPictureInPictureSupported()
        pipButton.widthAnchor.constraint(equalToConstant: 44).isActive = true
        pipButton.heightAnchor.constraint(equalToConstant: 44).isActive = true
        // what's this song: up here beside AirPlay
        iconButton(songButton, "shazam.logo", point: 20, action: #selector(songTapped))
        songButton.accessibilityLabel = "What's this song"
        songButton.widthAnchor.constraint(equalToConstant: 44).isActive = true
        songButton.heightAnchor.constraint(equalToConstant: 44).isActive = true
        // sleep: up here too, an icon with its menu
        var sc = UIButton.Configuration.plain()
        sc.image = UIImage(systemName: "moon.zzz", withConfiguration: UIImage.SymbolConfiguration(pointSize: 20, weight: .semibold))
        sc.baseForegroundColor = .warmWhite
        sc.contentInsets = .zero
        sleepButton.configuration = sc
        sleepButton.accessibilityLabel = "Sleep"
        sleepButton.showsMenuAsPrimaryAction = true
        sleepButton.menu = sleepMenu()
        sleepButton.translatesAutoresizingMaskIntoConstraints = false
        sleepButton.widthAnchor.constraint(equalToConstant: 44).isActive = true
        sleepButton.heightAnchor.constraint(equalToConstant: 44).isActive = true
        // (no PiP button: leaving the app floats the picture by itself)
        iconButton(momentButton, "face.smiling", point: 20, action: #selector(momentTapped))
        momentButton.accessibilityLabel = "Leave a moment for your friends"
        momentButton.widthAnchor.constraint(equalToConstant: 44).isActive = true
        momentButton.heightAnchor.constraint(equalToConstant: 44).isActive = true
        [closeButton, titleLabel, spacer, momentButton, sleepButton, songButton, route, lockButton].forEach { topBar.addArrangedSubview($0) }
        topBar.axis = .horizontal
        topBar.alignment = .center
        topBar.spacing = 10
        topBar.setCustomSpacing(14, after: momentButton)
        topBar.setCustomSpacing(14, after: sleepButton)
        topBar.setCustomSpacing(14, after: songButton)
        topBar.setCustomSpacing(14, after: route)
        topBar.translatesAutoresizingMaskIntoConstraints = false
        chrome.addSubview(topBar)

        // (no rating here: a show is rated on its page, not episode by episode)
        rateStack.isHidden = true
        rateStack.axis = .horizontal
        rateStack.spacing = 18
        rateStack.translatesAutoresizingMaskIntoConstraints = false
        chrome.addSubview(rateStack)

        // left: brightness
        brightnessBox.translatesAutoresizingMaskIntoConstraints = false
        chrome.addSubview(brightnessBox)
        let sun = UIImageView(image: UIImage(systemName: "sun.max", withConfiguration: UIImage.SymbolConfiguration(pointSize: 18, weight: .semibold)))
        sun.tintColor = .warmWhite
        sun.translatesAutoresizingMaskIntoConstraints = false
        brightnessBox.addSubview(sun)
        brightness.minimumValue = 0
        brightness.maximumValue = 1
        brightness.value = Float(UIScreen.main.brightness)
        brightness.minimumTrackTintColor = .warmWhite
        brightness.maximumTrackTintColor = UIColor.white.withAlphaComponent(0.25)
        brightness.setThumbImage(UIImage(), for: .normal)
        brightness.transform = CGAffineTransform(rotationAngle: -.pi / 2)
        brightness.translatesAutoresizingMaskIntoConstraints = false
        brightness.addTarget(self, action: #selector(brightnessChanged), for: .valueChanged)
        brightnessBox.addSubview(brightness)
        brightness.alpha = 0
        brightness.isUserInteractionEnabled = false
        brightnessBox.backgroundColor = UIColor.black.withAlphaComponent(0.45)
        brightnessBox.layer.cornerRadius = 23
        brightnessBox.clipsToBounds = true
        brightnessBox.accessibilityLabel = "Brightness"
        brightnessBox.isAccessibilityElement = false
        brightnessBox.addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(brightnessTapped)))

        // centre: back 10 · play/pause · forward 10 (plain glyphs, no discs)
        // (couch's own glyphs: thin, with sharp ends and corners)
        for (b, g, a) in [(backButton, Glyph.back(skipBy), #selector(skipBackTapped)), (playButton, Glyph.pause, #selector(togglePause)), (fwdButton, Glyph.forward(skipBy), #selector(skipForwardTapped))] {
            b.translatesAutoresizingMaskIntoConstraints = false
            b.setImage(g.image, for: .normal)
            b.tintColor = .warmWhite
            b.addTarget(self, action: a, for: .touchUpInside)
        }
        for b in [backButton, fwdButton] {
            b.widthAnchor.constraint(equalToConstant: 72).isActive = true
            b.heightAnchor.constraint(equalToConstant: 72).isActive = true
        }
        playButton.widthAnchor.constraint(equalToConstant: 96).isActive = true
        playButton.heightAnchor.constraint(equalToConstant: 96).isActive = true
        let centre = UIStackView(arrangedSubviews: [backButton, playButton, fwdButton])
        centre.axis = .horizontal
        centre.alignment = .center
        centre.spacing = 56
        centreStack = centre
        centre.translatesAutoresizingMaskIntoConstraints = false
        chrome.addSubview(centre)

        // bottom: scrubber with time left, then the labelled options
        slider.minimumTrackTintColor = .lamp
        slider.maximumTrackTintColor = UIColor.white.withAlphaComponent(0.28)
        slider.setThumbImage(Self.thumb(.lamp, 13), for: .normal)
        slider.setThumbImage(Self.thumb(.lamp, 22), for: .highlighted)
        slider.addTarget(self, action: #selector(sliderBegan), for: .touchDown)
        slider.addTarget(self, action: #selector(sliderMoved), for: .valueChanged)
        slider.addTarget(self, action: #selector(sliderEnded), for: [.touchUpInside, .touchUpOutside, .touchCancel])
        remainLabel.font = .monospacedDigitSystemFont(ofSize: 14, weight: .regular)
        remainLabel.textColor = .warmWhite
        remainLabel.text = "--:--"
        remainLabel.setContentHuggingPriority(.required, for: .horizontal)
        let scrubRow = UIStackView(arrangedSubviews: [slider, remainLabel])
        scrubRow.axis = .horizontal
        scrubRow.alignment = .center
        scrubRow.spacing = 12

        option(clipButton, "scissors", "Clip", action: #selector(clipTapped))
        clipButton.isHidden = (config["shareId"] as? String ?? "").isEmpty
        option(speedButton, "gauge.with.dots.needle.67percent", "Speed (1x)", action: nil)
        option(episodesButton, "rectangle.stack", "Episodes", action: #selector(episodesTapped))
        option(tracksButton, "captions.bubble", "Audio & Subtitles", action: nil)
        option(nextButton, "forward.end", "Next Episode", action: #selector(nextTapped))
        episodesButton.isHidden = episodes.isEmpty
        nextButton.isHidden = !(config["hasNext"] as? Bool ?? false)
        [UIView(), clipButton, speedButton, episodesButton, tracksButton, nextButton, UIView()].forEach { optionsRow.addArrangedSubview($0) }
        optionsRow.axis = .horizontal
        optionsRow.alignment = .center
        optionsRow.spacing = 6
        optionsRow.distribution = .equalSpacing

        let bottom = UIStackView(arrangedSubviews: [scrubRow, optionsRow])
        bottom.axis = .vertical
        bottom.spacing = 0
        bottom.translatesAutoresizingMaskIntoConstraints = false
        chrome.addSubview(bottom)

        // the Episodes list slides in from the right
        let panelGlass = UIVisualEffectView(effect: UIBlurEffect(style: .systemUltraThinMaterialDark))
        panelGlass.translatesAutoresizingMaskIntoConstraints = false
        episodesPanel.translatesAutoresizingMaskIntoConstraints = false
        episodesPanel.layer.cornerRadius = 22
        episodesPanel.layer.cornerCurve = .continuous
        episodesPanel.clipsToBounds = true
        episodesPanel.backgroundColor = UIColor.black.withAlphaComponent(0.55)
        episodesPanel.addSubview(panelGlass)
        episodesTable.translatesAutoresizingMaskIntoConstraints = false
        episodesTable.backgroundColor = .clear
        episodesTable.separatorStyle = .none
        episodesTable.dataSource = self
        episodesTable.delegate = self
        episodesTable.register(EpisodeCell.self, forCellReuseIdentifier: "ep")
        episodesTable.rowHeight = 92
        episodesPanel.addSubview(episodesTable)
        view.addSubview(episodesPanel)

        // friends' faces over the bar, and what they left as it comes up
        momentMarks.translatesAutoresizingMaskIntoConstraints = false
        chrome.addSubview(momentMarks)
        momentStack.axis = .vertical
        momentStack.alignment = .leading
        momentStack.spacing = 8
        momentStack.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(momentStack)
        let momentFoot = momentStack.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor, constant: -100)
        NSLayoutConstraint.activate([
            momentMarks.leadingAnchor.constraint(equalTo: slider.leadingAnchor),
            momentMarks.trailingAnchor.constraint(equalTo: slider.trailingAnchor),
            momentMarks.bottomAnchor.constraint(equalTo: slider.centerYAnchor, constant: -5),
            momentMarks.heightAnchor.constraint(equalToConstant: MomentMarks.side),
            momentStack.leadingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.leadingAnchor, constant: 18),
            momentFoot,
        ])

        spinner.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(spinner)
        spinner.start()

        errorLabel.font = .systemFont(ofSize: 16, weight: .semibold)
        errorLabel.textColor = .warmWhite
        errorLabel.numberOfLines = 0
        errorLabel.textAlignment = .center
        errorLabel.isHidden = true
        errorLabel.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(errorLabel)

        let safe = view.safeAreaLayoutGuide
        let trailing = episodesPanel.trailingAnchor.constraint(equalTo: safe.trailingAnchor, constant: 520)
        episodesPanel.alpha = 0
        episodesTrailing = trailing
        landscapeRate = [rateStack.centerXAnchor.constraint(equalTo: view.centerXAnchor), rateStack.centerYAnchor.constraint(equalTo: topBar.centerYAnchor),
                         titleLabel.trailingAnchor.constraint(lessThanOrEqualTo: rateStack.leadingAnchor, constant: -16).withPriority(.defaultHigh)]
        portraitRate = [rateStack.centerXAnchor.constraint(equalTo: view.centerXAnchor), rateStack.topAnchor.constraint(equalTo: topBar.bottomAnchor, constant: 18)]
        NSLayoutConstraint.activate([
            chrome.leadingAnchor.constraint(equalTo: view.leadingAnchor), chrome.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            chrome.topAnchor.constraint(equalTo: view.topAnchor), chrome.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            shadeView.leadingAnchor.constraint(equalTo: chrome.leadingAnchor), shadeView.trailingAnchor.constraint(equalTo: chrome.trailingAnchor),
            shadeView.topAnchor.constraint(equalTo: chrome.topAnchor), shadeView.bottomAnchor.constraint(equalTo: chrome.bottomAnchor),
            topBar.leadingAnchor.constraint(equalTo: safe.leadingAnchor, constant: 8),
            topBar.trailingAnchor.constraint(equalTo: safe.trailingAnchor, constant: -14),
            topBar.topAnchor.constraint(equalTo: safe.topAnchor, constant: 10),

            // (a round sun button; tapped, it grows down into the slider)
            brightnessBox.leadingAnchor.constraint(equalTo: safe.leadingAnchor, constant: 14),
            brightnessBox.topAnchor.constraint(equalTo: view.centerYAnchor, constant: -84),
            brightnessBox.widthAnchor.constraint(equalToConstant: 46),
            brightnessHeight,
            sun.centerXAnchor.constraint(equalTo: brightnessBox.centerXAnchor), sun.centerYAnchor.constraint(equalTo: brightnessBox.topAnchor, constant: 23),
            brightness.centerXAnchor.constraint(equalTo: brightnessBox.centerXAnchor),
            brightness.centerYAnchor.constraint(equalTo: brightnessBox.topAnchor, constant: 46 + 56),
            brightness.widthAnchor.constraint(equalToConstant: 100),

            centre.centerXAnchor.constraint(equalTo: view.centerXAnchor), centre.centerYAnchor.constraint(equalTo: view.centerYAnchor),

            bottom.leadingAnchor.constraint(equalTo: safe.leadingAnchor, constant: 18),
            bottom.trailingAnchor.constraint(equalTo: safe.trailingAnchor, constant: -18),
            bottom.bottomAnchor.constraint(equalTo: safe.bottomAnchor, constant: -10),

            episodesPanel.topAnchor.constraint(equalTo: safe.topAnchor, constant: 12),
            episodesPanel.bottomAnchor.constraint(equalTo: safe.bottomAnchor, constant: -12),
            episodesPanel.widthAnchor.constraint(equalToConstant: 400),
            trailing,
            panelGlass.leadingAnchor.constraint(equalTo: episodesPanel.leadingAnchor), panelGlass.trailingAnchor.constraint(equalTo: episodesPanel.trailingAnchor),
            panelGlass.topAnchor.constraint(equalTo: episodesPanel.topAnchor), panelGlass.bottomAnchor.constraint(equalTo: episodesPanel.bottomAnchor),
            episodesTable.leadingAnchor.constraint(equalTo: episodesPanel.leadingAnchor), episodesTable.trailingAnchor.constraint(equalTo: episodesPanel.trailingAnchor),
            episodesTable.topAnchor.constraint(equalTo: episodesPanel.topAnchor, constant: 8), episodesTable.bottomAnchor.constraint(equalTo: episodesPanel.bottomAnchor),

            spinner.centerXAnchor.constraint(equalTo: view.centerXAnchor), spinner.centerYAnchor.constraint(equalTo: view.centerYAnchor),
            spinner.widthAnchor.constraint(equalToConstant: 112), spinner.heightAnchor.constraint(equalToConstant: 80),
            errorLabel.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            errorLabel.topAnchor.constraint(equalTo: centre.bottomAnchor, constant: 28),
            errorLabel.widthAnchor.constraint(lessThanOrEqualTo: view.widthAnchor, multiplier: 0.8),
        ])
        NSLayoutConstraint.activate(landscapeRate)

        let tap = UITapGestureRecognizer(target: self, action: #selector(tapped(_:)))
        let dbl = UITapGestureRecognizer(target: self, action: #selector(doubleTapped(_:)))
        dbl.numberOfTapsRequired = 2
        tap.require(toFail: dbl)
        let pinch = UIPinchGestureRecognizer(target: self, action: #selector(pinched(_:)))
        // (no swipe down: it used to float the picture, too easy to set off by accident; the PiP button does that)
        // hold anywhere clear of a button: 2x while held
        let hold = UILongPressGestureRecognizer(target: self, action: #selector(held(_:)))
        hold.minimumPressDuration = 0.4
        tap.require(toFail: hold)
        dbl.require(toFail: hold)
        [tap, dbl, pinch, hold].forEach { view.addGestureRecognizer($0) }
        for g in [tap, dbl, hold] { g.cancelsTouchesInView = false; g.delegate = self }
        rebuildMenus()
    }

    private static func title(_ c: NSDictionary) -> String {
        let t = c["title"] as? String ?? ""
        let s = c["subtitle"] as? String ?? ""
        if let label = c["episodeLabel"] as? String, !label.isEmpty {
            // (the line under the title already starts with the episode: say it once)
            let name = (s.hasPrefix(label) ? String(s.dropFirst(label.count)) : s).trimmingCharacters(in: .whitespaces)
            return name.isEmpty ? "\(t)  \(label)" : "\(label) \u{201C}\(name)\u{201D}"
        }
        return t
    }

    private func updatePlayButton() {
        playButton.setImage((paused ? Glyph.play : Glyph.pause).image, for: .normal)
    }

    private func updateSpinner() {
        if buffering && errorLabel.isHidden { spinner.start() } else { spinner.stop() }
        playButton.superview?.alpha = buffering ? 0 : 1
    }

    private func updateTimes() {
        guard !scrubbing else { return }
        remainLabel.text = duration > 0 ? Self.fmt(max(0, duration - pos)) : "--:--"
    }

    private func showChrome() {
        guard panels.open == .none else { return }
        chromeVisible = true
        set("sub-pos", "74") // clear of the scrubber and the buttons
        cornerBottoms.forEach { $0.constant = -92 }
        if brightnessStaysOpen && !brightnessOpen { setBrightness(open: true) }
        UIView.animate(withDuration: 0.25) { self.chrome.alpha = 1; self.view.layoutIfNeeded() }
        setNeedsStatusBarAppearanceUpdate()
        scheduleHide()
    }

    private func hideChrome() {
        guard errorLabel.isHidden, !scrubbing, !episodesOpen else { return }
        chromeVisible = false
        setBrightness(open: false)
        set("sub-pos", "100")
        cornerBottoms.forEach { $0.constant = -26 }
        UIView.animate(withDuration: 0.35) { self.chrome.alpha = 0; self.view.layoutIfNeeded() }
        setNeedsStatusBarAppearanceUpdate()
        showRating()
    }

    /// How old you should be, top left, once: as the controls leave for the first time and the film has the screen.
    private var ratingShown = false
    private func showRating() {
        guard !ratingShown, duration > 0, pos < 180 else { return }
        ratingShown = true
        Task { @MainActor [weak self] in
            guard let m = Playback.shared.meta?.preview, let x = await TitleExtras.shared.get(m), let age = x.age, let self, !self.chromeVisible else { return }
            let why = (x.reasons ?? []).prefix(3).joined(separator: ", ")
            let bar = UIView()
            bar.backgroundColor = UIColor(red: 0.86, green: 0.2, blue: 0.2, alpha: 1)
            let label = UILabel()
            label.text = age == "All" ? "RATED FOR ALL" : "RATED \(age)"
            label.font = .systemFont(ofSize: 17, weight: .bold)
            label.textColor = .white
            label.layer.shadowColor = UIColor.black.cgColor
            label.layer.shadowOpacity = 0.6
            label.layer.shadowRadius = 4
            label.layer.shadowOffset = .zero
            // (and why, when the rating says: "violence, language")
            let reasons = UILabel()
            reasons.text = why
            reasons.font = .systemFont(ofSize: 15, weight: .regular)
            reasons.textColor = .white
            reasons.layer.shadowColor = UIColor.black.cgColor
            reasons.layer.shadowOpacity = 0.6
            reasons.layer.shadowRadius = 4
            reasons.layer.shadowOffset = .zero
            reasons.isHidden = why.isEmpty
            let words = UIStackView(arrangedSubviews: [label, reasons])
            words.axis = .vertical
            words.spacing = 3
            words.alignment = .leading
            words.distribution = .equalCentering
            let row = UIStackView(arrangedSubviews: [bar, words])
            row.axis = .horizontal
            row.spacing = 10
            row.alignment = .fill
            row.isUserInteractionEnabled = false
            row.translatesAutoresizingMaskIntoConstraints = false
            row.alpha = 0
            self.view.addSubview(row)
            NSLayoutConstraint.activate([
                bar.widthAnchor.constraint(equalToConstant: 3),
                row.heightAnchor.constraint(equalToConstant: why.isEmpty ? 40 : 56),
                row.leadingAnchor.constraint(equalTo: self.view.safeAreaLayoutGuide.leadingAnchor, constant: 22),
                row.topAnchor.constraint(equalTo: self.view.safeAreaLayoutGuide.topAnchor, constant: 22),
            ])
            // six seconds on screen in all: the controls coming up hide it (and stop the count),
            // it comes back when they go
            var left = 6.0
            var shown = false
            while left > 0 {
                let want = !self.chromeVisible
                if want != shown {
                    shown = want
                    UIView.animate(withDuration: want ? 0.5 : 0.2) { row.alpha = want ? 1 : 0 }
                }
                try? await Task.sleep(for: .milliseconds(100))
                if shown { left -= 0.1 }
            }
            UIView.animate(withDuration: 0.6, animations: { row.alpha = 0 }) { _ in row.removeFromSuperview() }
        }
    }

    private func scheduleHide() {
        hideTimer?.invalidate()
        hideTimer = Timer.scheduledTimer(withTimeInterval: 3.5, repeats: false) { [weak self] _ in
            guard let self = self, !self.paused else { return }
            self.hideChrome()
        }
    }

    private func haptic(_ s: UIImpactFeedbackGenerator.FeedbackStyle) {
        UIImpactFeedbackGenerator(style: s).impactOccurred()
    }

    private static func fmt(_ s: Double) -> String {
        let t = max(0, Int(s.isFinite ? s : 0))
        return t >= 3600 ? String(format: "%d:%02d:%02d", t / 3600, (t % 3600) / 60, t % 60) : String(format: "%d:%02d", t / 60, t % 60)
    }

    private static func thumb(_ color: UIColor, _ d: CGFloat) -> UIImage {
        let size = CGSize(width: d, height: d)
        return UIGraphicsImageRenderer(size: size).image { ctx in
            color.setFill()
            ctx.cgContext.fillEllipse(in: CGRect(origin: .zero, size: size))
        }
    }

    private static func language(_ code: String) -> String {
        guard !code.isEmpty else { return "" }
        return Locale.current.localizedString(forLanguageCode: code) ?? code.uppercased()
    }
}

extension CouchMPVPlayer: UIGestureRecognizerDelegate {
    // taps on buttons and the scrubber belong to them, not to show/hide
    func gestureRecognizer(_ g: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
        lastTouch = Date() // any touch = still on the couch
        var v = touch.view
        while let cur = v {
            if cur is UIControl || cur === episodesPanel || cur is ClipPanel || cur === brightnessBox || cur === finalePanel || cur === nextUpStack { return false }
            v = cur.superview
        }
        return true
    }
}

extension CouchMPVPlayer: UITableViewDataSource, UITableViewDelegate {
    func tableView(_ t: UITableView, numberOfRowsInSection s: Int) -> Int { episodes.count }

    func tableView(_ t: UITableView, cellForRowAt i: IndexPath) -> UITableViewCell {
        let c = t.dequeueReusableCell(withIdentifier: "ep", for: i) as! EpisodeCell
        c.show(episodes[i.row])
        return c
    }

    func tableView(_ t: UITableView, didSelectRowAt i: IndexPath) {
        t.deselectRow(at: i, animated: true)
        let e = episodes[i.row]
        guard let id = e["id"] as? String, (e["current"] as? Bool) != true else { return closeEpisodes() }
        haptic(.medium)
        NotificationCenter.default.post(name: Note.episode, object: nil, userInfo: ["id": id])
    }
}

/// One row of the Episodes list: still, "3 · Title", length or progress.
private final class EpisodeCell: UITableViewCell {
    private let still = UIImageView()
    private let name = UILabel()
    private let detail = UILabel()
    private let bar = UIProgressView(progressViewStyle: .bar)
    private var task: URLSessionDataTask?

    override init(style: UITableViewCell.CellStyle, reuseIdentifier: String?) {
        super.init(style: style, reuseIdentifier: reuseIdentifier)
        backgroundColor = .clear
        selectionStyle = .none
        still.contentMode = .scaleAspectFill
        still.clipsToBounds = true
        still.layer.cornerRadius = 8
        still.backgroundColor = UIColor.white.withAlphaComponent(0.08)
        name.font = .systemFont(ofSize: 15, weight: .semibold)
        name.textColor = .warmWhite
        detail.font = .systemFont(ofSize: 12)
        detail.textColor = UIColor.white.withAlphaComponent(0.6)
        detail.numberOfLines = 2
        bar.progressTintColor = .lamp
        bar.trackTintColor = UIColor.white.withAlphaComponent(0.15)
        let text = UIStackView(arrangedSubviews: [name, detail, bar])
        text.axis = .vertical
        text.spacing = 4
        let row = UIStackView(arrangedSubviews: [still, text])
        row.spacing = 12
        row.alignment = .center
        row.translatesAutoresizingMaskIntoConstraints = false
        contentView.addSubview(row)
        NSLayoutConstraint.activate([
            still.widthAnchor.constraint(equalToConstant: 112), still.heightAnchor.constraint(equalToConstant: 63),
            row.leadingAnchor.constraint(equalTo: contentView.leadingAnchor, constant: 14),
            row.trailingAnchor.constraint(equalTo: contentView.trailingAnchor, constant: -14),
            row.centerYAnchor.constraint(equalTo: contentView.centerYAnchor),
        ])
    }

    required init?(coder: NSCoder) { fatalError() }

    func show(_ e: [String: Any]) {
        let n = e["episode"] as? Int ?? 0
        let cur = (e["current"] as? Bool) == true
        name.text = "\(n) · \(e["title"] as? String ?? "Episode \(n)")"
        name.textColor = cur ? .neon : .warmWhite
        detail.text = e["overview"] as? String
        let p = e["progress"] as? Double ?? 0
        bar.isHidden = p <= 0 && !cur
        bar.progress = Float(cur ? 1 : p)
        bar.progressTintColor = cur ? .neon : .lamp
        still.image = nil
        task?.cancel()
        if let s = e["thumbnail"] as? String, let url = URL(string: s) {
            task = URLSession.shared.dataTask(with: url) { [weak self] d, _, _ in
                guard let d = d, let img = UIImage(data: d) else { return }
                DispatchQueue.main.async { self?.still.image = img }
            }
            task?.resume()
        }
    }
}

private extension NSLayoutConstraint {
    func withPriority(_ p: UILayoutPriority) -> NSLayoutConstraint {
        priority = p
        return self
    }
}

/// A view whose backing layer is the given gradient (stays sized to the view).
private final class GradientView: UIView {
    private let gradient: CAGradientLayer

    init(gradient g: CAGradientLayer) {
        gradient = g
        super.init(frame: .zero)
        self.layer.addSublayer(gradient)
    }

    required init?(coder: NSCoder) { fatalError() }

    override func layoutSubviews() {
        super.layoutSubviews()
        gradient.frame = bounds
    }
}

extension CouchMPVPlayer: AVPictureInPictureControllerDelegate, AVPictureInPictureSampleBufferPlaybackDelegate {
    func pictureInPictureControllerDidStopPictureInPicture(_ c: AVPictureInPictureController) { pipDidEnd() }
    func pictureInPictureController(_ c: AVPictureInPictureController, failedToStartPictureInPictureWithError error: Error) { pipDidEnd() }
    func pictureInPictureController(_ c: AVPictureInPictureController, restoreUserInterfaceForPictureInPictureStopWithCompletionHandler done: @escaping (Bool) -> Void) { done(true) }

    func pictureInPictureController(_ c: AVPictureInPictureController, setPlaying playing: Bool) { pipSetPlaying(playing) }
    func pictureInPictureControllerTimeRangeForPlayback(_ c: AVPictureInPictureController) -> CMTimeRange {
        pipRange
    }
    func pictureInPictureControllerIsPlaybackPaused(_ c: AVPictureInPictureController) -> Bool { pipIsPaused }
    func pictureInPictureController(_ c: AVPictureInPictureController, didTransitionToRenderSize size: CMVideoDimensions) {}
    func pictureInPictureController(_ c: AVPictureInPictureController, skipByInterval by: CMTime, completion done: @escaping () -> Void) {
        pipSkip(by.seconds)
        done()
    }
}

/// The Clip panel: a strip of the two minutes around now with a start and an
/// end you drag, and Save / Share / Cancel. Dragging a handle shows that frame.
private final class ClipPanel: UIView {
    var onMove: ((Double) -> Void)?
    /// ("save" | "share" | "cancel", start, end)
    var onDone: ((String, Double, Double) -> Void)?

    private let span: ClosedRange<Double>
    private var start: Double
    private var end: Double
    private let format: (Double) -> String
    private let maxLength: Double = 45
    private let minLength: Double = 3
    private let track = UIView()
    private let picked = UIView()
    private let left = UIView()
    private let right = UIView()
    private let label = UILabel()
    private var dragging: UIView?

    init(window: ClosedRange<Double>, start: Double, end: Double, format: @escaping (Double) -> String) {
        self.span = window
        self.start = start
        self.end = max(end, start + 3)
        self.format = format
        super.init(frame: .zero)
        backgroundColor = UIColor.black.withAlphaComponent(0.72)
        layer.cornerRadius = 22
        layer.cornerCurve = .continuous

        let title = UILabel()
        title.text = "Clip this moment"
        title.font = .systemFont(ofSize: 15, weight: .bold)
        title.textColor = .white
        label.font = .monospacedDigitSystemFont(ofSize: 13, weight: .semibold)
        label.textColor = UIColor.white.withAlphaComponent(0.75)
        label.textAlignment = .right
        let head = UIStackView(arrangedSubviews: [title, label])
        head.axis = .horizontal

        track.backgroundColor = UIColor.white.withAlphaComponent(0.18)
        track.layer.cornerRadius = 8
        picked.backgroundColor = UIColor.white.withAlphaComponent(0.32)
        picked.layer.borderColor = UIColor.white.cgColor
        picked.layer.borderWidth = 2
        picked.layer.cornerRadius = 8
        picked.isUserInteractionEnabled = false
        for h in [left, right] {
            h.backgroundColor = .white
            h.layer.cornerRadius = 4
            h.isUserInteractionEnabled = false
        }
        track.addSubview(picked)
        track.addSubview(left)
        track.addSubview(right)
        track.heightAnchor.constraint(equalToConstant: 44).isActive = true

        func button(_ text: String, _ what: String, filled: Bool) -> UIButton {
            var c = filled ? UIButton.Configuration.filled() : UIButton.Configuration.gray()
            c.title = text
            c.cornerStyle = .capsule
            c.baseBackgroundColor = filled ? .white : UIColor.white.withAlphaComponent(0.16)
            c.baseForegroundColor = filled ? .black : .white
            c.contentInsets = NSDirectionalEdgeInsets(top: 8, leading: 18, bottom: 8, trailing: 18)
            let b = UIButton(configuration: c, primaryAction: UIAction { [weak self] _ in
                guard let self else { return }
                self.onDone?(what, self.start, self.end)
            })
            return b
        }
        let spacer = UIView()
        let buttons = UIStackView(arrangedSubviews: [button("Cancel", "cancel", filled: false), spacer, button("Share", "share", filled: false), button("Save clip", "save", filled: true)])
        buttons.axis = .horizontal
        buttons.spacing = 10

        let all = UIStackView(arrangedSubviews: [head, track, buttons])
        all.axis = .vertical
        all.spacing = 12
        all.translatesAutoresizingMaskIntoConstraints = false
        addSubview(all)
        NSLayoutConstraint.activate([
            all.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 18), all.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -18),
            all.topAnchor.constraint(equalTo: topAnchor, constant: 14), all.bottomAnchor.constraint(equalTo: bottomAnchor, constant: -14),
        ])
        track.addGestureRecognizer(UIPanGestureRecognizer(target: self, action: #selector(panned(_:))))
        accessibilityViewIsModal = true
    }

    required init?(coder: NSCoder) { fatalError() }

    private func x(_ t: Double) -> CGFloat {
        let len = max(1, span.upperBound - span.lowerBound)
        return CGFloat((t - span.lowerBound) / len) * track.bounds.width
    }
    private func time(_ x: CGFloat) -> Double {
        let len = span.upperBound - span.lowerBound
        return span.lowerBound + Double(min(1, max(0, x / max(1, track.bounds.width)))) * len
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        // (the strip gets its width from the stack: settle that first)
        subviews.forEach { $0.layoutIfNeeded() }
        guard track.bounds.width > 1 else { return }
        let a = x(start), b = x(end), h = track.bounds.height
        picked.frame = CGRect(x: a, y: 0, width: max(8, b - a), height: h)
        left.frame = CGRect(x: a - 4, y: 6, width: 8, height: h - 12)
        right.frame = CGRect(x: b - 4, y: 6, width: 8, height: h - 12)
        label.text = "\(format(start)) – \(format(end))  ·  \(Int((end - start).rounded()))s"
    }

    @objc private func panned(_ g: UIPanGestureRecognizer) {
        let px = g.location(in: track).x
        if g.state == .began { dragging = abs(px - x(start)) <= abs(px - x(end)) ? left : right }
        guard g.state == .began || g.state == .changed else { dragging = nil; return }
        let t = time(px)
        if dragging === left {
            start = min(max(span.lowerBound, t), end - minLength)
            if end - start > maxLength { end = start + maxLength }
            onMove?(start)
        } else {
            end = max(min(span.upperBound, t), start + minLength)
            if end - start > maxLength { start = end - maxLength }
            onMove?(end)
        }
        setNeedsLayout()
    }
}


/// The scrubber: a 3pt track (the system one is thicker), with a wider touch area.
final class SlimSlider: UISlider {
    override func trackRect(forBounds bounds: CGRect) -> CGRect {
        CGRect(x: bounds.minX, y: bounds.midY - 1.5, width: bounds.width, height: 3)
    }
    override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
        bounds.insetBy(dx: -6, dy: -14).contains(point)
    }
}

/// The middle controls, drawn by couch: thin strokes with square ends and mitred corners
/// (SF Symbols only come rounded).
@MainActor enum Glyph {
    case play, pause, back(Int), forward(Int)

    var image: UIImage {
        let side: CGFloat = { if case .pause = self { return 40 }; if case .play = self { return 40 }; return 34 }()
        let r = UIGraphicsImageRenderer(size: CGSize(width: side, height: side))
        let img = r.image { ctx in
            let c = ctx.cgContext
            UIColor.black.setFill(); UIColor.black.setStroke()
            switch self {
            case .play:
                let p = UIBezierPath()
                p.move(to: CGPoint(x: 11, y: 7)); p.addLine(to: CGPoint(x: 33, y: 20)); p.addLine(to: CGPoint(x: 11, y: 33)); p.close()
                p.fill()
            case .pause:
                c.fill(CGRect(x: 12, y: 8, width: 4.5, height: 24))
                c.fill(CGRect(x: 23.5, y: 8, width: 4.5, height: 24))
            case .back(let n), .forward(let n):
                // (the ring and arrow turn the other way round from the usual; the number stays as it is)
                let fwd: Bool = { if case .forward = self { return false }; return true }()
                let mid = CGPoint(x: side / 2, y: side / 2), rad: CGFloat = 13.5
                // the ring, open at the top where the arrow sits
                let gap: CGFloat = .pi / 5
                let top = -CGFloat.pi / 2
                let arc = UIBezierPath(arcCenter: mid, radius: rad,
                                       startAngle: fwd ? top + gap : top - gap, endAngle: fwd ? top - gap + 2 * .pi : top + gap - 2 * .pi, clockwise: fwd)
                arc.lineWidth = 1.6
                arc.lineCapStyle = .butt
                arc.stroke()
                // a sharp arrowhead on the open end
                let tip = CGPoint(x: mid.x + (fwd ? 1 : -1) * rad * sin(gap), y: mid.y - rad * cos(gap))
                let d: CGFloat = fwd ? 1 : -1
                let head = UIBezierPath()
                head.move(to: CGPoint(x: tip.x + d * 5.5, y: tip.y))
                head.addLine(to: CGPoint(x: tip.x - d * 1.5, y: tip.y - 4.5))
                head.addLine(to: CGPoint(x: tip.x - d * 1.5, y: tip.y + 4.5))
                head.close()
                head.fill()
                let s = "\(n)" as NSString
                let a: [NSAttributedString.Key: Any] = [.font: UIFont.systemFont(ofSize: 11, weight: .regular), .foregroundColor: UIColor.black]
                let z = s.size(withAttributes: a)
                s.draw(at: CGPoint(x: mid.x - z.width / 2, y: mid.y - z.height / 2 + 0.5), withAttributes: a)
            }
        }
        return img.withRenderingMode(.alwaysTemplate)
    }
}
