// Your sources: the servers couch plays from. couch ships with none; you add
// a server's address (any Stremio-compatible addon or media server link).
// Streams are links only: couch has no torrent engine.

import Foundation
import Observation

struct Source: Codable, Hashable, Identifiable {
    var base: String          // https://host/path (no /manifest.json)
    var manifest: Manifest
    var on: Bool = true
    var id: String { base }
    var name: String { manifest.name }
    var host: String { URL(string: base)?.host ?? base }
}

@MainActor @Observable
final class Sources {
    static let shared = Sources()
    private(set) var list: [Source] = []
    private let key = "sources.v1"

    private init() {
        if let d = UserDefaults.standard.data(forKey: key), let l = try? JSONDecoder().decode([Source].self, from: d) { list = l }
    }

    var active: [Source] { list.filter(\.on) }
    var any: Bool { !active.isEmpty }
    /// A source that can play any title (so the whole catalogue is worth
    /// showing). Without one, couch shows only what your sources list.
    var openEnded: Bool { active.contains { !$0.manifest.catalogOnly } }
    /// changes whenever what's available changes (views reload on it)
    var stamp: String { active.map { "\($0.id)|\($0.manifest.catalogs?.count ?? 0)|\($0.manifest.catalogOnly)" }.joined(separator: ",") }

    struct Listed: Identifiable {
        let title: String
        let items: [MetaPreview]
        var id: String { title }
    }

    /// What your sources say they have: one row per catalog.
    func listed() async -> [Listed] {
        var out: [Listed] = []
        for s in active {
            for c in s.manifest.catalogs ?? [] {
                struct R: Decodable { let metas: [MetaPreview] }
                guard let k = Kind(rawValue: c.type),
                      let r = try? await Net.json(URL(string: "\(s.base)/catalog/\(k.rawValue)/\(c.id).json")!, as: R.self, fresh: true), !r.metas.isEmpty else { continue }
                out.append(Listed(title: c.name ?? s.name, items: r.metas))
            }
        }
        return out
    }

    /// Sources change what they offer: re-read each one's manifest (at launch).
    func refresh() async {
        for s in list {
            guard let m = try? await Net.json(URL(string: s.base + "/manifest.json")!, as: Manifest.self, fresh: true), m.givesStreams,
                  let i = list.firstIndex(where: { $0.id == s.id }), list[i].manifest != m else { continue }
            list[i].manifest = m
            save()
        }
    }

    private func save() {
        if let d = try? JSONEncoder().encode(list) { UserDefaults.standard.set(d, forKey: key) }
    }

    /// Turn whatever was pasted into the server's base address.
    static func normalise(_ raw: String) -> String? {
        var s = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        if s.hasPrefix("stremio://") { s = "https://" + s.dropFirst("stremio://".count) }
        if !s.contains("://") { s = "https://" + s }
        if s.hasSuffix("/manifest.json") { s = String(s.dropLast("/manifest.json".count)) }
        while s.hasSuffix("/") { s.removeLast() }
        guard let u = URL(string: s), u.scheme?.hasPrefix("http") == true, u.host != nil else { return nil }
        return s
    }

    /// Check the server answers like a source, then keep it.
    func add(_ raw: String) async throws -> Source {
        guard let base = Self.normalise(raw) else { throw CouchError.message("that doesn't look like a link") }
        let m: Manifest
        do {
            m = try await Net.json(URL(string: base + "/manifest.json")!, as: Manifest.self, fresh: true)
        } catch {
            throw CouchError.message("couldn't reach that server (\(error.localizedDescription))")
        }
        guard m.givesStreams else { throw CouchError.message("\(m.name) doesn't give streams") }
        let s = Source(base: base, manifest: m)
        list.removeAll { $0.base == base }
        list.append(s)
        save()
        return s
    }

    func remove(_ s: Source) {
        list.removeAll { $0.id == s.id }
        save()
    }
    func toggle(_ s: Source) {
        guard let i = list.firstIndex(where: { $0.id == s.id }) else { return }
        list[i].on.toggle()
        save()
    }
    func move(from: IndexSet, to: Int) {
        list.move(fromOffsets: from, toOffset: to)
        save()
    }

