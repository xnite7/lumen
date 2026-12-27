//! A watch party invite: a golden ticket, tossed onto the screen. It flips over a few times and lands, and
//! the light on the foil goes with the pointer. "I'm in" tears the stub off; "can't make it" turns it over and
//! drops it. The foil is drawn by scripts/golden-ticket.py.
use crate::api::sized;
use crate::parties::{self, Parties};
use crate::theme;
use crate::ui::{bits, spring};
use gpui::{
    div, prelude::*, px, Context, Entity, FontWeight, ImageSource, ObjectFit, Resource, SharedString, Window,
};
use crate::ui::img;
use serde_json::Value;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq)]
enum Leave {
    In,
    Out,
    Later,
}

pub struct Invite {
    parties: Entity<Parties>,
    showing: Option<(Value, Option<Instant>)>,
    leaving: Option<(Leave, Instant)>,
    /// before it's tossed in: since when it has been waiting, the last frame, and how many quick ones in a row
    calm: Option<(Instant, Instant, u32)>,
}

/// the picture of The Theatre's lobby: how wide for how high
const LOBBY: f32 = 900. / 465.;
fn art(name: &str) -> ImageSource {
    ImageSource::Resource(Resource::Embedded(SharedString::from(format!("party/{name}"))))
}

// easing
fn clamp01(x: f32) -> f32 {
    x.clamp(0., 1.)
}
fn out_cubic(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}
fn in_cubic(t: f32) -> f32 {
    t * t * t
}
fn in_out(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}
fn out_back(t: f32) -> f32 {
    let (c1, c3) = (1.4, 2.4);
    1. + c3 * (t - 1.).powi(3) + c1 * (t - 1.).powi(2)
}
/// progress of a phase [a, b] ms at time `ms`
fn ph(ms: f32, a: f32, b: f32) -> f32 {
    clamp01((ms - a) / (b - a))
}

impl Invite {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let parties = parties::get(cx);
        cx.observe(&parties, |v, p, cx| {
            // (whoever was asking you to The Theatre has gone home, or you're in there already: put it away)
            if let Some((s, _)) = &v.showing {
                if s["theatre"] == true && v.leaving.is_none() && !p.read(cx).invites.iter().any(|x| x["id"] == s["id"]) {
                    v.leave(Leave::Later, cx);
                }
            }
            if v.showing.is_none() {
                if let Some(first) = p.read(cx).invites.first().cloned() {
                    v.showing = Some((first, None));
                    v.leaving = None;
                }
            }
            cx.notify();
        })
        .detach();
        let showing = parties.read(cx).invites.first().cloned().map(|p| (p, None));
        Self { parties, showing, leaving: None, calm: None }
    }

    /// It's up over the page (nothing under it hears the mouse then).
    pub fn open(&self) -> bool {
        self.showing.as_ref().is_some_and(|s| s.1.is_some())
    }

    /// Esc: decide later.
    pub fn later(&mut self, cx: &mut Context<Self>) {
        self.leave(Leave::Later, cx);
    }

    fn leave(&mut self, how: Leave, cx: &mut Context<Self>) {
        if self.leaving.is_some() {
            return;
        }
        self.leaving = Some((how, Instant::now()));
        cx.notify();
    }

    fn finish(&mut self, cx: &mut Context<Self>) {
        let Some((party, _)) = self.showing.take() else { return };
        let how = self.leaving.take().map(|l| l.0);
        self.parties.update(cx, |p, cx| match how {
            Some(Leave::In) => p.rsvp(&party, true, cx),
            Some(Leave::Out) => p.rsvp(&party, false, cx),
            _ => p.later(&party, cx),
        });
        // the next one, if more came in
        if let Some(next) = self.parties.read(cx).invites.first().cloned() {
            self.showing = Some((next, None));
        }
        cx.notify();
    }
}

/// "TONIGHT AT 9:30 PM", "TOMORROW AT ...", "SATURDAY AT ...", "JAN 14 AT ..."
fn when(at_ms: f64) -> String {
    use chrono::TimeZone;
    let Some(t) = chrono::Local.timestamp_millis_opt(at_ms as i64).single() else { return String::new() };
    let hour = t.format("%-I:%M %p").to_string().replace(":00 ", " ");
    let days = (t.date_naive() - chrono::Local::now().date_naive()).num_days();
    let day = match days {
        0 if t.format("%H").to_string().as_str() >= "17" => "tonight".to_string(),
        0 => "today".into(),
        1 => "tomorrow".into(),
        2..=6 => t.format("%A").to_string(),
        _ => t.format("%b %-d").to_string(),
    };
    format!("{day} at {hour}").to_uppercase()
}

