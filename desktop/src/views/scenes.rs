//! scenes: guess the movie from its most famous scene (ClipCafe's most
//! watched one). A blink first; show more for fewer points; one guess from
//! four titles. The couch server runs every round (which scene, what you've
//! revealed, the score, the boards); this page only shows it.
//!
//!   daily 5   the same five for everyone, easy first then nicher; one go a
//!             day, keeps a streak
//!   endless   starts easy, gets nicher; three misses end the run
use crate::api;
use crate::theme;
use crate::ui::{bits, icon, spring, video};
use gpui::{div, prelude::*, px, Context, Div, FontWeight, ScrollHandle, SharedString, Stateful, Window};
use std::sync::Arc;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

/// "trailer:" clips always have sound, and stop when you leave the page
const OWNER: &str = "trailer:scenes";

pub struct Scenes {
    home: Option<Value>,
    round: Option<Value>,
    stage: usize,
    picked: Option<usize>,
    result: Option<Value>,
    done: Option<Value>,
    busy: bool,
    error: String,
    board: usize,
    /// this round's video
    clip: String,
    /// the bit of it playing now: which play this is, whether it's on, when
    /// it was let go, and how long it may show (None = to the end)
    play_no: u64,
    on: bool,
    asked: Option<Instant>,
    seen: Option<Instant>,
    limit: Option<f32>,
    clip_failed: bool,
    /// loaded and waiting on its first picture, paused and covered: it's let
    /// go (picture and sound together) once that picture has been drawn
    held: bool,
    frames: u8,
    /// the finished game as a picture to share
    card: Option<(Arc<gpui::Image>, Vec<u8>)>,
    scroll: ScrollHandle,
}

/// the couch mark, as an SVG path (in a 1024 box)
const COUCH: &str = include_str!("couch_path.txt");

fn nice_day(day: &str) -> String {
    let p: Vec<&str> = day.split('-').collect();
    let m = p.get(1).and_then(|m| m.parse::<usize>().ok()).unwrap_or(1).clamp(1, 12);
    format!("{} {} {}", p.get(2).map(|d| d.trim_start_matches('0')).unwrap_or(""), ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][m - 1], p.first().unwrap_or(&""))
}

