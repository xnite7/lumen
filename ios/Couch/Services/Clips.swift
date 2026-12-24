// Scene clips for the billboard and title pages (couch Pro): the couch
// server picks a ClipCafe scene and caches it. Free users see the artwork.

import AVFoundation
import Foundation
import Network

actor Clips {
    static let shared = Clips()
    /// does this title have a clip (the session in the link is fresh each time)
    private var known: [String: Bool] = [:]

    private var lines: [String: [ClipLine]] = [:]

    /// The words said in this title's scene, with when (empty when there are none).
    func subs(for m: MetaPreview) async -> [ClipLine] {
        if let k = lines[m.id] { return k }
        guard known[m.id] == true || ClipFiles.shared.ready(m.id) != nil, let tok = await Account.shared.token(),
              let u = URL(string: "\(crewURL)/v1/clip-subs/\(m.id)") else { return [] }
        var r = URLRequest(url: u)
        r.setValue("Bearer \(tok)", forHTTPHeaderField: "authorization")
        struct A: Decodable { let lines: [ClipLine] }
        guard let (d, res) = try? await Net.session.data(for: r), (res as? HTTPURLResponse)?.statusCode == 200,
              let a = try? JSONDecoder().decode(A.self, from: d) else { return [] }
        // (the words only: no <i> or {\an8} left in them)
        let clean = a.lines.compactMap { l -> ClipLine? in
            let t = l.t.replacingOccurrences(of: "<[^>]*>", with: "", options: .regularExpression)
                .replacingOccurrences(of: "\\{\\\\[^}]*\\}", with: "", options: .regularExpression)
                .trimmingCharacters(in: .whitespaces)
            return t.isEmpty ? nil : ClipLine(s: l.s, e: l.e, t: t)
        }
        lines[m.id] = clean
        return clean
    }

    /// A playable clip for this title, or nil (not Pro, none found, or out of clips today).
    func url(for m: MetaPreview) async -> URL? {
        guard Prefs.previews, await Account.shared.pro, m.id.hasPrefix("tt") else { return nil }
        if known[m.id] == false { return nil }
        guard let tok = await Account.shared.token() else { return nil }
        var q = URLComponents()
        q.queryItems = [.init(name: "title", value: m.name), .init(name: "year", value: m.year)]
        func link() -> URL? {
            var v = q
            v.queryItems?.append(.init(name: "t", value: tok))
            return URL(string: "\(crewURL)/clip/\(m.id)\(v.string ?? "")")
        }
        if known[m.id] == true { return link() }
        var r = URLRequest(url: URL(string: "\(crewURL)/v1/clip/\(m.id)\(q.string ?? "")")!)
        r.setValue("Bearer \(tok)", forHTTPHeaderField: "authorization")
        struct A: Decodable { let clip: Bool?; let out: Bool? }
        // (only a plain "no clip" from the server is remembered: a hiccup or a busy day is asked again next time)
        guard let (d, res) = try? await Net.session.data(for: r), (res as? HTTPURLResponse)?.statusCode == 200,
              let a = try? JSONDecoder().decode(A.self, from: d) else { return nil }
        guard a.clip == true else {
            if a.out != true { known[m.id] = false }
            return nil
        }
        known[m.id] = true
        return link()
    }
}

/// Scenes kept on the phone: fetched ahead (the next few in Clips, the first ones before the tab opens),
/// so a swipe or a title page plays at once from the file instead of waiting on the network.
/// whether the phone is on mobile data (or a hotspot) right now
enum NetPath {
    nonisolated(unsafe) private static var exp = false
    nonisolated(unsafe) private static let monitor: NWPathMonitor = {
        let m = NWPathMonitor()
        m.pathUpdateHandler = { p in exp = p.isExpensive }
        m.start(queue: DispatchQueue(label: "couch.netpath"))
        return m
    }()
    static var expensive: Bool { _ = monitor; return exp }
}

