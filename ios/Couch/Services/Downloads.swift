// Downloads: films and episodes kept on the phone, to watch with no internet.
//
// A tap picks the version itself: your language, Full HD (else HD), plain
// colour over HDR, and the smallest file of those that isn't suspiciously
// small. Holding lets you choose from the list. Downloads carry on in the
// background (a background URLSession, two at a time), a stopped one carries
// on from where it was even after couch was closed, and the player plays the
// file when it's there.

import Foundation
import Observation
import os
import UIKit
import UserNotifications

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
        /// how big it should be, as its source said (a file far smaller isn't the film)
        var expected: Int64?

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

    /// when each download last said how far it is (it says so many times a second; the screen needs two)
    @ObservationIgnored private let said = OSAllocatedUnfairLock(initialState: [Int: Date]())
    /// how much of each was in when the list was last written down
    @ObservationIgnored private var written: [String: Int64] = [:]

    private static let sessionId = "com.midnite.couch.downloads"
    /// handed over by iOS when it woke couch for finished downloads
    @ObservationIgnored var wake: (() -> Void)? {
        // (woken again before the last lot was finished with: iOS still wants its answer for that one)
        willSet { if newValue != nil { wake?() } }
    }
    @ObservationIgnored nonisolated(unsafe) private var session: URLSession!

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
        // (a season is a lot of files: two at a time, the rest wait their turn)
        c.httpMaximumConnectionsPerHost = 2
        session = URLSession(configuration: c, delegate: self, delegateQueue: nil)
        // (what's still going from last time, kept on)
        session.getAllTasks { tasks in
            let live = Set(tasks.compactMap(\.taskDescription))
            Task { @MainActor in
                // (couch was closed on them: they pick themselves up again)
                for i in self.items where !i.done && !i.paused && i.failed == nil && !live.contains(i.id) {
                    self.resume(i.id)
                }
            }
        }
    }

    /// (a season's worth of episodes is a big list: written in order, off the main thread)
    private static let writer = DispatchQueue(label: "couch.downloads.save", qos: .utility)
    private func save() {
        let now = items
        Self.writer.async {
            if let d = try? JSONEncoder().encode(now) { try? d.write(to: Self.listFile, options: .atomic) }
        }
    }
    nonisolated private static func safe(_ id: String) -> String { id.replacingOccurrences(of: "[^A-Za-z0-9_-]", with: "_", options: .regularExpression) }

    /// What a stopped download needs to carry on: kept in a file, so closing couch doesn't lose it.
    nonisolated private static func resumeFile(_ id: String) -> URL { folder.appendingPathComponent(safe(id) + ".resume") }
    nonisolated private static func keep(_ d: Data, _ id: String) { try? d.write(to: resumeFile(id), options: .atomic) }
    nonisolated private static func resumeData(_ id: String) -> Data? { try? Data(contentsOf: resumeFile(id)) }
    nonisolated private static func dropResume(_ id: String) { try? FileManager.default.removeItem(at: resumeFile(id)) }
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
    static func pick(_ all: [Stream], for id: String, episode: Bool, like: Stream? = nil) -> Stream? {
        let wanted = Sources.wantedAudio
        var c = all.filter { $0.isFile && !$0.wrongEpisode(for: id) }
        let mine = c.filter { $0.suits(wanted) >= 2 }
        let ok = c.filter { $0.suits(wanted) > 0 }
        c = Dubs.without(!mine.isEmpty ? mine : (!ok.isEmpty ? ok : c))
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
            // (the rest of a season comes from the same release: same picture and sound all the way through)
            if let g = like?.behaviorHints?.bingeGroup, let m = pool.first(where: { $0.behaviorHints?.bingeGroup == g }) { return m }
            return pool.min { a, b in
                // plain colour first (HDR on a phone file isn't worth the size), then the smaller one
                ((a.hdr == nil ? 0 : 1), a.bytes ?? .max) < ((b.hdr == nil ? 0 : 1), b.bytes ?? .max)
            }
        }
        return nil
    }

    // MARK: starting, stopping

    /// Download a film or an episode. With no version given, couch picks (see `pick`).
    /// `quiet`: one of many (a season), so it says nothing itself. Returns what it's getting.
    @discardableResult
    func start(_ m: MetaDetail, episode e: Episode? = nil, stream picked: Stream? = nil, like: Stream? = nil, quiet: Bool = false) async -> Stream? {
        let id = e?.id ?? m.id
        // (a second tap while it's still looking)
        guard !finding.contains(id) else { return nil }
        if let i = item(id), i.done || (!i.paused && i.failed == nil) {
            if !quiet { HUD.show(i.done ? "checkmark.circle.fill" : "arrow.down.circle", i.done ? "Already downloaded" : "Already downloading") }
            return i.stream
        }
        var s = picked
        if s == nil {
            finding.insert(id)
            let all = await Self.versions(m.type, id)
            finding.remove(id)
            s = Self.pick(all, for: id, episode: e != nil, like: like)
        }
        guard let s, s.isFile, let url = s.url.flatMap(URL.init(string:)) else {
            if !quiet { HUD.show("exclamationmark.triangle.fill", NetPath.offline ? "You're offline" : picked == nil ? "Couldn't find a version to download" : "That version can only be streamed") }
            return nil
        }
        // room for it, on top of what's still coming in?
        if let need = s.bytes, let free = Self.free(), free - coming < Int64(Double(need) * 1.1) {
            HUD.show("externaldrive.badge.exclamationmark", "Not enough space: it needs \(ByteCountFormatter.string(fromByteCount: need, countStyle: .file))")
            return nil
        }
        let it = Item(id: id, meta: m, episode: e, stream: s, added: .now, total: s.bytes ?? 0, expected: s.bytes)
        Self.dropResume(id)
        written[id] = nil
        items.removeAll { $0.id == id }
        items.insert(it, at: 0)
        save()
        begin(id, url: url, headers: s.behaviorHints?.proxyHeaders?.request)
        if !quiet {
            let what = e.map { "\(m.name) \($0.code)" } ?? m.name
            HUD.show("arrow.down.circle.fill", waitingForWifi ? "\(what) downloads on Wi‑Fi" : "Downloading \(what)")
        }
        return s
    }

    /// Every version your sources have.
    private static func versions(_ type: Kind, _ id: String) async -> [Stream] {
        #if DEBUG
        if let drilled { return [drilled] }
        #endif
        var all: [Stream] = []
        for await (_, r) in Sources.shared.streams(type, id) {
            if case .success(let l) = r { all += l }
        }
        return all
    }

    /// what's still to arrive, in bytes
    private var coming: Int64 { items.filter { !$0.done && $0.failed == nil }.reduce(0) { $0 + max(0, $1.total - $1.got) } }
    /// on mobile data, with downloads set to Wi-Fi only
    var waitingForWifi: Bool { Prefs.downloadsWifi && NetPath.expensive }

    /// The episodes of a season a "download season" would get: out, not watched, not here yet.
    func missing(_ m: MetaDetail, season: Int) -> [Episode] {
        m.episodes(season).filter { $0.isOut && !Library.shared.isWatched($0.id) && item($0.id) == nil }
    }

    /// The rest of a season, one release all the way through where it can.
    func start(_ m: MetaDetail, season: Int) async {
        let list = missing(m, season: season)
        guard !list.isEmpty, !seasons.contains("\(m.id):\(season)") else { return }
        seasons.insert("\(m.id):\(season)")
        defer { seasons.remove("\(m.id):\(season)") }
        HUD.show("arrow.down.circle.fill", "Getting \(list.count) episode\(list.count == 1 ? "" : "s")\(waitingForWifi ? " on Wi‑Fi" : "")")
        var like: Stream? = items.first { $0.meta.id == m.id }?.stream
        var got = 0
        for e in list {
            guard let s = await start(m, episode: e, like: like, quiet: true) else {
                // (out of room, or gone offline: the rest wouldn't go either)
                if NetPath.offline || (Self.free() ?? .max) - coming < 500_000_000 { break }
                continue
            }
            like = like ?? s
            got += 1
        }
        if got < list.count { HUD.show("exclamationmark.triangle.fill", got == 0 ? "Couldn't find them to download" : "Got \(got) of \(list.count), the rest aren't available") }
    }
    /// seasons being gathered ("tt…:2")
    private(set) var seasons: Set<String> = []

    /// Smart downloads: done with a downloaded episode, it makes room for the next one.
    func finished(_ m: MetaDetail, _ e: Episode) {
        guard Prefs.smartDownloads, let i = item(e.id), i.done else { return }
        remove(e.id)
        if let n = m.after(e.id), n.isOut, item(n.id) == nil { Task { await start(m, episode: n, like: i.stream, quiet: true) } }
    }

    private func begin(_ id: String, url: URL, headers: [String: String]?) {
        // (iOS closes the app, rather than saying no, when it can't use what a stopped download left behind,
        // or an address it doesn't like: caught here, and it starts again from the beginning)
        var t: URLSessionDownloadTask?
        if let d = Self.resumeData(id) {
            Self.dropResume(id)
            if let why = CouchSafely({ t = self.session.downloadTask(withResumeData: d) }) {
                NSLog("couch: a stopped download couldn't carry on: %@", why)
                t = nil
                set(id) { $0.got = 0 }
            }
        }
        if t == nil, ["http", "https"].contains(url.scheme?.lowercased() ?? "") {
            var r = URLRequest(url: url)
            r.allowsExpensiveNetworkAccess = !Prefs.downloadsWifi
            for (k, v) in headers ?? [:] { r.setValue(v, forHTTPHeaderField: k) }
            if let why = CouchSafely({ t = self.session.downloadTask(with: r) }) {
                NSLog("couch: a download couldn't start: %@", why)
                t = nil
            }
        }
        guard let t else {
            set(id) { $0.failed = "Couldn't start it"; $0.paused = false }
            return
        }
        t.taskDescription = id
        t.resume()
        set(id) { $0.failed = nil; $0.paused = false }
    }

    private func task(_ id: String) async -> URLSessionDownloadTask? {
        await session.allTasks.first { $0.taskDescription == id } as? URLSessionDownloadTask
    }

    func pause(_ id: String) {
        // (marked first: stopping it also reports it as "stopped", which mustn't look like a failure)
        set(id) { $0.paused = true }
        Task {
            guard let t = await task(id) else { return }
            if let d = await t.cancelByProducingResumeData() { Self.keep(d, id) }
        }
    }

    /// carry on (or try again: a link that ran out gets a fresh one of the same version)
    func resume(_ id: String) {
        guard let i = item(id) else { return }
        if Self.resumeData(id) != nil, let u = i.stream.url.flatMap(URL.init(string:)) {
            begin(id, url: u, headers: i.stream.behaviorHints?.proxyHeaders?.request)
            return
        }
        Task {
            guard !finding.contains(id) else { return }
            finding.insert(id)
            // (the same release again, else couch's pick)
            let all = await Self.versions(i.meta.type, id)
            finding.remove(id)
            // (deleted, or started, while it looked)
            guard let now = item(id), !now.done else { return }
            let same = all.first { $0.behaviorHints?.filename != nil && $0.behaviorHints?.filename == i.stream.behaviorHints?.filename }
            guard let s = same ?? Self.pick(all, for: id, episode: i.episode != nil), let u = s.url.flatMap(URL.init(string:)) else {
                set(id) { $0.failed = NetPath.offline ? "No internet" : "Not available right now" }
                return
            }
            set(id) { $0.stream = s; $0.got = 0; $0.total = s.bytes ?? 0; $0.expected = s.bytes }
            begin(id, url: u, headers: s.behaviorHints?.proxyHeaders?.request)
        }
    }

    func remove(_ id: String) {
        Task { await task(id)?.cancel() }
        Self.dropResume(id)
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
        // (every download button on screen follows this: twice a second is plenty)
        let n = t.taskIdentifier
        guard said.withLock({ l in
            if let d = l[n], -d.timeIntervalSinceNow < 0.5 { return false }
            l[n] = Date()
            return true
        }) else { return }
        Task { @MainActor in
            guard let i = self.items.firstIndex(where: { $0.id == id }), !self.items[i].done else { return }
            self.items[i].got = got
            if total > 0 { self.items[i].total = total }
            // (the list itself is written down now and then)
            if got - (self.written[id] ?? 0) > 50_000_000 || self.written[id] == nil {
                self.written[id] = got
                self.save()
            }
        }
    }

    nonisolated func urlSession(_ s: URLSession, downloadTask t: URLSessionDownloadTask, didFinishDownloadingTo location: URL) {
        guard let id = t.taskDescription else { return }
        // (a page instead of a file: an error from the server, not the film)
        if let h = t.response as? HTTPURLResponse, !(200..<300).contains(h.statusCode) {
            Task { @MainActor in self.set(id) { $0.failed = "The source said no (\(h.statusCode))" } }
            return
        }
        let kind = (t.response?.mimeType ?? "").lowercased()
        let came = (try? FileManager.default.attributesOfItem(atPath: location.path)[.size] as? Int64) ?? 0
        // (a web page, a playlist, or the short "not ready yet" clip some sources send in place of the film)
        if kind.hasPrefix("text/") || kind.contains("json") || kind.contains("mpegurl") || came < 8_000_000 {
            Task { @MainActor in self.set(id) { $0.failed = "The source isn't ready with it" } }
            return
        }
        let name0 = t.response?.suggestedFilename ?? ""
        let ext = { () -> String in
            let e = (name0 as NSString).pathExtension.lowercased()
            return ["mkv", "mp4", "m4v", "mov", "avi", "webm", "ts"].contains(e) ? e : "mkv"
        }()
        let name = "\(Self.safe(id)).\(ext)"
        let dest = Downloads.folder.appendingPathComponent(name)
        try? FileManager.default.removeItem(at: dest)
        do {
            // (moved now: iOS deletes the temporary file once this returns)
            try FileManager.default.moveItem(at: location, to: dest)
            let size = (try? FileManager.default.attributesOfItem(atPath: dest.path)[.size] as? Int64) ?? 0
            Task { @MainActor in
                // (deleted just as it finished: the file goes too)
                guard let i = self.item(id) else { try? FileManager.default.removeItem(at: dest); return }
                if let e = i.expected, size < e / 4 {
                    try? FileManager.default.removeItem(at: dest)
                    self.set(id) { $0.failed = "The source isn't ready with it"; $0.got = 0 }
                    return
                }
                self.set(id) { $0.file = name; $0.failed = nil; $0.paused = false; if size > 0 { $0.total = size; $0.got = size } }
                self.tell(i.code.map { "\(i.title) \($0)" } ?? i.title, id)
            }
        } catch {
            Task { @MainActor in self.set(id) { $0.failed = "Couldn't save it" } }
        }
    }

    nonisolated func urlSession(_ s: URLSession, task t: URLSessionTask, didCompleteWithError error: Error?) {
        let n = t.taskIdentifier
        said.withLock { $0[n] = nil }
        guard let id = t.taskDescription, let error else { return }
        let e = error as NSError
        let data = e.userInfo[NSURLSessionDownloadTaskResumeData] as? Data
        // (paused on purpose: already handled)
        if e.code == NSURLErrorCancelled && data == nil { return }
        if let data { Self.keep(data, id) }
        Task { @MainActor in
            guard self.item(id) != nil else { Self.dropResume(id); return }
            guard self.item(id)?.paused != true else { return }
            self.set(id) { $0.failed = e.code == NSURLErrorNotConnectedToInternet ? "No internet" : "Stopped" }
        }
    }

    /// It's here: a word on screen, or a notification when couch isn't open.
    @MainActor private func tell(_ what: String, _ id: String) {
        guard UIApplication.shared.applicationState != .active else {
            HUD.show("checkmark.circle.fill", "\(what) is downloaded")
            return
        }
        let n = UNMutableNotificationContent()
        n.title = what
        n.body = "Downloaded. It plays with no internet."
        UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: "download:\(id)", content: n, trigger: nil))
    }

    nonisolated func urlSessionDidFinishEvents(forBackgroundURLSession _: URLSession) {
        Task { @MainActor in
            self.wake?()
            self.wake = nil
        }
    }
}

