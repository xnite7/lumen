// Your library, kept on this device: My List, where you stopped in each
// title, and what you finished. Feeds Continue Watching and the widgets.

import CoreSpotlight
import Foundation
import Observation
import UIKit
import WidgetKit

struct Progress: Codable, Hashable {
    var meta: MetaPreview
    var videoId: String       // tt… for a movie, tt…:s:e for an episode
    var season: Int?
    var episode: Int?
    var episodeTitle: String?
    var position: Double
    var duration: Double
    var updated: Date
    /// a spot known only as a share of the whole (from Simkl, another device)
    var pct: Double?

    var fraction: Double { duration > 0 ? min(1, position / duration) : min(1, pct ?? 0) }
    var finished: Bool { duration > 0 && (duration - position < 180 || fraction > 0.93) }
    var subtitle: String {
        if let s = season, let e = episode { return "S\(s) · E\(e)" + (episodeTitle.map { "  \($0)" } ?? "") }
        return meta.year
    }
    /// the next episode, not started yet (put there when you finished the one before)
    var isUpNext: Bool { duration <= 0 && pct == 0 }
    var left: String {
        if isUpNext { return "Up next" }
        if duration <= 0, let pct { return "\(Int(pct * 100))% watched" }
        let m = Int(max(0, duration - position) / 60)
        return m >= 60 ? "\(m / 60)h \(m % 60)m left" : "\(max(1, m))m left"
    }
}

/// A list of your own making ("Halloween", "With dad").
struct CouchList: Codable, Hashable, Identifiable {
    var id: String
    var name: String
    var items: [MetaPreview]
    /// anyone with the link can see it, and it shows on your page
    var isPublic: Bool?
    /// other people add to it and take from it too
    var co: Bool?
    /// whose it is, when it's someone else's that you were invited into
    var by: String?

    var shared: Bool { isPublic == true }
    /// kept on the server and edited there (so everyone on it sees the same list)
    var together: Bool { co == true || by != nil }
    var link: URL { URL(string: "\(crewURL)/list/\(id)")! }
}

@MainActor @Observable
final class Library {
    static let shared = Library()

    private(set) var myList: [MetaPreview] = []
    /// last spot per title (meta id)
    private(set) var progress: [String: Progress] = [:]
    /// finished video ids (movies and episodes)
    private(set) var watched: Set<String> = []
    /// your own lists, next to My List
    private(set) var lists: [CouchList] = []
    /// taken off My List here: a sync doesn't bring these back
    private var removed: Set<String> = []
    /// on My List because Simkl has them: leave with it when Simkl drops them
    private var viaSimkl: Set<String> = []
    // for the sync with your other devices (LibrarySync):
    /// when each title last changed here
    private var stamps: [String: Date] = [:]
    /// titles changed here that the server hasn't had yet (nil: never synced, so all of them)
    private var unsent: Set<String>?
    /// names and artwork of titles that are only "watched" (not on a list, no spot)
    private var known: [String: MetaPreview] = [:]

    private struct Disk: Codable {
        var myList: [MetaPreview]
        var progress: [String: Progress]
        var watched: Set<String>
        var removed: Set<String>?
        var viaSimkl: Set<String>?
        var lists: [CouchList]?
        var stamps: [String: Date]?
        var unsent: Set<String>?
        var known: [String: MetaPreview]?
    }
    private var url: URL {
        let d = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        try? FileManager.default.createDirectory(at: d, withIntermediateDirectories: true)
        return d.appendingPathComponent("library.json")
    }

    private init() {
        guard let d = try? Data(contentsOf: url) else { return }
        if let l = try? JSONDecoder().decode(Disk.self, from: d) {
            myList = l.myList
            progress = l.progress
            watched = l.watched
            removed = l.removed ?? []
            viaSimkl = l.viaSimkl ?? []
            lists = l.lists ?? []
            stamps = l.stamps ?? [:]
            unsent = l.unsent
            known = l.known ?? [:]
        } else {
            // unreadable: set it aside instead of writing over it
            let bad = url.deletingLastPathComponent().appendingPathComponent("library.unreadable.json")
            try? FileManager.default.removeItem(at: bad)
            try? FileManager.default.copyItem(at: url, to: bad)
        }
    }

