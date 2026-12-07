//! Live TV: free channels (Samsung TV Plus, through couch's server) with
//! what's on now and next. Two ways to look: a channel list with a preview
//! beside it, or a guide (channels down, time across). Full screen fills
//! the window; Esc or the arrow comes back.
use crate::{api, theme, ui::icon, ui::icon_fill};
use gpui::{div, img, prelude::*, px, Context, FocusHandle, FontWeight, ObjectFit, SharedString, Window};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};

static FULL: AtomicBool = AtomicBool::new(false);
/// Is a channel filling the window? (the top bar hides)
pub fn full_on() -> bool {
    FULL.load(Ordering::Relaxed)
}

const FAVS: &str = "live_favs";
const RECENT: &str = "live_recent";
/// guide: pixels per minute (half an hour = 225)
const PPM: f32 = 7.5;
const ROW: f32 = 84.;
const NAME_W: f32 = 270.;

#[derive(Clone)]
struct Ch {
    id: String,
    n: i64,
    name: String,
    logo: Option<String>,
    group: String,
    about: String,
    url: String,
    p: Vec<(i64, String)>,
}

impl Ch {
    /// the programme on at `t`: (index, start, end)
    fn on_at(&self, t: i64) -> Option<(usize, i64, i64)> {
        let i = self.p.iter().rposition(|p| p.0 <= t)?;
        let end = self.end(i);
        (t < end).then_some((i, self.p[i].0, end))
    }
    fn end(&self, i: usize) -> i64 {
        self.p.get(i + 1).map(|n| n.0).unwrap_or(self.p[i].0 + 3600)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Channels,
    Guide,
}

pub struct Live {
    chans: Vec<Ch>,
    loading: bool,
    failed: bool,
    tab: String,
    mode: Mode,
    sel: Option<String>,
    full: bool,
    favs: Vec<String>,
    recent: Vec<String>,
    /// guide: half hours moved from "now"
    shift: i64,
    focus: FocusHandle,
    list: gpui::ScrollHandle,
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn hm(t: i64) -> String {
    use chrono::TimeZone;
    chrono::Local.timestamp_opt(t, 0).single().map(|d| d.format("%H:%M").to_string()).unwrap_or_default()
}

fn left(secs: i64) -> String {
    let m = (secs.max(0) + 59) / 60;
    if m >= 60 { format!("{}h {}m left", m / 60, m % 60) } else { format!("{m}m left") }
}

/// shorter names for the pills
fn short(g: &str) -> String {
    match g {
        "News & Opinion" => "News".into(),
        "Nature, History & Science" => "Nature & Science".into(),
        "Sports & Outdoors" => "Sport".into(),
        "Lifestyle & Pop Culture" => "Lifestyle".into(),
        "Western & Classic TV" => "Classic TV".into(),
        "Action & Drama" => "Drama".into(),
        "Sci-Fi & Horror" => "Sci-Fi & Horror".into(),
        _ => g.to_string(),
    }
}

/// the order the pills come in (anything else after these)
const ORDER: &[&str] = &[
    "Movies",
    "News & Opinion",
    "Action & Drama",
    "Comedy",
    "Crime",
    "Sci-Fi & Horror",
    "Nature, History & Science",
    "Kids",
    "Anime & Gaming",
    "Music",
    "Sports & Outdoors",
    "Motor Sports",
    "Reality TV",
    "Reality Competition",
    "Game Shows",
    "Home & Food",
    "Lifestyle & Pop Culture",
    "Western & Classic TV",
    "Ambiance",
];

impl Live {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let db = &couch::state::get().core.db;
        let favs = db.get::<Vec<String>>(FAVS).unwrap_or_default();
        let recent = db.get::<Vec<String>>(RECENT).unwrap_or_default();
        cx.observe(&crate::ui::video::get(cx), |_, _, cx| cx.notify()).detach();
        // the clock moves the bars and the guide's line
        cx.spawn(async move |this, cx| loop {
            crate::timer::after(std::time::Duration::from_secs(30)).await;
            if this.update(cx, |_, cx| cx.notify()).is_err() {
                break;
            }
        })
        .detach();
        let mut me = Live {
            chans: vec![],
            loading: true,
            failed: false,
            tab: if favs.is_empty() { "all".into() } else { "fav".into() },
            mode: Mode::Channels,
            sel: None,
            full: false,
            favs,
            recent,
            shift: 0,
            focus: cx.focus_handle(),
            list: gpui::ScrollHandle::new(),
        };
        me.load(cx);
        me
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        self.loading = true;
        cx.spawn(async move |this, cx| {
            let r = api::call::<Value>("crew_social", json!({ "method": "GET", "path": "/v1/live" })).await;
            let _ = this.update(cx, |l, cx| {
                l.loading = false;
                let list: Vec<Ch> = r
                    .ok()
                    .and_then(|v| v["channels"].as_array().cloned())
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|c| {
                        Some(Ch {
                            id: c["id"].as_str()?.to_string(),
                            n: c["n"].as_i64().unwrap_or(0),
                            name: c["name"].as_str().unwrap_or("").to_string(),
                            logo: c["logo"].as_str().map(String::from),
                            group: c["group"].as_str().unwrap_or("Other").to_string(),
                            about: c["about"].as_str().unwrap_or("").to_string(),
                            url: c["url"].as_str()?.to_string(),
                            p: c["p"].as_array().into_iter().flatten().filter_map(|p| Some((p[0].as_i64()?, p[1].as_str().unwrap_or("").to_string()))).collect(),
                        })
                    })
                    .collect();
                l.failed = list.is_empty();
                l.chans = list;
                // favourites picked but none on the list anymore: everything
                if l.tab == "fav" && !l.chans.iter().any(|c| l.favs.contains(&c.id)) {
                    l.tab = "all".into();
                }
                // tune in to where you were last (or the first channel)
                if l.sel.is_none() {
                    let first = l.recent.iter().find(|r| l.chans.iter().any(|c| &c.id == *r)).cloned().or_else(|| l.shown().first().map(|c| c.id.clone()));
                    if let Some(id) = first {
                        l.tune(&id, false, cx);
                    }
                }
                cx.notify();
            });
            // schedules move on: fresh ones every 20 minutes
            crate::timer::after(std::time::Duration::from_secs(1200)).await;
            let _ = this.update(cx, |l, cx| l.load(cx));
        })
        .detach();
    }

