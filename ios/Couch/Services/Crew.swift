// The crew (couchers): who's on the couch right now and what they're
// watching, and the watch parties you're invited to. The same server the
// PC and Mac apps talk to, so everyone sees everyone.

import Foundation
import Observation
import SwiftUI

struct CrewMember: Identifiable, Hashable {
    var id: String
    var name: String
    var avatar: String?
    var title: String?
    var episode: String?
    var metaId: String?
    var type: String?
    var background: String?
    var paused: Bool
    var pos: Double
    var duration: Double

    var preview: MetaPreview? {
        guard let metaId, metaId.hasPrefix("tt"), let title else { return nil }
        return MetaPreview(id: metaId, type: Kind(rawValue: type ?? "movie") ?? .movie, name: title, background: background)
    }
}

/// A friend who's in The Theatre, couch's cinema on a computer (and the film they're at, when they'd tell you)
struct TheatreGoer: Identifiable, Hashable {
    var id: String
    var name: String
    var avatar: String?
    var film: String?
}

struct WatchParty: Identifiable, Hashable {
    var id: String
    var host: String
    var hostName: String
    var title: MetaPreview
    var at: Date
    var note: String
    /// who said yes
    var going: [String]
    /// what you said (nil = not yet)
    var mine: Bool?
}

@MainActor @Observable
final class Crew {
    static let shared = Crew()
    private(set) var watching: [CrewMember] = []
    /// friends who are in The Theatre right now
    private(set) var theatre: [TheatreGoer] = []
    private(set) var parties: [WatchParty] = []
    /// who has couch Pro, of the people you've added: for the star by their name
    private(set) var couchers: Set<String> = []
    /// the endless champion, when they're someone you've added: the purple crown on their picture
    private(set) var champion: String?
    private var loaded = Date.distantPast
    private var sent = Date.distantPast

    /// show the crew what you're watching (Settings)
    /// Gatekeeper: friends see you're on the couch, not what's on
    var gatekeeper: Bool = UserDefaults.standard.bool(forKey: "crew.gatekeeper") {
        didSet { UserDefaults.standard.set(gatekeeper, forKey: "crew.gatekeeper") }
    }
    var share: Bool = UserDefaults.standard.object(forKey: "crew.share") as? Bool ?? true {
        didSet { UserDefaults.standard.set(share, forKey: "crew.share") }
    }

    private init() {}

    private func request(_ method: String, _ path: String, _ body: [String: Any]? = nil, anyone: Bool = false) async -> [String: Any]? {
        if Pretend.on { return await Pretend.answer(path) }
        guard anyone || Account.shared.crew, let tok = await Account.shared.token() else { return nil }
        var r = URLRequest(url: URL(string: crewURL + path)!)
        r.httpMethod = method
        r.timeoutInterval = 12
        r.cachePolicy = .reloadIgnoringLocalCacheData
        r.setValue("Bearer \(tok)", forHTTPHeaderField: "authorization")
        if let body {
            r.setValue("application/json", forHTTPHeaderField: "content-type")
            r.httpBody = try? JSONSerialization.data(withJSONObject: body)
        }
        guard let (d, res) = try? await Net.session.data(for: r), (res as? HTTPURLResponse)?.statusCode == 200 else { return nil }
        return try? JSONSerialization.jsonObject(with: d) as? [String: Any]
    }

    /// Moments and Pick Together: the answer, or what the server said was wrong.
    func ask(_ method: String, _ path: String, _ body: [String: Any]? = nil) async -> (v: [String: Any]?, why: String?) {
        if Pretend.on { return (await Pretend.answer(path), nil) }
        guard Account.shared.crew, let tok = await Account.shared.token(), let u = URL(string: crewURL + path) else { return (nil, "Sign in first") }
        var r = URLRequest(url: u)
        r.httpMethod = method
        r.timeoutInterval = 25
        r.cachePolicy = .reloadIgnoringLocalCacheData
        r.setValue("Bearer \(tok)", forHTTPHeaderField: "authorization")
        if let body {
            r.setValue("application/json", forHTTPHeaderField: "content-type")
            r.httpBody = try? JSONSerialization.data(withJSONObject: body)
        }
        guard let (d, res) = try? await Net.session.data(for: r) else { return (nil, "You're offline") }
        let v = (try? JSONSerialization.jsonObject(with: d)) as? [String: Any]
        let ok = (200..<300).contains((res as? HTTPURLResponse)?.statusCode ?? 0)
        return (ok ? v : nil, ok ? nil : v?["error"] as? String)
    }

