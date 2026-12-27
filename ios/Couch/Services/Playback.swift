// Playing something: finds a stream from your sources, opens couch's mpv
// player, remembers where you stop, rolls on to the next episode, and runs
// the Live Activity.

import ActivityKit
import Foundation
import Observation
import UIKit

@MainActor @Observable
final class Playback {
    static let shared = Playback()

    private(set) var finding: String?     // meta id while looking for a stream
    var problem: String?                  // shown as an alert
    private(set) var meta: MetaDetail?
    private(set) var episode: Episode?
    private(set) var stream: Stream?
    private var activity: Activity<CouchActivityAttributes>?
    private var observers: [NSObjectProtocol] = []
    private(set) var lastPos: Double = 0
    private(set) var lastDur: Double = 0
    private(set) var paused = false
    /// the player is on screen
    var isOpen: Bool { !observers.isEmpty }
    private var lastSaved = Date.distantPast
    /// offered at the credits of a film (or the last episode out)
    private var nextUp: [MetaPreview] = []

    private init() {}

    // MARK: start

    /// Play a movie, or an episode (nil = resume or the first unwatched one).
    /// when what's playing here began (ms, this phone's clock): the newest start among your devices is the one place you're watching
    private(set) var since: Double = 0

    /// `asked`: already settled that it plays here (carrying on from another device, or you said yes)
    /// versions that wouldn't play, this time round (so the fallback doesn't go back to them)
    private var tried: Set<String> = []
    /// couch picked this copy (you didn't choose it from the list), so couch may change it too
    private var chosen = false
    /// where it was asked to start (a shared moment): another copy starts there too
    private var askedFrom: Double?

    func play(_ m: MetaDetail, episode e: Episode? = nil, stream picked: Stream? = nil, from: Double? = nil, asked: Bool = false) async {
        tried = []
        askedFrom = from
        chosen = picked == nil
        // something's on on another of your devices: starting here stops it there. Ask first.
        if !asked, !isOpen, !NetPath.offline { await Devices.shared.fresh() }
        if !asked, !isOpen, let d = Devices.shared.busyElsewhere {
            guard await Self.confirmHere(over: d) else { return }
        }
        if m.type == .series { Task { await Fillers.shared.ask(m) } } // (so the next one's known when it comes)
        let ep = m.type == .series ? (e ?? upNext(m)) : nil
        // downloaded: the file on the phone, no source or internet needed
        let local = Downloads.shared.file(for: ep?.id ?? m.id)
        guard Sources.shared.any || local != nil else {
            problem = "Add a source first. Settings → Sources lets you add your own server."
            return
        }
        if m.type == .series && ep == nil {
            problem = "No episodes are out yet."
            return
        }
        let vid = ep?.id ?? m.id
        finding = m.id
        defer { finding = nil }
        let like = stream
        // the player opens at once, on the title's picture, while the stream is found (no wait on the page)
        var openedEarly = false
        if picked == nil, !isOpen {
            presentPending(m, ep)
            openedEarly = true
        }
        var found = picked
        if found == nil { found = await find(m, vid, like: like) }
        // (closed while it looked: nothing more to do)
        if openedEarly && !isOpen { return }
        guard let s = found else {
            let why = "\(ep.map { "\(m.name) \($0.code)" } ?? m.name) isn't available to play right now. Try again in a bit."
            if openedEarly {
                NotificationCenter.default.post(name: .init("couch.player.control"), object: nil, userInfo: ["action": "fail", "value": why])
            } else {
                problem = why
            }
            return
        }
        meta = m
        episode = ep
        stream = s
        nextUp = await soon(m)
        var c = config(m, ep, s, resume: from == nil)
        // (a shared moment starts where it was shared from)
        if let from { c["startAt"] = from }
        present(c)
    }

    /// What plays: the file on this phone when it's downloaded, else the best your sources have.
    private func find(_ m: MetaDetail, _ id: String, like: Stream?) async -> Stream? {
        if let f = Downloads.shared.file(for: id), var d = Downloads.shared.item(id)?.stream {
            d.url = f.absoluteString
            d.behaviorHints?.proxyHeaders = nil
            return d
        }
        return await Sources.shared.best(m.type, id, like: like)
    }