    /// the channels under the pill that's on
    fn shown(&self) -> Vec<&Ch> {
        match self.tab.as_str() {
            "fav" => self.chans.iter().filter(|c| self.favs.contains(&c.id)).collect(),
            "recent" => self.recent.iter().filter_map(|r| self.chans.iter().find(|c| &c.id == r)).collect(),
            "all" => self.chans.iter().collect(),
            g => self.chans.iter().filter(|c| c.group == g).collect(),
        }
    }

    fn ch(&self, id: &str) -> Option<&Ch> {
        self.chans.iter().find(|c| c.id == id)
    }

    fn owner(id: &str) -> String {
        format!("live:{id}")
    }

    /// switch to a channel (and keep it as the latest you watched)
    fn tune(&mut self, id: &str, remember: bool, cx: &mut Context<Self>) {
        let Some(c) = self.ch(id).cloned() else { return };
        self.sel = Some(c.id.clone());
        let v = crate::ui::video::get(cx);
        let o = Self::owner(&c.id);
        if v.read(cx).owner != o {
            v.update(cx, |v, cx| v.play(&o, &c.url, cx));
        }
        if remember {
            self.recent.retain(|r| r != &c.id);
            self.recent.insert(0, c.id.clone());
            self.recent.truncate(30);
            let _ = couch::state::get().core.db.set(RECENT, &self.recent);
        }
        cx.notify();
    }

    fn toggle_fav(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.favs.iter().any(|f| f == id) {
            self.favs.retain(|f| f != id);
        } else {
            self.favs.push(id.to_string());
        }
        let _ = couch::state::get().core.db.set(FAVS, &self.favs);
        cx.notify();
    }