    private func save() {
        let disk = Disk(myList: myList, progress: progress, watched: watched, removed: removed, viaSimkl: viaSimkl, lists: lists, stamps: stamps, unsent: unsent, known: known)
        if let d = try? JSONEncoder().encode(disk) { try? d.write(to: url, options: .atomic) }
        refreshWidgets()
        Crew.shared.profileChanged()
    }

    // MARK: My List

    func inList(_ id: String) -> Bool { myList.contains { $0.id == id } }
    func toggleList(_ m: MetaPreview) {
        let adding = !inList(m.id)
        if adding {
            myList.insert(m, at: 0)
            removed.remove(m.id)
        } else {
            myList.removeAll { $0.id == m.id }
            removed.insert(m.id)
            viaSimkl.remove(m.id)
            // My List holds everything: off it means off your other lists too
            for i in lists.indices where lists[i].items.contains(where: { $0.id == m.id }) {
                lists[i].items.removeAll { $0.id == m.id }
                SyncExtras.shared.touch("list:\(lists[i].id)")
                if lists[i].shared { let l = lists[i]; Task { _ = await ListShare.put(l) } }
            }
        }
        touch(m.id, m)
        save()
        Simkl.shared.listed(m, adding)
    }

    /// Simkl's side of things. Adds what isn't here (never what you took
    /// off here); what Simkl dropped leaves only when `complete` (the whole
    /// pull came back and nothing of ours is still waiting to be sent).
    func fromSimkl(list: [MetaPreview], watched done: Set<String>, complete: Bool) {
        var changed = false
        let there = Set(list.map(\.id))
        for m in list where !removed.contains(m.id) {
            if !inList(m.id) {
                myList.append(m)
                touch(m.id, m)
                changed = true
            }
            if viaSimkl.insert(m.id).inserted { changed = true }
        }
        // (an empty answer against a real list here reads as a fault, not a wish)
        if complete, !(there.isEmpty && viaSimkl.count > 3) {
            let gone = viaSimkl.subtracting(there)
            if !gone.isEmpty {
                myList.removeAll { gone.contains($0.id) }
                viaSimkl.subtract(gone)
                gone.forEach { touch($0) }
                changed = true
            }
        }
        let new = done.subtracting(watched)
        if !new.isEmpty {
            watched.formUnion(new)
            Set(new.map(Self.title(of:))).forEach { touch($0) }
            changed = true
        }
        if changed { save() }
    }

    /// Where you stopped on another device: taken when it's newer than what
    /// this one knows, and not for something already finished here.
    func fromSimkl(spots: [Progress]) {
        var changed = false
        for p in spots where !watched.contains(p.videoId) {
            if let mine = progress[p.meta.id], mine.updated >= p.updated { continue }
            var p = p
            // keep the artwork and names this device already had
            if let mine = progress[p.meta.id], mine.videoId == p.videoId { p.meta = mine.meta; p.episodeTitle = mine.episodeTitle }
            progress[p.meta.id] = p
            touch(p.meta.id, p.meta)
            changed = true
        }
        if changed { save() }
    }

    // MARK: your own lists

    @discardableResult
    func newList(_ name: String, with m: MetaPreview? = nil) -> CouchList? {
        let n = String(name.trimmingCharacters(in: .whitespacesAndNewlines).prefix(40))
        guard !n.isEmpty, lists.count < 50 else { return nil }
        let l = CouchList(id: UUID().uuidString, name: n, items: m.map { [$0] } ?? [])
        lists.append(l)
        if let m, !inList(m.id) { toggleList(m) }
        save()
        SyncExtras.shared.touch("list:\(l.id)")
        return l
    }
    func isIn(_ list: CouchList, _ id: String) -> Bool { lists.first { $0.id == list.id }?.items.contains { $0.id == id } ?? false }
    func toggle(_ m: MetaPreview, in list: CouchList) {
        guard let i = lists.firstIndex(where: { $0.id == list.id }) else { return }
        if let j = lists[i].items.firstIndex(where: { $0.id == m.id }) {
            lists[i].items.remove(at: j)
        } else {
            lists[i].items.insert(m, at: 0)
            // whatever is on a list of yours is on My List too
            if !inList(m.id) { toggleList(m) }
        }
        save()
        SyncExtras.shared.touch("list:\(list.id)")
        let l = lists[i]
        if l.together {
            // edited together: say what changed (not the whole list), and take back what the list is now
            let had = list.items.contains { $0.id == m.id }
            Task {
                if let now = await ListShare.edit(l.id, add: had ? [] : [m], remove: had ? [m.id] : []) { self.take(now) }
            }
        } else if l.shared {
            Task { _ = await ListShare.put(l) }
        }
    }