/// Words pressed into the foil: dark, with the light catching their lower edge.
fn pressed(s: f32, make: impl Fn() -> gpui::Div) -> gpui::Div {
    div()
        .relative()
        .child(make().absolute().top(px(1.2 * s)).left_0().w_full().text_color(gpui::rgba(0xfff6cf99)))
        .child(make().relative().text_color(gpui::rgb(0x2b1402)))
}

fn hash(s: &str) -> u32 {
    s.chars().fold(7u32, |h, c| h.wrapping_mul(31).wrapping_add(c as u32))
}

impl Render for Invite {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // (looking at one page of the test copy: nothing over it)
        if crate::trial::ON && std::env::var("COUCH_CINEMA_CRAWL").is_ok_and(|v| v.starts_with("couch:") || v == "intro") {
            self.showing = None;
        }
        let Some((p, t0)) = self.showing.clone() else { return div().into_any_element() };
        // the clock starts on the first frame actually drawn: once the foil is ready
        let t0 = match t0 {
            Some(t) => t,
            None => {
                let mut ready = true;
                for a in ["gold-main.webp", "gold-stub.webp", "gold-back.webp", "gold-light.webp"] {
                    ready &= crate::ui::pictures::ready(&Resource::Embedded(SharedString::from(format!("party/{a}"))), window, cx).is_some();
                }
                if let Some(u) = p["title"]["poster"].as_str() {
                    let _ = crate::ui::pictures::ready(&Resource::Uri(gpui::SharedUri::from(sized(u, "w342"))), window, cx);
                }
                // (couch has only just opened, and everything's loading: a toss would be lost in it.
                // Once frames come quickly, or after four seconds anyway)
                let now = Instant::now();
                let (since, last, n) = self.calm.unwrap_or((now, now, 0));
                let n = if ready && now.duration_since(last).as_millis() < 45 { n + 1 } else { 0 };
                self.calm = Some((since, now, n));
                if !ready || (n < 12 && since.elapsed().as_secs() < 4) {
                    window.request_animation_frame();
                    return div().into_any_element();
                }
                self.calm = None;
                let now = Instant::now();
                if let Some(s) = self.showing.as_mut() {
                    s.1 = Some(now);
                }
                now
            }
        };
        let vp = window.viewport_size();
        let (vw, vh) = (f32::from(vp.width), f32::from(vp.height));
        let ms = t0.elapsed().as_secs_f32() * 1000.;
        let lv = self.leaving.map(|(k, at)| (k, at.elapsed().as_secs_f32() * 1000.));
        // done leaving: hand over
        if let Some((k, lms)) = lv {
            let end = match k {
                Leave::In => 1750.,
                Leave::Out => 1150.,
                Leave::Later => 600.,
            };
            if lms >= end {
                cx.defer_in(window, |v, _, cx| v.finish(cx));
            }
        }
        if ms < 2700. || lv.is_some() {
            window.request_animation_frame();
        }

        // ------------------------------------------------------- where it is
        // (in the ticket's own measure: 700 by 300, the stub from 548)
        const CUT: f32 = 548.;
        let tw = (vw * 0.47).clamp(700., 900.).min(vw - 72.);
        let s = tw / 700.;
        let th = 300. * s;
        let sp = |v: f32| px(v * s);
        // the pointer, -1 to 1 from the middle
        let at = window.mouse_position();
        let mx = spring::to("inv~x", (f32::from(at.x) / vw * 2. - 1.).clamp(-1., 1.), 0.5, 1.);
        let my = spring::to("inv~y", (f32::from(at.y) / vh * 2. - 1.).clamp(-1., 1.), 0.5, 1.);

        // tossed up from below: two and a half turns, slower and slower
        let fly = out_cubic(ph(ms, 0., 1150.));
        let mut turn = (1. - fly) * 2.5 * std::f32::consts::TAU;
        let mut dx = -6. * mx;
        let mut dy = (1. - out_back(ph(ms, 0., 1000.))) * vh * 0.85 - 5. * my;
        // the stub on its own, once it's torn off
        let (mut sx, mut sy, mut sa) = (0., 0., 1.);
        if let Some((k, lms)) = lv {
            match k {
                Leave::In => {
                    let t = ph(lms, 90., 800.);
                    (sx, sy, sa) = (out_cubic(ph(lms, 60., 330.)) * 46. * s, t * t * vh * 0.8, 1. - ph(lms, 500., 800.));
                    dy -= in_cubic(ph(lms, 1050., 1700.)) * vh * 1.2;
                }
                Leave::Out => {
                    turn = out_cubic(ph(lms, 0., 420.)) * std::f32::consts::PI;
                    dy += in_cubic(ph(lms, 380., 1100.)) * vh * 1.1;
                }
                Leave::Later => dx -= in_cubic(ph(lms, 0., 560.)) * vw * 1.1,
            }
        }
        let face = turn.cos();
        // (seen from the side it's thin, never nothing)
        let wide = face.abs().max(0.02);
        let (x0, y0) = ((vw - tw) / 2. + dx, (vh - th - 74.) / 2. + dy);
        // the words come once it has landed (and go when it turns over)
        let ink = if matches!(lv, Some((Leave::Out, _))) { if face > 0.2 { 1. } else { 0. } } else { ph(ms, 1020., 1300.) };
        let answers_a = if lv.is_some() { 0. } else { ph(ms, 1500., 1900.) };
        let dim_a = if let Some((k, lms)) = lv {
            let start = match k {
                Leave::In => 1200.,
                Leave::Out => 600.,
                Leave::Later => 200.,
            };
            1. - ph(lms, start, start + 400.)
        } else {
            ph(ms, 0., 400.)
        };