    // MARK: your profile picture

    /// A picture of your own (nil = back to the sign-in one). Returns false when it didn't go through.
    func setPicture(_ image: UIImage?) async -> Bool {
        if let image {
            let side = min(image.size.width, image.size.height)
            let fmt = UIGraphicsImageRendererFormat(); fmt.scale = 1
            let sq = UIGraphicsImageRenderer(size: CGSize(width: 512, height: 512), format: fmt).image { _ in
                let k = 512 / side
                image.draw(in: CGRect(x: -(image.size.width - side) / 2 * k, y: -(image.size.height - side) / 2 * k, width: image.size.width * k, height: image.size.height * k))
            }
            guard let jpg = sq.jpegData(compressionQuality: 0.88),
                  let r = await request("PUT", "/v1/me/avatar", ["data": jpg.base64EncodedString(), "type": "image/jpeg"], anyone: true),
                  let u = r["avatar"] as? String else { return false }
            UserDefaults.standard.set(u, forKey: "own.pic")
            ownPicture = u
        } else {
            guard await request("DELETE", "/v1/me/avatar", anyone: true) != nil else { return false }
            UserDefaults.standard.removeObject(forKey: "own.pic")
            ownPicture = nil
        }
        return true
    }

    /// the picture you chose (friends and the crew see it instead of the sign-in one)
    var ownPicture: String? = UserDefaults.standard.string(forKey: "own.pic")

    // MARK: your page on the couch

    private var profileSent: (hash: Int, at: Date)?
    private var profileSoon: Task<Void, Never>?

    /// The library changed: send the page a little later (many changes in a row go as one).
    func profileChanged() {
        profileSoon?.cancel()
        profileSoon = Task { [weak self] in
            try? await Task.sleep(for: .seconds(30))
            guard !Task.isCancelled else { return }
            await self?.publishProfile()
        }
    }

    /// Your page for friends: what you watch here (the PC app sends its own). Only when it changed,
    /// or every few hours. Not while "show the crew what you're watching" is off.
    func publishProfile(force: Bool = false) async {
        // (everyone signed in: friends see it too)
        guard share, Account.shared.isPerson else { return }
        let snap = Library.shared.profileSnapshot()
        guard let data = try? JSONSerialization.data(withJSONObject: snap, options: [.sortedKeys]) else { return }
        let hash = data.hashValue
        if !force, let s = profileSent, s.hash == hash, Date().timeIntervalSince(s.at) < 6 * 3600 { return }
        if await request("PUT", "/v1/profile", snap, anyone: true) != nil { profileSent = (hash, .now) }
    }

    /// (for the pieces of this file that live in extensions)
    func requestPublic(_ method: String, _ path: String) async -> [String: Any]? { await request(method, path) }

    /// Who's watching and the parties. Quiet when you're not a coucher, and
    /// keeps what it had when the server can't be reached.
    func refresh(force: Bool = false) async {
        guard Account.shared.crew else {
            watching = []
            parties = []
            return
        }
        if !force, Date().timeIntervalSince(loaded) < 20 { return }
        loaded = .now
        let me = Account.shared.personId
        if let v = await request("GET", "/v1/presence"), let rows = v["members"] as? [[String: Any]] {
            watching = rows.compactMap { m in
                guard let id = m["id"] as? String, id != me, let w = m["watching"] as? [String: Any], let t = w["title"] as? String, !t.isEmpty else { return nil }
                // (anyone not heard from for a while has left the couch)
                if let at = (m["at"] as? NSNumber)?.doubleValue, Date().timeIntervalSince1970 * 1000 - at > 90_000 { return nil }
                return CrewMember(id: id, name: m["name"] as? String ?? "someone", avatar: m["avatar"] as? String, title: t,
                                  episode: (w["episode"] as? String).flatMap { $0.isEmpty ? nil : $0 }, metaId: w["metaId"] as? String,
                                  type: w["type"] as? String, background: (w["background"] as? String).flatMap { $0.isEmpty ? nil : $0 },
                                  paused: m["paused"] as? Bool ?? false, pos: (m["pos"] as? NSNumber)?.doubleValue ?? 0,
                                  duration: (m["duration"] as? NSNumber)?.doubleValue ?? 0)
            }
        }
        if let v = await request("GET", "/v1/parties"), let rows = v["parties"] as? [[String: Any]] {
            let was = parties
            parties = rows.compactMap { Self.party($0, me: me) }
            // (the watch-party widget shows the next one)
            if was != parties { Library.shared.refreshWidgets() }
            // (and the next one you're in counts down on the Lock Screen)
            PartyCountdown.sync(parties)
        }
    }