    /// A list edited together, as the server has it now.
    func take(_ s: SharedList, by owner: String? = nil) {
        if let i = lists.firstIndex(where: { $0.id == s.id }) {
            guard lists[i].items.map(\.id) != s.items.map(\.id) || lists[i].name != s.name else { return }
            lists[i].items = s.items
            if lists[i].by != nil { lists[i].name = s.name }
        } else {
            guard lists.count < 50 else { return }
            lists.append(CouchList(id: s.id, name: s.name, items: s.items, isPublic: true, co: true, by: owner ?? s.owner))
        }
        save()
        SyncExtras.shared.touch("list:\(s.id)")
    }

    /// The lists edited together, brought up to date (and any you were invited into on another device).
    func refreshTogether() async {
        for l in lists where l.together {
            if let now = await ListShare.get(l.id) { take(now) }
        }
        for s in await ListShare.co() where !lists.contains(where: { $0.id == s.id }) { take(s) }
    }

    /// An invitation, opened: you're on the list now, and it's among your lists.
    func join(_ id: String, code: String) async -> String? {
        let (list, error) = await ListShare.join(id, code: code)
        guard let list else { return error ?? "couldn't join that list" }
        // (your own list, opened from your own invitation: nothing to do)
        if let mine = lists.first(where: { $0.id == id }), mine.by == nil { return nil }
        take(list, by: list.owner)
        return nil
    }

    /// The link that lets someone onto one of your lists (it becomes public, and edited together).
    func invite(to list: CouchList) async -> (URL?, String?) {
        guard list.by == nil else { return (nil, "Only its owner can invite people.") }
        if !list.shared, let e = await setPublic(list, true) { return (nil, e) }
        guard let code = await ListShare.invite(list.id) else { return (nil, "couldn't make the invitation") }
        if let i = lists.firstIndex(where: { $0.id == list.id }) {
            lists[i].co = true
            save()
            SyncExtras.shared.touch("list:\(list.id)")
        }
        return (URL(string: "\(crewURL)/list/\(list.id)?join=\(code)"), nil)
    }
    func deleteList(_ list: CouchList) {
        lists.removeAll { $0.id == list.id }
        save()
        SyncExtras.shared.touch("list:\(list.id)", gone: true)
        if list.shared, list.by == nil { Task { await ListShare.remove(list.id) } }
    }
    func rename(_ list: CouchList, _ name: String) {
        let n = String(name.trimmingCharacters(in: .whitespacesAndNewlines).prefix(40))
        guard !n.isEmpty, let i = lists.firstIndex(where: { $0.id == list.id }) else { return }
        lists[i].name = n
        save()
        SyncExtras.shared.touch("list:\(list.id)")
        if lists[i].shared { let l = lists[i]; Task { _ = await ListShare.put(l) } }
    }
    /// Public (a link, and on your page) or private. Returns what went wrong, or nil.
    func setPublic(_ list: CouchList, _ on: Bool) async -> String? {
        guard let i = lists.firstIndex(where: { $0.id == list.id }) else { return nil }
        if on {
            var l = lists[i]
            l.isPublic = true
            if let e = await ListShare.put(l) { return e }
        } else {
            await ListShare.remove(list.id)
        }
        if let j = lists.firstIndex(where: { $0.id == list.id }) {
            lists[j].isPublic = on
            save()
            SyncExtras.shared.touch("list:\(list.id)")
        }
        return nil
    }
    /// a copy of someone's shared list, as a list of your own
    func adopt(name: String, items: [MetaPreview]) {
        guard lists.count < 50 else { return }
        let made = CouchList(id: UUID().uuidString, name: String(name.prefix(40)), items: items)
        lists.append(made)
        save()
        SyncExtras.shared.touch("list:\(made.id)")
    }

