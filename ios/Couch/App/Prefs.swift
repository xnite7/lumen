// The things you can set (Settings): kept in preferences, read where they matter.

import SwiftUI

enum Prefs {
    private static let d = UserDefaults.standard
    /// roll on to the next episode when one ends
    static var autoplayNext: Bool { d.object(forKey: "pref.autoplayNext") as? Bool ?? true }
    /// seconds the skip buttons jump (10, 15 or 30)
    static var skip: Int { [10, 15, 30].contains(d.integer(forKey: "pref.skip")) ? d.integer(forKey: "pref.skip") : 10 }
    /// preferred audio / subtitle language (ISO 639-2, "" = the phone's languages)
    static var audio: String { d.string(forKey: "pref.audio") ?? "" }
    static var subs: String { d.string(forKey: "pref.subs") ?? "" }
    static var subsOn: Bool { d.object(forKey: "pref.subsOn") as? Bool ?? true }
    /// scene previews behind the artwork (Pro)
    static var previews: Bool { d.object(forKey: "pref.previews") as? Bool ?? true }
    /// "any", "1080" or "720": the most a stream may be
    static var maxQuality: String { d.string(forKey: "pref.maxQuality") ?? "any" }
    /// the player is ready to float (Picture in Picture) from the first frame, so leaving the app floats it
    static var autoPip: Bool { d.object(forKey: "pref.autoPip") as? Bool ?? true }

    static let languages: [(String, String)] = [
        ("", "Phone's language"), ("eng", "English"), ("ara", "Arabic"), ("fre", "French"), ("spa", "Spanish"), ("ger", "German"),
        ("ita", "Italian"), ("por", "Portuguese"), ("rus", "Russian"), ("tur", "Turkish"), ("hin", "Hindi"), ("jpn", "Japanese"),
        ("kor", "Korean"), ("chi", "Chinese"),
    ]
}

/// The top of a screen with no bar behind it: content blurs and fades out
/// under the status bar and the title instead.
struct TopFade: ViewModifier {
    func body(content: Content) -> some View {
        content
            .toolbarBackground(.hidden, for: .navigationBar)
            .overlay(alignment: .top) { TopBlur() }
    }
}

struct TopBlur: View {
    var height: CGFloat = 56
    /// how far down it stays fully blurred before it fades out (nil: fading all the way, the light touch behind the clock)
    var hold: CGFloat? = nil
    var body: some View {
        Rectangle().fill(.ultraThinMaterial)
            .mask(LinearGradient(stops: hold.map { [.init(color: .black, location: 0), .init(color: .black, location: $0), .init(color: .clear, location: 1)] }
                                    ?? [.init(color: .black, location: 0), .init(color: .black.opacity(0.7), location: 0.5), .init(color: .clear, location: 1)],
                                 startPoint: .top, endPoint: .bottom))
            .frame(height: height)
            .ignoresSafeArea(edges: .top)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}

/// Behind the clock, the battery and the island on every screen: what
/// scrolls up there blurs and fades instead of running into them.
struct StatusBlur: View {
    var body: some View {
        GeometryReader { g in TopBlur(height: g.safeAreaInsets.top + 14) }
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}

extension View {
    func topFade() -> some View { modifier(TopFade()) }
}







