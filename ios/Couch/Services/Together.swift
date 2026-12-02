// Watch together, as a guest: ask to join someone's couch; when they let
// you in, this phone plays the same title (their release when one of your
// sources has it) and stays on their moment: their pause, play and skips
// arrive over a live line to the couch server, and small drift is eased out
// with the playback speed instead of jumping about. The same rules the PC
// and Mac apps follow, so a couch can be any mix of them.

import Foundation
import Observation

@MainActor @Observable
final class Together {
    static let shared = Together()

    struct With: Equatable {
        var host: String
        var name: String
    }
    /// waiting for them to answer
    private(set) var asking: With?
    /// on their couch
    private(set) var following: With?
    /// they handed the remote round: your pause and skips move everyone
    private(set) var canControl = false

    private struct HostState {
        var video = "", meta = "", type = "", tag: [String: Any]?
        var pos = 0.0, paused = false, stalled = false
        var got = Date()
    }
    private var askId: String?
    private var askTask: Task<Void, Never>?
    private var hostState: HostState?
    private var socket: URLSessionWebSocketTask?
    private var beat: Task<Void, Never>?
    private var watchers: [NSObjectProtocol] = []
    private var rtt = 0.3
    private var speed = 1.0
    private var switching = false
    private var holdUntil = Date.distantPast
    private var bufSince: Date?
    private var bufSent = false
    private var stalledSince: Date?
    private var drops = 0
    private var toldRemote = Date.distantPast

    private init() {}

    private func call(_ method: String, _ path: String, _ body: [String: Any]? = nil) async -> (ok: Bool, v: [String: Any]) {
        guard let tok = await Account.shared.token() else { return (false, ["error": "sign in first"]) }
        var r = URLRequest(url: URL(string: crewURL + path)!)
        r.httpMethod = method
        r.timeoutInterval = 12
        r.cachePolicy = .reloadIgnoringLocalCacheData
        r.setValue("Bearer \(tok)", forHTTPHeaderField: "authorization")
        if let body {
            r.setValue("application/json", forHTTPHeaderField: "content-type")
            r.httpBody = try? JSONSerialization.data(withJSONObject: body)
        }
        guard let (d, res) = try? await Net.session.data(for: r) else { return (false, [:]) }
        let v = (try? JSONSerialization.jsonObject(with: d) as? [String: Any]) ?? [:]
        return ((res as? HTTPURLResponse)?.statusCode == 200, v)
    }

    // MARK: asking

    func ask(_ m: CrewMember) {
        guard asking == nil, following == nil else { return }
        guard Sources.shared.any else {
            Playback.shared.problem = "Add a source first. Settings → Sources lets you add your own server."
            return
        }
        let with = With(host: m.id, name: m.name)
        asking = with
        askTask = Task {
            let (ok, v) = await call("POST", "/v1/ask", ["to": m.id])
            guard ok, let id = v["id"] as? String else {
                if asking == with { asking = nil }
                HUD.show("person.2.slash", v["error"] as? String ?? "couldn't reach \(m.name)")
                return
            }
            askId = id
            // (their card to answer runs for 45 seconds)
            let until = Date().addingTimeInterval(50)
            while Date() < until {
                try? await Task.sleep(for: .seconds(2))
                if Task.isCancelled || asking != with { return }
                let status = await call("GET", "/v1/ask/\(id)").v["status"] as? String ?? "pending"
                if status == "pending" { continue }
                if Task.isCancelled || asking != with { return }
                asking = nil
                askId = nil
                switch status {
                case "accepted": await follow(with)
                case "declined": HUD.show("sofa", "\(m.name) wants the couch to themselves")
                case "ended": HUD.show("stop.circle", "\(m.name) stopped watching")
                default: HUD.show("clock", "that ask ran out")
                }
                return
            }
            _ = await call("DELETE", "/v1/ask/\(id)")
            if asking == with {
                asking = nil
                askId = nil
                HUD.show("clock", "\(m.name) didn't answer")
            }
        }
    }

    func cancelAsk() {
        askTask?.cancel()
        askTask = nil
        asking = nil
        if let id = askId {
            askId = nil
            Task { _ = await call("DELETE", "/v1/ask/\(id)") }
        }
    }

    // MARK: joining

    private func follow(_ with: With) async {
        // their player reports within a second or two
        var room: [String: Any]?
        for _ in 0..<10 {
            room = await call("GET", "/v1/room/\(with.host)").v["room"] as? [String: Any]
            if room != nil { break }
            try? await Task.sleep(for: .seconds(1))
        }
        guard let room else {
            HUD.show("person.2.slash", "couldn't catch up with \(with.name)")
            return
        }
        take(room)
        following = with
        switching = true
        drops = 0
        guard await load() else {
            leave()
            return
        }
        watch()
        connect(with.host)
        beat?.cancel()
        beat = Task { [weak self] in
            var n = 0
            while !Task.isCancelled {
                try? await Task.sleep(for: .milliseconds(500))
                guard let self, self.following == with else { return }
                n += 1
                if n % 6 == 0 { self.send(["k": "ping", "c": Date().timeIntervalSince1970 * 1000]) }
                self.apply()
            }
        }
        try? await Task.sleep(for: .seconds(1))
        Playback.shared.control("note", value: "watching with \(with.name)")
    }

