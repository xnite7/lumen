//! Moments: an emoji or a few words you leave at a second of a film. A friend who watches it later
//! gets them when they get there. Their faces sit over the seek bar, and what they left comes up
//! at the bottom left as you reach it (never before: it could give something away).
use crate::{api, theme, ui::{bits, emoji, spring}};
use gpui::{div, prelude::*, px, AnyElement, App, Context, FontWeight, Global, Window};
use serde_json::{json, Value};
use std::time::Instant;

const OFF: &str = "gpui_moments_off";

#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    n: String,
    pub at: f64,
    emoji: String,
    text: String,
    pub name: String,
    pub avatar: Option<String>,
    pub mine: bool,
}

struct Pop {
    m: Moment,
    born: Instant,
    /// one you just left: say so, and offer to take it back
    left: bool,
}

pub struct Moments {
    /// which film or episode these are for
    video: String,
    pub list: Vec<Moment>,
    last: f64,
    pops: Vec<Pop>,
    pub off: bool,
}

pub struct Handle(pub gpui::Entity<Moments>);
impl Global for Handle {}
pub fn get(cx: &App) -> gpui::Entity<Moments> {
    cx.global::<Handle>().0.clone()
}

pub fn init(cx: &mut App) {
    let pb = crate::playback::get(cx);
    let m = cx.new(|cx| {
        cx.observe(&pb, |v: &mut Moments, pb, cx| {
            let p = pb.read(cx);
            if !p.open {
                if !v.video.is_empty() {
                    (v.video, v.list, v.last) = (String::new(), vec![], 0.);
                    v.pops.clear();
                }
                return;
            }
            let (id, pos, loading, speed) = (p.video_id.clone(), p.state.pos, p.loading, p.state.speed.max(1.));
            if v.video != id {
                (v.video, v.list, v.last) = (id.clone(), vec![], pos);
                v.fetch(id, cx);
                return;
            }
            if loading {
                return;
            }
            let from = std::mem::replace(&mut v.last, pos);
            // (a jump isn't watching: nothing it passes over comes up)
            for m in due(&v.list, from, pos, speed) {
                v.pop(m, false, cx);
            }
        })
        .detach();
        Moments { video: String::new(), list: vec![], last: 0., pops: vec![], off: couch::state::get().core.db.get::<bool>(OFF).unwrap_or(false) }
    });
    cx.set_global(Handle(m));
}

/// what friends left between where it was and where it is now
fn due(list: &[Moment], from: f64, to: f64, speed: f64) -> Vec<Moment> {
    if to <= from || to - from > 3. * speed {
        return vec![];
    }
    list.iter().filter(|m| !m.mine && m.at > from && m.at <= to).take(4).cloned().collect()
}

/// films and episodes couch's other apps call the same thing
fn known(video: &str) -> bool {
    video.starts_with("tt") || video.starts_with("kitsu:") || video.starts_with("mal:")
}

fn read(v: &Value) -> Option<Moment> {
    Some(Moment {
        n: v["n"].as_str()?.into(),
        at: v["at"].as_f64()?,
        emoji: v["emoji"].as_str().unwrap_or("").into(),
        text: v["text"].as_str().unwrap_or("").into(),
        name: v["name"].as_str().unwrap_or("someone").into(),
        avatar: v["avatar"].as_str().map(String::from),
        mine: v["mine"] == true,
    })
}

fn path(video: &str) -> String {
    format!("/v1/moments/{}", urlencoding::encode(video))
}

impl Moments {
    pub fn set_off(&mut self, off: bool, cx: &mut Context<Self>) {
        self.off = off;
        let _ = couch::state::get().core.db.set(OFF, &off);
        self.pops.clear();
        cx.notify();
    }

