// Your own devices, Spotify style: this iPhone / iPad tells the couch server
// what it's playing; your PC, Mac or another phone playing shows here as
// "playing on …" with play/pause and Play Here (the film moves over at the
// same spot). Needs a couch session (Discord, or Pro from the App Store).

import ActivityKit
import Foundation
import Observation
import UIKit

struct OtherDevice: Identifiable, Hashable {
    var id: String
    var name: String
    var kind: String
    var title: String
    var episode: String
    var metaId: String
    var type: String
    var videoId: String?
    var pos: Double
    var duration: Double
    var paused: Bool
    /// its artwork (wide, else the poster), for the remote card
    var art: [String] = []
    /// in a watch party there: "host", "guest" or nil, and whose couch it is
    var party: String? = nil
    var partyHost: String? = nil
    var partyName: String? = nil
    /// the file it's playing (name, size, resolution), as JSON: "play here" picks the same one
    var streamTag: String? = nil

    var symbol: String {
        switch kind {
        case "iphone": "iphone"
        case "ipad": "ipad"
        case "mac": "macbook"
        default: "desktopcomputer"
        }
    }
}

@MainActor @Observable
final class Devices {
    static let shared = Devices()
    private(set) var playingElsewhere: OtherDevice?
    /// what another of your devices is playing (or has paused), whatever this one is doing: to ask before starting here
    private(set) var busyElsewhere: OtherDevice?
    private var loop: Task<Void, Never>?
    /// what you just tapped, shown right away until the other device confirms
    private var pending: (id: String, paused: Bool, at: Date)?

    private var me: String { Account.shared.deviceId }
    private var kind: String { UIDevice.current.userInterfaceIdiom == .pad ? "ipad" : "iphone" }

    private init() {}

    func start() {
        guard loop == nil else { return }
        // the Control Center button: play or pause what the computer is playing (the app may be in the background)
        NotificationCenter.default.addObserver(forName: .init("couch.remote.toggle"), object: nil, queue: .main) { [weak self] _ in
            Task { @MainActor in
                guard let self else { return }
                await self.tick(force: true)
                guard let d = self.playingElsewhere else { return }
                let want = !d.paused
                self.pending = (d.id, want, .now)
                self.playingElsewhere?.paused = want
                _ = await self.request("POST", "/v1/me/device/\(d.id)/cmd", ["cmd": want ? "pause" : "play", "from": self.me])
            }
        }
        loop = Task {
            while !Task.isCancelled {
                await tick()
                await Crew.shared.announce()
                // quick while something is playing somewhere, relaxed otherwise
                let busy = playingElsewhere != nil || Playback.shared.isOpen
                try? await Task.sleep(for: .seconds(busy ? 2.5 : 4))
            }
        }
    }

    private func request(_ method: String, _ path: String, _ body: [String: Any]) async -> [String: Any]? {
        guard let tok = await Account.shared.token() else { return nil }
        var r = URLRequest(url: URL(string: crewURL + path)!)
        r.httpMethod = method
        r.cachePolicy = .reloadIgnoringLocalCacheData
        r.setValue("application/json", forHTTPHeaderField: "content-type")
        r.setValue("Bearer \(tok)", forHTTPHeaderField: "authorization")
        r.httpBody = try? JSONSerialization.data(withJSONObject: body)
        guard let (d, res) = try? await Net.session.data(for: r), (res as? HTTPURLResponse)?.statusCode == 200 else { return nil }
        return try? JSONSerialization.jsonObject(with: d) as? [String: Any]
    }

    private var lastTick = Date.distantPast
    /// what your other devices are doing, no older than a few seconds (before asking whether to play here)
    func fresh() async {
        if Date().timeIntervalSince(lastTick) > 3 { await tick(force: true) }
    }

