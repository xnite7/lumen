// Siri, the Shortcuts app and the Action button: "Continue watching on
// couch", "Play something on couch" (Siri asks what), Clips, Search.

import AppIntents
import Foundation

/// "Play something on couch": finds the title by name and plays it.
struct PlayTitleIntent: AppIntent {
    static var title: LocalizedStringResource = "Play a Title"
    static var description = IntentDescription("Finds a movie or series by name and plays it on couch.")
    static var openAppWhenRun = true

    @Parameter(title: "Title", requestValueDialog: "What do you want to watch?")
    var name: String

    @MainActor func perform() async throws -> some IntentResult & ProvidesDialog {
        let hits = await Cinemeta.shared.search(name)
        let pick = hits.first { $0.name.compare(name, options: [.caseInsensitive, .diacriticInsensitive]) == .orderedSame } ?? hits.first
        guard let pick else { return .result(dialog: "couch couldn't find \(name).") }
        // its page opens; it plays if one of your sources has it
        Router.shared.handle(URL(string: "couch://title/\(pick.type.rawValue)/\(pick.id)")!)
        if let m = try? await Cinemeta.shared.meta(pick.type, pick.id) { await Playback.shared.play(m) }
        return .result(dialog: "Playing \(pick.name).")
    }
}

struct CouchShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(intent: ContinueWatchingIntent(),
                    phrases: ["Continue watching on \(.applicationName)", "Carry on watching on \(.applicationName)", "Resume \(.applicationName)"],
                    shortTitle: "Continue Watching", systemImageName: "play.fill")
        AppShortcut(intent: PlayTitleIntent(),
                    phrases: ["Play something on \(.applicationName)", "Play a movie on \(.applicationName)", "Watch something on \(.applicationName)"],
                    shortTitle: "Play a Title", systemImageName: "film")
        AppShortcut(intent: OpenClipsIntent(),
                    phrases: ["Open clips on \(.applicationName)", "Show me clips on \(.applicationName)"],
                    shortTitle: "Clips", systemImageName: "play.rectangle.on.rectangle.fill")
        AppShortcut(intent: SearchCouchIntent(),
                    phrases: ["Search \(.applicationName)"],
                    shortTitle: "Search", systemImageName: "magnifyingglass")
    }
}
