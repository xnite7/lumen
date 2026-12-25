//! The Theatre: a cinema you walk into. The building, the walking about and the picture on the screen are
//! desktop/cinema's (its own thread, its own window under this one); this page is what's laid over it
//! (what E would do, the menu), what's on tonight, and couch's player underneath it all.
use crate::api::{self, Meta};
use crate::{playback, theme};
use cinema::run::{Cinema, News, Setup, Tell, Window as Under};
use cinema::show::{Programme, Screen, Showing};
use cinema::visit::Film;
use futures::StreamExt;
use crate::ui::spring;
use gpui::{Context, ImageSource, IntoElement, MouseButton, ObjectFit, Resource, SharedString, Window, div, prelude::*, px};
use crate::ui::img;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
enum Panel {
    Main,
    Subs,
    Sound,
}

pub struct CinemaPage {
    hall: Option<Cinema>,
    step: f32,
    open: bool,
    hint: Option<String>,
    line: Option<(String, Instant, f32)>,
    skip: bool,
    pointer: bool,
    seated: bool,
    /// in your seat (space is for the film), or on your feet (space is for jumping)
    sat: bool,
    pad: bool,
    menu: Option<Panel>,
    /// what was on the card, while it's on its way off
    was: Panel,
    pick: usize,
    error: Option<String>,
    films: Vec<Meta>,
    film: Option<usize>,
    /// row and seat on the ticket
    seat: Option<(usize, usize)>,
    sent: Option<(bool, bool, bool, bool)>,
    rolling: bool,
    /// couch's player draws in here now
    screen: bool,
    opened: Instant,
    quality: u8,
    hidden: bool,
    note: Option<(String, Instant)>,
    /// at the craft table, dressing him
    dressing: bool,
}

/// the film being found is for the cinema: it waits for the curtain, and the player page stays shut
static INSIDE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn inside() -> bool {
    INSIDE.load(std::sync::atomic::Ordering::Relaxed)
}

fn files() -> Option<std::path::PathBuf> {
    let here = std::env::current_exe().ok()?.parent()?.join("cinema");
    [std::env::var("COUCH_CINEMA").ok().map(Into::into), Some(here)].into_iter().flatten().find(|d: &std::path::PathBuf| d.join("cinema.pack").exists())
}

/// are there any ads beside it? (the copy everyone gets has none)
fn has_ads() -> bool {
    files().and_then(|d| std::fs::read_dir(d).ok()).is_some_and(|d| d.flatten().any(|e| e.path().extension().is_some_and(|x| x == "mp4")))
}

/// can this computer open it? (Windows, with its files there)
pub fn here() -> bool {
    (cfg!(target_os = "windows") || crate::trial::ON) && files().is_some()
}

