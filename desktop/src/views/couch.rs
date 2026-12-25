//! My couch: who's watching right now (and a way to join them), tonight's game, watch parties, your
//! friends, what they said and what you watched together. And the friends page: add, answer, manage.
use crate::api::{self, sized, Meta};
use crate::theme;
use crate::ui::input::TextInput;
use crate::ui::{bits, icon, poster, spring, zoom};
use crate::{Nav, Route};
use gpui::{div, linear_color_stop, linear_gradient, prelude::*, px, AnyElement, Context, Entity, FontWeight, ObjectFit, ScrollHandle, SharedString, Window};
use crate::ui::img;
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
    /// this is the friends page (Route::Friends), not the couch
    pub friends_open: bool,
    fscroll: ScrollHandle,
    /// whose "…" is open on the friends page, and what's been clicked once in it ("sure?")
    more: Option<String>,
    sure: Option<&'static str>,
    /// the party of yours you're about to call off
    ending: Option<String>,
    add: Entity<TextInput>,
    handle: Entity<TextInput>,
}

async fn me_call(method: &str, path: &str, body: Value) -> Result<Value, String> {
    api::call::<Value>("crew_social", json!({ "method": method, "path": path, "body": body })).await
}

impl Couch {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let add = cx.new(|cx| TextInput::new("A friend's couch name", cx));
        let handle = cx.new(|cx| TextInput::new("Pick your couch name", cx));
        cx.subscribe(&add, |c: &mut Self, _, _: &crate::ui::input::Submitted, cx| c.add_friend(cx)).detach();
        cx.subscribe(&handle, |c: &mut Self, _, _: &crate::ui::input::Submitted, cx| c.save_handle(cx)).detach();
        let me = Self { members: vec![], people: vec![], parties: vec![], me: String::new(), setup: None, scroll: ScrollHandle::new(), friends: Value::Null, reports: vec![], past: vec![], said: vec![], lists: vec![], friends_open: false, fscroll: ScrollHandle::new(), more: None, sure: None, ending: None, add, handle };
        // refresh every 20 s while it's around (the slower rows every 2 minutes)
        let mut round = 0u32;
        cx.spawn(async move |this, cx| loop {
            round += 1;
            let crew = api::call::<Value>("crew_list", json!({})).await.unwrap_or(json!({ "setup": false }));
            let people = api::call::<Value>("crew_social", json!({ "method": "GET", "path": "/v1/people", "body": Value::Null })).await.unwrap_or_default();
            crate::ui::rank::learn(&people);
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
                        let mut said = poster::news(said);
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
            let _ = cx.update(|cx| Nav::toast(match r { Ok(_) => "Review removed".to_string(), Err(e) => e }, cx));
        })
        .detach();
    }

    fn add_friend(&mut self, cx: &mut Context<Self>) {
        let h = self.add.read(cx).content.trim().trim_start_matches('@').to_lowercase();
        if h.len() < 3 {
            return;
        }
        self.add.update(cx, |i, cx| i.set_text("", cx));
        self.friend_act("/v1/me/friends/add", json!({ "handle": h }), "Asked them", cx);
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
                Nav::toast(match r { Ok(_) => "That's your couch name".to_string(), Err(e) => e }, cx);
                cx.notify();
            });
        })
        .detach();
    }
}

/// "Friday, 25 Dec at 9:00 PM"
fn when(ms: f64) -> String {
    use chrono::TimeZone;
    let Some(t) = chrono::Local.timestamp_millis_opt(ms as i64).single() else { return String::new() };
    let days = (t.date_naive() - chrono::Local::now().date_naive()).num_days();
    let clock = t.format("%-I:%M %p");
    match days {
        0 if (17..24).contains(&chrono::Timelike::hour(&t)) => format!("Tonight at {clock}"),
        0 => format!("Today at {clock}"),
        1 => format!("Tomorrow at {clock}"),
        _ => format!("{} at {clock}", t.format("%A, %-d %b")),
    }
}

/// "2 h ago", "yesterday", "3 days ago" (from a time in ms)
fn ago(ms: f64) -> String {
    let m = ((now_ms() - ms) / 60_000.).max(0.) as i64;
    match m {
        0..=1 => "Just now".into(),
        2..=59 => format!("{m} min ago"),
        60..=1439 => format!("{} h ago", m / 60),
        1440..=2879 => "Yesterday".into(),
        2880..=43199 => format!("{} days ago", m / 1440),
        _ => {
            use chrono::TimeZone;
            chrono::Local.timestamp_millis_opt(ms as i64).single().map(|t| t.format("%-d %B").to_string()).unwrap_or_default()
        }
    }
}

fn now_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as f64
}

