// Filler: which episodes of a long anime aren't from the manga, and stepping over them. From couch's
// server (`/fillers`), from the open list by SkipTheFiller. (The computer's: desktop/src/views/filler.rs)

import Foundation
import Observation

/// What's known, readable from anywhere (MetaDetail.after steps over them).
final class FillerList: @unchecked Sendable {
    static let shared = FillerList()
    struct Show {
        var filler: Set<String> = []
        var part: Set<String> = []
    }
    private let lock = NSLock()
    private var known: [String: Show] = [:]
    private var skipping = Set(UserDefaults.standard.stringArray(forKey: "fillers.skip") ?? [])

    func show(_ id: String) -> Show? { lock.withLock { known[id] } }
    func keep(_ id: String, _ s: Show) { lock.withLock { known[id] = s } }
    func skips(_ id: String) -> Bool { lock.withLock { skipping.contains(id) && known[id]?.filler.isEmpty == false } }
    func skip(_ id: String, _ on: Bool) {
        lock.withLock {
            if on { skipping.insert(id) } else { skipping.remove(id) }
            UserDefaults.standard.set(Array(skipping), forKey: "fillers.skip")
        }
    }
    /// stepped over?
    func passed(_ id: String, _ e: Episode) -> Bool { skips(id) && show(id)?.filler.contains(Self.key(e)) == true }

    static func key(_ e: Episode) -> String { "\(e.season ?? 0):\(e.episode ?? 0)" }
    /// "1:29,66 3:14,18-23" → 1:29, 1:66, 3:14, 3:18…
    static func read(_ s: String) -> Set<String> {
        var out = Set<String>()
        for p in s.split(separator: " ") {
            let half = p.split(separator: ":")
            guard half.count == 2 else { continue }
            for r in half[1].split(separator: ",") {
                let ends = r.split(separator: "-").compactMap { Int($0) }
                guard let a = ends.first, let b = ends.last, b >= a, b - a < 2000 else { continue }
                for e in a...b { out.insert("\(half[0]):\(e)") }
            }
        }
        return out
    }
}

/// The same for the pages, which redraw when it changes.
@MainActor @Observable
final class Fillers {
    static let shared = Fillers()
    private var changes = 0
    enum Is { case filler, part }

    func ask(_ m: MetaDetail) async {
        guard m.type == .series, m.id.hasPrefix("tt"), FillerList.shared.show(m.id) == nil,
              let u = URL(string: "\(crewURL)/fillers?id=\(m.id)") else { return }
        struct R: Decodable { let filler: String; let part: String }
        guard let r = try? await Net.json(u, as: R.self) else { return }
        FillerList.shared.keep(m.id, .init(filler: FillerList.read(r.filler), part: FillerList.read(r.part)))
        changes += 1
    }
    func kind(_ id: String, _ e: Episode) -> Is? {
        _ = changes
        guard let s = FillerList.shared.show(id) else { return nil }
        let k = FillerList.key(e)
        return s.filler.contains(k) ? .filler : s.part.contains(k) ? .part : nil
    }
    func any(_ id: String) -> Bool {
        _ = changes
        return FillerList.shared.show(id)?.filler.isEmpty == false
    }
    func count(_ id: String, season: Int) -> Int { FillerList.shared.show(id)?.filler.filter { $0.hasPrefix("\(season):") }.count ?? 0 }
    func skipping(_ id: String) -> Bool {
        _ = changes
        return FillerList.shared.skips(id)
    }
    func skip(_ id: String, _ on: Bool) {
        FillerList.shared.skip(id, on)
        changes += 1
    }
}