impl CinemaPage {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        let quality = couch::state::get().core.db.get::<u8>("cinema_quality").unwrap_or(2).min(2);
        Self { hall: None, step: 0., open: false, hint: None, line: None, skip: false, pointer: true, seated: false, sat: false, pad: false, menu: None, was: Panel::Main, pick: 0, error: None, films: vec![], film: None, seat: None, sent: None, rolling: false, screen: false, opened: Instant::now(), quality, hidden: false, note: None, dressing: false }
    }

    /// Open up: tonight's films, then the doors.
    pub fn enter(&mut self, cx: &mut Context<Self>) {
        if self.hall.is_some() {
            return;
        }
        *self = Self::new(cx);
        INSIDE.store(true, std::sync::atomic::Ordering::Relaxed);
        // (what's laid over the room, looked at without the room: a computer that can't open it)
        if crate::trial::ON && std::env::var("COUCH_CINEMA_CRAWL").is_ok_and(|v| v == "menu") {
            (self.open, self.pointer, self.hint, self.skip) = (true, false, Some("take a popcorn".into()), true);
            self.line = Some(("screen 2, row C, seat 3".into(), Instant::now(), 600.));
            self.menu = Some(Panel::Main);
            return cx.notify();
        }
        // whatever was playing in the corner stops: this is a night out
        playback::get(cx).update(cx, |p, cx| if p.open { p.close(cx) });
        cx.spawn(async move |this, cx| {
            let (programme, films) = tonight().await;
            let _ = this.update(cx, |p, cx| {
                if !inside() {
                    return;
                }
                if programme.screens.is_empty() {
                    p.error = Some("couch couldn't get tonight's films. check the internet and try again".into());
                    cx.notify();
                    return;
                }
                p.films = films;
                p.start(programme, cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn start(&mut self, mut programme: Programme, cx: &mut Context<Self>) {
        // still got a ticket from before? That film's on, where it was, whatever else has changed
        let kept = Kept::take().filter(|k| k.n < self.films.len());
        if let Some(k) = &kept {
            let n = self.films.iter().position(|m| m.id == k.film.id).unwrap_or(k.n);
            if let Some(f) = programme.screens.get_mut(n / 3).and_then(|s| s.films.get_mut(n % 3)) {
                *f = Showing { id: k.film.id.clone(), title: k.film.name.clone(), length: minutes(&k.film.runtime), at: f.at, ..Default::default() };
            }
            self.films[n] = k.film.clone();
            (self.film, self.seat) = (Some(n), Some(k.seat));
        }
        let st = couch::state::get();
        let Some(files) = files() else {
            self.error = Some("the cinema's files aren't here. update couch and try again".into());
            return cx.notify();
        };
        let player = match st.player.cinema_player() {
            Ok(p) => p,
            Err(e) => {
                self.error = Some(e.to_string());
                return cx.notify();
            }
        };
        let hwnd = crate::mini::cinema_window(true);
        let volume = playback::get(cx).read(cx).state.volume;
        let (tx, mut rx) = futures::channel::mpsc::unbounded::<()>();
        let setup = Setup {
            window: Under::Hwnd(hwnd),
            files,
            cache: st.core.cache_dir.join("cinema"),
            programme,
            player,
            volume: if volume > 0. { volume } else { 100. },
            quality: self.quality,
            ads: st.core.db.get::<bool>("cinema_ads").unwrap_or(true),
            ticket: kept.as_ref().and_then(|k| Some((self.film?, k.seat, k.pos > 0.))),
            wear: st.core.db.get::<String>("cinema_wear"),
            photo: std::fs::read(shirt()).ok().and_then(|b| squared(&b)),
        };
        self.hall = Some(Cinema::open(setup, move || {
            let _ = tx.unbounded_send(());
        }));
        self.opened = Instant::now();
        cx.spawn(async move |this, cx| {
            while rx.next().await.is_some() {
                if this.update(cx, |p, cx| p.hear(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        // how the film is getting on, told to the room
        cx.observe(&playback::get(cx), |p, _, cx| p.pass_on(cx)).detach();
        self.posters(cx);
        if let (Some(k), Some(n)) = (kept, self.film) {
            self.book(n, k.pos, cx);
        }
        cx.notify();
    }

    /// You're off, with some of the film still to go: the ticket's good till tomorrow, and it carries on from there.
    fn keep(&self, cx: &mut Context<Self>) {
        let (Some(n), Some(seat)) = (self.film, self.seat) else { return };
        let Some(film) = self.films.get(n).cloned() else { return };
        let pos = {
            let p = playback::get(cx).read(cx);
            if !p.error.is_empty() {
                return;
            }
            let s = &p.state;
            if self.rolling && s.duration > 0. {
                if s.ended || s.pos > s.duration * 0.93 {
                    return;
                }
                (s.pos - 4.).max(0.1)
            } else {
                0.
            }
        };
        let _ = couch::state::get().core.db.set("cinema_ticket", &Kept { n, film, seat, pos, at: chrono::Local::now().timestamp() });
    }

    /// the films' posters, one by one as they come in
    fn posters(&self, cx: &mut Context<Self>) {
        let list: Vec<(usize, String)> = self.films.iter().enumerate().filter_map(|(i, m)| m.poster.clone().map(|p| (i, api::sized(&p, "w780")))).collect();
        cx.spawn(async move |this, cx| {
            let mut all = futures::stream::iter(list.into_iter().map(|(i, u)| async move {
                let h = couch::rt::spawn(async move {
                    let (b, _) = couch::images::load(&couch::state::get().core, &u).await.ok()?;
                    let m = image::load_from_memory(&b).ok()?.resize_to_fill(720, 1080, image::imageops::FilterType::Triangle).into_rgba8();
                    Some((m.width(), m.height(), m.into_raw()))
                });
                (i, h.await.ok().flatten())
            }))
            .buffer_unordered(4);
            while let Some((i, p)) = all.next().await {
                let Some((w, h, b)) = p else { continue };
                let _ = this.update(cx, |q, _| q.tell(Tell::Poster(i, w, h, b)));
            }
        })
        .detach();
    }

    fn tell(&self, t: Tell) {
        if let Some(h) = &self.hall {
            h.tell(t);
        }
    }

    fn hear(&mut self, cx: &mut Context<Self>) {
        let Some(h) = &self.hall else { return };
        for n in h.news() {
            match n {
                News::Loading(k) => self.step = k,
                News::Open => {
                    self.open = true;
                    self.opened = Instant::now();
                }
                News::Failed(e) => self.error = Some(e),
                News::Hint(t) => self.hint = t,
                News::Line(s, d) => {
                    self.line = Some((s, Instant::now(), d));
                    // (it goes by itself)
                    cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(Duration::from_secs_f32(d + 0.6)).await;
                        let _ = this.update(cx, |_, cx| cx.notify());
                    })
                    .detach();
                }
                News::Skip(on) => self.skip = on,
                News::Pointer(on) => self.pointer = on,
                News::Seated(on) => self.seated = on,
                News::Sat(on) => self.sat = on,
                News::Pad(on) => self.pad = on,
                News::Menu => self.toggle(cx),
                News::Dressing(on) => self.dressing = on,
                News::Dressed(w) => {
                    let _ = couch::state::get().core.db.set("cinema_wear", &w);
                }
                News::Photo => self.photo(cx),
                News::Screen => {
                    self.screen = true;
                    if let Err(e) = couch::state::get().player.cinema(true) {
                        log::warn!("cinema: {e}");
                    }
                }
                News::Ticket(i) => {
                    self.seat = None;
                    self.book(i, 0., cx);
                }
                News::Seat(r, s) => self.seat = Some((r, s)),
                News::Roll => {
                    self.rolling = true;
                    playback::get(cx).update(cx, |p, _| p.cmd("pause", json!({ "value": false })));
                    self.pass_on(cx);
                }
                News::Stop => {
                    self.keep(cx);
                    self.rolling = false;
                    (self.film, self.seat) = (None, None);
                    playback::get(cx).update(cx, |p, cx| if p.open { p.close(cx) });
                }
                News::Closed => self.closed(cx),
            }
        }
        cx.notify();
    }

    /// a ticket's printing: find the film now, so it's ready by the time you've sat down
    fn book(&mut self, i: usize, from: f64, cx: &mut Context<Self>) {
        let Some(m) = self.films.get(i).cloned() else { return };
        self.film = Some(i);
        self.rolling = false;
        self.sent = None;
        cx.defer(move |cx| playback::quick_play_with(m, None, Some(from), None, cx));
    }

    /// a picture of their own for the shirt: they pick it, couch keeps a small square of it on this computer
    fn photo(&mut self, cx: &mut Context<Self>) {
        let ask = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("a picture for his shirt".into()) });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(p))) = ask.await else { return };
            let Some(p) = p.into_iter().next() else { return };
            let got = couch::rt::spawn(async move {
                let (n, b) = squared(&std::fs::read(p).ok()?)?;
                if let Some(m) = image::RgbaImage::from_raw(n, n, b.clone()) {
                    let _ = m.save(shirt());
                }
                Some((n, b))
            })
            .await
            .ok()
            .flatten();
            let _ = this.update(cx, |q, cx| {
                match got {
                    Some((n, b)) => q.tell(Tell::Photo(n, b)),
                    None => q.note = Some(("couldn't open that one. try a jpg or png".into(), Instant::now())),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn pass_on(&mut self, cx: &mut Context<Self>) {
        let pb = playback::get(cx);
        let p = pb.read(cx);
        let s = (p.open && !p.loading && p.error.is_empty() && p.state.duration > 0., !p.error.is_empty(), self.rolling && p.state.paused, self.rolling && p.state.ended);
        if self.sent != Some(s) {
            self.sent = Some(s);
            self.tell(Tell::Film(Film { ready: s.0, failed: s.1, paused: s.2, ended: s.3 }));
            cx.notify();
        }
    }

    /// Out to the street (or couch is closing the page)
    pub fn leave(&mut self, cx: &mut Context<Self>) {
        if self.hall.is_some() {
            self.tell(Tell::Close);
        } else {
            self.closed(cx);
        }
    }

    fn closed(&mut self, cx: &mut Context<Self>) {
        let was = inside();
        self.keep(cx);
        (self.film, self.seat, self.rolling) = (None, None, false);
        INSIDE.store(false, std::sync::atomic::Ordering::Relaxed);
        self.hall = None;
        self.cursor(false);
        crate::mini::cinema_window(false);
        if std::mem::take(&mut self.screen) {
            if let Err(e) = couch::state::get().player.cinema(false) {
                log::warn!("cinema: {e}");
            }
        }
        playback::get(cx).update(cx, |p, cx| if p.open { p.close(cx) });
        if was && self.error.is_none() {
            crate::Nav::leave_cinema(cx);
        }
        cx.notify();
    }

    fn toggle(&mut self, cx: &mut Context<Self>) {
        self.menu = if self.menu.is_some() { None } else { Some(Panel::Main) };
        self.pick = 0;
        let on = self.menu.is_some();
        self.tell(Tell::Hold(on));
        if self.rolling {
            playback::get(cx).update(cx, |p, _| p.cmd("pause", json!({ "value": on })));
        }
        cx.notify();
    }

    /// one press, for the room
    fn press(&self, f: impl FnOnce(&mut cinema::visit::Hands)) {
        if let Some(h) = &self.hall {
            f(&mut h.hands.lock());
        }
    }

    /// the controller, while couch's own menu is open (the room reads the rest itself)
    pub fn pad(&mut self, k: &str, cx: &mut Context<Self>) {
        let waiting = self.hall.is_none() || !self.open;
        if (self.menu.is_some() && matches!(k, "up" | "down" | "enter" | "escape")) || (waiting && k == "escape") {
            self.key(k, false, cx);
        }
    }

    /// letters, for the words on his shirt
    pub fn typed(&self, t: &str) {
        if self.dressing && self.menu.is_none() && !t.chars().any(char::is_control) {
            self.press(|h| h.typed.push_str(t));
        }
    }

    pub fn key(&mut self, k: &str, held: bool, cx: &mut Context<Self>) {
        if self.menu.is_none() && (self.hall.is_none() || !self.open) {
            if k == "escape" {
                self.leave(cx);
            }
            return;
        }
        if let Some(panel) = self.menu {
            let n = self.items(panel, cx).len();
            match k {
                "escape" if panel != Panel::Main => {
                    self.menu = Some(Panel::Main);
                    self.pick = 0;
                }
                "escape" => return self.toggle(cx),
                "up" => self.pick = (self.pick + n - 1) % n.max(1),
                "down" => self.pick = (self.pick + 1) % n.max(1),
                "enter" | "space" => {
                    if let Some(i) = self.items(panel, cx).into_iter().nth(self.pick) {
                        return self.choose(i.1, cx);
                    }
                }
                _ => {}
            }
            return cx.notify();
        }
        if held && !(self.dressing && matches!(k, "backspace" | "left" | "right" | "up" | "down")) {
            return;
        }
        match k {
            // at the craft table: arrows go from thing to thing, and letters go on the shirt
            _ if self.dressing => match k {
                "escape" => self.press(|h| h.back = true),
                "enter" => self.press(|h| h.press = true),
                "backspace" => self.press(|h| h.rub = true),
                "left" => self.press(|h| h.dpad = (-1, 0)),
                "right" => self.press(|h| h.dpad = (1, 0)),
                "up" => self.press(|h| h.dpad = (0, -1)),
                "down" => self.press(|h| h.dpad = (0, 1)),
                _ => {}
            },
            "e" | "enter" => self.press(|h| h.act = true),
            "f" => self.press(|h| h.eat = true),
            "escape" if self.pointer => self.press(|h| h.back = true),
            "escape" => self.toggle(cx),
            "space" if self.skip => self.press(|h| h.skip = true),
            "space" if !self.sat => self.press(|h| h.jump = true),
            "space" if self.rolling => {
                let pb = playback::get(cx);
                let paused = pb.read(cx).state.paused;
                pb.update(cx, |p, _| p.cmd("pause", json!({ "value": !paused })));
            }
            // back and forward are only for when you're sat down: on your feet they turn you round
            "j" | "l" if self.rolling => {
                let d = if k == "j" { -10. } else { 10. };
                playback::get(cx).update(cx, |p, _| p.cmd("seek", json!({ "to": d, "relative": true })));
                self.note = Some((if d < 0. { "10 seconds back" } else { "10 seconds on" }.into(), Instant::now()));
                cx.notify();
            }
            _ => {}
        }
    }

    fn items(&self, panel: Panel, cx: &mut Context<Self>) -> Vec<(String, Choice, bool)> {
        let track = |t: &Value, kind: &str| t["type"].as_str() == Some(kind);
        match panel {
            Panel::Main => {
                let mut v = vec![(if self.rolling { "back to the film" } else { "carry on" }.to_string(), Choice::Close, false)];
                if self.rolling {
                    v.push(("subtitles".into(), Choice::Open(Panel::Subs), false));
                    v.push(("language".into(), Choice::Open(Panel::Sound), false));
                }
                v.push(("what he's wearing".into(), Choice::Dress, false));
                v.push((format!("picture: {}", ["light", "normal", "best"][self.quality as usize]), Choice::Quality, false));
                let ads = couch::state::get().core.db.get::<bool>("cinema_ads").unwrap_or(true);
                if has_ads() {
                    v.push((if ads { "ads before the film: on" } else { "ads before the film: off" }.into(), Choice::Ads, false));
                }
                v.push(("leave the cinema".into(), Choice::Leave, false));
                v
            }
            Panel::Subs | Panel::Sound => {
                let kind = if panel == Panel::Subs { "sub" } else { "audio" };
                let pb = playback::get(cx);
                let tracks = pb.read(cx).tracks.clone();
                let any = tracks.iter().any(|t| track(t, kind) && t["selected"] == true);
                let mut v: Vec<(String, Choice, bool)> = vec![];
                if panel == Panel::Subs {
                    v.push(("none".into(), Choice::Track("sub", None), !any));
                }
                for t in tracks.iter().filter(|t| track(t, kind)).take(24) {
                    let name = [t["lang"].as_str(), t["title"].as_str()].into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
                    v.push((if name.is_empty() { format!("track {}", t["id"]) } else { name }, Choice::Track(if panel == Panel::Subs { "sub" } else { "audio" }, t["id"].as_i64()), t["selected"] == true));
                }
                v
            }
        }
    }

    fn choose(&mut self, c: Choice, cx: &mut Context<Self>) {
        match c {
            Choice::Close => return self.toggle(cx),
            Choice::Open(p) => {
                self.menu = Some(p);
                self.pick = 0;
            }
            Choice::Dress => {
                self.toggle(cx);
                self.tell(Tell::Dress);
                return;
            }
            Choice::Quality => {
                self.quality = (self.quality + 2) % 3;
                let _ = couch::state::get().core.db.set("cinema_quality", &self.quality);
                self.tell(Tell::Quality(self.quality));
            }
            Choice::Ads => {
                let db = &couch::state::get().core.db;
                let on = !db.get::<bool>("cinema_ads").unwrap_or(true);
                let _ = db.set("cinema_ads", &on);
                self.note = Some(("from your next visit".into(), Instant::now()));
            }
            Choice::Track(kind, id) => playback::get(cx).update(cx, |p, cx| p.pick_track(kind, id, cx)),
            Choice::Leave => {
                self.menu = None;
                self.leave(cx);
            }
        }
        cx.notify();
    }

    /// Windows' own pointer, hidden while the mouse turns your head
    fn cursor(&mut self, hide: bool) {
        if self.hidden == hide {
            return;
        }
        self.hidden = hide;
        #[cfg(target_os = "windows")]
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::ShowCursor(!hide);
        }
    }

    fn doors(&self) -> impl IntoElement {
        let line = self.error.clone().unwrap_or_else(|| if self.films.is_empty() { "seeing what's on tonight".into() } else { "opening up".into() });
        let list = self.films.iter().step_by(3).map(|m| m.name.clone()).take(4).collect::<Vec<_>>();
        div()
            .absolute()
            .inset_0()
            .bg(gpui::rgb(0x0d0807))
            .flex()
            .flex_col()
            .justify_end()
            .items_start()
            .px(px(72.))
            .pb(px(72.))
            .gap(px(10.))
            .text_color(gpui::rgb(0xeee0c4))
            .child(div().font_family("Yellowtail").text_size(px(112.)).line_height(px(120.)).child("The Theatre"))
            .children((!list.is_empty() && self.error.is_none()).then(|| pen(27.).text_color(gpui::rgb(0xcdb995)).child(format!("tonight: {}", list.join(", ")))))
            .child(pen(24.).text_color(gpui::rgb(0x9b876a)).child(line))
            // a line drawn as it gets there
            .child(div().mt(px(6.)).w(px(320.)).h(px(18.)).child(img(art("line.png")).h_full().w(gpui::relative(self.step.clamp(0.02, 1.))).object_fit(ObjectFit::Fill)))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Choice {
    Close,
    Open(Panel),
    Quality,
    Dress,
    Ads,
    Track(&'static str, Option<i64>),
    Leave,
}

/// their own picture for his shirt, kept small
fn shirt() -> std::path::PathBuf {
    couch::state::get().core.data_dir.join("shirt.png")
}
fn squared(b: &[u8]) -> Option<(u32, Vec<u8>)> {
    let m = image::load_from_memory(b).ok()?.resize_to_fill(512, 512, image::imageops::FilterType::Triangle).into_rgba8();
    Some((512, m.into_raw()))
}

const CREAM: u32 = 0xf1e6cf;
/// a marker on cardboard: black, and the red one
const INK: u32 = 0x1f1613;
const RED: u32 = 0xa62218;

/// everything written in the cinema is written in this hand (the craft table's)
fn pen(size: f32) -> gpui::Div {
    div().font_family("Gochi Hand").text_size(px(size)).line_height(px(size * 1.1))
}
fn art(name: &str) -> ImageSource {
    ImageSource::Resource(Resource::Embedded(SharedString::from(format!("cinema/{name}"))))
}
/// a key, on a scrap of paper
fn tag(k: &str) -> gpui::Div {
    let wide = if k.len() > 1 { 74. } else { 50. };
    div()
        .relative()
        .w(px(wide))
        .h(px(56.))
        .child(img(art("tag.png")).absolute().inset_0().size_full().object_fit(ObjectFit::Fill))
        .child(pen(if k.len() > 1 { 24. } else { 34. }).absolute().left_0().right(px(3.)).top(px(if k.len() > 1 { 13. } else { 7. })).text_center().text_color(gpui::rgb(RED)).child(k.to_string()))
}

impl Render for CinemaPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = window.viewport_size();
        self.cursor(self.open && !self.pointer && self.menu.is_none() && window.is_window_active());
        // the doors' dark fades off the lobby once it's drawn
        let since = self.opened.elapsed().as_secs_f32();
        let cover = if !self.open { 1. } else { (1. - since / 0.7).clamp(0., 1.) };
        if self.open && cover > 0. {
            window.request_animation_frame();
        }
        let (w, h) = (f32::from(view.width).max(1.), f32::from(view.height).max(1.));
        let line = self.line.as_ref().filter(|(_, at, d)| self.menu.is_none() && at.elapsed().as_secs_f32() < *d).map(|l| l.0.clone());
        let note = self.note.as_ref().filter(|(_, at)| at.elapsed().as_secs_f32() < 1.6).map(|n| n.0.clone());
        if note.is_some() {
            window.request_animation_frame();
        }
        let hint = self.hint.clone().filter(|_| self.menu.is_none() && self.open);
        let key = if self.pad { "A" } else { "E" };
        if let Some(p) = self.menu {
            self.was = p;
        }
        // the card's slapped on, and pulled off again
        let on = spring::to("cinema-menu", self.menu.is_some() as u8 as f32, if self.menu.is_some() { 0.34 } else { 0.22 }, if self.menu.is_some() { 0.74 } else { 1. });
        let menu = (on > 0.01 || self.menu.is_some()).then(|| self.menu_view(self.was, on, (w, h), cx));
        div()
            .id("cinema")
            .absolute()
            .inset_0()
            .overflow_hidden()
            .on_mouse_move(cx.listener(move |p, e: &gpui::MouseMoveEvent, _, _| {
                if p.pointer {
                    let at = (f32::from(e.position.x) / w * 2. - 1., 1. - f32::from(e.position.y) / h * 2.);
                    p.press(|h| h.point = Some(at));
                }
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(|p, _, _, _| {
                if p.menu.is_none() {
                    let point = p.pointer;
                    p.press(|h| if point { (h.click, h.down) = (true, true) } else { h.tap = true });
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|p, _, _, _| p.press(|h| h.down = false)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|p, _, _, _| p.press(|h| h.down = false)))
            .on_mouse_down(MouseButton::Right, cx.listener(|p, _, _, _| p.press(|h| h.eat = true)))
            .children(line.map(|s| {
                div().absolute().left_0().right_0().bottom(px(h * 0.20)).flex().justify_center().child(shadowed(s, 31.))
            }))
            // where he's looking, when there's something there to do
            .when(hint.is_some() && !self.pointer && !self.sat, |d| {
                d.child(div().absolute().inset_0().flex().items_center().justify_center().child(div().size(px(5.)).rounded_full().bg(gpui::rgb(CREAM)).opacity(0.75)))
            })
            .children(hint.map(|t| {
                div().absolute().left_0().right_0().bottom(px(h * 0.105)).flex().justify_center().child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(tag(key))
                        .child(shadowed(t, 32.)),
                )
            }))
            .children(note.map(|n| div().absolute().left_0().right_0().top(px(h * 0.12)).flex().justify_center().child(shadowed(n, 30.))))
            .when(self.skip && self.menu.is_none(), |d| {
                d.child(
                    div()
                        .id("cinema-skip")
                        .absolute()
                        .right(px(34.))
                        .bottom(px(28.))
                        .flex()
                        .items_center()
                        .gap(px(9.))
                        .child(tag(if self.pad { "Y" } else { "space" }))
                        .child(shadowed("skip to the film".into(), 26.)),
                )
            })
            .children(menu)
            .when(cover > 0., |d| d.child(div().absolute().inset_0().opacity(cover).child(self.doors())))
    }
}

/// words over the room: a soft dark edge, so they read on anything
fn shadowed(s: String, size: f32) -> gpui::Div {
    let s = SharedString::from(s);
    let back = |x: f32, y: f32, a: f32| pen(size).absolute().left(px(x)).top(px(y)).whitespace_nowrap().text_color(theme::black(a)).child(s.clone());
    div().relative().whitespace_nowrap().child(back(0., size * 0.09, 0.42)).child(back(size * 0.05, size * 0.05, 0.42)).child(pen(size).relative().text_color(gpui::rgb(CREAM)).child(s.clone()))
}

/// the card the menu's written on: how wide for how high, and where on it there's room to write
const CARD: f32 = 1356. / 1387.;

impl CinemaPage {
    fn menu_view(&mut self, panel: Panel, on: f32, (w, h): (f32, f32), cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let items = self.items(panel, cx);
        let pick = self.pick.min(items.len().saturating_sub(1));
        let title = match panel {
            Panel::Main => self.film.and_then(|i| self.films.get(i)).map_or("The Theatre".to_string(), |m| m.name.clone()),
            Panel::Subs => "subtitles".into(),
            Panel::Sound => "language".into(),
        };
        let left = {
            let pb = playback::get(cx);
            let s = &pb.read(cx).state;
            let m = ((s.duration - s.pos) / 60.).ceil() as i64;
            (self.rolling && panel == Panel::Main && s.duration > 0.).then(|| if m == 1 { "a minute left".to_string() } else { format!("{m} minutes left") })
        };
        // everything on it goes by how big the card is
        let ch = (h * 0.90).min(900.).min(w * 0.80 / CARD);
        let k = ch / 900.;
        let row = 58. * k;
        let fits = 8;
        let from = pick.saturating_sub(fits - 1).min(items.len().saturating_sub(fits));
        let more = items.len() > from + fits;
        let small = 1. - on.clamp(0., 1.);
        div()
            .id("cinema-menu")
            .absolute()
            .inset_0()
            .occlude()
            .bg(gpui::linear_gradient(90., gpui::linear_color_stop(theme::black(0.62 * on.clamp(0., 1.)), 0.), gpui::linear_color_stop(theme::black(0.30 * on.clamp(0., 1.)), 1.)))
            .child(
                div()
                    .absolute()
                    .left(px(w * 0.055 - 90. * (1. - on)))
                    .top(px((h - ch) / 2. + 14. * (1. - on)))
                    .w(px(ch * CARD))
                    .h(px(ch))
                    .opacity(1. - small * small)
                    .child(img(art("card.webp")).absolute().inset_0().size_full().object_fit(ObjectFit::Fill))
                    .child(
                        div()
                            .absolute()
                            .left(px(176. * k))
                            .right(px(170. * k))
                            .top(px(186. * k))
                            .flex()
                            .flex_col()
                            .items_start()
                            .child(pen(if title.chars().count() > 22 { 52. } else { 70. } * k).text_color(gpui::rgb(INK)).line_clamp(2).child(title))
                            .child(pen(30. * k).h(px(if left.is_some() { 40. } else { 6. } * k)).mt(px(2. * k)).text_color(gpui::rgb(RED)).children(left))
                            .child(div().h(px(12. * k)))
                            .children(items.into_iter().enumerate().skip(from).take(fits).map(|(i, (name, c, ticked))| {
                                let key = format!("cinema-item-{i}");
                                let p = spring::to(&key, (i == pick) as u8 as f32, 0.20, 0.86);
                                let draw = spring::to(&format!("{key}-line"), (i == pick) as u8 as f32, 0.26, 1.);
                                div()
                                    .id(("cinema-item", i))
                                    .flex()
                                    .items_center()
                                    .w_full()
                                    .h(px(row))
                                    .cursor_pointer()
                                    .on_mouse_move(cx.listener(move |p, _, _, cx| {
                                        if p.pick != i {
                                            p.pick = i;
                                            cx.notify();
                                        }
                                    }))
                                    .on_mouse_down(MouseButton::Left, cx.listener(move |p, _, _, cx| {
                                        cx.stop_propagation();
                                        p.choose(c, cx);
                                    }))
                                    .child(
                                        div()
                                            .relative()
                                            .max_w_full()
                                            .top(px(-3. * k * p))
                                            .child(pen(40. * k).whitespace_nowrap().text_ellipsis().text_color(gpui::rgb(if i == pick { RED } else { INK })).child(name))
                                            // underlined as it's picked
                                            .when(draw > 0.02, |d| {
                                                d.child(div().absolute().left(px(-4. * k)).bottom(px(-11. * k)).h(px(17. * k)).w(gpui::relative(draw.clamp(0., 1.) * 1.03)).child(img(art("line.png")).size_full().object_fit(ObjectFit::Fill)))
                                            }),
                                    )
                                    .children(ticked.then(|| img(art("tick.png")).ml(px(14. * k)).w(px(36. * k)).h(px(32. * k)).flex_none()))
                            }))
                            .children(more.then(|| pen(30. * k).text_color(gpui::rgb(INK)).child("..."))),
                    )
                    // how to get about, small, at the foot
                    .children((panel == Panel::Main).then(|| {
                        let words = if self.pad { "A does things and jumps, X eats, trigger runs" } else { "W A S D to walk, shift to run, space to jump, F for popcorn" };
                        pen(25. * k).absolute().left(px(178. * k)).right(px(170. * k)).bottom(px(150. * k)).text_color(gpui::rgb(INK)).opacity(0.72).child(words)
                    })),
            )
    }
}

// ── what's on

type List = &'static [(&'static str, &'static str)];
const TENS: List = &[("tt2582802", "Whiplash"), ("tt1392190", "Mad Max: Fury Road"), ("tt1375666", "Inception"), ("tt1285016", "The Social Network"), ("tt0780504", "Drive"), ("tt1392214", "Prisoners"), ("tt1798709", "Her"), ("tt2267998", "Gone Girl"), ("tt2872718", "Nightcrawler"), ("tt0470752", "Ex Machina"), ("tt3783958", "La La Land"), ("tt2543164", "Arrival"), ("tt1856101", "Blade Runner 2049"), ("tt5052448", "Get Out"), ("tt6751668", "Parasite"), ("tt2278388", "The Grand Budapest Hotel"), ("tt0947798", "Black Swan"), ("tt1130884", "Shutter Island"), ("tt3890160", "Baby Driver"), ("tt8946378", "Knives Out"), ("tt3799694", "The Nice Guys"), ("tt3397884", "Sicario"), ("tt1631867", "Edge of Tomorrow")];
const GEMS: List = &[("tt2866360", "Coherence"), ("tt0460791", "The Fall"), ("tt3544112", "Sing Street"), ("tt6499752", "Upgrade"), ("tt2397535", "Predestination"), ("tt0756683", "The Man from Earth"), ("tt1182345", "Moon"), ("tt0780536", "In Bruges"), ("tt4698684", "Hunt for the Wilderpeople"), ("tt4302938", "Kubo and the Two Strings"), ("tt2370248", "Short Term 12"), ("tt7242142", "Blindspotting"), ("tt6803046", "The Vast of Night"), ("tt1478964", "Attack the Block"), ("tt1187064", "Triangle"), ("tt2980592", "The Guest"), ("tt0480669", "Timecrimes"), ("tt2692904", "Locke"), ("tt9484998", "Palm Springs"), ("tt3416742", "What We Do in the Shadows")];
const XMAS: List = &[("tt4729430", "Klaus"), ("tt0099785", "Home Alone"), ("tt0095016", "Die Hard"), ("tt0319343", "Elf"), ("tt0038650", "It's a Wonderful Life"), ("tt0107688", "The Nightmare Before Christmas"), ("tt0087363", "Gremlins"), ("tt0104431", "Home Alone 2"), ("tt1430607", "Arthur Christmas"), ("tt0338348", "The Polar Express"), ("tt0103776", "Batman Returns"), ("tt12003946", "Violent Night"), ("tt0097958", "Christmas Vacation"), ("tt0099487", "Edward Scissorhands"), ("tt0388473", "Tokyo Godfathers"), ("tt0104940", "The Muppet Christmas Carol")];
const HORROR: List = &[("tt0084787", "The Thing"), ("tt0078748", "Alien"), ("tt0081505", "The Shining"), ("tt7784604", "Hereditary"), ("tt0117571", "Scream"), ("tt1457767", "The Conjuring"), ("tt0077651", "Halloween"), ("tt0087800", "A Nightmare on Elm Street"), ("tt3235888", "It Follows"), ("tt15791034", "Barbarian"), ("tt0435625", "The Descent"), ("tt10638522", "Talk to Me"), ("tt15474916", "Smile"), ("tt0298130", "The Ring"), ("tt5700672", "Train to Busan")];
const ANIME: List = &[("tt0156887", "Perfect Blue"), ("tt0094625", "Akira"), ("tt5311514", "Your Name"), ("tt0245429", "Spirited Away"), ("tt0119698", "Princess Mononoke"), ("tt0347149", "Howl's Moving Castle"), ("tt0113568", "Ghost in the Shell"), ("tt0851578", "Paprika"), ("tt5323662", "A Silent Voice"), ("tt9426210", "Weathering with You"), ("tt16428256", "Suzume"), ("tt1483797", "Redline"), ("tt2140203", "Wolf Children")];
const NINETIES: List = &[("tt0113277", "Heat"), ("tt0110912", "Pulp Fiction"), ("tt0133093", "The Matrix"), ("tt0107290", "Jurassic Park"), ("tt0103064", "Terminator 2"), ("tt0137523", "Fight Club"), ("tt0114369", "Se7en"), ("tt0102685", "Point Break"), ("tt0118715", "The Big Lebowski"), ("tt0119654", "Men in Black"), ("tt0111257", "Speed"), ("tt0120382", "The Truman Show"), ("tt0119094", "Face/Off"), ("tt0117705", "Space Jam"), ("tt0113497", "Jumanji"), ("tt0120616", "The Mummy"), ("tt0119116", "The Fifth Element")];
const LATE: List = &[("tt0780504", "Drive"), ("tt2872718", "Nightcrawler"), ("tt0075314", "Taxi Driver"), ("tt0369339", "Collateral"), ("tt0083658", "Blade Runner"), ("tt0088680", "After Hours"), ("tt0335266", "Lost in Translation"), ("tt5726616", "Good Time"), ("tt5727208", "Uncut Gems"), ("tt0166924", "Mulholland Drive"), ("tt2911666", "John Wick"), ("tt0109424", "Chungking Express")];
const LONG: List = &[("tt0816692", "Interstellar"), ("tt0120737", "The Fellowship of the Ring"), ("tt0167260", "The Return of the King"), ("tt0468569", "The Dark Knight"), ("tt0172495", "Gladiator"), ("tt1160419", "Dune"), ("tt15239678", "Dune: Part Two"), ("tt15398776", "Oppenheimer"), ("tt0068646", "The Godfather"), ("tt0120338", "Titanic"), ("tt0499549", "Avatar")];
const SUMMER: List = &[("tt0073195", "Jaws"), ("tt0089218", "The Goonies"), ("tt0092005", "Stand by Me"), ("tt0088763", "Back to the Future"), ("tt0083866", "E.T."), ("tt1727388", "The Way Way Back"), ("tt1748122", "Moonrise Kingdom"), ("tt2788732", "Call Me by Your Name")];
const DATES: List = &[("tt3783958", "La La Land"), ("tt0112471", "Before Sunrise"), ("tt2194499", "About Time"), ("tt0125439", "Notting Hill"), ("tt0098635", "When Harry Met Sally"), ("tt0147800", "10 Things I Hate About You"), ("tt1570728", "Crazy, Stupid, Love"), ("tt0211915", "Amélie"), ("tt0414387", "Pride & Prejudice")];

/// letters and numbers only: "Se7en" and "Se7en (1995)" are the same film
fn plain(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

fn minutes(v: &Option<Value>) -> u32 {
    let s = match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => return 110,
    };
    // "1h 47min", "107 min", "107"
    let n: Vec<u32> = s.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse().ok()).collect();
    match n[..] {
        [h, m, ..] if s.contains('h') => h * 60 + m,
        [h] if s.contains('h') => h * 60,
        [m, ..] => m,
        _ => 110,
    }
}

/// Three films out of a list, a different three every day, each looked up (and checked it's the right one)
async fn three(list: List, day: u64, not: &[String]) -> Vec<Meta> {
    let mut l: Vec<_> = list.to_vec();
    fastrand_shuffle(&mut l, day);
    let mut o = vec![];
    for chunk in l.chunks(4) {
        let got = futures::future::join_all(chunk.iter().map(|(id, name)| async move {
            let v = api::call::<Value>("meta_get", json!({ "kind": "movie", "id": id, "hint": Value::Null })).await.ok()?;
            let m: Meta = serde_json::from_value(v).ok()?;
            let (a, b) = (plain(&m.name), plain(name));
            (a.contains(&b) || b.contains(&a)).then_some(m).filter(|m| m.poster.is_some())
        }))
        .await;
        for m in got.into_iter().flatten() {
            if o.len() < 3 && !not.contains(&m.id) {
                o.push(m);
            }
        }
        if o.len() >= 3 {
            break;
        }
    }
    o
}

fn fastrand_shuffle<T>(v: &mut [T], seed: u64) {
    use rand::{SeedableRng, seq::SliceRandom};
    v.shuffle(&mut rand::rngs::StdRng::seed_from_u64(seed));
}

/// What people are watching right now, properly out at home: never a camera copy.
async fn just_out(year: i32) -> Vec<Meta> {
    let mut l = api::call::<Vec<Meta>>("hero_items", json!({})).await.unwrap_or_default();
    let cats = api::call::<Vec<Value>>("catalogs_list", json!({})).await.unwrap_or_default();
    if let Some(c) = cats.iter().find(|c| c["type"] == "movie") {
        l.extend(api::call::<Vec<Meta>>("catalog_fetch", json!({ "catalog": c, "extra": {} })).await.unwrap_or_default());
    }
    let mut seen = std::collections::HashSet::new();
    l.retain(|m| m.kind == "movie" && m.poster.is_some() && m.year().and_then(|y| y.parse::<i32>().ok()).is_some_and(|y| y >= year - 1) && seen.insert(m.id.clone()));
    let mut o: Vec<Meta> = vec![];
    for chunk in l.chunks(5).take(6) {
        let ok = futures::future::join_all(chunk.iter().map(|m| async move {
            let v = api::call::<Value>("meta_enrich", json!({ "kind": "movie", "id": m.id })).await.ok()?;
            (v["unreleased"].as_bool() == Some(false)).then(|| m.clone())
        }))
        .await;
        o.extend(ok.into_iter().flatten());
        if o.len() >= 3 {
            break;
        }
    }
    o.truncate(3);
    o
}

/// a ticket for a film you left before the end
#[derive(serde::Serialize, serde::Deserialize)]
struct Kept {
    n: usize,
    film: Meta,
    seat: (usize, usize),
    /// where it had got to, in seconds (0: it hadn't begun)
    pos: f64,
    at: i64,
}
impl Kept {
    /// (used once, and no good after half a day)
    fn take() -> Option<Self> {
        let db = &couch::state::get().core.db;
        let k = db.get::<Self>("cinema_ticket");
        let _ = db.del("cinema_ticket");
        k.filter(|k| chrono::Local::now().timestamp() - k.at < 12 * 3600)
    }
}

/// Tonight's four screens. The special and the season change with the date, like a real local cinema.
async fn tonight() -> (Programme, Vec<Meta>) {
    use chrono::{Datelike, Timelike};
    let now = chrono::Local::now();
    let day = now.year() as u64 * 400 + now.ordinal() as u64;
    let special = match now.weekday() {
        chrono::Weekday::Wed => ("90s rental shelf", "be kind, rewind", NINETIES),
        chrono::Weekday::Fri => ("horror night", "lights stay off", HORROR),
        chrono::Weekday::Sat => ("after midnight", "for the sleepless", LATE),
        chrono::Weekday::Sun => ("anime sunday", "all day", ANIME),
        _ => ("2010s classics", "every night", TENS),
    };
    let season = match now.month() {
        12 => ("xmas nights", "all december", XMAS),
        10 if special.0 != "horror night" => ("october frights", "all month", HORROR),
        2 => ("date night", "bring someone", DATES),
        6..=8 => ("summer nights", "all summer", SUMMER),
        _ => ("the long sit", "go before it starts", LONG),
    };
    let new = just_out(now.year()).await;
    let ids = |l: &[Meta]| l.iter().map(|m| m.id.clone()).collect::<Vec<_>>();
    let had = ids(&new);
    let (a, b, c) = futures::join!(three(special.2, day, &had), three(GEMS, day + 7, &had), three(season.2, day + 13, &had));
    // (nothing new to be had: that screen shows another of the classics)
    let first = if new.len() == 3 { ("just out", "no camera copies", new) } else { ("2010s classics", "every night", three(TENS, day + 21, &ids(&a)).await) };
    #[cfg(feature = "trial")]
    let first = if couch::trial::membership(&couch::state::get().core).await == "member" {
        first
    } else {
        // (nobody's signed in: the open films can still be watched)
        ("open films", "for everyone", three(&[("tt1254207", "Big Buck Bunny"), ("tt1727587", "Sintel"), ("tt2285752", "Tears of Steel")], 1, &[]).await)
    };
    let mut films = vec![];
    let mut screens = vec![];
    for (name, note, l) in [first, (special.0, special.1, a), ("hidden gems", "staff picks", b), (season.0, season.1, c)] {
        if l.len() < 3 {
            continue;
        }
        screens.push(Screen { name: name.into(), note: note.into(), films: l.iter().map(|m| Showing { id: m.id.clone(), title: m.name.clone(), length: minutes(&m.runtime), ..Default::default() }).collect() });
        films.extend(l);
    }
    let p = Programme { screens, foot: "horror night fri  ·  after midnight sat  ·  anime sunday  ·  90s rental shelf wed".into(), day: now.format("%a %-d %b").to_string().to_lowercase(), now: 0 };
    (p.timed(now.hour() * 60 + now.minute()), films)
}