    /// Play what the host is on, from where they are.
    private func load() async -> Bool {
        guard let h = hostState else { return false }
        let type = Kind(rawValue: h.type) ?? .movie
        let pb = Playback.shared
        let m: MetaDetail
        if let cur = pb.meta, cur.id == h.meta, pb.isOpen {
            m = cur
        } else if let got = try? await Cinemeta.shared.meta(type, h.meta) {
            m = got
        } else {
            pb.problem = "couldn't load what they're watching"
            return false
        }
        let ep = m.videos?.first { $0.id == h.video }
        let same = await Sources.shared.matching(m.type, ep?.id ?? m.id, tag: h.tag)
        await pb.play(m, episode: ep, stream: same, from: max(0, hostNow() + 2))
        guard pb.problem == nil, pb.isOpen else { return false }
        // (the load is under way: no syncing until it plays, or half a minute at most)
        Task {
            let until = Date().addingTimeInterval(25)
            while Date() < until {
                try? await Task.sleep(for: .milliseconds(500))
                if let p = CouchMPVPlayer.current, p.moment.duration > 0, !p.moment.buffering { break }
            }
            switching = false
            holdUntil = Date().addingTimeInterval(0.5)
        }
        return true
    }

    private func take(_ d: [String: Any]) {
        func s(_ a: String, _ b: String) -> String { d[a] as? String ?? d[b] as? String ?? "" }
        func n(_ a: String, _ b: String) -> Double { (d[a] as? NSNumber)?.doubleValue ?? (d[b] as? NSNumber)?.doubleValue ?? 0 }
        func f(_ a: String, _ b: String) -> Bool { d[a] as? Bool ?? d[b] as? Bool ?? false }
        var h = HostState()
        h.video = s("v", "videoId")
        h.meta = s("m", "metaId")
        h.type = s("ty", "type")
        if let sk = d["sk"] as? String, let data = sk.data(using: .utf8) { h.tag = try? JSONSerialization.jsonObject(with: data) as? [String: Any] }
        h.pos = n("p", "now")
        h.paused = f("pa", "paused")
        h.stalled = f("st", "stalled")
        // (a room read without "now": its position is as old as its stamp)
        hostState = h
        canControl = f("sh", "shared")
    }

    /// where the host is this instant
    private func hostNow() -> Double {
        guard let h = hostState else { return 0 }
        if h.paused || h.stalled { return h.pos }
        return h.pos + Date().timeIntervalSince(h.got) + rtt / 2
    }

    // MARK: the live line

