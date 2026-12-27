// Subtitles your sources know of for what's on (couch's own, or an addon's), next to the ones inside the film.
// Each one's fetched and read before it's listed: some hold nothing but the addon's own name.
// The computer does the same: `add_subtitles` in src-tauri/src/player/mod.rs, `worth_it` in subads.rs.

import Foundation

enum AddonSubs {
    struct Sub: Hashable {
        let url: URL
        /// one code a language ("eng"), or "und"
        let lang: String
    }

    /// Everything on offer for this film or episode, in your sources' order.
    @MainActor static func list(kind: String, id: String, filename: String?, size: Int64?) async -> [Sub] {
        #if DEBUG
        if ProcessInfo.processInfo.arguments.contains("-tracks") {
            return [("nothing", "eng"), ("english", "eng"), ("arabic", "ara"), ("french", "fre")].map {
                Sub(url: URL(string: "https://raw.githubusercontent.com/xnite7/lumen/next/scripts/subs/\($0.0).srt")!, lang: code($0.1))
            }
        }
        #endif
        guard let enc = escaped(id) else { return [] }
        // (which file it is: an addon can find the ones made for that very copy)
        var extra: [String] = []
        if let f = filename, let e = escaped(f) { extra.append("filename=\(e)") }
        if let size, size > 0 { extra.append("videoSize=\(size)") }
        let more = extra.isEmpty ? "" : "/" + extra.joined(separator: "&")
        let from = Sources.shared.active.filter { $0.manifest.gives("subtitles", kind, id) }.compactMap { URL(string: "\($0.base)/subtitles/\(kind)/\(enc)\(more).json") }
        var out: [Sub] = []
        var seen: Set<URL> = []
        for u in from {
            for s in await ask(u) where seen.insert(s.url).inserted { out.append(s) }
        }
        return out
    }

    private static func ask(_ u: URL) async -> [Sub] {
        var r = URLRequest(url: u, cachePolicy: .reloadIgnoringLocalCacheData)
        r.timeoutInterval = 8
        guard let (d, res) = try? await Net.session.data(for: r), (res as? HTTPURLResponse)?.statusCode == 200,
              let j = try? JSONSerialization.jsonObject(with: d) as? [String: Any], let rows = j["subtitles"] as? [[String: Any]] else { return [] }
        return rows.compactMap { row in
            guard let s = row["url"] as? String, s.hasPrefix("http"), let url = URL(string: s) else { return nil }
            return Sub(url: url, lang: code(row["lang"] as? String ?? ""))
        }
    }

    /// The ones worth having, saved for the player, in the order asked for.
    static func fetch(_ subs: [Sub], into dir: URL) async -> [(lang: String, path: String)] {
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        var got: [Int: String] = [:]
        await withTaskGroup(of: (Int, String?).self) { g in
            var next = 0
            func more() {
                guard next < subs.count else { return }
                let n = next, s = subs[n]
                next += 1
                g.addTask { (n, await one(s, into: dir)) }
            }
            for _ in 0..<6 { more() }
            for await (n, path) in g {
                if let path { got[n] = path }
                more()
            }
        }
        return subs.indices.compactMap { i in got[i].map { (subs[i].lang, $0) } }
    }

    private static func one(_ s: Sub, into dir: URL) async -> String? {
        var r = URLRequest(url: s.url)
        r.timeoutInterval = 12
        guard let (d, res) = try? await Net.session.data(for: r), (res as? HTTPURLResponse)?.statusCode == 200, d.count < 8 << 20,
              worth(d) == true else { return nil }
        let text = String(decoding: d.prefix(4096), as: UTF8.self)
        let kind = text.contains("WEBVTT") ? "vtt" : text.contains("[Script Info]") ? "ass" : "srt"
        let to = dir.appendingPathComponent(UUID().uuidString + "." + kind)
        return (try? d.write(to: to)) == nil ? nil : to.path
    }

    /// Is there a film's worth of anything in it? nil: not a kind this can read.
    static func worth(_ file: Data) -> Bool? {
        // (from, to, the words)
        var cues: [(from: Double, to: Double, words: String)] = []
        var open = false
        for l in lines(text(file)) {
            if l.hasPrefix("Dialogue:") {
                let p = l.dropFirst("Dialogue:".count).split(separator: ",", maxSplits: 9, omittingEmptySubsequences: false)
                guard p.count == 10 else { continue }
                cues.append((secs(p[1]), secs(p[2]), p[9].replacingOccurrences(of: "\\N", with: "\n").replacingOccurrences(of: "\\n", with: "\n")))
            } else if let r = l.range(of: "-->") {
                let to = l[r.upperBound...].split(separator: " ").first ?? ""
                cues.append((secs(l[..<r.lowerBound]), secs(to), ""))
                open = true
            } else if l.allSatisfy(\.isWhitespace) {
                open = false
            } else if open, !cues.isEmpty {
                cues[cues.count - 1].words += l + "\n"
            }
        }
        guard !cues.isEmpty else { return nil }
        var signed = false
        var said: Set<String> = []
        for c in cues {
            let words = plain(c.words).trimmingCharacters(in: .whitespacesAndNewlines)
            let left = SubtitleAds.clean(words).trimmingCharacters(in: .whitespacesAndNewlines)
            if left != words { signed = true }
            // (nobody says one thing for ten minutes)
            if c.to - c.from < 600, !left.isEmpty { said.insert(left) }
            // (enough to know: a whole film's lines aren't all read)
            if said.count > 40 { return true }
        }
        // (an addon's note to you, under its name, isn't a film either)
        return said.count > (signed ? 2 : 0)
    }

    private static func text(_ d: Data) -> String {
        let b = [UInt8](d.prefix(2))
        if b == [0xFF, 0xFE] { return String(data: d, encoding: .utf16) ?? "" }
        if b == [0xFE, 0xFF] { return String(data: d, encoding: .utf16) ?? "" }
        return String(decoding: d, as: UTF8.self)
    }

    /// (by bytes: to Swift a Windows line ending is one character, not two)
    private static func lines(_ s: String) -> [String] {
        s.utf8.split(separator: 10, omittingEmptySubsequences: false).map { l in
            var b = Array(l)
            if b.last == 13 { b.removeLast() }
            return String(decoding: b, as: UTF8.self)
        }
    }

    /// without its styling: {\an8}, <i>
    private static func plain(_ s: String) -> String {
        var deep = 0
        var out = ""
        for c in s {
            if c == "{" || c == "<" { deep += 1; continue }
            if deep > 0 {
                if c == "}" || c == ">" { deep -= 1 }
                continue
            }
            out.append(c)
        }
        return out
    }

    private static func secs<S: StringProtocol>(_ s: S) -> Double {
        var n = 0.0
        for p in s.split(separator: ":") {
            guard let v = Double(p.trimmingCharacters(in: .whitespaces).replacingOccurrences(of: ",", with: ".")) else { return 0 }
            n = n * 60 + v
        }
        return n
    }

    /// "en", "eng", "English": one code
    static func code(_ l: String) -> String {
        let t = l.trimmingCharacters(in: .whitespaces).lowercased()
        if t.isEmpty { return "und" }
        if ["pob", "pb"].contains(t) { return "por" }
        if t.count > 3, let known = Prefs.languages.first(where: { !$0.0.isEmpty && t.hasPrefix($0.1.lowercased()) }) { return Dubs.code(known.0) }
        return Dubs.code(t)
    }

    private static func escaped(_ s: String) -> String? {
        s.addingPercentEncoding(withAllowedCharacters: CharacterSet(charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_.~"))
    }
}