    /// The suggestions for the end, if they come quickly: the film never waits on them.
    private func soon(_ m: MetaDetail) async -> [MetaPreview] {
        let list = Task { await suggestions(after: m) }
        let clock = Task { try? await Task.sleep(for: .seconds(1)); list.cancel() }
        defer { clock.cancel() }
        return await list.value
    }

    /// What to offer when this ends: more like it when your sources can play
    /// anything, else what's waiting in your own library.
    private func suggestions(after m: MetaDetail) async -> [MetaPreview] {
        let lib = Library.shared
        var out: [MetaPreview] = []
        var seen: Set<String> = [m.id]
        for x in lib.continueWatching.map(\.meta) + lib.myList where seen.insert(x.id).inserted { out.append(x) }
        if Sources.shared.openEnded, !NetPath.offline {
            for x in await Cinemeta.shared.similar(m) where seen.insert(x.id).inserted { out.append(x) }
        }
        return Array(out.prefix(10))
    }

    /// Where a series picks up: the episode in progress, else the one after
    /// the last you finished, else the first.
    func upNext(_ m: MetaDetail) -> Episode? {
        let lib = Library.shared
        if let p = lib.resume(m.id), let e = m.videos?.first(where: { $0.id == p.videoId }) {
            return p.finished ? (m.after(p.videoId) ?? e) : e
        }
        let all = m.seasons.filter { $0 > 0 }.flatMap { m.episodes($0) }.filter(\.isOut)
        if let last = all.lastIndex(where: { lib.isWatched($0.id) }) {
            return m.after(all[last].id) ?? all[last]
        }
        return all.first
    }

    private func config(_ m: MetaDetail, _ ep: Episode?, _ s: Stream, resume: Bool) -> [String: Any] {
        var c: [String: Any] = [
            "url": s.url ?? "",
            "title": m.name,
            "subtitle": ep.map { "\($0.code)  \($0.label)" } ?? m.preview.year,
            "artwork": m.backdropURL?.absoluteString ?? "",
            // (for "Clip": the link to this spot)
            "shareType": m.type.rawValue,
            "shareId": ep?.id ?? m.id,
        ]
        if let ep { c["episodeLabel"] = ep.code }
        c["chosen"] = chosen
        // which file it is (the subtitles made for it), and how long the title says it is
        c["filename"] = s.behaviorHints?.filename
        c["size"] = s.behaviorHints?.videoSize
        c["long"] = m.seconds
        #if DEBUG
        // (the check runs' own short clip stands in for a film, except when it's this that's being checked)
        if s.url?.hasSuffix("pc-look.mp4") == true, !ProcessInfo.processInfo.arguments.contains("-card") { c["long"] = nil }
        #endif
        if resume, let p = Library.shared.resume(m.id), p.videoId == (ep?.id ?? m.id), !p.finished {
            if p.position > 30 {
                c["startAt"] = p.position
            } else if p.duration <= 0, let pct = p.pct, pct > 0.01 {
                // a spot from another device: known as a share of the whole
                c["startPct"] = pct
            }
        }
        if let h = s.behaviorHints?.proxyHeaders?.request, !h.isEmpty { c["headers"] = h }
        let langs = Locale.preferredLanguages.compactMap { Locale(identifier: $0).language.languageCode?.identifier(.alpha3) }
        c["audioLangs"] = (Prefs.audio.isEmpty ? [] : [Prefs.audio]) + langs + ["eng"]
        c["subLangs"] = (Prefs.subs.isEmpty ? [] : [Prefs.subs]) + langs + ["eng"]
        if !Prefs.subsOn { c["subsOff"] = true }
        // a scene after the credits (the title's page asked already)
        if ep == nil, let stay = TitleExtras.shared.peek(m.id)?.stay { c["stay"] = stay }
        c["skip"] = Prefs.skip
        c["autoPip"] = Prefs.autoPip
        c["speed"] = Prefs.speed
        c["autoIntro"] = Prefs.autoIntro
        c["autoRecap"] = Prefs.autoRecap
        c["subSize"] = Prefs.subSize
        c["subStyle"] = Prefs.subStyle
        // nothing follows (a film, or the last episode out): "watch next" at the credits
        if ep.map({ m.after($0.id) == nil }) ?? true, !nextUp.isEmpty {
            c["watchNext"] = nextUp.map { ["id": $0.id, "type": $0.type.rawValue, "title": $0.name, "poster": $0.posterURL?.absoluteString ?? ""] }
        }
        if let ep, let season = ep.season {
            c["hasNext"] = m.after(ep.id) != nil
            c["episodes"] = m.episodes(season).map { e -> [String: Any] in
                var d: [String: Any] = ["id": e.id, "episode": e.episode ?? 0, "title": e.label, "current": e.id == ep.id]
                if let o = e.about { d["overview"] = o }
                if let t = e.thumbnail { d["thumbnail"] = t }
                if Library.shared.isWatched(e.id) { d["progress"] = 1.0 }
                return d
            }
        }
        return c
    }

