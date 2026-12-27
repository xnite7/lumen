import Foundation

/// Lines in subtitles that nobody in the film says: an addon signing its name (">>OpenSubtitles v3+ v0.0.4"),
/// a site's advert, who synced them. The player leaves the whole line out, before it's drawn.
/// The computer has the same list, in `src-tauri/src/player/subads.rs` (with its tests): change them together.
enum SubtitleAds {
    static let rules = [
        // sites and addons, by name
        #"open-?subtitles|opensubs|osdb\.link|addic7ed|podnapisi|subscene|subsource|subdl\.|yify|yts[ .-](mx|am|lt|ag|bz)|tvsubtitles|moviesubtitles|subtitlecat|explosiveskull|psarips|rarbg|galaxyrg|stremio|submaker|playships\.eu"#,
        // nothing but a name and its version
        #"^(\{[^}]*\})*[^a-z0-9{]*[a-z0-9][a-z0-9 .+_-]+ v[0-9]+\.[0-9]+\.[0-9]+[^a-z0-9]*$"#,
        // "Synced and corrected by ..."
        #"^(\{[^}]*\})*[^a-z{]*(subtitles?|subs|synced|sync|synchroni[sz]ed|re-?synced|re-?sync)(( ?[,&+/] ?| and )(subtitles?|synced|sync|re-?synced|re-?sync|corrected|corrections?|improved|edited|encoded|ripped|extracted))*( ?:| by[ :]| by\\N| by$)"#,
        #"^(\{[^}]*\})*[^a-z{]*(corrected|corrections?|improved|edited|encoded|ripped|extracted)( ?[,&+/] ?| and )(synced|sync|synchroni[sz]ed|re-?synced|re-?sync|corrected|corrections?|subtitles?)( ?:| by[ :]| by\\N| by$)"#,
        // adverts
        #"advertise your product or brand|become (a )?vip member|remove all ads|rate this subtitle|choose the best subtitles|subtitles for any video|movies and series for free|watch any video online with|https?://"#,
    ]

    private static let read = rules.compactMap { try? NSRegularExpression(pattern: $0, options: [.caseInsensitive]) }
    private static func isOne(_ line: String) -> Bool {
        let all = NSRange(line.startIndex..., in: line)
        return read.contains { $0.firstMatch(in: line, range: all) != nil }
    }

    /// What's left of what's on screen, without them
    static func clean(_ text: String) -> String {
        var out: [String] = []
        var name = false
        for l in text.components(separatedBy: "\n") {
            let was = name
            name = false
            let t = l.trimmingCharacters(in: .whitespaces)
            if isOne(t) {
                // ("Subtitles by", and whoever it was on the next line)
                var end = Substring(t.lowercased())
                while let c = end.last, !c.isLetter, !c.isNumber { end.removeLast() }
                name = end.hasSuffix(" by")
                // ("Downloaded from", and the site on this one)
                if let p = out.last?.trimmingCharacters(in: .whitespaces).lowercased(), [" from", " at", " by", ":"].contains(where: { p.hasSuffix($0) }) { out.removeLast() }
            } else if !was {
                out.append(l)
            }
        }
        return out.joined(separator: "\n")
    }
}