    func refreshTheatre() async {
        guard Account.shared.isPerson || Pretend.on, let v = await request("GET", "/v1/theatre", anyone: true), let rows = v["people"] as? [[String: Any]] else {
            theatre = []
            return
        }
        theatre = rows.compactMap { r in
            guard let id = r["id"] as? String else { return nil }
            return TheatreGoer(id: id, name: r["name"] as? String ?? "someone", avatar: r["avatar"] as? String, film: (r["film"] as? String).flatMap { $0.isEmpty ? nil : $0 })
        }
    }

    private static func party(_ p: [String: Any], me: String?) -> WatchParty? {
        guard let id = p["id"] as? String, let t = p["title"] as? [String: Any], let tid = t["id"] as? String, let name = t["name"] as? String,
              let at = (p["at"] as? NSNumber)?.doubleValue else { return nil }
        let rsvp = (p["rsvp"] as? [String: [String: Any]]) ?? [:]
        let s = { (k: String) in (t[k] as? String).flatMap { $0.isEmpty ? nil : $0 } }
        return WatchParty(id: id, host: p["host"] as? String ?? "", hostName: p["hostName"] as? String ?? "someone",
                          title: MetaPreview(id: tid, type: Kind(rawValue: t["type"] as? String ?? "movie") ?? .movie, name: name,
                                             poster: s("poster"), background: s("background"), logo: s("logo"), releaseInfo: s("year")),
                          at: Date(timeIntervalSince1970: at / 1000), note: p["note"] as? String ?? "",
                          going: rsvp.values.filter { $0["yes"] as? Bool == true }.compactMap { $0["name"] as? String }.sorted(),
                          mine: me.flatMap { rsvp[$0]?["yes"] as? Bool })
    }

    /// Throw a watch party for the whole crew. Returns what went wrong, or nil.
    func host(_ m: MetaPreview, at: Date, note: String) async -> String? {
        var t: [String: Any] = ["id": m.id, "type": m.type.rawValue, "name": m.name, "year": m.year]
        if let p = m.posterURL?.absoluteString { t["poster"] = p }
        if let b = m.backdropURL?.absoluteString { t["background"] = b }
        guard await request("POST", "/v1/party", ["title": t, "at": at.timeIntervalSince1970 * 1000, "invite": "all", "note": note]) != nil else {
            return "couldn't send the invite"
        }
        await refresh(force: true)
        return nil
    }

    /// "I'm in" / "can't make it"
    /// The host calls a party off: it's gone for everyone.
    func callOff(_ party: WatchParty) async -> Bool {
        guard await request("DELETE", "/v1/party/\(party.id)") != nil else { return false }
        parties.removeAll { $0.id == party.id }
        return true
    }

    /// (from the buttons on a watch party's notification)
    func rsvp(id: String, _ yes: Bool) async {
        _ = await request("POST", "/v1/party/\(id)/rsvp", ["yes": yes])
        await refresh(force: true)
        PartyCountdown.sync(parties)
    }

    func rsvp(_ party: WatchParty, _ yes: Bool) async {
        let me = Account.shared.personId
        if let v = await request("POST", "/v1/party/\(party.id)/rsvp", ["yes": yes]), let p = v["party"] as? [String: Any],
           let new = Self.party(p, me: me), let i = parties.firstIndex(where: { $0.id == party.id }) {
            parties[i] = new
            PartyCountdown.sync(parties)
        }
    }

