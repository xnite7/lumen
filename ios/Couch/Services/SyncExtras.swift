// The rest of what follows you between devices, alongside the library:
// your own lists, the moments you clipped, and what you watched when (for
// your month and your year). Each is a small record on the couch server
// under your account; the newer edit wins, and deleting one leaves a note
// so it's deleted everywhere instead of coming back.

import Foundation

@MainActor
final class SyncExtras {
    static let shared = SyncExtras()

    private struct Disk: Codable {
        var stamps: [String: Date] = [:]
        var unsent: Set<String> = []
        var gone: Set<String> = []
        var seeded = false
    }
    private var d = Disk()
    private var file: URL { FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("sync-extras.json") }
    private let old = Date(timeIntervalSince1970: 1_577_836_800)

    private init() {
        if let raw = try? Data(contentsOf: file), let v = try? JSONDecoder().decode(Disk.self, from: raw) { d = v }
    }
    private func keep() {
        if let raw = try? JSONEncoder().encode(d) { try? raw.write(to: file, options: .atomic) }
    }

    static func handles(_ id: String) -> Bool { id.hasPrefix("list:") || id.hasPrefix("clip:") || id.hasPrefix("hist:") }

    /// Something changed here, now (gone: it was deleted).
    func touch(_ id: String, gone: Bool = false) {
        d.stamps[id] = .now
        d.unsent.insert(id)
        if gone { d.gone.insert(id) } else { d.gone.remove(id) }
        keep()
        LibrarySync.shared.changed()
    }
    /// what was watched: marked to send, without waking the sync each time the player reports
    func note(_ id: String) {
        d.stamps[id] = .now
        d.unsent.insert(id)
    }

    /// signed in as someone else: everything here is new to them
    func resend() {
        d.seeded = false
        d.unsent = []
        keep()
    }

    private func seed() {
        guard !d.seeded else { return }
        d.seeded = true
        // (what was here before syncing existed goes up dated long ago, so a newer copy elsewhere wins)
        for l in Library.shared.lists { d.unsent.insert("list:\(l.id)") }
        for c in Clipbook.shared.clips { d.unsent.insert("clip:\(c.id)") }
        for w in History.shared.here.values { d.unsent.insert("hist:\(w.id)") }
        keep()
    }

    private static func json<T: Encodable>(_ v: T) -> Any? {
        (try? JSONEncoder().encode(v)).flatMap { try? JSONSerialization.jsonObject(with: $0) }
    }
    private static func model<T: Decodable>(_ v: Any?, as: T.Type) -> T? {
        guard let v, let raw = try? JSONSerialization.data(withJSONObject: v) else { return nil }
        return try? JSONDecoder().decode(T.self, from: raw)
    }
    /// a title, cut down to what a list needs (so a long list stays a small record)
    private static func slim(_ m: MetaPreview) -> MetaPreview {
        MetaPreview(id: m.id, type: m.type, name: m.name, poster: m.poster, background: nil, logo: nil, description: nil, releaseInfo: m.releaseInfo, imdbRating: nil, genres: nil)
    }

    func outgoing(limit: Int) -> [(id: String, m: Int, d: [String: Any])] {
        seed()
        var out: [(id: String, m: Int, d: [String: Any])] = []
        for id in d.unsent.sorted() where out.count < limit {
            let key = String(id.dropFirst(5))
            var rec: [String: Any]?
            var at = d.stamps[id] ?? old
            if d.gone.contains(id) {
                rec = ["kind": String(id.prefix(4)), "gone": true]
            } else if id.hasPrefix("list:"), let l = Library.shared.lists.first(where: { $0.id == key }) {
                var small = l
                small.items = l.items.prefix(180).map(Self.slim)
                if let j = Self.json(small) { rec = ["kind": "list", "list": j] }
            } else if id.hasPrefix("clip:"), let c = Clipbook.shared.clips.first(where: { $0.id == key }) {
                var small = c
                small.meta = Self.slim(c.meta)
                if let j = Self.json(small) { rec = ["kind": "clip", "clip": j] }
                if d.stamps[id] == nil { at = c.made }
            } else if id.hasPrefix("hist:"), let w = History.shared.here[key] {
                if let j = Self.json(w) { rec = ["kind": "hist", "w": j] }
                at = w.at
            }
            guard let rec else {
                d.unsent.remove(id)
                continue
            }
            d.stamps[id] = at
            out.append((id, Int(at.timeIntervalSince1970 * 1000), rec))
        }
        return out
    }

    func sent(_ items: [(id: String, m: Int, d: [String: Any])]) {
        for it in items where Int((d.stamps[it.id] ?? old).timeIntervalSince1970 * 1000) == it.m { d.unsent.remove(it.id) }
        keep()
    }

    /// Records changed on your other devices.
    func take(_ items: [(id: String, m: Int, d: [String: Any])]) {
        guard !items.isEmpty else { return }
        seed()
        for it in items {
            let at = Date(timeIntervalSince1970: Double(it.m) / 1000)
            if let mine = d.stamps[it.id], mine >= at { continue }
            let key = String(it.id.dropFirst(5))
            let gone = it.d["gone"] as? Bool ?? false
            if it.id.hasPrefix("list:") {
                if gone { Library.shared.syncDrop(list: key) } else if let l = Self.model(it.d["list"], as: CouchList.self), l.id == key { Library.shared.syncPut(list: l) } else { continue }
            } else if it.id.hasPrefix("clip:") {
                if gone { Clipbook.shared.syncDrop(key) } else if let c = Self.model(it.d["clip"], as: SavedClip.self), c.id == key { Clipbook.shared.syncPut(c) } else { continue }
            } else if it.id.hasPrefix("hist:") {
                if let w = Self.model(it.d["w"], as: WatchedTitle.self), w.id == key { History.shared.syncPut(w) } else { continue }
            } else {
                continue
            }
            d.stamps[it.id] = at
            d.unsent.remove(it.id)
            if gone { d.gone.insert(it.id) } else { d.gone.remove(it.id) }
        }
        keep()
    }
}
