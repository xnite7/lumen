//! Search, the way Netflix does it: what you're probably typing is guessed
//! as you go (IMDb's suggestions know what people usually mean, typos and
//! all), the closest titles come first, with the people and titles around
//! them, and "more like" the top match follows. Empty: your recent searches,
//! things to explore, what's popular. The box itself is in the bar (bar.rs):
//! it opens out of the search button.
use crate::api::{self, Meta};
use crate::host;
use crate::theme;
use crate::ui::{bits, input::{Changed, Submitted, TextInput}, poster, spring};
use crate::Nav;
use futures::StreamExt;
use gpui::{div, prelude::*, px, AnyElement, Context, Entity, FontWeight, ScrollHandle, Task, Window};
use serde_json::{json, Value};
use std::time::Duration;

pub struct Search {
    pub input: Entity<TextInput>,
    results: Vec<Meta>,
    recents: Vec<String>,
    searching: bool,
    pending: Option<Task<()>>,
    req: u64,
    scroll: ScrollHandle,
    /// titles offered while you type (before the full search lands)
    suggest: Vec<Value>,
    suggest_for: String,
    /// "did you mean …" when a search finds nothing
    meant: Option<String>,
    last_q: String,
    /// more like the top match: (its id, its name, the titles)
    like: Option<(String, String, Vec<Meta>)>,
    like_for: String,
    /// what's being watched now (the empty page)
    top: Vec<Meta>,
    /// things to look for that your sources can answer: (name, where it comes from)
    explore: Vec<(&'static str, super::catalog::Spec)>,
}

impl Search {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextInput::new("Movies, series, people", cx));
        cx.subscribe(&input, |s, _, _: &Changed, cx| s.changed(cx)).detach();
        cx.subscribe(&input, |s, _, _: &Submitted, cx| s.run(cx)).detach();
        let me = Self { input, results: vec![], recents: vec![], searching: false, pending: None, req: 0, scroll: ScrollHandle::new(), suggest: vec![], suggest_for: String::new(), meant: None, last_q: String::new(), like: None, like_for: String::new(), top: vec![], explore: vec![] };
        cx.spawn(async move |this, cx| {
            let r = api::call::<Vec<String>>("recents_get", json!({})).await.unwrap_or_default();
            let _ = this.update(cx, |s, cx| {
                s.recents = r;
                cx.notify();
            });
            let top = api::call::<Vec<Meta>>("hero_items", json!({})).await.unwrap_or_default();
            let _ = this.update(cx, |s, cx| {
                s.top = top.into_iter().take(24).collect();
                cx.notify();
            });
            let cats = api::call::<Vec<Value>>("catalogs_list", json!({})).await.unwrap_or_default();
            let has = |c: &Value, genre: &str| c["extra"].as_array().into_iter().flatten().any(|e| e["name"] == "genre" && e["options"].as_array().is_some_and(|o| o.iter().any(|x| x == genre)));
            let explore = EXPLORE
                .iter()
                .filter_map(|(name, genre, kind)| {
                    let c = cats.iter().find(|c| c["type"] == *kind && has(c, genre))?;
                    Some((*name, super::catalog::Spec { title: name.to_string(), catalog: c.clone(), genre: Some(genre.to_string()), ..Default::default() }))
                })
                .collect();
            let _ = this.update(cx, |s, cx| {
                s.explore = explore;
                cx.notify();
            });
        })
        .detach();
        me
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        let q = self.input.read(cx).content.trim().to_string();
        if q == self.last_q {
            // set from a suggestion or a recent: that search is already running
            return;
        }
        self.meant = None;
        if q.len() < 2 {
            self.suggest.clear();
        }
        // wait for a pause in typing; suggestions come first (they're quick)
        self.pending = Some(cx.spawn(async move |this, cx| {
            crate::timer::after(Duration::from_millis(110)).await;
            if q.len() >= 2 {
                let list = api::call::<Vec<Value>>("search_suggest", json!({ "query": q.clone() })).await.unwrap_or_default();
                let _ = this.update(cx, |s, cx| {
                    s.suggest = list;
                    s.suggest_for = q.clone();
                    cx.notify();
                });
            }
            crate::timer::after(Duration::from_millis(260)).await;
            let _ = this.update(cx, |s, cx| s.run(cx));
        }));
    }

    fn clear_recents(&mut self, cx: &mut Context<Self>) {
        self.recents.clear();
        cx.notify();
        cx.spawn(async move |_, _| {
            let _ = api::call::<Value>("recents_clear", json!({})).await;
        })
        .detach();
    }

    fn run(&mut self, cx: &mut Context<Self>) {
        let q = self.input.read(cx).content.trim().to_string();
        self.last_q = q.clone();
        self.req += 1;
        let my = self.req;
        self.results.clear();
        if q.len() < 2 {
            self.searching = false;
            cx.notify();
            return;
        }
        self.searching = true;
        cx.notify();
        let req_id = format!("s{my}-{}", std::process::id());
        let mut rx = host::listen("search");
        let rid = req_id.clone();
        cx.spawn(async move |this, cx| {
            let _ = api::call::<Value>("search_start", json!({ "query": q, "reqId": rid })).await;
            while let Some(c) = rx.next().await {
                if c["reqId"].as_str() != Some(req_id.as_str()) {
                    continue;
                }
                let done = c["finished"].as_bool() == Some(true);
                let metas: Vec<Meta> = c["metas"].as_array().into_iter().flatten().filter_map(|m| serde_json::from_value(m.clone()).ok()).collect();
                let alive = this
                    .update(cx, |s, cx| {
                        if s.req != my {
                            return false;
                        }
                        for m in metas {
                            if !m.name.is_empty() && !s.results.iter().any(|x| x.id == m.id) {
                                s.results.push(m);
                            }
                        }
                        if done {
                            s.searching = false;
                            if s.results.is_empty() {
                                s.ask_meant(cx);
                            }
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if done || !alive {
                    break;
                }
            }
        })
        .detach();
    }
}

/// letters and digits only, lowercase, no leading "the"/"a"
fn norm(t: &str) -> String {
    let t: String = t.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    t.strip_prefix("the ").or(t.strip_prefix("a ")).unwrap_or(&t).to_string()
}

/// how many single-letter changes from one to the other
fn edits(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + (a[i - 1] != b[j - 1]) as usize);
        }
        prev = cur;
    }
    prev[b.len()]
}