    /// Tell the crew what's on here (every ~10 s while playing; once more when it stops).
    func announce() async {
        // couchers tell the crew (friends see it too); everyone else tells just their friends
        // (a Focus can keep what you're watching to yourself while it's on)
        guard Account.shared.isPerson, share, !UserDefaults.standard.bool(forKey: "focus.private") else { return }
        let crew = Account.shared.crew
        let path = crew ? "/v1/presence" : "/v1/me/presence"
        let pb = Playback.shared
        var body: [String: Any] = [:]
        if pb.isOpen, let m = pb.meta {
            guard Date().timeIntervalSince(sent) > 10 else { return }
            var w: [String: Any] = ["title": m.name, "metaId": m.id, "type": m.type.rawValue,
                                    "link": "\(crewURL)/t/\(m.type.rawValue)/\(m.id)"]
            if let e = pb.episode { w["episode"] = "S\(e.season ?? 0) E\(e.episode ?? 0) · \(e.label)" }
            if let x = m.poster { w["poster"] = x }
            if let x = m.backdropURL?.absoluteString { w["background"] = x }
            if let y = Int(m.preview.year) { w["year"] = y }
            body = ["watching": gatekeeper ? NSNull() : w, "paused": pb.paused, "pos": pb.lastPos, "duration": pb.lastDur]
        } else {
            // only say "stopped" if we'd said "watching"
            guard sent != .distantPast else { return }
            sent = .distantPast
            _ = await request("PUT", path, ["watching": NSNull()], anyone: !crew)
            return
        }
        sent = .now
        _ = await request("PUT", path, body, anyone: !crew)
    }
}

/// What's coming for the shows you follow (My List and what you're in the
/// middle of): episodes out in the last few days and the next two months.
struct Upcoming: Identifiable, Hashable {
    var id: String { episode.id }
    var show: MetaPreview
    var episode: Episode
    var date: Date
}

@MainActor @Observable
final class ComingUp {
    static let shared = ComingUp()
    private(set) var items: [Upcoming] = []
    private(set) var loading = false
    private var loaded = Date.distantPast
    private init() {}

    func refresh(force: Bool = false) async {
        if loading || (!force && Date().timeIntervalSince(loaded) < 1800) { return }
        loading = true
        defer { loading = false }
        let lib = Library.shared
        var shows: [MetaPreview] = []
        var seen: Set<String> = []
        for m in lib.continueWatching.map(\.meta) + lib.myList where m.type == .series && m.id.hasPrefix("tt") && seen.insert(m.id).inserted {
            shows.append(m)
        }
        let from = Date().addingTimeInterval(-3 * 86400), to = Date().addingTimeInterval(60 * 86400)
        var out: [Upcoming] = []
        // a few at a time: kind to the catalogue server
        // six at a time: quick, and still kind to the catalogue server
        let ids = shows.prefix(60).map(\.id)
        for start in stride(from: 0, to: ids.count, by: 6) {
            let got = await withTaskGroup(of: MetaDetail?.self) { g -> [MetaDetail] in
                for id in ids[start..<min(start + 6, ids.count)] { g.addTask { try? await Cinemeta.shared.meta(.series, id) } }
                var l: [MetaDetail] = []
                for await d in g { if let d { l.append(d) } }
                return l
            }
            for d in got {
                for e in d.videos ?? [] where (e.season ?? 0) > 0 {
                    if let at = e.releaseDate, at >= from, at <= to, !lib.isWatched(e.id) { out.append(Upcoming(show: d.preview, episode: e, date: at)) }
                }
            }
        }
        items = out.sorted { $0.date < $1.date }
        loaded = .now
    }
}

/// Someone in the crew, and their page.
struct CrewPerson: Identifiable, Hashable, Codable {
    var id: String
    var name: String
    var avatar: String?
}

