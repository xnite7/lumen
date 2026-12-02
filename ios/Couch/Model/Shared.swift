// Shared by the app and the widget extension: what the home-screen widgets
// show (written by the app into the App Group), and the Live Activity's shape.

import AppIntents
import Foundation
#if canImport(ActivityKit)
import ActivityKit
#endif

enum Shared {
    static let group = "group.com.midnite.couch"
    static var defaults: UserDefaults { UserDefaults(suiteName: group) ?? .standard }
    static var folder: URL {
        FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: group)
            ?? FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
    }
}

/// One card on a widget: something to keep watching or a pick from your list.
struct WidgetItem: Codable, Hashable, Identifiable {
    var id: String          // imdb id (tt…) or tt…:season:episode
    var type: String        // movie | series
    var title: String
    var subtitle: String    // "S2 · E5" or the year
    var progress: Double    // 0…1, 0 when not started
    var imageFile: String?  // a downscaled backdrop saved in the App Group
}

/// The next watch party, for the widget that counts down to it.
struct WidgetParty: Codable, Hashable {
    var id: String
    var metaId: String
    var type: String
    var title: String
    var host: String
    var at: Date
    var going: Int
    var imageFile: String?
}

struct WidgetSnapshot: Codable {
    var pro: Bool
    var continueWatching: [WidgetItem]
    var myList: [WidgetItem]
    var updated: Date
    /// what's popular right now (from the couch server)
    var trending: [WidgetItem]?
    var party: WidgetParty?
    /// ids on My List (so a widget's "+" shows a tick for what's already there)
    var saved: [String]?

    static let empty = WidgetSnapshot(pro: false, continueWatching: [], myList: [], updated: .distantPast)

    static var url: URL { Shared.folder.appendingPathComponent("widgets.json") }
    static func load() -> WidgetSnapshot {
        guard let d = try? Data(contentsOf: url), let s = try? JSONDecoder().decode(WidgetSnapshot.self, from: d) else { return .empty }
        return s
    }
    func save() {
        if let d = try? JSONEncoder().encode(self) { try? d.write(to: Self.url, options: .atomic) }
    }
}

#if canImport(ActivityKit)
/// The "now playing" Live Activity (Dynamic Island + Lock Screen).
struct CouchActivityAttributes: ActivityAttributes {
    public struct ContentState: Codable, Hashable {
        var paused: Bool
        /// seconds into the video when this state was sampled
        var position: Double
        /// total length in seconds (0 while unknown)
        var duration: Double
        /// wall-clock time of the sample, so the widget runs the clock itself
        var sampledAt: Date
    }

    var title: String
    var subtitle: String
    /// hex colour from the artwork
    var tint: String
    /// the title's artwork, saved small in the App Group (a Live Activity can't fetch)
    var image: String?
    /// there's an episode after this one (the Live Activity offers "next")
    var hasNext: Bool?
    /// playing on another of your devices (a PC, a Mac): its name, id and kind.
    /// Then the card is a remote for it.
    var device: String?
    var deviceId: String?
    var deviceKind: String?
    /// what's playing there (to carry it over to this phone)
    var video: String?
    var metaId: String?
    var type: String?
}
#endif

/// A button on the Live Activity (Lock Screen and Dynamic Island): play or
/// pause, back or forward a few seconds, the next episode. It runs in the
/// app, which passes it to the player.
@available(iOS 17.0, *)
struct PlayerControlIntent: LiveActivityIntent {
    static var title: LocalizedStringResource = "Control playback"
    static var isDiscoverable = false

    @Parameter(title: "Action") var action: String
    @Parameter(title: "Seconds") var seconds: Int
    /// set when the card is about another device: the button goes to it
    @Parameter(title: "Device") var device: String

    init() {}
    init(_ action: String, seconds: Int = 0, device: String? = nil) {
        self.action = action
        self.seconds = seconds
        self.device = device ?? ""
    }

    @MainActor func perform() async throws -> some IntentResult {
        var info: [String: Any] = ["action": action]
        if action == "skip" { info["value"] = Double(seconds) }
        if device.isEmpty {
            NotificationCenter.default.post(name: .init("couch.player.control"), object: nil, userInfo: info)
        } else {
            info["device"] = device
            NotificationCenter.default.post(name: .init("couch.remote.control"), object: nil, userInfo: info)
        }
        return .result()
    }
}

/// "Play here" on the remote card: opens couch and carries on from where
/// the other device is.
@available(iOS 17.0, *)
struct PlayHereIntent: LiveActivityIntent {
    static var title: LocalizedStringResource = "Play on this iPhone"
    static var isDiscoverable = false
    static var openAppWhenRun = true

