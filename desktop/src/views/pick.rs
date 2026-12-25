//! Pick Together: a stack of titles, the same for you and a friend. Each of you says yes or no in your own
//! time, and what you all want comes up. Drag the card, press ← and →, or use the two buttons.
use crate::api::{self, Meta};
use crate::theme;
use crate::ui::{bits, icon, spring};
use crate::{Nav, Route};
use gpui::{div, prelude::*, px, AnyElement, Context, FocusHandle, Focusable, FontWeight, KeyDownEvent, MouseButton, MouseMoveEvent, MouseUpEvent, ObjectFit, ScrollHandle, SharedString, Window};
use crate::ui::img;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::time::{Duration, Instant};

const GENRES: [&str; 13] = ["Action", "Adventure", "Animation", "Comedy", "Crime", "Drama", "Fantasy", "Horror", "Mystery", "Romance", "Sci-Fi", "Thriller", "Family"];

pub struct Pick {
    pub id: Option<String>,
    // starting one
    friends: Vec<Value>,
    with: HashSet<String>,
    kind: &'static str,
    genre: Option<&'static str>,
    going: Vec<Value>,
    starting: bool,
    loaded: bool,
    // one that's going
    m: Option<Value>,
    over: bool,
    left: Vec<Value>,
    /// answers the server hasn't had yet
    said: Vec<(String, bool)>,
    sending: bool,
    /// the card on its way out, which way, since when, and how far it had been dragged
    gone: Option<(Value, bool, Instant, f32)>,
    /// the last answer, to take back
    last: Option<(Value, bool)>,
    drag: Option<f32>,
    dx: f32,
    /// what just matched
    hit: Option<(Value, Instant)>,
    /// the picture behind it, and the one before (it goes from one to the other, never through black)
    art: (Option<String>, Option<String>),
    focus: FocusHandle,
    scroll: ScrollHandle,
}

thread_local! {
    /// somebody it was opened for, from their page: they're picked already
    static WITH: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}
pub fn with(id: String, cx: &mut gpui::App) {
    WITH.with(|w| *w.borrow_mut() = Some(id));
    Nav::go(Route::Pick(None), cx);
}
pub fn asked() -> bool {
    WITH.with(|w| w.borrow().is_some())
}

fn meta(c: &Value) -> Meta {
    Meta {
        id: c["id"].as_str().unwrap_or("").into(),
        kind: c["type"].as_str().unwrap_or("movie").into(),
        name: c["name"].as_str().unwrap_or("").into(),
        poster: c["poster"].as_str().map(String::from),
        background: c["background"].as_str().map(String::from),
        logo: c["logo"].as_str().map(String::from),
        description: c["about"].as_str().map(String::from),
        ..Default::default()
    }
}

async fn ask(method: &str, path: String, body: Value) -> Result<Value, String> {
    let r = api::call::<Value>("crew_social", json!({ "method": method, "path": path, "body": body })).await?;
    match r["error"].as_str() {
        Some(e) => Err(e.to_string()),
        None => Ok(r),
    }
}

impl Pick {
    pub fn new(id: Option<String>, cx: &mut Context<Self>) -> Self {
        let me = Self {
            id: id.clone(), friends: vec![], with: id.is_none().then(|| WITH.with(|w| w.borrow_mut().take())).flatten().into_iter().collect(), kind: "movie", genre: None, going: vec![], starting: false, loaded: false, m: None, over: false, left: vec![], said: vec![], sending: false,
            gone: None, last: None, drag: None, dx: 0., hit: None, art: (None, None), focus: cx.focus_handle(), scroll: ScrollHandle::new(),
        };
        match id {
            Some(id) => {
                cx.spawn(async move |this, cx| loop {
                    let r = ask("GET", format!("/v1/match/{id}"), Value::Null).await;
                    let ok = this.update(cx, |p, cx| {
                        p.loaded = true;
                        match r {
                            Ok(v) => p.heard(v["match"].clone(), None, cx),
                            // (over, or never yours)
                            Err(e) if e.contains("over") => p.over = true,
                            Err(_) => {}
                        }
                        cx.notify();
                        !p.over
                    });
                    if !matches!(ok, Ok(true)) {
                        break;
                    }
                    crate::timer::after(Duration::from_secs(5)).await;
                })
                .detach();
            }
            None => {
                cx.spawn(async move |this, cx| {
                    let (f, g) = futures::join!(ask("GET", "/v1/me/friends".into(), Value::Null), ask("GET", "/v1/match".into(), Value::Null));
                    let _ = this.update(cx, |p, cx| {
                        p.friends = f.ok().and_then(|f| f["friends"].as_array().cloned()).unwrap_or_default();
                        p.going = g.ok().and_then(|g| g["matches"].as_array().cloned()).unwrap_or_default();
                        // (one friend: them, then)
                        if p.friends.len() == 1 {
                            p.with.extend(p.friends[0]["id"].as_str().map(String::from));
                        }
                        p.loaded = true;
                        cx.notify();
                    });
                })
                .detach();
            }
        }
        me
    }

