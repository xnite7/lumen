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
    /// another of your devices that's playing, whether or not this one is too
    /// (playingElsewhere is the bar's: it stays out of the way while this one plays)
    @ObservationIgnored private var other: OtherDevice?
    /// watching together right now, as the couch server has it: role "host" (guests, names) or "guest" (host)
    @ObservationIgnored private var couch: [String: Any]?
    /// check-ins in a row that didn't reach the server
    @ObservationIgnored private var missed = 0
    /// "stop it on your other device?" is on screen
    @ObservationIgnored private var asking = false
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

    private func request(_ method: String, _ path: String, _ body: [String: Any], timeout: TimeInterval? = nil) async -> [String: Any]? {
        guard let tok = await Account.shared.token() else { return nil }
        var r = URLRequest(url: URL(string: crewURL + path)!)
        r.httpMethod = method
        if let timeout { r.timeoutInterval = timeout }
        r.cachePolicy = .reloadIgnoringLocalCacheData
        r.setValue("application/json", forHTTPHeaderField: "content-type")
        r.setValue("Bearer \(tok)", forHTTPHeaderField: "authorization")
        r.httpBody = try? JSONSerialization.data(withJSONObject: body)
        guard let (d, res) = try? await Net.session.data(for: r), (res as? HTTPURLResponse)?.statusCode == 200 else { return nil }
        return try? JSONSerialization.jsonObject(with: d) as? [String: Any]
    }

    /// `quick`: someone's waiting on the answer (a press of Play): a few seconds at most.
    private func tick(force: Bool = false, quick: Bool = false) async {
        guard Account.shared.known, force || UIApplication.shared.applicationState == .active || Playback.shared.isOpen else { return }
        let pb = Playback.shared
        var body: [String: Any] = ["id": me, "name": UIDevice.current.userInterfaceIdiom == .pad ? "iPad" : "iPhone", "kind": kind]
        if pb.isOpen, let m = pb.meta {
            var p: [String: Any] = [
                "metaId": m.id, "type": m.type.rawValue, "title": m.name, "videoId": pb.episode?.id ?? m.id,
                "pos": pb.lastPos, "duration": pb.lastDur, "paused": pb.paused,
                // how long ago you started it here: of your devices, the last to start is the one that plays
                // (a phone waking with an old player open doesn't take the film back from the PC)
                "age": Int(max(0, Date().timeIntervalSince(pb.began)) * 1000),
            ]
            if let e = pb.episode { p["episode"] = "S\(e.season ?? 0) E\(e.episode ?? 0) · \(e.label)" }
            if let x = m.poster { p["poster"] = x }
            if let x = m.background { p["background"] = x }
            body["playing"] = p
        }
        guard let r = await request("PUT", "/v1/me/device", body, timeout: quick ? 4 : nil) else {
            // (one missed beat isn't the other device stopping: the bar stays for a couple)
            missed += 1
            if missed >= 3 {
                playingElsewhere = nil
                other = nil
            }
            return
        }
        missed = 0
        couch = r["couch"] as? [String: Any]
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
                                art: [p["background"] as? String, p["poster"] as? String].compactMap { $0 }.filter { $0.hasPrefix("http") })
            break
        }
        if var f = found, let pend = pending, pend.id == f.id {
            if f.paused == pend.paused || Date().timeIntervalSince(pend.at) > 6 { pending = nil } else { f.paused = pend.paused; found = f }
        }
        other = found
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
    private func wireRemote() {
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

    /// cards whose push token is already being passed on to the server
    @ObservationIgnored private var tokened: Set<String> = []

    private func adopt(_ a: Activity<CouchActivityAttributes>) {
        guard let dev = a.attributes.deviceId else { return }
        if remote?.id != a.id {
            // (a second card about the same device: the one before it goes)
            if let old = remote, old.attributes.deviceId == dev {
                remote = nil
                Task { await old.end(nil, dismissalPolicy: .immediate) }
            }
            if remote == nil {
                remote = a
                remoteKey = dev + "|" + (a.attributes.video ?? "")
                remoteState = a.content.state
            }
        }
        // its address goes to the server once, for the card this app put up as
        // much as one the server did (the app's own never got there: the server
        // couldn't pause, move or take down that card while the app was shut)
        guard tokened.insert(a.id).inserted else { return }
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
            if !dev.isEmpty { live(["device": dev, "ended": true]) }
            return
        }
        remoteGone = nil
        let key = d.id + "|" + (d.videoId ?? d.metaId)
        let state = CouchActivityAttributes.ContentState(paused: d.paused, position: d.pos, duration: d.duration, sampledAt: .now)
        // (paused ten minutes it dims; a running one is stale once its film would be over)
        let stale = d.paused ? Date().addingTimeInterval(600) : Date().addingTimeInterval(max(30, d.duration - d.pos) + 30)
        if let a = remote, key == remoteKey {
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
            if let have = Activity<CouchActivityAttributes>.activities.first(where: { $0.attributes.deviceId == d.id && ($0.attributes.video ?? "") == (d.videoId ?? d.metaId) }) {
                self.adopt(have)
                return
            }
            let attrs = CouchActivityAttributes(title: d.title, subtitle: d.episode, tint: tint, image: file, hasNext: false,
                                                device: d.name, deviceId: d.id, deviceKind: d.kind, video: d.videoId ?? d.metaId, metaId: d.metaId, type: d.type)
            guard let a = try? Activity.request(attributes: attrs, content: .init(state: state, staleDate: stale), pushType: .token) else { return }
            self.remote = a
            self.remoteKey = key
            self.remoteState = state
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
        case "stop":
            pb.control("stop")
            // (which device took over, so the player closing isn't a mystery)
            if let n = c["name"] as? String, !n.isEmpty { HUD.show(other?.symbol ?? "desktopcomputer", "Playing on \(n) now") }
        default: break
        }
    }

    // MARK: one place at a time

    /// Before something starts on this device: is another of your devices
    /// playing? Starting here stops it there, so that's asked first, by name.
    /// True: go ahead (the other one stops once this one is really playing: a
    /// title none of your sources has leaves it alone). False: you said no, or
    /// it's the very thing playing there and it's moving over instead.
    /// `exact`: a particular stream or moment was asked for (not "carry on").
    /// `joining`: this is joining that person's couch.
    func mayPlay(_ title: String, metaId: String, videoId: String?, exact: Bool = false, joining host: String? = nil) async -> Bool {
        guard Account.shared.known else { return true }
        // (asked afresh: what the bar last heard can be a few seconds old)
        await tick(force: true, quick: true)
        guard let d = other else { return true }
        guard !asking else { return false }
        // "Severance (S1 E2)", as the bar has it
        var there = d.title.isEmpty ? "what's playing" : d.title
        if !d.title.isEmpty, let code = d.episode.components(separatedBy: " · ").first, !code.isEmpty { there += " (" + code + ")" }
        // the very thing playing there: it moves over instead
        let thereVideo: String = d.videoId ?? d.metaId
        let sameVideo: Bool = videoId == nil || videoId == thereVideo
        let same: Bool = host == nil && !exact && !metaId.isEmpty && d.metaId == metaId && sameVideo
        let head: String
        var message: String
        let go: String
        if same {
            head = "Move it here?"
            message = "\(there) is playing on \(d.name). It stops there and carries on here from the same spot."
            go = "Move Here"
        } else if let host {
            head = "Stop \(there) on \(d.name)?"
            message = "couch plays in one place at a time. Joining \(host)'s couch here stops \(there) on \(d.name)."
            go = "Join Here"
        } else {
            head = "Stop \(there) on \(d.name)?"
            let this = title.isEmpty ? "this" : title
            message = "couch plays in one place at a time. Playing \(this) here stops \(there) on \(d.name)."
            go = "Play Here"
        }
        // watching together there: what stopping it does to the others
        if let c = couch, let role = c["role"] as? String {
            if role == "host" {
                let names = c["names"] as? [String] ?? []
                let n = (c["guests"] as? NSNumber)?.intValue ?? names.count
                var who = "\(n) people"
                if n == 1, names.count == 1 { who = names[0] }
                if n == 2, names.count == 2 { who = names[0] + " and " + names[1] }
                let verb = n == 1 ? "is" : "are"
                message += " \(who) \(verb) watching with you there: the couch ends for them too."
            } else if role == "guest" {
                let whose = c["host"] as? String ?? "their"
                message += " You'll leave \(whose)'s couch."
            }
        }
        asking = true
        let yes = await confirm(head, message, go)
        asking = false
        guard yes else { return false }
        if same {
            playHere(d)
            return false
        }
        return true
    }

    /// The player just opened here: say so now (not at the next beat), so your
    /// other device lets go right away.
    func started() {
        Task { await tick(force: true) }
    }

    private func confirm(_ title: String, _ message: String, _ go: String) async -> Bool {
        // (nowhere to ask from, mid-way through a screen closing: nothing starts, and it says why)
        guard let top = Playback.top(), top.viewIfLoaded?.window != nil, !top.isBeingDismissed else {
            HUD.show("exclamationmark.circle", "Something of yours is playing on another device. Try again.")
            return false
        }
        return await withCheckedContinuation { (c: CheckedContinuation<Bool, Never>) in
            let a = UIAlertController(title: title, message: message, preferredStyle: .alert)
            a.addAction(UIAlertAction(title: "Cancel", style: .cancel) { _ in c.resume(returning: false) })
            let yes = UIAlertAction(title: go, style: .default) { _ in c.resume(returning: true) }
            a.addAction(yes)
            a.preferredAction = yes
            top.present(a, animated: true)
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
        other = nil
        Task {
            _ = await request("POST", "/v1/me/device/\(d.id)/cmd", ["cmd": "stop", "from": me])
            await Playback.shared.takeOver(type: Kind(rawValue: d.type) ?? .movie, metaId: d.metaId, videoId: d.videoId, at: d.pos, duration: d.duration)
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