    fn fetch(&mut self, id: String, cx: &mut Context<Self>) {
        if !known(&id) {
            return;
        }
        cx.spawn(async move |this, cx| {
            let r = api::call::<Value>("crew_social", json!({ "method": "GET", "path": path(&id), "body": Value::Null })).await.unwrap_or_default();
            let list: Vec<Moment> = r["moments"].as_array().into_iter().flatten().filter_map(read).collect();
            let _ = this.update(cx, |v, cx| {
                if v.video == id {
                    v.list = list;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn pop(&mut self, m: Moment, left: bool, cx: &mut Context<Self>) {
        if self.off && !left {
            return;
        }
        self.pops.retain(|p| p.m.n != m.n);
        self.pops.push(Pop { m, born: Instant::now(), left });
        if self.pops.len() > 4 {
            self.pops.remove(0);
        }
        cx.notify();
    }

    /// Leave one at this second.
    pub fn leave(&mut self, at: f64, emoji: String, text: String, cx: &mut Context<Self>) {
        let video = self.video.clone();
        if !known(&video) {
            return crate::Nav::toast("Moments only work on films and shows couch knows".to_string(), cx);
        }
        cx.spawn(async move |this, cx| {
            let r = api::call::<Value>("crew_social", json!({ "method": "POST", "path": path(&video), "body": { "at": at, "emoji": emoji, "text": text } })).await;
            let _ = this.update(cx, |v, cx| match r {
                Ok(r) if r["moment"].is_object() => {
                    let Some(mut m) = read(&r["moment"]) else { return };
                    m.mine = true;
                    let me: Value = couch::state::get().core.db.get("couch_user").unwrap_or_default();
                    m.name = me["name"].as_str().unwrap_or("You").into();
                    m.avatar = me["avatar"].as_str().map(String::from);
                    if v.video == video {
                        v.list.retain(|x| x.n != m.n);
                        v.list.push(m.clone());
                        v.list.sort_by(|a, b| a.at.total_cmp(&b.at));
                        v.pop(m, true, cx);
                    }
                }
                Ok(r) => crate::Nav::toast(r["error"].as_str().unwrap_or("That didn't go through").to_string(), cx),
                Err(_) => crate::Nav::toast("That didn't go through. Are you online?".to_string(), cx),
            });
        })
        .detach();
    }

    /// Take one of yours back.
    pub fn undo(&mut self, n: String, cx: &mut Context<Self>) {
        let video = self.video.clone();
        self.list.retain(|m| m.n != n);
        self.pops.retain(|p| p.m.n != n);
        cx.notify();
        cx.spawn(async move |_, _| {
            let _ = api::call::<Value>("crew_social", json!({ "method": "DELETE", "path": format!("{}/{n}", path(&video)), "body": Value::Null })).await;
        })
        .detach();
    }
}

pub fn clock(s: f64) -> String {
    let s = s.max(0.) as i64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// The faces over the seek bar (`w` wide, `dur` long). Ones too close together share a spot.
pub fn marks(w: f32, dur: f64, pos: f64, cx: &App) -> Vec<AnyElement> {
    let v = get(cx).read(cx);
    if v.off || dur <= 0. || w < 50. {
        return vec![];
    }
    let mut spots: Vec<(f32, Vec<&Moment>)> = vec![];
    for m in v.list.iter().filter(|m| m.at < dur) {
        let x = (m.at / dur) as f32 * w;
        match spots.last_mut() {
            Some((x0, l)) if x - *x0 < 17. => l.push(m),
            _ => spots.push((x, vec![m])),
        }
    }
    spots
        .into_iter()
        .enumerate()
        .map(|(i, (x, l))| {
            let key = format!("moment-{i}");
            let (h, d) = spring::feel(&key);
            // (a friend's face over yours)
            let m = l.iter().find(|m| !m.mine).unwrap_or(&l[0]);
            let ahead = m.at > pos && !m.mine;
            let mut names: Vec<&str> = vec![];
            for m in &l {
                let n = if m.mine { "You" } else { m.name.as_str() };
                if !names.contains(&n) {
                    names.push(n);
                }
            }
            let who = match names.len() {
                1 => names[0].to_string(),
                2 => format!("{} and {}", names[0], names[1]),
                n => format!("{} and {} more", names[0], n - 1),
            };
            // (what's still to come isn't given away)
            let what = if ahead { "left something here".to_string() } else { format!("left {}", l.iter().map(|m| if m.text.is_empty() { m.emoji.clone() } else { format!("“{}”", m.text) }).take(3).collect::<Vec<_>>().join(" ")) };
            let at = m.at;
            let mine: Vec<String> = l.iter().filter(|m| m.mine).map(|m| m.n.clone()).collect();
            let more = if mine.is_empty() { "" } else { " · right-click takes yours back" };
            spring::hot(div().id(gpui::ElementId::Name(key.clone().into())), &key)
                .absolute()
                .left(px(x - 9.))
                .top(px(-5. + spring::rise(h, d, 3.)))
                .opacity(if ahead { 0.62 + 0.38 * h } else { 1. })
                .cursor_pointer()
                .tooltip(crate::ui::tip(format!("{who} {what} · {}{more}", clock(at))))
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    if !crate::together::get(cx).read(cx).locked() {
                        crate::playback::get(cx).read(cx).cmd("seek", json!({ "to": (at - 3.).max(0.) }));
                    }
                })
                .on_mouse_down(gpui::MouseButton::Right, move |_, _, cx| {
                    cx.stop_propagation();
                    let mine = mine.clone();
                    get(cx).update(cx, |v, cx| mine.into_iter().for_each(|n| v.undo(n, cx)));
                })
                .child(bits::avatar(m.avatar.as_deref(), &m.name, 18.).shadow(vec![gpui::BoxShadow { color: theme::black(0.55), offset: gpui::point(px(0.), px(1.)), blur_radius: px(5.), spread_radius: px(0.), inset: false }]))
                .into_any_element()
        })
        .collect()
}

const LIFE: f32 = 6.;

impl Render for Moments {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.pops.retain(|p| p.born.elapsed().as_secs_f32() < LIFE);
        if !self.pops.is_empty() {
            window.request_animation_frame();
        }
        div().absolute().left(px(theme::GUTTER)).bottom(px(128.)).flex().flex_col().items_start().gap(px(8.)).children(self.pops.iter().map(|p| {
            let t = p.born.elapsed().as_secs_f32();
            // comes up into place, stays, and sinks a little as it goes
            let come = 1. - (1. - spring::cl(t / 0.42)).powi(4);
            let go = spring::cl((t - (LIFE - 0.45)) / 0.45);
            let n = p.m.n.clone();
            div()
                .id(gpui::ElementId::Name(format!("pop-{}", p.m.n).into()))
                .relative()
                .top(px(spring::snap(16. * (1. - come) + 6. * go * go)))
                .opacity(come * (1. - go))
                .max_w(px(460.))
                .flex()
                .items_center()
                .gap(px(11.))
                .pl(px(8.))
                .pr(px(16.))
                .py(px(8.))
                .rounded(px(24.))
                .bg(gpui::rgba(0x141416d8))
                .shadow(vec![gpui::BoxShadow { color: theme::black(0.4), offset: gpui::point(px(0.), px(6.)), blur_radius: px(22.), spread_radius: px(0.), inset: false }])
                .child(bits::avatar(p.m.avatar.as_deref(), &p.m.name, 32.))
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().text_size(px(12.)).line_height(px(15.)).font_weight(FontWeight::MEDIUM).text_color(theme::label2()).child(if p.left { format!("Your friends get this at {}", clock(p.m.at)) } else { crate::playback::own_words(&p.m.name, 40) }))
                        .when(!p.m.text.is_empty(), |d| d.child(div().text_size(px(16.)).line_height(px(21.)).font_weight(FontWeight::MEDIUM).child(crate::playback::own_words(&p.m.text, 46)))),
                )
                .when(!p.m.emoji.is_empty(), |d| d.child(emoji::emoji(&p.m.emoji, 27.)))
                .when(p.left, |d| {
                    d.child(
                        div()
                            .id(gpui::ElementId::Name(format!("undo-{}", p.m.n).into()))
                            .occlude()
                            .ml(px(4.))
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .cursor_pointer()
                            .text_color(theme::label2())
                            .hover(|s| s.text_color(theme::text()))
                            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |v, _, _, cx| {
                                cx.stop_propagation();
                                v.undo(n.clone(), cx)
                            }))
                            .child("Undo"),
                    )
                })
        }))
    }
}

