//! The Couch tab: who's watching right now, upcoming watch parties, and the
//! crew.
use crate::api::{self, sized};
use crate::theme;
use crate::Nav;
use crate::ui::input::TextInput;
use gpui::{div, img, linear_color_stop, linear_gradient, prelude::*, px, Context, Entity, FontWeight, ObjectFit, ScrollHandle, SharedString, Window};
use serde_json::{json, Value};
use std::time::Duration;

pub struct Couch {
    members: Vec<Value>,
    people: Vec<Value>,
    parties: Vec<Value>,
    me: String,
    setup: Option<bool>,
    scroll: ScrollHandle,
    /// friends (by couch name, alongside the crew): { me, friends, incoming, outgoing }
    friends: Value,
    reports: Vec<Value>,
    /// get-togethers that happened (what, when, who)
    past: Vec<Value>,
    /// what friends and the crew said lately (reviews, scores, games)
    said: Vec<Value>,
    /// lists people made public
    lists: Vec<Value>,
    /// the friends page (add, answer, manage) is open over the couch
    friends_open: bool,
    add: Entity<TextInput>,
    handle: Entity<TextInput>,
}

async fn me_call(method: &str, path: &str, body: Value) -> Result<Value, String> {
    api::call::<Value>("crew_social", json!({ "method": method, "path": path, "body": body })).await
}

impl Couch {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let add = cx.new(|cx| TextInput::new("a friend's couch name", cx));
        let handle = cx.new(|cx| TextInput::new("pick your couch name", cx));
        cx.subscribe(&add, |c: &mut Self, _, _: &crate::ui::input::Submitted, cx| c.add_friend(cx)).detach();
        cx.subscribe(&handle, |c: &mut Self, _, _: &crate::ui::input::Submitted, cx| c.save_handle(cx)).detach();
        let me = Self { members: vec![], people: vec![], parties: vec![], me: String::new(), setup: None, scroll: ScrollHandle::new(), friends: Value::Null, reports: vec![], past: vec![], said: vec![], lists: vec![], friends_open: false, add, handle };
        // refresh every 20 s while it's around (the slower rows every 2 minutes)
        let mut round = 0u32;
        cx.spawn(async move |this, cx| loop {
            round += 1;
            let crew = api::call::<Value>("crew_list", json!({})).await.unwrap_or(json!({ "setup": false }));
            let people = api::call::<Value>("crew_social", json!({ "method": "GET", "path": "/v1/people", "body": Value::Null })).await.unwrap_or_default();
            let parties = api::call::<Value>("crew_social", json!({ "method": "GET", "path": "/v1/parties", "body": Value::Null })).await.unwrap_or_default();
            let me = api::call::<Value>("discord_me", json!({})).await.unwrap_or_default();
            let friends = me_call("GET", "/v1/me/friends", Value::Null).await.ok();
            let reports = if friends.as_ref().is_some_and(|f| f["me"]["admin"].as_bool() == Some(true)) { me_call("GET", "/v1/me/reports", Value::Null).await.ok() } else { None };
            let slow = if round % 6 == 1 {
                let past = me_call("GET", "/v1/parties/past", Value::Null).await.ok().and_then(|v| v["past"].as_array().cloned());
                let mut said: Vec<Value> = vec![];
                for path in ["/v1/activity", "/v1/me/friends/activity"] {
                    said.extend(me_call("GET", path, Value::Null).await.ok().and_then(|v| v["feed"].as_array().cloned()).unwrap_or_default());
                }
                // public lists of the crew and friends (a dozen people at most)
                let mut who: Vec<String> = people["people"].as_array().into_iter().flatten().chain(friends.as_ref().and_then(|f| f["friends"].as_array()).into_iter().flatten()).filter_map(|p| p["id"].as_str().map(String::from)).collect();
                who.sort();
                who.dedup();
                let mut lists: Vec<Value> = vec![];
                for id in who.into_iter().take(12) {
                    lists.extend(me_call("GET", &format!("/v1/me/lists/of/{id}"), Value::Null).await.ok().and_then(|v| v["lists"].as_array().cloned()).unwrap_or_default());
                }
                Some((past, said, lists))
            } else {
                None
            };
            let ok = this
                .update(cx, |c, cx| {
                    // (a failed fetch keeps what was there)
                    if let Some(f) = friends {
                        c.friends = f;
                    }
                    if let Some(r) = reports {
                        c.reports = r["reports"].as_array().cloned().unwrap_or_default();
                    }
                    c.setup = Some(crew["setup"].as_bool() == Some(true));
                    c.members = crew["members"].as_array().cloned().unwrap_or_default();
                    c.people = people["people"].as_array().cloned().unwrap_or_default();
                    c.parties = parties["parties"].as_array().cloned().unwrap_or_default();
                    c.me = me["id"].as_str().unwrap_or("").to_string();
                    if let Some((past, said, lists)) = slow {
                        if let Some(p) = past {
                            c.past = p;
                        }
                        // newest first, never my own, each once; only what says something
                        let mine = [c.me.clone(), c.friends["me"]["id"].as_str().unwrap_or("").to_string()];
                        let mut seen = std::collections::HashSet::new();
                        let mut said: Vec<Value> = said
                            .into_iter()
                            .filter(|a| {
                                let who = a["who"].as_str().unwrap_or("");
                                let game = a["kind"] == "game" && a["score"].is_number();
                                let says = a["text"].as_str().is_some_and(|t| !t.is_empty()) || a["rating"].as_i64().unwrap_or(0) > 0;
                                !who.is_empty() && !mine.iter().any(|m| m == who) && (game || (says && a["title"]["id"].as_str().is_some_and(|i| i.starts_with("tt"))))
                            })
                            .filter(|a| seen.insert(format!("{}|{}|{}", a["who"], a["title"]["id"], a["kind"])))
                            .collect();
                        said.sort_by(|a, b| b["at"].as_f64().unwrap_or(0.).total_cmp(&a["at"].as_f64().unwrap_or(0.)));
                        said.truncate(20);
                        c.said = said;
                        let mut lists = lists;
                        lists.sort_by(|a, b| a["name"].as_str().unwrap_or("").cmp(b["name"].as_str().unwrap_or("")));
                        lists.dedup_by(|a, b| a["id"] == b["id"]);
                        c.lists = lists;
                    }
                    cx.notify();
                })
                .is_ok();
            if !ok {
                break;
            }
            crate::timer::after(Duration::from_secs(20)).await;
        })
        .detach();
        me
    }
}