    // MARK: progress

    /// Titles you're partway through, newest first.
    var continueWatching: [Progress] {
        progress.values.filter { !$0.finished && ($0.position > 60 || ($0.duration <= 0 && $0.pct != nil)) }.sorted { $0.updated > $1.updated }
    }

    func resume(_ id: String) -> Progress? { progress[id] }
    func isWatched(_ videoId: String) -> Bool { watched.contains(videoId) }
    /// You've watched it (a film), or some of it (a series): you can score it.
    func hasSeen(_ m: MetaPreview) -> Bool {
        if m.type == .movie { return watched.contains(m.id) }
        return progress[m.id] != nil || watched.contains { $0.hasPrefix(m.id + ":") }
    }

    func record(_ p: Progress) {
        var p = p
        p.updated = .now
        History.shared.watchedHere(p)
        if p.finished {
            if !watched.contains(p.videoId) { Simkl.shared.watched(p) }
            watched.insert(p.videoId)
            if p.season == nil { progress[p.meta.id] = nil } else { progress[p.meta.id] = p }
        } else {
            progress[p.meta.id] = p
        }
        touch(p.meta.id, p.meta)
        save()
    }

    /// A film marked watched (or not) by hand; told to Simkl when it's a yes.
    func setWatched(_ m: MetaPreview, _ on: Bool) {
        guard m.type == .movie, watched.contains(m.id) != on else { return }
        if on {
            watched.insert(m.id)
            progress[m.id] = nil
            Simkl.shared.watched(Progress(meta: m, videoId: m.id, season: nil, episode: nil, episodeTitle: nil, position: 1, duration: 1, updated: .now))
        } else {
            watched.remove(m.id)
        }
        touch(m.id, m)
        save()
    }

    /// A series' episodes that are out (specials aside).
    private func aired(_ m: MetaDetail) -> [Episode] {
        (m.videos ?? []).filter { ($0.season ?? 0) > 0 && $0.isOut }
    }
    /// Every episode that's out has been watched.
    func seriesWatched(_ m: MetaDetail) -> Bool {
        let all = aired(m)
        return !all.isEmpty && all.allSatisfy { watched.contains($0.id) }
    }
    /// A whole series marked watched (or not) by hand: every episode that's
    /// out. Told to Simkl, as one show, when it's a yes.
    func setSeriesWatched(_ m: MetaDetail, _ on: Bool) {
        let all = aired(m)
        guard m.type == .series, !all.isEmpty else { return }
        if on {
            watched.formUnion(all.map(\.id))
            progress[m.id] = nil
            Simkl.shared.showWatched(m.preview)
        } else {
            watched.subtract(all.map(\.id))
        }
        touch(m.id, m.preview)
        save()
    }

    /// What you're in the middle of, called done: the film, or the episode you were on.
    func finish(_ metaId: String) {
        guard let p = progress[metaId] else { return }
        watched.insert(p.videoId)
        progress[metaId] = nil
        var done = p
        done.position = max(1, p.duration); done.duration = max(1, p.duration)
        Simkl.shared.watched(done)
        touch(metaId, p.meta)
        save()
    }
    /// A whole season's episodes (the ones that are out) watched, or not.
    func setSeasonWatched(_ m: MetaDetail, _ season: Int, _ on: Bool) {
        let all = m.episodes(season).filter(\.isOut)
        guard !all.isEmpty else { return }
        if on {
            watched.formUnion(all.map(\.id))
            if let p = progress[m.id], p.season == season { progress[m.id] = nil }
            for e in all {
                Simkl.shared.watched(Progress(meta: m.preview, videoId: e.id, season: season, episode: e.episode, episodeTitle: nil, position: 1, duration: 1, updated: .now))
            }
        } else {
            watched.subtract(all.map(\.id))
        }
        touch(m.id, m.preview)
        save()
    }
    func seasonWatched(_ m: MetaDetail, _ season: Int) -> Bool {
        let all = m.episodes(season).filter(\.isOut)
        return !all.isEmpty && all.allSatisfy { watched.contains($0.id) }
    }

