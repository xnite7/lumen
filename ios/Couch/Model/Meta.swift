// What couch shows: titles, episodes and streams, in the Stremio addon
// protocol's shape (Cinemeta for the catalogue, your sources for streams).

import Foundation

enum Kind: String, Codable, Hashable {
    case movie, series
    var label: String { self == .movie ? "Movies" : "Series" }
}

/// A title in a row or search result.
struct MetaPreview: Codable, Hashable, Identifiable {
    let id: String
    let type: Kind
    let name: String
    var poster: String?
    var background: String?
    var logo: String?
    var description: String?
    var releaseInfo: String?
    var imdbRating: String?
    var genres: [String]?
    /// when it came (or comes) out, as the catalogue gives it
    var released: String?

    /// not out yet (so it can't be watched: it stays out of every row but the calendar)
    var unreleased: Bool {
        if let r = released, let d = ISO8601DateFormatter.couch.date(from: r) { return d > .now }
        if let y = Int(year), y > Calendar.current.component(.year, from: .now) { return true }
        return false
    }

    /// Metahub serves art for every IMDb id, even when the catalogue left it out.
    var posterURL: URL? { URL(string: poster ?? "https://images.metahub.space/poster/medium/\(id)/img") }
    var backdropURL: URL? { URL(string: background ?? "https://images.metahub.space/background/medium/\(id)/img") }
    var logoURL: URL? { URL(string: logo ?? "https://images.metahub.space/logo/medium/\(id)/img") }
    var year: String { String((releaseInfo ?? "").prefix(4)) }
}

struct Trailer: Codable, Hashable {
    let title: String?
    let ytId: String?
}

/// An episode (or, for a movie, nothing: movies have no videos).
struct Episode: Codable, Hashable, Identifiable {
    let id: String
    var title: String?
    var name: String?
    var season: Int?
    var episode: Int?
    var released: String?
    var thumbnail: String?
    var overview: String?
    var description: String?

    var label: String { title ?? name ?? "Episode \(episode ?? 0)" }
    var about: String? { overview ?? description }
    var code: String { "S\(season ?? 0) · E\(episode ?? 0)" }
    var releaseDate: Date? { released.flatMap { ISO8601DateFormatter.couch.date(from: $0) } }
    var isOut: Bool { (releaseDate ?? .distantPast) <= .now }
}

/// A title's full page.
struct MetaDetail: Codable, Hashable, Identifiable {
    let id: String
    let type: Kind
    let name: String
    var poster: String?
    var background: String?
    var logo: String?
    var description: String?
    var releaseInfo: String?
    var year: String?
    var imdbRating: String?
    var runtime: String?
    var genres: [String]?
    var cast: [String]?
    var director: [String]?
    var writer: [String]?
    var trailerStreams: [Trailer]?
    var videos: [Episode]?
    var awards: String?
    var country: String?

    var preview: MetaPreview {
        MetaPreview(id: id, type: type, name: name, poster: poster, background: background, logo: logo,
                    description: description, releaseInfo: releaseInfo ?? year, imdbRating: imdbRating, genres: genres)
    }
    var backdropURL: URL? { preview.backdropURL }
    var logoURL: URL? { preview.logoURL }

    /// How long it says it is ("148 min", "2h 28min", "1h"), in seconds. 0: it doesn't say.
    var seconds: Double {
        guard let r = runtime?.lowercased() else { return 0 }
        let n = r.split { !$0.isNumber }.compactMap { Double($0) }
        guard let first = n.first else { return 0 }
        guard r.contains("h") else { return first * 60 }
        return first * 3600 + (n.count > 1 ? n[1] * 60 : 0)
    }

    /// Seasons in order, specials (season 0) last.
    var seasons: [Int] {
        let s = Set((videos ?? []).compactMap(\.season))
        return s.filter { $0 > 0 }.sorted() + (s.contains(0) ? [0] : [])
    }
    func episodes(_ season: Int) -> [Episode] {
        (videos ?? []).filter { $0.season == season }.sorted { ($0.episode ?? 0) < ($1.episode ?? 0) }
    }
    /// The episode after this one (next in the season, else the next season's first).
    func after(_ id: String) -> Episode? {
        let all = seasons.filter { $0 > 0 }.flatMap { episodes($0) }
        guard let i = all.firstIndex(where: { $0.id == id }),
              // (over the filler, when this show's set to skip it)
              let next = all[(i + 1)...].first(where: { !FillerList.shared.passed(self.id, $0) }) else { return nil }
        return next.isOut ? next : nil
    }
}