    private func tick(force: Bool = false) async {
        guard Account.shared.known, force || UIApplication.shared.applicationState == .active || Playback.shared.isOpen else { return }
        let pb = Playback.shared
        var body: [String: Any] = ["id": me, "name": UIDevice.current.userInterfaceIdiom == .pad ? "iPad" : "iPhone", "kind": kind]
        if pb.isOpen, let m = pb.meta {
            var p: [String: Any] = [
                "metaId": m.id, "type": m.type.rawValue, "title": m.name, "videoId": pb.episode?.id ?? m.id,
                "pos": pb.lastPos, "duration": pb.lastDur, "paused": pb.paused,
                "since": pb.since,
            ]
            let t = Together.shared
            if t.hosting { p["party"] = "host" } else if t.following != nil { p["party"] = "guest" }
            if let h = t.partyHost { p["partyHost"] = h }
            if let n = t.partyName { p["partyName"] = n }
            if let e = pb.episode { p["episode"] = "S\(e.season ?? 0) E\(e.episode ?? 0) · \(e.label)" }
            if let x = m.poster { p["poster"] = x }
            if let x = m.background { p["background"] = x }
            body["playing"] = p
        }
        guard let r = await request("PUT", "/v1/me/device", body) else {
            playingElsewhere = nil
            busyElsewhere = nil
            return
        }
        lastTick = .now
        for c in (r["cmds"] as? [[String: Any]]) ?? [] { apply(c) }
        // (the library changed on another device: fetch it now)
        if let seq = (r["lib"] as? NSNumber)?.intValue { LibrarySync.shared.heard(seq) }
        let others = ((r["devices"] as? [[String: Any]]) ?? []).filter { ($0["me"] as? Bool) != true }
        var found: OtherDevice?
        for d in others {
            guard let p = d["playing"] as? [String: Any], let id = d["id"] as? String else { continue }
            found = OtherDevice(id: id, name: d["name"] as? String ?? "couch", kind: d["kind"] as? String ?? "pc",
                                title: p["title"] as? String ?? "", episode: p["episode"] as? String ?? "",
                                metaId: p["metaId"] as? String ?? "", type: p["type"] as? String ?? "movie",
                                videoId: p["videoId"] as? String, pos: p["pos"] as? Double ?? 0,
                                duration: p["duration"] as? Double ?? 0, paused: p["paused"] as? Bool ?? false,
                                art: [p["background"] as? String, p["poster"] as? String].compactMap { $0 }.filter { $0.hasPrefix("http") },
                                party: p["party"] as? String,
                                partyHost: p["partyHost"] as? String,
                                partyName: p["partyName"] as? String,
                                streamTag: (p["stream"] as? [String: Any]).flatMap { try? JSONSerialization.data(withJSONObject: $0) }.flatMap { String(data: $0, encoding: .utf8) })
            break
        }
        busyElsewhere = found
        if var f = found, let pend = pending, pend.id == f.id {
            if f.paused == pend.paused || Date().timeIntervalSince(pend.at) > 6 { pending = nil } else { f.paused = pend.paused; found = f }
        }
        // while this device plays, the bar stays out of the way
        playingElsewhere = pb.isOpen ? nil : found
        syncRemote(playingElsewhere)
    }

    // MARK: the remote card (a Live Activity for what another device plays)

    private var remote: Activity<CouchActivityAttributes>?
    private var remoteKey = ""
    private var remoteState: CouchActivityAttributes.ContentState?
    private var remoteGone: Date?
    private var remoteStarting = false
    /// (the card that was swapped for one with a picture: once only)
    private var remoteRedone = ""
    private var tokenTasks: [Task<Void, Never>] = []

    /// (for the countdown's own token)
    func tell(_ body: [String: Any]) { live(body) }

    private func live(_ body: [String: Any]) {
        var b = body
        b["from"] = me
        Task { _ = await request("POST", "/v1/me/live", b) }
    }

    /// Once: the tokens that let the couch server start the card and keep it
    /// current while the app is shut, and the buttons on the card.
    /// The "playing on your PC" Lock Screen card: off. It couldn't carry the poster when the server
    /// started it, and it hung around after playing stopped.
    static let remoteCard = false
    private var remoteCleared = false