fn commas(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The finished game as a card (1200 x 630, good for Discord).
fn card_svg(d: &Value, name: &str, day: &str) -> String {
    let daily = d["mode"].as_str() == Some("daily");
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let mut sq = String::new();
    for (i, r) in d["results"].as_array().into_iter().flatten().take(6).enumerate() {
        let r = r.as_i64().unwrap_or(-1);
        let x = 690 + i as i64 * 80;
        if r < 0 {
            sq.push_str(&format!(r##"<rect x="{}" y="252" width="64" height="64" rx="16" fill="none" stroke="#ffffff" stroke-opacity="0.28" stroke-width="4"/>"##, x + 2));
        } else {
            let label = ["blink", "1s", "3s", "5s", "all"][r.min(4) as usize];
            sq.push_str(&format!(
                r##"<rect x="{x}" y="250" width="68" height="68" rx="16" fill="#ffffff" fill-opacity="{:.2}"/><text x="{}" y="291" text-anchor="middle" font-family="Satoshi" font-weight="900" font-size="21" fill="#000000" fill-opacity="0.75">{label}</text>"##,
                1. - r as f32 * 0.18,
                x + 34
            ));
        }
    }
    let mut facts = vec![];
    let streak = d["streak"].as_i64().unwrap_or(0);
    if daily && streak > 0 {
        facts.push(format!("{streak} day streak"));
    }
    if let Some(r) = d["rank"].as_i64() {
        facts.push(format!("#{r} {}", if daily { "today" } else { "all time" }));
    }
    let fx: String = facts.iter().enumerate().map(|(i, t)| format!(r##"<text x="690" y="{}" font-family="Satoshi" font-weight="700" font-size="32" fill="#ffffff" fill-opacity="0.9">{t}</text>"##, 400 + i * 46)).collect();
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" viewBox="0 0 1200 630">
<defs><radialGradient id="g" cx="0.22" cy="0.1" r="1"><stop offset="0" stop-color="#2a2a2e"/><stop offset="0.55" stop-color="#0b0b0c"/><stop offset="1" stop-color="#000000"/></radialGradient></defs>
<rect width="1200" height="630" fill="#000"/>
<rect x="24" y="24" width="1152" height="582" rx="44" fill="url(#g)" stroke="#ffffff" stroke-opacity="0.1" stroke-width="2"/>
<g transform="translate(72,66) scale(0.118) translate(-180.9,-294.8)"><path fill="#ffffff" fill-rule="evenodd" d="{COUCH}"/></g>
<text x="168" y="100" font-family="Satoshi" font-weight="900" font-size="34" fill="#ffffff">scenes</text>
<text x="286" y="100" font-family="Satoshi" font-weight="500" font-size="26" fill="#ffffff" fill-opacity="0.5">{} · {}</text>
<text x="68" y="372" font-family="Satoshi" font-weight="900" font-size="176" fill="#ffffff" letter-spacing="-5">{}</text>
<text x="76" y="432" font-family="Satoshi" font-weight="500" font-size="34" fill="#ffffff" fill-opacity="0.6">points · {} of {} right</text>
<text x="690" y="222" font-family="Satoshi" font-weight="700" font-size="21" fill="#ffffff" fill-opacity="0.5" letter-spacing="2">HOW MUCH I NEEDED TO SEE</text>
{sq}{fx}
<text x="72" y="558" font-family="Satoshi" font-weight="700" font-size="30" fill="#ffffff">{}</text>
<text x="1128" y="558" text-anchor="end" font-family="Satoshi" font-weight="500" font-size="26" fill="#ffffff" fill-opacity="0.45">guess the movie from one scene · midnite couch</text>
</svg>"##,
        if daily { "daily five" } else { "endless run" },
        esc(day),
        commas(d["score"].as_i64().unwrap_or(0)),
        d["right"].as_i64().unwrap_or(0),
        d["rounds"].as_i64().unwrap_or(0),
        esc(name),
    )
}

/// Is the game switched on? (the couch server says; asked at start)
static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn on() -> bool {
    ON.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn watch(cx: &mut gpui::App) {
    cx.spawn(async move |cx| {
        if let Ok(c) = api::call::<Value>("crew_config", json!({})).await {
            ON.store(c["scenes"].as_bool().unwrap_or(false), std::sync::atomic::Ordering::Relaxed);
            let _ = cx.update(|cx| cx.refresh_windows());
        }
    })
    .detach();
}

async fn game(method: &str, path: &str, body: Value) -> Result<Value, String> {
    api::call::<Value>("crew_social", json!({ "method": method, "path": format!("/v1/game{path}"), "body": body })).await
}

fn pill(id: &'static str, ic: Option<&str>, label: impl Into<SharedString>, primary: bool) -> Stateful<Div> {
    bits::pill(id, ic, label, if primary { bits::Look::White } else { bits::Look::Card }, 48.)
}
const GOLD: u32 = 0xffc75c;
const GREEN: u32 = 0x30d158;
const RED: u32 = 0xff5a52;

/// one square per scene: gold = in a blink, then cooler; hollow = missed
/// Today's five as five squares: how much of each you needed, a cross for a miss, a ring on the one you're at.
fn squares(results: &Value, at: Option<usize>, n: usize, size: f32) -> Div {
    div().flex().gap(px(size * 0.15)).children((0..n).map(|i| {
        let r = results[i].as_i64();
        let k = spring::enter(&format!("sq-{size}-{i}-{}", r.is_some()), 0.35 + i as f32 * 0.05);
        let d = div().flex_none().size(px(size)).rounded(px(size * 0.2)).flex().items_center().justify_center().text_size(px(size * 0.28)).font_weight(FontWeight::SEMIBOLD).opacity(spring::cl(0.3 + k * 0.7));
        match r {
            Some(r) if r < 0 => d.bg(theme::white(0.07)).child(icon("i-x", size * 0.3).text_color(theme::label3())),
            Some(r) => d.bg(gpui::white().opacity(1. - r.min(4) as f32 * 0.17)).text_color(gpui::black()).child(["Blink", "1 s", "3 s", "5 s", "All"][r.min(4) as usize]),
            None => d.bg(theme::white(0.07)).text_color(theme::label3()).when(at == Some(i), |d| d.border_2().border_color(theme::white(0.7)).text_color(theme::text())).child((i + 1).to_string()),
        }
    }))
}

impl Scenes {
    pub fn new(cx: &mut Context<Self>) -> Self {
        // software clips (Mac): a new picture redraws the page
        cx.observe(&video::get(cx), |_, _, cx| cx.notify()).detach();
        let mut me = Self {
            home: None,
            round: None,
            stage: 0,
            picked: None,
            result: None,
            done: None,
            busy: false,
            error: String::new(),
            board: 0,
            clip: String::new(),
            play_no: 0,
            on: false,
            asked: None,
            seen: None,
            limit: None,
            clip_failed: false,
            held: false,
            frames: 0,
            card: None,
            scroll: ScrollHandle::new(),
        };
        me.load(cx);
        me
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let r = game("GET", "/home", Value::Null).await;
            let _ = this.update(cx, |s, cx| {
                match r {
                    Ok(h) => s.home = Some(h),
                    Err(e) => s.error = e,
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn start(&mut self, daily: bool, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error.clear();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let r = game("POST", "/start", json!({ "mode": if daily { "daily" } else { "endless" } })).await;
            let _ = this.update(cx, |s, cx| {
                s.busy = false;
                match r {
                    Ok(r) => {
                        s.done = None;
                        s.show(r, cx);
                    }
                    Err(e) => s.error = e,
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// A new scene: fetch its video's address, then play the blink.
    fn show(&mut self, round: Value, cx: &mut Context<Self>) {
        self.stage = round["stage"].as_u64().unwrap_or(0) as usize;
        self.picked = None;
        self.result = None;
        self.clip.clear();
        self.clip_failed = false;
        self.stop(cx);
        let path = round["clip"].as_str().unwrap_or("").to_string();
        self.round = Some(round);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let r = api::call::<String>("game_clip", json!({ "path": path })).await;
            let _ = this.update(cx, |s, cx| match r {
                Ok(u) => {
                    s.clip = u;
                    s.replay(cx);
                }
                Err(e) => {
                    s.error = e;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        self.play_no += 1;
        self.on = false;
        video::get(cx).update(cx, |v, cx| v.stop(OWNER, cx));
    }

    /// seconds this stage shows (None = the whole scene)
    fn secs(&self) -> Option<f32> {
        if self.result.is_some() {
            return None;
        }
        let s = self.round.as_ref().and_then(|r| r["stages"][self.stage].as_f64()).unwrap_or(0.) as f32;
        (s > 0.).then_some(s)
    }

    /// Play the part you've earned, from the start; then the screen goes dark.
    /// The clip loads paused and covered; once its first picture has been
    /// drawn it's let go, so picture and sound start at the same instant and
    /// the clock only runs while you can actually see it.
    fn replay(&mut self, cx: &mut Context<Self>) {
        if self.clip.is_empty() {
            return;
        }
        self.play_no += 1;
        let play_no = self.play_no;
        self.on = true;
        self.held = true;
        self.frames = 0;
        self.asked = Some(Instant::now());
        self.seen = None;
        self.limit = self.secs();
        self.clip_failed = false;
        let url = self.clip.clone();
        video::get(cx).update(cx, |v, cx| {
            v.stop(OWNER, cx);
            v.play_once(OWNER, &url, cx);
            v.hold(OWNER);
        });
        cx.notify();
        cx.spawn(async move |this, cx| loop {
            crate::timer::after(Duration::from_millis(8)).await;
            let Ok(go) = this.update(cx, |s, cx| {
                if s.play_no != play_no || !s.on {
                    return false;
                }
                let vid = video::get(cx);
                // it ended (or the page was left)
                if vid.read(cx).owner != OWNER {
                    s.on = false;
                    cx.notify();
                    return false;
                }
                let waited = s.asked.map_or(0., |t| t.elapsed().as_secs_f32());
                if s.held {
                    // its first picture has been on screen (under the cover) for
                    // a couple of frames: go. (After 6 s, go anyway.)
                    if s.frames >= 3 || waited > 6. {
                        s.held = false;
                        s.seen = Some(Instant::now());
                        vid.update(cx, |v, _| v.set_paused(OWNER, false));
                    } else if waited > 20. {
                        vid.update(cx, |v, cx| v.stop(OWNER, cx));
                        s.on = false;
                        s.clip_failed = true;
                        cx.notify();
                        return false;
                    }
                    cx.notify();
                    return true;
                }
                let over = match (s.seen, s.limit) {
                    (Some(t), Some(l)) => t.elapsed().as_secs_f32() >= l,
                    _ => false,
                };
                if over {
                    vid.update(cx, |v, cx| v.stop(OWNER, cx));
                    s.on = false;
                    cx.notify();
                    return false;
                }
                cx.notify();
                true
            }) else {
                break;
            };
            if !go {
                break;
            }
        })
        .detach();
    }

    fn reveal(&mut self, cx: &mut Context<Self>) {
        let Some(g) = self.round.as_ref().and_then(|r| r["game"].as_str()).map(String::from) else { return };
        if self.busy {
            return;
        }
        self.busy = true;
        cx.spawn(async move |this, cx| {
            let r = game("POST", "/reveal", json!({ "game": g })).await;
            let _ = this.update(cx, |s, cx| {
                s.busy = false;
                match r {
                    Ok(v) => {
                        s.stage = v["stage"].as_u64().unwrap_or(s.stage as u64) as usize;
                        s.replay(cx);
                    }
                    Err(e) => s.error = e,
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn answer(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(g) = self.round.as_ref().and_then(|r| r["game"].as_str()).map(String::from) else { return };
        if self.busy || self.result.is_some() {
            return;
        }
        self.busy = true;
        self.picked = Some(i);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let r = game("POST", "/answer", json!({ "game": g, "pick": i })).await;
            let _ = this.update(cx, |s, cx| {
                s.busy = false;
                match r {
                    Ok(v) => {
                        s.result = Some(v);
                        s.replay(cx); // now the whole scene
                    }
                    Err(e) => {
                        s.picked = None;
                        s.error = e;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn next(&mut self, cx: &mut Context<Self>) {
        let Some(res) = self.result.take() else { return };
        if !res["next"].is_null() {
            self.show(res["next"].clone(), cx);
        } else {
            self.finish(res["done"].clone(), cx);
        }
        cx.notify();
    }

    /// The game is over: the summary, and its card to share.
    fn finish(&mut self, done: Value, cx: &mut Context<Self>) {
        self.stop(cx);
        self.round = None;
        self.card = None;
        let name = couch::state::get().core.db.get::<Value>("couch_user").and_then(|u| u["name"].as_str().map(String::from)).unwrap_or_default();
        let day = nice_day(&chrono::Utc::now().format("%Y-%m-%d").to_string());
        let svg = card_svg(&done, &name, &day);
        self.done = Some(done);
        self.load(cx);
        cx.spawn(async move |this, cx| {
            let png = cx.background_executor().spawn(async move { crate::views::month::render(&svg) }).await;
            let _ = this.update(cx, |s, cx| {
                if let Some(b) = png {
                    s.card = Some((Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, b.clone())), b));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn quit(&mut self, cx: &mut Context<Self>) {
        let g = self.round.as_ref().and_then(|r| r["game"].as_str()).map(String::from);
        self.stop(cx);
        self.round = None;
        self.result = None;
        self.done = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let mut done = Value::Null;
            if let Some(g) = g {
                // today's five is only left (you can carry on later, on any
                // device); an endless run ends, and what you had counts
                if let Ok(v) = game("POST", "/quit", json!({ "game": g })).await {
                    done = v["done"].clone();
                }
            }
            let _ = this.update(cx, |s, cx| {
                if done.is_null() {
                    s.load(cx);
                } else {
                    s.finish(done, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ------------------------------------------------------------ pages
    // The lobby is two columns (today's five and endless; the board). A round is one, with a big screen.

    fn lobby(&self, vw: f32, cx: &mut Context<Self>) -> Div {
        let room = (vw - theme::GUTTER * 2.).min(1180.);
        let Some(h) = &self.home else {
            let words = if self.error.is_empty() { "Getting today's five…".to_string() } else { crate::ui::cap(&self.error) };
            return div().w(px(room)).child(super::couch::quiet("Guess the Scene", words));
        };
        let me = couch::crew::member_id(&couch::state::get().core);
        let played = h["daily"]["played"] == true;
        let paused = h["paused"] == true;
        let score = h["daily"]["score"].as_i64().unwrap_or(0);
        let today: Vec<Value> = h["boards"]["daily"].as_array().cloned().unwrap_or_default();
        let rival = today.iter().find(|r| r["id"].as_str() != Some(me.as_str()));
        let theirs = rival.and_then(|r| r["score"].as_i64()).unwrap_or(0);
        let who = rival.and_then(|r| r["name"].as_str()).unwrap_or("").to_string();
        let line = if paused {
            "Taking a break while we sort out where the clips come from. Back soon.".to_string()
        } else if played {
            if rival.is_some() && theirs > score { format!("{who} is ahead by {}.", commas(theirs - score)) } else if h["ranks"]["daily"].as_i64() == Some(1) { "Top of the board today.".into() } else { "Done for today.".into() }
        } else if rival.is_some() {
            format!("{who} scored {}. Beat it.", commas(theirs))
        } else {
            "Name the movie from a few seconds of its most famous scene.".into()
        };
        let resume = h["daily"]["resume"]["n"].as_i64();
        let at = if played { None } else { Some(resume.map_or(0, |n| (n - 1).max(0)) as usize) };
        let left = h["nextIn"].as_i64().unwrap_or(0);
        let stat = |n: String, l: &'static str| div().flex_1().child(div().text_size(px(25.)).line_height(px(31.)).font_weight(FontWeight::BOLD).child(n)).child(div().text_size(px(13.5)).text_color(theme::label2()).child(l));

        let mut five = div()
            .rounded(px(22.))
            .bg(gpui::rgb(0x1c1c1c))
            .p(px(28.))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(20.))
            .child(div().w_full().flex().items_baseline().justify_between().child(div().text_size(px(22.)).font_weight(FontWeight::BOLD).child("Today's Five")).when(played, |d| d.child(div().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child(format!("{} points", commas(score))))))
            .child(squares(&h["daily"]["results"], at, 5, 74.));
        if !paused {
            five = if played {
                five.child(div().text_size(px(15.)).text_color(theme::label2()).child(format!("Next five in {} h {} min", left / 3600, (left % 3600) / 60)))
            } else {
                five.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(16.))
                        .child(pill("sc-daily", Some("i-play"), if self.busy { "Starting…".to_string() } else if let Some(n) = resume { format!("Carry On from Scene {n}") } else { "Play".into() }, true).on_click(cx.listener(|s, _, _, cx| s.start(true, cx))))
                        .child(div().text_size(px(14.)).text_color(theme::label2()).child(if resume.is_some() { "On this or any device" } else { "The same five for everyone, once a day" })),
                )
            };
        }
        let best = h["bestRun"].as_i64().unwrap_or(0);
        let endless = div()
            .rounded(px(22.))
            .bg(gpui::rgb(0x1c1c1c))
            .px(px(28.))
            .py(px(22.))
            .flex()
            .items_center()
            .gap(px(20.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_size(px(19.)).line_height(px(25.)).font_weight(FontWeight::BOLD).child("Endless"))
                    .child(div().text_size(px(14.5)).line_height(px(20.)).text_color(theme::label2()).child("Easy first, then deep cuts. Three misses and it's over.")),
            )
            .when(!paused, |d| d.child(bits::pill("sc-endless", Some("i-play"), "Play", bits::Look::Glass, 48.).on_click(cx.listener(|s, _, _, cx| s.start(false, cx)))));
        let main = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(five)
            .child(
                div()
                    .px(px(28.))
                    .py(px(18.))
                    .rounded(px(22.))
                    .bg(gpui::rgb(0x1c1c1c))
                    .flex()
                    .child(stat(h["streak"].as_i64().unwrap_or(0).to_string(), "day streak"))
                    .child(stat(commas(best), "best endless run"))
                    .child(stat(h["ranks"]["daily"].as_i64().map(|r| format!("#{r}")).unwrap_or_else(|| "–".into()), "today")),
            )
            .child(endless)
            .when(!self.error.is_empty(), |d| d.child(div().text_color(gpui::rgb(0xff8a8a)).child(crate::ui::cap(&self.error))));

        // the board
        let rows: Vec<Value> = if self.board == 0 { today.clone() } else { h["boards"]["runs"].as_array().cloned().unwrap_or_default() };
        let tab = |i: usize, t: &'static str| bits::chip(format!("sc-board-{i}"), t, self.board == i, false).on_click(cx.listener(move |s, _, _, cx| {
            s.board = i;
            spring::set("sc-rows", 0.);
            cx.notify();
        }));
        let k = spring::to("sc-rows", 1., 0.3, 1.);
        let board = div()
            .w(px((room * 0.37).max(330.)))
            .flex_none()
            .flex()
            .flex_col()
            .child(div().mb(px(10.)).flex().items_center().justify_between().child(bits::heading("Leaderboard")).child(div().flex().gap(px(6.)).child(tab(0, "Today")).child(tab(1, "Best Runs"))))
            .child(if rows.is_empty() {
                div().py(px(14.)).text_size(px(15.)).text_color(theme::label2()).child(if self.board == 0 { "Nobody has played today yet. Be the first." } else { "No runs yet." }).into_any_element()
            } else {
                div()
                    .opacity(k)
                    .children(rows.into_iter().enumerate().map(|(i, r)| {
                        let mine = r["id"].as_str() == Some(me.as_str());
                        let name = r["name"].as_str().unwrap_or("Someone").to_string();
                        div()
                            .h(px(56.))
                            .px(px(14.))
                            .rounded(px(14.))
                            .when(mine, |d| d.bg(theme::white(0.09)))
                            .flex()
                            .items_center()
                            .gap(px(13.))
                            .child(div().w(px(24.)).text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(if i == 0 { gpui::rgb(GOLD).into() } else { theme::label2() }).child((i + 1).to_string()))
                            .child(bits::avatar(r["avatar"].as_str(), &name, 34.))
                            .child(div().flex_1().min_w_0().truncate().text_size(px(15.5)).when(mine, |d| d.font_weight(FontWeight::SEMIBOLD)).child(crate::ui::emoji::text(&name, 15.5)))
                            .child(div().text_size(px(15.5)).font_weight(FontWeight::SEMIBOLD).child(commas(r["score"].as_i64().unwrap_or(0))))
                    }))
                    .into_any_element()
            });
        div()
            .w(px(room))
            .flex()
            .flex_col()
            .gap(px(26.))
            .child(div().text_size(px(30.)).line_height(px(38.)).font_weight(FontWeight::BOLD).child(line))
            .child(div().flex().gap(px(40.)).child(main).child(board))
    }

    fn table(&mut self, r: &Value, col_w: f32, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let n = r["n"].as_i64().unwrap_or(1);
        let total = r["total"].as_i64().unwrap_or(0);
        let res = self.result.clone();
        let score = res.as_ref().map_or(&r["score"], |x| &x["score"]).as_i64().unwrap_or(0);
        let lives = res.as_ref().map_or(&r["lives"], |x| &x["lives"]).as_i64();
        let level = ["", "Easy", "Film Fan", "Deep Cut"][r["level"].as_u64().unwrap_or(1).min(3) as usize];
        let stages: Vec<f64> = r["stages"].as_array().into_iter().flatten().filter_map(|s| s.as_f64()).collect();
        let points: Vec<i64> = r["points"].as_array().into_iter().flatten().filter_map(|s| s.as_i64()).collect();
        let worth = points.get(self.stage).copied().unwrap_or(0);

        // the screen: dark until you play your part of the scene. While the
        // clip is held on its first picture it's drawn (so its window is in
        // place) but covered; the cover comes off the moment it's let go.
        let frame = if self.on { video::get(cx).update(cx, |v, _| v.frame(OWNER, window)) } else { None };
        if self.on && self.held && frame.is_some() {
            self.frames = self.frames.saturating_add(1);
        }
        let (sw, sh) = (col_w, (col_w * 9. / 16.).round());
        let mut screen = div().relative().w(px(sw)).h(px(sh)).rounded(px(16.)).overflow_hidden().flex().items_center().justify_center();
        let waiting = || div().text_size(px(14.)).text_color(theme::label2()).child("Loading the scene…");
        screen = match &frame {
            Some(pic) => {
                let s = screen.children(video::layers(None, pic, 1., 16.));
                if self.held {
                    s.child(div().absolute().top_0().left_0().size_full().bg(gpui::rgb(0x0f0f10)).flex().items_center().justify_center().child(waiting()))
                } else {
                    s
                }
            }
            None => {
                let s = screen.bg(gpui::rgb(0x0f0f10));
                if self.clip_failed {
                    s.child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(10.))
                            .child(div().text_color(theme::label2()).child("Couldn't load this scene"))
                            .child(pill("sc-retry", None, "Try Again", false).on_click(cx.listener(|s, _, _, cx| s.replay(cx)))),
                    )
                } else if self.on || self.clip.is_empty() {
                    s.child(waiting())
                } else {
                    s.child(
                        div()
                            .id("sc-again")
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(8.))
                            .cursor_pointer()
                            .hover(|s| s.opacity(0.8))
                            .on_click(cx.listener(|s, _, _, cx| s.replay(cx)))
                            .child(div().size(px(76.)).rounded_full().bg(theme::white(0.14)).flex().items_center().justify_center().child(icon("i-play", 30.)))
                            .child(div().text_size(px(14.)).text_color(theme::label2()).child(if res.is_some() { "Watch the Scene" } else { "Play It Again" })),
                    )
                }
            }
        };

        let hearts = lives.map(|l| div().flex().gap(px(3.)).children((0..3).map(move |i| if i < l { crate::ui::icon_fill("heart", 12.) } else { icon("heart", 12.).text_color(theme::white(0.35)) })));
        // how much you need to see: a bar for each step, and what naming it now is worth
        let clue = div()
            .flex()
            .flex_col()
            .items_end()
            .gap(px(7.))
            .child(div().flex().items_baseline().gap(px(10.)).children(hearts).child(div().text_size(px(22.)).font_weight(FontWeight::BOLD).child(commas(score))))
            .child(div().text_size(px(13.)).text_color(theme::label2()).child("points"));
        let mut col = div()
            .w(px(col_w))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                div()
                    .h(px(50.))
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .child(bits::round("sc-quit", "i-x", 44., Some(bits::Look::Glass)).on_click(cx.listener(|s, _, _, cx| s.quit(cx))))
                    .child(
                        div()
                            .flex_1()
                            .child(div().text_size(px(19.)).line_height(px(24.)).font_weight(FontWeight::BOLD).child(if total > 0 { format!("Scene {n} of {total}") } else { format!("Scene {n}") }))
                            .child(div().text_size(px(13.5)).line_height(px(18.)).text_color(theme::label2()).child(level)),
                    )
                    .child(clue),
            )
            .child(screen);

        // what just happened, said loudly
        if let Some(x) = &res {
            let ok = x["correct"].as_bool().unwrap_or(false);
            let got = x["gained"].as_i64().unwrap_or(0);
            let praise = ["In a blink!", "One second!", "Three seconds", "Five seconds", "Got it"][self.stage.min(4)];
            let line = if ok { if got > 0 { format!("{praise}   +{}", commas(got)) } else { praise.to_string() } } else { "Not this time".to_string() };
            let k = spring::enter(&format!("sc-verdict-{}-{n}", r["game"].as_str().unwrap_or("")), 0.42);
            col = col.child(
                div()
                    .relative()
                    .top(px(-8. * (1. - k)))
                    .opacity(spring::cl(k))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(div().size(px(34.)).rounded_full().bg(gpui::rgb(if ok { GREEN } else { RED })).flex().items_center().justify_center().child(icon(if ok { "i-check" } else { "i-x" }, 17.).text_color(gpui::black())))
                    .child(div().flex_1().text_size(px(21.)).font_weight(FontWeight::BOLD).child(line))
                    .child(pill("sc-next", None, if x["next"].is_null() { "See How You Did" } else { "Next Scene" }, true).on_click(cx.listener(|s, _, _, cx| s.next(cx)))),
            );
        }

        if res.is_none() {
            let seen = match stages.get(self.stage).copied().unwrap_or(0.) {
                s if s == 0. => "The whole scene".to_string(),
                s if s < 1. => "Only a blink".to_string(),
                s => format!("The first {} second{}", s as i64, if s == 1. { "" } else { "s" }),
            };
            let more = self.stage + 1 < stages.len();
            let cost = worth - points.get(self.stage + 1).copied().unwrap_or(0);
            col = col.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(18.))
                    .child(
                        div()
                            .flex_1()
                            .child(div().flex().gap(px(6.)).children((0..stages.len()).map(|i| {
                                let f = spring::to(&format!("sc-step-{i}"), if i <= self.stage { 1. } else { 0. }, 0.4, 1.);
                                div().flex_1().h(px(5.)).rounded_full().bg(theme::white(0.14)).child(div().h_full().rounded_full().bg(gpui::white()).w(gpui::relative(spring::cl(f))))
                            })))
                            .child(div().mt(px(9.)).flex().justify_between().text_size(px(14.)).child(div().text_color(theme::label2()).child(seen)).child(div().font_weight(FontWeight::SEMIBOLD).child(format!("Worth {}", commas(worth))))),
                    )
                    .when(more, |d| d.child(pill("sc-more", Some("i-eye"), format!("Show More (−{cost})"), false).on_click(cx.listener(|s, _, _, cx| s.reveal(cx))))),
            );
        }

        // four titles, one guess
        let right = res.as_ref().and_then(|x| x["answer"]["index"].as_u64()).map(|i| i as usize);
        let gained = res.as_ref().and_then(|x| x["gained"].as_i64()).unwrap_or(0);
        let answered = res.is_some();
        let picked = self.picked;
        let half = ((col_w - 10.) / 2.).floor();
        col = col.child(div().flex().flex_wrap().gap(px(10.)).children(r["options"].as_array().into_iter().flatten().enumerate().map(|(i, o)| {
            let is_right = right == Some(i);
            let is_wrong = answered && picked == Some(i) && !is_right;
            let key = format!("sc-opt-{i}");
            let (up, down) = if answered { (0., 0.) } else { spring::feel(&key) };
            let g = 1.5 * up - 2.5 * down;
            let ink: gpui::Hsla = if is_right { gpui::black() } else if is_wrong { gpui::rgb(RED).into() } else { theme::text().into() };
            let d = div()
                .id(SharedString::from(key.clone()))
                .relative()
                .w(px(half))
                .h(px(64.))
                .when(answered && !is_right && !is_wrong, |d| d.opacity(0.4))
                .when(!answered, |d| d.cursor_pointer().on_click(cx.listener(move |s, _, _, cx| s.answer(i, cx))))
                .child(
                    div()
                        .absolute()
                        .top(px(-g))
                        .bottom(px(-g))
                        .left(px(-g))
                        .right(px(-g))
                        .rounded(px(16.))
                        .bg(if is_right { gpui::Hsla::from(gpui::rgb(GREEN)) } else if picked == Some(i) { theme::white(0.18) } else { gpui::Hsla::from(gpui::rgb(0x1c1c1c)) })
                        .when(is_wrong, |d| d.border_2().border_color(gpui::rgb(RED)))
                        .child(div().absolute().size_full().rounded(px(16.)).bg(gpui::white().opacity(0.07 * spring::cl(up)))),
                )
                .child(
                    div()
                        .relative()
                        .size_full()
                        .px(px(20.))
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .text_color(ink)
                        .child(div().flex_none().w(px(16.)).text_size(px(14.)).opacity(0.5).child((i + 1).to_string()))
                        .child(div().min_w_0().truncate().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).child(o["title"].as_str().unwrap_or("").to_string()))
                        .child(div().flex_1().text_size(px(14.)).opacity(0.55).child(o["year"].as_str().unwrap_or("").to_string()))
                        .children((is_right && gained > 0).then(|| div().text_size(px(16.)).font_weight(FontWeight::BOLD).child(format!("+{}", commas(gained)))))
                        .children(is_right.then(|| icon("i-check", 18.).text_color(gpui::black())))
                        .children(is_wrong.then(|| icon("i-x", 16.).text_color(gpui::rgb(RED)))),
                );
            spring::hot(d, &key)
        })));

        if !self.error.is_empty() {
            col = col.child(div().text_color(gpui::rgb(0xff8a8a)).child(self.error.clone()));
        }
        col
    }

    /// keys: 1 to 4 pick a title, space shows more (or goes on)
    pub fn key(&mut self, k: &str, cx: &mut Context<Self>) -> bool {
        if self.round.is_none() {
            return false;
        }
        match k {
            "1" | "2" | "3" | "4" => self.answer(k.parse::<usize>().unwrap_or(1) - 1, cx),
            "space" | "enter" if self.result.is_some() => self.next(cx),
            "space" => {
                let n = self.round.as_ref().and_then(|r| r["stages"].as_array().map(|a| a.len())).unwrap_or(0);
                if self.stage + 1 < n {
                    self.reveal(cx)
                }
            }
            "r" => self.replay(cx),
            "escape" => self.quit(cx),
            _ => return false,
        }
        true
    }

    fn summary(&self, d: &Value, cx: &mut Context<Self>) -> Div {
        let daily = d["mode"].as_str() == Some("daily");
        let score = d["score"].as_i64().unwrap_or(0);
        let k = spring::enter("sc-done-in", 0.9);
        let n = d["results"].as_array().map_or(0, |a| a.len());
        // (the card is only what gets shared: it isn't shown here)
        let mut facts = vec![format!("{} of {} right", d["right"].as_i64().unwrap_or(0), d["rounds"].as_i64().unwrap_or(0))];
        if daily && d["streak"].as_i64().unwrap_or(0) > 0 {
            facts.push(format!("{} day streak", d["streak"].as_i64().unwrap_or(0)));
        }
        if let Some(r) = d["rank"].as_i64() {
            facts.push(format!("#{r} {}", if daily { "today" } else { "of all time" }));
        }
        if !daily && score > 0 && score >= d["bestRun"].as_i64().unwrap_or(0) {
            facts.push("Your best run".into());
        }
        let facts: Vec<gpui::AnyElement> = facts.into_iter().map(|t| div().child(t).into_any_element()).collect();
        let mut row = div().mt(px(26.)).flex().gap(px(10.));
        if !daily {
            row = row.child(pill("sc-again-run", Some("i-play"), "Go Again", true).on_click(cx.listener(|s, _, _, cx| s.start(false, cx))));
        }
        if self.card.is_some() {
            row = row
                .child(pill("sc-copy", Some("i-share"), "Copy as a Card", daily).on_click(cx.listener(|s, _, _, cx| {
                    if let Some((i, _)) = &s.card {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_image(i));
                        crate::Nav::toast("Copied. Paste it anywhere".into(), cx);
                    }
                })))
                .child(pill("sc-save", None, "Save", false).on_click(cx.listener(|s, _, _, cx| {
                    let Some((_, b)) = s.card.clone() else { return };
                    let dir = dirs::picture_dir().unwrap_or_else(std::env::temp_dir).join("couch");
                    let name = format!("scenes-{}.png", chrono::Utc::now().format("%Y-%m-%d-%H%M"));
                    let ok = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join(&name), b)).is_ok();
                    crate::Nav::toast(if ok { format!("In your Pictures, in couch: {name}") } else { "Couldn't save it".into() }, cx);
                })));
        }
        row = row.child(pill("sc-done", None, "Done", false).on_click(cx.listener(|s, _, _, cx| {
            s.done = None;
            s.card = None;
            cx.notify();
        })));
        div()
            .pt(px(60.))
            .flex()
            .flex_col()
            .items_center()
            .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).text_color(theme::label2()).child(if daily { "Today's Five" } else { "That's the Run" }))
            // (it counts up)
            .child(div().text_size(px(120.)).line_height(px(136.)).font_weight(FontWeight::EXTRA_BOLD).child(commas((score as f32 * spring::cl(k)).round() as i64)))
            .child(div().text_size(px(16.)).text_color(theme::label2()).child(bits::dots(facts)))
            .when(n > 0, |c| c.child(div().mt(px(28.)).flex().justify_center().child(squares(&d["results"], None, n.min(12), if n > 6 { 46. } else { 64. }))))
            .child(row)
    }
}

impl Render for Scenes {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (vw, vh) = (f32::from(window.viewport_size().width), f32::from(window.viewport_size().height));
        let body = if let Some(r) = self.round.clone() {
            // (the screen as big as leaves room for the titles under it)
            let w = ((vh - 430.) * 16. / 9.).clamp(560., 1100.).min(vw - theme::GUTTER * 2.);
            self.table(&r, w, window, cx)
        } else if let Some(d) = self.done.clone() {
            self.summary(&d, cx)
        } else {
            self.lobby(vw, cx)
        };
        div()
            .id("scenes")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(crate::ui::smooth::wheel(&self.scroll, "scenes"))
            .pt(px(96.))
            .px(px(theme::GUTTER))
            .pb(px(80.))
            .flex()
            .flex_col()
            .items_center()
            .child(body)
    }
}

#[cfg(test)]
mod tests {
    /// `cargo test scenes_card -- --nocapture` writes the share card to /tmp
    #[test]
    fn scenes_card() {
        let d = serde_json::json!({ "mode": "daily", "score": 3800, "right": 4, "rounds": 5, "results": [0, 1, -1, 0, 2], "streak": 3, "rank": 2 });
        let svg = super::card_svg(&d, "xnite", "28 Nov 2026");
        assert!(svg.contains("3,800") && svg.contains("3 day streak") && svg.contains("#2 today"));
    }
}
