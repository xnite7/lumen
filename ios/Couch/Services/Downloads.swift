// Downloads: films and episodes kept on the phone, to watch with no internet.
//
// A tap picks the version itself: your language, Full HD (else HD), plain
// colour over HDR, and the smallest file of those that isn't suspiciously
// small. Holding lets you choose from the list. Downloads carry on in the
// background (a background URLSession), and the player plays the file when
// it's there.

import Foundation
import Observation
import UIKit

@MainActor @Observable
final class Downloads: NSObject {
    static let shared = Downloads()

    struct Item: Codable, Identifiable, Hashable {
        /// the film's id, or the episode's (tt…:season:episode)
        let id: String
        let meta: MetaDetail
        let episode: Episode?
        var stream: Stream
        var added: Date
        /// bytes so far, and in all (0 = not known yet)
        var got: Int64 = 0
        var total: Int64 = 0
        /// the file's name in the downloads folder, once it's all there
        var file: String?
        var failed: String?
        var paused = false

        var done: Bool { file != nil }
        var fraction: Double { total > 0 ? min(1, Double(got) / Double(total)) : 0 }
        var title: String { meta.name }
        var code: String? { episode?.code }
        var art: URL? { episode?.thumbnail.flatMap(URL.init(string:)) ?? meta.backdropURL ?? meta.preview.posterURL }
        /// "Full HD · 1.2 GB"
        var about: String {
            let q: String? = switch stream.quality { case "1080p": "Full HD"; case "720p": "HD"; case "4K": "4K"; case "480p": "SD"; default: nil }
            let size = total > 0 ? ByteCountFormatter.string(fromByteCount: total, countStyle: .file) : stream.size
            return [q, size].compactMap { $0 }.joined(separator: " · ")
        }
    }

    private(set) var items: [Item] = []
    /// working out which version to get
    private(set) var finding: Set<String> = []

    private static let sessionId = "com.midnite.couch.downloads"
    /// handed over by iOS when it woke couch for finished downloads
    @ObservationIgnored var wake: (() -> Void)?
    @ObservationIgnored nonisolated(unsafe) private var session: URLSession!
    @ObservationIgnored private var resumeData: [String: Data] = [:]