extension Stream {
    /// one file that can be kept (a playlist of little pieces can't)
    var isFile: Bool { playable && !(url ?? "").lowercased().contains(".m3u8") }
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

#if DEBUG
/// (the drill: what every episode is found as)
@MainActor private var drilled: Stream?

extension Downloads {
    /// `-drill`, for the runs on GitHub's Macs: films coming in, then a show on top, stopped and carried on, once
    /// with what was left behind spoiled. Each step says itself in the log, so the last one there is where it broke.
    func drill() async {
        func say(_ t: String) { NSLog("COUCH-DRILL %@", t) }
        func rest(_ s: Double) async { try? await Task.sleep(for: .seconds(s)) }
        struct R: Decodable { let streams: [Stream] }
        removeAll()
        guard let film = try? await Cinemeta.shared.meta(.movie, "tt1254207"), let show = try? await Cinemeta.shared.meta(.series, "tt0903747"),
              let r = try? await Net.json(URL(string: "https://midnite.club/demo/stream/movie/tt1254207.json")!, as: R.self, fresh: true), let s = r.streams.first
        else { say("nothing to try it with"); return }
        await start(film, stream: s)
        say("film started")
        await rest(2)
        let eps = Array(show.episodes(1).prefix(6))
        for e in eps { await start(show, episode: e, stream: s, quiet: e.id != eps.first?.id) }
        say("\(eps.count) episodes started, \(items.count) in the list")
        await rest(4)
        // a storm of "this much is in"
        if let t = await session.allTasks.first as? URLSessionDownloadTask {
            let me = self, ses = session!
            await withTaskGroup(of: Void.self) { g in
                for k in 0..<8 { g.addTask { for n in 0..<2000 { me.urlSession(ses, downloadTask: t, didWriteData: 1, totalBytesWritten: Int64(k * 2000 + n), totalBytesExpectedToWrite: 61_878_609) } } }
            }
        }
        say("storm over")
        guard let a = eps.first?.id, let b = eps.dropFirst().first?.id else { return }
        pause(a); pause(b)
        await rest(3)
        say("paused, left behind: \(FileManager.default.fileExists(atPath: Self.leftover(a).path)) \(FileManager.default.fileExists(atPath: Self.leftover(b).path))")
        try? Data("not what it should be".utf8).write(to: Self.leftover(b))
        resume(a)
        say("carried on")
        resume(b)
        say("carried on from a spoiled one: \(item(b)?.failed ?? "fine")")
        await rest(8)
        // the whole of the next season, the way its button does it
        drilled = s
        await start(show, season: 2)
        say("a season: \(items.count) in the list")
        await rest(5)
        drilled = nil
        for i in items { say("\(i.id) \(i.done ? "done" : i.failed ?? "\(Int(i.fraction * 100))%")") }
        removeAll()
        await rest(1)
        say("all good")
    }
    static func leftover(_ id: String) -> URL { resumeFile(id) }
}
#endif