actor ClipFiles {
    static let shared = ClipFiles()
    nonisolated let dir: URL = {
        let d = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0].appendingPathComponent("clips", isDirectory: true)
        try? FileManager.default.createDirectory(at: d, withIntermediateDirectories: true)
        return d
    }()
    private var running: [String: Task<URL?, Never>] = [:]

    nonisolated func file(_ id: String) -> URL { dir.appendingPathComponent("\(id).mp4") }
    /// the kept file, if it's all there
    nonisolated func ready(_ id: String) -> URL? {
        let f = file(id)
        return FileManager.default.fileExists(atPath: f.path) ? f : nil
    }

    /// The file for this title's scene, fetched now if it isn't kept (one fetch per title however often it's asked).
    func fetch(_ id: String, _ remote: URL) async -> URL? {
        if let f = ready(id) { return f }
        if let t = running[id] { return await t.value }
        let dest = file(id)
        let t = Task<URL?, Never> {
            guard let (tmp, res) = try? await Net.session.download(from: remote),
                  (res as? HTTPURLResponse)?.statusCode == 200 else { return nil }
            // URLSession's temporary file has no reliable media extension.
            let candidate = self.dir.appendingPathComponent(UUID().uuidString + ".mp4")
            guard (try? FileManager.default.moveItem(at: tmp, to: candidate)) != nil else { return nil }
            defer { try? FileManager.default.removeItem(at: candidate) }
            let asset = AVURLAsset(url: candidate)
            guard let duration = try? await asset.load(.duration), duration.seconds.isFinite,
                  duration.seconds > 0, let tracks = try? await asset.loadTracks(withMediaType: .video),
                  !tracks.isEmpty else { return nil }
            try? FileManager.default.removeItem(at: dest)
            guard (try? FileManager.default.moveItem(at: candidate, to: dest)) != nil else { return nil }
            return dest
        }
        running[id] = t
        let out = await t.value
        running[id] = nil
        prune()
        return out
    }

    /// Start range playback immediately on a miss. Only prefetch downloads
    /// whole files. A cancelled task group would still wait on fetch.value.
    func best(_ m: MetaPreview) async -> URL? {
        if let f = ready(m.id) { return f }
        guard let remote = await Clips.shared.url(for: m) else { return nil }
        return ready(m.id) ?? remote
    }

    func discard(_ id: String, ifMatching url: URL) {
        guard file(id) == url else { return }
        try? FileManager.default.removeItem(at: url)
    }

    /// every saved scene gone (Settings → Storage)
    nonisolated func clearAll() {
        for f in (try? FileManager.default.contentsOfDirectory(at: dir, includingPropertiesForKeys: nil)) ?? [] { try? FileManager.default.removeItem(at: f) }
    }
    /// how much the saved scenes take ("120 MB")
    nonisolated func sizeText() -> String {
        let all = (try? FileManager.default.contentsOfDirectory(at: dir, includingPropertiesForKeys: [.fileSizeKey])) ?? []
        let n = all.reduce(0) { $0 + ((try? $1.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0) }
        return ByteCountFormatter.string(fromByteCount: Int64(n), countStyle: .file)
    }

    /// Look the title's scene up and keep it (nothing if it has none).
    func prefetch(_ m: MetaPreview) async {
        // (Wi-Fi only, if asked: nothing saved ahead on mobile data)
        if Prefs.clipsWifi, NetPath.expensive { return }
        guard ready(m.id) == nil, let u = await Clips.shared.url(for: m) else { return }
        _ = await fetch(m.id, u)
    }

    /// the newest 80 kept, the rest let go
    private func prune() {
        let fm = FileManager.default
        guard let all = try? fm.contentsOfDirectory(at: dir, includingPropertiesForKeys: [.contentModificationDateKey]), all.count > 80 else { return }
        let old = all.sorted {
            ((try? $0.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? .distantPast) >
            ((try? $1.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? .distantPast)
        }.dropFirst(80)
        for f in old { try? fm.removeItem(at: f) }
    }
}

/// One line of a scene's subtitles: from `s` seconds in to `e`, the words `t`.
struct ClipLine: Decodable, Sendable, Equatable {
    let s: Double
    let e: Double
    let t: String
}
