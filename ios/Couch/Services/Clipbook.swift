// Clips: moments you kept from the player's Clip panel. A clip is a place in
// a film or an episode (where it starts and ends), not a video file: playing
// one opens that title at that spot from your own sources, and sharing one
// sends a link to it.

import Foundation
import Observation

struct SavedClip: Codable, Hashable, Identifiable {
    var id: String
    var meta: MetaPreview
    var videoId: String
    /// "S2 · E5" (nil for a film)
    var code: String?
    var episodeTitle: String?
    var start: Double
    var end: Double
    var made: Date

    var length: Int { max(1, Int((end - start).rounded())) }
    /// the clip's first frame, taken by the player when it was saved (none for one kept on another device)
    var thumb: URL? {
        let f = Clipbook.thumbs.appendingPathComponent("\(id).jpg")
        return FileManager.default.fileExists(atPath: f.path) ? f : nil
    }
    var clock: String {
        let t = Int(start)
        return t >= 3600 ? String(format: "%d:%02d:%02d", t / 3600, t % 3600 / 60, t % 60) : String(format: "%d:%02d", t / 60, t % 60)
    }
    var link: URL? {
        var q = URLComponents()
        q.queryItems = [.init(name: "n", value: meta.name), .init(name: "at", value: String(Int(start)))]
        guard let safe = videoId.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) else { return nil }
        return URL(string: "\(crewURL)/t/\(meta.type.rawValue)/\(safe)\(q.string ?? "")")
    }
}

@MainActor @Observable
final class Clipbook {
    static let shared = Clipbook()
    nonisolated static let thumbs: URL = {
        let d = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("clipthumbs", isDirectory: true)
        try? FileManager.default.createDirectory(at: d, withIntermediateDirectories: true)
        return d
    }()
    private(set) var clips: [SavedClip] = []
    private let url = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("clips.json")

    private init() {
        if let d = try? Data(contentsOf: url), let c = try? JSONDecoder().decode([SavedClip].self, from: d) { clips = c }
    }

    private func save() {
        try? FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        if let d = try? JSONEncoder().encode(clips) { try? d.write(to: url, options: .atomic) }
    }

    func keep(_ c: SavedClip) {
        clips.insert(c, at: 0)
        if clips.count > 200 { clips.removeLast(clips.count - 200) }
        save()
        SyncExtras.shared.touch("clip:\(c.id)")
    }

    /// a clip kept (or deleted) on another device
    func syncPut(_ c: SavedClip) {
        if let i = clips.firstIndex(where: { $0.id == c.id }) { clips[i] = c } else {
            clips.append(c)
            clips.sort { $0.made > $1.made }
        }
        save()
    }
    func syncDrop(_ id: String) {
        guard clips.contains(where: { $0.id == id }) else { return }
        clips.removeAll { $0.id == id }
        save()
    }

    func remove(_ c: SavedClip) {
        clips.removeAll { $0.id == c.id }
        if let t = c.thumb { try? FileManager.default.removeItem(at: t) }
        save()
        SyncExtras.shared.touch("clip:\(c.id)", gone: true)
    }

    /// Open that title at the clip's start.
    func play(_ c: SavedClip) {
        Task {
            guard let m = try? await Cinemeta.shared.meta(c.meta.type, c.meta.id) else { return }
            await Playback.shared.play(m, episode: m.videos?.first { $0.id == c.videoId }, from: c.start)
            // (just the moment: it stops where the clip ends; told again once the player is up)
            for wait in [0.6, 2.0, 5.0] {
                try? await Task.sleep(for: .seconds(wait))
                Playback.shared.control("until", value: c.end)
            }
        }
    }
}