/// a title from a feed row ({ id, type, name, poster, background, logo })
pub(super) fn meta_of(t: &Value) -> Meta {
    let id = t["id"].as_str().or(t["metaId"].as_str()).unwrap_or("").split(':').next().unwrap_or("").to_string();
    let hub = |k: &str| id.starts_with("tt").then(|| format!("https://images.metahub.space/{k}/medium/{id}/img"));
    let s = |k: &str| t[k].as_str().filter(|x| !x.is_empty()).map(String::from);
    Meta {
        kind: t["type"].as_str().unwrap_or("movie").into(),
        name: t["name"].as_str().or(t["title"].as_str()).unwrap_or("").into(),
        poster: s("poster").or_else(|| hub("poster")),
        background: s("background").or_else(|| hub("background")),
        logo: s("logo").or_else(|| hub("logo")),
        id,
        ..Default::default()
    }
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// Someone watching something: its picture, them at its foot, and Join.
pub(super) fn live(p: &Value, w: f32, h: f32, asked: bool) -> AnyElement {
    let (id, name) = (text(p, "id").to_string(), text(p, "name").to_string());
    let wt = &p["watching"];
    let m = meta_of(wt);
    let key = format!("live-{id}");
    let (up, down) = spring::feel(&key);
    let y = spring::rise(up, down, 5.);
    let l = spring::cl(up - down);
    let pic = poster::art_url(&m).or_else(|| poster::poster_url(&m)).map(|u| crate::net::fit(&sized(&u, "w1280"), w));
    // Stranger Things · S2:E3 · 25m in
    let (se, _) = crate::ui::split_episode(text(wt, "episode"));
    let pos = p["pos"].as_f64().or(wt["pos"].as_f64()).unwrap_or(0.);
    let paused = p["paused"].as_bool() == Some(true) || wt["paused"].as_bool() == Some(true);
    let at = if paused {
        Some("paused".to_string())
    } else if pos >= 3600. {
        Some(format!("{}h {}m in", (pos / 3600.) as i64, (pos % 3600. / 60.) as i64))
    } else {
        (pos >= 60.).then(|| format!("{}m in", (pos / 60.) as i64))
    };
    let line = [Some(m.name.clone()).filter(|n| !n.is_empty()), se.map(|s| s.replace(':', " ")), at].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    // (its page opens out of this picture and goes back into it, like a poster's)
    let away = zoom::hidden(&key);
    let (zid, zkey, zpic) = (m.id.clone(), key.clone(), pic.clone());
    let (k2, k3) = (key.clone(), key.clone());
    let (pre, open, menu, them, to, nm) = (m.clone(), m.clone(), m.clone(), id.clone(), id.clone(), name.clone());
    div()
        .id(SharedString::from(key.clone()))
        .relative()
        .flex_none()
        .w(px(w))
        .h(px(h))
        .cursor_pointer()
        .child(zoom::track(key.clone()))
        .when(spring::stayed(&key), |d| d.children(zoom::big(&m).map(|u| img(u).absolute().size(px(1.)).opacity(0.))))
        .on_mouse_down(gpui::MouseButton::Left, move |_, window, _| {
            zoom::pressed(&zid, &zkey, zpic.clone(), 18.);
            spring::press(&k3);
            window.refresh();
        })
        .on_mouse_down(gpui::MouseButton::Right, move |e, _, cx| {
            cx.stop_propagation();
            Nav::menu(&menu, e.position, cx)
        })
        .on_hover(move |on, window, cx| {
            spring::over(&k2, *on);
            window.refresh();
            if *on {
                crate::views::detail::prefetch(&pre, cx);
            }
        })
        .on_click(move |_, _, cx| Nav::detail(&open, cx))
        .when(!away, |d| d.child(
            div()
                .absolute()
                .top(px(y))
                .left_0()
                .w_full()
                .h_full()
                .rounded(px(18.))
                .bg(bits::edge(l))
                .shadow(vec![bits::drop(16. * l, 40. * l, 0.6 * l)])
                .child(
                    bits::rimmed(18.)
                        .bg(gpui::rgb(0x1c1c1c))
                        .children(pic.map(|u| img(u).absolute().size_full().rounded(px(17.)).object_fit(ObjectFit::Cover)))
                        .child(div().absolute().size_full().rounded(px(17.)).bg(linear_gradient(180., linear_color_stop(theme::black(0.), 0.3), linear_color_stop(theme::black(0.86), 1.))))
                        .children(bits::shine(l, 18.)),
                ),
        ))
        .child(
            div()
                .absolute()
                .left(px(18.))
                .right(px(18.))
                .bottom(px(16. - y))
                .flex()
                .items_center()
                .gap(px(12.))
                .child(
                    div()
                        .id(SharedString::from(format!("{key}-who")))
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            Nav::go(Route::Member(them.clone()), cx)
                        })
                        .child(bits::avatar(p["avatar"].as_str(), &name, 44.)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().text_size(px(16.)).line_height(px(21.)).font_weight(FontWeight::SEMIBOLD).child(name))
                        .child(div().truncate().text_size(px(13.5)).line_height(px(18.)).text_color(theme::white(0.72)).child(line)),
                )
                .child(bits::pill(format!("{key}-join"), None, if asked { "Asked" } else { "Join" }, if asked { bits::Look::Glass } else { bits::Look::White }, 38.).on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    let (to, nm) = (to.clone(), nm.clone());
                    crate::together::get(cx).update(cx, |t, cx| if asked { t.cancel_ask(cx) } else { t.ask_to_join(to, nm, cx) });
                })),
        )
        .into_any_element()
}

impl Couch {
    /// say yes or no to a party (it shows at once), then read them again
    fn answer(&mut self, id: String, yes: bool, cx: &mut Context<Self>) {
        let me = self.me.clone();
        for p in self.parties.iter_mut().filter(|p| p["id"].as_str() == Some(id.as_str())) {
            p["rsvp"][me.as_str()] = json!({ "yes": yes });
        }
        if yes {
            bits::popped(&format!("pin-{id}"));
        }
        cx.notify();
        self.party_call("POST", format!("/v1/party/{id}/rsvp"), json!({ "yes": yes }), None, cx);
    }

