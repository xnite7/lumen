//! A title's page: the billboard-style top (logo, facts, Play/Resume,
//! My List, Mark watched, the blurb), the episodes by season, the cast,
//! and more like it.
use crate::api::{self, sized, Meta};
use crate::playback;
use crate::theme;
use crate::ui::{bits, icon, poster, spring};
use crate::Nav;
use gpui::{div, prelude::*, px, Context, FontWeight, ObjectFit, ScrollHandle, SharedString, Window};
use crate::ui::img;
use std::sync::Arc;
use serde_json::{json, Value};

pub struct Detail {
    pub base: Meta,
    full: Option<Arc<Value>>,
    extra: Option<Value>,
    item: Option<Value>,
    season: Option<i64>,
    rating: Option<u8>,
    hover_star: u8,
    /// the novel it comes from (or novels), and which of them is open
    book: Option<Value>,
    book_at: usize,
    /// where the rating bar is on screen (left, width), for the mouse
    rate_box: std::rc::Rc<std::cell::Cell<(f32, f32)>>,
    /// the library change this page has caught up with
    lib_seen: u64,
    favs: Option<Vec<Value>>,
    /// the trailer's YouTube key (None: not looked up, Some(""): there isn't one)
    trailer: Option<String>,
    /// the trailer button: the page steps aside for it (when, on/off)
    theater: Option<(std::time::Instant, bool)>,
    /// the main studio: id, name, its logo (made white when it's too dark to read)
    studio: Option<(u64, String, Option<std::sync::Arc<gpui::Image>>, Option<String>)>,
    /// what the crew wrote about this title
    reviews: Vec<Value>,
    /// who left moments in it for you
    moments: Value,
    /// the "write a review" sheet
    writing: bool,
    review_text: gpui::Entity<crate::ui::input::TextInput>,
    scroll: ScrollHandle,
    /// more like this, with real (IMDb) ids so they get logos, clips, your marks
    recs: Option<Vec<Meta>>,
    recs_asked: bool,
    /// the title logo's colour (favourite, rating)
    tint: Option<gpui::Hsla>,
    /// when the rest of the page arrived (it eases in rather than popping)
    shown: Option<std::time::Instant>,
    /// holding Play: (press count, still down, it became a hold)
    hold: (u64, bool, bool),
    /// the streams to pick from (Some(None): still looking)
    picker: Option<Option<Vec<Value>>>,
    /// Episodes, More Like This or Cast (None: the first there is)
    part: Option<Part>,
}

type Studio = (u64, String, Option<std::sync::Arc<gpui::Image>>, Option<String>);

/// everything a title page shows, fetched together
#[derive(Clone)]
pub struct Loaded {
    full: Option<Arc<Value>>,
    extra: Option<Value>,
    item: Option<Value>,
    favs: Option<Vec<Value>>,
    rating: Option<u8>,
    studio: Option<Studio>,
    reviews: Vec<Value>,
    moments: Value,
}

/// bumped whenever My List / a list / watched changes, so an open title page re-reads its state
static LIB_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn library_changed() {
    LIB_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}