    // MARK: the player

    /// the player, straight away: the title's picture and the spinner, the stream following in a moment
    private func presentPending(_ m: MetaDetail, _ ep: Episode?) {
        guard let host = Self.top(), !NSStringFromClass(type(of: host)).contains("CouchMPVPlayer") else { return }
        meta = m
        episode = ep
        lastPos = 0
        lastDur = 0
        let vc = CouchMPVPlayer()
        vc.config = [
            "url": "",
            "title": m.name,
            "subtitle": ep.map { "\($0.code)  \($0.label)" } ?? m.preview.year,
            "artwork": m.backdropURL?.absoluteString ?? "",
            "pending": true,
        ] as NSDictionary
        vc.modalPresentationStyle = .fullScreen
        listen()
        host.present(vc, animated: true)
    }

    private func present(_ cfg: [String: Any]) {
        guard let host = Self.top() else { return }
        since = (Date().timeIntervalSince1970 * 1000).rounded()
        if NSStringFromClass(type(of: host)).contains("CouchMPVPlayer") {
            NotificationCenter.default.post(name: .init("couch.player.load"), object: nil, userInfo: ["config": cfg as NSDictionary])
        } else {
            let vc = CouchMPVPlayer()
            vc.config = cfg as NSDictionary
            vc.modalPresentationStyle = .fullScreen
            listen()
            host.present(vc, animated: true)
        }
        lastPos = (cfg["startAt"] as? Double) ?? 0
        lastDur = 0
        startActivity()
        if let m = meta, m.id.hasPrefix("tt") {
            let e = episode
            Task { await Skips.send(imdb: m.id, season: e?.season, episode: e?.episode) }
        }
    }

    static func top() -> UIViewController? {
        var vc = UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first?.rootViewController
        while let p = vc?.presentedViewController { vc = p }
        return vc
    }