impl Couch {
    /// do something on the friends list, say how it went, then read the list again
    fn friend_act(&mut self, path: &'static str, body: Value, done: &'static str, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let r = me_call("POST", path, body).await;
            let f = me_call("GET", "/v1/me/friends", Value::Null).await.ok();
            let rep = if path.starts_with("/v1/me/reports") { me_call("GET", "/v1/me/reports", Value::Null).await.ok() } else { None };
            let _ = this.update(cx, |c, cx| {
                if let Some(f) = f {
                    c.friends = f;
                }
                if let Some(r) = rep {
                    c.reports = r["reports"].as_array().cloned().unwrap_or_default();
                }
                Nav::toast(match r { Ok(_) => done.to_string(), Err(e) => e }, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// (the owner) take a reported review down for everyone
    fn remove_review(&mut self, title: String, id: String, cx: &mut Context<Self>) {
        cx.spawn(async move |_, cx| {
            let r = me_call("POST", &format!("/v1/me/reviews/{title}/remove"), json!({ "id": id })).await;
            let _ = cx.update(|cx| Nav::toast(match r { Ok(_) => "review removed".to_string(), Err(e) => e }, cx));
        })
        .detach();
    }

    fn add_friend(&mut self, cx: &mut Context<Self>) {
        let h = self.add.read(cx).content.trim().trim_start_matches('@').to_lowercase();
        if h.len() < 3 {
            return;
        }
        self.add.update(cx, |i, cx| i.set_text("", cx));
        self.friend_act("/v1/me/friends/add", json!({ "handle": h }), "asked", cx);
    }

    fn save_handle(&mut self, cx: &mut Context<Self>) {
        let h = self.handle.read(cx).content.trim().trim_start_matches('@').to_lowercase();
        if h.len() < 3 {
            return;
        }
        cx.spawn(async move |this, cx| {
            let r = me_call("PUT", "/v1/me/account", json!({ "handle": h })).await;
            let f = me_call("GET", "/v1/me/friends", Value::Null).await.ok();
            let _ = this.update(cx, |c, cx| {
                if let Some(f) = f {
                    c.friends = f;
                }
                Nav::toast(match r { Ok(_) => "that's your couch name".to_string(), Err(e) => e }, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// friends by couch name: add, answer, who's watching what; and (for whoever runs the place) the reports
    fn friends_section(&self, cx: &mut Context<Self>) -> gpui::Div {
        let f = &self.friends;
        let field = |e: &Entity<TextInput>| div().w(px(260.)).h(px(36.)).px(px(12.)).flex().items_center().rounded_full().bg(theme::white(0.08)).text_size(px(14.)).child(e.clone());
        let mut col = div().flex_none().mt(px(10.)).flex().flex_col().gap(px(12.)).child(div().text_size(px(24.)).font_weight(FontWeight::BLACK).child("friends"));
        match f["me"]["handle"].as_str() {
            None => {
                col = col
                    .child(div().text_size(px(14.)).text_color(theme::label2()).child("friends add you by your couch name (on iPhone too). pick one: 3 to 20 letters, numbers, _ or ."))
                    .child(div().flex().items_center().gap(px(8.)).child(field(&self.handle)).child(btn("fr-name".into(), "save", true).on_click(cx.listener(|c, _, _, cx| c.save_handle(cx)))));
            }
            Some(h) => {
                col = col.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(field(&self.add))
                        .child(btn("fr-add".into(), "add", true).on_click(cx.listener(|c, _, _, cx| c.add_friend(cx))))
                        .child(div().ml(px(8.)).text_size(px(13.)).text_color(theme::label2()).child(format!("you're @{h}"))),
                );
            }
        }
        let row = |p: &Value| {
            let name = p["name"].as_str().unwrap_or("someone").to_string();
            let handle = p["handle"].as_str().map(|h| format!("@{h}")).unwrap_or_default();
            let watching = p["watching"]["title"].as_str().map(|t| match p["watching"]["episode"].as_str().filter(|e| !e.is_empty()) {
                Some(e) => format!("watching {t} · {e}"),
                None => format!("watching {t}"),
            });
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(avatar(p["avatar"].as_str(), &name, 36.))
                .child(
                    div()
                        .w(px(260.))
                        .flex()
                        .flex_col()
                        .child(div().flex().gap(px(6.)).child(div().font_weight(FontWeight::SEMIBOLD).truncate().child(name)).child(div().text_size(px(13.)).text_color(theme::label2()).child(handle)))
                        .children(watching.map(|w| div().text_size(px(13.)).text_color(gpui::rgb(0x5cd68f)).truncate().child(w))),
                )
        };
        let id_of = |p: &Value| p["id"].as_str().unwrap_or("").to_string();
        for p in f["incoming"].as_array().into_iter().flatten() {
            let (a, b) = (id_of(p), id_of(p));
            col = col.child(
                row(p)
                    .child(div().text_size(px(13.)).text_color(theme::label2()).child("wants to be friends"))
                    .child(btn(SharedString::from(format!("fr-yes-{a}")), "accept", true).on_click(cx.listener(move |c, _, _, cx| c.friend_act("/v1/me/friends/accept", json!({ "id": a }), "you're friends", cx))))
                    .child(btn(SharedString::from(format!("fr-no-{b}")), "no", false).on_click(cx.listener(move |c, _, _, cx| c.friend_act("/v1/me/friends/remove", json!({ "id": b }), "turned down", cx)))),
            );
        }
        for p in f["friends"].as_array().into_iter().flatten() {
            let (a, b) = (id_of(p), id_of(p));
            col = col.child(
                row(p)
                    .child(btn(SharedString::from(format!("fr-rm-{a}")), "remove", false).on_click(cx.listener(move |c, _, _, cx| c.friend_act("/v1/me/friends/remove", json!({ "id": a }), "removed", cx))))
                    .child(btn(SharedString::from(format!("fr-bl-{b}")), "block", false).on_click(cx.listener(move |c, _, _, cx| c.friend_act("/v1/me/friends/block", json!({ "id": b }), "blocked", cx)))),
            );
        }
        for p in f["outgoing"].as_array().into_iter().flatten() {
            let a = id_of(p);
            col = col.child(
                row(p)
                    .child(div().text_size(px(13.)).text_color(theme::label2()).child("asked"))
                    .child(btn(SharedString::from(format!("fr-back-{a}")), "take back", false).on_click(cx.listener(move |c, _, _, cx| c.friend_act("/v1/me/friends/remove", json!({ "id": a }), "taken back", cx)))),
            );
        }
        if !self.reports.is_empty() {
            col = col.child(div().mt(px(10.)).text_size(px(24.)).font_weight(FontWeight::BLACK).child("reports")).child(div().text_size(px(13.)).text_color(theme::label2()).child("only you see these."));
            for r in &self.reports {
                let who = |n: &str, h: &str, id: &str| format!("{}{}", r[n].as_str().unwrap_or(r[id].as_str().unwrap_or("?")), r[h].as_str().map(|h| format!(" (@{h})")).unwrap_or_default());
                let line = format!("{} reported {} · {} · {}", who("byName", "byHandle", "by"), who("aboutName", "aboutHandle", "about"), r["what"].as_str().unwrap_or(""), r["why"].as_str().unwrap_or(""));
                let (at, by) = (r["at"].clone(), r["by"].clone());
                let key = format!("rep-{}", r["at"].as_f64().unwrap_or(0.) as i64);
                col = col.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(div().w(px(620.)).text_size(px(14.)).child(line))
                        .child(btn(SharedString::from(key), "done", false).on_click(cx.listener(move |c, _, _, cx| c.friend_act("/v1/me/reports/done", json!({ "at": at, "by": by }), "cleared", cx)))),
                );
                if let (Some(t), Some(id)) = (r["title"].as_str(), r["ref"].as_str()) {
                    let (t, id) = (t.to_string(), id.to_string());
                    let key = format!("rep-rm-{}", r["at"].as_f64().unwrap_or(0.) as i64);
                    col = col.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(div().w(px(620.)).text_size(px(13.)).italic().text_color(theme::label2()).child(format!("“{}”", r["text"].as_str().unwrap_or(""))))
                            .child(btn(SharedString::from(key), "remove review", false).on_click(cx.listener(move |c, _, _, cx| c.remove_review(t.clone(), id.clone(), cx)))),
                    );
                }
            }
        }
        col
    }
}

fn avatar(url: Option<&str>, name: &str, size: f32) -> impl IntoElement {
    div()
        .size(px(size))
        .flex_none()
        .rounded_full()
        .when(url.is_none(), |d| d.bg(theme::neon()))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(size * 0.42))
        .font_weight(FontWeight::BLACK)
        .child(match url {
            Some(u) => img(crate::net::face(u, size)).size_full().into_any_element(),
            None => div().child(name.chars().next().unwrap_or('?').to_uppercase().to_string()).into_any_element(),
        })
}

fn btn(id: SharedString, label: &str, primary: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px(px(16.))
        .h(px(36.))
        .flex()
        .items_center()
        .rounded_full()
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .when(primary, |d| d.bg(theme::text()).text_color(gpui::rgb(0x000000)).hover(|s| s.opacity(0.88)))
        .when(!primary, |d| d.bg(theme::white(0.12)).hover(|s| s.bg(theme::white(0.2))))
        .child(label.to_string())
}

/// "2 hours ago", "yesterday", "3 days ago" (from a time in ms)
fn ago(ms: f64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as f64;
    let m = ((now - ms) / 60_000.).max(0.) as i64;
    match m {
        0..=1 => "just now".into(),
        2..=59 => format!("{m} min ago"),
        60..=1439 => format!("{} h ago", m / 60),
        1440..=2879 => "yesterday".into(),
        _ => format!("{} days ago", m / 1440),
    }
}

fn heading(t: &str) -> gpui::Div {
    div().flex_none().text_size(px(22.)).font_weight(FontWeight::BLACK).child(t.to_string())
}

/// a title from a feed row ({ id, type, name, poster, background, logo })
fn meta_of(t: &Value) -> crate::api::Meta {
    crate::api::Meta {
        id: t["id"].as_str().or(t["metaId"].as_str()).unwrap_or("").split(':').next().unwrap_or("").into(),
        kind: t["type"].as_str().unwrap_or("movie").into(),
        name: t["name"].as_str().or(t["title"].as_str()).unwrap_or("").into(),
        poster: t["poster"].as_str().map(String::from),
        background: t["background"].as_str().map(String::from),
        logo: t["logo"].as_str().map(String::from),
        ..Default::default()
    }
}

/// faces side by side, a little overlapped
fn faces(people: &[Value], size: f32) -> gpui::Div {
    let mut row = div().flex().items_center();
    for (i, p) in people.iter().take(6).enumerate() {
        row = row.child(div().when(i > 0, |d| d.ml(px(-size * 0.3))).rounded_full().border_2().border_color(gpui::rgb(0x0d0b0c)).child(avatar(p["avatar"].as_str(), p["name"].as_str().unwrap_or("?"), size)));
    }
    if people.len() > 6 {
        row = row.child(div().ml(px(-size * 0.3)).size(px(size + 4.)).rounded_full().bg(theme::surface2()).border_2().border_color(gpui::rgb(0x0d0b0c)).flex().items_center().justify_center().text_size(px(11.)).font_weight(FontWeight::BLACK).child(format!("+{}", people.len() - 6)));
    }
    row
}

impl Render for Couch {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // everyone's name in their Discord style
        let looks: std::collections::HashMap<String, _> = self.members.iter().chain(self.people.iter()).filter_map(|m| m["id"].as_str().map(String::from)).map(|id| { let st = crate::ui::names::of(&id, cx); (id, st) }).collect();
        let g = theme::GUTTER;
        let vw = f32::from(window.viewport_size().width);
        let mut page = div()
            .id("couch")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(crate::ui::smooth::wheel(&self.scroll, "couch"))
            .pt(px(96.))
            .px(px(g))
            .flex()
            .flex_col()
            .gap(px(34.));

        // ------------------------------------------------- the friends page
        if self.friends_open {
            page = page.child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(btn("fr-back".into(), "‹ my couch", false).on_click(cx.listener(|c, _, _, cx| {
                        c.friends_open = false;
                        cx.notify();
                    })))
                    .child(div().text_size(px(40.)).font_weight(FontWeight::BLACK).child("friends")),
            );
            if !self.friends.is_null() {
                page = page.child(self.friends_section(cx));
            }
            return page.child(div().h(px(80.)));
        }

        page = page.child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_size(px(40.)).font_weight(FontWeight::BLACK).child("my couch"))
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(btn("month-open".into(), "your month", false).on_click(|_, _, cx| Nav::month(cx)))
                        .children(crate::views::wrapped::season_year().map(|y| btn("wrapped-open".into(), &format!("your {y} wrapped ✨"), true).on_click(|_, _, cx| Nav::wrapped(cx)))),
                ),
        );
        match self.setup {
            None => return page.child(div().text_color(theme::label2()).child("finding the remote…")),
            Some(false) => return page.child(div().text_color(theme::label2()).child("sign in with Discord first, then the couch shows up here.")),
            _ => {}
        }

        // ------------------------------------------------- watching now
        // the crew's, then friends' who aren't in the crew
        let friends: Vec<Value> = self.friends["friends"].as_array().cloned().unwrap_or_default();
        let crew_live: Vec<&Value> = self.members.iter().filter(|m| m["watching"]["title"].is_string()).collect();
        let friend_live: Vec<&Value> = friends.iter().filter(|f| f["watching"]["title"].is_string() && !crew_live.iter().any(|m| m["id"] == f["id"])).collect();
        let watching_ids: std::collections::HashSet<String> = crew_live.iter().chain(friend_live.iter()).filter_map(|m| m["id"].as_str().map(String::from)).collect();
        let w = ((vw - g * 2. - 28.) / 3.).clamp(260., 380.);
        for (title, live) in [("friends watching now", friend_live), ("watching now", crew_live)] {
            if live.is_empty() {
                continue;
            }
            page = page.child(div().flex_none().flex().flex_col().gap(px(12.)).child(heading(title)).child(div().flex().flex_wrap().gap(px(14.)).children(live.into_iter().map(|m| {

                let wt = &m["watching"];
                let art = wt["background"].as_str().or(wt["poster"].as_str()).map(|u| sized(u, "w780"));
                let id = m["id"].as_str().unwrap_or("").to_string();
                let name = m["name"].as_str().unwrap_or("").to_string();
                let frac = match (m["pos"].as_f64(), m["duration"].as_f64()) {
                    (Some(p), Some(d)) if d > 0. => (p / d).clamp(0., 1.) as f32,
                    _ => 0.,
                };
                // under the picture: the episode's name only (its S:E is on the picture)
                let (se, ep_title) = crate::ui::split_episode(wt["episode"].as_str().unwrap_or(""));
                let line = ep_title.unwrap_or_default();
                let meta_id = wt["metaId"].as_str().unwrap_or("").to_string();
                let logo = wt["logo"]
                    .as_str()
                    .map(String::from)
                    .or_else(|| meta_id.starts_with("tt").then(|| format!("https://images.metahub.space/logo/medium/{}/img", meta_id.split(':').next().unwrap_or(&meta_id))))
                    .map(|u| crate::net::logo(&sized(&u, "w500"), 220.));
                let tname = wt["title"].as_str().unwrap_or("").to_string();
                let paused = m["paused"].as_bool() == Some(true);
                let to = id.clone();
                let nm = name.clone();
                let title = crate::api::Meta { id: wt["metaId"].as_str().unwrap_or("").into(), kind: wt["type"].as_str().unwrap_or("").into(), name: wt["title"].as_str().unwrap_or("").into(), poster: wt["poster"].as_str().map(String::from), background: wt["background"].as_str().map(String::from), logo: wt["logo"].as_str().map(String::from), ..Default::default() };
                let (pre, open) = (title.clone(), title);
                let bw = w * 0.6;
                div()
                    .w(px(w))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        // the picture opens the title's page; "ask to join" asks to join
                        div()
                            .id(SharedString::from(format!("live-{id}")))
                            .cursor_pointer()
                            .on_hover(move |on, _, cx| {
                                if *on {
                                    crate::views::detail::prefetch(&pre, cx);
                                }
                            })
                            .on_click(move |_, _, cx| Nav::detail(&open, cx))
                            .relative()
                            .w_full()
                            .h(px(w * 9. / 16.))
                            .rounded(px(16.))
                            .overflow_hidden()
                            .bg(theme::surface2())
                            .children(art.map(|u| img(u).absolute().top_0().left_0().size_full().object_fit(ObjectFit::Cover)))
                            .child(div().absolute().top_0().left_0().size_full().bg(linear_gradient(180., linear_color_stop(theme::black(0.0), 0.4), linear_color_stop(theme::black(0.8), 1.))))
                            // who: face and name, lifted off the picture
                            .child(
                                div()
                                    .absolute()
                                    .left(px(10.))
                                    .top(px(10.))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .pl(px(3.))
                                    .pr(px(12.))
                                    .py(px(3.))
                                    .rounded_full()
                                    .bg(theme::black(0.45))
                                    .shadow(crate::ui::lift())
                                    .child(div().rounded_full().shadow(crate::ui::lift()).child(avatar(m["avatar"].as_str(), &name, 28.)))
                                    .child(crate::ui::names::apply(div().font_weight(FontWeight::SEMIBOLD).text_size(px(14.)), looks.get(&id).copied().flatten()).child(name.clone()))
                                    .when(paused, |d| d.child(div().text_size(px(12.)).text_color(theme::label2()).child("· paused"))),
                            )
                            // S3:E2
                            .children(se.map(|t| div().absolute().right(px(12.)).top(px(12.)).child(crate::ui::ep_badge(t))))
                            // the title's logo
                            .child(
                                div().absolute().left(px(16.)).bottom(px(16.)).h(px(60.)).max_w(px(w * 0.55)).flex().items_end().child(match logo {
                                    Some(u) => {
                                        let n = tname.clone();
                                        img(u).max_h(px(60.)).max_w(px(w * 0.55)).object_fit(ObjectFit::Contain).with_fallback(move || div().text_size(px(20.)).font_weight(FontWeight::BLACK).line_clamp(2).child(n.clone()).into_any_element()).into_any_element()
                                    }
                                    None => div().text_size(px(20.)).font_weight(FontWeight::BLACK).line_clamp(2).child(tname.clone()).into_any_element(),
                                }),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .right(px(12.))
                                    .bottom(px(18.))
                                    .child(btn(SharedString::from(format!("join-{id}")), "ask to join", true).on_click(move |_, _, cx| {
                                        cx.stop_propagation();
                                        let (to, nm) = (to.clone(), nm.clone());
                                        crate::together::get(cx).update(cx, |t, cx| t.ask_to_join(to, nm, cx));
                                    })),
                            )
                    )
                    // under the picture, like continue watching: square, white, 60% wide
                    .child(div().w(px(w)).flex().justify_center().child(div().w(px(bw)).h(px(4.)).bg(theme::white(0.18)).child(div().h_full().w(px(bw * frac)).bg(gpui::white()))))
                    .when(!line.is_empty(), |d| d.child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(theme::label2()).truncate().child(line)))

            }))));
        }
        if watching_ids.is_empty() {
            page = page.child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .px(px(20.))
                    .py(px(18.))
                    .rounded(px(18.))
                    .bg(theme::white(0.05))
                    .child(crate::ui::icon("couch", 28.).text_color(theme::label2()))
                    .child(div().flex().flex_col().gap(px(2.)).child(div().text_size(px(16.)).font_weight(FontWeight::BOLD).child("nobody's watching right now")).child(div().text_size(px(13.)).text_color(theme::label2()).child("put something on: friends see it here and can ask to join you."))),
            );
        }

        // ------------------------------------------------- watch parties
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as f64;
        let parties: Vec<&Value> = self.parties.iter().filter(|p| p["at"].as_f64().unwrap_or(0.) > now - 3. * 3600_000.).collect();
        if !parties.is_empty() {
            page = page.child(div().flex_none().mt(px(10.)).text_size(px(24.)).font_weight(FontWeight::BLACK).child("watch parties")).child(div().flex_none().flex().flex_wrap().gap(px(14.)).children(
                parties.into_iter().map(|p| {
                    let pid = p["id"].as_str().unwrap_or("").to_string();
                    let at = p["at"].as_f64().unwrap_or(0.);
                    let mins = ((at - now) / 60_000.).round() as i64;
                    let when = if mins <= 0 { "on now".to_string() } else if mins < 60 { format!("in {mins} min") } else if mins < 24 * 60 { format!("in {} h", (mins as f64 / 60.).round()) } else { format!("in {} days", (mins as f64 / 1440.).round()) };
                    let mine = p["host"].as_str() == Some(self.me.as_str());
                    let answered = p["rsvp"][self.me.as_str()].clone();
                    let going = p["rsvp"].as_object().map_or(0, |o| o.values().filter(|r| r["yes"].as_bool() == Some(true)).count());
                    let t = &p["title"];
                    let art = t["background"].as_str().or(t["poster"].as_str()).map(|u| sized(u, "w780"));
                    let rsvp = |yes: bool, pid: String| {
                        move |_: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut gpui::App| {
                            let pid = pid.clone();
                            cx.spawn(async move |cx| {
                                let r = api::call::<Value>("crew_social", json!({ "method": "POST", "path": format!("/v1/party/{pid}/rsvp"), "body": { "yes": yes } })).await;
                                let _ = cx.update(|cx| Nav::toast(if r.is_ok() { if yes { "you're going".into() } else { "maybe next time".into() } } else { r.err().unwrap_or_default() }, cx));
                            })
                            .detach();
                        }
                    };
                    div()
                        .w(px(300.))
                        .rounded(px(16.))
                        .overflow_hidden()
                        .bg(theme::white(0.05))
                        .child(
                            div()
                                .relative()
                                .w_full()
                                .h(px(130.))
                                .bg(theme::surface2())
                                .children(art.map(|u| img(u).size_full().object_fit(ObjectFit::Cover)))
                                .child(div().absolute().left(px(10.)).top(px(10.)).px(px(10.)).py(px(3.)).rounded_full().bg(if mins <= 0 { theme::neon().into() } else { theme::black(0.6) }).text_size(px(12.)).font_weight(FontWeight::BLACK).child(when)),
                        )
                        .child(
                            div()
                                .p(px(14.))
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .child(div().text_size(px(16.)).font_weight(FontWeight::BLACK).truncate().child(t["name"].as_str().unwrap_or("").to_string()))
                                .child(div().text_size(px(12.)).text_color(theme::label2()).child(format!("{} · {going} going", if mine { "your party".to_string() } else { format!("{}'s", p["hostName"].as_str().unwrap_or("")) })))
                                .child(div().flex().gap(px(8.)).mt(px(4.)).map(|d| {
                                    if mine {
                                        d.child(div().text_size(px(13.)).text_color(theme::label2()).child("you're hosting"))
                                    } else if answered.is_null() {
                                        d.child(btn(SharedString::from(format!("pin-{pid}")), "I'm in", true).on_click(rsvp(true, pid.clone())))
                                            .child(btn(SharedString::from(format!("pout-{pid}")), "can't", false).on_click(rsvp(false, pid.clone())))
                                    } else {
                                        d.child(div().text_size(px(13.)).text_color(theme::label2()).child(if answered["yes"].as_bool() == Some(true) { "you're going" } else { "you passed" }))
                                    }
                                })),
                        )
                }),
            ));
        }


        // ------------------------------------------------- everyone: the crew and friends, one row
        let mut everyone: Vec<Value> = self.people.iter().filter(|p| p["id"].as_str() != Some(self.me.as_str())).cloned().collect();
        for f in &friends {
            if !everyone.iter().any(|p| p["id"] == f["id"]) {
                everyone.push(f.clone());
            }
        }
        if !everyone.is_empty() {
            page = page.child(div().flex_none().flex().flex_wrap().gap(px(18.)).children(everyone.iter().map(|p| {
                let name = p["name"].as_str().unwrap_or("").to_string();
                let pid = p["id"].as_str().unwrap_or("").to_string();
                let on = watching_ids.contains(&pid);
                let pid2 = pid.clone();
                // nights in a row the two of you watched together (yours only, nobody else sees it)
                let streak = crate::views::crewx::together_streak(&pid);
                let group = SharedString::from(format!("crew-g-{pid}"));
                div()
                    .id(SharedString::from(format!("crew-{pid}")))
                    .group(group.clone())
                    .cursor_pointer()
                    .on_click(move |_, _, cx| Nav::go(crate::Route::Member(pid.clone()), cx))
                    .w(px(88.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .relative()
                            // watching right now: a green ring
                            .child(div().p(px(3.)).rounded_full().border_2().border_color(if on { gpui::rgb(0x3ddc84).into() } else { theme::black(0.0) }).child(avatar(p["avatar"].as_str(), &name, 64.)))
                            .when(streak >= 2, |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .right(px(-6.))
                                        .bottom(px(-4.))
                                        .h(px(24.))
                                        .px(px(7.))
                                        .rounded_full()
                                        .bg(theme::black(0.85))
                                        .flex()
                                        .items_center()
                                        .gap(px(2.))
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::BLACK)
                                        .child(crate::ui::emoji::text("🔥", 12.))
                                        .child(div().text_color(theme::lamp()).child(streak.to_string())),
                                )
                            }),
                    )
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .flex()
                            .justify_center()
                            .child(crate::ui::names::apply(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD), looks.get(&pid2).copied().flatten()).truncate().when(streak >= 2, |d| d.group_hover(group.clone(), |s| s.opacity(0.))).child(name))
                            .when(streak >= 2, |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .top(px(-2.))
                                        .w(px(150.))
                                        .flex()
                                        .justify_center()
                                        .opacity(0.)
                                        .group_hover(group, |s| s.opacity(1.))
                                        .child(div().px(px(8.)).py(px(3.)).rounded(px(8.)).bg(theme::black(0.85)).text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(theme::lamp()).child(format!("{streak}-night streak together"))),
                                )
                            }),
                    )
            })));
        }

        // ------------------------------------------------- watched together
        if !self.past.is_empty() {
            let cw = 260.;
            page = page.child(div().flex_none().flex().flex_col().gap(px(12.)).child(heading("watched together")).child(div().flex().flex_wrap().gap(px(16.)).children(self.past.iter().take(8).enumerate().map(|(i, pp)| {
                let t = meta_of(&pp["title"]);
                let art = t.background.clone().or(t.poster.clone()).map(|u| sized(&u, "w780"));
                let people: Vec<Value> = pp["people"].as_array().cloned().unwrap_or_default();
                let open = t.clone();
                let name = t.name.clone();
                div()
                    .id(SharedString::from(format!("past-{i}")))
                    .w(px(cw))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .cursor_pointer()
                    .on_click(move |_, _, cx| Nav::detail(&open, cx))
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .h(px(cw * 9. / 16.))
                            .rounded(px(12.))
                            .overflow_hidden()
                            .bg(theme::surface2())
                            .children(art.map(|u| img(u).absolute().top_0().left_0().size_full().object_fit(ObjectFit::Cover)))
                            .child(div().absolute().top_0().left_0().size_full().bg(linear_gradient(180., linear_color_stop(theme::black(0.0), 0.45), linear_color_stop(theme::black(0.75), 1.))))
                            .child(div().absolute().left(px(12.)).bottom(px(10.)).right(px(12.)).text_size(px(16.)).font_weight(FontWeight::BLACK).truncate().child(name)),
                    )
                    .child(div().flex().items_center().gap(px(8.)).child(faces(&people, 24.)).child(div().text_size(px(12.)).text_color(theme::label2()).truncate().child(ago(pp["at"].as_f64().unwrap_or(0.)))))
            }))));
        }

        // ------------------------------------------------- what they said
        if !self.said.is_empty() {
            page = page.child(div().flex_none().flex().flex_col().gap(px(12.)).child(heading("activities")).child(div().flex().flex_wrap().gap(px(12.)).children(self.said.iter().take(12).enumerate().map(|(i, a)| {
                let who = a["name"].as_str().unwrap_or("someone").to_string();
                let game = a["kind"] == "game";
                let t = meta_of(&a["title"]);
                let poster = t.poster.clone().map(|u| sized(&u, "w185"));
                let line = if game {
                    format!("scored {} in {}", a["score"].as_i64().unwrap_or(0), if a["mode"] == "endless" { "Endless" } else { "Today's five" })
                } else {
                    t.name.clone()
                };
                let rating = a["rating"].as_i64().filter(|r| *r > 0);
                let text = a["text"].as_str().filter(|x| !x.is_empty()).map(|x| format!("“{x}”"));
                let open = t.clone();
                div()
                    .id(SharedString::from(format!("said-{i}")))
                    .w(px(330.))
                    .p(px(12.))
                    .rounded(px(14.))
                    .bg(theme::white(0.05))
                    .hover(|s| s.bg(theme::white(0.08)))
                    .cursor_pointer()
                    .flex()
                    .gap(px(12.))
                    .on_click(move |_, _, cx| {
                        if game {
                            Nav::go(crate::Route::Scenes, cx)
                        } else {
                            Nav::detail(&open, cx)
                        }
                    })
                    .child(match poster {
                        Some(u) if !game => img(u).w(px(48.)).h(px(72.)).flex_none().rounded(px(6.)).object_fit(ObjectFit::Cover).into_any_element(),
                        _ => div().w(px(48.)).h(px(72.)).flex_none().rounded(px(6.)).bg(theme::surface2()).flex().items_center().justify_center().child(crate::ui::emoji::text(if game { "🎬" } else { "🍿" }, 22.)).into_any_element(),
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(div().flex().items_center().gap(px(6.)).child(avatar(a["avatar"].as_str(), &who, 20.)).child(div().text_size(px(13.)).font_weight(FontWeight::BOLD).truncate().child(who)).child(div().text_size(px(12.)).text_color(theme::label3()).child(ago(a["at"].as_f64().unwrap_or(0.)))))
                            .child(div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).truncate().child(line))
                            .children(rating.map(|r| div().text_size(px(13.)).font_weight(FontWeight::BOLD).text_color(theme::lamp()).child(format!("★ {r}/10"))))
                            .children(text.map(|x| div().text_size(px(13.)).text_color(theme::label2()).line_clamp(2).child(x))),
                    )
            }))));
        }

        // ------------------------------------------------- lists to explore
        if !self.lists.is_empty() {
            page = page.child(div().flex_none().flex().flex_col().gap(px(12.)).child(heading("lists to explore")).child(div().flex().flex_wrap().gap(px(12.)).children(self.lists.iter().take(12).map(|l| {
                let id = l["id"].as_str().unwrap_or("").to_string();
                let items: Vec<Value> = l["items"].as_array().cloned().unwrap_or_default();
                let owner = l["ownerName"].as_str().unwrap_or("someone").to_string();
                let posters: Vec<String> = items.iter().filter_map(|x| x["poster"].as_str().filter(|u| u.starts_with("http")).map(|u| sized(u, "w185"))).take(3).collect();
                let mut fan = div().relative().w(px(96.)).h(px(80.)).flex_none();
                for (k, u) in posters.into_iter().enumerate() {
                    fan = fan.child(img(u).absolute().left(px(k as f32 * 22.)).top(px(k as f32 * 2.)).w(px(52.)).h(px(78.)).rounded(px(6.)).object_fit(ObjectFit::Cover).shadow(crate::ui::lift()));
                }
                div()
                    .id(SharedString::from(format!("list-{id}")))
                    .w(px(330.))
                    .p(px(12.))
                    .rounded(px(14.))
                    .bg(theme::white(0.05))
                    .hover(|s| s.bg(theme::white(0.08)))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .on_click(move |_, _, cx| cx.open_url(&format!("https://midnite.club/list/{id}")))
                    .child(fan)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(div().text_size(px(15.)).font_weight(FontWeight::BOLD).truncate().child(l["name"].as_str().unwrap_or("a list").to_string()))
                            .child(div().text_size(px(12.)).text_color(theme::label2()).child(format!("by {owner} · {} title{}", items.len(), if items.len() == 1 { "" } else { "s" }))),
                    )
            }))));
        }

        // ------------------------------------------------- friends: who you have, adding more
        if !self.friends.is_null() {
            let n = friends.len();
            let new = self.friends["incoming"].as_array().map_or(0, |a| a.len());
            let sub = if n == 0 { "add friends by their couch name".to_string() } else { format!("{n} friend{}{}", if n == 1 { "" } else { "s" }, if new > 0 { format!(" · {new} new") } else { String::new() }) };
            page = page.child(
                div()
                    .id("friends-card")
                    .flex_none()
                    .max_w(px(520.))
                    .px(px(18.))
                    .py(px(16.))
                    .rounded(px(16.))
                    .bg(theme::white(0.05))
                    .hover(|s| s.bg(theme::white(0.08)))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .on_click(cx.listener(|c, _, _, cx| {
                        c.friends_open = true;
                        c.scroll.set_offset(gpui::point(px(0.), px(0.)));
                        cx.notify();
                    }))
                    .child(crate::ui::icon("person", 24.))
                    .child(div().flex_1().flex().flex_col().gap(px(2.)).child(div().text_size(px(16.)).font_weight(FontWeight::BOLD).child("friends")).child(div().text_size(px(13.)).text_color(if new > 0 { theme::lamp().into() } else { theme::label2() }).child(sub)))
                    .child(div().text_size(px(20.)).text_color(theme::label3()).child("›")),
            );
        }
        page.child(div().h(px(80.)))
    }
}