    fn party_call(&mut self, method: &'static str, path: String, body: Value, done: Option<String>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let r = me_call(method, &path, body).await;
            let all = me_call("GET", "/v1/parties", Value::Null).await.ok();
            let _ = this.update(cx, |c, cx| {
                if let Some(p) = all.and_then(|v| v["parties"].as_array().cloned()) {
                    c.parties = p;
                }
                match (r, done) {
                    (Err(e), _) => Nav::toast(e, cx),
                    (_, Some(d)) => Nav::toast(d, cx),
                    _ => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn party(&self, p: &Value, cx: &mut Context<Self>) -> AnyElement {
        let id = text(p, "id").to_string();
        let m = meta_of(&p["title"]);
        let at = p["at"].as_f64().unwrap_or(0.);
        let mine = p["host"].as_str() == Some(self.me.as_str());
        let going = p["rsvp"].as_object().map_or(0, |o| o.values().filter(|r| r["yes"].as_bool() == Some(true)).count());
        let said = p["rsvp"][self.me.as_str()]["yes"].as_bool();
        let on = at <= now_ms();
        let by = if mine { "Your party".to_string() } else { format!("Hosted by {}", p["hostName"].as_str().unwrap_or("someone")) };
        let note = p["note"].as_str().filter(|n| !n.is_empty()).map(|n| crate::playback::own_words(n, 44));
        let b = |id: String, ic: Option<&str>, t: &str, look| bits::pill(id, ic, t.to_string(), look, 34.);
        let mut acts = div().mt(px(11.)).flex().items_center().gap(px(8.));
        if mine {
            if self.ending.as_deref() == Some(id.as_str()) {
                let (a, name) = (id.clone(), m.name.clone());
                acts = acts
                    .child(b(format!("pend-{id}"), None, "Yes, Call It Off", bits::Look::White).on_click(cx.listener(move |c, _, _, cx| {
                        c.ending = None;
                        c.parties.retain(|p| p["id"].as_str() != Some(a.as_str()));
                        cx.notify();
                        c.party_call("DELETE", format!("/v1/party/{a}"), Value::Null, Some(format!("Called off {name}")), cx);
                    })))
                    .child(b(format!("pkeep-{id}"), None, "Keep It", bits::Look::Glass).on_click(cx.listener(|c, _, _, cx| {
                        c.ending = None;
                        cx.notify();
                    })));
            } else {
                let a = id.clone();
                acts = acts.child(b(format!("poff-{id}"), None, "Call It Off", bits::Look::Glass).on_click(cx.listener(move |c, _, _, cx| {
                    c.ending = Some(a.clone());
                    cx.notify();
                })));
            }
        } else {
            let (y, n) = (id.clone(), id.clone());
            acts = acts
                .child(
                    b(format!("pin-{id}"), (said == Some(true)).then_some("i-check"), if said == Some(true) { "You're In" } else { "I'm In" }, if said == Some(true) { bits::Look::Glass } else { bits::Look::White })
                        .on_click(cx.listener(move |c, _, _, cx| c.answer(y.clone(), true, cx))),
                )
                .child(match said {
                    Some(false) => div().text_size(px(13.)).text_color(theme::label3()).child("You said no").into_any_element(),
                    _ => b(format!("pout-{id}"), None, "Can't Make It", bits::Look::Glass).on_click(cx.listener(move |c, _, _, cx| c.answer(n.clone(), false, cx))).into_any_element(),
                });
        }
        div()
            .p(px(14.))
            .min_h(px(154.))
            .rounded(px(18.))
            .bg(gpui::rgb(0x1c1c1c))
            .flex()
            .items_center()
            .gap(px(16.))
            .child(poster::poster(format!("party-{id}"), &m, 78.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().text_size(px(17.)).line_height(px(22.)).font_weight(FontWeight::SEMIBOLD).child(m.name.clone()))
                    .child(div().mt(px(2.)).text_size(px(14.)).line_height(px(19.)).font_weight(FontWeight::SEMIBOLD).text_color(if on { theme::green() } else { theme::gold() }).child(if on { "On now".to_string() } else { when(at) }))
                    .child(div().truncate().text_size(px(13.)).line_height(px(18.)).text_color(theme::label2()).child(if going > 1 { format!("{by} · {going} going") } else { by }))
                    .children(note.map(|n| div().truncate().text_size(px(13.)).line_height(px(18.)).text_color(theme::label2()).child(crate::ui::emoji::text(&n, 13.))))
                    .child(acts),
            )
            .into_any_element()
    }

    /// a face with a name under it; a green ring while they're watching, and your nights in a row together
    fn face(&self, p: &Value, on: bool) -> AnyElement {
        const S: f32 = 72.;
        let (id, name) = (text(p, "id").to_string(), text(p, "name").to_string());
        let key = format!("pal-{id}");
        let (up, down) = spring::feel(&key);
        let (k, y) = (S, spring::rise(up, down, 5.));
        let streak = crate::views::crewx::together_streak(&id);
        let (pro, champ) = (crate::ui::rank::pro(&id), crate::ui::rank::champ(&id));
        let d = div()
            .id(SharedString::from(key.clone()))
            .flex_none()
            .w(px(92.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(9.))
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                if !crate::ui::rows::dragged() {
                    Nav::go(Route::Member(id.clone()), cx)
                }
            })
            .child(
                div()
                    .relative()
                    .top(px(y))
                    .size(px(S + 10.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(on, |d| d.child(div().absolute().size(px(k + 9.)).rounded_full().border_2().border_color(theme::green())))
                    .child(bits::avatar(p["avatar"].as_str(), &name, k))
                    // Pro, and the endless crown (the star moves over for a streak)
                    .when(pro, |d| d.child(div().absolute().bottom(px(2.)).map(|d| if streak >= 2 { d.left(px(2.)) } else { d.right(px(2.)) }).child(crate::ui::rank::star(20.))))
                    .when(champ, |d| d.child(div().absolute().top(px(1.)).right(px(1.)).child(crate::ui::rank::crown(21.))))
                    .when(streak >= 2, |d| {
                        d.child(
                            div()
                                .absolute()
                                .right(px(0.))
                                .bottom(px(-2.))
                                .h(px(24.))
                                .px(px(7.))
                                .rounded_full()
                                .bg(gpui::black())
                                .flex()
                                .items_center()
                                .gap(px(2.))
                                .text_size(px(12.))
                                .font_weight(FontWeight::BOLD)
                                .child(crate::ui::emoji::text("🔥", 12.))
                                .child(div().text_color(theme::gold()).child(streak.to_string())),
                        )
                    }),
            )
            .child(div().max_w_full().truncate().text_size(px(13.5)).line_height(px(18.)).font_weight(FontWeight::MEDIUM).text_color(theme::white(0.7 + 0.3 * spring::cl(up))).child(name));
        spring::hot(d, &key).into_any_element()
    }

    fn couch_page(&mut self, vw: f32, cx: &mut Context<Self>) -> AnyElement {
        let g = theme::GUTTER;
        let full = vw - g * 2.;
        let mut page = div()
            .id("couch")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(crate::ui::smooth::wheel(&self.scroll, "couch"))
            .pt(px(104.))
            .pb(px(90.))
            .flex()
            .flex_col()
            .gap(px(34.));
        let part = |t: &str, body: AnyElement| div().flex_none().px(px(g)).flex().flex_col().gap(px(13.)).child(bits::heading(t.to_string())).child(body);
        // (a row that runs off the side)
        let run = |t: &str, id: &'static str, gap: f32, cards: Vec<AnyElement>| {
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(11.))
                .child(div().px(px(g)).child(bits::heading(t.to_string())))
                .child(crate::ui::rows::scroller(id, div().id(id).overflow_x_scroll().flex().gap(px(gap)).px(px(g)).children(cards)))
        };
        let cols = if full > 1420. { 3. } else { 2. };
        let w = ((full - (cols - 1.) * 14.) / cols).floor();
        let grid = |cards: Vec<AnyElement>| div().flex().flex_wrap().gap(px(14.)).children(cards.into_iter().map(|c| div().flex_none().w(px(w)).child(c))).into_any_element();

        // ---- watching now
        let friends: Vec<Value> = self.friends["friends"].as_array().cloned().unwrap_or_default();
        let watching = |m: &&Value| m["watching"]["title"].is_string() && m["id"].as_str() != Some(self.me.as_str());
        let mut on: Vec<&Value> = self.members.iter().filter(watching).collect();
        for f in friends.iter().filter(watching) {
            if !on.iter().any(|m| m["id"] == f["id"]) {
                on.push(f);
            }
        }
        let ids: std::collections::HashSet<&str> = on.iter().filter_map(|m| m["id"].as_str()).collect();
        let h = (w * 0.4).clamp(210., 290.).round();
        // (you've asked one of them: the button says so until they answer)
        let asked = crate::together::get(cx).read(cx).asking.as_ref().map(|a| a.1.clone());
        page = page.child(match self.setup {
            None => part("Watching Now", grid((0..2).map(|_| div().h(px(h)).rounded(px(18.)).bg(gpui::rgb(0x141414)).into_any_element()).collect())),
            Some(false) => part("Watching Now", quiet("Sign in to see your couch", "It fills up once you're in.")),
            Some(true) if on.is_empty() => part("Watching Now", quiet("Nobody's watching right now", "When a friend puts something on, you can join them from here.")),
            Some(true) => part("Watching Now", grid(on.iter().map(|m| live(m, w, h, asked.as_deref() == m["id"].as_str())).collect())),
        });
        if self.setup != Some(true) {
            return page.into_any_element();
        }

        // ---- tonight
        let mut tonight: Vec<AnyElement> = vec![];
        if super::scenes::on() {
            tonight.push(bits::place("tn-game", "film-fill", Some((0xecc66f, 0xc9963a, 0x2a1c00)), "Guess the Scene", "Today's five scenes. Beat your friends", Box::new(|cx| Nav::go(Route::Scenes, cx))));
        }
        // (Up Next is on Me: this page is for things you do with people)
        tonight.push(bits::place("tn-pick", "i-heart-on", Some((0xff7a8a, 0xe0455c, 0xffffff)), "Pick Together", "You both swipe, couch says what you both want", Box::new(|cx| Nav::go(Route::Pick(None), cx))));
        tonight.push(match crate::views::wrapped::season_year() {
            Some(y) => bits::place("tn-wrap", "star-fill", Some((0x8a63f2, 0x5f3fd0, 0xffffff)), format!("Your {y} Wrapped"), "Out now", Box::new(|cx| Nav::wrapped(cx))),
            None => bits::place("tn-month", "star-fill", None, "Your Month", "What you watched, as a card", Box::new(|cx| Nav::month(cx))),
        });
        let tw = if full > 1000. { ((full - (tonight.len() as f32 - 1.) * 14.) / tonight.len() as f32).floor() } else { w };
        page = page.child(part("Tonight", div().flex().flex_wrap().gap(px(14.)).children(tonight.into_iter().map(|c| div().flex_none().w(px(tw)).child(c))).into_any_element()));

        // ---- watch parties
        let mut parties: Vec<&Value> = self.parties.iter().filter(|p| p["at"].as_f64().unwrap_or(0.) > now_ms() - 3. * 3600_000.).collect();
        parties.sort_by(|a, b| a["at"].as_f64().unwrap_or(0.).total_cmp(&b["at"].as_f64().unwrap_or(0.)));
        if !parties.is_empty() {
            let cards = parties.into_iter().map(|p| self.party(p, cx)).collect();
            page = page.child(part("Watch Parties", grid(cards)));
        }

        // ---- friends
        let mut everyone: Vec<Value> = self.people.iter().filter(|p| p["id"].as_str() != Some(self.me.as_str())).cloned().collect();
        for f in &friends {
            if !everyone.iter().any(|p| p["id"] == f["id"]) {
                everyone.push(f.clone());
            }
        }
        // (whoever's watching first)
        everyone.sort_by_key(|p| !ids.contains(p["id"].as_str().unwrap_or("")));
        let asks = self.friends["incoming"].as_array().map_or(0, |a| a.len());
        let mut faces: Vec<AnyElement> = everyone.iter().map(|p| self.face(p, ids.contains(p["id"].as_str().unwrap_or("")))).collect();
        faces.push({
            let (up, down) = spring::feel("pal-add");
            let y = spring::rise(up, down, 5.);
            let d = div()
                .id("pal-add")
                .flex_none()
                .w(px(92.))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(9.))
                .cursor_pointer()
                .on_click(|_, _, cx| Nav::go(Route::Friends, cx))
                .child(div().relative().top(px(y)).size(px(82.)).flex().items_center().justify_center().child(
                    div().relative().size(px(72.)).rounded_full().bg(gpui::rgb(0x1c1c1c)).flex().items_center().justify_center().child(icon("i-plus", 26.)).when(asks > 0, |d| {
                        d.child(div().absolute().right(px(0.)).top(px(0.)).min_w(px(20.)).h(px(20.)).px(px(5.)).rounded_full().bg(gpui::rgb(0xff453a)).flex().items_center().justify_center().text_size(px(12.)).font_weight(FontWeight::BOLD).child(asks.to_string()))
                    }),
                ))
                .child(div().text_size(px(13.5)).line_height(px(18.)).font_weight(FontWeight::MEDIUM).text_color(theme::white(0.7)).child("Add"));
            spring::hot(d, "pal-add").into_any_element()
        });
        page = page.child(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(11.))
                .child(
                    div()
                        .px(px(g))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(bits::heading("Friends"))
                        .child(bits::pill("fr-all", None, if asks > 0 { format!("{asks} waiting") } else { "Manage".to_string() }, bits::Look::Card, 32.).on_click(|_, _, cx| Nav::go(Route::Friends, cx))),
                )
                .child(crate::ui::rows::scroller("couch-pals", div().id("couch-pals").overflow_x_scroll().flex().gap(px(6.)).px(px(g - 10.)).children(faces))),
        );

        // ---- activities: what they said, scored and finished
        if !self.said.is_empty() {
            let cards = self
                .said
                .iter()
                .enumerate()
                .filter_map(|(i, a)| poster::told(format!("couch-said-{i}"), a, &meta_of(&a["title"]), ago(a["at"].as_f64().unwrap_or(0.))))
                .collect();
            page = page.child(run("Activities", "couch-said", 14., cards));
        }

        // ---- watched together
        if !self.past.is_empty() {
            let cards = self
                .past
                .iter()
                .take(16)
                .enumerate()
                .map(|(i, p)| {
                    let m = meta_of(&p["title"]);
                    let who: Vec<(Option<String>, String)> = p["people"].as_array().into_iter().flatten().filter(|x| x["id"].as_str() != Some(self.me.as_str())).map(|x| (x["avatar"].as_str().map(String::from), text(x, "name").to_string())).collect();
                    let names: Vec<&str> = who.iter().map(|w| w.1.as_str()).collect();
                    let with = match names.as_slice() {
                        [] => "You".to_string(),
                        [a] => format!("With {a}"),
                        [a, b] => format!("With {a} and {b}"),
                        [a, rest @ ..] => format!("With {a} and {} more", rest.len()),
                    };
                    poster::wide(format!("past-{i}"), &m, poster::Wide { top: Some(with), sub: Some(ago(p["at"].as_f64().unwrap_or(0.))), faces: (!who.is_empty()).then(|| bits::faces(&who, 30.).into_any_element()), ..Default::default() })
                })
                .collect();
            page = page.child(run("Watched Together", "couch-past", 9., cards));
        }

        // ---- lists to explore
        if !self.lists.is_empty() {
            let cards = self.lists.iter().take(12).map(list_card).collect();
            page = page.child(run("Lists to Explore", "couch-lists", 14., cards));
        }
        page.into_any_element()
    }

    // -------------------------------------------------------- the friends page

    /// one person on the friends page: who they are, what they're watching, and what you can do
    fn person(&self, p: &Value, acts: Vec<AnyElement>) -> AnyElement {
        let (id, name) = (text(p, "id").to_string(), p["name"].as_str().unwrap_or("Someone").to_string());
        let key = format!("fr-{id}");
        let watching = p["watching"]["title"].as_str().map(|t| match crate::ui::split_episode(text(&p["watching"], "episode")).0 {
            Some(e) => format!("Watching {t} · {e}"),
            None => format!("Watching {t}"),
        });
        let d = div()
            .id(SharedString::from(key.clone()))
            .relative()
            .h(px(78.))
            .cursor_pointer()
            .on_click(move |_, _, cx| Nav::go(Route::Member(id.clone()), cx))
            .child(bits::card(&key, 18.))
            .child(
                div()
                    .relative().top(px(bits::card_y(&key)))
                    .size_full()
                    .px(px(15.))
                    .flex()
                    .items_center()
                    .gap(px(13.))
                    .child(bits::avatar(p["avatar"].as_str(), &name, 48.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().text_size(px(16.)).line_height(px(21.)).font_weight(FontWeight::SEMIBOLD).child(name))
                            .child(match (watching, p["handle"].as_str()) {
                                (Some(w), _) => div().truncate().text_size(px(13.)).line_height(px(18.)).text_color(theme::green()).child(w),
                                (_, Some(h)) => div().truncate().text_size(px(13.)).line_height(px(18.)).text_color(theme::label2()).child(format!("@{h}")),
                                _ => div(),
                            }),
                    )
                    .children(acts),
            );
        spring::hot(d, &key).into_any_element()
    }

    /// the "…" of a friend: remove, block, report. Each asks once more before it does it.
    fn more_menu(&self, id: String, cx: &mut Context<Self>) -> AnyElement {
        let k = spring::to("fr-more", 1., 0.28, 0.78);
        let rows = [("rm", "Remove", "person"), ("bl", "Block", "hand"), ("rep", "Report and Block", "info")];
        let menu = bits::solid(div())
            .absolute()
            .right_0()
            .top(px(44. - (1. - k) * 10.))
            .w(px(216.))
            .p(px(6.))
            .rounded(px(16.))
            .opacity(spring::cl(k * 1.4))
            .occlude()
            .flex()
            .flex_col()
            .on_mouse_down_out(cx.listener(|c, _, _, cx| {
                c.more = None;
                c.sure = None;
                cx.notify();
            }))
            .children(rows.map(|(what, label, ic)| {
                let sure = self.sure == Some(what);
                let id = id.clone();
                div()
                    .id(what)
                    .h(px(40.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(11.))
                    .rounded(px(10.))
                    .cursor_pointer()
                    .text_size(px(14.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(gpui::rgb(0xff6961))
                    .hover(|s| s.bg(theme::white(0.09)))
                    .on_click(cx.listener(move |c, _, _, cx| {
                        cx.stop_propagation();
                        if c.sure != Some(what) {
                            c.sure = Some(what);
                            cx.notify();
                            return;
                        }
                        c.sure = None;
                        c.more = None;
                        let id = id.clone();
                        match what {
                            "rm" => c.friend_act("/v1/me/friends/remove", json!({ "id": id }), "Removed", cx),
                            "bl" => c.friend_act("/v1/me/friends/block", json!({ "id": id }), "Blocked", cx),
                            _ => {
                                let i = id.clone();
                                cx.spawn(async move |_, _| {
                                    let _ = me_call("POST", "/v1/me/report", json!({ "id": i, "what": "person", "why": "reported from the friends list" })).await;
                                })
                                .detach();
                                c.friend_act("/v1/me/friends/block", json!({ "id": id }), "Reported and blocked", cx)
                            }
                        }
                    }))
                    .child(icon(ic, 17.).text_color(gpui::rgb(0xff6961)))
                    .child(if sure { "Click again to be sure".to_string() } else { label.to_string() })
            }));
        gpui::deferred(menu).with_priority(3).into_any_element()
    }

    fn friends_page(&mut self, vw: f32, cx: &mut Context<Self>) -> AnyElement {
        let g = theme::GUTTER;
        let full = vw - g * 2.;
        let cols = if full > 1420. { 4. } else if full > 1000. { 3. } else { 2. };
        let w = ((full - (cols - 1.) * 14.) / cols).floor();
        let f = &self.friends;
        let grid = |cards: Vec<AnyElement>| div().flex().flex_wrap().gap(px(14.)).children(cards.into_iter().map(|c| div().flex_none().w(px(w)).child(c)));
        let part = |t: String, body: AnyElement| div().flex_none().px(px(g)).flex().flex_col().gap(px(13.)).child(bits::heading(t)).child(body);
        let list = |k: &str| -> Vec<Value> { f[k].as_array().cloned().unwrap_or_default() };
        let mut page = div()
            .id("friends")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.fscroll)
            .child(crate::ui::smooth::wheel(&self.fscroll, "friends"))
            .pt(px(112.))
            .pb(px(90.))
            .flex()
            .flex_col()
            .gap(px(34.));

        // ---- add someone, or pick your own name first
        if !f.is_null() {
            let handle = f["me"]["handle"].as_str().map(String::from);
            let (title, words, field, btn) = match &handle {
                Some(h) => ("Add a Friend", format!("Type their couch name. Yours is @{h}."), &self.add, "Add"),
                None => ("Pick Your couch Name", "Friends find you by it, on iPhone too. 3 to 20 letters, numbers, _ or .".to_string(), &self.handle, "Save"),
            };
            let has = handle.is_some();
            page = page.child(
                div().flex_none().px(px(g)).child(
                    div()
                        .px(px(22.))
                        .py(px(20.))
                        .rounded(px(18.))
                        .bg(gpui::rgb(0x1c1c1c))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(16.))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(260.))
                                .child(div().text_size(px(17.)).line_height(px(23.)).font_weight(FontWeight::SEMIBOLD).child(title))
                                .child(div().text_size(px(14.)).line_height(px(20.)).text_color(theme::label2()).child(words)),
                        )
                        .child(bits::field(field, None, 44.).w(px(300.)))
                        .child(bits::pill("fr-go", None, btn, bits::Look::White, 44.).on_click(cx.listener(move |c, _, _, cx| if has { c.add_friend(cx) } else { c.save_handle(cx) }))),
                ),
            );
        }

        let incoming = list("incoming");
        if !incoming.is_empty() {
            let cards = incoming
                .iter()
                .map(|p| {
                    let (a, b) = (text(p, "id").to_string(), text(p, "id").to_string());
                    self.person(
                        p,
                        vec![
                            bits::pill(format!("fr-yes-{a}"), None, "Accept", bits::Look::White, 34.)
                                .on_click(cx.listener(move |c, _, _, cx| {
                                    cx.stop_propagation();
                                    c.friend_act("/v1/me/friends/accept", json!({ "id": a }), "You're friends", cx)
                                }))
                                .into_any_element(),
                            bits::round(format!("fr-no-{b}"), "i-x", 34., Some(bits::Look::Glass))
                                .on_click(cx.listener(move |c, _, _, cx| {
                                    cx.stop_propagation();
                                    c.friend_act("/v1/me/friends/remove", json!({ "id": b }), "Turned down", cx)
                                }))
                                .into_any_element(),
                        ],
                    )
                })
                .collect();
            page = page.child(part("Wants to Be Friends".into(), grid(cards).into_any_element()));
        }

        let mine = list("friends");
        let body = if mine.is_empty() && !f.is_null() {
            quiet("No friends here yet", "Add someone by their couch name, and what they watch shows up here.")
        } else {
            grid(
                mine.iter()
                    .map(|p| {
                        let id = text(p, "id").to_string();
                        let open = self.more.as_deref() == Some(id.as_str());
                        let mut acts = vec![];
                        if p["watching"]["title"].is_string() {
                            let (to, nm) = (id.clone(), text(p, "name").to_string());
                            acts.push(
                                bits::pill(format!("fr-join-{id}"), None, "Join", bits::Look::White, 34.)
                                    .on_click(move |_, _, cx| {
                                        cx.stop_propagation();
                                        let (to, nm) = (to.clone(), nm.clone());
                                        crate::together::get(cx).update(cx, |t, cx| t.ask_to_join(to, nm, cx));
                                    })
                                    .into_any_element(),
                            );
                        }
                        let i = id.clone();
                        acts.push(
                            div()
                                .relative()
                                .child(bits::round(format!("fr-more-{id}"), "i-more", 36., None).on_click(cx.listener(move |c, _, _, cx| {
                                    cx.stop_propagation();
                                    c.sure = None;
                                    c.more = if c.more.as_deref() == Some(i.as_str()) { None } else { Some(i.clone()) };
                                    spring::set("fr-more", 0.);
                                    cx.notify();
                                })))
                                .when(open, |d| d.child(self.more_menu(id.clone(), cx)))
                                .into_any_element(),
                        );
                        self.person(p, acts)
                    })
                    .collect(),
            )
            .into_any_element()
        };
        let n = mine.len();
        page = page.child(part(if n > 0 { format!("{n} Friend{}", if n == 1 { "" } else { "s" }) } else { "Friends".into() }, body));

        let asked = list("outgoing");
        if !asked.is_empty() {
            let cards = asked
                .iter()
                .map(|p| {
                    let a = text(p, "id").to_string();
                    self.person(
                        p,
                        vec![bits::pill(format!("fr-back-{a}"), None, "Take Back", bits::Look::Glass, 34.)
                            .on_click(cx.listener(move |c, _, _, cx| {
                                cx.stop_propagation();
                                c.friend_act("/v1/me/friends/remove", json!({ "id": a }), "Taken back", cx)
                            }))
                            .into_any_element()],
                    )
                })
                .collect();
            page = page.child(part("Asked".into(), grid(cards).into_any_element()));
        }

        // ---- (whoever runs the place)
        if !self.reports.is_empty() {
            let cards = self.reports.iter().map(|r| self.report(r, cx)).collect::<Vec<_>>();
            page = page.child(part("Reports".into(), div().flex().flex_col().gap(px(10.)).child(div().text_size(px(13.5)).text_color(theme::label2()).child("Only you see these.")).children(cards).into_any_element()));
        }
        page.into_any_element()
    }