    private func listen() {
        guard observers.isEmpty else { return }
        let nc = NotificationCenter.default
        func on(_ n: String, _ f: @escaping @MainActor ([AnyHashable: Any]) -> Void) {
            observers.append(nc.addObserver(forName: .init(n), object: nil, queue: .main) { note in
                let info = note.userInfo ?? [:]
                MainActor.assumeIsolated { f(info) }
            })
        }
        on("couch.player.progress") { [weak self] u in
            guard let self else { return }
            self.lastPos = u["pos"] as? Double ?? 0
            self.lastDur = u["duration"] as? Double ?? 0
            let paused = u["paused"] as? Bool ?? false
            self.paused = paused
            self.updateActivity(paused: paused)
            if Date().timeIntervalSince(self.lastSaved) > 10 || paused { self.save() }
        }
        on("couch.player.ended") { [weak self] _ in
            guard let self else { return }
            self.lastPos = self.lastDur
            self.save()
            if Prefs.autoplayNext, let m = self.meta, let ep = self.episode, let n = m.after(ep.id) { Task { await self.switchTo(n) } }
        }
        on("couch.player.closed") { [weak self] u in
            guard let self else { return }
            if let p = u["pos"] as? Double, p > 0 { self.lastPos = p }
            if let d = u["duration"] as? Double, d > 0 { self.lastDur = d }
            self.save()
            if let m = self.meta { Router.shared.backFromPlayer(m.preview, season: self.episode?.season, episode: self.episode?.id) }
            if let m = self.meta, let p = Library.shared.resume(m.id), p.videoId == (self.episode?.id ?? m.id) { Simkl.shared.paused(p) }
            if let m = self.meta, let e = self.episode, Library.shared.isWatched(e.id) { Downloads.shared.finished(m, e) }
            self.endActivity()
            self.observers.forEach { NotificationCenter.default.removeObserver($0) }
            self.observers = []
            // got to the end of it: one more toward asking what you think of couch
            if self.lastDur > 600, self.lastPos / self.lastDur > 0.9 { Rating.finishedOne() }
        }
        on("couch.player.episode") { [weak self] u in
            guard let self, let id = u["id"] as? String, let e = self.meta?.videos?.first(where: { $0.id == id }) else { return }
            self.save()
            Task { await self.switchTo(e) }
        }
        on("couch.player.pick") { [weak self] u in
            guard let self, let id = u["id"] as? String else { return }
            self.save()
            let type = Kind(rawValue: u["type"] as? String ?? "movie") ?? .movie
            Task {
                guard let m = try? await Cinemeta.shared.meta(type, id) else {
                    NotificationCenter.default.post(name: .init("couch.player.failed"), object: nil, userInfo: ["message": "couldn't open that one, check your connection"])
                    return
                }
                await self.play(m)
                // (no stream for it: say so in the player, where they are)
                if let p = self.problem {
                    self.problem = nil
                    NotificationCenter.default.post(name: .init("couch.player.failed"), object: nil, userInfo: ["message": p])
                }
            }
        }
        on("couch.player.clip") { [weak self] u in
            guard let self, let m = self.meta, let a = u["start"] as? Double, let b = u["end"] as? Double else { return }
            Clipbook.shared.keep(SavedClip(id: (u["id"] as? String) ?? UUID().uuidString, meta: m.preview, videoId: self.episode?.id ?? m.id, code: self.episode?.code,
                                           episodeTitle: self.episode?.label, start: a, end: b, made: .now))
        }
        // the version playing won't load: the next best one, up to three times, then say so
        on("couch.player.streamfailed") { [weak self] u in
            guard let self, let m = self.meta else { return }
            if let s = self.stream { self.tried.insert(s.id) }
            // (a source's "not ready" clip says so at once, so there's time for a few more)
            guard self.tried.count <= (u["card"] as? Bool == true ? 6 : 3) else {
                NotificationCenter.default.post(name: .init("couch.player.nomore"), object: nil)
                return
            }
            let e = self.episode
            Task {
                guard let s = await Sources.shared.best(m.type, e?.id ?? m.id, skip: self.tried) else {
                    NotificationCenter.default.post(name: .init("couch.player.nomore"), object: nil)
                    return
                }
                guard self.isOpen, self.meta?.id == m.id, self.episode?.id == e?.id else { return }
                self.stream = s
                var c = self.config(m, e, s, resume: self.askedFrom == nil)
                if let from = self.askedFrom { c["startAt"] = from }
                self.present(c)
            }
        }
        // it opened, and all its sound is in a language you didn't ask for: a dub that didn't say so
        on("couch.player.foreign") { [weak self] u in
            guard let self, let m = self.meta, let s = self.stream, !NetPath.offline,
                  let lang = u["lang"] as? String, Dubs.isDub(lang, of: m.country) else { return }
            let name = u["name"] as? String ?? "another language"
            Dubs.add(s)
            self.tried.insert(s.id)
            guard self.tried.count <= 5 else { return }
            self.control("note", value: "That copy's in \(name). Finding another…")
            Task { await self.another(m, instead: "This is only out there in \(name) right now") }
        }
        // "Try another copy", in the Audio menu
        on("couch.player.another") { [weak self] _ in
            guard let self, let m = self.meta, let s = self.stream else { return }
            guard !NetPath.offline else {
                self.control("note", value: "You're offline: this is the copy on your phone")
                return
            }
            self.save()
            self.tried.insert(s.id)
            self.control("note", value: "Finding another copy…")
            Task { await self.another(m, instead: "That's every copy there is right now") }
        }
        on("couch.player.next") { [weak self] _ in
            guard let self, let m = self.meta, let ep = self.episode, let n = m.after(ep.id) else { return }
            self.save()
            Task { await self.switchTo(n) }
        }
    }