    private func wireRemote() {
        if !Self.remoteCard {
            guard !remoteCleared else { return }
            remoteCleared = true
            for a in Activity<CouchActivityAttributes>.activities { Task { await a.end(nil, dismissalPolicy: .immediate) } }
            // the server keeps a token to start the card while the app is shut: swap it for a dead one
            // (Apple refuses it, and the server forgets it), and tell a newer server to stop outright
            live(["start": String(repeating: "0", count: 64), "stop": true])
            return
        }
        guard tokenTasks.isEmpty else { return }
        NotificationCenter.default.addObserver(forName: .init("couch.remote.control"), object: nil, queue: .main) { [weak self] n in
            let u = n.userInfo ?? [:]
            Task { @MainActor in self?.remoteControl(u["action"] as? String ?? "", device: u["device"] as? String ?? "", value: u["value"] as? Double) }
        }
        if #available(iOS 17.2, *) {
            tokenTasks.append(Task { [weak self] in
                for await t in Activity<CouchActivityAttributes>.pushToStartTokenUpdates {
                    self?.live(["start": t.map { String(format: "%02x", $0) }.joined()])
                }
            })
            // cards the server put up while the app was shut: theirs to keep current too
            tokenTasks.append(Task { [weak self] in
                for await a in Activity<CouchActivityAttributes>.activityUpdates where a.attributes.deviceId != nil {
                    self?.adopt(a)
                }
            })
        }
        for a in Activity<CouchActivityAttributes>.activities where a.attributes.deviceId != nil { adopt(a) }
    }

    /// Only ever one "playing on" card: every other one ends.
    private func sweep(keep: Activity<CouchActivityAttributes>?) {
        for a in Activity<CouchActivityAttributes>.activities where a.attributes.deviceId != nil && a.id != keep?.id {
            Task { await a.end(nil, dismissalPolicy: .immediate) }
        }
    }

    private func adopt(_ a: Activity<CouchActivityAttributes>) {
        guard let dev = a.attributes.deviceId, remote?.id != a.id else { return }
        // (a second card for what's already up: a repeat, gone at once)
        if let r = remote, r.attributes.deviceId == dev, (r.attributes.video ?? "") == (a.attributes.video ?? "") {
            Task { await a.end(nil, dismissalPolicy: .immediate) }
            return
        }
        if remote == nil {
            remote = a
            remoteKey = dev + "|" + (a.attributes.video ?? "")
            remoteState = a.content.state
        }
        tokenTasks.append(Task { [weak self] in
            for await t in a.pushTokenUpdates {
                self?.live(["device": dev, "activity": t.map { String(format: "%02x", $0) }.joined(), "video": a.attributes.video ?? ""])
            }
        })
    }

    /// The card follows what the other device plays: up when it starts, moved
    /// when its clock would be wrong, down a little after it stops.
    private func syncRemote(_ d: OtherDevice?) {
        wireRemote()
        guard Self.remoteCard else { return }
        guard let d else {
            guard let a = remote else { return }
            // (a missed beat isn't a stop: give it a few seconds)
            if remoteGone == nil { remoteGone = .now }
            guard Date().timeIntervalSince(remoteGone ?? .now) > 10 || Playback.shared.isOpen else { return }
            let dev = a.attributes.deviceId ?? ""
            remote = nil
            remoteKey = ""
            remoteState = nil
            remoteGone = nil
            Task { await a.end(nil, dismissalPolicy: .immediate) }
            sweep(keep: nil)
            if !dev.isEmpty { live(["device": dev, "ended": true]) }
            return
        }
        remoteGone = nil
        let key = d.id + "|" + (d.videoId ?? d.metaId)
        let state = CouchActivityAttributes.ContentState(paused: d.paused, position: d.pos, duration: d.duration, sampledAt: .now)
        // (paused ten minutes it dims; a running one is stale once its film would be over)
        let stale = d.paused ? Date().addingTimeInterval(600) : Date().addingTimeInterval(max(30, d.duration - d.pos) + 30)
        // (one the server put up while the app was shut has no picture: open now, so make a proper one)
        let bare = remote.map { $0.attributes.image == nil } ?? false && UIApplication.shared.applicationState == .active && remoteRedone != key
        if bare { remoteRedone = key }
        if let a = remote, key == remoteKey, !bare {
            sweep(keep: a)
            if let l = remoteState, l.paused == d.paused, abs(l.duration - d.duration) < 2 {
                let drift = abs((l.position + (l.paused ? 0 : Date().timeIntervalSince(l.sampledAt))) - d.pos)
                if drift < 4 { return }
            }
            remoteState = state
            Task { await a.update(.init(state: state, staleDate: stale)) }
            return
        }
        guard !remoteStarting, ActivityAuthorizationInfo().areActivitiesEnabled else { return }
        remoteStarting = true
        let old = remote
        remote = nil
        Task {
            if let old { await old.end(nil, dismissalPolicy: .immediate) }
            let (file, tint) = await Playback.liveArt(id: d.metaId, urls: d.art.compactMap(URL.init(string:)))
            defer { self.remoteStarting = false }
            guard self.playingElsewhere?.id == d.id, !Playback.shared.isOpen else { return }
            // one the server already put up for this (the app was shut): keep that one
            if !bare, let have = Activity<CouchActivityAttributes>.activities.first(where: { $0.attributes.deviceId == d.id && ($0.attributes.video ?? "") == (d.videoId ?? d.metaId) }) {
                self.adopt(have)
                self.sweep(keep: have)
                return
            }
            let attrs = CouchActivityAttributes(title: d.title, subtitle: d.episode, tint: tint, image: file, hasNext: false,
                                                device: d.name, deviceId: d.id, deviceKind: d.kind, video: d.videoId ?? d.metaId, metaId: d.metaId, type: d.type)
            guard let a = try? Activity.request(attributes: attrs, content: .init(state: state, staleDate: stale), pushType: .token) else { return }
            self.remote = a
            self.remoteKey = key
            self.remoteState = state
            self.sweep(keep: a)
            self.adopt(a)
        }
    }

    /// A button on the remote card.
    private func remoteControl(_ action: String, device: String, value: Double?) {
        guard !device.isEmpty else { return }
        let d = playingElsewhere?.id == device ? playingElsewhere : nil
        switch action {
        case "pause":
            if let d {
                togglePause(d)
            } else {
                // (the app was shut: all it knows is what the card showed)
                let was = remoteState?.paused ?? remote?.content.state.paused ?? false
                Task { _ = await request("POST", "/v1/me/device/\(device)/cmd", ["cmd": was ? "play" : "pause", "from": me]) }
            }
        case "skip":
            let s = remoteState ?? remote?.content.state
            let now = d?.pos ?? s.map { $0.position + ($0.paused ? 0 : Date().timeIntervalSince($0.sampledAt)) } ?? 0
            Task { _ = await request("POST", "/v1/me/device/\(device)/cmd", ["cmd": "seek", "pos": max(0, now + (value ?? 0)), "from": me]) }
        case "here":
            if let d {
                playHere(d)
            } else if let a = remote?.attributes ?? Activity<CouchActivityAttributes>.activities.first(where: { $0.attributes.deviceId == device })?.attributes,
                      let metaId = a.metaId, !metaId.isEmpty {
                let s = remoteState ?? remote?.content.state
                let at = s.map { $0.position + ($0.paused ? 0 : Date().timeIntervalSince($0.sampledAt)) } ?? 0
                Task {
                    _ = await request("POST", "/v1/me/device/\(device)/cmd", ["cmd": "stop", "from": me])
                    await Playback.shared.takeOver(type: Kind(rawValue: a.type ?? "movie") ?? .movie, metaId: metaId, videoId: a.video, at: at, duration: s?.duration ?? 0)
                }
            }
        default:
            break
        }
    }

    private func apply(_ c: [String: Any]) {
        let pb = Playback.shared
        guard pb.isOpen else { return }
        switch c["cmd"] as? String {
        case "pause": pb.control("pause", value: true)
        case "play": pb.control("pause", value: false)
        case "seek": if let p = c["pos"] as? Double { pb.control("seek", value: p) }
        case "next": pb.nextEpisode()
        case "stop": pb.letGo(to: c["name"] as? String, keep: c["keep"] as? Bool ?? false)
        default: break
        }
    }

    // MARK: controlling the other device

    func togglePause(_ d: OtherDevice) {
        let want = !d.paused
        pending = (d.id, want, .now)
        playingElsewhere?.paused = want
        Task { _ = await request("POST", "/v1/me/device/\(d.id)/cmd", ["cmd": want ? "pause" : "play", "from": me]) }
    }

    /// Move it to this device: stop there, carry on here at the same spot.
    func playHere(_ d: OtherDevice) {
        playingElsewhere = nil
        Task {
            // in a watch party there: the party comes with you (keep: the other device lets go without ending or leaving it)
            let party = d.party.flatMap { $0.isEmpty ? nil : $0 }
            _ = await request("POST", "/v1/me/device/\(d.id)/cmd", ["cmd": "stop", "from": me, "keep": party != nil])
            busyElsewhere = nil
            if party == "guest", let host = d.partyHost {
                // on someone's couch: carry on following them (their film, their moment)
                try? await Task.sleep(for: .milliseconds(600))
                await Together.shared.join(host: host, name: d.partyName ?? "them")
                return
            }
            let tag = d.streamTag.flatMap { $0.data(using: .utf8) }.flatMap { try? JSONSerialization.jsonObject(with: $0) as? [String: Any] }
            await Playback.shared.takeOver(type: Kind(rawValue: d.type) ?? .movie, metaId: d.metaId, videoId: d.videoId, at: d.pos, duration: d.duration, tag: tag)
            if party == "host" { await Together.shared.resumeHosting() }
        }
    }
}

