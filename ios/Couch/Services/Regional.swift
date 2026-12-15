// Arabic rows on Home: everyone gets one, and the more Arabic titles you
// watch, the more you get, leaning to the kinds you watch (Egyptian,
// Kuwaiti, Lebanese…). They come from your sources' Arabic catalogs.

import Foundation

@MainActor
enum Regional {
    /// A catalog's flavour, from its name ("Tarboosh | Egyptian movies" → "egyptian").
    /// nil when it isn't an Arabic catalog.
    nonisolated static func flavour(_ catalogName: String) -> String? {
        let n = catalogName.lowercased()
        let kinds: [(String, [String])] = [
            ("egyptian", ["egypt"]), ("kuwaiti", ["kuwait"]), ("lebanese", ["leban"]), ("saudi", ["saudi"]),
            ("emirati", ["emirat", "uae"]), ("syrian", ["syria"]), ("iraqi", ["iraq"]), ("jordanian", ["jordan"]),
            ("moroccan", ["morocc", "maghreb"]), ("gulf", ["gulf", "khaleej"]), ("ramadan", ["ramadan"]),
            ("plays", ["arabic play", "plays"]),
        ]
        for (k, words) in kinds where words.contains(where: n.contains) { return k }
        if n.contains("arab") || n.contains("عرب") || n.contains("مصر") || n.contains("خليج") { return "arabic" }
        return nil
    }

    nonisolated static func hasArabicLetters(_ s: String) -> Bool { s.unicodeScalars.contains { (0x0600...0x06FF).contains($0.value) } }

    // MARK: what each title is (remembered from the rows it came in)

    private static let key = "regional.ids.v1"
    private static var known: [String: String] = (UserDefaults.standard.dictionary(forKey: key) as? [String: String]) ?? [:]

    static func note(_ items: [MetaPreview], as flavour: String) {
        var changed = false
        for m in items where known[m.id] == nil || (known[m.id] == "arabic" && flavour != "arabic") {
            known[m.id] = flavour
            changed = true
        }
        guard changed else { return }
        if known.count > 4000 { known = Dictionary(uniqueKeysWithValues: known.shuffled().prefix(3000).map { ($0.key, $0.value) }) }
        UserDefaults.standard.set(known, forKey: key)
    }

    /// How much Arabic you watch: titles per flavour, plus "all" for the total.
    static func taste() -> [String: Int] {
        var out: [String: Int] = [:]
        var seen = Set<String>()
        let watched = History.shared.recent(60).map { ($0.id, $0.name) } + Library.shared.continueWatching.map { ($0.meta.id, $0.meta.name) }
        for (id, name) in watched where seen.insert(id).inserted {
            guard let f = known[id] ?? (hasArabicLetters(name) ? "arabic" : nil) else { continue }
            out[f, default: 0] += 1
            out["all", default: 0] += 1
        }
        return out
    }

    // MARK: the rows

    struct Catalog { let title: String; let flavour: String; let items: [MetaPreview] }

    /// Which Arabic rows to show, best first. Nobody watching Arabic: one mixed row.
    /// A title or two: three rows. More: up to five, the flavours you watch first,
    /// and one you haven't tried, so it doesn't all look the same.
    static func rows(_ cats: [Catalog]) -> [(title: String, items: [MetaPreview])] {
        guard !cats.isEmpty else { return [] }
        let t = taste()
        let all = t["all"] ?? 0
        var rng = Daily(seed: "regional")
        func clean(_ s: String) -> String {
            let name = s.split(separator: "|").last.map { $0.trimmingCharacters(in: .whitespaces) } ?? s
            return name.prefix(1).uppercased() + name.dropFirst()
        }
        // everyone: one row mixing the general Arabic catalogs (or any, if there are none)
        let general = cats.filter { $0.flavour == "arabic" }
        var mixed: [MetaPreview] = []
        var have = Set<String>()
        for m in (general.isEmpty ? cats : general).flatMap(\.items).shuffled(using: &rng) where have.insert(m.id).inserted { mixed.append(m) }
        let picks = (title: all > 0 ? "More Arabic for you" : "Arabic picks", items: Array(mixed.prefix(20)))
        guard all > 0 else { return picks.items.count >= 5 ? [picks] : [] }

        let room = all >= 3 ? 5 : 3
        // each catalog scored by how much you watch its flavour; a small daily wobble keeps the order moving
        let scored = cats.map { c -> (Catalog, Double) in
            let mine = Double(t[c.flavour] ?? 0)
            return (c, mine * 3 + (c.flavour == "arabic" ? 1 : 0) + Double.random(in: 0..<1.5, using: &rng))
        }.sorted { $0.1 > $1.1 }
        var out: [(title: String, items: [MetaPreview])] = []
        var used = Set<String>()
        // the ones you watch
        for (c, s) in scored where out.count < room - 1 && s >= 1 && c.items.count >= 5 && used.insert(c.title).inserted {
            out.append((clean(c.title), Array(c.items.prefix(20))))
        }
        // one you haven't watched any of yet
        if let c = scored.map(\.0).first(where: { (t[$0.flavour] ?? 0) == 0 && $0.items.count >= 5 && !used.contains($0.title) }) {
            used.insert(c.title)
            out.append((clean(c.title), Array(c.items.prefix(20))))
        }
        if out.count < room, picks.items.count >= 5 { out.append(picks) }
        return out
    }
}

/// A shuffle that stays the same all day (so rows don't jump each time you open Home).
struct Daily: RandomNumberGenerator {
    private var s: UInt64
    init(seed: String) {
        let day = Calendar.current.ordinality(of: .day, in: .era, for: .now) ?? 0
        var h: UInt64 = 1469598103934665603
        for b in "\(seed)|\(day)".utf8 { h = (h ^ UInt64(b)) &* 1099511628211 }
        s = h
    }
    mutating func next() -> UInt64 {
        s &+= 0x9E3779B97F4A7C15
        var z = s
        z = (z ^ (z >> 30)) &* 0xBF58476D1CE4E5B9
        z = (z ^ (z >> 27)) &* 0x94D049BB133111EB
        return z ^ (z >> 31)
    }
}