/// how well a title answers what was typed (0 none … 100 exactly), forgiving typos
fn closeness(name: &str, typed: &str) -> u32 {
    let (n, q) = (norm(name), norm(typed));
    if q.is_empty() {
        return 0;
    }
    if n == q {
        return 100;
    }
    if n.starts_with(&q) {
        return 85;
    }
    // every word typed starts a word of the title ("dark kn" → The Dark Knight)
    let words: Vec<&str> = n.split(' ').collect();
    if q.split(' ').all(|w| words.iter().any(|x| x.starts_with(w))) {
        return 72;
    }
    if n.contains(&q) {
        return 60;
    }
    // a typo or two ("intersteller", "brekaing bad"): against the start of the title the same length
    let head: String = n.chars().take(q.chars().count()).collect();
    let d = edits(&head, &q).min(edits(&n, &q));
    let allowed = (q.chars().count() / 4).max(1);
    if d <= allowed {
        return 50 - (d as u32 * 8).min(40);
    }
    0
}

impl Search {
    /// nothing found: maybe it was a typo
    fn ask_meant(&mut self, cx: &mut Context<Self>) {
        let q = self.input.read(cx).content.trim().to_string();
        let my = self.req;
        cx.spawn(async move |this, cx| {
            let m = api::call::<Option<String>>("did_you_mean", json!({ "query": q.clone() })).await.ok().flatten();
            let _ = this.update(cx, |s, cx| {
                if s.req == my {
                    s.meant = m.filter(|m| !m.trim().is_empty() && m.to_lowercase() != q.to_lowercase());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// "more like" the best match (TMDB's recommendations), once per title
    fn ask_like(&mut self, m: &Meta, cx: &mut Context<Self>) {
        if self.like_for == m.id {
            return;
        }
        self.like_for = m.id.clone();
        let (kind, id, name) = (m.kind.clone(), m.id.clone(), m.name.clone());
        cx.spawn(async move |this, cx| {
            let ex = api::call::<Value>("meta_enrich", json!({ "kind": kind, "id": id })).await.unwrap_or_default();
            let recs: Vec<Meta> = ex["recommendations"].as_array().into_iter().flatten().filter_map(|r| serde_json::from_value(r.clone()).ok()).take(18).collect();
            let _ = this.update(cx, |s, cx| {
                if s.like_for == id {
                    s.like = (!recs.is_empty()).then(|| (id.clone(), name.clone(), recs));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn pick(&mut self, text: String, cx: &mut Context<Self>) {
        self.suggest.clear();
        self.input.update(cx, |i, cx| i.set_text(&text, cx));
        self.pending = None;
        self.run(cx);
    }
}

/// what there is to look for: a name, its genre, and films or series
const EXPLORE: [(&str, &str, &str); 14] = [
    ("Action Movies", "Action", "movie"),
    ("Anime", "Animation", "series"),
    ("Comedies", "Comedy", "movie"),
    ("Crime Series", "Crime", "series"),
    ("Sci-Fi", "Sci-Fi", "movie"),
    ("Thrillers", "Thriller", "movie"),
    ("Horror", "Horror", "movie"),
    ("Drama Series", "Drama", "series"),
    ("Romance", "Romance", "movie"),
    ("Documentaries", "Documentary", "series"),
    ("Fantasy", "Fantasy", "movie"),
    ("Family", "Family", "movie"),
    ("Mystery", "Mystery", "series"),
    ("Reality TV", "Reality-TV", "series"),
];

impl Search {
    /// (opened fresh, from the button: nothing typed yet)
    pub fn fresh(&mut self, cx: &mut Context<Self>) {
        self.input.update(cx, |i, cx| i.set_text("", cx));
        self.scroll.set_offset(gpui::point(px(0.), px(0.)));
        crate::ui::smooth::reset("search");
        self.run(cx);
        Self::read_recents(cx);
    }

    fn read_recents(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let r = api::call::<Vec<String>>("recents_get", json!({})).await.unwrap_or_default();
            let _ = this.update(cx, |s, cx| {
                s.recents = r;
                cx.notify();
            });
        })
        .detach();
    }

    /// a wall of posters, as wide as the page
    fn wall(&self, key: &str, items: &[Meta], w: f32) -> gpui::Div {
        div().flex().flex_wrap().gap_x(px(9.)).gap_y(px(12.)).children(items.iter().map(|m| poster::poster(format!("{key}/{}", m.id), m, w)))
    }
}

impl Render for Search {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let g = theme::GUTTER;
        let full = f32::from(window.viewport_size().width) - g * 2.;
        let cols = ((full + 9.) / (164. + 9.)).floor().max(3.);
        let w = (((full - (cols - 1.) * 9.) / cols) * 2.).floor() / 2.;
        let q = self.input.read(cx).content.to_string();
        // it comes up as the field opens out of its button (bar.rs)
        let f = spring::cl(spring::now("find").unwrap_or(1.));
        let page = div()
            .id("search")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(crate::ui::smooth::wheel(&self.scroll, "search"))
            .opacity(spring::cl(f * 2. - 1.))
            .pt(px(104. + (1. - f) * 26.))
            .pb(px(90.))
            .px(px(g))
            .flex()
            .flex_col()
            .gap(px(30.));
        let part = |t: String, body: AnyElement| div().flex_none().flex().flex_col().gap(px(13.)).child(bits::heading(t)).child(body);

        // ---- nothing typed: what you looked for before, things to look for, what's popular
        if q.trim().len() < 2 {
            let recents = (!self.recents.is_empty()).then(|| {
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(13.))
                    .child(
                        div().flex().items_center().gap(px(14.)).child(bits::heading("Recent Searches")).child(
                            div()
                                .id("rec-clear")
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::label2())
                                .cursor_pointer()
                                .hover(|s| s.text_color(theme::text()))
                                .on_click(cx.listener(|s, _, _, cx| s.clear_recents(cx)))
                                .child("Clear"),
                        ),
                    )
                    .child(div().flex().flex_wrap().gap(px(8.)).children(self.recents.iter().take(12).enumerate().map(|(i, r)| {
                        let t = r.clone();
                        bits::pill(format!("rec-{i}"), Some("i-again"), r.clone(), bits::Look::Card, 38.).on_click(cx.listener(move |s, _, _, cx| s.pick(t.clone(), cx)))
                    })))
            });
            let explore = (!self.explore.is_empty()).then(|| {
                let chips = self.explore.iter().enumerate().map(|(i, (name, spec))| {
                    let spec = spec.clone();
                    bits::pill(format!("exp-{i}"), None, *name, bits::Look::Card, 38.).on_click(move |_, _, cx| Nav::go(crate::Route::Catalog(spec.clone()), cx))
                });
                part("More to Explore".into(), div().flex().flex_wrap().gap(px(8.)).children(chips).into_any_element())
            });
            return page
                .children(recents)
                .children(explore)
                .when(!self.top.is_empty(), |d| d.child(part("Popular Right Now".into(), self.wall("sr-top", &self.top, w).into_any_element())));
        }

        // ---- what you're probably after: IMDb's guesses (ranked by what people mean) for the words so far
        let typed = q.trim().to_lowercase();
        let fresh = self.suggest_for.to_lowercase() == typed;
        let sugg: Vec<&Value> = if fresh { self.suggest.iter().collect() } else { vec![] };
        let titles_sug: Vec<Meta> = sugg
            .iter()
            .filter(|v| v["type"] != "person")
            .filter_map(|v| {
                Some(Meta {
                    id: v["id"].as_str()?.to_string(),
                    kind: v["type"].as_str().unwrap_or("movie").to_string(),
                    name: v["name"].as_str()?.to_string(),
                    poster: v["poster"].as_str().map(String::from),
                    release_info: v["year"].as_i64().map(|y| json!(y.to_string())),
                    ..Default::default()
                })
            })
            .collect();
        let people: Vec<String> = sugg.iter().filter(|v| v["type"] == "person").filter_map(|v| v["name"].as_str().map(String::from)).take(5).collect();
        // one list: the guesses (they land first) and every source's results, the closest first
        let mut all: Vec<Meta> = vec![];
        for m in titles_sug.iter().chain(self.results.iter().filter(|m| m.kind == "series" || m.kind == "movie")) {
            if !all.iter().any(|x| x.id == m.id) {
                all.push(m.clone());
            }
        }
        let rank = |m: &Meta| -> i64 {
            let guess = titles_sug.iter().position(|x| x.id == m.id).map_or(0, |i| 40 - i as i64 * 4);
            closeness(&m.name, &typed) as i64 + guess + if m.poster.is_some() { 3 } else { 0 }
        };
        let mut scored: Vec<(i64, usize, Meta)> = all.into_iter().enumerate().map(|(i, m)| (rank(&m), i, m)).collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let main: Vec<Meta> = scored.into_iter().map(|x| x.2).collect();

        // people, and the other things you may have meant
        let mut related: Vec<(String, bool)> = people.into_iter().map(|p| (p, true)).collect();
        for t in titles_sug.iter().skip(1).take(5) {
            if !related.iter().any(|r| r.0.eq_ignore_ascii_case(&t.name)) && norm(&t.name) != norm(&typed) {
                related.push((t.name.clone(), false));
            }
        }
        let related = (!related.is_empty()).then(|| {
            div().flex_none().flex().flex_wrap().gap(px(8.)).children(related.into_iter().enumerate().map(|(i, (name, person))| {
                let n = name.clone();
                bits::pill(format!("rel-{i}"), Some(if person { "person-fill" } else { "i-search" }), name, bits::Look::Card, 38.).on_click(cx.listener(move |s, _, _, cx| {
                    if person {
                        Nav::go(crate::Route::Person(n.clone(), None), cx);
                    } else {
                        s.pick(n.clone(), cx);
                    }
                }))
            }))
        });
        let mut page = page.children(related);
        if !main.is_empty() {
            page = page.child(self.wall("sr", &main, w).flex_none());
        }

        // ---- more like the best match (once the search settles on one)
        if let Some(best) = main.first().filter(|m| closeness(&m.name, &typed) >= 50).cloned() {
            self.ask_like(&best, cx);
            if let Some((_, name, recs)) = self.like.clone().filter(|l| l.0 == best.id) {
                let recs: Vec<Meta> = recs.into_iter().filter(|r| !main.iter().take(12).any(|x| x.id == r.id)).collect();
                if !recs.is_empty() {
                    page = page.child(part(format!("More Like {name}"), self.wall("sl", &recs, w).into_any_element()));
                }
            }
        }
        let more: Vec<Meta> = self.results.iter().filter(|m| m.kind != "series" && m.kind != "movie").cloned().collect();
        if !more.is_empty() {
            page = page.child(part("More".into(), self.wall("sr-more", &more, w).into_any_element()));
        }

        // ---- nothing (yet)
        if main.is_empty() && self.results.is_empty() {
            if self.searching || !fresh {
                page = page.child(div().flex().flex_wrap().gap_x(px(9.)).gap_y(px(12.)).children((0..cols as usize).map(|i| {
                    div().w(px(w)).h(px(w * 1.5)).rounded(px(poster::R)).bg(theme::white(0.07 - 0.005 * (i as f32).min(10.)))
                })));
            } else {
                page = page.child(
                    div()
                        .pt(px(70.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(6.))
                        .child(div().text_size(px(22.)).line_height(px(28.)).font_weight(FontWeight::SEMIBOLD).child("Nothing found"))
                        .child(div().text_size(px(15.)).text_color(theme::label2()).child("Try another spelling, or fewer words."))
                        .children(self.meant.clone().map(|m| {
                            let t = m.clone();
                            div().mt(px(16.)).child(bits::pill("meant", None, format!("Did you mean {m}?"), bits::Look::White, 42.).on_click(cx.listener(move |s, _, _, cx| s.pick(t.clone(), cx))))
                        })),
                );
            }
        }
        page
    }
}
