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
}