    /// The next best copy of what's on, from the same spot (or `instead`, said in the player, when there's no other).
    private func another(_ m: MetaDetail, instead: String) async {
        let e = episode
        let s = await Sources.shared.best(m.type, e?.id ?? m.id, skip: tried)
        // (they've closed it, or gone on to something else, while it looked)
        guard isOpen, meta?.id == m.id, episode?.id == e?.id else { return }
        guard let s, s.suits(Sources.wantedAudio) > 0, !tried.contains(s.id) else {
            control("note", value: instead)
            return
        }
        stream = s
        present(config(m, e, s, resume: true))
    }

    /// Another episode in the same player, from the same release when it can.
    private func switchTo(_ e: Episode) async {
        guard let m = meta else { return }
        let was = episode
        guard let s = await find(m, e.id, like: stream) else {
            NotificationCenter.default.post(name: .init("couch.player.failed"), object: nil, userInfo: ["message": "\(e.code) isn't available to play right now"])
            return
        }
        episode = e
        stream = s
        tried = []
        askedFrom = nil
        chosen = true
        present(config(m, e, s, resume: true))
        if let was, was.id != e.id, Library.shared.isWatched(was.id) { Downloads.shared.finished(m, was) }
    }

    /// Remote control (from your other devices).
    func control(_ action: String, value: Any? = nil) {
        var info: [String: Any] = ["action": action]
        if let value { info["value"] = value }
        NotificationCenter.default.post(name: .init("couch.player.control"), object: nil, userInfo: info)
    }
    func nextEpisode() {
        guard let m = meta, let ep = episode, let n = m.after(ep.id) else { return }
        save()
        Task { await switchTo(n) }
    }

    /// Carry on here from another device: same title, same spot.
    func takeOver(type: Kind, metaId: String, videoId: String?, at pos: Double, duration: Double, tag: [String: Any]? = nil) async {
        guard let m = try? await Cinemeta.shared.meta(type, metaId) else {
            problem = "couldn't open that one, check your connection"
            return
        }
        let ep = m.videos?.first { $0.id == videoId }
        Library.shared.record(Progress(meta: m.preview, videoId: ep?.id ?? m.id, season: ep?.season, episode: ep?.episode,
                                       episodeTitle: ep?.label, position: max(0, pos - 3), duration: max(duration, pos + 600), updated: .now))
        // the very file the other device was playing (by its name), so it's the same episode and cut
        let same = tag == nil ? nil : await Sources.shared.matching(type, ep?.id ?? m.id, tag: tag)
        await play(m, episode: ep, stream: same, asked: true)
    }

    /// "It's on on your PC: play it here instead?" (true: yes, play here)
    static func confirmHere(over d: OtherDevice) async -> Bool {
        guard let top = top() else { return true }
        var words = "\(d.title.isEmpty ? "Something" : d.title) is on on \(d.name). Playing here stops it there."
        switch d.party {
        case "host": words += "\n\nYou're hosting a watch party there: your friends will be left waiting for you."
        case "guest": words += "\n\nYou're in a watch party there: you'll leave it."
        default: break
        }
        return await withCheckedContinuation { (k: CheckedContinuation<Bool, Never>) in
            let a = UIAlertController(title: "Play here instead?", message: words, preferredStyle: .alert)
            a.addAction(UIAlertAction(title: "Cancel", style: .cancel) { _ in k.resume(returning: false) })
            let go = UIAlertAction(title: "Play here", style: .default) { _ in k.resume(returning: true) }
            a.addAction(go)
            a.preferredAction = go
            top.present(a, animated: true)
        }
    }

    /// Another of your devices took over: let go of everything here at once (the player, the Lock Screen,
    /// the party), whether the app is open or not, and say where it went.
    func letGo(to name: String?, keep: Bool = false) {
        guard isOpen else { return }
        // carried on elsewhere: the party goes with it. Something else started there: you're off the couch (yours ends)
        if keep { Together.shared.handOff() } else if Together.shared.following != nil { Together.shared.leave() }
        control("stop")
        if let name, UIApplication.shared.applicationState == .active { HUD.show("tv", "Carrying on on \(name)") }
    }