    fn report(&self, r: &Value, cx: &mut Context<Self>) -> AnyElement {
        let who = |n: &str, h: &str, id: &str| format!("{}{}", r[n].as_str().unwrap_or(r[id].as_str().unwrap_or("?")), r[h].as_str().map(|h| format!(" (@{h})")).unwrap_or_default());
        let line = format!("{} reported {} · {}", who("byName", "byHandle", "by"), who("aboutName", "aboutHandle", "about"), text(r, "what"));
        let (at, by) = (r["at"].clone(), r["by"].clone());
        let n = r["at"].as_f64().unwrap_or(0.) as i64;
        let review = r["title"].as_str().zip(r["ref"].as_str()).map(|(t, id)| (t.to_string(), id.to_string()));
        div()
            .px(px(18.))
            .py(px(14.))
            .rounded(px(18.))
            .bg(gpui::rgb(0x1c1c1c))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_size(px(15.)).line_height(px(20.)).font_weight(FontWeight::SEMIBOLD).child(line))
                    .children(Some(text(r, "why")).filter(|w| !w.is_empty()).map(|w| div().text_size(px(13.5)).line_height(px(19.)).text_color(theme::label2()).child(w.to_string())))
                    .children(r["text"].as_str().filter(|t| !t.is_empty()).map(|t| div().mt(px(4.)).when(!crate::playback::is_rtl(t), |d| d.font_family(theme::quote()).italic()).text_size(px(15.)).line_height(px(21.)).line_clamp(6).child(crate::playback::own_words(t, 60))))
                    .child(div().mt(px(3.)).text_size(px(12.5)).text_color(theme::label3()).child(ago(r["at"].as_f64().unwrap_or(0.)))),
            )
            .children(review.map(|(t, id)| bits::pill(format!("rep-rm-{n}"), None, "Remove Review", bits::Look::Glass, 34.).on_click(cx.listener(move |c, _, _, cx| c.remove_review(t.clone(), id.clone(), cx)))))
            .child(bits::pill(format!("rep-{n}"), None, "Done", bits::Look::White, 34.).on_click(cx.listener(move |c, _, _, cx| c.friend_act("/v1/me/reports/done", json!({ "at": at, "by": by }), "Cleared", cx))))
            .into_any_element()
    }
}