    func markWatched(_ videoId: String, _ on: Bool) {
        if on { watched.insert(videoId) } else { watched.remove(videoId) }
        touch(Self.title(of: videoId))
        save()
    }
    func forget(_ metaId: String) {
        progress[metaId] = nil
        touch(metaId)
        save()
    }

    // MARK: your page on the couch (what friends see)

    /// What you're watching, what you finished and what's on My List, in the shape the PC app sends
    /// (so a page fills in for someone who only uses this phone).
    func profileSnapshot() -> [String: Any] {
        func row(_ m: MetaPreview, _ at: Date, spot: String? = nil, pct: Int? = nil) -> [String: Any] {
            var r: [String: Any] = ["id": m.id, "type": m.type.rawValue, "name": m.name, "at": Int(at.timeIntervalSince1970 * 1000)]
            if let x = m.poster { r["poster"] = x }
            if let x = m.background { r["background"] = x }
            if let x = m.logo { r["logo"] = x }
            if let spot { r["spot"] = spot }
            if let pct { r["pct"] = pct }
            return r
        }
        var watching: [(Date, [String: Any])] = [], recent: [(Date, [String: Any])] = [], plan: [(Date, [String: Any])] = []
        var seen = Set<String>()
        for (id, p) in progress where !(p.season == nil && p.finished) {
            seen.insert(id)
            if let s = p.season, let e = p.episode {
                watching.append((p.updated, row(p.meta, p.updated, spot: "S\(s) · E\(e)")))
            } else {
                watching.append((p.updated, row(p.meta, p.updated, pct: max(1, min(100, Int(p.fraction * 100))))))
            }
        }
        for id in Set(watched.map(Self.title(of:))) where !seen.contains(id) {
            guard let m = preview(id) else { continue }
            seen.insert(id)
            recent.append((stamp(id), row(m, stamp(id))))
        }
        for m in myList where !seen.contains(m.id) {
            plan.append((stamp(m.id), row(m, stamp(m.id))))
        }
        let newest = { (v: [(Date, [String: Any])]) in v.sorted { $0.0 > $1.0 }.prefix(30).map(\.1) }
        let movies = recent.filter { ($0.1["type"] as? String) == "movie" }.count
        return [
            "source": "couch",
            "watching": newest(watching), "recent": newest(recent), "plan": newest(plan),
            "stats": ["movies": movies, "shows": recent.count - movies, "episodes": watched.filter { $0.contains(":") }.count, "watching": watching.count, "plan": plan.count],
        ]
    }

    // MARK: the same library on every device (see LibrarySync)

    /// the title a video belongs to: tt…:2:5 is an episode of tt…
    static func title(of videoId: String) -> String {
        videoId.hasPrefix("tt") ? String(videoId.split(separator: ":").first ?? Substring(videoId)) : videoId
    }

    /// something about this title changed here, now
    private func touch(_ id: String, _ m: MetaPreview? = nil) {
        stamps[id] = .now
        if let m { known[id] = m }
        if unsent == nil { unsent = allTitles }
        unsent?.insert(id)
        LibrarySync.shared.changed()
    }

    private var allTitles: Set<String> {
        Set(myList.map(\.id)).union(progress.keys).union(watched.map(Self.title(of:))).union(removed)
    }
    private func preview(_ id: String) -> MetaPreview? {
        myList.first { $0.id == id } ?? progress[id]?.meta ?? known[id] ?? lists.lazy.flatMap(\.items).first { $0.id == id }
    }
    /// when this title last changed here (before syncing existed: when it was last watched, else long ago, so a newer copy elsewhere wins)
    private func stamp(_ id: String) -> Date { stamps[id] ?? progress[id]?.updated ?? Date(timeIntervalSince1970: 1_577_836_800) }

    private static let iso: ISO8601DateFormatter = {
        let f = ISO8601DateFormatter()
        f.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        return f
    }()

