// The novel a title comes from (or the whole series, in order), from couch's server. A light novel's
// description comes from AniList, asked by the phone: it doesn't answer the server.

import Foundation

struct BookInfo: Decodable, Equatable, Sendable {
    struct Novel: Decodable, Equatable, Identifiable, Sendable {
        let title: String
        var author: String?
        var year: Int?
        var pages: Int?
        var volumes: Int?
        let cover: String
        var about: String?
        /// out of copyright: all of it, free
        var read: String?
        let link: String
        /// its place in the series
        var n: Int?
        var id: String { link }
    }
    /// "novel" or "light novel"
    let kind: String
    var series: String?
    /// which of them this title is
    var at: Int?
    var books: [Novel]

    var light: Bool { kind == "light novel" }
    /// the tab's name
    var label: String { books.count > 1 ? "Books" : light ? "Light Novel" : "Book" }
    /// "Dune by Frank Herbert"
    var line: String {
        let name = series ?? books.first?.title ?? ""
        guard let a = books.first?.author else { return name }
        return "\(name) by \(a)"
    }
}

@MainActor
final class Books {
    static let shared = Books()
    private var known: [String: BookInfo?] = [:]

    func get(_ id: String) async -> BookInfo? {
        if let k = known[id] { return k }
        struct Answer: Decodable { let book: BookInfo? }
        guard id.hasPrefix("tt"), let u = URL(string: "\(crewURL)/book?id=\(id)"),
              let a = try? await Net.json(u, as: Answer.self) else { return nil }
        var b = a.book
        if b?.books.isEmpty == true { b = nil }
        if let first = b?.books.first, first.about == nil, let says = await Self.about(first.link) {
            b?.books[0].about = says
        }
        known[id] = .some(b)
        return b
    }

    /// what a light novel's about, by its page on AniList
    private static func about(_ link: String) async -> String? {
        let start = "https://anilist.co/manga/"
        guard link.hasPrefix(start), let n = Int(link.dropFirst(start.count)), let u = URL(string: "https://graphql.anilist.co") else { return nil }
        var r = URLRequest(url: u)
        r.httpMethod = "POST"
        r.timeoutInterval = 8
        r.setValue("application/json", forHTTPHeaderField: "content-type")
        r.httpBody = try? JSONSerialization.data(withJSONObject: ["query": "query($i:Int){Media(id:$i){description(asHtml:false)}}", "variables": ["i": n]] as [String: Any])
        guard let (d, _) = try? await Net.session.data(for: r),
              let v = try? JSONSerialization.jsonObject(with: d) as? [String: Any],
              let data = v["data"] as? [String: Any], let m = data["Media"] as? [String: Any],
              let s = m["description"] as? String else { return nil }
        return words(s)
    }

    /// (theirs come with <br>s and "(Source: Yen Press)": only the words)
    private static func words(_ s: String) -> String? {
        var t = s.replacingOccurrences(of: "<br", with: " <br")
        t = t.replacingOccurrences(of: "<[^>]+>", with: "", options: .regularExpression)
        t = t.replacingOccurrences(of: "[*_]", with: "", options: .regularExpression)
        if let r = t.range(of: "[\\(\\[]source|notes?:", options: [.regularExpression, .caseInsensitive]) { t = String(t[..<r.lowerBound]) }
        t = t.split(whereSeparator: \.isWhitespace).joined(separator: " ")
        return t.count >= 40 ? t : nil
    }
}