        // ------------------------------------------------------- what's on it
        let t = &p["title"];
        let title = t["name"].as_str().unwrap_or("").to_uppercase();
        let poster = t["poster"].as_str().map(|u| sized(u, "w342"));
        // (somebody's in The Theatre and there's a seat next to them: it's now, or not at all)
        let now = p["theatre"] == true;
        let time = match (now, poster.is_some()) {
            (true, true) => "NOW, AT THE THEATRE".to_string(),
            (true, false) => "THEY’RE IN THERE NOW".to_string(),
            _ => when(p["at"].as_f64().unwrap_or(0.)),
        };
        let pid = p["id"].as_str().unwrap_or("").to_string();
        let me_id = self.parties.read(cx).me.clone();
        let seat = format!("SEAT {}{}", (b'A' + (hash(&pid) % 13) as u8) as char, hash(&format!("{pid}{me_id}")) % 18 + 1);
        let host = p["hostName"].as_str().unwrap_or("Someone").to_string();
        let hid = p["host"].as_str().unwrap_or("").to_string();
        // who else said yes, by name when there's a name
        let others: Vec<Option<String>> = p["rsvp"].as_object().map_or(vec![], |o| o.iter().filter(|(id, r)| r["yes"].as_bool() == Some(true) && **id != hid && **id != me_id).map(|(_, r)| r["name"].as_str().map(String::from)).collect());
        let coming = match others.as_slice() {
            [] => None,
            [Some(a)] => Some(format!("{a} is coming too")),
            [Some(a), Some(b)] => Some(format!("{a} and {b} are coming too")),
            [Some(a), rest @ ..] => Some(format!("{a} and {} more are coming", rest.len())),
            many => Some(if many.len() == 1 { "1 more is coming".into() } else { format!("{} more are coming", many.len()) }),
        };
        let note = p["note"].as_str().filter(|n| !n.is_empty()).map(|n| crate::playback::own_words(&format!("\u{201c}{n}\u{201d}"), 34));
        // the name as big as it fits: one line, or two
        let size = match title.chars().count() {
            0..=13 => 66.,
            14..=17 => 54.,
            18..=36 => 47.,
            _ => 38.,
        };