    fn set_full(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.full = on;
        FULL.store(on, Ordering::Relaxed);
        if on {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// up / down a channel in the list that's showing
    fn step(&mut self, by: i64, cx: &mut Context<Self>) {
        let ids: Vec<String> = self.shown().iter().map(|c| c.id.clone()).collect();
        if ids.is_empty() {
            return;
        }
        let at = self.sel.as_ref().and_then(|s| ids.iter().position(|i| i == s)).unwrap_or(0) as i64;
        let next = (at + by).rem_euclid(ids.len() as i64) as usize;
        let id = ids[next].clone();
        self.tune(&id, true, cx);
    }

    /// the preview (or the full picture): the channel playing, its logo while it tunes in
    fn screen(&self, radius: f32, window: &mut Window, cx: &mut Context<Self>) -> gpui::Div {
        let Some(c) = self.sel.as_ref().and_then(|s| self.ch(s)) else { return div().size_full().bg(gpui::rgb(0x000000)) };
        let o = Self::owner(&c.id);
        let vid = crate::ui::video::get(cx);
        let url = c.url.clone();
        let frame = vid.update(cx, |x, cx| {
            // back on the page after leaving it: tune in again
            if x.owner != o {
                x.play(&o, &url, cx);
            }
            let f = x.frame(&o, window)?;
            let a = x.since.map_or(0., |t| (t.elapsed().as_secs_f32() / 0.4).min(1.));
            Some((f, a))
        });
        if frame.as_ref().map_or(false, |f| f.1 < 1.) {
            window.request_animation_frame();
        }
        let tuning = frame.is_none();
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .rounded(px(radius))
            .bg(gpui::rgb(0x000000))
            .children(frame.map(|(p, a)| crate::ui::video::layers(None, &p, a, radius)).unwrap_or_default())
            .when(tuning, |d| {
                d.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(14.))
                        .children(c.logo.clone().map(|u| img(u).h(px(70.)).max_w(px(200.)).object_fit(ObjectFit::Contain)))
                        .child(div().text_size(px(14.)).text_color(theme::label3()).child("tuning in…")),
                )
            })
    }

    fn logo_tile(c: &Ch, w: f32, h: f32) -> gpui::Div {
        let name = c.name.clone();
        div()
            .flex_none()
            .w(px(w))
            .h(px(h))
            .rounded(px(12.))
            .bg(theme::white(0.06))
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .child(match c.logo.clone() {
                Some(u) => img(u)
                    .w(px(w - 14.))
                    .h(px(h - 12.))
                    .object_fit(ObjectFit::Contain)
                    .with_fallback(move || div().text_size(px(11.)).font_weight(FontWeight::BLACK).child(name.clone()).into_any_element())
                    .into_any_element(),
                None => div().px(px(4.)).text_size(px(11.)).font_weight(FontWeight::BLACK).text_center().child(name).into_any_element(),
            })
    }

    fn pills(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut groups: Vec<String> = vec![];
        for o in ORDER {
            if self.chans.iter().any(|c| c.group == *o) {
                groups.push(o.to_string());
            }
        }
        for c in &self.chans {
            if !groups.contains(&c.group) && !ORDER.contains(&c.group.as_str()) {
                groups.push(c.group.clone());
            }
        }
        let mut all: Vec<(String, String)> = vec![];
        if !self.favs.is_empty() {
            all.push(("fav".into(), "Favourites".into()));
        }
        if !self.recent.is_empty() {
            all.push(("recent".into(), "Recent".into()));
        }
        all.push(("all".into(), "All channels".into()));
        all.extend(groups.into_iter().map(|g| (g.clone(), short(&g))));
        div()
            .id("live-pills")
            .flex_1()
            .min_w_0()
            .overflow_x_scroll()
            .flex()
            .gap(px(4.))
            .p(px(4.))
            .rounded_full()
            .bg(theme::white(0.06))
            .children(all.into_iter().map(|(k, label)| {
                let on = self.tab == k;
                let k2 = k.clone();
                div()
                    .id(SharedString::from(format!("lp-{k}")))
                    .flex_none()
                    .px(px(14.))
                    .h(px(34.))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .when(on, |d| d.bg(theme::text()).text_color(gpui::rgb(0x000000)))
                    .when(!on, |d| d.text_color(theme::label2()).hover(|s| s.text_color(theme::text())))
                    .on_click(cx.listener(move |l, _, _, cx| {
                        l.tab = k2.clone();
                        l.list.set_offset(gpui::point(px(0.), px(0.)));
                        cx.notify();
                    }))
                    .child(label)
            }))
    }