struct MemberPage {
    var name: String
    var avatar: String?
    var watching: [MetaPreview] = []
    var recent: [(MetaPreview, Int?)] = []
    var plan: [MetaPreview] = []
    var favs: [MetaPreview] = []
    /// what they said lately: (title, score out of ten, words)
    var said: [(MetaPreview, Int?, String?)] = []
    var stats: [(String, Int)] = []
    /// What tops the page: their top-rated title's art.
    var bannerURL: URL? { taste.top?.backdropURL }
    var taste = Taste()
    /// how far they are in a series they're on: title id → (episodes watched, episodes in all)
    var reach: [String: (Int, Int)] = [:]
    /// the episode they're on ("S2 · E5"), when their couch says
    var spot: [String: String] = [:]
    /// how much of a film they've watched, 0…100
    var pct: [String: Int] = [:]
    /// what they've earned: (key, words, symbol)
    var badges: [Badge] = []
    /// their game: best endless run, daily streak, today's score
    var bestRun = 0
    var streak = 0
    var today: Int?
    /// My List, when they show it
    var list: [MetaPreview] = []
    var crowned: Bool { badges.contains { $0.key == "crown" } }
}

/// Something earned, worn on a page.
struct Badge: Identifiable, Hashable {
    let key: String
    let label: String
    let symbol: String
    var id: String { key }
    var tint: Color {
        switch key {
        case "crown", "most": GameTint.gold
        case "streak": GameTint.flame
        case "fan": Color(red: 0.93, green: 0.45, blue: 0.55)
        default: GameTint.violet
        }
    }
}

/// A get-together that happened: what was watched, and who was there.
struct PastParty: Identifiable, Hashable, Codable {
    let id: String
    let at: Date
    let title: MetaPreview
    let people: [CrewPerson]
}

/// Someone you've watched with: what you watched together, what they've seen and loved.
struct Buddy: Identifiable {
    let id: String
    let name: String
    let avatar: String?
    let together: [MetaPreview]
    let seen: Set<String>
    let loved: [MetaPreview]
}

/// What someone has watched and how they scored it (out of ten), for the taste match.
struct Taste {
    var ids: Set<String> = []
    var ratings: [String: Double] = [:]
    var loved: [MetaPreview] = []

    /// The title they scored highest (of the ones they loved).
    var top: MetaPreview? { loved.max { (ratings[$0.id] ?? 0) < (ratings[$1.id] ?? 0) } ?? loved.first }

    struct Match {
        let pct: Int
        let both: Int
        let bothLoved: [MetaPreview]
        let forYou: [MetaPreview]
        var word: String {
            switch pct {
            case 85...: "taste twins"
            case 70...: "same couch energy"
            case 50...: "pretty in sync"
            case 30...: "some overlap"
            default: "opposites attract"
            }
        }
    }

    /// How alike two people's taste is: watching the same things counts,
    /// agreeing on scores counts more (the same sum the desktop app does).
    func match(_ them: Taste) -> Match? {
        guard !ids.isEmpty, !them.ids.isEmpty else { return nil }
        let both = ids.intersection(them.ids).count
        let union = ids.count + them.ids.count - both
        let overlap = min(1, (Double(both) / Double(max(1, union))).squareRoot() * 1.7)
        var diff = 0.0, rated = 0
        for (id, r) in ratings { if let o = them.ratings[id] { diff += abs(r - o); rated += 1 } }
        let agree = rated > 0 ? 1 - diff / Double(rated) / 9 : 0
        let score = rated >= 3 ? 0.55 * agree + 0.45 * overlap : overlap
        let mineLoved = Set(ratings.filter { $0.value >= 8 }.keys)
        return Match(pct: min(99, max(1, Int((score * 100).rounded()))), both: both,
                     bothLoved: Array(them.loved.filter { mineLoved.contains($0.id) }.prefix(20)),
                     forYou: Array(them.loved.filter { !ids.contains($0.id) }.prefix(20)))
    }
}