/// A list someone made: three of its posters fanned out, its name, whose it is. It opens as a page.
pub(super) fn list_card(l: &Value) -> AnyElement {
    let id = text(l, "id").to_string();
    let items: Vec<Meta> = l["items"].as_array().into_iter().flatten().map(meta_of).filter(|m| !m.id.is_empty()).collect();
    let owner = l["ownerName"].as_str().unwrap_or("someone").to_string();
    let name = l["name"].as_str().unwrap_or("A list").to_string();
    let key = format!("list-{id}");
    let (up, _) = spring::feel(&key);
    let up = spring::cl(up);
    let mut fan = div().relative().w(px(112.)).h(px(90.)).flex_none();
    for (k, u) in items.iter().filter_map(poster::poster_url).take(3).enumerate().collect::<Vec<_>>().into_iter().rev() {
        fan = fan.child(img(crate::net::fit(&sized(&u, "w185"), 60.)).absolute().left(px(k as f32 * (26. + 5. * up))).top(px(k as f32 * 4.)).w(px(60. - k as f32 * 5.)).h(px(90. - k as f32 * 7.5)).rounded(px(5.)).object_fit(ObjectFit::Cover).shadow(vec![bits::drop(4., 12., 0.5)]));
    }
    let count = format!("By {owner} · {} title{}", items.len(), if items.len() == 1 { "" } else { "s" });
    let set = format!("list/{id}");
    super::sets::keep(&set, name.clone(), format!("A list by {owner}."), items);
    let d = div()
        .id(SharedString::from(key.clone()))
        .relative()
        .flex_none()
        .w(px(340.))
        .h(px(118.))
        .cursor_pointer()
        .on_click(move |_, _, cx| {
            if !crate::ui::rows::dragged() {
                Nav::go(Route::Set(set.clone()), cx)
            }
        })
        .child(bits::card(&key, 18.))
        .child(
            div().relative().top(px(bits::card_y(&key))).size_full().px(px(14.)).flex().items_center().gap(px(16.)).child(fan).child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().line_clamp(2).text_ellipsis().text_size(px(16.)).line_height(px(20.)).font_weight(FontWeight::SEMIBOLD).child(name))
                    .child(div().mt(px(3.)).truncate().text_size(px(13.)).line_height(px(18.)).text_color(theme::label2()).child(count)),
            ),
        );
    spring::hot(d, &key).into_any_element()
}

/// nothing to show yet: a few words on a quiet card
pub(super) fn quiet(a: impl Into<SharedString>, b: impl Into<SharedString>) -> AnyElement {
    div()
        .h(px(132.))
        .px(px(26.))
        .rounded(px(18.))
        .bg(gpui::rgb(0x121212))
        .flex()
        .items_center()
        .gap(px(20.))
        .child(img("brand/nav-mark.png").flex_none().w(px(74.)).h(px(42.)).object_fit(ObjectFit::Contain).opacity(0.5))
        .child(
            div()
                .child(div().text_size(px(17.)).line_height(px(23.)).font_weight(FontWeight::SEMIBOLD).child(a.into()))
                .child(div().text_size(px(14.)).line_height(px(20.)).text_color(theme::label2()).child(b.into())),
        )
        .into_any_element()
}

impl Render for Couch {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vw = f32::from(window.viewport_size().width);
        if self.friends_open { self.friends_page(vw, cx) } else { self.couch_page(vw, cx) }
    }
}