    nonisolated static var folder: URL {
        let d = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0].appendingPathComponent("Downloads", isDirectory: true)
        if !FileManager.default.fileExists(atPath: d.path) {
            try? FileManager.default.createDirectory(at: d, withIntermediateDirectories: true)
            var v = URLResourceValues()
            v.isExcludedFromBackup = true
            var u = d
            try? u.setResourceValues(v)
        }
        return d
    }
    nonisolated private static var listFile: URL { folder.appendingPathComponent("downloads.json") }

    private override init() {
        super.init()
        if let d = try? Data(contentsOf: Self.listFile), let l = try? JSONDecoder().decode([Item].self, from: d) {
            // (a file that's gone, say storage was cleared, makes it not downloaded)
            items = l.map { i in
                var i = i
                if let f = i.file, !FileManager.default.fileExists(atPath: Self.folder.appendingPathComponent(f).path) { i.file = nil; i.got = 0; i.failed = "The file is gone" }
                return i
            }
        }
        let c = URLSessionConfiguration.background(withIdentifier: Self.sessionId)
        c.sessionSendsLaunchEvents = true
        c.isDiscretionary = false
        c.allowsCellularAccess = true
        session = URLSession(configuration: c, delegate: self, delegateQueue: nil)
        // (what's still going from last time, kept on)
        session.getAllTasks { tasks in
            let live = Set(tasks.compactMap(\.taskDescription))
            Task { @MainActor in
                for i in self.items where !i.done && !i.paused && i.failed == nil && !live.contains(i.id) {
                    self.set(i.id) { $0.failed = "Stopped" }
                }
            }
        }
    }

    private func save() {
        if let d = try? JSONEncoder().encode(items) { try? d.write(to: Self.listFile, options: .atomic) }
    }
    private func set(_ id: String, _ f: (inout Item) -> Void) {
        guard let i = items.firstIndex(where: { $0.id == id }) else { return }
        f(&items[i])
        save()
    }

    func item(_ id: String) -> Item? { items.first { $0.id == id } }
    /// the file to play, if it's all downloaded
    func file(for id: String) -> URL? {
        guard let f = item(id)?.file else { return nil }
        let u = Self.folder.appendingPathComponent(f)
        return FileManager.default.fileExists(atPath: u.path) ? u : nil
    }
    var used: Int64 { items.filter(\.done).reduce(0) { $0 + $1.total } }

    // MARK: picking the version

    /// Your language, Full HD (else HD, else whatever there is but 4K), plain colour, the smallest file
    /// (that isn't suspiciously small for its length).
    static func pick(_ all: [Stream], for id: String, episode: Bool) -> Stream? {
        let wanted = Sources.wantedAudio
        var c = all.filter { $0.playable && !$0.wrongEpisode(for: id) }
        let mine = c.filter { $0.suits(wanted) >= 2 }
        let ok = c.filter { $0.suits(wanted) > 0 }
        c = !mine.isEmpty ? mine : (!ok.isEmpty ? ok : c)
        // (a film under 700 MB in Full HD, or an episode under 150 MB, is usually a poor copy)
        let floor: Int64 = episode ? 150_000_000 : 700_000_000
        let tiers: [(Stream) -> Bool] = [
            { $0.quality == "1080p" }, { $0.quality == "720p" }, { $0.quality != "4K" }, { _ in true },
        ]
        for t in tiers {
            let here = c.filter(t)
            guard !here.isEmpty else { continue }
            let sized = here.filter { ($0.bytes ?? 0) > 0 }
            let fair = sized.filter { $0.quality != "1080p" || ($0.bytes ?? 0) >= floor }
            let pool = !fair.isEmpty ? fair : (!sized.isEmpty ? sized : here)
            return pool.min { a, b in
                // plain colour first (HDR on a phone file isn't worth the size), then the smaller one
                ((a.hdr == nil ? 0 : 1), a.bytes ?? .max) < ((b.hdr == nil ? 0 : 1), b.bytes ?? .max)
            }
        }
        return nil
    }

    // MARK: starting, stopping

    /// Download a film or an episode. With no version given, couch picks (see `pick`).
    func start(_ m: MetaDetail, episode e: Episode? = nil, stream picked: Stream? = nil) async {
        let id = e?.id ?? m.id
        if let i = item(id), i.done || (!i.paused && i.failed == nil) {
            HUD.show(i.done ? "checkmark.circle.fill" : "arrow.down.circle", i.done ? "Already downloaded" : "Already downloading")
            return
        }
        var s = picked
        if s == nil {
            finding.insert(id)
            var all: [Stream] = []
            for await (_, r) in Sources.shared.streams(m.type, id) {
                if case .success(let l) = r { all += l }
            }
            finding.remove(id)
            s = Self.pick(all, for: id, episode: e != nil)
        }
        guard let s, let url = s.url.flatMap(URL.init(string:)) else {
            HUD.show("exclamationmark.triangle.fill", "Couldn't find a version to download")
            return
        }
        // room for it?
        if let need = s.bytes, let free = Self.free(), free < Int64(Double(need) * 1.1) {
            HUD.show("externaldrive.badge.exclamationmark", "Not enough space: it needs \(ByteCountFormatter.string(fromByteCount: need, countStyle: .file))")
            return
        }
        let it = Item(id: id, meta: m, episode: e, stream: s, added: .now, total: s.bytes ?? 0)
        items.removeAll { $0.id == id }
        items.insert(it, at: 0)
        save()
        begin(id, url: url, headers: s.behaviorHints?.proxyHeaders?.request)
        HUD.show("arrow.down.circle.fill", "Downloading \(e.map { "\(m.name) \($0.code)" } ?? m.name)")
    }

    private func begin(_ id: String, url: URL, headers: [String: String]?) {
        let t: URLSessionDownloadTask
        if let d = resumeData.removeValue(forKey: id) {
            t = session.downloadTask(withResumeData: d)
        } else {
            var r = URLRequest(url: url)
            for (k, v) in headers ?? [:] { r.setValue(v, forHTTPHeaderField: k) }
            t = session.downloadTask(with: r)
        }
        t.taskDescription = id
        t.resume()
        set(id) { $0.failed = nil; $0.paused = false }
    }

    private func task(_ id: String) async -> URLSessionDownloadTask? {
        await session.allTasks.first { $0.taskDescription == id } as? URLSessionDownloadTask
    }

    func pause(_ id: String) {
        Task {
            guard let t = await task(id) else { set(id) { $0.paused = true }; return }
            let d = await t.cancelByProducingResumeData()
            if let d { resumeData[id] = d }
            set(id) { $0.paused = true }
        }
    }

    /// carry on (or try again: a link that ran out gets a fresh one of the same version)
    func resume(_ id: String) {
        guard let i = item(id) else { return }
        if resumeData[id] != nil, let u = i.stream.url.flatMap(URL.init(string:)) {
            begin(id, url: u, headers: i.stream.behaviorHints?.proxyHeaders?.request)
            return
        }
        Task {
            // (the same release again, else couch's pick)
            var all: [Stream] = []
            for await (_, r) in Sources.shared.streams(i.meta.type, id) {
                if case .success(let l) = r { all += l }
            }
            let same = all.first { $0.behaviorHints?.filename != nil && $0.behaviorHints?.filename == i.stream.behaviorHints?.filename }
            guard let s = same ?? Self.pick(all, for: id, episode: i.episode != nil), let u = s.url.flatMap(URL.init(string:)) else {
                set(id) { $0.failed = "Not available right now" }
                return
            }
            set(id) { $0.stream = s; $0.got = 0; $0.total = s.bytes ?? 0 }
            begin(id, url: u, headers: s.behaviorHints?.proxyHeaders?.request)
        }
    }

    func remove(_ id: String) {
        Task { await task(id)?.cancel() }
        resumeData[id] = nil
        if let f = item(id)?.file { try? FileManager.default.removeItem(at: Self.folder.appendingPathComponent(f)) }
        items.removeAll { $0.id == id }
        save()
    }

    func removeAll() {
        for i in items { remove(i.id) }
    }

    nonisolated static func free() -> Int64? {
        let v = try? folder.resourceValues(forKeys: [.volumeAvailableCapacityForImportantUsageKey])
        return v?.volumeAvailableCapacityForImportantUsage
    }
}

