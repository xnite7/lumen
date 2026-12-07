//! Search, the way Netflix does it: what you're probably typing is guessed
//! as you go (IMDb's suggestions know what people usually mean, typos and
//! all), the closest titles come first, "explore titles related to" offers
//! the people and titles around it, and "more like" the top match follows.
//! Empty: top searches right now, and your recent ones.
use crate::api::{self, Meta};
use crate::host;
use crate::theme;
use crate::ui::{card, icon, input::{Changed, Submitted, TextInput}};
use crate::Nav;
use futures::StreamExt;
use gpui::{div, prelude::*, px, Context, Entity, FontWeight, ScrollHandle, SharedString, Task, Window};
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
}

impl Search {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextInput::new("shows, movies, people…", cx));
        cx.subscribe(&input, |s, _, _: &Changed, cx| s.changed(cx)).detach();
        cx.subscribe(&input, |s, _, _: &Submitted, cx| s.run(cx)).detach();
        let me = Self { input, results: vec![], recents: vec![], searching: false, pending: None, req: 0, scroll: ScrollHandle::new(), suggest: vec![], suggest_for: String::new(), meant: None, last_q: String::new(), like: None, like_for: String::new(), top: vec![] };
        cx.spawn(async move |this, cx| {
            let r = api::call::<Vec<String>>("recents_get", json!({})).await.unwrap_or_default();
            let _ = this.update(cx, |s, cx| {
                s.recents = r;
                cx.notify();
            });
            let top = api::call::<Vec<Meta>>("hero_items", json!({})).await.unwrap_or_default();
            let _ = this.update(cx, |s, cx| {
                s.top = top.into_iter().take(12).collect();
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

impl Render for Search {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let g = theme::GUTTER;
        let vw = f32::from(window.viewport_size().width);
        let cols = (((vw - g * 2.) + 14.) / (176. + 14.)).floor().max(2.);
        let w = ((vw - g * 2.) - (cols - 1.) * 14.) / cols;
        let q = self.input.read(cx).content.to_string();
        let mut page = div().id("search").size_full().overflow_y_scroll().track_scroll(&self.scroll)
            .child(crate::ui::smooth::wheel(&self.scroll, "search")).pt(px(100.)).px(px(g)).flex().flex_col().gap(px(26.));
        page = page.child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(14.))
                .h(px(64.))
                .px(px(20.))
                .rounded(px(18.))
                .bg(theme::white(0.08))
                .border_1()
                .border_color(theme::white(0.07))
                .text_size(px(24.))
                .font_weight(FontWeight::MEDIUM)
                .child(icon("search", 26.).text_color(theme::label2()))
                .child(self.input.clone()),
        );
        if q.trim().len() < 2 {
            if !self.recents.is_empty() {
                page = page
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .child(div().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).child("recent"))
                            .child(
                                div()
                                    .id("rec-clear")
                                    .px(px(12.))
                                    .h(px(28.))
                                    .flex()
                                    .items_center()
                                    .rounded_full()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::label3())
                                    .cursor_pointer()
                                    .hover(|s| s.bg(theme::white(0.1)).text_color(theme::text()))
                                    .on_click(cx.listener(|s, _, _, cx| s.clear_recents(cx)))
                                    .child("clear"),
                            ),
                    )
                    .child(div().flex().flex_wrap().gap(px(10.)).children(self.recents.iter().enumerate().map(|(i, r)| {
                        let r2 = r.clone();
                        div()
                            .id(SharedString::from(format!("rec-{i}")))
                            .px(px(16.))
                            .h(px(38.))
                            .flex()
                            .items_center()
                            .rounded_full()
                            .bg(theme::white(0.1))
                            .text_size(px(15.))
                            .font_weight(FontWeight::MEDIUM)
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::white(0.18)))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                let t = r2.clone();
                                s.input.update(cx, |i, cx| i.set_text(&t, cx));
                                s.run(cx);
                            }))
                            .child(r.clone())
                    })));
            }
            // what everyone's watching: the wide pictures, a click from playing
            if !self.top.is_empty() {
                let tw = ((vw - g * 2. - 14.) / 2.).min(620.);
                page = page.child(div().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).child("top searches")).child(div().flex().flex_wrap().gap(px(14.)).children(self.top.iter().enumerate().map(|(i, m)| {
                    let (m1, m2) = (m.clone(), m.clone());
                    div()
                        .id(("top", i))
                        .w(px(tw))
                        .h(px(84.))
                        .flex()
                        .items_center()
                        .gap(px(14.))
                        .pr(px(14.))
                        .rounded(px(14.))
                        .overflow_hidden()
                        .bg(theme::white(0.05))
                        .hover(|s| s.bg(theme::white(0.1)))
                        .cursor_pointer()
                        .on_click(move |_, _, cx| Nav::detail(&m1, cx))
                        .child(div().w(px(150.)).h_full().flex_none().bg(theme::white(0.06)).children(m.background.clone().or(m.poster.clone()).map(|u| gpui::img(crate::api::sized(&u, "w300")).size_full().object_fit(gpui::ObjectFit::Cover))))
                        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.)).child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).truncate().child(m.name.clone())).child(div().text_size(px(13.)).text_color(theme::label3()).child(m.year().unwrap_or_default())))
                        .child(
                            div()
                                .id(("top-play", i))
                                .size(px(40.))
                                .flex_none()
                                .rounded_full()
                                .border_1()
                                .border_color(theme::white(0.4))
                                .flex()
                                .items_center()
                                .justify_center()
                                .hover(|s| s.bg(theme::white(0.15)))
                                .tooltip(crate::ui::tip("Play"))
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    Nav::play(&m2, cx)
                                })
                                .child(crate::ui::icon_fill("play", 18.)),
                        )
                })));
            }
            return page;
        }
        let typed = q.trim().to_lowercase();
        // what you're probably after: IMDb's guesses (ranked by what people mean) for the words so far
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
                    background: None,
                    logo: None,
                    description: None,
                    release_info: v["year"].as_i64().map(|y| json!(y.to_string())),
                    imdb_rating: None,
                    genres: None,
                    runtime: None,
                    lang: None,
                })
            })
            .collect();
        let people: Vec<(String, String)> = sugg.iter().filter(|v| v["type"] == "person").filter_map(|v| Some((v["name"].as_str()?.to_string(), v["known"].as_str().unwrap_or("").to_string()))).collect();
        // one list: the guesses (they land first) and every addon's results, the closest first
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
        // explore titles related to: people, the other guesses, the top match's kind of thing
        let mut related: Vec<(String, bool)> = people.iter().map(|p| (p.0.clone(), true)).collect();
        for t in titles_sug.iter().skip(1).take(5) {
            if !related.iter().any(|r| r.0.eq_ignore_ascii_case(&t.name)) && norm(&t.name) != norm(&typed) {
                related.push((t.name.clone(), false));
            }
        }
        if !related.is_empty() {
            page = page.child(
                div()
                    .flex_none()
                    .mt(px(-10.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(15.))
                    .child(div().text_color(theme::label3()).mr(px(6.)).child("Explore titles related to:"))
                    .children(related.into_iter().enumerate().flat_map(|(i, (name, person))| {
                        let n2 = name.clone();
                        let link = div()
                            .id(("rel", i))
                            .px(px(4.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .text_color(theme::text())
                            .hover(|s| s.bg(theme::white(0.1)))
                            .when(person, |d| d.child(div().flex().items_center().gap(px(5.)).child(icon("person", 13.).text_color(theme::label3())).child(name.clone())))
                            .when(!person, |d| d.child(name.clone()))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if person {
                                    Nav::go(crate::Route::Person(n2.clone(), None), cx);
                                } else {
                                    s.pick(n2.clone(), cx);
                                }
                            }));
                        [div().text_color(theme::label3()).child(if i == 0 { "" } else { "|" }).into_any_element(), link.into_any_element()]
                    })),
            );
        }
        if !main.is_empty() {
            page = page.child(div().flex().flex_wrap().gap(px(14.)).children(main.iter().enumerate().map(|(i, m)| {
                let mm = m.clone();
                card::poster(SharedString::from(format!("sr-{i}")), m, w, move |_, _, cx| Nav::detail(&mm, cx))
            })));
        }
        // more like the best match (once the search settles on one)
        if let Some(best) = main.first().filter(|m| closeness(&m.name, &typed) >= 50).cloned() {
            self.ask_like(&best, cx);
            if let Some((id, name, recs)) = self.like.clone().filter(|l| l.0 == best.id) {
                let recs: Vec<Meta> = recs.into_iter().filter(|r| !main.iter().take(12).any(|x| x.id == r.id)).collect();
                if !recs.is_empty() {
                    page = page.child(div().text_size(px(22.)).font_weight(FontWeight::BLACK).child(format!("More like {name}"))).child(div().flex().flex_wrap().gap(px(14.)).children(recs.iter().enumerate().map(|(i, m)| {
                        let mm = m.clone();
                        card::poster(SharedString::from(format!("sl-{id}-{i}")), m, w, move |_, _, cx| Nav::detail(&mm, cx))
                    })));
                }
            }
        }
        let more: Vec<&Meta> = self.results.iter().filter(|m| m.kind != "series" && m.kind != "movie").collect();
        if !more.is_empty() {
            page = page.child(div().text_size(px(22.)).font_weight(FontWeight::BLACK).child("more")).child(div().flex().flex_wrap().gap(px(14.)).children(more.into_iter().enumerate().map(|(i, m)| {
                let mm = m.clone();
                card::poster(SharedString::from(format!("sr-more-{i}")), m, w, move |_, _, cx| Nav::detail(&mm, cx))
            })));
        }
        if self.results.is_empty() && main.is_empty() {
            page = page.child(div().text_size(px(16.)).text_color(theme::label2()).child(if self.searching { "looking…" } else { "nothing for that. try another spelling." }));
            if let (false, Some(m)) = (self.searching, self.meant.clone()) {
                let m2 = m.clone();
                page = page.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(18.))
                        .child(div().text_color(theme::label2()).child("did you mean"))
                        .child(
                            div()
                                .id("meant")
                                .px(px(14.))
                                .h(px(36.))
                                .flex()
                                .items_center()
                                .rounded_full()
                                .bg(theme::white(0.1))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::neon())
                                .cursor_pointer()
                                .hover(|s| s.bg(theme::white(0.18)))
                                .on_click(cx.listener(move |s, _, _, cx| s.pick(m2.clone(), cx)))
                                .child(format!("{m}?")),
                        ),
                );
            }
        }
        page.child(div().h(px(60.)))
    }
}