    /// What to send: each changed title as a record in the shape the PC app
    /// keeps (built on the copy last received, so fields this app doesn't
    /// use survive the round trip).
    func outgoing(raw: [String: [String: Any]], limit: Int) -> [(id: String, m: Int, d: [String: Any])] {
        if unsent == nil { unsent = allTitles }
        var out: [(id: String, m: Int, d: [String: Any])] = []
        for id in (unsent ?? []).sorted() where out.count < limit {
            guard let meta = preview(id) else {
                // (a bare id with no name to show anywhere: nothing useful to send)
                unsent?.remove(id)
                continue
            }
            let at = stamp(id)
            stamps[id] = at
            var d = raw[id] ?? [:]
            d["_id"] = id
            d["name"] = meta.name
            d["type"] = meta.type.rawValue
            if let x = meta.poster { d["poster"] = x }
            if let x = meta.background { d["background"] = x }
            if let x = meta.logo { d["logo"] = x }
            if d["posterShape"] == nil { d["posterShape"] = "poster" }
            let listed = inList(id)
            d["removed"] = !listed && removed.contains(id)
            d["temp"] = !listed && !removed.contains(id)
            let when = Self.iso.string(from: at)
            if d["_ctime"] == nil { d["_ctime"] = when }
            d["_mtime"] = when
            var st = d["state"] as? [String: Any] ?? ["timeWatched": 0, "overallTimeWatched": 0, "timesWatched": 0, "flaggedWatched": 0, "noNotif": false]
            if let p = progress[id] {
                if p.duration > 0 {
                    st["timeOffset"] = Int(p.position * 1000)
                    st["duration"] = Int(p.duration * 1000)
                } else if st["timeOffset"] == nil {
                    st["timeOffset"] = 0
                }
                st["video_id"] = p.videoId
                st["lastWatched"] = Self.iso.string(from: p.updated)
                st["season"] = p.season ?? 0
                st["episode"] = p.episode ?? 0
                st["dismissed"] = false
            } else {
                st["timeOffset"] = 0
            }
            var ids = watched.filter { $0.hasPrefix(id + ":") }.sorted()
            if meta.type == .movie {
                let seen = watched.contains(id)
                if seen { ids.append(id) }
                st["flaggedWatched"] = seen ? 1 : 0
                st["timesWatched"] = seen ? max(1, st["timesWatched"] as? Int ?? 0) : 0
            }
            st["watchedIds"] = ids
            d["state"] = st
            out.append((id, Int(at.timeIntervalSince1970 * 1000), d))
        }
        return out
    }

    /// The server took these (unless they changed again while it did).
    func sent(_ items: [(id: String, m: Int, d: [String: Any])]) {
        for it in items where Int(stamp(it.id).timeIntervalSince1970 * 1000) == it.m { unsent?.remove(it.id) }
        save()
    }

