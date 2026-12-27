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

/// Fetches one of an addon's subtitles and reads it. The file it's in now (or its address, when it couldn't be had or
/// read and the player may do better), or None: there's nothing in it.
pub async fn look(client: &reqwest::Client, url: &str, dir: &std::path::Path, n: usize) -> Option<String> {
    let as_is = Some(url.to_string());
    if !url.starts_with("http") {
        return as_is;
    }
    let get = async {
        let r = client.get(url).timeout(std::time::Duration::from_secs(12)).send().await.ok()?.error_for_status().ok()?;
        if r.content_length().is_some_and(|n| n > 8 << 20) {
            return None;
        }
        r.bytes().await.ok()
    };
    let Some(file) = get.await else { return as_is };
    match worth_it(&file) {
        Some(false) => None,
        Some(true) => {
            let kind = if file.starts_with(b"WEBVTT") || file.starts_with(b"\xEF\xBB\xBFWEBVTT") { "vtt" } else if String::from_utf8_lossy(&file).contains("[Script Info]") { "ass" } else { "srt" };
            let to = dir.join(format!("{n}.{kind}"));
            match std::fs::write(&to, &file) {
                Ok(()) => Some(to.to_string_lossy().to_string()),
                Err(_) => as_is,
            }
        }
        None => as_is,
    }
}

/// Is there a film's worth of anything in this subtitle file? Some addons list files that only hold their own name,
/// up for the whole film, and call them "English". None: it's not a kind this can read, so let the player try.
pub fn worth_it(file: &[u8]) -> Option<bool> {
    let text = match file {
        [0xFF, 0xFE, r @ ..] => String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        [0xFE, 0xFF, r @ ..] => String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        r => String::from_utf8_lossy(r).into_owned(),
    };
    let secs = |t: &str| t.trim().split(':').try_fold(0f64, |n, p| p.replace(',', ".").trim().parse::<f64>().ok().map(|v| n * 60. + v));
    // (from, to, the words)
    let mut cues: Vec<(f64, f64, String)> = vec![];
    let mut open = false;
    for l in text.lines() {
        if let Some(d) = l.strip_prefix("Dialogue:") {
            let p: Vec<&str> = d.splitn(10, ',').collect();
            if let [_, a, b, .., words] = p[..] {
                cues.push((secs(a).unwrap_or(0.), secs(b).unwrap_or(0.), words.replace("\\N", "\n").replace("\\n", "\n")));
            }
        } else if let Some((a, b)) = l.split_once("-->") {
            let b = b.trim().split(' ').next().unwrap_or("");
            cues.push((secs(a).unwrap_or(0.), secs(b).unwrap_or(0.), String::new()));
            open = true;
        } else if l.trim().is_empty() {
            open = false;
        } else if let (true, Some(c)) = (open, cues.last_mut()) {
            c.2.push_str(l);
            c.2.push('\n');
        }
    }
    if cues.is_empty() {
        return None;
    }
    let (mut signed, mut said) = (false, std::collections::HashSet::new());
    for (a, b, words) in &cues {
        let mut deep = 0;
        let words: String = words.chars().filter(|c| { match c { '{' | '<' => deep += 1, '}' | '>' if deep > 0 => { deep -= 1; return false; } _ => {} } deep == 0 }).collect();
        let left = clean(&words);
        signed |= left.trim() != words.trim();
        // (nobody says one thing for ten minutes)
        if b - a < 600. && !left.trim().is_empty() {
            said.insert(left.trim().to_string());
        }
    }
    // (an addon's note to you, under its name, isn't a film either)
    Some(said.len() > if signed { 2 } else { 0 })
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

    #[test]
    fn a_file_with_only_a_name_in_it_isnt_english() {
        let name = ">>OpenSubtitles v3+ v0.0.4";
        let srt = |l: &[(&str, &str, &str)]| l.iter().enumerate().map(|(i, c)| format!("{}\r\n{} --> {}\r\n{}\r\n\r\n", i + 1, c.0, c.1, c.2)).collect::<String>();
        // the whole film long, or over and over, in any of the usual kinds
        assert_eq!(worth_it(srt(&[("00:00:00,000", "02:30:00,000", name)]).as_bytes()), Some(false));
        let often: Vec<(&str, &str, &str)> = (0..400).map(|_| ("00:10:00,000", "00:10:20,000", name)).collect();
        assert_eq!(worth_it(srt(&often).as_bytes()), Some(false));
        assert_eq!(worth_it(format!("WEBVTT\n\n00:00.000 --> 02:30:00.000 line:90%\n<c.y>{name}</c>\n").as_bytes()), Some(false));
        assert_eq!(worth_it(format!("[Script Info]\n\n[Events]\nDialogue: 0,0:00:00.00,2:30:00.00,Default,,0,0,0,,{{\\an2}}{name}\n").as_bytes()), Some(false));
        let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain(srt(&[("00:00:00,000", "02:30:00,000", name)]).encode_utf16().flat_map(|c| c.to_le_bytes())).collect();
        assert_eq!(worth_it(&utf16), Some(false));
        // with a note under it
        assert_eq!(worth_it(srt(&[("00:00:00,000", "00:00:10,000", name), ("00:00:10,000", "00:00:20,000", "Try again later")]).as_bytes()), Some(false));
        assert_eq!(worth_it(srt(&[("00:00:00,000", "02:00:00,000", "No subtitles found for this film")]).as_bytes()), Some(false));
        assert_eq!(worth_it(srt(&[("00:00:01,000", "00:00:02,000", "")]).as_bytes()), Some(false));
        // real ones stay, signed or not, and so do the few lines of a film that's mostly in your language
        assert_eq!(worth_it(srt(&[("00:00:00,000", "00:00:10,000", name), ("00:00:12,000", "00:00:14,000", "Hello."), ("00:00:15,000", "00:00:16,000", "Who's there?"), ("00:01:00,000", "00:01:02,000", "Me.")]).as_bytes()), Some(true));
        assert_eq!(worth_it(srt(&[("00:40:00,000", "00:40:03,000", "- Where is he?\r\n- Gone.")]).as_bytes()), Some(true));
        assert_eq!(worth_it(b"[Script Info]\n[Events]\nDialogue: 0,0:00:01.00,0:00:03.00,Default,,0,0,0,,Well, well, well.\\NIt's you.\n"), Some(true));
        assert_eq!(worth_it(srt(&[("00:00:01,000", "00:00:02,000", "مرحبا")]).as_bytes()), Some(true));
        // not something it can read: up to the player
        assert_eq!(worth_it(b"{100}{150}Hello there"), None);
        assert_eq!(worth_it(b"<html>429</html>"), None);
        assert_eq!(worth_it(b""), None);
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