    @Parameter(title: "Device") var device: String

    init() {}
    init(device: String) { self.device = device }

    @MainActor func perform() async throws -> some IntentResult {
        NotificationCenter.default.post(name: .init("couch.remote.control"), object: nil, userInfo: ["action": "here", "device": device])
        return .result()
    }
}

// MARK: Siri, Shortcuts, the Action button, Control Center

/// Hands a "go here" to the app: it opens, and goes there (kept a moment in
/// the shared defaults in case the app wasn't running yet).
enum CouchGo {
    static let note = Notification.Name("couch.intent")
    static func send(_ link: String) {
        Shared.defaults.set(link, forKey: "intent.url")
        Shared.defaults.set(Date().timeIntervalSince1970, forKey: "intent.at")
        NotificationCenter.default.post(name: note, object: nil, userInfo: ["url": link])
    }
    /// what was asked for in the last half minute, once
    static func take() -> URL? {
        guard let link = Shared.defaults.string(forKey: "intent.url"), Date().timeIntervalSince1970 - Shared.defaults.double(forKey: "intent.at") < 30 else { return nil }
        Shared.defaults.removeObject(forKey: "intent.url")
        return URL(string: link)
    }
}

/// "Continue watching on couch": opens couch on what you were last watching, playing.
struct ContinueWatchingIntent: AppIntent {
    static var title: LocalizedStringResource = "Continue Watching"
    static var description = IntentDescription("Carries on with what you were last watching.")
    static var openAppWhenRun = true
    @MainActor func perform() async throws -> some IntentResult {
        CouchGo.send("couch://continue")
        return .result()
    }
}

struct OpenClipsIntent: AppIntent {
    static var title: LocalizedStringResource = "Open Clips"
    static var description = IntentDescription("Famous scenes to flick through.")
    static var openAppWhenRun = true
    @MainActor func perform() async throws -> some IntentResult {
        CouchGo.send("couch://tab/play")
        return .result()
    }
}

struct SearchCouchIntent: AppIntent {
    static var title: LocalizedStringResource = "Search couch"
    static var openAppWhenRun = true
    @MainActor func perform() async throws -> some IntentResult {
        CouchGo.send("couch://tab/search")
        return .result()
    }
}

/// Play or pause what your PC or Mac is playing (from Control Center or the
/// Lock Screen). Runs in the app, in the background, without opening it.
struct RemotePlayPauseIntent: AudioPlaybackIntent {
    static var title: LocalizedStringResource = "Play or Pause on My Computer"
    static var description = IntentDescription("Plays or pauses what couch is playing on your PC or Mac.")
    @MainActor func perform() async throws -> some IntentResult {
        NotificationCenter.default.post(name: .init("couch.remote.toggle"), object: nil)
        // (long enough for the app to reach the couch server before it's put back to sleep)
        try? await Task.sleep(for: .seconds(3))
        return .result()
    }
}

/// The widget's Play button: opens couch and plays that title.
struct PlayFromWidgetIntent: AppIntent {
    static var title: LocalizedStringResource = "Play"
    static var isDiscoverable = false
    static var openAppWhenRun = true
    @Parameter(title: "Title id") var id: String
    @Parameter(title: "Kind") var kind: String
    init() {}
    init(id: String, kind: String) {
        self.id = id
        self.kind = kind
    }
    @MainActor func perform() async throws -> some IntentResult {
        CouchGo.send("couch://watch/\(kind)/\(id)")
        return .result()
    }
}

/// The widget's "+" button: onto My List (or off it), without opening couch.
/// (Runs in the app, in the background: the list is the app's to change.)
struct SaveFromWidgetIntent: LiveActivityIntent {
    static var title: LocalizedStringResource = "Add to My List"
    static var isDiscoverable = false
    @Parameter(title: "Title id") var id: String
    @Parameter(title: "Kind") var kind: String
    @Parameter(title: "Name") var name: String
    init() {}
    init(id: String, kind: String, name: String) {
        self.id = id
        self.kind = kind
        self.name = name
    }
    @MainActor func perform() async throws -> some IntentResult {
        NotificationCenter.default.post(name: .init("couch.intent.save"), object: nil, userInfo: ["id": id, "kind": kind, "name": name])
        try? await Task.sleep(for: .seconds(1))
        return .result()
    }
}

/// A watch party counting down on the Lock Screen and in the Dynamic Island.
struct PartyAttributes: ActivityAttributes {
    struct ContentState: Codable, Hashable {
        var at: Date
        var going: Int
    }
    var partyId: String
    var title: String
    var host: String
    var metaId: String
    var type: String
    /// the title's picture, saved small in the shared folder (nil when the server started it: no picture then)
    var image: String?
}