    /// Records changed on your other devices. The newer edit wins per title;
    /// the first time a title that's also here arrives, the two are joined
    /// (nothing watched on either side is lost) and the result goes back.
    func take(_ items: [(id: String, m: Int, d: [String: Any])]) {
        var changed = false
        for it in items {
            guard let type = Kind(rawValue: it.d["type"] as? String ?? ""), let name = it.d["name"] as? String, !name.isEmpty else { continue }
            let id = it.id
            let at = Date(timeIntervalSince1970: Double(it.m) / 1000)
            if let mine = stamps[id], mine >= at { continue }
            let here = stamps[id] == nil && (inList(id) || progress[id] != nil || watched.contains { Self.title(of: $0) == id })
            var meta = preview(id) ?? MetaPreview(id: id, type: type, name: name)
            if meta.poster == nil { meta.poster = it.d["poster"] as? String }
            if meta.background == nil { meta.background = it.d["background"] as? String }
            if meta.logo == nil { meta.logo = it.d["logo"] as? String }
            known[id] = meta
            let st = it.d["state"] as? [String: Any] ?? [:]
            var merged = false

            // My List
            let gone = it.d["removed"] as? Bool ?? false, temp = it.d["temp"] as? Bool ?? false
            if !gone && !temp {
                if !inList(id) { myList.insert(meta, at: 0) }
                removed.remove(id)
            } else if inList(id) {
                // (first meeting: on the list here means on the list)
                if here { merged = true } else {
                    myList.removeAll { $0.id == id }
                    viaSimkl.remove(id)
                    if gone { removed.insert(id) }
                }
            }

            // watched
            let theirs = Set((st["watchedIds"] as? [String]) ?? [])
            let seenFilm = type == .movie && ((st["flaggedWatched"] as? Int ?? 0) > 0 || theirs.contains(id))
            let mineIds = watched.filter { Self.title(of: $0) == id }
            var now = theirs.filter { $0.hasPrefix(id + ":") }
            if seenFilm { now.insert(id) }
            if here {
                if !mineIds.isSubset(of: now) { merged = true }
                now.formUnion(mineIds)
            }
            watched.subtract(mineIds)
            watched.formUnion(now)

            // where you stopped
            let pos = Double(st["timeOffset"] as? Int ?? Int(st["timeOffset"] as? Double ?? 0)) / 1000
            let dur = Double(st["duration"] as? Int ?? Int(st["duration"] as? Double ?? 0)) / 1000
            let last = (st["lastWatched"] as? String).flatMap { Self.iso.date(from: $0) } ?? at
            if pos > 0, let vid = st["video_id"] as? String, !(type == .movie && watched.contains(id)) {
                if here, let p = progress[id], p.updated > last {
                    merged = true
                } else {
                    let ep = type == .series
                    let old = progress[id]
                    progress[id] = Progress(meta: meta, videoId: vid, season: ep ? st["season"] as? Int : nil, episode: ep ? st["episode"] as? Int : nil,
                                            episodeTitle: old?.videoId == vid ? old?.episodeTitle : nil, position: pos, duration: dur, updated: last)
                }
            } else if progress[id] != nil {
                if here && !(type == .movie && watched.contains(id)) { merged = true } else { progress[id] = nil }
            }

            if merged {
                // (joined: this copy is the new truth, and goes back out)
                stamps[id] = .now
                if unsent == nil { unsent = allTitles }
                unsent?.insert(id)
            } else {
                stamps[id] = at
                unsent?.remove(id)
            }
            changed = true
        }
        if changed { save() }
    }

    /// a list of yours as another device has it now
    func syncPut(list l: CouchList) {
        if let i = lists.firstIndex(where: { $0.id == l.id }) { lists[i] = l } else if lists.count < 50 { lists.append(l) }
        save()
    }
    /// a list deleted on another device
    func syncDrop(list id: String) {
        guard lists.contains(where: { $0.id == id }) else { return }
        lists.removeAll { $0.id == id }
        save()
    }

    /// signed in as someone else: everything here is new to their library
    func resend() {
        unsent = nil
        save()
    }

    // MARK: widgets (Pro)

    /// (the server's trending row, kept between refreshes: asked for at most every half hour)
    private var trendingKept: (at: Date, items: [MetaPreview]) = (.distantPast, [])

