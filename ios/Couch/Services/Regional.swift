// What you watch in Arabic, and which kinds (Egyptian, Khaleeji…): it decides
// where the Arabic collections sit on Home and which come first (see Arabic.swift).

import Foundation

@MainActor
enum Regional {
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