    private func save() {
        guard let m = meta, lastDur > 0 else { return }
        lastSaved = .now
        let p = Progress(meta: m.preview, videoId: episode?.id ?? m.id, season: episode?.season, episode: episode?.episode,
                         episodeTitle: episode?.label, position: lastPos, duration: lastDur, updated: .now)
        Library.shared.record(p)
        // finished an episode: the next one goes first in Continue Watching, ready to start
        if p.finished, let ep = episode, let n = m.after(ep.id), n.isOut {
            Library.shared.record(Progress(meta: m.preview, videoId: n.id, season: n.season, episode: n.episode,
                                           episodeTitle: n.label, position: 0, duration: 0, updated: .now, pct: 0))
        }
    }

    // MARK: Live Activity

    /// couch's own Lock Screen card for what this phone plays. Off: the
    /// system's Now Playing card does that job (artwork, scrubber, skips,
    /// AirPlay and volume, like other video apps), and two cards for one
    /// film is one too many. The card for what your PC or Mac plays stays.
    private static let ownCard = false

    private func startActivity() {
        // (old cards from earlier versions go away either way)
        if !Self.ownCard {
            Task { for old in Activity<CouchActivityAttributes>.activities where old.attributes.deviceId == nil { await old.end(nil, dismissalPolicy: .immediate) } }
            return
        }
        guard ActivityAuthorizationInfo().areActivitiesEnabled, let m = meta else { return }
        let sub = episode.map { "\($0.code)  \($0.label)" } ?? ""
        let pos = lastPos
        if let a = activity {
            activity = nil
            Task { await a.end(nil, dismissalPolicy: .immediate) }
        }
        // any left over from a run that was cut short
        Task {
            for old in Activity<CouchActivityAttributes>.activities where old.id != self.activity?.id { await old.end(nil, dismissalPolicy: .immediate) }
        }
        Task {
            let (file, tint) = await Self.liveArt(id: m.id, urls: [m.backdropURL, m.preview.posterURL].compactMap { $0 })
            guard self.meta?.id == m.id, self.isOpen, self.activity == nil else { return }
            let attrs = CouchActivityAttributes(title: m.name, subtitle: sub, tint: tint, image: file, hasNext: self.episode.map { m.after($0.id) != nil } ?? false)
            let state = CouchActivityAttributes.ContentState(paused: false, position: max(pos, self.lastPos), duration: self.lastDur, sampledAt: .now)
            self.activity = try? Activity.request(attributes: attrs, content: .init(state: state, staleDate: self.staleAt(state)))
        }
    }

    /// A title's artwork saved small where a Live Activity can read it (it
    /// can't fetch), and the artwork's own colour for the Island's edge.
    static func liveArt(id: String, urls: [URL]) async -> (file: String?, tint: String) {
        let file = "live-\(id).jpg"
        let path = Shared.folder.appendingPathComponent(file)
        var have = FileManager.default.fileExists(atPath: path.path)
        let tintKey = "live.tint.\(id)"
        var tint = Shared.defaults.string(forKey: tintKey) ?? "FFFFFF"
        if !have {
            for u in urls where !have {
                if let (d, r) = try? await Net.session.data(from: u), (r as? HTTPURLResponse)?.statusCode == 200, let img = UIImage(data: d) {
                    let w: CGFloat = 480
                    let size = CGSize(width: w, height: w * img.size.height / max(1, img.size.width))
                    let small = UIGraphicsImageRenderer(size: size).image { _ in img.draw(in: CGRect(origin: .zero, size: size)) }
                    have = (try? small.jpegData(compressionQuality: 0.7)?.write(to: path)) != nil
                    // the artwork's own colour, lifted so it reads on black
                    if let c = small.cgImage {
                        var px = [UInt8](repeating: 0, count: 4)
                        if let g = CGContext(data: &px, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) {
                            g.interpolationQuality = .medium
                            g.draw(c, in: CGRect(x: 0, y: 0, width: 1, height: 1))
                            var h: CGFloat = 0, sat: CGFloat = 0, b: CGFloat = 0, al: CGFloat = 0
                            UIColor(red: CGFloat(px[0]) / 255, green: CGFloat(px[1]) / 255, blue: CGFloat(px[2]) / 255, alpha: 1).getHue(&h, saturation: &sat, brightness: &b, alpha: &al)
                            var r: CGFloat = 0, gr: CGFloat = 0, bl: CGFloat = 0
                            UIColor(hue: h, saturation: min(0.75, sat * 1.3), brightness: max(0.85, b), alpha: 1).getRed(&r, green: &gr, blue: &bl, alpha: &al)
                            tint = String(format: "%02X%02X%02X", Int(r * 255), Int(gr * 255), Int(bl * 255))
                            Shared.defaults.set(tint, forKey: tintKey)
                        }
                    }
                }
            }
        }
        return (have ? file : nil, tint)
    }