extension Downloads: URLSessionDownloadDelegate {
    nonisolated func urlSession(_ s: URLSession, downloadTask t: URLSessionDownloadTask, didWriteData _: Int64, totalBytesWritten got: Int64, totalBytesExpectedToWrite total: Int64) {
        guard let id = t.taskDescription else { return }
        Task { @MainActor in
            // (not every byte: the list is saved now and then)
            guard let i = self.items.firstIndex(where: { $0.id == id }) else { return }
            let was = self.items[i].got
            self.items[i].got = got
            if total > 0 { self.items[i].total = total }
            if got - was > 20_000_000 || was == 0 { self.save() }
        }
    }

    nonisolated func urlSession(_ s: URLSession, downloadTask t: URLSessionDownloadTask, didFinishDownloadingTo location: URL) {
        guard let id = t.taskDescription else { return }
        // (a page instead of a file: an error from the server, not the film)
        if let h = t.response as? HTTPURLResponse, !(200..<300).contains(h.statusCode) {
            Task { @MainActor in self.set(id) { $0.failed = "The source said no (\(h.statusCode))" } }
            return
        }
        let name0 = t.response?.suggestedFilename ?? ""
        let ext = { () -> String in
            let e = (name0 as NSString).pathExtension.lowercased()
            return ["mkv", "mp4", "m4v", "mov", "avi", "webm", "ts"].contains(e) ? e : "mkv"
        }()
        let safe = id.replacingOccurrences(of: "[^A-Za-z0-9_-]", with: "_", options: .regularExpression)
        let name = "\(safe).\(ext)"
        let dest = Downloads.folder.appendingPathComponent(name)
        try? FileManager.default.removeItem(at: dest)
        do {
            // (moved now: iOS deletes the temporary file once this returns)
            try FileManager.default.moveItem(at: location, to: dest)
            let size = (try? FileManager.default.attributesOfItem(atPath: dest.path)[.size] as? Int64) ?? 0
            Task { @MainActor in
                self.set(id) { $0.file = name; $0.failed = nil; if size > 0 { $0.total = size; $0.got = size } }
                if let i = self.item(id) { HUD.show("checkmark.circle.fill", "\(i.code.map { "\(i.title) \($0)" } ?? i.title) is downloaded") }
            }
        } catch {
            Task { @MainActor in self.set(id) { $0.failed = "Couldn't save it" } }
        }
    }

    nonisolated func urlSession(_ s: URLSession, task t: URLSessionTask, didCompleteWithError error: Error?) {
        guard let id = t.taskDescription, let error else { return }
        let e = error as NSError
        let data = e.userInfo[NSURLSessionDownloadTaskResumeData] as? Data
        // (paused on purpose: already handled)
        if e.code == NSURLErrorCancelled && data == nil { return }
        Task { @MainActor in
            if let data { self.resumeData[id] = data }
            guard self.item(id)?.paused != true else { return }
            self.set(id) { $0.failed = e.code == NSURLErrorNotConnectedToInternet ? "No internet" : "Stopped" }
        }
    }

    nonisolated func urlSessionDidFinishEvents(forBackgroundURLSession _: URLSession) {
        Task { @MainActor in
            self.wake?()
            self.wake = nil
        }
    }
}

extension Stream {
    /// how big the file is, in bytes (from the source's hint, else its text: "1.4 GB")
    var bytes: Int64? {
        if let b = behaviorHints?.videoSize, b > 0 { return b }
        guard let r = text.range(of: #"(\d+(?:[.,]\d+)?)\s?(GB|MB|GiB|MiB)"#, options: .regularExpression) else { return nil }
        let m = String(text[r])
        let num = Double(m.replacingOccurrences(of: ",", with: ".").replacingOccurrences(of: "[^0-9.]", with: "", options: .regularExpression)) ?? 0
        let g = m.uppercased().contains("G")
        return num > 0 ? Int64(num * (g ? 1_073_741_824 : 1_048_576)) : nil
    }
}
