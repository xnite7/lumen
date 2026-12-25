//! Clips: a famous scene, filling the window, and what it's from at its foot. One flick of the wheel (or
//! ↑ ↓) is one scene.
use crate::api::{self, Meta};
use crate::ui::bits::{self, Look};
use crate::ui::spring;
use crate::{theme, Nav};
use gpui::{div, prelude::*, px, Context, FocusHandle, FontWeight, ObjectFit, SharedString, Window};
use crate::ui::img;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Instant;

pub struct Clips {
    /// titles to try, and the ones that have a scene (in order)
    pool: Vec<Meta>,
    items: Vec<Meta>,
    urls: HashMap<String, String>,
    tried: usize,
    /// how many times more titles were fetched, and whether the last time brought nothing new
    round: usize,
    dry: bool,
    looking: bool,
    loaded: bool,
    at: usize,
    muted: bool,
    /// a wheel turn moves one clip (then a short rest)
    wheel_at: Option<Instant>,
    focus: FocusHandle,
    /// (the arrow keys work without a click first)
    focused: bool,
}

fn owner(id: &str) -> String {
    format!("clips:{id}")
}

fn shuffle(v: &mut [Meta]) {
    let mut x = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7) | 1;
    for i in (1..v.len()).rev() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        v.swap(i, (x % (i as u64 + 1)) as usize);
    }
}

/// what's popular, from the `skip`th on (Cinemeta's catalogue: the same one the iPhone's Clips go through)
async fn popular(kind: &'static str, skip: usize) -> Vec<Meta> {
    let http = couch::state::get().core.http.client().clone();
    let page = if skip == 0 { String::new() } else { format!("/skip={skip}") };
    let url = format!("https://v3-cinemeta.strem.io/catalog/{kind}/top{page}.json");
    let v = couch::rt::spawn(async move { http.get(url).timeout(std::time::Duration::from_secs(12)).send().await.ok()?.json::<Value>().await.ok() }).await.ok().flatten().unwrap_or_default();
    v["metas"].as_array().into_iter().flatten().filter_map(|m| serde_json::from_value(m.clone()).ok()).collect()
}

/// a title from its id alone: a film, or else a series
async fn named(id: &str) -> Option<Meta> {
    for kind in ["movie", "series"] {
        if let Ok(m) = api::call::<Meta>("meta_get", json!({ "kind": kind, "id": id, "hint": Value::Null })).await {
            if !m.name.is_empty() {
                return Some(m);
            }
        }
    }
    None
}

impl Clips {
    pub fn new(cx: &mut Context<Self>) -> Self {
        cx.observe(&crate::ui::video::get(cx), |_, _, cx| cx.notify()).detach();
        let mut me = Clips { round: 0, dry: false, pool: vec![], items: vec![], urls: HashMap::new(), tried: 0, looking: false, loaded: false, at: 0, muted: false, wheel_at: None, focus: cx.focus_handle(), focused: false };
        me.supply(cx);
        me
    }

