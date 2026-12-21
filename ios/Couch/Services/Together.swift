// Watch together, as a guest: ask to join someone's couch; when they let
// you in, this phone plays the same title (their release when one of your
// sources has it) and stays on their moment: their pause, play and skips
// arrive over a live line to the couch server, and small drift is eased out
// with the playback speed instead of jumping about. The same rules the PC
// and Mac apps follow, so a couch can be any mix of them.

import Foundation
import Observation
import UIKit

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
    /// friends are on your couch (you're the host)
    private(set) var hosting = false
    /// on a couch, yours or someone else's
    var inSession: Bool { following != nil || hosting }
    /// whose couch (for handing it to your other device)
    var partyHost: String? { following?.host ?? (hosting ? Account.shared.personId : nil) }
    var partyName: String? { following?.name }
    /// the couch's id on the server: the host's
    private var room: String? { following?.host ?? (hosting ? Account.shared.personId : nil) }
    private var guests: [String] = []
    private var heldFor: String?
    private var inbox: Task<Void, Never>?
    private var asksSeen: Set<String> = []
    private var chat: Task<Void, Never>?
    private var chatLast = 0

    private struct HostState {
        var video = "", meta = "", type = "", tag: [String: Any]?
        var pos = 0.0, paused = false, stalled = false
        /// the server's clock when this was worked out (ms; 0 = an older server)
        var ts = 0.0
        var got = Date()
    }
    private var askId: String?
    private var askTask: Task<Void, Never>?
    private var hostState: HostState?
    private var socket: URLSessionWebSocketTask?
    private var beat: Task<Void, Never>?
    private var watchers: [NSObjectProtocol] = []
    private var rtt = 0.3
    /// (round trip ms, server clock minus ours ms) from the pings: the quickest one is trusted
    private var clock: [(rtt: Double, off: Double)] = []
    private var drAt = Date.distantPast

    /// the server's clock right now (ms), as far as we can tell
    private func serverNow() -> Double? {
        guard let best = clock.min(by: { $0.rtt < $1.rtt }) else { return nil }
        return Date().timeIntervalSince1970 * 1000 + best.off
    }

    /// a pong: how long the trip took, and what the server's clock read
    private func pong(_ d: [String: Any]) {
        guard let c = (d["c"] as? NSNumber)?.doubleValue else { return }
        let r = Date().timeIntervalSince1970 - c / 1000
        guard r > 0, r < 5 else { return }
        rtt = rtt * 0.7 + r * 0.3
        if let t = (d["t"] as? NSNumber)?.doubleValue {
            clock.append((r * 1000, t + r * 500 - Date().timeIntervalSince1970 * 1000))
            if clock.count > 10 { clock.removeFirst() }
        }
    }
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
                if n <= 10 || n % 6 == 0 { self.send(["k": "ping", "c": Date().timeIntervalSince1970 * 1000]) }
                self.checkLine()
                self.apply()
            }
        }
        session(on: true)
        try? await Task.sleep(for: .seconds(1))
        Playback.shared.control("note", value: "watching with \(with.name)")
    }

    // MARK: hosting (friends on your couch)

    /// From launch: while something plays here, see who asks to join.
    func listen() {
        guard inbox == nil else { return }
        inbox = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(4))
                guard let self else { return }
                // (the film closed, or you joined someone: any card still up is over)
                guard Playback.shared.isOpen, self.following == nil, let me = Account.shared.personId, Account.shared.crew else { self.clearOffers(); continue }
                let r = await self.call("GET", "/v1/inbox/\(me)")
                guard r.ok else { continue }
                let asks = r.v["asks"] as? [[String: Any]] ?? []
                // an ask that's no longer waiting (withdrawn, ran out, they left, they came back): its card goes
                let live = Set(asks.compactMap { $0["id"] as? String })
                for (id, card) in self.offered where !live.contains(id) {
                    card.dismiss(animated: true)
                    self.offered[id] = nil
                }
                for a in asks {
                    guard let id = a["id"] as? String, self.asksSeen.insert(id).inserted else { continue }
                    self.offer(id, a["fromName"] as? String ?? "someone")
                }
            }
        }
    }

    /// the "wants to watch with you" cards on screen, by ask
    private var offered: [String: UIAlertController] = [:]
    private func clearOffers() {
        for card in offered.values { card.dismiss(animated: true) }
        offered = [:]
    }

    private func offer(_ ask: String, _ name: String) {
        guard let top = Playback.top() else { return }
        let a = UIAlertController(title: "\(name) wants to watch with you", message: "They'll see the same thing at the same moment, and follow your pause and skips.", preferredStyle: .alert)
        a.addAction(UIAlertAction(title: "Not now", style: .cancel) { _ in
            Task { @MainActor in self.offered[ask] = nil; _ = await self.call("POST", "/v1/ask/\(ask)", ["accept": false]) }
        })
        a.addAction(UIAlertAction(title: "Let them in", style: .default) { _ in
            Task { @MainActor in
                self.offered[ask] = nil
                let r = await self.call("POST", "/v1/ask/\(ask)", ["accept": true, "metaId": Playback.shared.meta?.id ?? ""])
                guard r.ok else {
                    Playback.shared.control("note", value: r.v["error"] as? String ?? "that ask ran out")
                    return
                }
                self.host()
                Playback.shared.control("note", value: "\(name) is on your couch")
            }
        })
        offered[ask] = a
        top.present(a, animated: true)
    }

    private func host() {
        guard !hosting, following == nil, let me = Account.shared.personId else { return }
        hosting = true
        drops = 0
        watch()
        connect(me)
        session(on: true)
        beat?.cancel()
        beat = Task { [weak self] in
            var n = 0
            while !Task.isCancelled {
                try? await Task.sleep(for: .milliseconds(500))
                guard let self, self.hosting else { return }
                n += 1
                if n <= 10 || n % 10 == 0 { self.send(["k": "ping", "c": Date().timeIntervalSince1970 * 1000]) }
                self.checkLine()
                // where this player is, twice a second (the server passes it to everyone)
                self.report()
            }
        }
    }

    private var lastReport: (pos: Double, paused: Bool, video: String, at: Date)?
    private func report() {
        let pb = Playback.shared
        guard hosting, let m = pb.meta, let p = CouchMPVPlayer.current else { return }
        let s = p.moment
        let video = pb.episode?.id ?? m.id
        // only when something changed, or once a second while it plays
        if let l = lastReport, l.video == video, l.paused == s.paused, Date().timeIntervalSince(l.at) < 1,
           abs((l.pos + (s.paused ? 0 : Date().timeIntervalSince(l.at))) - s.pos) < 0.75 { return }
        lastReport = (s.pos, s.paused, video, .now)
        var tag: [String: Any] = ["t": String((pb.stream?.title ?? pb.stream?.name ?? "").prefix(80))]
        if let u = pb.stream?.url, u.count < 480 { tag["u"] = u }
        // (the file's own name: a guest finds the same file among theirs, whichever source and account it comes through)
        if let f = pb.stream?.behaviorHints?.filename, !f.isEmpty { tag["fn"] = f }
        let sk = (try? JSONSerialization.data(withJSONObject: tag)).flatMap { String(data: $0, encoding: .utf8) } ?? ""
        var line: [String: Any] = ["k": "s", "v": video, "m": m.id, "ty": m.type.rawValue, "ti": m.name, "sk": sk, "p": s.pos, "pa": s.paused,
                                   "st": s.buffering && !s.paused, "du": s.duration, "sh": false, "lag": rtt / 2 * 1000]
        // (when this was sampled, on the server's clock)
        if let now = serverNow() { line["ts"] = now }
        send(line)
    }

    /// The host's side of the line: who's here, who's behind, what a guest with the remote asked.
    private func hostGot(_ d: [String: Any]) {
        switch d["k"] as? String {
        case "guests":
            let list = d["list"] as? [[String: Any]] ?? []
            guests = list.compactMap { $0["name"] as? String }
            // someone's still loading: the couch waits for them, then carries on
            let behind = list.first { ($0["live"] as? Bool ?? false) && ($0["buf"] as? Bool ?? false) }?["name"] as? String
            if let behind, heldFor == nil, CouchMPVPlayer.current?.moment.paused == false {
                heldFor = behind
                Playback.shared.control("pause", value: true)
                Playback.shared.control("note", value: "waiting for \(behind)…")
            } else if behind == nil, heldFor != nil {
                heldFor = nil
                Playback.shared.control("pause", value: false)
            }
            if list.isEmpty, !guests.isEmpty { guests = [] }
        case "left":
            Playback.shared.control("note", value: "\(d["name"] as? String ?? "someone") left your couch")
        case "cmd":
            let action = d["action"] as? String ?? d["a"] as? String ?? ""
            let pos = (d["pos"] as? NSNumber)?.doubleValue ?? (d["p"] as? NSNumber)?.doubleValue
            switch action {
            case "pause": Playback.shared.control("pause", value: true)
            case "play": Playback.shared.control("pause", value: false)
            case "seek": if let pos { Playback.shared.control("seek", value: pos) }
            default: break
            }
        default:
            break
        }
    }

    // MARK: on a couch: reactions, a line of chat, the walkie-talkie

    private var extras: [NSObjectProtocol] = []
    private func session(on: Bool) {
        Playback.shared.control("session", value: on)
        chat?.cancel()
        chat = nil
        extras.forEach { NotificationCenter.default.removeObserver($0) }
        extras = []
        guard on else {
            Voice.shared.send = nil
            Voice.shared.end()
            return
        }
        Voice.shared.send = { [weak self] v in self?.send(v) }
        let nc = NotificationCenter.default
        extras.append(nc.addObserver(forName: .init("couch.player.couch"), object: nil, queue: .main) { _ in
            MainActor.assumeIsolated { Together.shared.menu() }
        })
        extras.append(nc.addObserver(forName: .init("couch.player.talk"), object: nil, queue: .main) { n in
            let on = n.userInfo?["on"] as? Bool ?? false
            MainActor.assumeIsolated { Voice.shared.talk(on) }
        })
        // (the player may have opened a moment after: say again that a couch is on)
        extras.append(nc.addObserver(forName: .init("couch.player.ready"), object: nil, queue: .main) { _ in
            MainActor.assumeIsolated { if Together.shared.inSession { Playback.shared.control("session", value: true) } }
        })
        chatLast = 0
        chat = Task { [weak self] in
            var first = true
            while !Task.isCancelled {
                try? await Task.sleep(for: .milliseconds(2500))
                guard let self, let room = self.room else { return }
                let v = await self.call("GET", "/v1/react/\(room)?since=\(self.chatLast)").v
                let me = Account.shared.personId
                for r in v["reactions"] as? [[String: Any]] ?? [] {
                    // (what was said before you sat down isn't news)
                    guard !first, r["who"] as? String != me else { continue }
                    let name = r["name"] as? String ?? "someone"
                    if let t = r["text"] as? String, !t.isEmpty {
                        Playback.shared.control("note", value: "\(name): \(t)")
                    } else if let e = r["emoji"] as? String, !e.isEmpty {
                        Playback.shared.control("note", value: "\(name)  \(e)")
                    }
                }
                if let l = (v["last"] as? NSNumber)?.intValue { self.chatLast = max(self.chatLast, l) }
                first = false
            }
        }
    }

    /// The couch button in the player: react, say something, leave.
    private func menu() {
        guard let top = Playback.top(), let room else { return }
        let with = following?.name ?? (guests.isEmpty ? "your couch" : guests.joined(separator: ", "))
        let a = UIAlertController(title: hosting ? "On your couch: \(with)" : "Watching with \(with)", message: nil, preferredStyle: .alert)
        for e in ["😂", "😮", "😭", "🔥", "❤️", "👏"] {
            a.addAction(UIAlertAction(title: e, style: .default) { _ in
                Task { @MainActor in
                    _ = await self.call("POST", "/v1/react/\(room)", ["emoji": e])
                    Playback.shared.control("note", value: "you  \(e)")
                }
            })
        }
        a.addAction(UIAlertAction(title: "Say something…", style: .default) { _ in
            let t = UIAlertController(title: "Say something", message: nil, preferredStyle: .alert)
            t.addTextField { $0.placeholder = "to everyone on the couch"; $0.autocapitalizationType = .sentences }
            t.addAction(UIAlertAction(title: "Cancel", style: .cancel))
            t.addAction(UIAlertAction(title: "Send", style: .default) { _ in
                let words = String((t.textFields?.first?.text ?? "").trimmingCharacters(in: .whitespacesAndNewlines).prefix(200))
                guard !words.isEmpty else { return }
                Task { @MainActor in
                    let r = await self.call("POST", "/v1/react/\(room)", ["text": words])
                    Playback.shared.control("note", value: r.ok ? "you: \(words)" : (r.v["error"] as? String ?? "couldn't send that"))
                }
            })
            Playback.top()?.present(t, animated: true)
        })
        if hosting {
            a.addAction(UIAlertAction(title: "End the couch for everyone", style: .destructive) { _ in self.leave() })
        } else {
            a.addAction(UIAlertAction(title: "Leave the couch", style: .destructive) { _ in self.leave() })
        }
        a.addAction(UIAlertAction(title: "Close", style: .cancel))
        top.present(a, animated: true)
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
        h.ts = (d["ts"] as? NSNumber)?.doubleValue ?? 0
        // (a room read without "now": its position is as old as its stamp)
        hostState = h
        canControl = f("sh", "shared")
    }

    /// where the host is this instant
    private func hostNow() -> Double {
        guard let h = hostState else { return 0 }
        if h.paused || h.stalled { return h.pos }
        let old = h.pos + Date().timeIntervalSince(h.got) + rtt / 2
        // by the server's clock: how long ago it worked this out, however late the line brought it
        if h.ts > 0, let now = serverNow() {
            let byClock = h.pos + min(max((now - h.ts) / 1000, 0), 10)
            // (a clock reading far from the plain estimate isn't trusted)
            if abs(byClock - old) < 1.0 { return byClock }
        }
        return old
    }

    // MARK: the live line

    private func connect(_ host: String) {
        Task {
            guard room == host, let tok = await Account.shared.token(),
                  let enc = tok.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed),
                  let url = URL(string: crewURL.replacingOccurrences(of: "https://", with: "wss://") + "/v1/room/\(host)/ws?t=\(enc)") else { return }
            let ws = URLSession.shared.webSocketTask(with: url)
            socket = ws
            ws.resume()
            send(["k": "ping", "c": Date().timeIntervalSince1970 * 1000])
            heard = .now
            while true {
                guard let msg = try? await ws.receive() else { break }
                drops = 0
                heard = .now
                if case .string(let t) = msg, let data = t.data(using: .utf8), let d = try? JSONSerialization.jsonObject(with: data) as? [String: Any] { got(d) }
            }
            guard socket === ws, room == host else { return }
            socket = nil
            drops += 1
            if hosting {
                // my own couch: just pick the line up again (a few tries)
                if drops > 8 { stop(tell: true); return }
                try? await Task.sleep(for: .seconds(2))
                if hosting { connect(host) }
                return
            }
            guard let with = following else { return }
            // the line went: is the couch still there?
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

    /// when the live line last said anything (it answers every ping, so a silent one is dead)
    private var heard = Date()
    /// A line can die without closing (a lost connection, the other side gone): nothing for 15 s, it's
    /// dropped, which picks it up again (or finds the couch is over).
    private func checkLine() {
        guard let ws = socket, Date().timeIntervalSince(heard) > 15 else { return }
        heard = .now
        ws.cancel(with: .goingAway, reason: nil)
    }

    private func send(_ v: [String: Any]) {
        guard let ws = socket, let d = try? JSONSerialization.data(withJSONObject: v), let t = String(data: d, encoding: .utf8) else { return }
        ws.send(.string(t)) { _ in }
    }

    private func got(_ d: [String: Any]) {
        // someone's voice (the walkie-talkie)
        if d["k"] as? String == "v" {
            if let f = d["f"] as? String, let data = d["d"] as? String { Voice.shared.heard(from: f, data) }
            return
        }
        if hosting {
            if d["k"] as? String == "pong" {
                pong(d)
            } else {
                hostGot(d)
            }
            return
        }
        switch d["k"] as? String {
        case "s":
            take(d)
            apply()
        case "pong":
            pong(d)
        case "kicked":
            if let n = following?.name { over("\(n) took the couch back") }
        case "hostleft":
            if let n = following?.name { over("\(n) stopped watching") }
        case "subs":
            offerSubs(d)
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
        // (tell the server how far off I am, for the host's couch list)
        if !h.stalled, !s.buffering, now.timeIntervalSince(drAt) > 2 {
            drAt = now
            send(["k": "dr", "ms": (drift * 1000).rounded()])
        }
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
        let a = abs(drift)
        if a > 2.0 {
            setSpeed(1)
            holdUntil = now.addingTimeInterval(2)
            pb.control("seek", value: target + 0.6)
        } else if a > 0.08 || (speed != 1 && a > 0.03) {
            // a steady catch-up, stronger the further off (a few fixed steps, not a rate that wobbles);
            // once started it carries on until it's within 30 ms, so it never stops short of in step
            let step = a > 1 ? 0.06 : a > 0.5 ? 0.045 : a > 0.25 ? 0.03 : a > 0.12 ? 0.02 : 0.012
            setSpeed(1 + step * (drift > 0 ? 1 : -1))
        } else {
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
        // (the host's own pause or skip goes out with the next report, at once)
        if hosting {
            if action == "play" { heldFor = nil }
            lastReport = nil
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) { [weak self] in self?.report() }
            return
        }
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
    // MARK: the host's own subtitles

    /// Hosting: your own subtitle file goes to the couch, and each guest is asked whether they want it. (nil: done; else what went wrong)
    func shareSubs(name: String, text: String) async -> String? {
        guard hosting else { return nil }
        let r = await call("PUT", "/v1/room/subs", ["name": name, "text": text])
        return r.ok ? nil : (r.v["error"] as? String ?? "couldn't share them")
    }

    private var subsAsked: Set<String> = []

    /// The host put on their own subtitles: "use them too?" (once each), and if so, they're fetched and switched on here.
    private func offerSubs(_ d: [String: Any]) {
        guard let host = following?.host, let n = (d["n"] as? NSNumber)?.intValue else { return }
        let key = "\(host)#\(n)"
        guard subsAsked.insert(key).inserted else { return }
        let who = (d["from"] as? String) ?? following?.name ?? "The host"
        let name = (d["name"] as? String) ?? "subtitles"
        guard let top = Playback.top() else { return }
        let a = UIAlertController(title: "\(who) put on their own subtitles", message: "“\(name)”. Use them too?", preferredStyle: .alert)
        a.addAction(UIAlertAction(title: "No thanks", style: .cancel))
        let yes = UIAlertAction(title: "Use them", style: .default) { [weak self] _ in
            Task { @MainActor in await self?.takeSubs(host: host, name: name) }
        }
        a.addAction(yes)
        a.preferredAction = yes
        top.present(a, animated: true)
    }

    private func takeSubs(host: String, name: String) async {
        let r = await call("GET", "/v1/room/\(host)/subs")
        guard r.ok, let text = r.v["text"] as? String else {
            HUD.show("exclamationmark.triangle", (r.v["error"] as? String) ?? "couldn't get them")
            return
        }
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("subs", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let safe = name.replacingOccurrences(of: "/", with: "-")
        let file = dir.appendingPathComponent(UUID().uuidString + "-" + (safe.contains(".") ? safe : safe + ".srt"))
        guard (try? text.write(to: file, atomically: true, encoding: .utf8)) != nil else { return }
        let shown = (safe as NSString).deletingPathExtension
        NotificationCenter.default.post(name: .init("couch.player.addsub"), object: nil, userInfo: ["path": file.path, "name": shown])
    }

    private func over(_ why: String) {
        stop(tell: false)
        if Playback.shared.isOpen { Playback.shared.control("note", value: why) } else { HUD.show("sofa", why) }
    }

    func leave() { stop(tell: true) }

    /// Your other device is taking the couch over: let go here without ending it (or leaving it).
    func handOff() { stop(tell: false, bye: false) }

    /// Carry on someone's couch here (the party your other device was in).
    func join(host: String, name: String) async {
        guard following == nil, !hosting else { return }
        await follow(With(host: host, name: name))
    }

    /// Carry on hosting here (your other device was the host): once the film's open, take the host's line.
    func resumeHosting() async {
        for _ in 0..<40 where !Playback.shared.isOpen { try? await Task.sleep(for: .milliseconds(250)) }
        guard Playback.shared.isOpen else { return }
        host()
        Playback.shared.control("note", value: "your couch came with you")
    }

    private func stop(tell: Bool, bye: Bool = true) {
        if hosting {
            // my couch: tell everyone it's over (unless it's moving to another of your devices)
            hosting = false
            if bye { send(["k": "bye"]) }
            guests = []
            heldFor = nil
            lastReport = nil
            beat?.cancel()
            beat = nil
            let ws = socket
            socket = nil
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { ws?.cancel(with: .normalClosure, reason: nil) }
            watchers.forEach { NotificationCenter.default.removeObserver($0) }
            watchers = []
            session(on: false)
            return
        }
        guard let with = following else { return }
        session(on: false)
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