// MARK: a watch party's countdown (a Live Activity)

/// The next watch party you're in counts down on the Lock Screen and in the
/// Dynamic Island for the eight hours before it (as long as iOS lets one
/// run). The server can start it too, the moment a party is called.
@MainActor
enum PartyCountdown {
    private static var wired = false

    static func sync(_ parties: [WatchParty]) {
        guard ActivityAuthorizationInfo().areActivitiesEnabled else { return }
        wire()
        let me = Account.shared.discord?.id
        let now = Date()
        // the next one you said yes to (or are hosting), from eight hours out until a quarter of an hour in
        let next = parties.filter { ($0.mine == true || $0.host == me) && $0.at.timeIntervalSince(now) < 8 * 3600 && $0.at.timeIntervalSince(now) > -900 }.min { $0.at < $1.at }
        let live = Activity<PartyAttributes>.activities
        for a in live where a.attributes.partyId != next?.id {
            // (one the server started for a party you haven't answered stays until you do, or it's over)
            let still = parties.first { $0.id == a.attributes.partyId }
            if still == nil || still?.mine == false || (still?.at.timeIntervalSince(now) ?? -1000) < -900 { Task { await a.end(nil, dismissalPolicy: .immediate) } }
        }
        guard let p = next else { return }
        let state = PartyAttributes.ContentState(at: p.at, going: p.going.count)
        if let a = live.first(where: { $0.attributes.partyId == p.id }) {
            if a.content.state != state { Task { await a.update(.init(state: state, staleDate: p.at.addingTimeInterval(900))) } }
            return
        }
        Task {
            let art = await Playback.liveArt(id: p.title.id, urls: [p.title.backdropURL, p.title.posterURL].compactMap { $0 })
            guard !Activity<PartyAttributes>.activities.contains(where: { $0.attributes.partyId == p.id }) else { return }
            let attrs = PartyAttributes(partyId: p.id, title: p.title.name, host: p.hostName, metaId: p.title.id, type: p.title.type.rawValue, image: art.file)
            _ = try? Activity.request(attributes: attrs, content: .init(state: state, staleDate: p.at.addingTimeInterval(900)))
        }
    }

    /// (the address the server needs to start one while the app is shut)
    private static func wire() {
        guard !wired else { return }
        wired = true
        if #available(iOS 17.2, *) {
            Task {
                for await t in Activity<PartyAttributes>.pushToStartTokenUpdates {
                    Devices.shared.tell(["party": t.map { String(format: "%02x", $0) }.joined()])
                }
            }
        }
    }
}