        let plate = |name: &str, x: f32, w: f32| img(art(name)).absolute().left(sp(x * wide + 350. * (1. - wide))).top_0().w(sp(w * wide)).h(px(th)).object_fit(ObjectFit::Fill);
        let mut ticket = div().absolute().left(px(x0)).top(px(y0)).w(px(tw)).h(px(th));
        // its shadow on the page
        ticket = ticket.child(
            div()
                .absolute()
                .left(sp(350. - 320. * wide))
                .w(sp(640. * wide))
                .top(sp(26.))
                .bottom(sp(10.))
                .rounded(sp(10.))
                .shadow(vec![bits::drop(26. * s, 60. * s, 0.75)])
                .opacity(sa),
        );
        if face < 0. {
            ticket = ticket.child(plate("gold-back.webp", 0., 700.));
        } else {
            let torn = sx > 0.;
            ticket = ticket.child(plate("gold-main.webp", 0., CUT + 6.)).child(
                div().absolute().left(px(sx)).top(px(sy)).w(px(tw)).h(px(th)).opacity(sa).child(plate("gold-stub.webp", CUT - 6., 700. - CUT + 6.)).when(ink > 0., |d| {
                    d.child(
                        div().absolute().left(sp(CUT + 4.)).w(sp(116.)).top(sp(214.)).opacity(ink).child(pressed(s, || div().text_center().font_family("League Gothic").text_size(sp(33.)).line_height(sp(38.)).child(seat.clone()))),
                    )
                }),
            );
            if ink > 0. {
                ticket = ticket
                    .child(div().absolute().left(sp(46.)).top(sp(42.)).w(sp(144.)).h(sp(216.)).overflow_hidden().rounded(sp(2.)).opacity(ink).children(now.then(|| img(ImageSource::Resource(Resource::Embedded("cinema/lobby.jpg".into()))).absolute().top_0().left(sp(-180.)).h(sp(216.)).w(sp(216. * LOBBY)).object_fit(ObjectFit::Fill))).children(poster.map(|u| img(u).relative().size_full().object_fit(ObjectFit::Cover))))
                    .child(
                        div()
                            .absolute()
                            .left(sp(210.))
                            .top(sp(40.))
                            .w(sp(322.))
                            .h(sp(220.))
                            .flex()
                            .flex_col()
                            .justify_center()
                            .opacity(ink)
                            .child(pressed(s, || div().font_family("Journal").text_size(sp(25.)).line_height(sp(28.)).truncate().child(format!("{host} saved you a seat"))))
                            .child(pressed(s, || div().mt(sp(4.)).font_family("League Gothic").text_size(sp(size)).line_height(sp(size * 0.98)).line_clamp(2).text_ellipsis().child(title.clone())))
                            .child(pressed(s, || div().mt(sp(8.)).font_family("League Gothic").text_size(sp(29.)).line_height(sp(32.)).child(time.clone())))
                            .children(note.map(|n| pressed(s, || div().mt(sp(5.)).font_family("Journal").text_size(sp(24.)).line_height(sp(27.)).truncate().child(n.clone()))))
                            .children(coming.map(|c| div().mt(sp(6.)).text_size(sp(13.)).font_weight(FontWeight::BOLD).text_color(gpui::rgb(0x2b1402)).child(c))),
                    );
                // the light on the foil: once across as it lands, then with the pointer
                let pass = ph(ms, 1150., 2300.);
                let gx = if pass < 1. { spring::lerp(-420., 700. + 100., in_out(pass)) } else { 190. + 330. * mx };
                let ga = if pass < 1. { 1. } else { spring::to("inv~g", 0.75, 0.6, 1.) } * if torn { 0. } else { 1. };
                ticket = ticket.child(
                    div().absolute().left(sp(33.)).top(sp(28.)).w(sp(634.)).h(sp(244.)).overflow_hidden().child(img(art("gold-light.webp")).absolute().left(sp(gx - 33.)).top_0().w(sp(320.)).h_full().object_fit(ObjectFit::Fill).opacity(ga)),
                );
            }
        }
        // in: stamped
        if let Some((Leave::In, lms)) = lv {
            let k = out_back(ph(lms, 260., 560.));
            if k > 0. {
                ticket = ticket.child(
                    div().absolute().left_0().top_0().w(sp(CUT)).h_full().flex().items_center().justify_center().child(
                        div()
                            .px(sp(18.))
                            .pb(sp(2.))
                            .border_4()
                            .border_color(gpui::rgb(0xc01436))
                            .rounded(sp(8.))
                            .bg(gpui::rgba(0xffe9a8cc))
                            .text_color(gpui::rgb(0xc01436))
                            .font_family("Bangers")
                            .text_size(sp(58. + (1. - k) * 60.))
                            .opacity(spring::cl(k * 1.4))
                            .child("YOU’RE IN!"),
                    ),
                );
            }
        }

        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(
                div()
                    .id("invite-dim")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .bg(gpui::rgba(0x000000cc))
                    .opacity(dim_a)
                    // (the page under it doesn't hear the mouse)
                    .occlude()
                    .on_mouse_move(|_, window, _| window.refresh())
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|v, _, _, cx| v.leave(Leave::Later, cx))),
            )
            .child(ticket)
            .child(
                div()
                    .absolute()
                    .left_0()
                    .w_full()
                    .top(px((vh - th - 74.) / 2. + th + 30.))
                    .flex()
                    .justify_center()
                    .gap(px(12.))
                    .opacity(answers_a)
                    .child(bits::pill("inv-yes", None, "I'm In", bits::Look::White, 48.).on_click(cx.listener(|v, _, _, cx| v.leave(Leave::In, cx))))
                    .child(bits::pill("inv-no", None, "Can't Make It", bits::Look::Glass, 48.).on_click(cx.listener(|v, _, _, cx| v.leave(Leave::Out, cx))))
                    .child(
                        div()
                            .id("inv-later")
                            .h(px(48.))
                            .px(px(14.))
                            .flex()
                            .items_center()
                            .text_size(px(15.))
                            .text_color(theme::label2())
                            .cursor_pointer()
                            .hover(|s| s.text_color(theme::text()))
                            .on_click(cx.listener(|v, _, _, cx| v.leave(Leave::Later, cx)))
                            .child("Later"),
                    ),
            )
            .into_any_element()
    }
}
