// Your library, kept on this device: My List, where you stopped in each
// title, and what you finished. Feeds Continue Watching and the widgets.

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
    var left: String {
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

    var shared: Bool { isPublic == true }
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

    private struct Disk: Codable {
        var myList: [MetaPreview]
        var progress: [String: Progress]
        var watched: Set<String>
        var removed: Set<String>?
        var viaSimkl: Set<String>?
        var lists: [CouchList]?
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
        } else {
            // unreadable: set it aside instead of writing over it
            let bad = url.deletingLastPathComponent().appendingPathComponent("library.unreadable.json")
            try? FileManager.default.removeItem(at: bad)
            try? FileManager.default.copyItem(at: url, to: bad)
        }
    }

    private func save() {
        let disk = Disk(myList: myList, progress: progress, watched: watched, removed: removed, viaSimkl: viaSimkl, lists: lists)
        if let d = try? JSONEncoder().encode(disk) { try? d.write(to: url, options: .atomic) }
        refreshWidgets()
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
                if lists[i].shared { let l = lists[i]; Task { _ = await ListShare.put(l) } }
            }
        }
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
                changed = true
            }
        }
        let new = done.subtracting(watched)
        if !new.isEmpty {
            watched.formUnion(new)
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
        if lists[i].shared { let l = lists[i]; Task { _ = await ListShare.put(l) } }
    }
    func deleteList(_ list: CouchList) {
        lists.removeAll { $0.id == list.id }
        save()
        if list.shared { Task { await ListShare.remove(list.id) } }
    }
    func rename(_ list: CouchList, _ name: String) {
        let n = String(name.trimmingCharacters(in: .whitespacesAndNewlines).prefix(40))
        guard !n.isEmpty, let i = lists.firstIndex(where: { $0.id == list.id }) else { return }
        lists[i].name = n
        save()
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
        }
        return nil
    }
    /// a copy of someone's shared list, as a list of your own
    func adopt(name: String, items: [MetaPreview]) {
        guard lists.count < 50 else { return }
        lists.append(CouchList(id: UUID().uuidString, name: String(name.prefix(40)), items: items))
        save()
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
        save()
    }

    func markWatched(_ videoId: String, _ on: Bool) {
        if on { watched.insert(videoId) } else { watched.remove(videoId) }
        save()
    }
    func forget(_ metaId: String) {
        progress[metaId] = nil
        save()
    }

    // MARK: widgets (Pro)

    func refreshWidgets() {
        let pro = Account.shared.pro
        let cw = Array(continueWatching.prefix(3))
        let ml = Array(myList.prefix(3))
        Task.detached(priority: .utility) {
            func item(_ m: MetaPreview, sub: String, progress: Double, key: String) async -> WidgetItem {
                let file = "w-\(key.replacingOccurrences(of: ":", with: "_")).jpg"
                let path = Shared.folder.appendingPathComponent(file)
                var img: UIImage?
                if !FileManager.default.fileExists(atPath: path.path) {
                    for u in [m.backdropURL, m.posterURL].compactMap({ $0 }) where img == nil {
                        if let (d, r) = try? await Net.session.data(from: u), (r as? HTTPURLResponse)?.statusCode == 200 { img = UIImage(data: d) }
                    }
                }
                if let img {
                    // widgets have a tight memory budget: keep it small
                    let w: CGFloat = 640
                    let size = CGSize(width: w, height: w * img.size.height / max(1, img.size.width))
                    let small = UIGraphicsImageRenderer(size: size).image { _ in img.draw(in: CGRect(origin: .zero, size: size)) }
                    try? small.jpegData(compressionQuality: 0.75)?.write(to: path)
                }
                return WidgetItem(id: m.id, type: m.type.rawValue, title: m.name, subtitle: sub, progress: progress, imageFile: file)
            }
            var a: [WidgetItem] = []
            for p in cw { a.append(await item(p.meta, sub: p.subtitle, progress: p.fraction, key: p.meta.id)) }
            var b: [WidgetItem] = []
            for m in ml { b.append(await item(m, sub: m.year, progress: 0, key: m.id)) }
            WidgetSnapshot(pro: pro, continueWatching: a, myList: b, updated: .now).save()
            WidgetCenter.shared.reloadAllTimelines()
        }
    }
}