    /// The server's word on it: the others' progress and matches are its; the cards still here keep their order.
    fn heard(&mut self, m: Value, hit: Option<Value>, cx: &mut Context<Self>) {
        if m.is_null() {
            return;
        }
        let waiting: HashSet<&str> = self.said.iter().map(|s| s.0.as_str()).collect();
        let fresh: Vec<Value> = m["left"].as_array().into_iter().flatten().filter(|c| !waiting.contains(c["id"].as_str().unwrap_or(""))).cloned().collect();
        if self.m.is_none() {
            self.left = fresh;
        } else if fresh.len() > 3 {
            // the two on show stay; behind them, the order it comes in now
            let top: Vec<Value> = self.left.iter().take(2).cloned().collect();
            let ids: HashSet<String> = top.iter().filter_map(|c| c["id"].as_str().map(String::from)).collect();
            self.left = top.into_iter().chain(fresh.into_iter().filter(|c| !ids.contains(c["id"].as_str().unwrap_or("")))).collect();
        }
        // a match that came in while you were away from it
        let old = self.m.as_ref().map_or(0, |o| o["hits"].as_array().map_or(0, |h| h.len()));
        let new = m["hits"].as_array().map_or(0, |h| h.len());
        if let Some(h) = hit.or_else(|| (self.m.is_some() && new > old).then(|| m["hits"][0].clone())) {
            self.hit = Some((h, Instant::now()));
        }
        self.m = Some(m);
        cx.notify();
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        if self.with.is_empty() || self.starting {
            return;
        }
        self.starting = true;
        cx.notify();
        let body = json!({ "with": self.with.iter().collect::<Vec<_>>(), "kind": self.kind, "genre": self.genre });
        cx.spawn(async move |this, cx| {
            let r = ask("POST", "/v1/match".into(), body).await;
            let _ = this.update(cx, |p, cx| {
                p.starting = false;
                match r {
                    Ok(v) => Nav::swap(Route::Pick(v["match"]["id"].as_str().map(String::from)), cx),
                    Err(e) => Nav::toast(e, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn answer(&mut self, yes: bool, cx: &mut Context<Self>) {
        if self.left.is_empty() || self.hit.is_some() || self.id.is_none() {
            return;
        }
        let c = self.left.remove(0);
        self.said.push((c["id"].as_str().unwrap_or("").into(), yes));
        self.last = Some((c.clone(), yes));
        self.gone = Some((c, yes, Instant::now(), self.dx));
        (self.drag, self.dx) = (None, 0.);
        self.send(cx);
        cx.notify();
    }

    fn undo(&mut self, cx: &mut Context<Self>) {
        let Some((c, _)) = self.last.take() else { return };
        self.said.retain(|s| Some(s.0.as_str()) != c["id"].as_str());
        self.left.insert(0, c);
        self.gone = None;
        cx.notify();
    }

    /// what you've said goes over in one go, a moment after (a quick run of answers is one message)
    fn send(&mut self, cx: &mut Context<Self>) {
        if self.sending {
            return;
        }
        self.sending = true;
        let Some(id) = self.id.clone() else { return };
        cx.spawn(async move |this, cx| {
            loop {
                crate::timer::after(Duration::from_millis(650)).await;
                let Ok(said) = this.update(cx, |p, _| p.said.clone()) else { return };
                if said.is_empty() {
                    break;
                }
                let answers: serde_json::Map<String, Value> = said.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
                let r = ask("POST", format!("/v1/match/{id}"), json!({ "answers": answers })).await;
                let ok = this.update(cx, |p, cx| match r {
                    Ok(v) => {
                        p.said.retain(|s| !said.contains(s));
                        p.heard(v["match"].clone(), v["hit"].get(0).cloned(), cx);
                        true
                    }
                    Err(e) => {
                        p.over |= e.contains("over");
                        cx.notify();
                        !p.over
                    }
                });
                if !matches!(ok, Ok(true)) {
                    break;
                }
            }
            let _ = this.update(cx, |p, _| p.sending = false);
        })
        .detach();
    }

    fn end(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.id.clone() else { return };
        cx.spawn(async move |_, _| {
            let _ = ask("DELETE", format!("/v1/match/{id}"), Value::Null).await;
        })
        .detach();
        Nav::swap(Route::Pick(None), cx);
    }

    pub fn key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        match e.keystroke.key.as_str() {
            "right" => self.answer(true, cx),
            "left" => self.answer(false, cx),
            "z" if e.keystroke.modifiers.control || e.keystroke.modifiers.platform => self.undo(cx),
            "enter" | "escape" if self.hit.is_some() => self.hit = None,
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn poster(c: &Value, w: f32, h: f32) -> AnyElement {
        let name = c["name"].as_str().unwrap_or("").to_string();
        let r = 18.;
        let words = move || div().size_full().rounded(px(r)).bg(gpui::rgb(0x1c1c1c)).flex().items_center().justify_center().p(px(24.)).text_center().text_size(px(22.)).font_weight(FontWeight::BOLD).child(name.clone()).into_any_element();
        // (the medium one is soft at this size)
        let big = c["poster"].as_str().map(|p| p.replace("/poster/medium/", "/poster/big/").replace("/poster/small/", "/poster/big/"));
        div()
            .w(px(w))
            .h(px(h))
            .rounded(px(r))
            .bg(gpui::rgb(0x1c1c1c))
            .child(match big {
                Some(u) => img(u).size_full().rounded(px(r)).object_fit(ObjectFit::Cover).with_fallback(words).into_any_element(),
                None => words(),
            })
            .into_any_element()
    }

    // ------------------------------------------------------------ the page you start it from

    fn begin(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let g = theme::GUTTER;
        let any = !self.with.is_empty();
        let faces = self.friends.iter().enumerate().map(|(i, f)| {
            let id = f["id"].as_str().unwrap_or("").to_string();
            let name = f["name"].as_str().unwrap_or("").to_string();
            let on = self.with.contains(&id);
            let key = format!("pick-f{i}");
            let (h, d) = spring::feel(&key);
            let lit = spring::to(&format!("{key}~on"), if on { 1. } else { 0. }, 0.28, 0.8);
            spring::hot(div().id(SharedString::from(key.clone())), &key)
                .flex_none()
                .w(px(96.))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(9.))
                .cursor_pointer()
                .on_click(cx.listener(move |p, _, _, cx| {
                    if !p.with.remove(&id) {
                        if p.with.len() >= 5 {
                            return Nav::toast("Six of you is the most".into(), cx);
                        }
                        p.with.insert(id.clone());
                    }
                    cx.notify();
                }))
                .child(
                    div()
                        .relative()
                        .top(px(spring::rise(h, d, 5.)))
                        .child(div().opacity(if any { 0.42 + 0.58 * lit } else { 0.72 + 0.28 * h }).child(bits::avatar(f["avatar"].as_str(), &name, 76.)))
                        .child(
                            div().absolute().right(px(-1.)).bottom(px(-1. - 6. * (1. - lit))).opacity(lit).size(px(26.)).rounded_full().bg(theme::text()).flex().items_center().justify_center().child(icon("i-check", 16.).text_color(gpui::black())),
                        ),
                )
                .child(div().max_w(px(92.)).truncate().text_size(px(13.5)).line_height(px(18.)).font_weight(FontWeight::MEDIUM).text_color(theme::white(0.55 + 0.45 * lit)).child(name))
        });
        let kinds = [("movie", "Films"), ("series", "Shows"), ("any", "Both")];
        let chip = |label: &str, on: bool, id: String| bits::chip(id, label.to_string(), on, false);
        let small = |t: &'static str| div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).text_color(theme::label2()).child(t);
        let going: Vec<AnyElement> = self
            .going
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let key = format!("pick-g{i}");
                let id = m["id"].as_str().unwrap_or("").to_string();
                let others: Vec<(Option<String>, String)> = m["people"].as_array().into_iter().flatten().filter(|p| p["me"] != true).map(|p| (p["avatar"].as_str().map(String::from), p["name"].as_str().unwrap_or("").to_string())).collect();
                let names = others.iter().map(|o| o.1.as_str()).collect::<Vec<_>>().join(", ");
                let hits = m["hits"].as_array().map_or(0, |h| h.len());
                let wait = m["waiting"].as_i64().unwrap_or(0);
                let art = m["hits"][0]["background"].as_str().or(m["left"][0]["background"].as_str()).map(String::from);
                let line = match (hits, wait) {
                    (0, 0) => "Waiting for them".to_string(),
                    (0, n) => format!("{n} left for you"),
                    (1, _) => "1 match".to_string(),
                    (n, _) => format!("{n} matches"),
                };
                let l = spring::feel(&key).0;
                bits::card(&key, 16.)
                    .flex_none()
                    .w(px(300.))
                    .h(px(168.))
                    .relative()
                    .child(
                        spring::hot(div().id(SharedString::from(key.clone())), &key)
                            .size_full()
                            .cursor_pointer()
                            .on_click(move |_, _, cx| Nav::go(Route::Pick(Some(id.clone())), cx))
                            .children(art.map(|a| img(a).absolute().size_full().rounded(px(16.)).object_fit(ObjectFit::Cover)))
                            .child(div().absolute().size_full().rounded(px(16.)).bg(gpui::linear_gradient(180., gpui::linear_color_stop(theme::black(0.12), 0.2), gpui::linear_color_stop(theme::black(0.86), 1.))))
                            .child(
                                div()
                                    .absolute()
                                    .left(px(16.))
                                    .right(px(16.))
                                    .bottom(px(14.))
                                    .flex()
                                    .items_center()
                                    .gap(px(11.))
                                    .child(bits::faces(&others, 32.))
                                    .child(div().min_w_0().flex().flex_col().child(div().truncate().text_size(px(15.5)).font_weight(FontWeight::SEMIBOLD).child(names)).child(div().text_size(px(13.)).text_color(theme::white(0.7)).child(line))),
                            )
                            .children(bits::shine(l, 16.)),
                    )
                    .into_any_element()
            })
            .collect();
        let start = self.starting;
        div()
            .id("pick-start")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(
                div()
                    .pt(px(100.))
                    .pb(px(60.))
                    .flex()
                    .flex_col()
                    .gap(px(28.))
                    .child(
                        div()
                            .px(px(g))
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(div().text_size(px(34.)).line_height(px(40.)).font_weight(FontWeight::BOLD).child("Can't agree on something?"))
                            .child(div().max_w(px(560.)).text_size(px(16.)).line_height(px(24.)).text_color(theme::label2()).child("You both go through the same stack and say yes or no, whenever you like. What you both want comes up. Nothing either of you has seen is in it.")),
                    )
                    .when(!going.is_empty(), |d| {
                        d.child(div().flex().flex_col().gap(px(13.)).child(div().px(px(g)).child(bits::heading("Going on"))).child(crate::ui::rows::scroller("pick-going", div().id("pick-going").overflow_x_scroll().flex().gap(px(14.)).px(px(g)).py(px(6.)).children(going))))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(13.))
                            .child(div().px(px(g)).child(small("With")))
                            .child(match self.friends.is_empty() {
                                true if self.loaded => div()
                                    .px(px(g))
                                    .flex()
                                    .items_center()
                                    .gap(px(16.))
                                    .child(div().text_size(px(15.)).text_color(theme::label2()).child("You haven't added anyone yet."))
                                    .child(bits::pill("pick-add", Some("i-plus"), "Add a Friend", bits::Look::Card, 38.).on_click(|_, _, cx| Nav::go(Route::Friends, cx)))
                                    .into_any_element(),
                                _ => crate::ui::rows::scroller("pick-friends", div().id("pick-friends").min_h(px(112.)).overflow_x_scroll().flex().gap(px(4.)).px(px(g - 10.)).pt(px(6.)).children(faces)).into_any_element(),
                            }),
                    )
                    .child(
                        div()
                            .px(px(g))
                            .flex()
                            .flex_col()
                            .gap(px(12.))
                            .child(small("What"))
                            .child(div().flex().gap(px(9.)).children(kinds.iter().map(|&(k, l)| {
                                chip(l, self.kind == k, format!("pick-k-{k}")).on_click(cx.listener(move |p, _, _, cx| {
                                    p.kind = k;
                                    cx.notify();
                                }))
                            })))
                            .child(
                                div()
                                    .max_w(px(1120.))
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(9.))
                                    .child(chip("Any Kind", self.genre.is_none(), "pick-g-any".into()).on_click(cx.listener(|p, _, _, cx| {
                                        p.genre = None;
                                        cx.notify();
                                    })))
                                    .children(GENRES.iter().map(|&n| {
                                        chip(n, self.genre == Some(n), format!("pick-g-{n}")).on_click(cx.listener(move |p, _, _, cx| {
                                            p.genre = if p.genre == Some(n) { None } else { Some(n) };
                                            cx.notify();
                                        }))
                                    })),
                            ),
                    )
                    .child(
                        div().px(px(g)).flex().child(
                            bits::pill("pick-go", None, if start { "Getting the stack…" } else { "Start" }, bits::Look::White, 48.)
                                .min_w(px(190.))
                                .when(!any || start, |d| d.opacity(0.4))
                                .on_click(cx.listener(|p, _, _, cx| p.start(cx))),
                        ),
                    ),
            )
            .into_any_element()
    }

    // ------------------------------------------------------------ the stack

    fn stack(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(m) = self.m.clone() else { return div().into_any_element() };
        let (vw, vh) = (f32::from(window.viewport_size().width), f32::from(window.viewport_size().height));
        let ph = (vh - 96. - 170.).clamp(300., 640.);
        let pw = (ph * 2. / 3.).round();
        let side = (vw - pw - 56. - theme::GUTTER * 2.).clamp(240., 430.);
        let total = m["total"].as_i64().unwrap_or(1).max(1);

        let mut cards: Vec<AnyElement> = vec![];
        // the ones underneath: a little lower and smaller, coming up as the top one goes
        let step = match &self.gone {
            Some((_, _, t, _)) => 1. - (1. - spring::cl(t.elapsed().as_secs_f32() / 0.34)).powi(3),
            None => 1.,
        };
        let pull = spring::cl(self.dx.abs() / 160.);
        for (i, c) in self.left.iter().take(3).enumerate().rev() {
            let deep = (i as f32 + (1. - step) - if i > 0 { pull * 0.9 } else { 0. }).max(0.);
            let (w, h) = (pw - deep * 26., ph - deep * 39.);
            let top = i == 0 && self.gone.is_none();
            let dx = if i == 0 { self.dx } else { 0. };
            let mut d = div().absolute().left(px(spring::snap((pw - w) / 2. + dx))).top(px(spring::snap((ph - h) + deep * 15. + dx.abs() * 0.05))).opacity(if deep > 1.6 { (2.6 - deep).clamp(0., 1.) } else { 1. });
            d = d.shadow(vec![bits::drop(16., 40., if i == 0 { 0.55 } else { 0.25 })]).rounded(px(18.));
            cards.push(
                d.child(Self::poster(c, w, h))
                    .child(div().absolute().size_full().top_0().left_0().rounded(px(18.)).bg(theme::black((deep * 0.34).min(0.7))))
                    .when(top, |d| d.child(self.stamp(self.dx)))
                    .into_any_element(),
            );
        }
        if let Some((c, yes, t, from)) = &self.gone {
            let k = spring::cl(t.elapsed().as_secs_f32() / 0.34);
            if k < 1. {
                window.request_animation_frame();
                let e = k * k * (3. - 2. * k);
                let to = if *yes { pw * 1.15 } else { -pw * 1.15 };
                let x = from + (to - from) * e;
                cards.push(div().absolute().left(px(x)).top(px(e * 26.)).opacity(1. - k.powi(2)).child(Self::poster(c, pw, ph)).child(self.stamp(if *yes { 160. } else { -160. })).into_any_element());
            } else {
                self.gone = None;
            }
        }
        let c = self.left.first().cloned();
        let art = c.as_ref().and_then(|c| c["background"].as_str().map(String::from));
        let id = c.as_ref().and_then(|c| c["id"].as_str()).unwrap_or("done").to_string();
        if self.art.0 != art {
            self.art = (art.clone(), self.art.0.take());
        }
        let next = self.left.get(1).and_then(|c| c["background"].as_str().map(String::from));
        let was = self.art.1.clone();
        let fade = spring::cl(spring::to(&format!("pick-art-{id}"), 1., 0.6, 1.));

        let facts: Vec<String> = c
            .iter()
            .flat_map(|c| {
                let s = |k: &str| c[k].as_str().map(String::from);
                [s("year").map(|y| y.trim_end_matches(['-', '–']).to_string()), s("runtime"), s("rating").filter(|r| !r.is_empty()).map(|r| format!("★ {r}"))].into_iter().flatten().chain(c["genres"].as_array().into_iter().flatten().take(2).filter_map(|g| g.as_str().map(String::from))).collect::<Vec<_>>()
            })
            .collect();
        let hits: Vec<Value> = m["hits"].as_array().cloned().unwrap_or_default();
        let people = m["people"].as_array().cloned().unwrap_or_default();
        let many = people.len() > 2;
        let quiet = self.left.is_empty();
        let info = div()
            .w(px(side))
            .flex_none()
            .flex()
            .flex_col()
            .children(c.as_ref().map(|c| {
                let name = c["name"].as_str().unwrap_or("").to_string();
                let n2 = name.clone();
                let words = move || div().text_size(px(32.)).line_height(px(37.)).font_weight(FontWeight::BOLD).child(n2.clone()).into_any_element();
                let mm = meta(c);
                div()
                    .opacity(fade)
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(match c["logo"].as_str() {
                        Some(u) => img(u.to_string()).h(px(92.)).w(px(side.min(330.))).object_fit(ObjectFit::Contain).with_fallback(words).into_any_element(),
                        None => words(),
                    })
                    .child(div().text_size(px(14.5)).font_weight(FontWeight::MEDIUM).text_color(theme::white(0.72)).child(facts.join("  ·  ")))
                    .children(c["about"].as_str().map(|t| div().text_size(px(15.)).line_height(px(23.)).line_clamp(5).text_ellipsis().text_color(theme::white(0.82)).child(t.to_string())))
                    .child(
                        div()
                            .id("pick-more")
                            .cursor_pointer()
                            .text_size(px(14.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::label2())
                            .hover(|s| s.text_color(theme::text()))
                            .on_click(move |_, _, cx| Nav::detail(&mm, cx))
                            .child("More about it"),
                    )
            }))
            .when(quiet, |d| {
                let others = people.iter().filter(|p| p["me"] != true).any(|p| p["done"].as_i64().unwrap_or(0) < total);
                d.child(div().text_size(px(30.)).line_height(px(36.)).font_weight(FontWeight::BOLD).child(if hits.is_empty() && !others { "Nothing you both want" } else { "That's the lot" }))
                    .child(div().mt(px(10.)).text_size(px(15.5)).line_height(px(23.)).text_color(theme::label2()).child(if others { "You'll hear when they've picked something you want too." } else if hits.is_empty() { "Tough crowd. Another stack might do it." } else { "Now one of these, and you're set." }))
            })
            // how far everybody is
            .child(div().mt(px(26.)).flex().flex_col().gap(px(11.)).children(people.iter().enumerate().map(|(i, p)| {
                let name = if p["me"] == true { "You".to_string() } else { p["name"].as_str().unwrap_or("").to_string() };
                let done = if p["me"] == true { total - self.left.len() as i64 } else { p["done"].as_i64().unwrap_or(0) }.clamp(0, total);
                let f = spring::to(&format!("pick-p{i}"), done as f32 / total as f32, 0.5, 1.);
                div().flex().items_center().gap(px(11.)).child(bits::avatar(p["avatar"].as_str(), p["name"].as_str().unwrap_or("?"), 28.)).child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(5.))
                        .child(div().flex().justify_between().text_size(px(13.)).font_weight(FontWeight::MEDIUM).child(name).child(div().text_color(theme::label3()).child(if done >= total { "done".into() } else { format!("{done} of {total}") })))
                        .child(div().h(px(3.)).w_full().rounded_full().bg(theme::white(0.14)).child(div().h_full().rounded_full().bg(theme::white(0.82)).w(gpui::relative(f.clamp(0., 1.))))),
                )
            })))
            .when(!hits.is_empty(), |d| {
                d.child(div().mt(px(26.)).mb(px(11.)).text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(if many { "You all want" } else { "You both want" })).child(div().flex().gap(px(10.)).children(hits.iter().take(5).enumerate().map(|(i, h)| {
                    let key = format!("pick-h{i}");
                    let (a, b) = spring::feel(&key);
                    let h2 = h.clone();
                    spring::hot(div().id(SharedString::from(key.clone())), &key)
                        .relative()
                        .top(px(spring::rise(a, b, 4.)))
                        .cursor_pointer()
                        .on_click(cx.listener(move |p, _, _, cx| {
                            p.hit = Some((h2.clone(), Instant::now()));
                            cx.notify();
                        }))
                        .child(img(h["poster"].as_str().unwrap_or("").to_string()).w(px(74.)).h(px(111.)).rounded(px(9.)).object_fit(ObjectFit::Cover))
                })))
            });

        let btn = |id: &'static str, ic: &'static str, tint: Option<gpui::Hsla>| {
            let (h, d) = spring::feel(id);
            spring::hot(div().id(id), id)
                .relative()
                .top(px(spring::rise(h, d, 4.)))
                .size(px(66.))
                .rounded_full()
                .bg(theme::white(0.11 + 0.07 * h))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .child(icon(ic, 28.).text_color(tint.unwrap_or(theme::text().into())))
        };
        let last = self.last.is_some() && self.gone.is_none();
        div()
            .id("pick-stack")
            .size_full()
            .relative()
            .overflow_hidden()
            .children(was.filter(|_| fade < 1.).map(|a| div().absolute().size_full().opacity(0.55).child(img(a).size_full().object_fit(ObjectFit::Cover))))
            .children(art.map(|a| div().absolute().size_full().opacity(if self.art.1.is_some() { fade } else { 0.55 * fade }).bg(gpui::black()).child(img(a).size_full().opacity(0.55).object_fit(ObjectFit::Cover))))
            // (the next one's fetched before it's needed)
            .children(next.map(|a| img(a).absolute().size(px(1.)).opacity(0.)))
            .child(div().absolute().size_full().bg(gpui::linear_gradient(180., gpui::linear_color_stop(theme::black(0.5), 0.), gpui::linear_color_stop(theme::black(0.88), 1.))))
            .on_mouse_move(cx.listener(|p, e: &MouseMoveEvent, _, cx| {
                if let Some(x) = p.drag {
                    if e.pressed_button == Some(MouseButton::Left) {
                        p.dx = f32::from(e.position.x) - x;
                    } else {
                        (p.drag, p.dx) = (None, 0.);
                    }
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|p, _: &MouseUpEvent, _, cx| {
                    if p.drag.take().is_some() {
                        if p.dx.abs() > 110. {
                            p.answer(p.dx > 0., cx)
                        } else {
                            p.dx = 0.;
                        }
                        cx.notify();
                    }
                }),
            )
            .child(
                // (the words first: the card goes over them as it's dragged across)
                div().absolute().size_full().pt(px(84.)).flex().flex_row_reverse().items_center().justify_center().gap(px(56.)).child(info).child(
                    div()
                        .flex_none()
                        .w(px(pw))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(26.))
                        .child(
                            div().id("pick-card").relative().w(px(pw)).h(px(ph)).when(!quiet, |d| d.cursor_grab()).on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|p, e: &gpui::MouseDownEvent, window, cx| {
                                    window.focus(&p.focus, cx);
                                    if !p.left.is_empty() {
                                        p.drag = Some(f32::from(e.position.x));
                                        p.gone = None;
                                    }
                                }),
                            )
                            .when(quiet && self.gone.is_none(), |d| {
                                d.child(div().size_full().rounded(px(18.)).bg(theme::white(0.05)).flex().items_center().justify_center().child(icon("couch", 64.).text_color(theme::white(0.25))))
                            })
                            .children(cards),
                        )
                        .child(
                            div()
                                .h(px(66.))
                                .flex()
                                .items_center()
                                .gap(px(22.))
                                .when(!quiet, |d| {
                                    d.child(btn("pick-no", "i-x", None).on_click(cx.listener(|p, _, _, cx| p.answer(false, cx))))
                                        .child(
                                            bits::round("pick-undo", "i-again", 44., None).opacity(if last { 1. } else { 0.25 }).tooltip(crate::ui::tip("Take that back")).on_click(cx.listener(|p, _, _, cx| p.undo(cx))),
                                        )
                                        .child(btn("pick-yes", "i-heart-on", Some(gpui::rgb(0xff5d73).into())).on_click(cx.listener(|p, _, _, cx| p.answer(true, cx))))
                                })
                                .when(quiet, |d| {
                                    d.child(bits::pill("pick-again", None, "New Stack", bits::Look::White, 44.).on_click(|_, _, cx| Nav::swap(Route::Pick(None), cx))).child(bits::pill("pick-end", None, "Finish", bits::Look::Card, 44.).on_click(cx.listener(|p, _, _, cx| p.end(cx))))
                                }),
                        ),
                ),
            )
            .children(self.matched(vw, vh, many, window, cx))
            .into_any_element()
    }

    /// YES or NO coming up on the card as it's dragged
    fn stamp(&self, dx: f32) -> AnyElement {
        let a = spring::cl((dx.abs() - 18.) / 90.);
        let yes = dx > 0.;
        let d = div().absolute().top(px(22.)).opacity(a).size(px(64.)).rounded_full().flex().items_center().justify_center();
        let d = if yes { d.left(px(22.)).bg(gpui::rgb(0xff5d73)) } else { d.right(px(22.)).bg(gpui::rgb(0xffffff)) };
        d.child(icon(if yes { "i-heart-on" } else { "i-x" }, 32.).text_color(if yes { gpui::rgb(0xffffff) } else { gpui::rgb(0x000000) })).into_any_element()
    }

    /// "You both want this"
    fn matched(&mut self, vw: f32, vh: f32, many: bool, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (h, t) = self.hit.clone()?;
        let k = |from: f32, len: f32| 1. - (1. - spring::cl((t.elapsed().as_secs_f32() - from) / len)).powi(3);
        if t.elapsed().as_secs_f32() < 1.4 {
            window.request_animation_frame();
        }
        let m = meta(&h);
        let name = m.name.clone();
        let faces: Vec<(Option<String>, String)> = self.m.as_ref().map(|m| m["people"].as_array().into_iter().flatten().map(|p| (p["avatar"].as_str().map(String::from), p["name"].as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
        let up = |a: f32| div().relative().top(px(spring::snap(18. * (1. - a)))).opacity(a);
        let (m1, m2) = (m.clone(), m.clone());
        Some(
            div()
                .id("pick-hit")
                .occlude()
                .absolute()
                .top_0()
                .left_0()
                .w(px(vw))
                .h(px(vh))
                .bg(theme::black(0.96 * k(0., 0.3)))
                .children(m.background.clone().map(|b| div().absolute().size_full().opacity(0.62 * k(0.05, 0.8)).child(img(b).size_full().object_fit(ObjectFit::Cover))))
                .child(div().absolute().size_full().opacity(k(0., 0.3)).bg(gpui::linear_gradient(180., gpui::linear_color_stop(theme::black(0.15), 0.25), gpui::linear_color_stop(theme::black(0.94), 0.95))))
                .child(
                    div()
                        .absolute()
                        .bottom(px((vh * 0.13).min(120.)))
                        .w_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(20.))
                        .child(up(k(0.15, 0.5)).child(bits::faces(&faces, 58.)))
                        .child(up(k(0.25, 0.5)).text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).text_color(theme::white(0.85)).child(if many { "You all want this" } else { "You both want this" }))
                        .child(up(k(0.32, 0.55)).child(match m.logo.clone() {
                            Some(u) => img(u).h(px(120.)).w(px(420.)).object_fit(ObjectFit::Contain).with_fallback(move || crate::ui::hero::big_name(&name, 620.)).into_any_element(),
                            None => crate::ui::hero::big_name(&name, 620.),
                        }))
                        .child(
                            up(k(0.45, 0.5))
                                .mt(px(8.))
                                .flex()
                                .gap(px(12.))
                                .child(bits::pill("pick-party", Some("i-party"), "Plan It Together", bits::Look::White, 48.).on_click(move |_, _, cx| Nav::plan_party(&m1, cx)))
                                .child(bits::pill("pick-open", None, "Open", bits::Look::Glass, 48.).on_click(move |_, _, cx| Nav::detail(&m2, cx)))
                                .child(bits::pill("pick-on", None, "Keep Going", bits::Look::Glass, 48.).on_click(cx.listener(|p, _, _, cx| {
                                    p.hit = None;
                                    cx.notify();
                                }))),
                        ),
                )
                .into_any_element(),
        )
    }
}

impl Focusable for Pick {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Pick {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let inner = if self.id.is_none() {
            self.begin(cx)
        } else if self.over {
            div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(18.))
                .child(div().text_size(px(22.)).font_weight(FontWeight::SEMIBOLD).child("This one's over"))
                .child(bits::pill("pick-new", None, "Start Another", bits::Look::White, 44.).on_click(|_, _, cx| Nav::swap(Route::Pick(None), cx)))
                .into_any_element()
        } else {
            self.stack(window, cx)
        };
        div().size_full().track_focus(&self.focus).on_key_down(cx.listener(|p, e: &KeyDownEvent, _, cx| p.key(e, cx))).child(inner)
    }
}