    /// More titles to look through. First: scenes couch already keeps and the famous ones (nothing to ask
    /// ClipCafe for), what's hot, your own list. After that, further and further down what's popular.
    fn supply(&mut self, cx: &mut Context<Self>) {
        let round = self.round;
        self.round += 1;
        self.loaded = false;
        cx.spawn(async move |this, cx| {
            let bare = |id: &str| Meta { id: id.to_string(), ..Default::default() };
            let mut sure: Vec<Meta> = vec![];
            let mut hot: Vec<Meta> = vec![];
            if round == 0 {
                let get = |path: &'static str| api::call::<Value>("crew_social", json!({ "method": "GET", "path": path, "body": Value::Null }));
                let (feed, rows, hero, mine) = futures::join!(get("/v1/game/feed"), get("/rows"), api::call::<Vec<Meta>>("hero_items", json!({})), api::call::<Vec<Value>>("library_list", json!({})));
                let feed = feed.unwrap_or_default();
                for k in ["kept", "ids"] {
                    sure.extend(feed[k].as_array().into_iter().flatten().filter_map(|i| i.as_str()).map(bare));
                }
                for r in rows.unwrap_or_default()["rows"].as_array().into_iter().flatten() {
                    hot.extend(r["items"].as_array().into_iter().flatten().filter_map(|m| serde_json::from_value::<Meta>(m.clone()).ok()));
                }
                hot.extend(hero.unwrap_or_default());
                hot.extend(mine.unwrap_or_default().into_iter().rev().take(40).filter_map(|v| serde_json::from_value::<Meta>(v).ok()));
            }
            let skip = if round == 0 { 0 } else { round * 100 };
            let asks = ["movie", "series"].into_iter().map(|k| popular(k, skip));
            for l in futures::future::join_all(asks).await {
                hot.extend(l);
            }
            shuffle(&mut sure);
            shuffle(&mut hot);
            // two that couch has for sure, then one new
            let (mut sure, mut hot, mut pool) = (sure.into_iter(), hot.into_iter(), Vec::<Meta>::new());
            loop {
                let next = [sure.next(), sure.next(), hot.next()];
                if next.iter().all(|x| x.is_none()) {
                    break;
                }
                pool.extend(next.into_iter().flatten());
            }
            let _ = this.update(cx, |c, cx| {
                let mut seen: std::collections::HashSet<String> = c.pool.iter().map(|m| m.id.clone()).collect();
                pool.retain(|m| m.id.starts_with("tt") && seen.insert(m.id.clone()));
                // (what you saw lately goes to the back)
                let lately: Vec<String> = couch::state::get().core.db.get("clips_lately").unwrap_or_default();
                let (again, new): (Vec<Meta>, Vec<Meta>) = pool.into_iter().partition(|m| lately.contains(&m.id));
                c.dry = again.is_empty() && new.is_empty();
                c.pool.extend(new);
                c.pool.extend(again);
                c.loaded = true;
                c.fill(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// look for scenes until a few are ready past the one showing
    fn fill(&mut self, cx: &mut Context<Self>) {
        if self.looking || self.items.len() > self.at + 4 {
            return;
        }
        if self.tried >= self.pool.len() {
            if self.loaded && !self.dry && self.round < 40 {
                self.supply(cx);
            }
            return;
        }
        self.looking = true;
        let batch: Vec<Meta> = self.pool.iter().skip(self.tried).take(4).cloned().collect();
        self.tried += batch.len();
        cx.spawn(async move |this, cx| {
            let mut found = vec![];
            let asks = batch.into_iter().map(|m| async move {
                // (only its id so far: what it's called, what it's about)
                let m = if m.name.is_empty() { named(&m.id).await? } else { m };
                let u = api::call::<Option<String>>("clip_url", json!({ "id": m.id, "title": m.name, "year": m.year() })).await.ok()??;
                Some((m, u))
            });
            found.extend(futures::future::join_all(asks).await.into_iter().flatten());
            let _ = this.update(cx, |c, cx| {
                c.looking = false;
                let first = c.items.is_empty();
                for (m, u) in found {
                    c.urls.insert(m.id.clone(), u);
                    c.items.push(m);
                }
                if first && !c.items.is_empty() {
                    c.show(0, cx);
                }
                c.fill(cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn show(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(m) = self.items.get(i).cloned() else { return };
        self.at = i;
        let db = &couch::state::get().core.db;
        let mut lately: Vec<String> = db.get("clips_lately").unwrap_or_default();
        lately.retain(|x| *x != m.id);
        lately.push(m.id.clone());
        let n = lately.len().saturating_sub(150);
        let _ = db.set("clips_lately", &lately[n..].to_vec());
        if let Some(u) = self.urls.get(&m.id).cloned() {
            let o = owner(&m.id);
            let muted = self.muted;
            crate::ui::video::get(cx).update(cx, |v, cx| {
                v.play(&o, &u, cx);
                v.set_muted(muted);
            });
        }
        self.fill(cx);
        cx.notify();
    }

    fn step(&mut self, by: i64, cx: &mut Context<Self>) {
        if self.items.is_empty() {
            return;
        }
        let n = (self.at as i64 + by).clamp(0, self.items.len() as i64 - 1) as usize;
        if n != self.at {
            self.show(n, cx);
        }
    }
}

impl Render for Clips {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.focused {
            self.focused = true;
            window.focus(&self.focus, cx);
        }
        let g = theme::GUTTER;
        let vh = f32::from(window.viewport_size().height);
        let root = div()
            .id("clips")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|c, e: &gpui::KeyDownEvent, _, cx| match e.keystroke.key.as_str() {
                "down" | "j" => c.step(1, cx),
                "up" | "k" => c.step(-1, cx),
                "m" => {
                    c.muted = !c.muted;
                    crate::ui::video::get(cx).read(cx).set_muted(c.muted);
                    cx.notify();
                }
                _ => {}
            }))
            .on_scroll_wheel(cx.listener(|c, e: &gpui::ScrollWheelEvent, _, cx| {
                let dy = f32::from(e.delta.pixel_delta(px(40.)).y);
                if dy.abs() < 4. || c.wheel_at.map_or(false, |t| t.elapsed().as_millis() < 420) {
                    return;
                }
                c.wheel_at = Some(Instant::now());
                c.step(if dy < 0. { 1 } else { -1 }, cx);
            }))
            .size_full()
            .relative()
            .overflow_hidden();
        if self.items.is_empty() {
            let done = self.loaded && self.dry && !self.looking && self.tried >= self.pool.len();
            let (a, b) = if done { ("No scenes right now", "Clips are part of Pro, and some days they run out.") } else { ("Finding scenes…", "") };
            return root.child(
                div().size_full().flex().flex_col().items_center().justify_center().gap(px(6.)).child(div().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).child(a)).child(div().text_size(px(15.)).text_color(theme::label2()).child(b)),
            );
        }
        // the scene that's on: its video (and picked up again when you come back to the page)
        let m = self.items[self.at].clone();
        let o = owner(&m.id);
        let vid = crate::ui::video::get(cx);
        // (a title's card is open over the page: it waits)
        let under = crate::ui::card().is_some();
        if vid.read(cx).owner != o && !under {
            if let Some(u) = self.urls.get(&m.id).cloned() {
                let (o2, muted) = (o.clone(), self.muted);
                vid.update(cx, |v, cx| {
                    v.play(&o2, &u, cx);
                    v.set_muted(muted);
                });
            }
        }
        let mut frame = vid.update(cx, |x, _| {
            let f = x.frame(&o, window)?;
            let a = x.since.map_or(0., |t| (t.elapsed().as_secs_f32() / 0.5).min(1.));
            Some((f, a))
        });
        if frame.as_ref().map_or(false, |f| f.1 < 1.) {
            window.request_animation_frame();
        }
        // one flick, one scene: the page is a reel, on a spring
        let p = spring::to("clips", self.at as f32, 0.5, 0.9);
        let (from, to) = (p.floor().max(0.) as usize, (p.ceil().max(0.) as usize).min(self.items.len() - 1));
        let shown: Vec<gpui::AnyElement> = (from..=to.max(from))
            .filter(|i| *i < self.items.len())
            .map(|i| {
                let clip = if i == self.at { frame.take() } else { None };
                self.scene(i, spring::snap((i as f32 - p) * vh), vh, g, spring::cl(1. - (i as f32 - p).abs() * 2.2), clip, cx)
            })
            .collect();
        // the next one's picture is ready before you flick to it
        let next = self.items.get(self.at + 1).and_then(crate::ui::zoom::big);
        root.children(shown).children(next.map(|u| img(u).absolute().size(px(1.)).opacity(0.)))
    }
}

impl Clips {
    fn scene(&self, i: usize, top: f32, h: f32, g: f32, words: f32, clip: Option<(crate::ui::video::Pic, f32)>, cx: &mut Context<Self>) -> gpui::AnyElement {
        let m = self.items[i].clone();
        let art = crate::ui::zoom::big(&m);
        let kinds = m.genres.clone().unwrap_or_default().into_iter().take(3).collect::<Vec<_>>().join(" • ");
        let line = [m.year().unwrap_or_default(), kinds].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ·  ");
        let saved = crate::seen::status(&m.id).1;
        let (m1, m2, m3) = (m.clone(), m.clone(), m.clone());
        let id = |w: &str| SharedString::from(format!("clip-{w}-{i}"));
        let shade = |from: f32, to: f32, a: f32, b: f32| {
            div().absolute().left_0().w_full().top(px(h * from)).h(px(h * (to - from) + 1.)).bg(gpui::linear_gradient(180., gpui::linear_color_stop(theme::black(a), 0.), gpui::linear_color_stop(theme::black(b), 1.)))
        };
        div()
            .absolute()
            .left_0()
            .w_full()
            .top(px(top))
            .h(px(h))
            .overflow_hidden()
            // the still first, the scene fading in over it
            .children(match &clip {
                Some((p, a)) => crate::ui::video::layers(art.clone(), p, *a, 0.),
                None => art.map(|u| img(u).absolute().size_full().object_fit(ObjectFit::Cover).into_any_element()).into_iter().collect(),
            })
            .child(shade(0., 0.22, 0.62, 0.))
            .child(shade(0.52, 1., 0., 0.86))
            .child(
                div()
                    .absolute()
                    .left(px(g))
                    .bottom(px(44.))
                    .w(px(560.))
                    .opacity(words)
                    .child(div().text_size(px(30.)).line_height(px(36.)).font_weight(FontWeight::BOLD).line_clamp(2).text_ellipsis().child(m.name.clone()))
                    .when(!line.is_empty(), |d| d.child(div().mt(px(6.)).text_size(px(14.5)).line_height(px(20.)).font_weight(FontWeight::SEMIBOLD).child(line)))
                    .children(m.description.clone().filter(|d| !d.is_empty()).map(|t| div().mt(px(8.)).text_size(px(15.)).line_height(px(22.)).line_clamp(2).text_ellipsis().text_color(theme::white(0.85)).child(t)))
                    .child(
                        div()
                            .mt(px(18.))
                            .flex()
                            .gap(px(10.))
                            .child(bits::pill(id("play"), Some("i-play"), "Play", Look::White, 46.).on_click(move |_, _, cx| Nav::play(&m1, cx)))
                            .child(bits::pill(id("list"), Some(if saved { "i-check" } else { "i-plus" }), "My List", Look::Glass, 46.).on_click({
                                let pop = id("list");
                                move |_, _, cx| {
                                    bits::popped(&pop);
                                    crate::views::addto::toggle(&m2, cx)
                                }
                            })),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .right(px(g))
                    .bottom(px(44.))
                    .opacity(words)
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(14.))
                    // its poster: the way to its page
                    .child(crate::ui::poster::poster(id("poster"), &m3, 64.))
                    .child(bits::round(id("up"), "i-up", 48., Some(Look::Glass)).when(i == 0, |d| d.opacity(0.35)).on_click(cx.listener(|c, _, _, cx| c.step(-1, cx))))
                    .child(bits::round(id("down"), "i-down-s", 48., Some(Look::Glass)).on_click(cx.listener(|c, _, _, cx| c.step(1, cx))))
                    .child(bits::round(id("sound"), if self.muted { "mute" } else { "volume" }, 48., Some(Look::Glass)).on_click(cx.listener(|c, _, _, cx| {
                        c.muted = !c.muted;
                        crate::ui::video::get(cx).read(cx).set_muted(c.muted);
                        cx.notify();
                    }))),
            )
            .into_any_element()
    }
}