    func refreshWidgets() {
        let pro = Account.shared.pro
        let cw = Array(continueWatching.prefix(8))
        let ml = Array(myList.prefix(12))
        let mine = Array(myList.prefix(300))
        let kept = trendingKept
        let next = Crew.shared.parties.filter { $0.at > Date().addingTimeInterval(-3 * 3600) && $0.mine != false }.min { $0.at < $1.at }
        Task.detached(priority: .utility) {
            /// the title's picture, saved small where the widget can read it; nil when it couldn't be had
            /// (so the widget draws the name on a plain card instead of an empty grey one)
            func picture(_ m: MetaPreview) async -> String? {
                let file = "w-\(m.id.replacingOccurrences(of: ":", with: "_")).jpg"
                let path = Shared.folder.appendingPathComponent(file)
                if FileManager.default.fileExists(atPath: path.path) { return file }
                for u in [m.backdropURL, m.posterURL].compactMap({ $0 }) {
                    guard let (d, r) = try? await Net.session.data(from: u), (r as? HTTPURLResponse)?.statusCode == 200, let img = UIImage(data: d) else { continue }
                    // widgets have a tight memory budget: keep it small
                    let w: CGFloat = 640
                    let size = CGSize(width: w, height: w * img.size.height / max(1, img.size.width))
                    let fmt = UIGraphicsImageRendererFormat()
                    fmt.scale = 1
                    let small = UIGraphicsImageRenderer(size: size, format: fmt).image { _ in img.draw(in: CGRect(origin: .zero, size: size)) }
                    if (try? small.jpegData(compressionQuality: 0.75)?.write(to: path, options: .atomic)) != nil { return file }
                }
                return nil
            }
            func item(_ m: MetaPreview, sub: String, progress: Double) async -> WidgetItem {
                WidgetItem(id: m.id, type: m.type.rawValue, title: m.name, subtitle: sub, progress: progress, imageFile: await picture(m))
            }
            var a: [WidgetItem] = []
            for p in cw { a.append(await item(p.meta, sub: p.subtitle, progress: p.fraction)) }
            var b: [WidgetItem] = []
            for m in ml { b.append(await item(m, sub: m.year, progress: 0)) }
            // trending
            var hot = kept.items
            if Date().timeIntervalSince(kept.at) > 1800 {
                struct Row: Decodable { let key: String; let kind: String; let items: [MetaPreview] }
                struct R: Decodable { let rows: [Row] }
                if let rows = (try? await Net.json(URL(string: crewURL + "/rows")!, as: R.self, fresh: true))?.rows,
                   let row = rows.first(where: { $0.key.contains("trend") }) ?? rows.first(where: { $0.kind == "top10" }) ?? rows.first {
                    hot = Array(row.items.prefix(10))
                    let got = hot
                    await MainActor.run { Library.shared.trendingKept = (.now, got) }
                }
            }
            var c: [WidgetItem] = []
            for m in hot { c.append(await item(m, sub: m.year, progress: 0)) }
            var party: WidgetParty?
            if let p = next {
                party = WidgetParty(id: p.id, metaId: p.title.id, type: p.title.type.rawValue, title: p.title.name, host: p.hostName, at: p.at, going: p.going.count, imageFile: await picture(p.title))
            }
            WidgetSnapshot(pro: pro, continueWatching: a, myList: b, updated: .now, trending: c, party: party, saved: mine.map(\.id)).save()
            // (old pictures nothing shows any more: cleared out now and then)
            let used = Set((a + b + c).compactMap(\.imageFile) + [party?.imageFile].compactMap { $0 })
            if let all = try? FileManager.default.contentsOfDirectory(atPath: Shared.folder.path) {
                for f in all where f.hasPrefix("w-") && f.hasSuffix(".jpg") && !used.contains(f) && all.count > 80 {
                    try? FileManager.default.removeItem(at: Shared.folder.appendingPathComponent(f))
                }
            }
            WidgetCenter.shared.reloadAllTimelines()
            // the iPhone's own search finds these too (a tap opens the title's page)
            var found: [CSSearchableItem] = []
            var seen = Set<String>()
            for (m, sub) in cw.map({ ($0.meta, "Continue watching · \($0.subtitle)") }) + mine.map({ ($0, $0.type == .movie ? "Movie · on My List" : "Series · on My List") }) where seen.insert(m.id).inserted {
                let a = CSSearchableItemAttributeSet(contentType: .movie)
                a.title = m.name
                a.contentDescription = sub
                a.keywords = ["couch", m.type == .movie ? "movie" : "series"] + (m.genres ?? [])
                let file = Shared.folder.appendingPathComponent("w-\(m.id.replacingOccurrences(of: ":", with: "_")).jpg")
                if FileManager.default.fileExists(atPath: file.path) { a.thumbnailURL = file }
                found.append(CSSearchableItem(uniqueIdentifier: "title/\(m.type.rawValue)/\(m.id)", domainIdentifier: "library", attributeSet: a))
            }
            let index = CSSearchableIndex.default()
            try? await index.deleteSearchableItems(withDomainIdentifiers: ["library"])
            if pro || !found.isEmpty { try? await index.indexSearchableItems(found) }
        }
    }
}