extension Crew {
    /// Everyone who's been on the couch (couchers only).
    /// (nil: couldn't ask; an empty list is a real answer: nobody you've added)
    func people() async -> [CrewPerson]? {
        guard let v = await requestPublic("GET", "/v1/people"), let rows = v["people"] as? [[String: Any]] else { return nil }
        let me = Account.shared.personId
        // (the ones with Pro; an older server didn't say which, and everyone it listed had it)
        couchers = Set((v["pro"] as? [String]) ?? rows.compactMap { $0["id"] as? String })
        champion = v["champion"] as? String
        let all: [CrewPerson] = rows.compactMap { p in
            guard let id = p["id"] as? String, id != me else { return nil }
            return CrewPerson(id: id, name: p["name"] as? String ?? "someone", avatar: p["avatar"] as? String)
        }
        // (kept for next time, so the row doesn't arrive late)
        UserDefaults.standard.set(all.prefix(60).map { ["id": $0.id, "name": $0.name, "avatar": $0.avatar ?? ""] }, forKey: "crew.people")
        UserDefaults.standard.set(Array(couchers), forKey: "crew.couchers")
        return all
    }
    /// who was on the couch last time you looked
    func peopleBefore() -> [CrewPerson] {
        guard Account.shared.crew, let rows = UserDefaults.standard.array(forKey: "crew.people") as? [[String: String]] else { return [] }
        if couchers.isEmpty, let c = UserDefaults.standard.stringArray(forKey: "crew.couchers") { couchers = Set(c) }
        return rows.compactMap { r in
            guard let id = r["id"], let name = r["name"] else { return nil }
            return CrewPerson(id: id, name: name, avatar: r["avatar"].flatMap { $0.isEmpty ? nil : $0 })
        }
    }

    /// My own taste, as my page has it (the desktop app keeps it current).
    func myTaste() async -> Taste? {
        guard let id = Account.shared.personId else { return nil }
        return await page(CrewPerson(id: id, name: Account.shared.displayName ?? "", avatar: Account.shared.avatar))?.taste
    }

    func page(_ person: CrewPerson) async -> MemberPage? {
        guard let v = await requestPublic("GET", "/v1/profile/\(person.id)") else { return nil }
        func title(_ t: [String: Any]) -> MetaPreview? {
            guard let id = t["id"] as? String, id.hasPrefix("tt"), let name = t["name"] as? String else { return nil }
            // (anything that isn't a full address falls back to the catalogue's art)
            let s = { (k: String) in (t[k] as? String).flatMap { $0.hasPrefix("http") ? $0 : nil } }
            return MetaPreview(id: id.components(separatedBy: ":")[0], type: Kind(rawValue: t["type"] as? String ?? "movie") ?? .movie, name: name, poster: s("poster"), background: s("background"))
        }
        var m = MemberPage(name: v["name"] as? String ?? person.name, avatar: v["avatar"] as? String ?? person.avatar)
        let prof = v["profile"] as? [String: Any] ?? [:]
        let list = { (k: String) in ((prof[k] as? [[String: Any]]) ?? []) }
        m.watching = list("watching").compactMap(title)
        for t in list("watching") {
            guard let id = (t["id"] as? String)?.components(separatedBy: ":").first else { continue }
            if let e = t["eps"] as? [NSNumber], e.count == 2, e[1].intValue > 0 {
                m.reach[id] = (min(e[0].intValue, e[1].intValue), e[1].intValue)
            }
            if let s = t["spot"] as? String, !s.isEmpty { m.spot[id] = s }
            if let p = (t["pct"] as? NSNumber)?.intValue, p > 0 { m.pct[id] = p }
        }
        m.recent = list("recent").compactMap { t in title(t).map { ($0, (t["rating"] as? NSNumber)?.intValue) } }
        m.plan = list("plan").compactMap(title)
        m.favs = ((v["favs"] as? [[String: Any]]) ?? []).compactMap(title)
        m.said = ((v["activity"] as? [[String: Any]]) ?? []).compactMap { a in
            guard let t = (a["title"] as? [String: Any]).flatMap(title) else { return nil }
            let text = (a["text"] as? String).flatMap { $0.isEmpty ? nil : $0 }
            let rating = (a["rating"] as? NSNumber)?.intValue
            return text == nil && rating == nil ? nil : (t, rating, text)
        }
        if let t = prof["taste"] as? [String: Any] {
            let short = { (id: String) in id.components(separatedBy: ":")[0] }
            m.taste.ids = Set(((t["ids"] as? [String]) ?? []).map(short))
            for (k, x) in (t["ratings"] as? [String: Any]) ?? [:] { if let n = x as? NSNumber { m.taste.ratings[short(k)] = n.doubleValue } }
            m.taste.loved = ((t["loved"] as? [[String: Any]]) ?? []).compactMap(title)
        }
        m.stats = ((prof["stats"] as? [String: Any]) ?? [:]).compactMap { k, x in (x as? NSNumber).map { (k, $0.intValue) } }.sorted { $0.1 > $1.1 }
        m.badges = ((v["badges"] as? [[String: Any]]) ?? []).compactMap { b in
            guard let k = b["key"] as? String, let l = b["label"] as? String, let s = b["symbol"] as? String else { return nil }
            return Badge(key: k, label: l, symbol: s)
        }
        if let g = v["game"] as? [String: Any] {
            m.bestRun = (g["bestRun"] as? NSNumber)?.intValue ?? 0
            m.streak = (g["streak"] as? NSNumber)?.intValue ?? 0
            m.today = (g["today"] as? NSNumber)?.intValue
        }
        m.list = list("list").compactMap(title)
        return m
    }

