//! Where were we: back to a show after a while, a title's page says what the last few episodes you
//! saw were about. Only ones you've seen to the end; nothing about the one you're in, or past it.

use gpui::prelude::*;
use gpui::{div, px, AnyElement, FontWeight, ObjectFit, SharedString};
use crate::ui::img;
use serde_json::Value;

use crate::playback;
use crate::theme;

/// away this long before it says anything
const AWAY_MS: i64 = 14 * 86_400_000;

fn away(ms: i64) -> String {
    let days = ms / 86_400_000;
    match days {
        ..=27 => format!("{} weeks", (days / 7).max(2)),
        28..=59 => format!("{} weeks", days / 7),
        60..=364 => format!("{} months", (days / 30).max(2)),
        365..=729 => "over a year".into(),
        _ => format!("{} years", days / 365),
    }
}

/// How long it's been, and the last episodes seen (oldest first).
pub fn of(full: &Value, item: &Value, now: i64) -> Option<(String, Vec<Value>)> {
    if full["type"].as_str() != Some("series") {
        return None;
    }
    let st = &item["state"];
    let last = couch::library::parse_iso(st["lastWatched"].as_str()?);
    if last <= 0 || now - last < AWAY_MS {
        return None;
    }
    let eps: Vec<Value> = playback::ordered(full).into_iter().filter(|v| v["season"].as_i64().unwrap_or(0) > 0).cloned().collect();
    let seen: Vec<&str> = st["watchedIds"].as_array().into_iter().flatten().filter_map(|w| w.as_str()).collect();
    // where you are: the one you're in the middle of, or the first you haven't seen after what you have
    let at = |id: &str| eps.iter().position(|v| v["id"].as_str() == Some(id));
    let done = |v: &Value| v["id"].as_str().is_some_and(|i| seen.contains(&i));
    let here = st["video_id"].as_str().filter(|i| !seen.contains(i)).and_then(at).or_else(|| eps.iter().rposition(done).map(|i| i + 1))?;
    if here >= eps.len() {
        return None; // (seen it all: nothing to go back to)
    }
    let mut out: Vec<Value> = eps[..here].iter().rev().filter(|v| done(v) && words(v).is_some()).take(3).cloned().collect();
    if out.is_empty() {
        return None;
    }
    out.reverse();
    Some((away(now - last), out))
}

fn words(v: &Value) -> Option<&str> {
    v["overview"].as_str().or(v["description"].as_str()).map(str::trim).filter(|s| s.len() > 24)
}

pub fn view(away: &str, eps: &[Value], inner: f32) -> AnyElement {
    let gap = 28.;
    let w = (inner - 2. * 22. - gap * 2.) / 3.;
    div()
        .flex_none()
        .rounded(px(18.))
        .bg(theme::surface())
        .w(px(inner))
        .p(px(22.))
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(10.))
                .child(div().text_size(px(17.)).font_weight(FontWeight::BOLD).child("Where were we"))
                .child(div().text_size(px(14.)).text_color(theme::label2()).child(format!("It's been {away}"))),
        )
        .child(div().flex().gap(px(gap)).children(eps.iter().map(|v| {
            let still = v["thumbnail"].as_str().map(String::from);
            let at = format!("S{} E{}", v["season"].as_i64().unwrap_or(0), v["episode"].as_i64().or(v["number"].as_i64()).unwrap_or(0));
            div()
                .w(px(w))
                .flex_none()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .children(still.map(|u| div().flex_none().w(px(84.)).h(px(48.)).rounded(px(8.)).bg(theme::surface2()).child(img(u).size_full().rounded(px(8.)).object_fit(ObjectFit::Cover))))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(div().text_size(px(12.5)).text_color(theme::label3()).child(at))
                                .child(div().truncate().text_size(px(14.5)).line_height(px(20.)).font_weight(FontWeight::SEMIBOLD).child(playback::episode_name(v))),
                        ),
                )
                .child(div().id(SharedString::from(format!("recap-{}", v["id"].as_str().unwrap_or("")))).mt(px(11.)).text_size(px(13.5)).line_height(px(20.)).line_clamp(6).text_ellipsis().text_color(theme::white(0.82)).child(words(v).unwrap_or("").to_string()))
        })))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    fn show() -> Value {
        let eps: Vec<Value> = (1..=6).map(|e| json!({ "id": format!("tt1:1:{e}"), "season": 1, "episode": e, "overview": format!("Episode {e}: a long enough thing happens to everybody") })).collect();
        json!({ "type": "series", "videos": eps })
    }
    const DAY: i64 = 86_400_000;

    fn item(days: i64, now: i64, vid: &str, seen: &[&str]) -> Value {
        json!({ "state": { "lastWatched": couch::library::iso(now - days * DAY), "video_id": vid, "watchedIds": seen } })
    }

    #[test]
    fn only_what_youve_seen() {
        let now = 1_800_000_000_000;
        let ids = |r: Option<(String, Vec<Value>)>| r.map(|r| r.1.iter().map(|v| v["episode"].as_i64().unwrap()).collect::<Vec<_>>());
        let seen = ["tt1:1:1", "tt1:1:2", "tt1:1:3", "tt1:1:4"];
        // in the middle of the fifth: the three before it, not the fifth
        let r = super::of(&show(), &item(36, now, "tt1:1:5", &seen), now);
        assert_eq!(r.as_ref().unwrap().0, "5 weeks");
        assert_eq!(ids(r), Some(vec![2, 3, 4]));
        // the last one finished: that one too
        assert_eq!(ids(super::of(&show(), &item(20, now, "tt1:1:4", &seen), now)), Some(vec![2, 3, 4]));
        // back within two weeks, nothing seen to the end, all of it seen: nothing
        assert!(super::of(&show(), &item(9, now, "tt1:1:5", &seen), now).is_none());
        assert!(super::of(&show(), &item(40, now, "tt1:1:1", &[]), now).is_none());
        let all = ["tt1:1:1", "tt1:1:2", "tt1:1:3", "tt1:1:4", "tt1:1:5", "tt1:1:6"];
        assert!(super::of(&show(), &item(40, now, "tt1:1:6", &all), now).is_none());
        // gone back to an old one: only what comes before it
        assert_eq!(ids(super::of(&show(), &item(400, now, "tt1:1:3", &["tt1:1:1", "tt1:1:2", "tt1:1:5"]), now)), Some(vec![1, 2]));
    }
}