    fn mode_switch(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div().flex_none().flex().gap(px(4.)).p(px(4.)).rounded_full().bg(theme::white(0.06)).children([(Mode::Guide, "Guide"), (Mode::Channels, "Channels")].into_iter().map(|(m, label)| {
            let on = self.mode == m;
            div()
                .id(SharedString::from(format!("lm-{label}")))
                .px(px(14.))
                .h(px(34.))
                .flex()
                .items_center()
                .rounded_full()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .when(on, |d| d.bg(theme::text()).text_color(gpui::rgb(0x000000)))
                .when(!on, |d| d.text_color(theme::label2()).hover(|s| s.text_color(theme::text())))
                .on_click(cx.listener(move |l, _, _, cx| {
                    l.mode = m;
                    cx.notify();
                }))
                .child(label)
        }))
    }

    /// a channel in the list: number, logo, name, what's on (with how far in), what's next
    fn row(&self, i: usize, c: &Ch, t: i64, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let on = self.sel.as_deref() == Some(c.id.as_str());
        let fav = self.favs.contains(&c.id);
        let now = c.on_at(t);
        let (title, frac) = match now {
            Some((ix, s, e)) => (c.p[ix].1.clone(), ((t - s) as f32 / (e - s).max(1) as f32).clamp(0., 1.)),
            None => (c.about.clone(), 0.),
        };
        let next = now.and_then(|(ix, _, _)| c.p.get(ix + 1).cloned());
        let id = c.id.clone();
        div()
            .id(("lrow", i))
            .flex()
            .items_center()
            .gap(px(16.))
            .px(px(14.))
            .py(px(10.))
            .rounded(px(16.))
            .border_2()
            .border_color(if on { theme::white(0.55) } else { gpui::transparent_black() })
            .when(on, |d| d.bg(theme::white(0.07)))
            .when(!on, |d| d.hover(|s| s.bg(theme::white(0.04))))
            .cursor_pointer()
            .on_click(cx.listener(move |l, e: &gpui::ClickEvent, window, cx| {
                l.tune(&id, true, cx);
                if e.click_count() >= 2 {
                    l.set_full(true, window, cx);
                }
            }))
            .child(div().w(px(40.)).flex_none().text_size(px(15.)).text_color(theme::label3()).child(c.n.to_string()))
            .child(Self::logo_tile(c, 84., 58.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(div().flex().items_center().gap(px(8.)).child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).truncate().child(c.name.clone())).when(fav, |d| d.child(icon_fill("heart", 14.).text_color(theme::label2()))))
                    .child(div().text_size(px(15.)).text_color(theme::white(0.8)).truncate().child(title))
                    .child(div().mt(px(3.)).h(px(3.)).w_full().rounded_full().bg(theme::white(0.15)).child(div().h_full().rounded_full().w(gpui::relative(frac)).bg(theme::white(0.85))))
                    .children(next.map(|(s, n)| div().mt(px(2.)).text_size(px(14.)).text_color(theme::label3()).truncate().child(format!("{}  {n}", hm(s))))),
            )
    }

    /// the selected channel, told big: what's on, how long left, what's later
    fn info(&self, c: &Ch, t: i64, cx: &mut Context<Self>, later: bool) -> gpui::Div {
        let now = c.on_at(t);
        let fav = self.favs.contains(&c.id);
        let id = c.id.clone();
        let mut d = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).text_color(theme::label3()).child(format!("{} · {}", c.n, c.name)))
            .child(div().text_size(px(32.)).font_weight(FontWeight::BLACK).line_height(px(38.)).line_clamp(2).child(now.map(|(i, _, _)| c.p[i].1.clone()).unwrap_or_else(|| c.name.clone())));
        if let Some((_, s, e)) = now {
            let frac = ((t - s) as f32 / (e - s).max(1) as f32).clamp(0., 1.);
            d = d
                .child(div().text_size(px(17.)).text_color(theme::white(0.85)).child(format!("{} – {} · {}", hm(s), hm(e), left(e - t))))
                .child(div().h(px(4.)).w_full().max_w(px(640.)).rounded_full().bg(theme::white(0.15)).child(div().h_full().rounded_full().w(gpui::relative(frac)).bg(gpui::white())));
        }
        if !c.about.is_empty() {
            d = d.child(div().max_w(px(720.)).text_size(px(16.)).line_height(px(23.)).line_clamp(3).text_color(theme::label2()).child(c.about.clone()));
        }
        d = d.child(
            div()
                .mt(px(6.))
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    div()
                        .id("live-full")
                        .h(px(50.))
                        .px(px(22.))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .rounded_full()
                        .bg(theme::text())
                        .text_color(gpui::rgb(0x000000))
                        .text_size(px(17.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .hover(|s| s.opacity(0.88))
                        .on_click(cx.listener(|l, _, window, cx| l.set_full(true, window, cx)))
                        .child(icon("fullscreen", 20.).text_color(gpui::rgb(0x000000)))
                        .child("Full screen"),
                )
                .child(
                    div()
                        .id("live-fav")
                        .size(px(50.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(theme::white(0.12))
                        .hover(|s| s.bg(theme::white(0.2)))
                        .cursor_pointer()
                        .tooltip(crate::ui::tip(if fav { "Remove from favourites" } else { "Add to favourites" }))
                        .on_click(cx.listener(move |l, _, _, cx| l.toggle_fav(&id, cx)))
                        .child(if fav { icon_fill("heart", 22.).text_color(gpui::rgb(0xff6b6b)) } else { icon("heart", 22.) }),
                ),
        );
        if later {
            let rest: Vec<(i64, String)> = now.map(|(i, _, _)| c.p.iter().skip(i + 1).take(3).cloned().collect()).unwrap_or_default();
            if !rest.is_empty() {
                d = d.child(div().mt(px(10.)).text_size(px(13.)).font_weight(FontWeight::BOLD).text_color(theme::label3()).child("LATER")).children(rest.into_iter().map(|(s, n)| {
                    div().flex().gap(px(14.)).text_size(px(17.)).child(div().w(px(56.)).flex_none().text_color(theme::label3()).child(hm(s))).child(div().truncate().child(n))
                }));
            }
        }
        d
    }

    fn guide(&self, t: i64, vw: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let t0 = (t / 1800) * 1800 - 1800 + self.shift * 1800;
        let span = (vw - NAME_W) / PPM * 60.;
        let t1 = t0 + span as i64;
        let x = |s: i64| (s - t0) as f32 / 60. * PPM;
        let shown: Vec<Ch> = self.shown().into_iter().cloned().collect();
        let sel = self.sel.clone();
        let header = div()
            .flex()
            .h(px(38.))
            .child(
                div().w(px(NAME_W)).flex_none().flex().items_center().gap(px(6.)).children([(-1i64, "chevronLeft"), (0, ""), (1, "chevron")].into_iter().map(|(by, ic)| {
                    div()
                        .id(SharedString::from(format!("gs{by}")))
                        .h(px(30.))
                        .px(px(if by == 0 { 12. } else { 6. }))
                        .flex()
                        .items_center()
                        .rounded_full()
                        .bg(theme::white(0.08))
                        .hover(|s| s.bg(theme::white(0.16)))
                        .cursor_pointer()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .on_click(cx.listener(move |l, _, _, cx| {
                            l.shift = if by == 0 { 0 } else { (l.shift + by).clamp(-2, 16) };
                            cx.notify();
                        }))
                        .child(if by == 0 { div().child("Now").into_any_element() } else { icon(ic, 18.).into_any_element() })
                })),
            )
            .child(div().flex_1().relative().overflow_hidden().children((0..((span / 1800.) as i64 + 1)).map(|k| {
                let s = t0 + k * 1800;
                div().absolute().left(px(x(s))).top_0().h_full().pl(px(10.)).border_l_1().border_color(theme::white(0.1)).flex().items_center().text_size(px(14.)).text_color(theme::label3()).child(hm(s))
            })));
        let rows = shown.iter().enumerate().map(|(ri, c)| {
            let id = c.id.clone();
            let picked = sel.as_deref() == Some(c.id.as_str());
            div()
                .flex()
                .h(px(ROW))
                .child(
                    div()
                        .id(("gname", ri))
                        .w(px(NAME_W))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .pr(px(10.))
                        .cursor_pointer()
                        .on_click(cx.listener(move |l, _, _, cx| l.tune(&id, true, cx)))
                        .child(div().w(px(36.)).flex_none().text_size(px(14.)).text_color(theme::label3()).child(c.n.to_string()))
                        .child(Self::logo_tile(c, 64., 48.))
                        .child(div().flex_1().min_w_0().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).truncate().when(picked, |d| d.text_color(theme::text())).child(c.name.clone())),
                )
                .child(
                    div()
                        .flex_1()
                        .relative()
                        .overflow_hidden()
                        .py(px(4.))
                        .children(c.p.iter().enumerate().filter(|(i, p)| c.end(*i) > t0 && p.0 < t1).map(|(i, p)| {
                            let (s, e) = (p.0, c.end(i));
                            let live = s <= t && t < e;
                            let past = e <= t;
                            let hot = live && picked;
                            let l = x(s).max(0.);
                            let w = (x(e).min(x(t1) + 400.) - l - 4.).max(8.);
                            let id = c.id.clone();
                            div()
                                .id(SharedString::from(format!("gp-{ri}-{i}")))
                                .absolute()
                                .left(px(l))
                                .top(px(4.))
                                .bottom(px(4.))
                                .w(px(w))
                                .px(px(12.))
                                .flex()
                                .flex_col()
                                .justify_center()
                                .rounded(px(8.))
                                .overflow_hidden()
                                .cursor_pointer()
                                .bg(if hot { theme::text().into() } else { theme::white(if live { 0.16 } else { 0.08 }) })
                                .when(!hot, |d| d.hover(|s| s.bg(theme::white(0.22))))
                                .on_click(cx.listener(move |lv, _, _, cx| lv.tune(&id, true, cx)))
                                .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).truncate().text_color(if hot { gpui::rgb(0x000000).into() } else if past { theme::white(0.4) } else { theme::white(0.92) }).child(p.1.clone()))
                                .child(div().text_size(px(13.)).truncate().text_color(if hot { theme::black(0.6) } else { theme::white(0.45) }).child(hm(s)))
                        }))
                        // now
                        .when(t >= t0 && t <= t1, |d| d.child(div().absolute().top_0().bottom_0().left(px(x(t))).w(px(2.)).bg(gpui::rgb(0xe5484d)))),
                )
        });
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(header)
            .child(div().id("guide-rows").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().children(rows).child(div().h(px(30.))))
    }

    fn full_view(&self, t: i64, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = self.sel.as_ref().and_then(|s| self.ch(s)).cloned();
        let now = c.as_ref().and_then(|c| c.on_at(t).map(|n| (c.p[n.0].1.clone(), n.1, n.2)));
        let owner = c.as_ref().map(|c| Self::owner(&c.id)).unwrap_or_default();
        let round = |id: &'static str, ic: &'static str, tipt: &'static str| {
            div()
                .id(id)
                .size(px(48.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(theme::black(0.45))
                .hover(|s| s.bg(theme::black(0.7)))
                .cursor_pointer()
                .tooltip(crate::ui::tip(tipt))
                .child(icon(ic, 26.))
        };
        div()
            .absolute()
            .inset_0()
            .bg(gpui::rgb(0x000000))
            .child(self.screen(0., window, cx))
            .child(
                div()
                    .absolute()
                    .top(px(34.))
                    .left(px(theme::GUTTER))
                    .child(round("lf-back", "back", "Exit full screen (Esc)").on_click(cx.listener(|l, _, window, cx| l.set_full(false, window, cx)))),
            )
            .child(
                div()
                    .absolute()
                    .right(px(theme::GUTTER))
                    .top_0()
                    .bottom_0()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(px(12.))
                    .child(round("lf-up", "chevronUp", "Channel up (↑)").on_click(cx.listener(|l, _, _, cx| l.step(-1, cx))))
                    .child(round("lf-down", "chevronDown", "Channel down (↓)").on_click(cx.listener(|l, _, _, cx| l.step(1, cx))))
                    .child(div().rounded_full().bg(theme::black(0.45)).child(crate::ui::video::sound_button(owner, 48.))),
            )
            .children(c.map(|c| {
                div()
                    .absolute()
                    .left_0()
                    .bottom_0()
                    .w_full()
                    .pt(px(80.))
                    .pb(px(36.))
                    .px(px(theme::GUTTER))
                    .bg(gpui::linear_gradient(180., gpui::linear_color_stop(theme::black(0.), 0.), gpui::linear_color_stop(theme::black(0.8), 1.)))
                    .flex()
                    .items_end()
                    .gap(px(18.))
                    .child(Self::logo_tile(&c, 96., 66.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(theme::label2()).child(format!("{} · {}", c.n, c.name)))
                            .child(div().text_size(px(26.)).font_weight(FontWeight::BLACK).child(now.as_ref().map(|n| n.0.clone()).unwrap_or_default()))
                            .children(now.as_ref().map(|(_, s, e)| div().text_size(px(15.)).text_color(theme::white(0.7)).child(format!("{} – {} · {}", hm(*s), hm(*e), left(e - t))))),
                    )
            }))
    }
}