    private func preview(_ t: [String: Any]) -> MetaPreview? {
        guard let id = (t["id"] as? String)?.components(separatedBy: ":").first, id.hasPrefix("tt"), let name = t["name"] as? String else { return nil }
        let s = { (k: String) in (t[k] as? String).flatMap { $0.hasPrefix("http") ? $0 : nil } }
        return MetaPreview(id: id, type: Kind(rawValue: t["type"] as? String ?? "movie") ?? .movie, name: name, poster: s("poster"), background: s("background"))
    }

    /// The get-togethers you were at (planned parties that happened, and watching together live), newest first.
    func past() async -> [PastParty] {
        guard let v = await request("GET", "/v1/parties/past"), let rows = v["past"] as? [[String: Any]] else { return [] }
        return rows.compactMap { r in
            guard let id = r["id"] as? String, let t = (r["title"] as? [String: Any]).flatMap(preview) else { return nil }
            let people = ((r["people"] as? [[String: Any]]) ?? []).compactMap { p in
                (p["id"] as? String).map { CrewPerson(id: $0, name: p["name"] as? String ?? "someone", avatar: p["avatar"] as? String) }
            }
            return PastParty(id: id, at: Date(timeIntervalSince1970: ((r["at"] as? NSNumber)?.doubleValue ?? 0) / 1000), title: t, people: people)
        }
    }

    /// The people you've watched with, most often first.
    func buddies() async -> [Buddy] {
        guard let v = await request("GET", "/v1/together"), let rows = v["with"] as? [[String: Any]] else { return [] }
        return rows.compactMap { r in
            guard let id = r["id"] as? String else { return nil }
            return Buddy(id: id, name: r["name"] as? String ?? "someone", avatar: r["avatar"] as? String,
                         together: ((r["titles"] as? [[String: Any]]) ?? []).compactMap(preview),
                         seen: Set(((r["seen"] as? [String]) ?? []).map { $0.components(separatedBy: ":")[0] }),
                         loved: ((r["loved"] as? [[String: Any]]) ?? []).compactMap(preview))
        }
    }

    /// My List on your page: sent as it is now, with whether others may see it. Says what the server holds.
    @discardableResult
    func publishList(open: Bool? = nil, fan: String? = nil) async -> Bool? {
        var body: [String: Any] = ["list": Library.shared.myList.prefix(60).map { ["id": $0.id, "type": $0.type.rawValue, "name": $0.name] }]
        if let open { body["open"] = open }
        if let fan { body["fan"] = fan }
        return (await request("PUT", "/v1/profile/list", body))?["open"] as? Bool
    }
}

/// What two people would both like: more like what they watched together and
/// what each loves, less anything either has already seen.
@MainActor
enum TogetherTaste {
    private static var made: [String: [MetaPreview]] = [:]

