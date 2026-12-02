// A Focus filter (Settings → Focus → a Focus → Focus Filters → couch): what
// couch should hold back while that Focus is on. Make a "Movie night"
// Focus and couch stops showing friend banners and keeps what you're
// watching to yourself until it's over.

import AppIntents
import Foundation

// (Every switch starts off: when a Focus ends, iOS runs the filter once more
// with everything at its starting value, and that's what lets go again.)
struct CouchFocusFilter: SetFocusFilterIntent {
    static var title: LocalizedStringResource = "couch"
    static var description: IntentDescription? = IntentDescription("Choose what couch holds back while this Focus is on.")

    @Parameter(title: "Hold friend requests", default: false)
    var friends: Bool
    @Parameter(title: "Hold \"a friend is watching\"", default: false)
    var watching: Bool
    @Parameter(title: "Hold watch party invitations", default: false)
    var parties: Bool
    @Parameter(title: "Keep what I'm watching to myself", default: false)
    var keepPrivate: Bool

    var displayRepresentation: DisplayRepresentation {
        let held = [friends ? "friend requests" : nil, watching ? "friends watching" : nil, parties ? "watch parties" : nil].compactMap { $0 }
        return DisplayRepresentation(title: "couch", subtitle: held.isEmpty ? (keepPrivate ? "Watching privately" : "Nothing held") : "Holds \(held.joined(separator: ", "))\(keepPrivate ? "; watching privately" : "")")
    }

    /// (iOS runs this when the Focus comes on with these choices, and again with everything off when it ends)
    @MainActor func perform() async throws -> some IntentResult {
        var held: Set<Notes.Kind> = []
        if friends { held.insert(.friends) }
        if watching { held.insert(.watching) }
        if parties { held.insert(.parties) }
        UserDefaults.standard.set(keepPrivate, forKey: "focus.private")
        await Notes.shared.hold(held)
        return .result()
    }
}