thread_local! {
    /// a trailer is filling the page (the top bar steps away)
    static THEATER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static OUT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
pub fn theater_on() -> bool {
    THEATER.with(|t| t.get())
}
/// out of the trailer, back to the page
pub fn leave_theater() {
    OUT.with(|t| t.set(true));
}
pub fn lib_gen() -> u64 {
    LIB_GEN.load(std::sync::atomic::Ordering::Relaxed)
}

thread_local! {
    static LOADED: std::cell::RefCell<std::collections::HashMap<String, Loaded>> = std::cell::RefCell::new(std::collections::HashMap::new());
    static FETCHING: std::cell::RefCell<std::collections::HashSet<String>> = std::cell::RefCell::new(std::collections::HashSet::new());
}

/// Start fetching a title's page (on hovering its card) so opening it is instant.
pub fn prefetch(m: &Meta, cx: &mut gpui::App) {
    let id = m.id.clone();
    if id.is_empty() || LOADED.with(|c| c.borrow().contains_key(&id)) || !FETCHING.with(|f| f.borrow_mut().insert(id.clone())) {
        return;
    }
    let kind = m.kind.clone();
    cx.spawn(async move |_| {
        let l = load(kind, id.clone()).await;
        LOADED.with(|c| {
            let mut c = c.borrow_mut();
            if c.len() > 80 {
                c.clear();
            }
            c.insert(id.clone(), l);
        });
        FETCHING.with(|f| f.borrow_mut().remove(&id));
    })
    .detach();
}

/// all of it at once (not one after another)
async fn load(kind: String, id: String) -> Loaded {
    let rid = id.split(':').next().unwrap_or("").to_string();
    let (full, extra, favs, reviews, moments) = futures::join!(
        api::call::<Value>("meta_get", json!({ "kind": kind, "id": id, "hint": Value::Null })),
        api::call::<Value>("meta_enrich", json!({ "kind": kind, "id": id })),
        api::call::<Value>("crew_social", json!({ "method": "GET", "path": "/v1/favs", "body": Value::Null })),
        api::call::<Value>("crew_social", json!({ "method": "GET", "path": format!("/v1/me/reviews/{}", urlencoding::encode(&rid)), "body": Value::Null })),
        api::call::<Value>("crew_social", json!({ "method": "GET", "path": format!("/v1/moments/of/{}", urlencoding::encode(&rid)), "body": Value::Null })),
    );
    let lid = full.as_ref().ok().and_then(|f| f["id"].as_str().map(|s| s.to_string())).unwrap_or(id.clone());
    let studio_c = extra.as_ref().ok().and_then(|e| e["companies"].as_array()?.first().cloned());
    let studio_f = async move {
        let c = studio_c?;
        let (cid, cname, logo) = (c["id"].as_u64().unwrap_or(0), c["name"].as_str().unwrap_or("").to_string(), c["logo"].as_str().map(String::from));
        let pic = match &logo {
            Some(u) if !u.ends_with(".svg") => {
                let u = u.clone();
                couch::rt::spawn(async move {
                    let core = couch::state::get().core.clone();
                    couch::images::load(&core, &u).await.ok().and_then(|(b, _)| crate::ui::readable_logo(&b))
                })
                .await
                .ok()
                .flatten()
            }
            _ => None,
        };
        Some((cid, cname, pic, logo.filter(|u| u.ends_with(".svg"))))
    };
    let (item, rating, studio) = futures::join!(
        api::call::<Value>("library_item", json!({ "id": lid })),
        api::call::<Value>("simkl_item_status", json!({ "kind": kind, "id": lid })),
        studio_f,
    );
    Loaded {
        full: full.ok().map(Arc::new),
        extra: extra.ok(),
        item: item.ok(),
        favs: favs.ok().and_then(|v| v["favs"].as_array().cloned()),
        rating: rating.ok().and_then(|v| v["rating"].as_u64()).map(|r| r as u8),
        studio,
        reviews: reviews.ok().map(|r| r["reviews"].as_array().cloned().unwrap_or_default()).unwrap_or_default(),
        moments: moments.unwrap_or_default(),
    }
}


impl Detail {
    pub fn new(base: Meta, cx: &mut Context<Self>) -> Self {
        let (kind, id) = (base.kind.clone(), base.id.clone());
        // fetched already (hovering its card starts that): the page is whole at once
        let ready = LOADED.with(|c| c.borrow().get(&id).cloned());
        if ready.is_none() {
            cx.spawn(async move |this, cx| {
                let l = load(kind, id.clone()).await;
                LOADED.with(|c| c.borrow_mut().insert(id, l.clone()));
                let _ = this.update(cx, |d, cx| {
                    d.fill(l);
                    d.shown = Some(std::time::Instant::now());
                    cx.notify();
                });
            })
            .detach();
        }
        cx.observe(&crate::ui::video::get(cx), |_, _, cx| cx.notify()).detach();
        let (k2, i2) = (base.kind.clone(), base.id.clone());
        cx.spawn(async move |this, cx| {
            let key = api::call::<Option<String>>("trailer_get", json!({ "kind": k2, "id": i2 })).await.ok().flatten().unwrap_or_default();
            let _ = this.update(cx, |d, cx| {
                d.trailer = Some(key.clone());
                cx.notify();
            });
        })
        .detach();
        // the logo's colour, for the heart and the rating
        if let Some(src) = base.logo.clone().or(base.background.clone()) {
            cx.spawn(async move |this, cx| {
                let t = couch::rt::spawn(async move {
                    let core = couch::state::get().core.clone();
                    let (b, _) = couch::images::load(&core, &sized(&src, "w500")).await.ok()?;
                    crate::views::player::tint_of(&b)
                })
                .await
                .ok()
                .flatten();
                let _ = this.update(cx, |d, cx| {
                    if let Some(t) = t {
                        crate::views::player::set_last_tint(t);
                    }
                    d.tint = t.map(|t| t[0]);
                    cx.notify();
                });
            })
            .detach();
        }
        let review_text = cx.new(|cx| crate::ui::input::TextInput::new("What did you think? (emoji welcome)", cx));
        cx.subscribe(&review_text, |d: &mut Self, _, _: &crate::ui::input::Submitted, cx| d.post_review(cx)).detach();
        let mut me = Self { book: None, book_at: 0, part: None, theater: None, base, full: None, extra: None, item: None, season: None, rating: None, hover_star: 0, rate_box: Default::default(), lib_seen: LIB_GEN.load(std::sync::atomic::Ordering::Relaxed), favs: None, trailer: None, studio: None, reviews: vec![], moments: Value::Null, writing: false, review_text, scroll: ScrollHandle::new(), shown: None, recs: None, recs_asked: false, tint: None, hold: (0, false, false), picker: None };
        if let Some(l) = ready {
            me.fill(l);
            // fresh copy in the background (your progress, ratings, reviews may have moved)
            let (kind, id) = (me.base.kind.clone(), me.base.id.clone());
            cx.spawn(async move |this, cx| {
                let l = load(kind, id.clone()).await;
                LOADED.with(|c| c.borrow_mut().insert(id, l.clone()));
                let _ = this.update(cx, |d, cx| {
                    let season = d.season;
                    d.fill(l);
                    d.season = season.or(d.season);
                    cx.notify();
                });
            })
            .detach();
        }
        me.find_book(cx);
        me
    }

    /// the novel it comes from: couch's server knows
    fn find_book(&mut self, cx: &mut Context<Self>) {
        let id = self.base.id.clone();
        if !id.starts_with("tt") {
            return;
        }
        if self.base.kind == "series" {
            let me = cx.entity().downgrade();
            super::filler::ask(&id, cx, move |cx| {
                let _ = me.update(cx, |_, cx| cx.notify());
            });
        }
        if let Some(b) = BOOKS.with(|b| b.borrow().get(&id).cloned()) {
            self.book_at = b.as_ref().and_then(|b| b["at"].as_u64()).unwrap_or(0) as usize;
            self.book = b;
            return;
        }
        cx.spawn(async move |this, cx| {
            let r = api::call::<Value>("crew_social", json!({ "method": "GET", "path": format!("/book?id={id}"), "body": Value::Null })).await;
            let Ok(r) = r else { return };
            let book = r["book"]["books"].as_array().is_some_and(|b| !b.is_empty()).then(|| r["book"].clone());
            BOOKS.with(|b| b.borrow_mut().insert(id.clone(), book.clone()));
            let quiet = book.as_ref().filter(|b| b["books"][0]["about"].is_null()).and_then(|b| b["books"][0]["link"].as_str().map(String::from));
            let _ = this.update(cx, |d, cx| {
                d.book_at = book.as_ref().and_then(|b| b["at"].as_u64()).unwrap_or(0) as usize;
                // (the seventh of twelve: it's in view)
                crate::ui::rows::show(&format!("books-{}", d.base.id), d.book_at);
                d.book = book;
                cx.notify();
            });
            // a light novel with nothing said about it: AniList tells the app what it doesn't tell the server
            let Some(link) = quiet else { return };
            let Some(says) = about_light_novel(&link).await else { return };
            BOOKS.with(|b| {
                if let Some(Some(b)) = b.borrow_mut().get_mut(&id) {
                    b["books"][0]["about"] = json!(says);
                }
            });
            let _ = this.update(cx, |d, cx| {
                if let Some(b) = d.book.as_mut() {
                    b["books"][0]["about"] = json!(says);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn fill(&mut self, l: Loaded) {
        if let Some(lang) = l.extra.as_ref().and_then(|e| e["originalLanguage"].as_str()) {
            crate::seen::set_lang(&self.base.id, lang);
        }
        self.full = l.full;
        self.extra = l.extra;
        self.item = l.item.filter(|v| !v.is_null());
        self.rating = l.rating;
        self.favs = l.favs;
        self.studio = l.studio;
        self.reviews = l.reviews;
        self.moments = l.moments;
        // open on the season you're in
        if let Some(f) = &self.full {
            let at = self.item.as_ref().and_then(|i| i["state"]["season"].as_i64());
            let seasons = seasons(f);
            self.season = at.filter(|s| seasons.contains(s)).or_else(|| seasons.iter().copied().find(|s| *s > 0)).or(seasons.first().copied());
        }
    }

    /// post your review (with your rating) to the couch
    fn post_review(&mut self, cx: &mut Context<Self>) {
        let text = self.review_text.read(cx).content.trim().to_string();
        if text.is_empty() {
            return;
        }
        let m = self.meta();
        let title = json!({ "id": m.id.split(':').next().unwrap_or(""), "type": m.kind, "name": m.name, "poster": m.poster, "background": m.background, "logo": m.logo });
        let rating = self.rating;
        self.writing = false;
        self.review_text.update(cx, |i, cx| i.set_text("", cx));
        let rid = m.id.split(':').next().unwrap_or("").to_string();
        cx.spawn(async move |this, cx| {
            let r = api::call::<Value>("crew_social", json!({ "method": "POST", "path": "/v1/activity", "body": { "kind": "review", "title": title, "rating": rating, "text": text } })).await;
            let list = api::call::<Value>("crew_social", json!({ "method": "GET", "path": format!("/v1/me/reviews/{}", urlencoding::encode(&rid)), "body": Value::Null })).await.unwrap_or_default();
            let _ = this.update(cx, |d, cx| {
                d.reviews = list["reviews"].as_array().cloned().unwrap_or_default();
                Nav::toast(if r.is_ok() { "posted to the couch".into() } else { "couldn't post that, try again".into() }, cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// like / unlike a review, or report it (then it's out of your sight); the list is read again
    fn review_act(&mut self, review: String, about: String, report: bool, on: bool, cx: &mut Context<Self>) {
        let rid = self.lid().split(':').next().unwrap_or("").to_string();
        cx.spawn(async move |this, cx| {
            let r = if report {
                api::call::<Value>("crew_social", json!({ "method": "POST", "path": "/v1/me/report", "body": { "id": about, "what": "review", "why": "reported on PC", "title": rid, "ref": review } })).await
            } else {
                api::call::<Value>("crew_social", json!({ "method": "POST", "path": format!("/v1/me/reviews/{}/like", urlencoding::encode(&rid)), "body": { "id": review, "on": on } })).await
            };
            let list = api::call::<Value>("crew_social", json!({ "method": "GET", "path": format!("/v1/me/reviews/{}", urlencoding::encode(&rid)), "body": Value::Null })).await.ok();
            let _ = this.update(cx, |d, cx| {
                if let Some(l) = list {
                    d.reviews = l["reviews"].as_array().cloned().unwrap_or_default();
                }
                if report {
                    d.reviews.retain(|x| x["id"].as_str() != Some(review.as_str()));
                    Nav::toast(if r.is_ok() { "reported. it's hidden for you and sent to the moderators".into() } else { r.err().unwrap_or_default() }, cx);
                } else if let Err(e) = r {
                    Nav::toast(e, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// my Discord id (who "you" is in the reviews)
    fn me_id(&self) -> String {
        couch::state::get().core.db.get::<Value>("couch_user").and_then(|u| u["id"].as_str().map(String::from)).unwrap_or_default()
    }

    fn refresh_item(&mut self, cx: &mut Context<Self>) {
        let id = self.lid();
        cx.spawn(async move |this, cx| {
            let item = api::call::<Value>("library_item", json!({ "id": id })).await.ok();
            let _ = this.update(cx, |d, cx| {
                d.item = item.filter(|v| !v.is_null());
                cx.notify();
            });
        })
        .detach();
    }

    fn lid(&self) -> String {
        self.full.as_ref().and_then(|f| f["id"].as_str().map(|s| s.to_string())).unwrap_or(self.base.id.clone())
    }

    fn meta(&self) -> Meta {
        let mut m = self.full.as_ref().and_then(|f| <Meta as serde::Deserialize>::deserialize(&**f).ok()).unwrap_or(self.base.clone());
        // the art the page opened with stays put
        m.background = self.base.background.clone().or(m.background).or(self.extra.as_ref().and_then(|e| e["backdrop"].as_str().map(|s| s.to_string())));
        m.logo = self.base.logo.clone().or(m.logo).or(self.extra.as_ref().and_then(|e| e["logo"].as_str().map(|s| s.to_string())));
        m
    }

    fn watched(&self) -> std::collections::HashSet<&str> {
        self.item.as_ref().and_then(|i| i["state"]["watchedIds"].as_array()).into_iter().flatten().filter_map(|w| w.as_str()).collect()
    }

    fn progress(&self, video: Option<&str>) -> f64 {
        let Some(i) = &self.item else { return 0. };
        let st = &i["state"];
        let d = st["duration"].as_f64().unwrap_or(0.);
        if d <= 0. {
            return 0.;
        }
        if let Some(v) = video {
            if st["video_id"].as_str() != Some(v) {
                return 0.;
            }
        }
        let at = st["timeOffset"].as_f64().unwrap_or(0.);
        // (in the credits: over, not something to go back to)
        if couch::library::over(at, d) {
            return 0.;
        }
        (at / d).min(1.)
    }

    /// "1h 12m left" for where you stopped (in `video`, for a show), if anywhere
    fn left(&self, video: Option<&str>) -> Option<String> {
        let i = self.item.as_ref()?;
        let st = &i["state"];
        if let Some(v) = video {
            if st["video_id"].as_str() != Some(v) {
                return None;
            }
        }
        let (d, o) = (st["duration"].as_f64()?, st["timeOffset"].as_f64().unwrap_or(0.));
        if d <= 0. || o / d < 0.02 || couch::library::over(o, d) {
            return None;
        }
        // the library keeps milliseconds
        let secs = ((d - o).max(0.) / if d > 100_000. { 1000. } else { 1. }) as i64;
        let m = (secs + 59) / 60;
        Some(if m >= 60 { format!("{}h {}m left", m / 60, m % 60) } else { format!("{m}m left") })
    }

    /// What the big button does: resume, next unwatched episode, or start.
    fn primary(&self) -> (String, Option<Value>, String) {
        let Some(f) = &self.full else { return ("Play".into(), None, String::new()) };
        let eps = playback::ordered(f);
        if f["type"] != "series" || eps.is_empty() {
            return match self.left(None) {
                Some(l) => ("Resume".into(), None, l),
                None => ("Play".into(), None, String::new()),
            };
        }
        let label = |v: &Value| format!("S{} E{}", v["season"].as_i64().unwrap_or(0), v["episode"].as_i64().or(v["number"].as_i64()).unwrap_or(0));
        if let Some(vid) = self.item.as_ref().and_then(|i| i["state"]["video_id"].as_str()) {
            if self.progress(Some(vid)) > 0.02 {
                if let Some(v) = eps.iter().find(|x| x["id"].as_str() == Some(vid)) {
                    let sub = match self.left(Some(vid)) {
                        Some(l) => format!("{} · {l}", label(v)),
                        None => label(v),
                    };
                    return ("Resume".into(), Some((*v).clone()), sub);
                }
            }
        }
        let watched = self.watched();
        let now = chrono_now();
        let real: Vec<&Value> = eps.iter().copied().filter(|v| v["season"].as_i64().unwrap_or(0) > 0).collect();
        let show = f["id"].as_str().unwrap_or("");
        let next = real.iter().find(|v| !super::filler::passed(show, v) && !v["id"].as_str().is_some_and(|id| watched.contains(id)) && released(v, &now)).copied();
        let v = next.or(real.first().copied()).or(eps.first().copied()).cloned();
        let cont = next.is_some() && next.map(|n| n["id"].clone()) != real.first().map(|n| n["id"].clone());
        match v {
            Some(v) => (if cont { "Continue" } else { "Play" }.into(), Some(v.clone()), label(&v)),
            None => ("Play".into(), None, String::new()),
        }
    }
}

/// What a light novel's about, by its page on AniList.
async fn about_light_novel(link: &str) -> Option<String> {
    let id: u64 = link.strip_prefix("https://anilist.co/manga/")?.parse().ok()?;
    let http = couch::state::get().core.http.client().clone();
    let ask = json!({ "query": "query($i:Int){Media(id:$i){description(asHtml:false)}}", "variables": { "i": id } });
    let v = couch::rt::spawn(async move { http.post("https://graphql.anilist.co").json(&ask).timeout(std::time::Duration::from_secs(12)).send().await.ok()?.json::<Value>().await.ok() }).await.ok()??;
    plain_words(v["data"]["Media"]["description"].as_str()?)
}

/// Theirs come with <br>s and "(Source: Yen Press)": only the words.
fn plain_words(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut tag = false;
    for c in s.replace("<br", " <br").chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            '*' | '_' => {}
            c if !tag => out.push(c),
            _ => {}
        }
    }
    let low = out.to_ascii_lowercase();
    let end = ["(source", "[source", "note:", "notes:"].iter().filter_map(|w| low.find(w)).min().unwrap_or(out.len());
    let t = out.get(..end)?.split_whitespace().collect::<Vec<_>>().join(" ");
    (t.chars().count() >= 40).then_some(t)
}

#[cfg(test)]
mod book_words {
    #[test]
    fn only_the_words() {
        let s = "When Rimuru <i>dies</i>, he wakes up in a cave<br><br>as a slime.\n(Source: Yen Press)";
        assert_eq!(super::plain_words(s).as_deref(), Some("When Rimuru dies, he wakes up in a cave as a slime."));
        assert_eq!(super::plain_words("<br>"), None);
    }
}

fn chrono_now() -> String {
    couch::integrations::tmdb::today_str()
}
fn released(v: &Value, today: &str) -> bool {
    v["released"].as_str().map_or(true, |r| &r[..r.len().min(10)] <= today)
}
fn seasons(f: &Value) -> Vec<i64> {
    let mut s: Vec<i64> = playback::ordered(f).iter().map(|v| v["season"].as_i64().unwrap_or(0)).collect();
    s.dedup();
    let mut u: Vec<i64> = vec![];
    for x in s {
        if !u.contains(&x) {
            u.push(x);
        }
    }
    u.sort_by_key(|x| if *x == 0 { 9999 } else { *x });
    u
}

impl Detail {
    /// your score: five stars you slide (or click) along, a half at a time (1 to 10)
    fn stars(&self, m: &Meta, cx: &mut Context<Self>) -> impl IntoElement {
        const S: f32 = 38.;
        const W: f32 = 5. * S + 4. * S / 5.;
        let shown = if self.hover_star > 0 { self.hover_star } else { self.rating.unwrap_or(0) };
        let at = self.rate_box.clone();
        let at2 = at.clone();
        let at3 = at.clone();
        let pick = |x: f32, b: (f32, f32)| -> u8 { (((x - b.0) / b.1.max(1.)) * 10.).ceil().clamp(1., 10.) as u8 };
        let word = match shown {
            0 => "",
            1..=2 => "nope",
            3..=4 => "meh",
            5..=6 => "alright",
            7 => "good",
            8 => "great",
            9 => "amazing",
            _ => "masterpiece",
        };
        let previewing = self.hover_star > 0 && Some(self.hover_star) != self.rating;
        // the light in them runs after the pointer; the one you've reached stands up a little
        let lit = spring::to("rate~lit", shown as f32, 0.22, 0.86).clamp(0., 10.);
        // (ten: a glint goes over them, once)
        let ten = shown == 10;
        if !ten {
            spring::set("rate~ten", 0.);
        }
        let glint = if ten { spring::to("rate~ten", 1., 1.1, 1.) } else { 0. };
        let accent: gpui::Hsla = if ten { gpui::rgb(0xffb52e).into() } else { gpui::white() };
        let (kind, id, name) = (m.kind.clone(), self.lid(), m.name.clone());
        let title = json!({ "id": m.id, "type": m.kind, "name": m.name, "poster": m.poster, "background": m.background, "logo": m.logo });
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(div().text_size(px(14.)).text_color(theme::label3()).child("Your rating"))
            .child(
                div()
                    .id("rate-bar")
                    .relative()
                    .w(px(W))
                    .h(px(S + 8.))
                    .flex_none()
                    .cursor_pointer()
                    .child(gpui::canvas(move |b, _, _| at3.set((f32::from(b.origin.x), f32::from(b.size.width))), |_, _, _, _| {}).absolute().size_full())
                    // (a touch dimmer while you're only pointing)
                    .child(div().absolute().top(px(4.)).left_0().when(previewing, |d| d.opacity(0.92)).child(poster::stars_lit(if ten && lit > 9.9 { 10. } else { lit.min(9.99) }, S, Some(glint))))
                    .on_hover(cx.listener(|d, on: &bool, _, cx| {
                        if !*on {
                            d.hover_star = 0;
                            cx.notify();
                        }
                    }))
                    .on_mouse_move(cx.listener(move |d, e: &gpui::MouseMoveEvent, _, cx| {
                        let n = pick(f32::from(e.position.x), at.get());
                        if d.hover_star != n {
                            d.hover_star = n;
                            cx.notify();
                        }
                    }))
                    .on_mouse_up(gpui::MouseButton::Left, cx.listener(move |d, e: &gpui::MouseUpEvent, window, cx| {
                        let n = pick(f32::from(e.position.x), at2.get());
                        // the same score again takes it off
                        let v = if d.rating == Some(n) { None } else { Some(n) };
                        d.rating = v;
                        d.hover_star = 0;
                        // rated: a few words about it?
                        if v.is_some() {
                            d.writing = true;
                            let f = gpui::Focusable::focus_handle(d.review_text.read(cx), cx);
                            window.focus(&f, cx);
                        }
                        cx.notify();
                        let (kind, id, name, title) = (kind.clone(), id.clone(), name.clone(), title.clone());
                        let full = d.full.clone();
                        cx.spawn(async move |this, cx| {
                            let r = api::call::<Value>("simkl_rate", json!({ "kind": kind, "id": id, "rating": v })).await;
                            if r.is_ok() && v.is_some() {
                                let _ = api::call::<Value>("crew_social", json!({ "method": "POST", "path": "/v1/activity", "body": { "kind": "rating", "title": title, "rating": v } })).await;
                                // rated it = watched it (a film; a show's episodes are ticked one by one)
                                if kind == "movie" {
                                    if let Some(f) = full {
                                        if let Ok(item) = api::call::<Value>("library_set_watched", json!({ "meta": f, "videoId": Value::Null, "watched": true, "allVideos": Value::Null })).await {
                                            let _ = this.update(cx, |d, cx| {
                                                if !item.is_null() {
                                                    d.item = Some(item);
                                                    cx.notify();
                                                }
                                            });
                                        }
                                    }
                                }
                            }
                            let _ = cx.update(|cx| Nav::toast(match (&r, v) {
                                (Err(e), _) => e.clone(),
                                (_, Some(n)) => format!("rated {name} {n}/10"),
                                _ => "rating removed".into(),
                            }, cx));
                        })
                        .detach();
                    })),
            )
            // always the same width, so nothing beside it moves while you point
            .child(
                div()
                    .w(px(150.))
                    .flex_none()
                    .flex()
                    .items_end()
                    .gap(px(6.))
                    .when(shown > 0, |d| {
                        d.child(div().text_size(px(22.)).line_height(px(22.)).font_weight(FontWeight::BOLD).text_color(accent).child(format!("{shown}")))
                            .child(div().text_size(px(13.)).text_color(theme::label2()).child(format!("/10 · {word}")))
                    }),
            )
    }
}

impl Render for Detail {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if matches!(self.theater, Some((_, true))) && OUT.with(|t| t.replace(false)) {
            let o = format!("trailer:{}", self.base.id);
            crate::ui::video::get(cx).update(cx, |x, cx| x.stop(&o, cx));
            self.theater = Some((std::time::Instant::now(), false));
        }
        // more like this: TMDB's ids turned into the real ones, all at once
        if !self.recs_asked {
            if let Some(list) = self.extra.as_ref().and_then(|e| e["recommendations"].as_array()).filter(|a| !a.is_empty()) {
                self.recs_asked = true;
                let list: Vec<Meta> = list.iter().filter_map(|r| serde_json::from_value(r.clone()).ok()).collect();
                cx.spawn(async move |this, cx| {
                    let out = futures::future::join_all(list.into_iter().map(|r| async move {
                        if !r.id.starts_with("tmdb:") {
                            return r;
                        }
                        match api::call::<Value>("tmdb_resolve", json!({ "kind": r.kind, "id": r.id })).await {
                            Ok(v) if v["id"].as_str().map_or(false, |i| i.starts_with("tt")) => {
                                let mut m = r.clone();
                                m.id = v["id"].as_str().unwrap_or(&r.id).to_string();
                                m.kind = v["type"].as_str().unwrap_or(&r.kind).to_string();
                                m
                            }
                            _ => r,
                        }
                    }))
                    .await;
                    let _ = this.update(cx, |d, cx| {
                        d.recs = Some(out);
                        cx.notify();
                    });
                })
                .detach();
            }
        }
        // as a card over the page behind: laid out in the card's width
        let vs = window.viewport_size();
        let (vw, wh) = (crate::ui::card().map_or(f32::from(vs.width), |c| c.2), f32::from(vs.height));
        let g = if vw < 1000. { 32. } else { 48. };
        let inner = vw - g * 2.;
        let art_h = art_height(vw, wh, crate::ui::theater());
        let m = self.meta();
        let art = crate::ui::zoom::big(&m);
        let corner = if crate::ui::card().is_some() { crate::ui::card_corner() } else { 0. };
        let logo = poster::logo_url(&m).map(|u| crate::net::logo_in(&sized(&u, "large"), 430., 132.));
        let ex = self.extra.clone().unwrap_or(Value::Null);
        let full = self.full.clone();

        // 2008 · 18+ · 5 Seasons · 9.5 · Crime · Drama
        let word = |t: String| div().child(t).into_any_element();
        let f0 = full.clone().unwrap_or_default();
        let mut facts: Vec<gpui::AnyElement> = vec![];
        facts.extend(f0["releaseInfo"].as_str().or(f0["year"].as_str()).map(|y| y.trim_end_matches(['–', '-']).to_string()).or(m.year()).filter(|y| !y.is_empty()).map(word));
        facts.extend(ex["certification"].as_str().filter(|c| !c.is_empty()).map(|c| {
            div().px(px(5.)).h(px(19.)).flex().items_center().rounded(px(4.)).border_1().border_color(theme::white(0.5)).text_size(px(12.5)).child(c.to_string()).into_any_element()
        }));
        if m.kind == "series" {
            let n = full.as_ref().map_or(0, |f| seasons(f).into_iter().filter(|s| *s > 0).count());
            facts.extend((n > 0).then(|| word(format!("{n} Season{}", if n > 1 { "s" } else { "" }))));
        } else {
            let mins = f0["runtime"].as_str().and_then(|r| r.split_whitespace().next()?.parse::<i64>().ok()).or(ex["runtime"].as_i64()).filter(|n| *n > 0);
            facts.extend(mins.map(|n| word(if n >= 60 { format!("{}h {}m", n / 60, n % 60) } else { format!("{n}m") })));
        }
        let score = f0["imdbRating"].as_str().map(String::from).or(f0["imdbRating"].as_f64().map(|r| format!("{r:.1}"))).filter(|r| !r.is_empty() && r != "0.0");
        facts.extend(score.map(|r| div().flex().items_center().gap(px(5.)).child(icon("i-star", 13.).text_color(theme::white(0.82))).child(r).into_any_element()));
        let kinds: Vec<String> = f0["genres"].as_array().or(ex["genres"].as_array()).into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).take(2).collect();
        facts.extend(if kinds.is_empty() { m.genres.clone().unwrap_or_default().into_iter().take(2).collect() } else { kinds }.into_iter().map(word));

        let (mut plabel, mut pvideo, mut psub) = self.primary();
        // all of it seen: the film's flag, or every released episode of a show
        let all_seen = {
            let flagged_now = self.item.as_ref().map_or(false, |i| crate::api::flag(&i["state"]["flaggedWatched"]));
            match &full {
                Some(f) if f["type"] == "series" => {
                    let today = chrono_now();
                    let w = self.watched();
                    let eps: Vec<String> = playback::ordered(f).iter().filter(|v| v["season"].as_i64().unwrap_or(0) > 0 && released(v, &today)).filter_map(|v| v["id"].as_str().map(String::from)).collect();
                    !eps.is_empty() && eps.iter().all(|e| w.contains(e.as_str()))
                }
                _ => flagged_now || self.item.as_ref().map_or(false, |i| i["state"]["timesWatched"].as_i64().unwrap_or(0) > 0),
            }
        };
        // all seen and nothing half-way: watch it again from the start
        if all_seen && plabel != "Resume" {
            plabel = "Rewatch".into();
            if let Some(f) = &full {
                if f["type"] == "series" {
                    let first = playback::ordered(f).into_iter().find(|v| v["season"].as_i64().unwrap_or(0) > 0);
                    psub = first.as_ref().map(|v| format!("S{} E{}", v["season"].as_i64().unwrap_or(0), v["episode"].as_i64().or(v["number"].as_i64()).unwrap_or(0))).unwrap_or_default();
                    pvideo = first.cloned();
                }
            }
        }
        // part-way through: a second button starts it over
        let resumable = plabel == "Resume";
        let restart_video: Option<String> = pvideo.as_ref().and_then(|v| v["id"].as_str().map(String::from));
        let pick_video = restart_video.clone();
        // the episode "Download" saves (the one the play button plays)
        let dl_video: Option<String> = pvideo.as_ref().and_then(|v| v["id"].as_str().map(String::from));
        // look for its streams already (Play starts at once); nothing found: say so
        let warm_vid = pvideo.as_ref().and_then(|v| v["id"].as_str().map(String::from));
        crate::playback::warm(self.meta(), warm_vid.clone(), cx);
        let unavailable = crate::playback::warm_state(&self.meta().id, warm_vid.as_deref()) == Some(false);
        if unavailable {
            plabel = "Unavailable".into();
            psub = String::new();
        }
        // playing right now (in the corner, say): the button goes back to it
        let now_playing = crate::playback::playing_title(&m.id, cx);
        if now_playing {
            plabel = "Back to It".into();
            psub = String::new();
            pvideo = None;
        }
        let flagged = self.item.as_ref().map_or(false, |i| crate::api::flag(&i["state"]["flaggedWatched"]));
        // in My List, or in any of your couch lists
        let base_id = m.id.split(':').next().unwrap_or("").to_string();
        let owned = self.item.as_ref().map_or(false, |i| i["removed"].as_bool() != Some(true) && i["temp"].as_bool() != Some(true))
            || crate::views::addto::load().iter().any(|l| l["items"].as_array().map_or(false, |a| a.iter().any(|x| x["id"].as_str().map_or(false, |x| x.split(':').next() == Some(base_id.as_str())))));
        // the library changed somewhere else (the + sheet): read this title again
        let lg = LIB_GEN.load(std::sync::atomic::Ordering::Relaxed);
        if lg != self.lib_seen {
            self.lib_seen = lg;
            self.refresh_item(cx);
        }
        // rating only once you've actually watched it
        let seen_it = self.rating.is_some() || flagged || !self.watched().is_empty() || self.item.as_ref().map_or(false, |i| i["state"]["timesWatched"].as_i64().unwrap_or(0) > 0);

        // the trailer, playing over the art (with sound)
        let towner = format!("trailer:{}", self.base.id);
        let vid = crate::ui::video::get(cx);
        let trailer_on = vid.read(cx).owner == towner;
        let tframe = if trailer_on {
            let o = towner.clone();
            vid.update(cx, |x, _| {
                let f = x.frame(&o, window)?;
                let a = x.since.map_or(0., |t| (t.elapsed().as_secs_f32() / 0.6).min(1.));
                Some((f, a))
            })
        } else {
            None
        };
        if tframe.as_ref().map_or(false, |f| f.1 < 1.) {
            window.request_animation_frame();
        }
        // the trailer: the page fades back, a scroll or ^ (or its end) brings it back
        let th_on = matches!(self.theater, Some((_, true)));
        if th_on {
            let started = self.theater.map_or(0., |t| t.0.elapsed().as_secs_f32());
            let scrolled = -f32::from(self.scroll.offset().y) > 30.;
            let over = started > 2. && !trailer_on;
            if scrolled || over {
                let o = towner.clone();
                vid.update(cx, |x, cx| x.stop(&o, cx));
                self.theater = Some((std::time::Instant::now(), false));
            }
        }
        // (as a card, the window opens it out; on its own, it fades)
        let th = match self.theater {
            _ if crate::ui::card().is_some() => crate::ui::theater(),
            Some((_, on)) => spring::cl(spring::to("theater", if on { 1. } else { 0. }, 0.55, 1.)),
            None => 0.,
        };
        let th_on = matches!(self.theater, Some((_, true)));
        THEATER.with(|t| t.set(th_on));
        let kw: Vec<String> = ex["keywords"].as_array().into_iter().flatten().filter_map(|k| k.as_str().map(String::from).or(k["name"].as_str().map(String::from))).filter(|k| !super::after::tag(k)).take(8).collect();
        let landed = !crate::ui::zoom::moving(&self.base.id);
        let id = self.base.id.clone();
        let rz: Vec<(f32, f32)> = (0..8).map(|i| crate::ui::zoom::rise(&id, i)).collect();
        let part = |i: usize| div().relative().top(px(rz[i.min(7)].1)).opacity(rz[i.min(7)].0);
        let y = -f32::from(self.scroll.offset().y);
        let slip = spring::snap((y * 0.3).clamp(0., art_h));

        // the trailer waits until the card has the whole window (on Windows it plays under this one, and anything
        // still behind the card would show as black), then comes up over the picture
        let clear = if th > 0.999 || crate::ui::card().is_none() { 1. } else { 0. };
        let up = spring::cl(spring::to(&format!("trailer~{id}"), clear, 0.5, 1.));
        let tframe = tframe.filter(|_| clear > 0.).map(|(p, a)| (p, a.min(up)));

        // ------------------------------------------------- the picture (the trailer over it once it's playing)
        let picture = div()
            .relative()
            .flex_none()
            .w_full()
            .h(px(art_h))
            .overflow_hidden()
            // (while the card is still opening, the window draws the picture under all this)
            .when(landed, |d| {
                d.child(div().absolute().left_0().top(px(slip)).w_full().h(px(art_h)).children(match &tframe {
                    Some((p, a)) => crate::ui::video::layers(art.clone(), p, *a, 0.),
                    None => crate::ui::zoom::layers(&crate::ui::zoom::flight(&id).unwrap_or(crate::ui::zoom::Flight { id: id.clone(), ..Default::default() }), &m, art.clone(), 1., corner, 0., window, cx),
                }))
            })
            // the foot runs into the page
            .when(landed, |d| d.child(div().absolute().top_0().left_0().size_full().opacity(1. - th).children(crate::ui::hero::foot_shade(art_h))))
            .when(tframe.is_some() && th > 0.5, |d| d.child(div().absolute().right(px(g)).bottom(px(30.)).opacity(th).child(crate::ui::video::sound_button("trailer:".into(), 44.))))
            // watching the trailer: while it loads the couch turns; a hint at the foot says how to get back
            .when(th_on, |d| {
                let o = towner.clone();
                let waiting = tframe.is_none();
                let spin = waiting.then(crate::couch_loading_frame).flatten();
                if waiting {
                    window.request_animation_frame();
                }
                d.when(waiting, |d| {
                    d.child(
                        div().absolute().size_full().flex().items_center().justify_center().opacity(th).child(
                            div().w(px(150.)).h(px(135.)).children(spin.map(|f| img(gpui::ImageSource::Render(f)).size_full().object_fit(ObjectFit::Contain))),
                        ),
                    )
                })
                .child(
                    div().absolute().bottom(px(24.)).left_0().w_full().flex().justify_center().opacity(th).child(
                        bits::pill("d-back-up", Some("i-x"), "Close Trailer", bits::Look::Glass, 40.).on_click(cx.listener(move |me, _, _, cx| {
                            let o = o.clone();
                            crate::ui::video::get(cx).update(cx, |x, cx| x.stop(&o, cx));
                            me.theater = Some((std::time::Instant::now(), false));
                            cx.notify();
                        })),
                    ),
                )
            });

        // ------------------------------------------------------------- the words on it
        let name2 = m.name.clone();
        let title = div()
            .id("d-title")
            .flex()
            // right-click: copies "Name (Year)"
            .on_mouse_down(gpui::MouseButton::Right, {
                let name = m.name.clone();
                let year = full.as_ref().and_then(|f| f["year"].as_str().or(f["releaseInfo"].as_str()).or(f["released"].as_str()).map(|y| y.chars().take(4).collect::<String>()));
                move |_, _, cx| {
                    cx.stop_propagation();
                    let t = match year.as_ref().filter(|y| !y.is_empty()) {
                        Some(y) => format!("{name} ({y})"),
                        None => name.clone(),
                    };
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(t.clone()));
                    Nav::toast(format!("Copied \"{t}\""), cx);
                }
            })
            .child(match logo.clone() {
                Some(u) => img(u).h(px(132.)).w(px(430.)).object_fit(ObjectFit::Contain).with_fallback(move || crate::ui::hero::big_name(&name2, 560.)).into_any_element(),
                None => crate::ui::hero::big_name(&m.name, 560.),
            });

        let again = plabel == "Rewatch";
        let play = bits::pill_with(
            "d-play",
            Some("i-play"),
            std::iter::once(div().child(plabel.clone()).into_any_element())
                .chain((!psub.is_empty()).then(|| div().opacity(0.52).font_weight(FontWeight::MEDIUM).text_size(px(15.)).child(psub.clone()).into_any_element()))
                .collect(),
            bits::Look::White,
            48.,
        )
        .min_w(px(236.))
        .mr(px(14.))
        // nothing found to play: dimmed (still tries, in case it shows up)
        .when(unavailable && !now_playing, |d| d.opacity(0.4))
        .tooltip(crate::ui::tip("Hold to pick a stream"))
        // held down: every stream found, to pick one
        .on_mouse_down(gpui::MouseButton::Left, {
            let m = m.clone();
            let vid = pick_video.clone();
            cx.listener(move |me, _, _, cx| {
                me.hold.0 += 1;
                me.hold.1 = true;
                me.hold.2 = false;
                let g = me.hold.0;
                let (m, vid) = (m.clone(), vid.clone());
                cx.spawn(async move |this, cx| {
                    crate::timer::after(std::time::Duration::from_millis(450)).await;
                    let go = this
                        .update(cx, |me, cx| {
                            let yes = me.hold.0 == g && me.hold.1;
                            if yes {
                                me.hold.2 = true;
                                me.picker = Some(None);
                                cx.notify();
                            }
                            yes
                        })
                        .unwrap_or(false);
                    if go {
                        let list = crate::playback::streams_for(m, vid).await;
                        let _ = this.update(cx, |me, cx| {
                            if me.picker.is_some() {
                                me.picker = Some(Some(list));
                                cx.notify();
                            }
                        });
                    }
                })
                .detach();
            })
        })
        .on_mouse_up(gpui::MouseButton::Left, cx.listener(|me, _, _, _| me.hold.1 = false))
        .on_click({
            let m = m.clone();
            let go = move |cx: &mut gpui::App| {
                // "Rewatch" is your say-so: Simkl may log this as a rewatch (if that's on)
                if again {
                    let _ = couch::state::get().core.db.set("simkl_rewatch_for", &m.id.split(':').next().unwrap_or("").to_string());
                }
                if now_playing {
                    Nav::go(crate::Route::Player, cx);
                    return;
                }
                match &pvideo {
                    Some(v) => Nav::play_episode(&m, v["id"].as_str().unwrap_or("").to_string(), cx),
                    None => Nav::play(&m, cx),
                }
            };
            cx.listener(move |me, _, _, cx| {
                // (the end of a hold isn't a click)
                me.hold.1 = false;
                if std::mem::take(&mut me.hold.2) {
                    return;
                }
                go(cx);
            })
        })
        // right-click: the title's menu, "watch privately" among it
        .on_mouse_down(gpui::MouseButton::Right, {
            let m = m.clone();
            move |e: &gpui::MouseDownEvent, _, cx| {
                cx.stop_propagation();
                Nav::menu(&m, e.position, cx);
            }
        });

        let picker = self.picker.clone().map(|list| {
            let m = m.clone();
            let vid = pick_video.clone();
            gpui::deferred(gpui::anchored().snap_to_window_with_margin(px(12.)).child(
                bits::solid(div())
                    .id("d-picker")
                    .occlude()
                    .mt(px(58.))
                    .w(px(520.))
                    .max_h(px(460.))
                    .p(px(6.))
                    .rounded(px(18.))
                    .on_mouse_down_out(cx.listener(|me, _, _, cx| {
                        me.picker = None;
                        cx.notify();
                    }))
                    .flex()
                    .flex_col()
                    .child(div().px(px(12.)).py(px(8.)).text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(theme::label2()).child(match &list {
                        Some(l) => format!("{} streams, best first", l.len()),
                        None => "Finding streams…".to_string(),
                    }))
                    .child(div().id("d-picker-list").flex().flex_col().overflow_y_scroll().children(list.unwrap_or_default().into_iter().take(60).enumerate().map(|(i, st)| {
                        let (top, from) = crate::playback::stream_line(&st);
                        let (m, vid) = (m.clone(), vid.clone());
                        div()
                            .id(("pick", i))
                            .flex()
                            .flex_col()
                            .px(px(12.))
                            .py(px(8.))
                            .rounded(px(10.))
                            .cursor_pointer()
                            .text_color(theme::text())
                            .hover(|s| s.bg(theme::white(0.12)))
                            .on_click(cx.listener(move |me, _, _, cx| {
                                me.picker = None;
                                crate::playback::quick_play_with(m.clone(), vid.clone(), None, Some(st.clone()), cx);
                            }))
                            .child(div().truncate().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(top))
                            .child(div().truncate().text_size(px(12.)).text_color(theme::label3()).child(from))
                    }))),
            ))
            .with_priority(4)
        });

        let is_fav = self.favs.as_ref().map_or(false, |f| f.iter().any(|x| x["id"].as_str() == Some(base_id.as_str())));
        let acts = div()
            .flex()
            .items_center()
            .child(play)
            .children(picker)
            .when(resumable && !unavailable && !now_playing, |d| {
                let m = m.clone();
                let vid = restart_video.clone();
                d.child(bits::act("d-restart", "i-again", "Start Over", None).on_click(move |_, _, cx| {
                    if crate::views::player::may("title", None, cx) {
                        crate::playback::quick_play(m.clone(), vid.clone(), Some(0.), cx)
                    }
                }))
            })
            // a moment someone sent: straight to it
            .children(crate::moment(&base_id).filter(|_| !unavailable).map(|(vid, at)| {
                let m = m.clone();
                let t = at as i64;
                let clock = if t >= 3600 { format!("{}:{:02}:{:02}", t / 3600, t % 3600 / 60, t % 60) } else { format!("{}:{:02}", t / 60, t % 60) };
                bits::act("d-moment", "i-play", format!("From {clock}"), None).on_click(move |_, _, cx| {
                    if crate::views::player::may("title", None, cx) {
                        crate::playback::quick_play(m.clone(), vid.contains(':').then(|| vid.clone()), Some(at), cx)
                    }
                })
            }))
            .child(bits::act("d-save", if owned { "i-saved" } else { "i-save" }, if owned { "Saved" } else { "Save" }, None).on_click({
                let m = m.clone();
                move |_, _, cx| {
                    bits::popped("d-save");
                    crate::views::addto::toggle(&m, cx)
                }
            }))
            .when(self.trailer.as_ref().map_or(false, |k| !k.is_empty()), |d| {
                let key = self.trailer.clone().unwrap_or_default();
                let o = towner.clone();
                d.child(bits::act("d-trailer", "i-film", "Trailer", None).on_click(cx.listener(move |me, _, _, cx| {
                    if th > 0.01 {
                        return;
                    }
                    me.scroll.set_offset(gpui::point(px(0.), px(0.)));
                    me.theater = Some((std::time::Instant::now(), true));
                    let url = std::env::var("COUCH_TEST_CLIP").unwrap_or_else(|_| format!("https://www.youtube.com/watch?v={key}"));
                    let o = o.clone();
                    crate::ui::video::get(cx).update(cx, |x, cx| x.play_once(&o, &url, cx));
                    cx.notify();
                })))
            })
            .when(!now_playing, |d| {
                d.child(bits::act("d-seen", if all_seen { "i-check" } else { "i-eye" }, "Watched", all_seen.then(|| theme::green().into())).on_click(cx.listener(move |d, _, _, cx| {
                    bits::popped("d-seen");
                    let Some(f) = d.full.clone() else { return };
                    // a show: every released episode at once, on or off
                    let on = !all_seen;
                    let today = chrono_now();
                    let all: Option<Vec<String>> = (f["type"] == "series").then(|| {
                        playback::ordered(&f)
                            .iter()
                            .filter(|v| v["season"].as_i64().unwrap_or(0) > 0 && released(v, &today))
                            .filter_map(|v| v["id"].as_str().map(|s| s.to_string()))
                            .collect()
                    });
                    // show it straight away; the library's answer follows
                    if let Some(i) = d.item.as_mut() {
                        i["state"]["flaggedWatched"] = json!(if on { 1 } else { 0 });
                        i["state"]["timesWatched"] = json!(if on { 1 } else { 0 });
                        if let Some(a) = &all {
                            i["state"]["watchedIds"] = json!(if on { a.clone() } else { vec![] });
                        }
                    }
                    cx.notify();
                    cx.spawn(async move |this, cx| {
                        let r = api::call::<Value>("library_set_watched", json!({ "meta": f, "videoId": Value::Null, "watched": on, "allVideos": all })).await;
                        let _ = this.update(cx, |d, cx| {
                            match r {
                                Ok(item) if !item.is_null() => {
                                    d.item = Some(item);
                                    cx.notify();
                                }
                                _ => d.refresh_item(cx),
                            }
                            Nav::toast(if on { "Marked as watched".into() } else { "Marked as not watched".into() }, cx);
                        });
                        crate::views::detail::library_changed();
                    })
                    .detach();
                })))
            })
            .child({
                let r = json!({ "id": base_id, "type": m.kind, "name": m.name, "poster": m.poster, "background": m.background, "logo": m.logo });
                bits::act("d-fav", if is_fav { "i-heart-on" } else { "i-heart" }, "Favourite", is_fav.then(|| gpui::rgb(0xff5d73).into())).on_click(cx.listener(move |d, _, _, cx| {
                    bits::popped("d-fav");
                    let mut list = d.favs.clone().unwrap_or_default();
                    let id = r["id"].clone();
                    let now = list.iter().any(|x| x["id"] == id);
                    if now {
                        list.retain(|x| x["id"] != id);
                    } else {
                        let mut e = r.clone();
                        e["at"] = json!(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64);
                        list.insert(0, e);
                    }
                    d.favs = Some(list.clone());
                    cx.notify();
                    cx.spawn(async move |_, cx| {
                        let r = api::call::<Value>("crew_social", json!({ "method": "PUT", "path": "/v1/favs", "body": { "favs": list } })).await;
                        let _ = cx.update(|cx| Nav::toast(match r { Err(e) => e, Ok(_) if now => "Removed from your favourites".into(), Ok(_) => "Added to your favourites".into() }, cx));
                    })
                    .detach();
                }))
            })
            .child(bits::act("d-party", "i-party", "Party", None).on_click({
                let m = m.clone();
                move |_, _, cx| Nav::plan_party(&m, cx)
            }))
            // save it to watch offline (a film, or the episode the play button would play)
            .child(bits::act("d-dl", "i-down", "Download", None).on_click({
                let m = m.clone();
                let v = dl_video.clone();
                move |_, _, cx| crate::playback::download(m.clone(), v.clone(), cx)
            }))
            .child(bits::act("d-share", "i-share", "Share", None).on_click({
                let m = m.clone();
                move |_, _, cx| {
                    let url = couch::commands::share_link(m.kind.clone(), m.id.clone(), m.name.clone());
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(url));
                    Nav::toast("Link copied. Paste it anywhere".into(), cx);
                }
            }));

        // ------------------------------------------------- what it is, and who made it
        let names = |v: &Value| -> Vec<(String, Option<u64>)> { v.as_array().into_iter().flatten().filter_map(|c| Some((c["name"].as_str().or(c.as_str())?.to_string(), c["id"].as_u64()))).collect() };
        let line = |label: &'static str, who: Vec<(String, Option<u64>)>| {
            (!who.is_empty()).then(|| {
                let n = who.len();
                div()
                    .flex()
                    .text_size(px(14.))
                    .line_height(px(21.))
                    .child(div().flex_none().w(px(76.)).font_weight(FontWeight::SEMIBOLD).child(label))
                    .child(div().flex().flex_wrap().text_color(theme::label2()).children(who.into_iter().enumerate().map(|(i, (nm, pid))| {
                        let n2 = nm.clone();
                        div()
                            .id(SharedString::from(format!("who-{label}-{i}")))
                            .cursor_pointer()
                            .hover(|s| s.text_color(theme::text()))
                            .on_click(move |_, _, cx| Nav::go(crate::Route::Person(n2.clone(), pid), cx))
                            .mr(px(5.))
                            .child(if i + 1 < n { format!("{nm},") } else { nm })
                    })))
            })
        };
        let first = |v: Vec<(String, Option<u64>)>, n: usize| v.into_iter().take(n).collect::<Vec<_>>();
        let f = full.clone().unwrap_or_default();
        let cast = first(if ex["cast"].as_array().map_or(false, |c| !c.is_empty()) { names(&ex["cast"]) } else { names(&f["cast"]) }, 3);
        let made = if m.kind == "series" {
            first(if ex["creators"].as_array().map_or(false, |c| !c.is_empty()) { names(&ex["creators"]) } else { names(&f["writer"]) }, 2)
        } else {
            first(if ex["directors"].as_array().map_or(false, |c| !c.is_empty()) { names(&ex["directors"]) } else { names(&f["director"]) }, 2)
        };
        let words = m.description.clone().filter(|d| !d.is_empty()).or(ex["overview"].as_str().map(|s| s.to_string()));
        let studio = self.studio.clone().map(|(cid, cname, _, _)| {
            let n2 = cname.clone();
            div().flex().text_size(px(14.)).line_height(px(21.)).child(div().flex_none().w(px(76.)).font_weight(FontWeight::SEMIBOLD).child("Studio")).child(
                div().id("d-studio").cursor_pointer().text_color(theme::label2()).hover(|s| s.text_color(theme::text())).on_click(move |_, _, cx| Nav::go(crate::Route::Studio(cid, n2.clone()), cx)).child(cname),
            )
        });
        let about = div()
            .flex()
            .gap(px(56.))
            .mt(px(26.))
            .child(
                div()
                    .w(px((inner - 56.) * 0.59))
                    .flex_none()
                    .children(ex["tagline"].as_str().map(|t| div().mb(px(12.)).font_family(theme::quote()).italic().text_size(px(20.)).line_height(px(27.)).text_color(theme::white(0.93)).child(t.to_string())))
                    .children(words.map(|d| div().text_size(px(15.5)).line_height(px(24.)).line_clamp(6).text_ellipsis().text_color(theme::white(0.86)).child(d)))
                    // friends left something in it: their faces, and that it's waiting
                    .children(super::moments::waiting(&self.moments).map(|(faces, t)| {
                        div().mt(px(18.)).flex().items_center().gap(px(10.)).child(bits::faces(&faces, 26.)).child(div().text_size(px(14.5)).font_weight(FontWeight::MEDIUM).text_color(theme::white(0.86)).child(t))
                    }))
                    .when(seen_it, |d| {
                        d.child(div().mt(px(20.)).child(self.stars(&m, cx))).when(self.writing, |d| {
                            d.child(
                                div()
                                    .mt(px(12.))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(div().flex_1().h(px(44.)).px(px(16.)).flex().items_center().rounded_full().bg(theme::surface2()).child(self.review_text.clone()))
                                    .child(bits::pill("d-post", None, "Post", bits::Look::White, 44.).on_click(cx.listener(|d, _, _, cx| d.post_review(cx)))),
                            )
                        })
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .children(line("Cast", cast))
                    .children(line(if m.kind == "series" { "Creator" } else { "Director" }, made))
                    .children(studio)
                    .children(super::after::stay(&ex).map(|t| {
                        div().flex().text_size(px(14.)).line_height(px(21.)).child(div().flex_none().w(px(76.)).font_weight(FontWeight::SEMIBOLD).child("Stay")).child(div().flex_1().min_w_0().text_color(theme::label2()).child(t))
                    }))
                    .children(self.book.as_ref().map(|b| {
                        let one = &b["books"][0];
                        let name = b["series"].as_str().or(one["title"].as_str()).unwrap_or("").to_string();
                        div()
                            .flex()
                            .text_size(px(14.))
                            .line_height(px(21.))
                            .child(div().flex_none().w(px(76.)).font_weight(FontWeight::SEMIBOLD).child("Based on"))
                            .child(
                                div()
                                    .id("d-based")
                                    .flex_1()
                                    .min_w_0()
                                    .cursor_pointer()
                                    .text_color(theme::label2())
                                    .hover(|s| s.text_color(theme::text()))
                                    .on_click(cx.listener(|d, _, _, cx| {
                                        d.part = Some(Part::Novel);
                                        cx.notify();
                                    }))
                                    .child(match one["author"].as_str() {
                                        Some(a) => format!("{name} by {a}"),
                                        None => name,
                                    }),
                            )
                    }))
                    .when(!kw.is_empty(), |d| {
                        d.child(div().mt(px(9.)).flex().flex_wrap().gap(px(7.)).children(kw.iter().take(6).map(|k| {
                            let mut c = k.split(" (").next().unwrap_or(k).chars();
                            let k = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
                            div().h(px(31.)).px(px(13.)).rounded_full().bg(theme::surface2()).flex().items_center().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child(k)
                        })))
                    }),
            );

        // ------------------------------------------------- what your friends said
        let said: Vec<&Value> = self.reviews.iter().filter(|r| r["text"].as_str().map_or(false, |t| !t.is_empty()) || r["rating"].is_number()).collect();
        let me = self.me_id();
        let reviews = (!said.is_empty()).then(|| {
            let cards = said.into_iter().map(|r| {
                let mine = r["who"].as_str() == Some(me.as_str());
                let who = if mine { "You".to_string() } else { r["name"].as_str().unwrap_or("Someone").to_string() };
                let wid = r["who"].as_str().unwrap_or("").to_string();
                let text = r["text"].as_str().filter(|t| !t.is_empty()).map(|t| crate::playback::own_words(t, 34));
                let rev = r["id"].as_str().unwrap_or("").to_string();
                let liked = r["liked"].as_bool() == Some(true);
                let likes = r["likes"].as_i64().unwrap_or(0);
                let (rev2, about, about2) = (rev.clone(), wid.clone(), wid.clone());
                let red: gpui::Hsla = gpui::rgb(0xff5d73).into();
                let group = SharedString::from(format!("rv-g-{rev}"));
                let heart = div()
                    .id(SharedString::from(format!("rv-like-{rev}")))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if liked { red } else { theme::label2().into() })
                    .when(!mine, |d| {
                        d.cursor_pointer().hover(|s| s.opacity(0.7)).on_click(cx.listener(move |d, _, _, cx| {
                            if !crate::ui::rows::dragged() {
                                d.review_act(rev.clone(), about.clone(), false, !liked, cx)
                            }
                        }))
                    })
                    .child(icon(if liked { "i-heart-on" } else { "i-heart" }, 15.).text_color(if liked { red } else { theme::label2().into() }))
                    .children((likes > 0).then(|| likes.to_string()));
                let long = text.is_some();
                // who, their stars under the name, and a heart: as narrow as that is
                let head = div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(bits::avatar(r["avatar"].as_str(), &who, 34.))
                    .child(
                        div()
                            .id(SharedString::from(format!("rv-{rev2}")))
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .cursor_pointer()
                            .on_click(move |_, _, cx| {
                                if !crate::ui::rows::dragged() {
                                    Nav::go(crate::Route::Member(wid.clone()), cx)
                                }
                            })
                            .child(div().max_w(px(150.)).truncate().text_size(px(14.)).line_height(px(17.)).font_weight(FontWeight::SEMIBOLD).child(who))
                            .children(r["rating"].as_i64().filter(|n| *n > 0).map(|n| crate::ui::poster::stars(n, 13.))),
                    )
                    // (yours, and nobody has liked it yet: no heart)
                    .when(!mine || likes > 0, |d| d.child(div().flex_1().min_w(px(4.))).child(heart));
                div()
                    .group(group.clone())
                    .relative()
                    .flex_none()
                    .when(long, |d| d.min_w(px(210.)).max_w(px(300.)))
                    .p(px(13.))
                    .rounded(px(14.))
                    .bg(gpui::rgb(0x161616))
                    .flex()
                    .flex_col()
                    .gap(px(9.))
                    .child(head)
                    .children(text.map(|t| div().when(!crate::playback::is_rtl(&t), |d| d.font_family(theme::quote()).italic()).text_size(px(16.)).line_height(px(21.)).text_color(theme::white(0.92)).child(crate::ui::emoji::text(&t, 16.))))
                    // a way to report what somebody wrote (once the pointer's on it)
                    .when(long && !mine, |d| {
                        d.child(
                            div()
                                .id(SharedString::from(format!("rv-rep-{rev2}")))
                                .absolute()
                                .right(px(6.))
                                .bottom(px(5.))
                                .px(px(7.))
                                .py(px(3.))
                                .bg(gpui::rgb(0x161616))
                                .rounded(px(7.))
                                .text_size(px(12.))
                                .line_height(px(14.))
                                .text_color(theme::label3())
                                .opacity(0.)
                                .group_hover(group, |s| s.opacity(1.))
                                .cursor_pointer()
                                .hover(|s| s.text_color(theme::text()))
                                .on_click(cx.listener(move |d, _, _, cx| d.review_act(rev2.clone(), about2.clone(), true, false, cx)))
                                .child("Report"),
                        )
                    })
                    .into_any_element()
            });
            let key = format!("reviews-{id}");
            div().mt(px(30.)).mx(px(-g)).child(crate::ui::rows::scroller(key.clone(), div().id(SharedString::from(key)).overflow_x_scroll().flex().items_start().gap(px(10.)).px(px(g)).children(cards)))
        });

        // ------------------------------------------------- episodes, more like it, who's in it
        let eps: Vec<&Value> = full.as_ref().map(|f| playback::ordered(f)).unwrap_or_default();
        let recs: Vec<Meta> = match ex["recommendations"].as_array().filter(|c| !c.is_empty()) {
            Some(r) => self.recs.clone().unwrap_or_else(|| r.iter().filter_map(|r| serde_json::from_value(r.clone()).ok()).collect()),
            None => vec![],
        };
        let has_cast = ex["cast"].as_array().map_or(false, |c| !c.is_empty());
        let mut tabs: Vec<Part> = vec![];
        if m.kind == "series" && !eps.is_empty() {
            tabs.push(Part::Episodes);
        }
        if !recs.is_empty() {
            tabs.push(Part::More);
        }
        // (not before the rest has come: it's never the one that opens by itself)
        if self.book.is_some() && (self.full.is_some() || self.extra.is_some()) {
            tabs.push(Part::Novel);
        }
        if has_cast {
            tabs.push(Part::Cast);
        }
        let on = self.part.filter(|p| tabs.contains(p)).or(tabs.iter().copied().find(|t| *t != Part::Novel)).or(tabs.first().copied());
        let key = format!("dt-{id}");
        let bar = (!tabs.is_empty()).then(|| {
            let at = on.and_then(|o| tabs.iter().position(|t| *t == o)).unwrap_or(0);
            let (x, w) = PARTS_AT.with(|p| p.borrow()[at]);
            // the line over them slides to the one you pick
            let ln = (w > 0.).then(|| {
                let (l, wd) = (spring::px_to(&format!("{key}~x"), x, 0.34, 0.85), spring::px_to(&format!("{key}~w"), w, 0.34, 0.85));
                div().absolute().top_0().left(px(l)).w(px(wd)).h(px(3.)).rounded_full().bg(gpui::white())
            });
            div()
                .relative()
                .mt(px(34.))
                .mb(px(18.))
                .flex()
                .gap(px(28.))
                .child(gpui::canvas(|b, _, _| PARTS_X.with(|p| p.set(f32::from(b.origin.x))), |_, _, _, _| {}).absolute().size_full())
                .children(ln)
                .children(tabs.iter().enumerate().map(|(i, t)| {
                    let t = *t;
                    let sel = Some(t) == on;
                    div()
                        .id(("part", i))
                        .relative()
                        .pt(px(12.))
                        .text_size(px(17.5))
                        .line_height(px(24.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .text_color(if sel { theme::text() } else { theme::label3() })
                        .when(!sel, |d| d.hover(|s| s.text_color(theme::label2())))
                        .child(
                            gpui::canvas(
                                move |b, _, _| {
                                    let x = f32::from(b.origin.x) - PARTS_X.with(|p| p.get());
                                    PARTS_AT.with(|p| p.borrow_mut()[i] = (x, f32::from(b.size.width)));
                                },
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .left_0()
                            .top_0()
                            .size_full(),
                        )
                        .on_click({
                            let key = key.clone();
                            cx.listener(move |d, _, _, cx| {
                                if d.part != Some(t) {
                                    d.part = Some(t);
                                    spring::set(&format!("{key}~in"), 0.);
                                }
                                cx.notify();
                            })
                        })
                        .child(match t {
                            Part::Episodes => "Episodes",
                            Part::Novel => match self.book.as_ref() {
                                Some(b) if b["books"].as_array().map_or(0, |x| x.len()) > 1 => "Books",
                                Some(b) if b["kind"] == "light novel" => "Light Novel",
                                _ => "Book",
                            },
                            Part::More => "More Like This",
                            Part::Cast => "Cast",
                        })
                }))
        });
        let arrive = spring::enter(&format!("{key}~in"), 0.35);
        let under = on.map(|o| {
            div().relative().opacity(spring::cl(arrive)).top(px((1. - arrive) * 12.)).child(match o {
                Part::Episodes => self.episodes(&m, &eps, inner, window, cx),
                Part::Novel => self.novel(inner, cx).unwrap_or(div().into_any_element()),
                Part::More => {
                    // as many as fit across, the same size as on every other page
                    let gap = 10.;
                    let cols = ((inner + gap) / (poster::W + gap)).floor().max(2.);
                    let w = (inner - (cols - 1.) * gap) / cols;
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(gap))
                        .children(recs.iter().enumerate().map(|(i, r)| {
                            let rr = r.clone();
                            poster::poster_to(format!("rec/{id}/{i}/{}", r.id), r, w, move |_, _, cx| open_rec(&rr, cx))
                        }))
                        .into_any_element()
                }
                Part::Cast => div()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(12.))
                    .gap_y(px(22.))
                    .children(ex["cast"].as_array().into_iter().flatten().take(24).map(|c| {
                        let nm = c["name"].as_str().unwrap_or("").to_string();
                        let (pn, pid) = (nm.clone(), c["id"].as_u64());
                        let id = SharedString::from(format!("cast-{nm}"));
                        let (up, down) = spring::feel(&id);
                        let (s, y) = (92., spring::rise(up, down, 5.));
                        let d = div()
                            .id(id.clone())
                            .cursor_pointer()
                            .on_click(move |_, _, cx| Nav::go(crate::Route::Person(pn.clone(), pid), cx))
                            .flex_none()
                            .w(px((inner - 7. * 12.) / 8.))
                            .flex()
                            .flex_col()
                            .items_center()
                            .child(div().relative().top(px(y)).h(px(98.)).flex().items_center().child(match c["profile"].as_str() {
                                Some(u) => img(crate::net::face(u, 98.)).size(px(s)).into_any_element(),
                                None => bits::avatar(None, &nm, s).into_any_element(),
                            }))
                            .child(div().mt(px(8.)).text_size(px(13.5)).line_height(px(18.)).font_weight(FontWeight::SEMIBOLD).text_center().line_clamp(2).text_ellipsis().child(nm))
                            .children(c["character"].as_str().filter(|s| !s.is_empty()).map(|ch| div().w_full().truncate().text_size(px(12.5)).text_center().text_color(theme::label2()).child(ch.to_string())));
                        spring::hot(d, &id)
                    }))
                    .into_any_element(),
            })
        });

        let body = div()
            .relative()
            .px(px(g))
            // (up over the picture's foot; a trailer pushes it out of the way)
            .mt(px(spring::lerp(-196., 0., th)))
            .pb(px(70.))
            .opacity(1. - th)
            .flex()
            .flex_col()
            .child(part(0).h(px(132.)).flex().items_end().child(title))
            .child(part(1).mt(px(15.)).text_size(px(14.5)).line_height(px(20.)).font_weight(FontWeight::MEDIUM).text_color(theme::white(0.82)).child(bits::dots(facts)))
            .child(part(2).mt(px(20.)).child(acts))
            .child(part(3).child(about))
            // back after a while: what the last few were about
            .children(full.as_ref().zip(self.item.as_ref()).and_then(|(f, i)| super::recap::of(f, i, couch::db::now_ms())).map(|(away, eps)| part(3).mt(px(34.)).child(super::recap::view(&away, &eps, inner))))
            .children(reviews.map(|r| part(4).child(r)))
            .children(bar.map(|b| part(5).child(b)))
            .children(under.map(|u| part(6).child(u)));

        div()
            .id("detail")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(crate::ui::smooth::wheel(&self.scroll, "detail"))
            .child(picture)
            .child(body)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Episodes,
    Novel,
    More,
    Cast,
}

thread_local! {
    /// which novel each title comes from (None: none), for as long as couch is open
    static BOOKS: std::cell::RefCell<std::collections::HashMap<String, Option<Value>>> = Default::default();
    /// where the words Episodes / More Like This / Cast sit (their left edge in the line, their width)
    static PARTS_AT: std::cell::RefCell<[(f32, f32); 4]> = const { std::cell::RefCell::new([(0., 0.); 4]) };
    static PARTS_X: std::cell::Cell<f32> = const { std::cell::Cell::new(0.) };
}

/// How tall the picture is on a title's page `w` wide (a trailer makes it the whole window).
pub fn art_height(w: f32, window_h: f32, theater: f32) -> f32 {
    spring::lerp((w * 0.5).min(window_h * 0.8), window_h, theater).round()
}

impl Detail {
    /// The novel it comes from: the book, what it's about, and where to read it. A series stands in a row
    /// under it, in order; pick one and it opens.
    fn novel(&self, inner: f32, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        const W: f32 = 136.;
        const H: f32 = 206.;
        let b = self.book.as_ref()?;
        let books = b["books"].as_array()?;
        let at = self.book_at.min(books.len().checked_sub(1)?);
        let n = &books[at];
        let title = n["title"].as_str()?.to_string();
        let url = n["read"].as_str().or(n["link"].as_str()).unwrap_or("").to_string();
        let free = n["read"].is_string();
        let light = b["kind"] == "light novel";
        let many = |n: u64, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
        let line = [n["author"].as_str().map(String::from), n["year"].as_u64().map(|y| y.to_string()), n["pages"].as_u64().map(|p| many(p, "page")), n["volumes"].as_u64().map(|v| many(v, "volume"))].into_iter().flatten().collect::<Vec<_>>().join(" · ");
        let says = match (b["series"].as_str(), books.len()) {
            (Some(s), k) if k > 1 => format!("{s}, book {} of {k}", n["n"].as_u64().unwrap_or(at as u64 + 1)),
            _ => if light { "The light novel" } else { "The book" }.to_string(),
        };
        // a book standing there: its cover, the fold by the spine, the pages behind
        let stand = |key: String, cover: &str, w: f32, h: f32, by: f32| {
            let (up, down) = spring::feel(&key);
            let (y, l) = (spring::rise(up, down, by), spring::cl(up - down));
            let page = w * 0.03;
            div()
                .absolute()
                .top(px(y))
                .left_0()
                .w(px(w))
                .h(px(h))
                .child(div().absolute().top(px(page * 0.7)).bottom(px(page * 0.7)).left(px(4.)).right(px(-page)).rounded(px(2.)).bg(gpui::linear_gradient(90., gpui::linear_color_stop(gpui::rgb(0x8d877a), 0.9), gpui::linear_color_stop(gpui::rgb(0xe9e3d3), 1.))).shadow(vec![bits::drop(8. + 8. * l, 20. + 16. * l, 0.55)]))
                .child(
                    div().absolute().size_full().rounded(px(4.)).child(
                        bits::filled(4.)
                            .bg(theme::surface2())
                            // (covers come a little narrower or wider: better a hair stretched than the author cut off)
                            .child(img(crate::net::fit(cover, w)).absolute().size_full().rounded(px(3.)).object_fit(ObjectFit::Fill))
                            .child(div().absolute().top_0().left_0().h_full().w(px(w * 0.035)).bg(gpui::linear_gradient(90., gpui::linear_color_stop(theme::white(0.16), 0.), gpui::linear_color_stop(theme::white(0.02), 1.))))
                            .child(div().absolute().top_0().left(px(w * 0.035)).h_full().w(px(w * 0.045)).bg(gpui::linear_gradient(90., gpui::linear_color_stop(theme::black(0.42), 0.), gpui::linear_color_stop(theme::black(0.), 1.)))),
                    ),
                )
        };
        let arrive = spring::enter(&format!("book-{}-{at}", self.base.id), 0.34);
        let u1 = url.clone();
        let main = spring::hot(
            div().id("book-main").relative().flex_none().w(px(W)).h(px(H)).cursor_pointer().on_click(move |_, _, cx| cx.open_url(&u1)).child(stand("book-main".into(), n["cover"].as_str().unwrap_or(""), W, H, 6.)),
            "book-main",
        );
        let row = (books.len() > 1).then(|| {
            // (it slides out under the card's edge; the room above and below is for a book coming up, and its shadow)
            let line = div()
                .id("book-row")
                .overflow_x_scroll()
                .mt(px(8.))
                .pt(px(22.))
                .pb(px(28.))
                .mb(px(-28.))
                .pr(px(24.))
                .flex()
                .gap(px(15.))
                .children(books.iter().enumerate().map(|(i, x)| {
                    let key = format!("book-{i}");
                    let on = spring::to(&format!("{key}~on"), if i == at { 1. } else { 0. }, 0.3, 1.);
                    let up = spring::cl(spring::feel(&key).0);
                    let d = div()
                        .id(SharedString::from(key.clone()))
                        .relative()
                        .flex_none()
                        .w(px(62.))
                        .h(px(94.))
                        .cursor_pointer()
                        .opacity(0.45 + 0.55 * on.max(up).clamp(0., 1.))
                        .tooltip(crate::ui::tip(x["title"].as_str().unwrap_or("").to_string()))
                        .on_click(cx.listener(move |d, _, _, cx| {
                            if !crate::ui::rows::dragged() {
                                d.book_at = i;
                                cx.notify();
                            }
                        }))
                        .child(stand(key.clone(), x["cover"].as_str().unwrap_or(""), 62., 94., 5.))
                        // (the one that's open)
                        .child(div().absolute().bottom(px(-11.)).left(px(25.)).w(px(12.)).h(px(3.)).rounded_full().bg(gpui::white()).opacity(spring::cl(on)));
                    spring::hot(d, &key)
                }));
            crate::ui::rows::strip(format!("books-{}", self.base.id), line).mr(px(-24.))
        });
        Some(
            div()
                .w(px(inner))
                .rounded(px(18.))
                .bg(gpui::rgb(0x141414))
                .p(px(24.))
                .flex()
                .gap(px(28.))
                .child(main)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .opacity(spring::cl(arrive))
                                .child(div().text_size(px(13.5)).line_height(px(18.)).font_weight(FontWeight::MEDIUM).text_color(theme::label2()).child(says))
                                .child(div().mt(px(3.)).text_size(px(24.)).line_height(px(30.)).font_weight(FontWeight::BOLD).line_clamp(2).text_ellipsis().child(title))
                                .child(div().mt(px(3.)).text_size(px(14.)).line_height(px(20.)).text_color(theme::label2()).child(line))
                                .children(n["about"].as_str().map(|a| div().mt(px(11.)).max_w(px(720.)).text_size(px(15.)).line_height(px(23.)).line_clamp(4).text_ellipsis().text_color(theme::white(0.86)).child(a.to_string())))
                                .child(
                                    div().mt(px(15.)).flex().child(
                                        bits::pill("book-go", None, if free { "Read It Free" } else { "Find the Book" }, if free { bits::Look::White } else { bits::Look::Glass }, 38.)
                                            .tooltip(crate::ui::tip(if free { "All of it, on Project Gutenberg" } else if light { "On AniList" } else { "On Open Library: borrow it, or where to buy it" }))
                                            .on_click(move |_, _, cx| cx.open_url(&url)),
                                    ),
                                ),
                        )
                        .children(row),
                )
                .into_any_element(),
        )
    }

    /// The season you're in, three across; seasons to pick from when there's more than one.
    fn episodes(&self, m: &Meta, eps: &[&Value], inner: f32, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        const GAP: f32 = 16.;
        let Some(f) = self.full.clone() else { return div().into_any_element() };
        let ss = seasons(&f);
        let cur = self.season.unwrap_or(ss.first().copied().unwrap_or(1));
        let watched = self.watched();
        let today = chrono_now();
        let back_art = m.background.clone().map(|u| sized(&u, "w780"));
        // the next one to watch: its tick always shows, so marking it is one click
        let next_up: Option<String> = eps.iter().filter(|v| v["season"].as_i64().unwrap_or(0) > 0 && released(v, &today)).filter_map(|v| v["id"].as_str()).find(|id| !watched.contains(id)).map(String::from);
        let sid = f["id"].as_str().unwrap_or(&self.base.id).to_string();
        let w = ((inner - GAP * 2.) / 3.).floor();
        let h = (w * 9. / 16.).round();
        let vh = window.viewport_size().height;
        let base = self.base.id.clone();
        let chips = (ss.len() > 1).then(|| {
            let id = SharedString::from(format!("seasons-{base}"));
            div().mb(px(20.)).child(crate::ui::rows::scroller(id.clone(), div().id(id).overflow_x_scroll().flex().gap(px(8.)).py(px(2.)).children(ss.iter().map(|s| {
                let s = *s;
                bits::pill(SharedString::from(format!("s-{base}-{s}")), None, if s == 0 { "Specials".to_string() } else { format!("Season {s}") }, if s == cur { bits::Look::White } else { bits::Look::Card }, 36.)
                    .on_click(cx.listener(move |d, _, _, cx| {
                        if !crate::ui::rows::dragged() {
                            d.season = Some(s);
                            cx.notify();
                        }
                    }))
            }))))
        });
        let list: Vec<&Value> = eps.iter().copied().filter(|v| v["season"].as_i64().unwrap_or(0) == cur).collect();
        let card = |v: &Value, cx: &mut Context<Self>| {
            let vid = v["id"].as_str().unwrap_or("").to_string();
            let n = v["episode"].as_i64().or(v["number"].as_i64()).unwrap_or(0);
            let seen = watched.contains(vid.as_str());
            let future = !released(v, &today);
            let p = self.progress(Some(&vid));
            // under 10% to go: it's as good as watched
            let nearly = p >= 0.9;
            let p = if nearly { 0. } else { p };
            let left = if nearly { None } else { self.left(Some(&vid)) };
            let imdb = api::imdb_episode(&vid);
            let thumb = v["thumbnail"].as_str().map(|s| s.to_string()).or(imdb.clone()).or(back_art.clone()).map(|u| crate::net::fit(&u, w));
            let alt = imdb.or(back_art.clone()).map(|u| crate::net::fit(&u, w));
            let (mm, play_id, tick_id, f2) = (m.clone(), vid.clone(), vid.clone(), f.clone());
            let is_next = next_up.as_deref() == Some(vid.as_str());
            let key = SharedString::from(format!("ep-{vid}"));
            let (up, down) = if future { (0., 0.) } else { spring::feel(&key) };
            // (it has its tick on it: it stays put under the pointer)
            let (l, off) = (spring::cl(up), spring::cl(up - down));
            let show = seen || is_next || l > 0.01;
            let pic = div()
                .id(key.clone())
                .relative()
                .w(px(w))
                .h(px(h))
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    if !future {
                        Nav::play_episode(&mm, play_id.clone(), cx)
                    }
                })
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .w_full()
                        .h_full()
                        .rounded(px(8.))
                        .child(
                            bits::filled(8.)
                                .bg(theme::surface2())
                                .children(thumb.map(|u| {
                                    let alt = alt.clone().filter(|a| a != &u);
                                    img(u).absolute().top_0().left_0().size_full().rounded(px(7.)).object_fit(ObjectFit::Cover).with_fallback(move || match alt.clone() {
                                        Some(a) => img(a).size_full().object_fit(ObjectFit::Cover).into_any_element(),
                                        None => div().into_any_element(),
                                    })
                                }))
                                .when(off > 0.01, |d| d.child(div().absolute().size_full().rounded(px(7.)).bg(theme::white(0.07 * off))))
                                .when(seen, |d| d.child(div().absolute().size_full().rounded(px(7.)).bg(theme::black(0.42))))
                                .children(left.map(|t| bits::glass(div()).absolute().left(px(10.)).bottom(px(12.)).h(px(24.)).px(px(9.)).rounded_full().flex().items_center().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).child(t)))
                                .when(p > 0.01, |d| d.child(div().absolute().left_0().bottom_0().w_full().h(px(3.)).bg(theme::white(0.25)).child(div().h_full().w(gpui::relative(p as f32)).bg(gpui::white()))))
                        )
                        // a play button comes up with the picture
                        .when(l > 0.01 && !future, |d| {
                            d.child(
                                div().absolute().size_full().flex().items_center().justify_center().opacity(l).child(bits::glass(div()).size(px(46.)).rounded_full().flex().items_center().justify_center().child(icon("i-play", 18.))),
                            )
                        })
                        .when(!future && show, |d| {
                            d.child(
                                div()
                                    .id(SharedString::from(format!("tick-{vid}")))
                                    .absolute()
                                    .top(px(8.))
                                    .right(px(8.))
                                    .size(px(28.))
                                    .rounded_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .opacity(if seen || is_next { 1. } else { l })
                                    .when(seen, |d| d.bg(gpui::white()))
                                    .when(!seen, |d| bits::glass(d))
                                    .tooltip(crate::ui::tip(if seen { "Mark as not watched" } else { "Mark as watched" }))
                                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.stop_propagation();
                                        let (f, vid) = (f2.clone(), tick_id.clone());
                                        cx.spawn(async move |this, cx| {
                                            let _ = api::call::<Value>("library_set_watched", json!({ "meta": *f, "videoId": vid, "watched": !seen })).await;
                                            let _ = this.update(cx, |d, cx| d.refresh_item(cx));
                                        })
                                        .detach();
                                    }))
                                    .child(icon("i-check", 14.).text_color(if seen { gpui::black() } else { gpui::white() })),
                            )
                        }),
                );
            div()
                .w(px(w))
                .flex_none()
                .when(future, |d| d.opacity(0.45))
                .when(!future && super::filler::passed(&sid, v), |d| d.opacity(0.5))
                .child(spring::hot(pic, &key))
                .child(
                    div()
                        .mt(px(10.))
                        .flex()
                        .gap(px(8.))
                        .text_size(px(14.5))
                        .line_height(px(20.))
                        .child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(format!("{n}. {}", playback::episode_name(v))))
                        .children(super::filler::of(&sid, v).map(|k| div().flex_none().text_color(theme::label3()).child(if k == super::filler::Is::Filler { "Filler" } else { "Part filler" }))),
                )
                .children(if future { v["released"].as_str().and_then(|r| r.get(..10)).map(|r| format!("Out {}", crate::views::calendar::pretty(r))) } else { None }.or_else(|| v["overview"].as_str().or(v["description"].as_str()).map(String::from)).map(|o| {
                    div().mt(px(2.)).text_size(px(13.)).line_height(px(19.)).line_clamp(2).text_ellipsis().text_color(theme::label2()).child(o)
                }))
        };
        // (only the rows on the screen are made at all: a season can have seven hundred and fifty)
        let words = |v: &Value| !released(v, &today) || v["overview"].as_str().or(v["description"].as_str()).is_some_and(|o| !o.is_empty());
        let rows: Vec<(f32, &[&Value])> = list.chunks(3).map(|r| (h + 30. + if r.iter().any(|v| words(v)) { 40. } else { 0. }, r)).collect();
        let grid = crate::ui::lazy::rows(format!("eps-{base}"), &self.scroll, vh, 24., &rows, window, |r| div().flex().gap(px(GAP)).children(r.iter().map(|v| card(v, cx)).collect::<Vec<_>>()));
        // a long anime: step over what isn't from the manga
        let skip = super::filler::any(&sid).then(|| {
            let on = super::filler::skipping(&sid);
            let here = super::filler::count(&sid, cur);
            let id = sid.clone();
            div()
                .mb(px(20.))
                .flex()
                .items_center()
                .gap(px(14.))
                .child(bits::pill(SharedString::from(format!("d-filler-{base}")), on.then_some("i-check"), if on { "Skipping Filler" } else { "Skip Filler" }, if on { bits::Look::White } else { bits::Look::Card }, 36.).on_click(cx.listener(move |_, _, _, cx| {
                    super::filler::set_skip(&id, !super::filler::skipping(&id));
                    cx.notify();
                })))
                .child(div().text_size(px(13.5)).text_color(theme::label3()).child(match here {
                    0 => "None in this season. List by SkipTheFiller".to_string(),
                    1 => "1 episode here isn't from the manga. List by SkipTheFiller".to_string(),
                    n => format!("{n} episodes here aren't from the manga. List by SkipTheFiller"),
                }))
        });
        div().children(chips).children(skip).child(grid).into_any_element()
    }
}

/// TMDB recommendations carry tmdb: ids; find the real one first.
pub fn open_rec(r: &Meta, cx: &mut gpui::App) {
    if !r.id.starts_with("tmdb:") {
        return Nav::detail(r, cx);
    }
    let r = r.clone();
    cx.spawn(async move |cx| {
        let res = api::call::<Value>("tmdb_resolve", json!({ "kind": r.kind, "id": r.id })).await;
        let _ = cx.update(|cx| match res {
            Ok(v) => {
                let mut m = r.clone();
                m.id = v["id"].as_str().unwrap_or(&r.id).to_string();
                m.kind = v["type"].as_str().unwrap_or(&r.kind).to_string();
                Nav::detail(&m, cx)
            }
            Err(e) => Nav::toast(e, cx),
        });
    })
    .detach();
}