    static func picks(with b: Buddy) async -> [MetaPreview] {
        if let m = made[b.id] { return m }
        let lib = Library.shared
        let mine = lib.myList + lib.continueWatching.map(\.meta)
        var seen = b.seen.union(mine.map(\.id)).union(b.together.map(\.id))
        // the seeds, turn about: together first (it's the taste you share), then theirs, then yours
        var seeds: [MetaPreview] = []
        let lanes = [Array(b.together.prefix(3)), Array(b.loved.prefix(2)), Array(mine.prefix(2))]
        for i in 0..<3 { for l in lanes where l.indices.contains(i) && !seeds.contains(l[i]) { seeds.append(l[i]) } }
        var rows: [[MetaPreview]] = []
        for s in seeds.prefix(6) {
            guard let d = try? await Cinemeta.shared.meta(s.type, s.id) else { continue }
            rows.append(await Cinemeta.shared.similar(d).filter { !$0.unreleased })
        }
        var out: [MetaPreview] = []
        var i = 0
        while out.count < 16, rows.contains(where: { $0.indices.contains(i) }) {
            for r in rows where r.indices.contains(i) && seen.insert(r[i].id).inserted { out.append(r[i]) }
            i += 1
        }
        made[b.id] = out
        return out
    }
}

/// Something someone said about a title: a score, a few words, or both.
struct Said: Identifiable, Hashable, Codable {
    var id: String
    var who: String
    var name: String
    var avatar: String?
    var title: MetaPreview
    var rating: Int?
    var text: String?
    var at: Date
    /// a game they played: what they scored, and at which ("daily" or "endless")
    var score: Int?
    var mode: String?
    var isGame: Bool { score != nil }

    static func from(_ a: [String: Any]) -> Said? {
        if a["kind"] as? String == "game", let who = a["who"] as? String, let score = (a["score"] as? NSNumber)?.intValue {
            return Said(id: a["id"] as? String ?? "game|\(who)", who: who, name: a["name"] as? String ?? "someone", avatar: a["avatar"] as? String,
                        title: MetaPreview(id: "game", type: .movie, name: (a["mode"] as? String) == "endless" ? "Endless" : "Today's five"),
                        at: Date(timeIntervalSince1970: ((a["at"] as? NSNumber)?.doubleValue ?? 0) / 1000), score: score, mode: a["mode"] as? String)
        }
        guard let t = a["title"] as? [String: Any], let tid = (t["id"] as? String)?.components(separatedBy: ":").first, tid.hasPrefix("tt"),
              let name = t["name"] as? String, let who = a["who"] as? String else { return nil }
        let text = (a["text"] as? String).flatMap { $0.isEmpty ? nil : $0 }
        let rating = (a["rating"] as? NSNumber)?.intValue
        guard text != nil || (rating ?? 0) > 0 else { return nil }
        let pic = { (k: String) in (t[k] as? String).flatMap { $0.hasPrefix("http") ? $0 : nil } }
        return Said(id: "\(who)|\(tid)", who: who, name: a["name"] as? String ?? "someone", avatar: a["avatar"] as? String,
                    title: MetaPreview(id: tid, type: Kind(rawValue: t["type"] as? String ?? "movie") ?? .movie, name: name, poster: pic("poster"), background: pic("background")),
                    rating: rating, text: text, at: Date(timeIntervalSince1970: ((a["at"] as? NSNumber)?.doubleValue ?? 0) / 1000))
    }
}

extension Crew {
    /// What people said lately, newest first: your friends', and (couchers
    /// only) the crew's. Never your own.
    func said() async -> [Said] {
        async let friends = Friends.shared.activity()
        var all = await friends
        if Account.shared.crew, let v = await request("GET", "/v1/activity"), let rows = v["feed"] as? [[String: Any]] {
            all += rows.compactMap(Said.from)
        }
        let me = [Account.shared.personId].compactMap { $0 }
        var seen = Set<String>()
        return all.filter { !me.contains($0.who) && seen.insert($0.id).inserted }.sorted { $0.at > $1.at }
    }
}

/// What a page showed last time (kept on the phone), so it opens with it rather than filling in a beat later.
enum Remembered {
    private static func file(_ key: String) -> URL {
        FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0].appendingPathComponent("seen-\(key).json")
    }
    static func get<T: Decodable>(_ key: String, as: T.Type = T.self) -> T? {
        (try? Data(contentsOf: file(key))).flatMap { try? JSONDecoder().decode(T.self, from: $0) }
    }
    static func set<T: Encodable>(_ key: String, _ v: T) {
        if let d = try? JSONEncoder().encode(v) { try? d.write(to: file(key), options: .atomic) }
    }
}
