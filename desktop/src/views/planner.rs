//! "Throw a Watch Party": pick when, pick who, add a line.
use crate::api::{self, sized, Meta};
use crate::theme;
use crate::ui::input::TextInput;
use crate::ui::{bits, poster, spring};
use crate::Nav;
use chrono::{Datelike, Duration as CD, Local, TimeZone, Timelike};
use gpui::{div, prelude::*, px, Context, Entity, FontWeight, ObjectFit, Window};
use crate::ui::img;
use serde_json::{json, Value};

pub struct Planner {
    pub meta: Option<Meta>,
    at: i64,
    everyone: bool,
    picked: Vec<String>,
    people: Vec<Value>,
    note: Entity<TextInput>,
    sending: bool,
}

fn slot(days: i64, hour: u32) -> chrono::DateTime<Local> {
    let d = Local::now() + CD::days(days);
    Local.with_ymd_and_hms(d.year(), d.month(), d.day(), hour, 0, 0).single().unwrap_or(d)
}
fn next_dow(dow: u32, hour: u32) -> chrono::DateTime<Local> {
    let today = Local::now().weekday().num_days_from_sunday();
    let add = ((dow + 7 - today) % 7) as i64;
    slot(if add == 0 { 7 } else { add }, hour)
}
fn picks() -> Vec<(&'static str, i64)> {
    let tonight = slot(0, 21);
    let first = if tonight.timestamp_millis() > Local::now().timestamp_millis() + 15 * 60_000 {
        ("Tonight 9 PM", tonight.timestamp_millis())
    } else {
        let t = Local::now() + CD::hours(1);
        let t = t.with_minute((t.minute() / 15) * 15).unwrap_or(t).with_second(0).unwrap_or(t);
        ("In an Hour", t.timestamp_millis())
    };
    vec![first, ("Tomorrow 9 PM", slot(1, 21).timestamp_millis()), ("Friday 10 PM", next_dow(5, 22).timestamp_millis()), ("Saturday 9 PM", next_dow(6, 21).timestamp_millis())]
}