/// A playable stream from a source (Stremio addon).
struct Stream: Codable, Hashable, Identifiable {
    var name: String?
    var title: String?
    var description: String?
    var url: String?
    var infoHash: String?
    var behaviorHints: Hints?

    struct Hints: Codable, Hashable {
        var filename: String?
        var bingeGroup: String?
        var notWebReady: Bool?
        var proxyHeaders: Proxy?
        var videoSize: Int64?
    }
    struct Proxy: Codable, Hashable {
        var request: [String: String]?
    }

    var id: String { url ?? infoHash ?? (name ?? "") + (title ?? "") }
    /// couch on the App Store plays links only (no torrent engine).
    var playable: Bool { url.map { $0.hasPrefix("http") } ?? false }
    var text: String { [title, description].compactMap { $0 }.joined(separator: "\n") }

    /// The episode its file says it is ("S04E02", "4x02"), if the file name says one.
    /// A season pack's file can be the wrong one: this is how that's caught.
    var fileEpisode: (season: Int, episode: Int)? {
        let n = behaviorHints?.filename ?? ""
        guard !n.isEmpty else { return nil }
        let pats = [#"[Ss](\d{1,2})[ ._-]?[Ee](\d{1,3})(?![\d])"#, #"(?<![\d])(\d{1,2})x(\d{2,3})(?![\d])"#]
        for p in pats {
            guard let r = try? NSRegularExpression(pattern: p), let m = r.firstMatch(in: n, range: NSRange(n.startIndex..., in: n)),
                  let a = Range(m.range(at: 1), in: n), let b = Range(m.range(at: 2), in: n),
                  let s = Int(n[a]), let e = Int(n[b]) else { continue }
            return (s, e)
        }
        return nil
    }

    /// Not the episode asked for (by its own file name)? (no number in the name: can't tell, so no)
    func wrongEpisode(for videoId: String) -> Bool {
        let parts = videoId.split(separator: ":")
        guard parts.count == 3, let s = Int(parts[1]), let e = Int(parts[2]), let f = fileEpisode else { return false }
        return f.season != s || f.episode != e
    }
    var label: String { (name ?? "").replacingOccurrences(of: "\n", with: " ") }

    /// 2160p / 1080p / 720p, from the name or the text
    var quality: String? {
        let s = "\(name ?? "") \(text)".lowercased()
        for (k, v) in [("2160", "4K"), ("4k", "4K"), ("1080", "1080p"), ("720", "720p"), ("480", "480p")] where s.contains(k) { return v }
        return nil
    }
    var hdr: String? {
        let s = "\(name ?? "") \(text)".lowercased()
        if s.contains("dolby vision") || s.contains(" dv ") || s.contains(".dv.") || s.contains("dovi") { return "Dolby Vision" }
        if s.contains("hdr") { return "HDR" }
        return nil
    }
    var size: String? {
        if let b = behaviorHints?.videoSize, b > 0 { return ByteCountFormatter.string(fromByteCount: b, countStyle: .file) }
        let r = text.range(of: #"\d+(\.\d+)?\s?(GB|MB)"#, options: .regularExpression)
        return r.map { String(text[$0]) }
    }
    var rank: Int {
        var r = 0
        switch quality { case "4K": r += 40; case "1080p": r += 30; case "720p": r += 20; default: break }
        if hdr != nil { r += 3 }
        return r
    }

    /// The languages a release says its sound is in (from its name: words,
    /// tags and flags). Empty = it doesn't say, which nearly always means the
    /// original.
    var spoken: Set<String> {
        let raw = "\(name ?? "") \(text) \(behaviorHints?.filename ?? "")"
        let s = " " + raw.lowercased().replacingOccurrences(of: "[._\\-\\[\\]()|/,]", with: " ", options: .regularExpression) + " "
        var out: Set<String> = []
        let words: [(String, [String])] = [
            ("eng", [" english ", " eng ", "🇬🇧", "🇺🇸"]),
            ("rus", [" russian ", " rus ", " ru ", "🇷🇺", " lostfilm ", " newstudio ", " hdrezka ", " rezka ", " кубик ", " дубляж ", " рус ",
                     " mvo ", " dvo ", " avo ", " jaskier ", " coldfilm ", " alexfilm ", " baibako ", " kerob ", " red head sound ", " tvshows ", " ideafilm ", " pazl ", " movie dalen ", " rhs "]),
            ("ara", [" arabic ", " ara ", "🇸🇦", "🇦🇪", "🇪🇬"]),
            ("fre", [" french ", " truefrench ", " vff ", " vfq ", " fre ", " fra ", "🇫🇷"]),
            ("spa", [" spanish ", " castellano ", " latino ", " spa ", " esp ", "🇪🇸", "🇲🇽"]),
            ("ger", [" german ", " deutsch ", " ger ", "🇩🇪"]),
            ("ita", [" italian ", " ita ", "🇮🇹"]),
            ("por", [" portuguese ", " dublado ", " por ", "🇵🇹", "🇧🇷"]),
            ("tur", [" turkish ", " tur ", "🇹🇷"]),
            ("hin", [" hindi ", " hin ", "🇮🇳"]),
            ("jpn", [" japanese ", " jpn ", " jap ", "🇯🇵"]),
            ("kor", [" korean ", " kor ", "🇰🇷"]),
            ("chi", [" chinese ", " mandarin ", " chi ", "🇨🇳"]),
            ("pol", [" polish ", " pol ", " lektor ", "🇵🇱"]),
            ("ukr", [" ukrainian ", " ukr ", "🇺🇦"]),
        ]
        for (code, marks) in words where marks.contains(where: { s.contains($0) }) { out.insert(code) }
        // written in Cyrillic: a Russian (or Ukrainian) release, whatever its tags say
        if raw.range(of: "\\p{Script=Cyrillic}", options: .regularExpression) != nil, !out.contains("ukr") { out.insert("rus") }
        if s.contains(" multi ") || s.contains(" dual audio ") || s.contains(" dual ") || s.contains("🌐") { out.insert("multi") }
        return out
    }

    /// How well its sound suits you: 2 it says it has your language (or
    /// several), 1 it doesn't say (the original), 0 it's only in other
    /// languages (a dub you didn't ask for).
    /// 3 it says it has your language, 2 it doesn't say (the original, mostly), 1 "multi" with no
    /// word of yours (usually a dub with the original tucked in), 0 only other languages
    func suits(_ wanted: [String]) -> Int {
        let l = spoken
        if wanted.contains(where: { l.contains($0) }) { return 3 }
        if l.isEmpty { return 2 }
        if l.contains("multi") && !l.contains("rus") { return 1 }
        return 0
    }
}

/// A source's manifest (only the parts couch reads).
struct Manifest: Codable, Hashable {
    let id: String
    let name: String
    var description: String?
    var logo: String?
    var types: [String]?
    var resources: [Resource]?
    var catalogs: [Catalog]?
    var behaviorHints: Hints?

    struct Catalog: Codable, Hashable {
        let type: String
        let id: String
        var name: String?
    }
    struct Hints: Codable, Hashable {
        /// couch's own hint: this source only plays what its catalogs list
        var catalogOnly: Bool?
    }

    enum Resource: Codable, Hashable {
        case name(String)
        case full(name: String, types: [String]?, idPrefixes: [String]?)

        init(from d: Decoder) throws {
            if let s = try? d.singleValueContainer().decode(String.self) { self = .name(s); return }
            struct R: Codable { let name: String; let types: [String]?; let idPrefixes: [String]? }
            let r = try R(from: d)
            self = .full(name: r.name, types: r.types, idPrefixes: r.idPrefixes)
        }
        func encode(to e: Encoder) throws {
            var c = e.singleValueContainer()
            switch self {
            case .name(let s): try c.encode(s)
            case .full(let n, _, _): try c.encode(n)
            }
        }
        var name: String { switch self { case .name(let s): s; case .full(let n, _, _): n } }
    }

    /// Does it give this ("subtitles") for this title?
    func gives(_ what: String, _ kind: String, _ id: String) -> Bool {
        (resources ?? []).contains { r in
            guard r.name == what else { return false }
            guard case .full(_, let of, let starts) = r else { return types?.contains(kind) ?? true }
            return (of ?? types ?? [kind]).contains(kind) && (starts.map { l in l.isEmpty || l.contains { id.hasPrefix($0) } } ?? true)
        }
    }

    var givesStreams: Bool { (resources ?? []).contains { $0.name == "stream" } }
    /// plays only what it lists (a server of your own files), not "anything with an IMDb id"
    var catalogOnly: Bool { behaviorHints?.catalogOnly == true && !(catalogs ?? []).isEmpty }
}

extension ISO8601DateFormatter {
    static let couch: ISO8601DateFormatter = {
        let f = ISO8601DateFormatter()
        f.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        return f
    }()
}
