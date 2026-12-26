//! Lines in subtitles that nobody in the film says: an addon signing its name (">>OpenSubtitles v3+ v0.0.4"),
//! a site's advert, who synced them. The player leaves them out before they're drawn (so The Theatre's screen
//! and styled subtitles are clean too), and what couch draws itself goes through `clean`.
//!
//! The iPhone has the same list, in `ios/Couch/Player/SubtitleAds.swift`: change them together. It's read by
//! three kinds of regex (POSIX, JavaScript's, Rust's), so nothing clever: no \b, \d or look-ahead, and never
//! {1,40}: the player's JavaScript tries every way of doing that and the film stops; nor more
//! than nine brackets in one, or it's left out without a word. Capitals don't matter. In the player a new line is written \N.

/// Careful with these: a line somebody does say must never go.
pub const RULES: &[&str] = &[
    // sites and addons, by name
    r"open-?subtitles|opensubs|osdb\.link|addic7ed|podnapisi|subscene|subsource|subdl\.|yify|yts[ .-](mx|am|lt|ag|bz)|tvsubtitles|moviesubtitles|subtitlecat|explosiveskull|psarips|rarbg|galaxyrg|stremio|submaker|playships\.eu",
    // nothing but a name and its version
    r"^(\{[^}]*\})*[^a-z0-9{]*[a-z0-9][a-z0-9 .+_-]+ v[0-9]+\.[0-9]+\.[0-9]+[^a-z0-9]*$",
    // "Synced and corrected by ..."
    r"^(\{[^}]*\})*[^a-z{]*(subtitles?|subs|synced|sync|synchroni[sz]ed|re-?synced|re-?sync)(( ?[,&+/] ?| and )(subtitles?|synced|sync|re-?synced|re-?sync|corrected|corrections?|improved|edited|encoded|ripped|extracted))*( ?:| by[ :]| by\\N| by$)",
    r"^(\{[^}]*\})*[^a-z{]*(corrected|corrections?|improved|edited|encoded|ripped|extracted)( ?[,&+/] ?| and )(synced|sync|synchroni[sz]ed|re-?synced|re-?sync|corrected|corrections?|subtitles?)( ?:| by[ :]| by\\N| by$)",
    // adverts
    r"advertise your product or brand|become (a )?vip member|remove all ads|rate this subtitle|choose the best subtitles|subtitles for any video|movies and series for free|watch any video online with|https?://",
];

/// Tells the player about them. (Windows' has JavaScript's regex, a Mac's the ordinary one)
pub fn tell(mpv: &libmpv2::Mpv) {
    for r in RULES {
        let kind = if cfg!(windows) { "sub-filter-jsre" } else { "sub-filter-regex" };
        if let Err(e) = mpv.command("change-list", &[kind, "append", r]) {
            log::warn!("subtitles: {kind} isn't there ({e})");
            return;
        }
    }
}

fn is_one(line: &str) -> bool {
    static ALL: once_cell::sync::Lazy<Vec<regex::Regex>> =
        once_cell::sync::Lazy::new(|| RULES.iter().map(|r| regex::RegexBuilder::new(r).case_insensitive(true).build().expect("a rule for subtitles")).collect());
    ALL.iter().any(|r| r.is_match(line))
}

/// What's left of what's on screen, without them
pub fn clean(text: &str) -> String {
    let mut out: Vec<&str> = vec![];
    let mut name = false;
    for l in text.lines() {
        let was = std::mem::take(&mut name);
        let t = l.trim();
        if is_one(t) {
            // ("Subtitles by", and whoever it was on the next line)
            name = t.to_lowercase().trim_end_matches(|c: char| !c.is_alphanumeric()).ends_with(" by");
            // ("Downloaded from", and the site on this one)
            if out.last().is_some_and(|p| [" from", " at", " by", ":"].iter().any(|e| p.trim_end().to_lowercase().ends_with(e))) {
                out.pop();
            }
        } else if !was {
            out.push(l);
        }
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_nobody_says_goes() {
        for s in [
            ">>OpenSubtitles v3+ v0.0.4",
            "OpenSubtitles v3+ v0.0.4",
            "SubMaker v1.4.62",
            "[ Some Addon v2.10.3 ]",
            "Advertise your product or brand here\ncontact www.OpenSubtitles.org today",
            "Support us and become VIP member\nto remove all ads from www.OpenSubtitles.org",
            "Please rate this subtitle at www.osdb.link/8abc2\nHelp other users to choose the best subtitles",
            "-= www.OpenSubtitles.org =-",
            "Do you want subtitles for any video?\n-=[ ai.OpenSubtitles.com ]=-",
            "Watch Online Movies and Series for FREE\nwww.osdb.link/lm",
            "- Synced and corrected by chamallow -\n-- for www.addic7ed.com --",
            "Sync & corrections by honeybunny",
            "Corrected & Synced by Bakugan",
            "Subtitles by explosiveskull",
            "Subtitles by\nsomebody called Kev",
            "Resync: Xenzai[NEF]",
            "Downloaded from\nYTS.MX",
            "Official YIFY movies site:\nYTS.MX",
            "http://hiqve.com/",
        ] {
            assert_eq!(clean(s), "", "{s:?}");
        }
    }

    #[test]
    fn what_somebody_says_stays() {
        for s in [
            "Where are the subs?",
            "Subs were sunk by the Germans.",
            "The subs. By morning they'll be here.",
            "corrected by the end of the week.",
            "Edited by a monkey, was it?",
            "It's in sync. By Friday it won't be.",
            "The message was encoded by hand.",
            "I bought it on Amazon.com.",
            "Go to www.moviepoopshoot.com.",
            "He's got a V8. It does 2.5 to the gallon.",
            "Version 2.0 is better.",
            "Open the subtitles file.",
            "Rate this pie.",
            "Become a member today!",
            "- Who's there?\n- Me.",
            "TRANSLATED BY MONKS, 1204",
            "v for vendetta",
            "Drive on 1.2.3!",
            "ترجمة: سلطان",
        ] {
            assert_eq!(clean(s), s);
        }
        // both at once: only what's said is left
        assert_eq!(clean(">>OpenSubtitles v3+ v0.0.4\nGood morning."), "Good morning.");
    }

    /// (each {1,40} is forty maybes to the player's JavaScript: it hung on an ordinary line. And it only has room for
    /// ten brackets, the whole thing being one)
    #[test]
    fn nothing_that_hangs_the_player() {
        let counted = regex::Regex::new(r"\{[0-9]").unwrap();
        for r in RULES {
            assert!(!counted.is_match(r), "{r}");
            assert!(r.matches('(').count() < 10, "{r}");
        }
    }

    #[test]
    fn the_iphone_has_the_same_list() {
        let f = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ios/Couch/Player/SubtitleAds.swift");
        let Ok(t) = std::fs::read_to_string(f) else { return };
        for r in RULES {
            assert!(t.contains(&format!("#\"{r}\"#")), "not on the iPhone: {r}");
        }
    }
}