    /// When the activity's own clock has run past the end (the app was shut
    /// mid-film): from then it shows as paused instead of a full bar at 0:00.
    private func staleAt(_ s: CouchActivityAttributes.ContentState) -> Date? {
        guard s.duration > 1 else { return Date().addingTimeInterval(4 * 3600) }
        // (paused ten minutes: it's over; the app ends it when it next runs, and it dims meanwhile)
        return s.paused ? Date().addingTimeInterval(600) : s.sampledAt.addingTimeInterval(max(5, s.duration - s.position))
    }

    private var lastState: CouchActivityAttributes.ContentState?
    private var pausedEnd: DispatchWorkItem?
    private func updateActivity(paused: Bool) {
        guard let a = activity else { return }
        let s = CouchActivityAttributes.ContentState(paused: paused, position: lastPos, duration: lastDur, sampledAt: .now)
        // the widget runs its own clock: only tell it when that clock would be wrong
        if let l = lastState, l.paused == paused, l.duration == lastDur {
            let drift = abs((l.position + (paused ? 0 : Date().timeIntervalSince(l.sampledAt))) - lastPos)
            if drift < 3 { return }
        }
        lastState = s
        Task { await a.update(.init(state: s, staleDate: staleAt(s))) }
        // left paused for ten minutes: the activity goes away
        pausedEnd?.cancel()
        if paused {
            let w = DispatchWorkItem { [weak self] in if self?.lastState?.paused == true { self?.endActivity() } }
            pausedEnd = w
            DispatchQueue.main.asyncAfter(deadline: .now() + 600, execute: w)
        }
    }

    private func endActivity() {
        guard let a = activity else { return }
        activity = nil
        lastState = nil
        Task { await a.end(nil, dismissalPolicy: .immediate) }
    }
}

/// Skip Intro / Skip Recap: when an episode's intro and recap are (IntroDB, a free open database the
/// community times), handed to the player, which offers a button while one is on.
enum Skips {
    struct Seg: Decodable { let start_sec: Double; let end_sec: Double }
    struct R: Decodable { let intro: Seg?; let recap: Seg?; let outro: Seg? }

    static func send(imdb: String, season: Int?, episode: Int?) async {
        var c = URLComponents(string: "https://api.introdb.app/segments")!
        c.queryItems = [.init(name: "imdb_id", value: imdb)]
        if let season, let episode {
            c.queryItems! += [.init(name: "season", value: String(season)), .init(name: "episode", value: String(episode))]
        } else {
            c.queryItems!.append(.init(name: "is_movie", value: "true"))
        }
        guard let url = c.url,
              let (d, r) = try? await URLSession.shared.data(from: url), (r as? HTTPURLResponse)?.statusCode == 200,
              let v = try? JSONDecoder().decode(R.self, from: d) else { return }
        var list: [[String: Any]] = []
        // (the outro is where the credits start: Next Episode comes up there)
        for (kind, s) in [("recap", v.recap), ("intro", v.intro), ("outro", v.outro)] {
            if let s, s.end_sec - s.start_sec >= 5 { list.append(["kind": kind, "start": s.start_sec, "end": s.end_sec]) }
        }
        guard !list.isEmpty else { return }
        await MainActor.run {
            NotificationCenter.default.post(name: .init("couch.player.control"), object: nil, userInfo: ["action": "skips", "value": list])
        }
    }
}