impl Render for Live {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = now();
        let g = theme::GUTTER;
        let vw = f32::from(window.viewport_size().width);
        let root = div()
            .id("live")
            .key_context("Live")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|l, e: &gpui::KeyDownEvent, window, cx| match e.keystroke.key.as_str() {
                "escape" if l.full => l.set_full(false, window, cx),
                "up" => l.step(-1, cx),
                "down" => l.step(1, cx),
                "f" | "enter" => {
                    let f = !l.full;
                    l.set_full(f, window, cx)
                }
                _ => {}
            }))
            .size_full()
            .relative();
        if self.full {
            return root.child(self.full_view(t, window, cx));
        }
        let mut page = div().size_full().pt(px(100.)).px(px(g)).flex().flex_col().gap(px(18.));
        page = page.child(div().text_size(px(40.)).font_weight(FontWeight::BLACK).child("Live TV"));
        if self.loading && self.chans.is_empty() {
            return root.child(page.child(div().text_size(px(16.)).text_color(theme::label2()).child("finding channels…")));
        }
        if self.failed {
            return root.child(
                page.child(div().text_size(px(16.)).text_color(theme::label2()).child("couldn't get the channels right now.")).child(
                    div()
                        .id("live-retry")
                        .self_start()
                        .px(px(16.))
                        .h(px(38.))
                        .flex()
                        .items_center()
                        .rounded_full()
                        .bg(theme::white(0.1))
                        .hover(|s| s.bg(theme::white(0.18)))
                        .cursor_pointer()
                        .on_click(cx.listener(|l, _, _, cx| l.load(cx)))
                        .child("try again"),
                ),
            );
        }
        page = page.child(div().flex().items_center().gap(px(16.)).child(self.pills(cx)).child(self.mode_switch(cx)));
        let shown: Vec<Ch> = self.shown().into_iter().cloned().collect();
        let sel = self.sel.as_ref().and_then(|s| self.ch(s)).cloned();
        match self.mode {
            Mode::Channels => {
                let right_w = ((vw - g * 2.) * 0.44).clamp(380., 820.);
                page = page.child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .gap(px(36.))
                        .child(
                            div()
                                .id("live-list")
                                .flex_1()
                                .min_w_0()
                                .overflow_y_scroll()
                                .track_scroll(&self.list)
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .children(shown.iter().enumerate().map(|(i, c)| self.row(i, c, t, cx)).collect::<Vec<_>>())
                                .when(shown.is_empty(), |d| d.child(div().text_size(px(15.)).text_color(theme::label3()).child("nothing here yet. tap ♥ on a channel to keep it.")))
                                .child(div().h(px(30.))),
                        )
                        .child(
                            div()
                                .id("live-side")
                                .w(px(right_w))
                                .flex_none()
                                .overflow_y_scroll()
                                .flex()
                                .flex_col()
                                .gap(px(20.))
                                .child(div().w_full().h(px(right_w * 9. / 16.)).flex_none().child(self.screen(18., window, cx)))
                                .children(sel.map(|c| self.info(&c, t, cx, true)))
                                .child(div().h(px(30.))),
                        ),
                );
            }
            Mode::Guide => {
                let pw = ((vw - g * 2.) * 0.36).clamp(320., 640.);
                page = page
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .gap(px(36.))
                            .child(div().flex_1().min_w_0().children(sel.map(|c| self.info(&c, t, cx, false))))
                            .child(div().w(px(pw)).h(px(pw * 9. / 16.)).flex_none().child(self.screen(18., window, cx))),
                    )
                    .child(self.guide(t, vw - g * 2., cx));
            }
        }
        root.child(page)
    }
}