impl Planner {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let note = cx.new(|cx| TextInput::new("Bring snacks. No phones.", cx));
        Self { meta: None, at: picks()[0].1, everyone: true, picked: vec![], people: vec![], note, sending: false }
    }

    pub fn open(&mut self, m: Meta, cx: &mut Context<Self>) {
        self.meta = Some(m);
        spring::set("plan", 0.);
        self.at = picks()[0].1;
        self.everyone = true;
        self.picked.clear();
        self.sending = false;
        self.note.update(cx, |n, cx| n.set_text("", cx));
        cx.spawn(async move |this, cx| {
            let r = api::call::<Value>("crew_social", json!({ "method": "GET", "path": "/v1/people", "body": Value::Null })).await.unwrap_or_default();
            let me = couch::state::get().core.db.get::<Value>("couch_user").and_then(|u| u["id"].as_str().map(|s| s.to_string())).unwrap_or_default();
            let _ = this.update(cx, |p, cx| {
                p.people = r["people"].as_array().cloned().unwrap_or_default().into_iter().filter(|x| x["id"].as_str() != Some(me.as_str())).collect();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn send(&mut self, cx: &mut Context<Self>) {
        let Some(m) = self.meta.clone() else { return };
        if self.sending {
            return;
        }
        self.sending = true;
        let invite: Value = if self.everyone { json!("all") } else { json!(self.picked) };
        let note = self.note.read(cx).content.trim().to_string();
        let title = json!({ "id": m.id, "type": m.kind, "name": m.name, "poster": m.poster, "background": m.background, "logo": m.logo, "year": m.year() });
        let at = self.at;
        cx.spawn(async move |this, cx| {
            let r = api::call::<Value>("crew_social", json!({ "method": "POST", "path": "/v1/party", "body": { "title": title, "at": at, "invite": invite, "note": note } })).await;
            let _ = this.update(cx, |p, cx| {
                p.sending = false;
                match r {
                    Ok(_) => {
                        p.meta = None;
                        let when = Local.timestamp_millis_opt(at).single().map(|t| t.format("%A at %-I:%M %p").to_string()).unwrap_or_default();
                        cx.defer(move |cx| Nav::toast(format!("Invites sent. {when} it is"), cx));
                    }
                    Err(e) => cx.defer(move |cx| Nav::toast(e, cx)),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for Planner {
    fn render(&mut self, _w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(m) = self.meta.clone() else { return div().into_any_element() };
        let k = spring::to("plan", 1., 0.36, 0.8);
        let when = Local.timestamp_millis_opt(self.at).single().unwrap_or_else(Local::now);
        let valid = self.everyone || !self.picked.is_empty();
        let pic = poster::poster_url(&m).map(|u| crate::net::fit(&sized(&u, "w500"), 200.));
        let head = |t: &'static str| div().text_size(px(13.5)).font_weight(FontWeight::MEDIUM).text_color(theme::label2()).child(t);
        let chip = |id: String, label: String, on: bool| bits::pill(id, None, label, if on { bits::Look::White } else { bits::Look::Glass }, 36.);
        // the day, or the time: a step back, a step on
        let me = cx.entity();
        let step = |key: &'static str, words: String, by: CD| {
            let go = |sign: i64| {
                let me = me.clone();
                move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut gpui::App| {
                    me.update(cx, |p, cx| {
                        let t = p.at + by.num_milliseconds() * sign;
                        let now = Local::now().timestamp_millis();
                        // (from now until three months on, as the server has it)
                        if t > now && t < now + CD::days(89).num_milliseconds() {
                            p.at = t;
                        }
                        cx.notify();
                    })
                }
            };
            div()
                .flex_1()
                .h(px(46.))
                .px(px(6.))
                .rounded(px(14.))
                .bg(gpui::rgb(0x2a2a2c))
                .flex()
                .items_center()
                .justify_between()
                .child(bits::round(format!("{key}-less"), "i-left", 34., None).on_click(go(-1)))
                .child(div().text_size(px(15.5)).font_weight(FontWeight::SEMIBOLD).child(words))
                .child(bits::round(format!("{key}-more"), "i-right", 34., None).on_click(go(1)))
        };
        let day = match (when.date_naive() - Local::now().date_naive()).num_days() {
            0 => "Today".to_string(),
            1 => "Tomorrow".to_string(),
            _ => when.format("%a, %-d %b").to_string(),
        };
        let days = step("pd", day, CD::days(1));
        let hours = step("ph", when.format("%-I:%M %p").to_string(), CD::minutes(30));
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(div().id("plan-scrim").absolute().top_0().left_0().size_full().occlude().bg(theme::black(0.66 * spring::cl(k))).on_mouse_down(gpui::MouseButton::Left, cx.listener(|p, _, _, cx| {
                cx.stop_propagation();
                p.meta = None;
                cx.notify();
            })))
            .child(
                bits::solid(div())
                    .id("plan-sheet")
                    // the sheet takes its own presses (the scrim behind it closes it)
                    .occlude()
                    .relative()
                    .top(px((1. - k) * 34.))
                    .opacity(spring::cl(k * 1.5))
                    .w(px(760.))
                    .p(px(26.))
                    .rounded(px(26.))
                    .flex()
                    .gap(px(28.))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex_none()
                            .w(px(200.))
                            .child(div().w(px(200.)).h(px(300.)).rounded(px(10.)).bg(theme::surface2()).shadow(vec![bits::drop(12., 34., 0.5)]).children(pic.map(|u| img(u).size_full().rounded(px(10.)).object_fit(ObjectFit::Cover))))
                            .child(div().mt(px(13.)).line_clamp(2).text_ellipsis().text_size(px(16.)).line_height(px(21.)).font_weight(FontWeight::SEMIBOLD).child(m.name.clone())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(11.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(px(24.)).line_height(px(30.)).font_weight(FontWeight::BOLD).child("Throw a Watch Party"))
                                    .child(bits::round("plan-x", "i-x", 36., Some(bits::Look::Glass)).on_click(cx.listener(|p, _, _, cx| {
                                        p.meta = None;
                                        cx.notify();
                                    }))),
                            )
                            .child(head("When"))
                            .child(div().flex().flex_wrap().gap(px(8.)).children(picks().into_iter().map(|(label, t)| {
                                chip(format!("pk-{label}"), label.to_string(), (self.at - t).abs() < 60_000).on_click(cx.listener(move |p, _, _, cx| {
                                    p.at = t;
                                    cx.notify();
                                }))
                            })))
                            .child(div().flex().gap(px(8.)).child(days).child(hours))
                            .child(head("Who").mt(px(8.)))
                            .child(
                                div()
                                    .id("plan-who")
                                    .max_h(px(128.))
                                    .overflow_y_scroll()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(8.))
                                    .child(chip("pp-all".into(), "Everyone".into(), self.everyone).on_click(cx.listener(|p, _, _, cx| {
                                        p.everyone = true;
                                        p.picked.clear();
                                        cx.notify();
                                    })))
                                    .children(self.people.iter().map(|x| {
                                        let id = x["id"].as_str().unwrap_or("").to_string();
                                        let name = x["name"].as_str().unwrap_or("Someone").to_string();
                                        let on = !self.everyone && self.picked.contains(&id);
                                        let words = vec![bits::avatar(x["avatar"].as_str(), &name, 22.).into_any_element(), div().child(name.clone()).into_any_element()];
                                        bits::pill_with(format!("pp-{id}"), None, words, if on { bits::Look::White } else { bits::Look::Glass }, 36.).on_click(cx.listener(move |p, _, _, cx| {
                                            p.everyone = false;
                                            if let Some(i) = p.picked.iter().position(|y| *y == id) {
                                                p.picked.remove(i);
                                            } else {
                                                p.picked.push(id.clone());
                                            }
                                            cx.notify();
                                        }))
                                    })),
                            )
                            .child(head("A few words (if you like)").mt(px(8.)))
                            .child(bits::field(&self.note, None, 46.))
                            .child(div().flex_1())
                            .child(
                                div().mt(px(8.)).when(!valid || self.sending, |d| d.opacity(0.45)).child(
                                    bits::pill("plan-send", None, if self.sending { "Sending…" } else { "Send the Invites" }, bits::Look::White, 48.)
                                        .w_full()
                                        .on_click(cx.listener(move |p, _, _, cx| {
                                            if valid {
                                                p.send(cx)
                                            }
                                        })),
                                ),
                            ),
                    ),
            )
            .into_any_element()
    }
}