    /// Every active source at once; each source's streams arrive as they come.
    func streams(_ type: Kind, _ id: String) -> AsyncStream<(Source, Result<[Stream], Error>)> {
        let sources = active
        return AsyncStream { cont in
            let task = Task {
                await withTaskGroup(of: (Source, Result<[Stream], Error>).self) { g in
                    for s in sources {
                        g.addTask {
                            struct R: Decodable { let streams: [Stream] }
                            let enc = id.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? id
                            do {
                                let r = try await Net.json(URL(string: "\(s.base)/stream/\(type.rawValue)/\(enc).json")!, as: R.self, fresh: true)
                                // (a file whose name says it's another episode is left out)
                                return (s, .success(r.streams.filter { $0.playable && !$0.wrongEpisode(for: id) }))
                            } catch {
                                return (s, .failure(error))
                            }
                        }
                    }
                    for await r in g { cont.yield(r) }
                }
                cont.finish()
            }
            cont.onTermination = { _ in task.cancel() }
        }
    }

    /// The best stream (for "Play" without opening the list): highest quality
    /// from the first source in your order that has any.
    /// The languages you'd want the sound in: your pick in Settings, the
    /// phone's language, and English (what most originals are in).
    static var wantedAudio: [String] {
        let map = ["en": "eng", "ar": "ara", "fr": "fre", "es": "spa", "de": "ger", "it": "ita", "pt": "por", "ru": "rus", "tr": "tur", "hi": "hin", "ja": "jpn", "ko": "kor", "zh": "chi", "pl": "pol", "uk": "ukr"]
        var out: [String] = []
        if !Prefs.audio.isEmpty { out.append(Prefs.audio) }
        for l in Locale.preferredLanguages.prefix(3) { if let c = map[String(l.prefix(2))] { out.append(c) } }
        out.append("eng")
        return out
    }

    /// The release a watch-together host is on, if one of your sources has it:
    /// the same link, else the same name (a debrid link differs per account).
    func matching(_ type: Kind, _ id: String, tag: [String: Any]?) async -> Stream? {
        guard let tag else { return nil }
        var all: [Stream] = []
        for await (_, r) in streams(type, id) {
            if case .success(let l) = r { all += l }
        }
        if let u = tag["u"] as? String, let m = all.first(where: { $0.url == u }) { return m }
        if let f = tag["fn"] as? String, !f.isEmpty,
           let m = all.first(where: { $0.behaviorHints?.filename?.caseInsensitiveCompare(f) == .orderedSame }) { return m }
        guard let t = tag["t"] as? String, !t.isEmpty else { return nil }
        return all.first { String(($0.title ?? $0.name ?? "").prefix(80)) == t }
    }

    func best(_ type: Kind, _ id: String, like previous: Stream? = nil, skip: Set<String> = []) async -> Stream? {
        var bySource: [String: [Stream]] = [:]
        for await (s, r) in streams(type, id) {
            if case .success(let l) = r { bySource[s.id] = l }
        }
        var ordered = active.flatMap { bySource[$0.id] ?? [] }.filter { !skip.contains($0.id) }
        // the most you asked for (Settings); if nothing fits under it, anything goes
        let over: Set<String> = Prefs.maxQuality == "720" ? ["4K", "1080p"] : Prefs.maxQuality == "1080" ? ["4K"] : []
        if !over.isEmpty {
            let fits = ordered.filter { !over.contains($0.quality ?? "") }
            if !fits.isEmpty { ordered = fits }
        }
        // sound you can follow: releases that are only in another language (a
        // Russian dub, say) are left out unless there's nothing else
        let wanted = Self.wantedAudio
        let ok = ordered.filter { $0.suits(wanted) > 0 }
        if !ok.isEmpty { ordered = ok }
        // (and a release that says your language, or says nothing, beats a "multi" one)
        let plain = ordered.filter { $0.suits(wanted) >= 2 }
        if !plain.isEmpty { ordered = plain }
        // (the ones that said nothing, and turned out to be a dub)
        ordered = Dubs.without(ordered)
        // same release group as the last episode keeps quality/audio steady
        if let previous, Dubs.has(previous) { return ordered.max { ($0.rank, $0.suits(wanted)) < ($1.rank, $1.suits(wanted)) } }
        if let g = previous?.behaviorHints?.bingeGroup, let m = ordered.first(where: { $0.behaviorHints?.bingeGroup == g }) { return m }
        // the best picture among those; between equals, the one that says it has your language
        return ordered.max { ($0.rank, $0.suits(wanted)) < ($1.rank, $1.suits(wanted)) }
    }
}
