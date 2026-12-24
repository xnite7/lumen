// Copies that turned out to be a dub nobody asked for. A release's name usually says so (and couch leaves
// those out), but some don't: it only shows once the file is open and its sound is all in Russian, say.
// Those are remembered here, so they aren't picked again.

import Foundation

enum Dubs {
    private static let key = "dubs"

    /// The same file, whichever link it comes by.
    private static func name(_ s: Stream) -> String {
        (s.behaviorHints?.filename ?? s.title ?? s.description ?? s.id).lowercased()
    }

    static func add(_ s: Stream) {
        var all = UserDefaults.standard.stringArray(forKey: key) ?? []
        let n = name(s)
        guard !all.contains(n) else { return }
        all.append(n)
        UserDefaults.standard.set(Array(all.suffix(400)), forKey: key)
    }

    static func has(_ s: Stream) -> Bool {
        (UserDefaults.standard.stringArray(forKey: key) ?? []).contains(name(s))
    }

    /// The list without them (all of it, when there's nothing else).
    static func without(_ l: [Stream]) -> [Stream] {
        let known = Set(UserDefaults.standard.stringArray(forKey: key) ?? [])
        guard !known.isEmpty else { return l }
        let clean = l.filter { !known.contains(name($0)) }
        return clean.isEmpty ? l : clean
    }

    /// A language's one code ("ru", "rus" and "ru-RU" are the same; so are "fre" and "fra").
    static func code(_ tag: String) -> String {
        let t = tag.lowercased().split(whereSeparator: { "-_ ".contains($0) }).first.map(String.init) ?? ""
        let old = ["fre": "fra", "ger": "deu", "chi": "zho", "cze": "ces", "dut": "nld", "gre": "ell", "per": "fas", "rum": "ron", "slo": "slk", "may": "msa", "ice": "isl", "arm": "hye", "geo": "kat", "mac": "mkd"]
        if let o = old[t] { return o }
        guard t.count == 2 else { return t }
        return Locale(identifier: t).language.languageCode?.identifier(.alpha3) ?? t
    }

    /// Is sound in `lang` a dub of something from `country`? Only when that's sure: Russian for anything
    /// that isn't from there, any other language for what's from an English-speaking country alone.
    static func isDub(_ lang: String, of country: String?) -> Bool {
        let home = (country ?? "").lowercased()
        if lang == "rus" || lang == "ukr" {
            return !["russia", "soviet", "ukrain", "belarus", "kazakh"].contains { home.contains($0) }
        }
        let english = ["united states", "united states of america", "usa", "us", "united kingdom", "uk", "canada", "australia", "new zealand", "ireland"]
        let from = home.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
        return lang != "eng" && !from.isEmpty && from.allSatisfy { english.contains($0) }
    }
}
