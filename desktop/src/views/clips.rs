//! Clips, the wide way: a famous scene from a title, big in the middle, what
//! it's from beside it (Play it, put it on your list), and the next ones
//! lined up. Scroll, the arrows or ↑↓ move between them.
use crate::api::{self, sized, Meta};
use crate::{theme, ui::icon, ui::icon_fill, Nav};
use gpui::{div, img, prelude::*, px, Context, FocusHandle, FontWeight, ObjectFit, SharedString, Window};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Instant;

pub struct Clips {
    /// titles to try, and the ones that have a scene (in order)
    pool: Vec<Meta>,
    items: Vec<Meta>,
    urls: HashMap<String, String>,
    tried: usize,
    looking: bool,
    loaded: bool,
    at: usize,
    muted: bool,
    /// a wheel turn moves one clip (then a short rest)
    wheel_at: Option<Instant>,
    focus: FocusHandle,
}

fn owner(id: &str) -> String {
    format!("clips:{id}")
}

impl Clips {
    pub fn new(cx: &mut Context<Self>) -> Self {
        cx.observe(&crate::ui::video::get(cx), |_, _, cx| cx.notify()).detach();
        let me = Clips { pool: vec![], items: vec![], urls: HashMap::new(), tried: 0, looking: false, loaded: false, at: 0, muted: false, wheel_at: None, focus: cx.focus_handle() };
        cx.spawn(async move |this, cx| {
            let list = api::call::<Vec<Meta>>("hero_items", json!({})).await.unwrap_or_default();
            // the crew's latest and your own list, mixed in (more to choose from)
            let mut pool: Vec<Meta> = list.into_iter().filter(|m| m.id.starts_with("tt")).collect();
            let mine = api::call::<Vec<Value>>("library_list", json!({})).await.unwrap_or_default();
            for v in mine.into_iter().rev().take(40) {
                if let Ok(m) = serde_json::from_value::<Meta>(v.clone()) {
                    if m.id.starts_with("tt") && !pool.iter().any(|p| p.id == m.id) {
                        pool.push(m);
                    }
                }
            }
            // shuffled, so it isn't the same order every time
            let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as usize).unwrap_or(7);
            for i in (1..pool.len()).rev() {
                let j = (seed.wrapping_mul(2654435761).wrapping_add(i * 40503)) % (i + 1);
                pool.swap(i, j);
            }
            let _ = this.update(cx, |c, cx| {
                c.pool = pool;
                c.loaded = true;
                c.fill(cx);
            });
        })
        .detach();
        me
    }

    /// look for scenes until a few are ready past the one showing
    fn fill(&mut self, cx: &mut Context<Self>) {
        if self.looking || self.items.len() > self.at + 4 || self.tried >= self.pool.len() {
            return;
        }
        self.looking = true;
        let batch: Vec<Meta> = self.pool.iter().skip(self.tried).take(4).cloned().collect();
        self.tried += batch.len();
        cx.spawn(async move |this, cx| {
            let mut found = vec![];
            let asks = batch.iter().map(|m| api::call::<Option<String>>("clip_url", json!({ "id": m.id, "title": m.name, "year": m.year() })));
            let res = futures::future::join_all(asks).await;
            for (m, r) in batch.into_iter().zip(res) {
                if let Ok(Some(u)) = r {
                    found.push((m, u));
                }
            }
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

    fn round(id: &'static str, ic: &'static str, tip: &'static str) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .size(px(46.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(theme::white(0.1))
            .hover(|s| s.bg(theme::white(0.2)))
            .cursor_pointer()
            .tooltip(crate::ui::tip(tip))
            .child(icon(ic, 24.))
    }
}

impl Render for Clips {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let g = theme::GUTTER;
        let vs = window.viewport_size();
        let (vw, vh) = (f32::from(vs.width), f32::from(vs.height));
        let side_w = (vw * 0.26).clamp(300., 420.);
        let room_w = vw - g * 2. - side_w - 40. - if crate::side_nav() { crate::SIDE_W } else { 0. };
        let pw = room_w.min((vh - 150.) * 16. / 9.).max(320.);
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
                if dy.abs() < 4. || c.wheel_at.map_or(false, |t| t.elapsed().as_millis() < 550) {
                    return;
                }
                c.wheel_at = Some(Instant::now());
                c.step(if dy < 0. { 1 } else { -1 }, cx);
            }))
            .size_full()
            .pt(px(100.))
            .px(px(g))
            .flex()
            .flex_col()
            .gap(px(16.));
        if self.items.is_empty() {
            let words = if !self.loaded || self.looking || self.tried < self.pool.len() { "finding scenes…" } else { "no scenes right now (clips are a Pro thing, and some days they run out)" };
            return root.child(div().text_size(px(40.)).font_weight(FontWeight::BLACK).child("Clips")).child(div().text_size(px(16.)).text_color(theme::label2()).child(words));
        }
        let m = self.items[self.at].clone();
        let o = owner(&m.id);
        let vid = crate::ui::video::get(cx);
        let on = vid.read(cx).owner == o;
        if !on {
            // back on the page (or something else took the video): this one again
            if let Some(u) = self.urls.get(&m.id).cloned() {
                let (o2, muted) = (o.clone(), self.muted);
                vid.update(cx, |v, cx| {
                    v.play(&o2, &u, cx);
                    v.set_muted(muted);
                });
            }
        }
        let frame = vid.update(cx, |x, _| {
            let f = x.frame(&o, window)?;
            let a = x.since.map_or(0., |t| (t.elapsed().as_secs_f32() / 0.5).min(1.));
            Some((f, a))
        });
        if frame.as_ref().map_or(false, |f| f.1 < 1.) {
            window.request_animation_frame();
        }
        let art = m.background.clone().map(|u| sized(&u, "w1280"));
        let player = div()
            .relative()
            .w(px(pw))
            .h(px(pw * 9. / 16.))
            .flex_none()
            .rounded(px(22.))
            .overflow_hidden()
            .bg(gpui::rgb(0x000000))
            .shadow(vec![gpui::BoxShadow { color: theme::black(0.6), offset: gpui::point(px(0.), px(24.)), blur_radius: px(60.), spread_radius: px(0.), inset: false }])
            // the still first, the scene fading in over it
            .children(art.clone().map(|u| img(u).absolute().size_full().object_fit(ObjectFit::Cover).opacity(0.5)))
            .children(frame.map(|(p, a)| crate::ui::video::layers(None, &p, a, 22.)).unwrap_or_default())
            .child(div().absolute().left_0().bottom_0().w_full().h(px(120.)).bg(gpui::linear_gradient(180., gpui::linear_color_stop(theme::black(0.), 0.), gpui::linear_color_stop(theme::black(0.55), 1.))))
            .child(
                div()
                    .id("clip-mute")
                    .absolute()
                    .right(px(16.))
                    .bottom(px(16.))
                    .size(px(44.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(theme::black(0.5))
                    .hover(|s| s.bg(theme::black(0.75)))
                    .cursor_pointer()
                    .tooltip(crate::ui::tip(if self.muted { "Sound on (M)" } else { "Mute (M)" }))
                    .on_click(cx.listener(|c, _, _, cx| {
                        c.muted = !c.muted;
                        crate::ui::video::get(cx).read(cx).set_muted(c.muted);
                        cx.notify();
                    }))
                    .child(icon(if self.muted { "mute" } else { "volume" }, 22.)),
            )
            .child(div().absolute().left(px(18.)).bottom(px(18.)).text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(theme::white(0.7)).child(format!("{} / {}{}", self.at + 1, self.items.len(), if self.tried < self.pool.len() { "+" } else { "" })));
        let nav = div()
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(12.))
            .child(Self::round("clip-up", "chevronUp", "Previous (↑)").when(self.at == 0, |d| d.opacity(0.3)).on_click(cx.listener(|c, _, _, cx| c.step(-1, cx))))
            .child(Self::round("clip-down", "chevronDown", "Next (↓ or scroll)").on_click(cx.listener(|c, _, _, cx| c.step(1, cx))));
        let year = m.year().unwrap_or_default();
        let genres = m.genres.clone().unwrap_or_default().into_iter().take(2).collect::<Vec<_>>().join(" · ");
        let rating = m.imdb_rating.as_ref().and_then(|r| r.as_str().map(String::from).or_else(|| r.as_f64().map(|f| format!("{f:.1}"))));
        let facts = [year, genres, rating.map(|r| format!("★ {r}")).unwrap_or_default()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ·  ");
        let (m1, m2, m3) = (m.clone(), m.clone(), m.clone());
        let side = div()
            .w(px(side_w))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(match m.logo.clone() {
                Some(u) => {
                    let name = m.name.clone();
                    img(u).max_w(px(side_w)).h(px(90.)).object_fit(ObjectFit::Contain).with_fallback(move || div().text_size(px(30.)).font_weight(FontWeight::BLACK).child(name.clone()).into_any_element()).into_any_element()
                }
                None => div().text_size(px(30.)).font_weight(FontWeight::BLACK).line_clamp(2).child(m.name.clone()).into_any_element(),
            })
            .when(!facts.is_empty(), |d| d.child(div().text_size(px(15.)).text_color(theme::label2()).child(facts)))
            .children(m.description.clone().map(|t| div().text_size(px(15.)).line_height(px(22.)).line_clamp(5).text_color(theme::white(0.78)).child(t)))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(
                        div()
                            .id("clip-play")
                            .h(px(48.))
                            .px(px(22.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .rounded(px(14.))
                            .bg(theme::text())
                            .text_color(gpui::rgb(0x000000))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(17.))
                            .cursor_pointer()
                            .hover(|s| s.opacity(0.88))
                            .on_click(move |_, _, cx| Nav::play(&m1, cx))
                            .child(icon_fill("play", 22.).text_color(gpui::rgb(0x000000)))
                            .child("Play"),
                    )
                    .child(Self::round("clip-list", "plus", "Add to a list").on_click(move |_, _, cx| Nav::add(&m2, cx)))
                    .child(Self::round("clip-info", "info", "More about it").on_click(move |_, _, cx| Nav::detail(&m3, cx))),
            )
            .child(div().mt(px(14.)).text_size(px(13.)).font_weight(FontWeight::BOLD).text_color(theme::label3()).child("UP NEXT"))
            .children(self.items.iter().enumerate().skip(self.at + 1).take(3).map(|(i, n)| {
                let u = n.background.clone().map(|u| sized(&u, "w500"));
                div()
                    .id(SharedString::from(format!("clip-next-{i}")))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .p(px(6.))
                    .rounded(px(14.))
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::white(0.07)))
                    .on_click(cx.listener(move |c, _, _, cx| c.show(i, cx)))
                    .child(div().w(px(128.)).h(px(72.)).flex_none().rounded(px(10.)).overflow_hidden().bg(theme::white(0.06)).children(u.map(|u| img(u).size_full().object_fit(ObjectFit::Cover))))
                    .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.)).child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).truncate().child(n.name.clone())).child(div().text_size(px(13.)).text_color(theme::label3()).child(n.year().unwrap_or_default())))
            }));
        root.child(div().text_size(px(40.)).font_weight(FontWeight::BLACK).child("Clips")).child(div().flex().items_start().gap(px(20.)).child(player).child(nav).child(div().w(px(20.))).child(side))
    }
}