    private func connect(_ host: String) {
        Task {
            guard following?.host == host, let tok = await Account.shared.token(),
                  let enc = tok.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed),
                  let url = URL(string: crewURL.replacingOccurrences(of: "https://", with: "wss://") + "/v1/room/\(host)/ws?t=\(enc)") else { return }
            let ws = URLSession.shared.webSocketTask(with: url)
            socket = ws
            ws.resume()
            send(["k": "ping", "c": Date().timeIntervalSince1970 * 1000])
            while true {
                guard let msg = try? await ws.receive() else { break }
                drops = 0
                if case .string(let t) = msg, let data = t.data(using: .utf8), let d = try? JSONSerialization.jsonObject(with: data) as? [String: Any] { got(d) }
            }
            guard socket === ws, let with = following, with.host == host else { return }
            socket = nil
            // the line went: is the couch still there?
            drops += 1
            let (ok, v) = await call("GET", "/v1/room/\(host)")
            guard following == with else { return }
            if (ok && v["room"] as? [String: Any] == nil) || drops > 6 {
                over("\(with.name) stopped watching")
                return
            }
            if let room = v["room"] as? [String: Any] {
                take(room)
            }
            try? await Task.sleep(for: .seconds(2))
            if following == with { connect(host) }
        }
    }

    private func send(_ v: [String: Any]) {
        guard let ws = socket, let d = try? JSONSerialization.data(withJSONObject: v), let t = String(data: d, encoding: .utf8) else { return }
        ws.send(.string(t)) { _ in }
    }

    private func got(_ d: [String: Any]) {
        switch d["k"] as? String {
        case "s":
            take(d)
            apply()
        case "pong":
            if let c = (d["c"] as? NSNumber)?.doubleValue {
                let r = Date().timeIntervalSince1970 - c / 1000
                if r > 0, r < 5 { rtt = rtt * 0.7 + r * 0.3 }
            }
        case "kicked":
            if let n = following?.name { over("\(n) took the couch back") }
        case "hostleft":
            if let n = following?.name { over("\(n) stopped watching") }
        default:
            break
        }
    }

    // MARK: staying on their moment

    private func setSpeed(_ v: Double) {
        if abs(v - speed) < 0.005 { return }
        speed = v
        Playback.shared.control("speed", value: v)
    }

    private func apply() {
        guard let h = hostState, following != nil, !switching, let p = CouchMPVPlayer.current else { return }
        let pb = Playback.shared
        // they moved on (the next episode, another film): so do we
        if !h.video.isEmpty, h.video != (pb.episode?.id ?? pb.meta?.id ?? "") {
            switching = true
            Task {
                if await load() == false {
                    pb.problem = nil
                    switching = false
                    pb.control("note", value: "none of your sources has what they put on")
                }
            }
            return
        }
        let s = p.moment
        guard s.duration > 0 else { return }
        // behind for more than a moment: tell them, so the couch waits
        let now = Date()
        if s.buffering && (!s.paused || bufSent) {
            let since = bufSince ?? now
            bufSince = since
            if !bufSent, now.timeIntervalSince(since) > 1.2 {
                bufSent = true
                send(["k": "buf", "on": true])
            } else if bufSent, now.timeIntervalSince(since) > 30 {
                bufSent = false
                bufSince = nil
                send(["k": "buf", "on": false])
            }
        } else {
            bufSince = nil
            if bufSent {
                bufSent = false
                send(["k": "buf", "on": false])
            }
        }
        if now < holdUntil { return }
        let target = hostNow()
        let drift = target - s.pos
        if !h.stalled { stalledSince = nil } else if stalledSince == nil { stalledSince = now }
        let stopped = h.paused || (h.stalled && now.timeIntervalSince(stalledSince ?? now) > 0.9)
        if stopped {
            setSpeed(1)
            if !s.paused { pb.control("pause", value: true) }
            // paused: land on their exact frame
            if h.paused, abs(drift) > 0.4 {
                holdUntil = now.addingTimeInterval(1.5)
                pb.control("seek", value: target)
            }
            return
        }
        if h.stalled { return }
        if s.paused {
            if abs(drift) > 0.6 {
                holdUntil = now.addingTimeInterval(1.5)
                pb.control("seek", value: target + 0.4)
            }
            pb.control("pause", value: false)
            return
        }
        if s.buffering { return }
        // a jump (they skipped): go there; small drift: ease it out with the speed
        if abs(drift) > 2.5 {
            setSpeed(1)
            holdUntil = now.addingTimeInterval(2)
            pb.control("seek", value: target + 0.6)
        } else if abs(drift) > 0.25 {
            setSpeed(1 + (abs(drift) > 1 ? 0.08 : 0.04) * (drift > 0 ? 1 : -1))
        } else if abs(drift) < 0.08 {
            setSpeed(1)
        }
    }

    /// The player's own notes: closing it leaves the couch; a pause or skip by
    /// hand goes to everyone when you have the remote (and is undone when not).
    private func watch() {
        guard watchers.isEmpty else { return }
        let nc = NotificationCenter.default
        watchers.append(nc.addObserver(forName: .init("couch.player.closed"), object: nil, queue: .main) { _ in
            MainActor.assumeIsolated { Together.shared.leave() }
        })
        watchers.append(nc.addObserver(forName: .init("couch.player.user"), object: nil, queue: .main) { note in
            let action = note.userInfo?["action"] as? String ?? ""
            let pos = note.userInfo?["pos"] as? Double ?? 0
            MainActor.assumeIsolated { Together.shared.steer(action, pos) }
        })
    }

    private func steer(_ action: String, _ pos: Double) {
        guard let with = following, !switching else { return }
        if canControl {
            holdUntil = Date().addingTimeInterval(1.5)
            if socket != nil {
                send(["k": "cmd", "a": action, "action": action, "p": pos, "pos": pos])
            } else {
                Task { _ = await call("POST", "/v1/room/\(with.host)/cmd", ["action": action, "pos": pos]) }
            }
        } else if Date().timeIntervalSince(toldRemote) > 6 {
            toldRemote = .now
            Playback.shared.control("note", value: "\(with.name) has the remote")
        }
    }

    // MARK: leaving

    /// it ended on their side: what's playing here carries on, on its own
    private func over(_ why: String) {
        stop(tell: false)
        if Playback.shared.isOpen { Playback.shared.control("note", value: why) } else { HUD.show("sofa", why) }
    }

    func leave() { stop(tell: true) }

    private func stop(tell: Bool) {
        guard let with = following else { return }
        following = nil
        hostState = nil
        canControl = false
        switching = false
        bufSent = false
        bufSince = nil
        beat?.cancel()
        beat = nil
        let ws = socket
        socket = nil
        ws?.cancel(with: .normalClosure, reason: nil)
        watchers.forEach { NotificationCenter.default.removeObserver($0) }
        watchers = []
        if speed != 1 {
            speed = 1
            Playback.shared.control("speed", value: 1.0)
        }
        if tell, let me = Account.shared.personId {
            Task { _ = await call("DELETE", "/v1/room/\(with.host)/\(me)") }
        }
    }
}
