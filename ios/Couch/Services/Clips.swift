// Scene clips for the billboard and title pages (couch Pro): the couch
// server picks a ClipCafe scene and caches it. Free users see the artwork.

import Foundation

actor Clips {
    static let shared = Clips()
    /// does this title have a clip (the session in the link is fresh each time)
    private var known: [String: Bool] = [:]

    private var lines: [String: [ClipLine]] = [:]

    /// The words said in this title's scene, with when (empty when there are none).
    func subs(for m: MetaPreview) async -> [ClipLine] {
        if let k = lines[m.id] { return k }
        guard known[m.id] == true, let tok = await Account.shared.token(),
              let u = URL(string: "\(crewURL)/v1/clip-subs/\(m.id)") else { return [] }
        var r = URLRequest(url: u)
        r.setValue("Bearer \(tok)", forHTTPHeaderField: "authorization")
        struct A: Decodable { let lines: [ClipLine] }
        guard let (d, res) = try? await Net.session.data(for: r), (res as? HTTPURLResponse)?.statusCode == 200,
              let a = try? JSONDecoder().decode(A.self, from: d) else { return [] }
        // (the words only: no <i> or {\an8} left in them)
        let clean = a.lines.compactMap { l -> ClipLine? in
            let t = l.t.replacingOccurrences(of: "<[^>]*>", with: "", options: .regularExpression)
                .replacingOccurrences(of: "\\{\\\\[^}]*\\}", with: "", options: .regularExpression)
                .trimmingCharacters(in: .whitespaces)
            return t.isEmpty ? nil : ClipLine(s: l.s, e: l.e, t: t)
        }
        lines[m.id] = clean
        return clean
    }

    /// A playable clip for this title, or nil (not Pro, none found, or out of clips today).
    func url(for m: MetaPreview) async -> URL? {
        guard Prefs.previews, await Account.shared.pro, m.id.hasPrefix("tt") else { return nil }
        if known[m.id] == false { return nil }
        guard let tok = await Account.shared.token() else { return nil }
        var q = URLComponents()
        q.queryItems = [.init(name: "title", value: m.name), .init(name: "year", value: m.year)]
        func link() -> URL? {
            var v = q
            v.queryItems?.append(.init(name: "t", value: tok))
            return URL(string: "\(crewURL)/clip/\(m.id)\(v.string ?? "")")
        }
        if known[m.id] == true { return link() }
        var r = URLRequest(url: URL(string: "\(crewURL)/v1/clip/\(m.id)\(q.string ?? "")")!)
        r.setValue("Bearer \(tok)", forHTTPHeaderField: "authorization")
        struct A: Decodable { let clip: Bool?; let out: Bool? }
        // (only a plain "no clip" from the server is remembered: a hiccup or a busy day is asked again next time)
        guard let (d, res) = try? await Net.session.data(for: r), (res as? HTTPURLResponse)?.statusCode == 200,
              let a = try? JSONDecoder().decode(A.self, from: d) else { return nil }
        guard a.clip == true else {
            if a.out != true { known[m.id] = false }
            return nil
        }
        known[m.id] = true
        return link()
    }
}

/// One line of a scene's subtitles: from `s` seconds in to `e`, the words `t`.
struct ClipLine: Decodable, Sendable, Equatable {
    let s: Double
    let e: Double
    let t: String
}