/// Words on a film's own page: who left moments in it ("Alia left 3 moments in this").
pub fn waiting(v: &Value) -> Option<(Vec<(Option<String>, String)>, String)> {
    let people = v["people"].as_array()?;
    let total = v["total"].as_i64().filter(|n| *n > 0)?;
    let name = |i: usize| people.get(i).and_then(|p| p["name"].as_str()).unwrap_or("Someone").to_string();
    let who = match people.len() {
        1 => name(0),
        2 => format!("{} and {}", name(0), name(1)),
        n => format!("{} and {} others", name(0), n - 1),
    };
    let faces = people.iter().take(4).map(|p| (p["avatar"].as_str().map(String::from), p["name"].as_str().unwrap_or("").to_string())).collect();
    Some((faces, format!("{who} left {} in here for you", if total == 1 { "a moment".into() } else { format!("{total} moments") })))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn m(at: f64, mine: bool) -> Moment {
        Moment { n: at.to_string(), at, emoji: "🔥".into(), text: String::new(), name: "Alia".into(), avatar: None, mine }
    }
    #[test]
    fn come_up_once_as_theyre_reached_and_not_when_jumped_over() {
        let l = [m(10., false), m(10.4, true), m(60., false)];
        assert_eq!(due(&l, 9.8, 10.05, 1.).len(), 1);
        assert_eq!(due(&l, 10.05, 10.5, 1.).len(), 0, "yours isn't news to you");
        assert_eq!(due(&l, 5., 70., 1.).len(), 0, "a jump");
        assert_eq!(due(&l, 70., 5., 1.).len(), 0, "back");
        assert_eq!(due(&l, 56., 60., 2.).len(), 1, "faster");
    }
    #[test]
    fn times() {
        assert_eq!((clock(62.4), clock(3725.), clock(-2.)), ("1:02".into(), "1:02:05".into(), "0:00".into()));
    }
}
