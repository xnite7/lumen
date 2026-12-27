//! The Theatre: a cinema you walk into. The building, the walking about and the picture on the screen are
//! desktop/cinema's (its own thread, its own window under this one); this page is what's laid over it
//! (what E would do, the menu), what's on tonight, and couch's player underneath it all.
use crate::api::{self, Meta};
use crate::theatre::{self, Company, Fix};
use crate::together::{self, To};
use crate::{playback, theme};
use cinema::run::{Cinema, News, Setup, Tell, Window as Under};
use cinema::show::{Programme, Screen, Showing};
use cinema::pals::Word;
use cinema::stubs::Stub;
use cinema::visit::{Film, House, Likes, Told};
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
    /// how they like it, and what all the keys do
    Settings,
    Keys,
    /// friends who aren't here yet
    Ask,
}

pub struct CinemaPage {
    hall: Option<Cinema>,
    step: f32,
    open: bool,
    hint: Option<String>,
    line: Option<(String, Instant, f32)>,
    skip: bool,
    pointer: bool,
    /// up at the machine by the doors, or the board
    stepped: bool,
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
    sent: Option<(bool, bool, bool, bool, i32)>,
    rolling: bool,
    /// couch's player draws in here now
    screen: bool,
    opened: Instant,
    quality: u8,
    hidden: bool,
    note: Option<(String, Instant)>,
    /// at the craft table, dressing him
    dressing: bool,
    /// friends in the building, and what's on as they have it
    company: Company,
    programme: Programme,
    /// where the film was to be picked up from
    from: f64,
    /// friends to ask along: who they are, their name, and whether they've been asked (None: still looking)
    friends: Option<Vec<(String, String, bool)>>,
    /// something to say to them, while it's being typed
    words: Option<String>,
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
        Self { hall: None, step: 0., open: false, hint: None, line: None, skip: false, pointer: true, stepped: false, seated: false, sat: false, pad: false, menu: None, was: Panel::Main, pick: 0, error: None, films: vec![], film: None, seat: None, sent: None, rolling: false, screen: false, opened: Instant::now(), quality, hidden: false, note: None, dressing: false, company: Company { cost: 1.0, rate: 1., ..Default::default() }, programme: Programme::default(), from: 0., friends: None, words: None }
    }

    /// Open up: tonight's films, then the doors.
    pub fn enter(&mut self, cx: &mut Context<Self>) {
        if self.hall.is_some() {
            return;
        }
        *self = Self::new(cx);
        INSIDE.store(true, std::sync::atomic::Ordering::Relaxed);
        // (what's laid over the room, looked at without the room: a computer that can't open it)
        if crate::trial::ON && std::env::var("COUCH_CINEMA_CRAWL").is_ok_and(|v| v.starts_with("menu")) {
            (self.open, self.pointer, self.hint, self.skip) = (true, false, Some("take a popcorn".into()), true);
            self.line = Some(("screen 2, row C, seat 3".into(), Instant::now(), 600.));
            self.look_up(cx);
            self.menu = Some(match std::env::var("COUCH_CINEMA_CRAWL").as_deref() { Ok("menu:keys") => Panel::Keys, Ok("menu:ask") => Panel::Ask, Ok("menu:settings") => Panel::Settings, _ => Panel::Main });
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
        self.programme = programme.clone();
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
            xmas: crate::season::christmas(),
            likes: likes(),
            bests: my_best().map(|n| vec![("you".into(), n, true)]).unwrap_or_default(),
            stubs: stubs(),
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
        self.posters(None, cx);
        self.connect(cx);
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
    fn posters(&self, only: Option<Vec<usize>>, cx: &mut Context<Self>) {
        let list: Vec<(usize, String)> = self.films.iter().enumerate().filter(|(i, _)| only.as_ref().is_none_or(|o| o.contains(i))).filter_map(|(i, m)| m.poster.clone().map(|p| (i, api::sized(&p, "w780")))).collect();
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
                    // (nobody's dressed him yet: it opens at the table, and how to get about can wait)
                    if couch::state::get().core.db.get::<String>("cinema_wear").is_some() {
                        self.ropes(cx);
                    }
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
                News::Dressing(on) => {
                    self.dressing = on;
                    if !on {
                        self.ropes(cx);
                    }
                }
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
                    // (another film: friends at the last one go on without you)
                    if self.film.is_some() {
                        self.company.send(json!({ "k": "out" }));
                    }
                    self.company.show = None;
                    self.seat = None;
                    self.book(i, 0., cx);
                }
                News::Seat(r, s) => {
                    self.seat = Some((r, s));
                    self.ticket();
                }
                News::Me(s) => self.moved(s),
                News::Lights(ago) => self.company.send(json!({ "k": "go", "to": "show", "pos": ago })),
                News::Want => self.company.send(json!({ "k": "go", "to": "film", "pos": self.from })),
                News::Roll => {
                    self.rolling = true;
                    self.pin();
                    // (the Windows test: an addon's subtitles, three with only its name in them, which shouldn't be on the list)
                    if let (true, Ok(at)) = (crate::trial::ON, std::env::var("COUCH_TEST_SUBS")) {
                        let player = couch::state::get().player.clone();
                        if let Some(s) = player.session() {
                            let l = ["fake-1", "fake-2", "arabic", "fake-3", "real"].map(|f| json!({ "url": format!("{at}/{f}.srt"), "lang": if f == "arabic" { "ara" } else { "eng" }, "addon": "OpenSubtitles v3+" }));
                            couch::rt::spawn(async move { player.add_subtitles(l.to_vec(), s.id).await });
                        }
                    }
                    self.company.seek_at = None;
                    self.company.rate = 1.;
                    // (friends are already so far into it: straight to where they are)
                    let at = self.clock().filter(|_| self.company.with() > 0);
                    let cost = self.company.cost;
                    playback::get(cx).update(cx, |p, _| {
                        if let Some(at) = at.filter(|a| (a - p.state.pos).abs() > 1.5) {
                            p.cmd("seek", json!({ "to": at + cost }));
                        }
                        p.cmd("pause", json!({ "value": false }))
                    });
                    if at.is_some() {
                        self.company.seek_at = Some(Instant::now());
                    }
                    self.pass_on(cx);
                }
                News::Stop => {
                    self.keep(cx);
                    self.rolling = false;
                    self.company.send(json!({ "k": "out" }));
                    self.company.show = None;
                    self.company.able = false;
                    self.tell(Tell::House(House::default(), vec![]));
                    (self.film, self.seat) = (None, None);
                    playback::get(cx).update(cx, |p, cx| if p.open { p.close(cx) });
                }
                News::Busy(on) => self.stepped = on,
                News::Score(n) => {
                    if my_best().is_none_or(|b| n > b) {
                        let _ = couch::state::get().core.db.set("cinema_kernel", &n);
                    }
                    self.company.send(json!({ "k": "score", "n": n }));
                }
                News::Snap(w, h, b) => self.snap(w, h, b, cx),
                News::Closed => self.closed(cx),
            }
        }
        cx.notify();
    }

    /// a ticket's printing: find the film now, so it's ready by the time you've sat down
    fn book(&mut self, i: usize, from: f64, cx: &mut Context<Self>) {
        let Some(m) = self.films.get(i).cloned() else { return };
        self.film = Some(i);
        self.from = from;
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
        let s = (p.open && !p.loading && p.error.is_empty() && p.state.duration > 0., !p.error.is_empty(), self.rolling && p.state.paused, self.rolling && p.state.ended, if p.state.dh > 0. { (p.state.dw / p.state.dh * 200.).round() as i32 } else { 0 });
        if self.sent != Some(s) {
            self.sent = Some(s);
            if std::mem::replace(&mut self.company.able, s.0) != s.0 && self.seat.is_some() {
                self.company.send(json!({ "k": "able", "on": s.0 }));
            }
            self.tell(Tell::Film(Film { ready: s.0, failed: s.1, paused: s.2, ended: s.3, shape: s.4 as f32 / 200. }));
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
        self.words = None;
        self.company = Company { cost: 1., rate: 1., ..Default::default() };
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
        // (with friends in there it all goes on round you, film and all)
        if !self.company.live() || self.company.people.is_empty() || !on {
            self.tell(Tell::Hold(on));
        } else {
            self.tell(Tell::Type(true));
        }
        if !on {
            self.tell(Tell::Type(false));
        }
        if self.rolling && self.company.with() == 0 {
            self.pause(on, cx);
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
    pub fn typed(&mut self, t: &str) {
        if t.chars().any(char::is_control) || self.menu.is_some() {
            return;
        }
        if let Some(w) = &mut self.words {
            if w.chars().count() < 80 {
                w.push_str(t);
            }
        } else if self.dressing {
            self.press(|h| h.typed.push_str(t));
        }
    }
    /// can the walkie-talkie be used just now (V's a letter while they're typing)
    pub fn talks(&self) -> bool {
        self.words.is_none() && !self.dressing && !self.company.people.is_empty()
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
                "left" | "right" => {
                    if let Some((_, Choice::Turn(d), _)) = self.items(panel, cx).into_iter().nth(self.pick) {
                        self.turn(d, if k == "left" { -1 } else { 1 }, false);
                    }
                }
                "enter" | "space" => {
                    if let Some(i) = self.items(panel, cx).into_iter().nth(self.pick) {
                        return self.choose(i.1, cx);
                    }
                }
                _ => {}
            }
            return cx.notify();
        }
        // something to say: letters come in by `typed`
        if self.words.is_some() {
            match k {
                "escape" => self.words = None,
                "backspace" => {
                    self.words.as_mut().map(String::pop);
                }
                "enter" if !held => {
                    let w = self.words.take().unwrap_or_default().trim().to_string();
                    if !w.is_empty() {
                        self.company.send(json!({ "k": "say", "t": w }));
                        self.note = Some((format!("you: {w}"), Instant::now()));
                    }
                }
                _ => {}
            }
            if self.words.is_none() {
                self.tell(Tell::Type(false));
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
            "q" => self.press(|h| h.wave = true),
            "g" => self.press(|h| h.toss = true),
            "x" => self.press(|h| h.dance = true),
            "c" => self.press(|h| h.clap = true),
            "t" if !self.company.people.is_empty() && !self.pointer => {
                // (the T that opened it isn't the first letter)
                self.words = Some(String::new());
                self.tell(Tell::Type(true));
                cx.notify();
            }
            "escape" if self.pointer || self.stepped => self.press(|h| h.back = true),
            "p" => self.press(|h| h.snap = true),
            "escape" => self.toggle(cx),
            "space" if self.skip => self.press(|h| h.skip = true),
            "space" if !self.sat => self.press(|h| h.jump = true),
            "space" if self.rolling => {
                let pb = playback::get(cx);
                let paused = pb.read(cx).state.paused;
                self.pause(!paused, cx);
            }
            // back and forward are only for when you're sat down: on your feet they turn you round
            "j" | "l" if self.rolling && self.company.with() > 0 => {
                self.note = Some(("it's on for everyone, no skipping about".into(), Instant::now()));
                cx.notify();
            }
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
                if self.rolling && self.company.with() > 0 {
                    let paused = playback::get(cx).read(cx).state.paused;
                    v.push((if paused { "play it again, for everyone" } else { "pause it for everyone" }.into(), Choice::Pause, false));
                }
                if self.company.live() {
                    v.push(("ask a friend along".into(), Choice::Open(Panel::Ask), false));
                }
                v.push(("what he's wearing".into(), Choice::Dress, false));
                v.push(("settings".into(), Choice::Open(Panel::Settings), false));
                v.push(("what the keys do".into(), Choice::Open(Panel::Keys), false));
                v.push(("leave the cinema".into(), Choice::Leave, false));
                v
            }
            Panel::Keys => vec![("back".into(), Choice::Open(Panel::Main), false)],
            Panel::Ask => {
                let mut v: Vec<(String, Choice, bool)> = match &self.friends {
                    None => vec![("seeing who's about".into(), Choice::Words, false)],
                    Some(f) => f.iter().enumerate().filter(|(_, f)| !self.company.people.contains_key(&f.0)).map(|(i, f)| (f.1.clone(), Choice::Ask(i), f.2)).collect(),
                };
                if v.is_empty() {
                    v.push(("nobody to ask yet".into(), Choice::Words, false));
                }
                v.push(("back".into(), Choice::Open(Panel::Main), false));
                v
            }
            Panel::Settings => {
                let l = likes();
                let mut v = vec![(format!("picture: {}", ["light", "normal", "best"][self.quality as usize]), Choice::Quality, false)];
                v.push((format!("sounds in here: {}", if l.sounds == 0 { "off".into() } else { format!("{} of 10", l.sounds) }), Choice::Turn(Dial::Sounds), false));
                v.push((format!("mouse speed: {} of 9", l.mouse), Choice::Turn(Dial::Mouse), false));
                v.push((format!("flip up and down: {}", if l.flip { "yes" } else { "no" }), Choice::Flip, false));
                v.push((format!("how much you see: {}", ["less", "normal", "more"][l.wide as usize]), Choice::Turn(Dial::Wide), false));
                v.push((format!("head bobs as you walk: {}", if l.bob { "yes" } else { "no" }), Choice::Bob, false));
                let ads = couch::state::get().core.db.get::<bool>("cinema_ads").unwrap_or(true);
                if has_ads() {
                    v.push((if ads { "ads before the film: on" } else { "ads before the film: off" }.into(), Choice::Ads, false));
                }
                v.push((if friendly() { "friends can find you: on" } else { "friends can find you: off" }.into(), Choice::Friends, false));
                v.push(("back".into(), Choice::Open(Panel::Main), false));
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
                // (the same names the player gives them: "English 1", "English 2", "Arabic")
                let these: Vec<Value> = tracks.iter().filter(|t| track(t, kind)).take(24).cloned().collect();
                for (t, name) in super::player::named(&these) {
                    v.push((if name.is_empty() { format!("track {}", t["id"]) } else { name }, Choice::Track(if panel == Panel::Subs { "sub" } else { "audio" }, t["id"].as_i64()), t["selected"] == true));
                }
                v
            }
        }
    }

    /// up one or down one (`round`: past the top it starts again, for whoever's clicking)
    fn turn(&mut self, d: Dial, by: i8, round: bool) {
        let mut l = likes();
        let (v, low, top) = match d {
            Dial::Mouse => (&mut l.mouse, 1, 9),
            Dial::Wide => (&mut l.wide, 0, 2),
            Dial::Sounds => (&mut l.sounds, 0, 10),
        };
        let to = *v as i8 + by;
        *v = if round && to > top { low } else { to.clamp(low, top) } as u8;
        self.like(l);
    }
    fn like(&mut self, l: Likes) {
        let _ = couch::state::get().core.db.set("cinema_likes", &vec![l.mouse, l.flip as u8, l.wide, l.bob as u8, l.sounds]);
        self.tell(Tell::Likes(l));
    }

    fn choose(&mut self, c: Choice, cx: &mut Context<Self>) {
        match c {
            Choice::Words => {}
            Choice::Turn(d) => self.turn(d, 1, true),
            Choice::Flip => {
                let l = likes();
                self.like(Likes { flip: !l.flip, ..l });
            }
            Choice::Bob => {
                let l = likes();
                self.like(Likes { bob: !l.bob, ..l });
            }
            Choice::Close => return self.toggle(cx),
            Choice::Open(p) => {
                self.menu = Some(p);
                self.pick = 0;
                if p == Panel::Ask {
                    self.look_up(cx);
                }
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
            Choice::Friends => {
                let on = !friendly();
                let _ = couch::state::get().core.db.set("cinema_friends", &on);
                if on {
                    self.connect(cx);
                } else {
                    self.alone();
                }
            }
            Choice::Ask(i) => self.ask(i, cx),
            Choice::Pause => {
                let paused = playback::get(cx).read(cx).state.paused;
                self.pause(!paused, cx);
                return self.toggle(cx);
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
            // (what you'll see from the door, out of focus: it comes into focus, and you're in)
            .child(img(art("door.webp")).absolute().inset_0().size_full().object_fit(ObjectFit::Cover))
            .child(div().absolute().inset_0().bg(gpui::linear_gradient(0., gpui::linear_color_stop(theme::black(0.55), 0.), gpui::linear_color_stop(theme::black(0.), 0.62))))
            .flex()
            .flex_col()
            .justify_end()
            .items_start()
            .px(px(72.))
            .pb(px(72.))
            .gap(px(10.))
            .text_color(gpui::rgb(0xeee0c4))
            .child(div().relative().font_family("Yellowtail").text_size(px(112.)).line_height(px(120.)).child("The Theatre"))
            .children((!list.is_empty() && self.error.is_none()).then(|| pen(27.).relative().text_color(gpui::rgb(0xe2d3b2)).child(format!("tonight: {}", list.join(", ")))))
            .child(pen(24.).relative().text_color(gpui::rgb(0xc9b592)).child(line))
            // a line drawn as it gets there
            .child(div().relative().mt(px(6.)).w(px(320.)).h(px(18.)).child(img(art("line.png")).h_full().w(gpui::relative(self.step.clamp(0.02, 1.))).object_fit(ObjectFit::Fill)))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Choice {
    Close,
    Open(Panel),
    Quality,
    /// one of the settings that goes up and down: the mouse, how much you see, the sounds
    Turn(Dial),
    Flip,
    Bob,
    /// (nothing to press)
    Words,
    Dress,
    Ads,
    Friends,
    Ask(usize),
    Pause,
    Track(&'static str, Option<i64>),
    Leave,
}

#[derive(Clone, Copy, PartialEq)]
enum Dial {
    Mouse,
    Wide,
    Sounds,
}

/// how they like it in there
fn likes() -> Likes {
    let Some(v) = couch::state::get().core.db.get::<Vec<u8>>("cinema_likes").filter(|v| v.len() == 5) else { return Likes::default() };
    Likes { mouse: v[0].clamp(1, 9), flip: v[1] == 1, wide: v[2].min(2), bob: v[3] == 1, sounds: v[4].min(10) }
}

/// what does what
const KEYS: [(&str, &str); 13] = [
    ("W A S D", "walk, shift to run"), ("space", "jump"), ("E or click", "do what's in front of you"), ("F", "eat"), ("right click", "a closer look"), ("G", "throw popcorn"),
    ("Q", "wave"), ("C", "clap"), ("X", "dance"), ("T", "say something"), ("hold V", "talk"), ("P", "take a photo"), ("J  L", "back or on 10 seconds"),
];
const PAD: [(&str, &str); 11] = [
    ("left stick", "walk"), ("trigger", "run"), ("A", "do things, or jump"), ("X", "eat"), ("left trigger", "a closer look"), ("RB", "throw popcorn"),
    ("LB", "wave"), ("up", "dance"), ("down", "clap"), ("Y", "skip the ads"), ("B", "back"),
];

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

/// how wide the scrap they're writing on may get
fn w_max(letters: usize, most: f32) -> f32 {
    (letters as f32 * 19. + 110.).clamp(300., most)
}

/// do they want friends to find them in here?
fn friendly() -> bool {
    couch::state::get().core.db.get::<bool>("cinema_friends").unwrap_or(true)
}

/// Friends: the line, and what comes and goes on it
impl CinemaPage {
    fn connect(&mut self, cx: &mut Context<Self>) {
        if !friendly() || self.company.line.is_some() || self.hall.is_none() {
            return;
        }
        let (line, mut rx) = together::open_line(To::Theatre);
        self.company.line = Some(line);
        cx.spawn(async move |this, cx| {
            while let Some(d) = rx.next().await {
                if this.update(cx, |p, cx| p.heard(d, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        // the beat: how far everyone's film has got against yours
        cx.spawn(async move |this, cx| loop {
            crate::timer::after(Duration::from_millis(400)).await;
            match this.update(cx, |p, cx| p.company.line.is_some().then(|| p.in_step(cx)).is_some()) {
                Ok(true) => {}
                _ => break,
            }
        })
        .detach();
    }

    /// who could be asked along
    fn look_up(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let r = api::call::<Value>("crew_social", json!({ "method": "GET", "path": "/v1/me/friends", "body": Value::Null })).await.unwrap_or_default();
            let _ = this.update(cx, |p, cx| {
                let asked: Vec<String> = p.friends.take().into_iter().flatten().filter(|f| f.2).map(|f| f.0).collect();
                let l = r["friends"].as_array().into_iter().flatten().filter_map(|f| {
                    let id = f["id"].as_str()?.to_string();
                    let name: String = f["name"].as_str().or(f["handle"].as_str())?.chars().take(22).collect();
                    let was = asked.contains(&id);
                    Some((id, name, was))
                });
                p.friends = Some(l.collect());
                cx.notify();
            });
        })
        .detach();
    }
    /// a ticket on a friend's couch
    fn ask(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(f) = self.friends.as_mut().and_then(|f| f.get_mut(i)).filter(|f| !f.2) else { return };
        f.2 = true;
        let (id, name) = (f.0.clone(), f.1.clone());
        cx.spawn(async move |this, cx| {
            let r = api::call::<Value>("crew_social", json!({ "method": "POST", "path": "/v1/theatre/ask", "body": { "to": id } })).await;
            let _ = this.update(cx, |p, cx| {
                let s = match r {
                    Ok(_) => format!("{name} has a ticket now"),
                    Err(e) => {
                        if let Some(f) = p.friends.as_mut().and_then(|f| f.iter_mut().find(|f| f.0 == id)) {
                            f.2 = false;
                        }
                        e
                    }
                };
                p.line(s, 3., cx);
            });
        })
        .detach();
    }

    /// nobody finds you from here on
    fn alone(&mut self) {
        for id in self.company.people.keys() {
            self.tell(Tell::Pal(Word::Off(id.clone())));
        }
        self.company = Company { cost: 1., rate: 1., ..Default::default() };
        self.tell(Tell::House(House::default(), vec![]));
        theatre::merge(&mut self.programme, &mut self.films, &[], self.film, |n| n.into(), |_| 0);
        self.tell(Tell::Programme(self.programme.clone()));
    }

    /// the line's open (or open again): who you are, and the ticket in your pocket
    fn greet(&mut self, cx: &mut Context<Self>) {
        let db = &couch::state::get().core.db;
        let wear = db.get::<String>("cinema_wear");
        // (their own picture only when it's on the shirt)
        let photo = wear.as_deref().and_then(|w| serde_json::from_str::<Value>(w).ok()).filter(|w| w["print"] == "photo").and_then(|_| small(&std::fs::read(shirt()).ok()?));
        self.company.send(json!({ "k": "hi", "wear": wear, "photo": photo }));
        self.ticket();
        self.company.sent = None;
        let me = self.company.me.clone();
        self.moved(me);
        if self.rolling {
            let pos = playback::get(cx).read(cx).state.pos;
            self.company.send(json!({ "k": "go", "to": "film", "pos": pos }));
        }
    }

    /// the film and the seat you've got
    fn ticket(&mut self) {
        let (Some(n), Some(seat)) = (self.film, self.seat) else { return };
        let Some(m) = self.films.get(n) else { return };
        let runtime = m.runtime.as_ref().map(|r| r.as_str().map_or_else(|| r.to_string(), str::to_string));
        self.company.send(json!({ "k": "t", "n": n, "seat": [seat.0, seat.1], "turn": fastrand_now(), "film": { "id": m.id, "name": m.name, "poster": m.poster, "background": m.background, "runtime": runtime, "year": m.year() } }));
        self.company.send(json!({ "k": "able", "on": self.company.able }));
    }

    /// you've moved: friends hear of it, if there are any
    fn moved(&mut self, s: Vec<f32>) {
        let Some(&room) = s.first() else { return };
        self.company.me = s;
        let c = &mut self.company;
        for (id, (_, at)) in &c.people {
            if let Some((pan, gain)) = theatre::ears(&c.me, at) {
                crate::voice::place(id, pan, gain);
            }
        }
        if c.people.is_empty() && c.sent.is_some_and(|l| l.0 == room) {
            return;
        }
        c.sent = Some((room, Instant::now()));
        c.send(json!({ "k": "m", "s": c.me }));
    }

    /// where the film is for everyone at it, in seconds
    fn clock(&self) -> Option<f64> {
        let s = self.company.show.as_ref().filter(|s| s.st == "film")?;
        Some(s.film_at(self.company.now()?))
    }

    /// pause, or play again: for everyone, if there's anyone
    fn pause(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.company.with() > 0 {
            self.note = Some((if on { "paused for everyone" } else { "and on again" }.into(), Instant::now()));
        }
        playback::get(cx).update(cx, |p, _| p.cmd("pause", json!({ "value": on })));
        self.company.send(json!({ "k": "pause", "on": on }));
        cx.notify();
    }

    /// your film and everyone's: a jump if it's far off, a little faster or slower if it isn't
    fn in_step(&mut self, cx: &mut Context<Self>) {
        if !self.company.live() {
            // (the line's down: you're on your own till it's back)
            if std::mem::take(&mut self.company.housed) {
                self.tell(Tell::House(House::default(), vec![]));
            }
            return;
        }
        if !self.rolling {
            return;
        }
        let s = {
            let p = playback::get(cx).read(cx);
            if p.loading || p.state.duration <= 0. || p.state.ended {
                return;
            }
            p.state.clone()
        };
        if self.company.with() == 0 {
            // on your own: yours is the clock, for whoever comes in later
            if self.company.rate != 1. {
                self.company.rate = 1.;
                playback::get(cx).read(cx).cmd("speed", json!({ "value": 1. }));
            }
            if !s.paused && !s.buffering && self.company.told_at.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
                self.company.told_at = Some(Instant::now());
                self.company.send(json!({ "k": "at", "pos": s.pos }));
            }
            return;
        }
        let (Some(at), Some(held)) = (self.clock(), self.company.show.as_ref().map(|s| s.pa)) else { return };
        if s.paused != held {
            playback::get(cx).read(cx).cmd("pause", json!({ "value": held }));
        }
        // a jump that's still landing: let it, and learn how long they take here
        if let Some(t) = self.company.seek_at {
            let e = t.elapsed();
            if e < Duration::from_secs(10) && (s.buffering || e < Duration::from_millis(800)) {
                return;
            }
            self.company.cost = (self.company.cost * 0.6 + e.as_secs_f64().min(6.) * 0.4).clamp(0.3, 6.);
            self.company.seek_at = None;
        }
        let off = at - s.pos;
        if crate::trial::ON {
            log::info!("theatre: the film's at {at:.2} for everyone, {off:+.2} s off, speed {}", self.company.rate);
        }
        if held {
            if off.abs() > 0.5 {
                self.company.seek_at = Some(Instant::now());
                playback::get(cx).read(cx).cmd("seek", json!({ "to": at }));
            }
            return;
        }
        if s.buffering {
            return;
        }
        let rate = match theatre::fix(off, self.company.rate) {
            Fix::Jump => {
                self.company.seek_at = Some(Instant::now());
                playback::get(cx).read(cx).cmd("seek", json!({ "to": at + self.company.cost }));
                1.
            }
            Fix::Rate(r) => r,
        };
        if (rate - self.company.rate).abs() > 0.004 {
            self.company.rate = rate;
            playback::get(cx).read(cx).cmd("speed", json!({ "value": rate }));
        }
    }

    /// the first time you're standing in there: how to get about
    fn ropes(&mut self, cx: &mut Context<Self>) {
        let db = &couch::state::get().core.db;
        if !db.get::<bool>("cinema_been").unwrap_or(false) && !self.pad {
            let _ = db.set("cinema_been", &true);
            self.line("W A S D to walk, E to do things. Esc has the rest".into(), 7., cx);
        }
    }
    fn line(&mut self, s: String, d: f32, cx: &mut Context<Self>) {
        self.line = Some((s, Instant::now(), d));
        cx.spawn(async move |this, cx| {
            crate::timer::after(Duration::from_secs_f32(d + 0.1)).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
        cx.notify();
    }

    fn heard(&mut self, d: Value, cx: &mut Context<Self>) {
        let who = d["f"].as_str().unwrap_or("").to_string();
        match d["k"].as_str().unwrap_or("") {
            "open" => {
                // (a line that dropped: whoever's still here says so again)
                for id in std::mem::take(&mut self.company.people).into_keys() {
                    self.tell(Tell::Pal(Word::Off(id)));
                }
                self.greet(cx);
            }
            "in" => {
                let p = &d["p"];
                let (Some(id), Some(name)) = (p["id"].as_str(), p["name"].as_str()) else { return };
                let photo = p["photo"].as_str().and_then(big);
                self.tell(Tell::Pal(Word::In { id: id.into(), name: name.into(), wear: p["wear"].as_str().map(Into::into), photo }));
                if self.company.people.insert(id.into(), (name.into(), vec![])).is_none() {
                    let first = !std::mem::replace(&mut self.company.met, true);
                    self.line(if first { format!("{name} is here. Q waves, T says something, hold V to talk") } else { format!("{name} just came in") }, if first { 6.5 } else { 3.6 }, cx);
                    // (they'd like to know where you are)
                    self.company.sent = None;
                    let me = self.company.me.clone();
                    self.moved(me);
                }
            }
            "off" => {
                self.tell(Tell::Pal(Word::Off(who.clone())));
                if let Some((name, _)) = self.company.people.remove(&who) {
                    self.line(format!("{name} has gone home"), 3.6, cx);
                }
            }
            "gone" => self.tell(Tell::Pal(Word::Gone(who))),
            "m" => {
                let s: Vec<f32> = d["s"].as_array().into_iter().flatten().map(|x| x.as_f64().unwrap_or(0.) as f32).collect();
                if let Some(p) = self.company.people.get_mut(&who) {
                    p.1 = s.clone();
                    if let Some((pan, gain)) = theatre::ears(&self.company.me, &s) {
                        crate::voice::place(&who, pan, gain);
                    }
                }
                self.tell(Tell::Pal(Word::At(who, s)));
            }
            "say" => self.tell(Tell::Pal(Word::Say(who, d["t"].as_str().unwrap_or("").into()))),
            "on" => self.whats_on(&d, cx),
            // what somebody you asked along says
            "answer" => {
                let name = d["name"].as_str().unwrap_or("your friend");
                let s = if d["yes"] == true { format!("{name}'s coming") } else { format!("{name} can't make it") };
                if let Some(f) = self.friends.as_mut().and_then(|f| f.iter_mut().find(|f| Some(f.0.as_str()) == d["f"].as_str())) {
                    f.2 = d["yes"] == true;
                }
                self.line(s, 4., cx);
            }
            // best scores on the machine by the doors, as the server has them
            "bests" => {
                let l: Vec<(String, u32, bool)> = d["l"].as_array().into_iter().flatten().map(|b| {
                    let me = b["me"] == true;
                    (if me { "you".into() } else { b["name"].as_str().unwrap_or("a friend").to_string() }, b["n"].as_u64().unwrap_or(0) as u32, me)
                }).collect();
                // (played on another computer, or here with no line: whichever's better)
                let (there, here) = (l.iter().find(|b| b.2).map(|b| b.1), my_best());
                match (there, here) {
                    (Some(t), h) if h.is_none_or(|h| t > h) => {
                        let _ = couch::state::get().core.db.set("cinema_kernel", &t);
                    }
                    (t, Some(h)) if t.is_none_or(|t| h > t) => self.company.send(json!({ "k": "score", "n": h })),
                    _ => {}
                }
                let mut l = l;
                match (l.iter_mut().find(|b| b.2), here) {
                    (Some(b), Some(h)) => b.1 = b.1.max(h),
                    (None, Some(h)) => l.push(("you".into(), h, true)),
                    _ => {}
                }
                self.tell(Tell::Bests(l));
            }
            _ => {}
        }
    }

    /// your showing as it is now, and the ones friends are at
    fn whats_on(&mut self, d: &Value, cx: &mut Context<Self>) {
        let me: Option<theatre::Show> = serde_json::from_value(d["me"].clone()).ok();
        self.company.others = serde_json::from_value(d["list"].clone()).unwrap_or_default();
        // (a ticket torn up since: not yours any more)
        let me = me.filter(|m| self.film.and_then(|i| self.films.get(i)).is_some_and(|f| f.id == m.film.id));
        self.company.show = me.clone();
        if let Some(m) = &me {
            // somebody was quicker to that seat
            if let Some(s) = m.seats.iter().find(|s| s.me).map(|s| s.s).filter(|s| Some(*s) != self.seat && self.seat.is_some()) {
                self.seat = Some(s);
                self.tell(Tell::Seat(s.0, s.1));
                self.line(format!("somebody has that one. you're in {}", cinema::show::seat_name(s)), 5., cx);
            }
        }
        let now = self.company.now().unwrap_or_else(|| d["ts"].as_f64().unwrap_or(0.));
        let house = me.as_ref().map_or(House::default(), |m| House {
            on: true,
            st: match m.st.as_str() { "show" => Told::Show, "film" => Told::Film, _ => Told::Idle },
            since: ((now - m.at) / 1000.).max(0.) as f32,
            turn: m.turn,
            with: m.friends(),
        });
        let theirs = me.iter().flat_map(|m| &m.seats).filter(|s| !s.me).map(|s| s.s).collect();
        self.company.housed = house.on;
        self.tell(Tell::House(house, theirs));
        // and up on the ticket machines
        let people = &self.company.people;
        let shows: Vec<&theatre::Show> = me.iter().chain(&self.company.others).collect();
        let was = chrono::Local::now().timestamp_millis() as f64 - now;
        let clock = |at: f64| {
            use chrono::Timelike;
            chrono::DateTime::from_timestamp_millis((at + was) as i64).map_or(0, |t| { let t = t.with_timezone(&chrono::Local); t.hour() * 60 + t.minute() })
        };
        let new = theatre::merge(&mut self.programme, &mut self.films, &shows, self.film, |id| people.get(id).map_or("a friend".into(), |p| p.0.clone()), clock);
        self.tell(Tell::Programme(self.programme.clone()));
        if !new.is_empty() {
            self.posters(Some(new), cx);
        }
        if self.rolling {
            self.pin();
        }
        self.in_step(cx);
        cx.notify();
    }

    /// this film's stub goes on the board by the doors (and who's at it with you, as they turn up)
    fn pin(&mut self) {
        let (Some(i), Some((r, s))) = (self.film, self.seat) else { return };
        let Some(m) = self.films.get(i) else { return };
        let day = chrono::Local::now().format("%a %-d %b %Y").to_string();
        let names: Vec<String> = self.company.show.iter().flat_map(|s| &s.seats).filter(|s| !s.me).filter_map(|s| self.company.people.get(&s.f)).map(|p| p.0.clone()).collect();
        let mut all = stubs();
        let mut with = names;
        // (the same film the same evening is the same stub)
        if all.first().is_some_and(|f| f.title == m.name && f.day == day) {
            let old = all.remove(0);
            for n in old.with.split(" and ").flat_map(|p| p.split(", ")).filter(|n| !n.is_empty()) {
                if !with.iter().any(|w| w == n) {
                    with.push(n.to_string());
                }
            }
        }
        with.sort();
        let with = match with.as_slice() {
            [] => String::new(),
            [a] => a.clone(),
            [a @ .., z] => format!("{} and {z}", a.join(", ")),
        };
        all.insert(0, Stub { title: m.name.clone(), day, place: format!("Screen {}, {}", i / 3 + 1, cinema::show::seat_name((r, s))), with });
        all.truncate(32);
        let _ = couch::state::get().core.db.set("cinema_stubs", &all.iter().map(|s| (&s.title, &s.day, &s.place, &s.with)).collect::<Vec<_>>());
        self.tell(Tell::Stubs(all));
    }

    /// what they were looking at: kept in their Pictures, and copied so it can be pasted straight to somebody
    fn snap(&mut self, w: u32, h: u32, b: std::sync::Arc<Vec<u8>>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move {
                    use image::ImageEncoder;
                    let mut png = vec![];
                    image::codecs::png::PngEncoder::new_with_quality(&mut png, image::codecs::png::CompressionType::Fast, image::codecs::png::FilterType::Sub).write_image(&b, w, h, image::ExtendedColorType::Rgba8).ok()?;
                    let dir = dirs::picture_dir()?.join("The Theatre");
                    std::fs::create_dir_all(&dir).ok()?;
                    let name = chrono::Local::now().format("%Y-%m-%d %H.%M.%S.png").to_string();
                    std::fs::write(dir.join(name), &png).ok()?;
                    Some(png)
                })
                .await;
            let _ = this.update(cx, |p, cx| {
                let line = match done {
                    Some(png) => {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_image(&gpui::Image::from_bytes(gpui::ImageFormat::Png, png)));
                        "saved in your Pictures, and copied"
                    }
                    None => "couch couldn't save that one",
                };
                p.note = Some((line.into(), Instant::now()));
                cx.notify();
            });
        })
        .detach();
    }
}

/// your best on the machine by the doors
fn my_best() -> Option<u32> {
    couch::state::get().core.db.get::<u32>("cinema_kernel").filter(|n| *n > 0)
}
/// the board by the doors, newest first
fn stubs() -> Vec<Stub> {
    couch::state::get().core.db.get::<Vec<(String, String, String, String)>>("cinema_stubs").unwrap_or_default().into_iter().map(|(title, day, place, with)| Stub { title, day, place, with }).collect()
}

/// a number for which of the pieces that take turns is first tonight
fn fastrand_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 7 % 1000)
}
/// the shirt's own picture, small enough to send; and back again
fn small(b: &[u8]) -> Option<String> {
    use base64::Engine;
    let m = image::load_from_memory(b).ok()?.resize_to_fill(192, 192, image::imageops::FilterType::Triangle).to_rgb8();
    let mut o = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut o, 82).encode_image(&m).ok()?;
    Some(base64::engine::general_purpose::STANDARD.encode(o)).filter(|s| s.len() < 60_000)
}
fn big(s: &str) -> Option<(u32, Vec<u8>)> {
    use base64::Engine;
    squared(&base64::engine::general_purpose::STANDARD.decode(s).ok()?)
}

impl Render for CinemaPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = window.viewport_size();
        self.cursor(self.open && !self.pointer && self.menu.is_none() && window.is_window_active());
        // the doors' dark fades off the lobby once it's drawn
        let since = self.opened.elapsed().as_secs_f32();
        let cover = if !self.open { 1. } else { let k = (1. - since / 0.9).clamp(0., 1.); k * k * (3. - 2. * k) };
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
            .children(line.map(|s| {
                div().absolute().left_0().right_0().bottom(px(h * 0.20)).flex().justify_center().child(shadowed(s, 31.))
            }))
            // where he's looking, when there's something there to do
            .when(hint.is_some() && !self.pointer && !self.sat, |d| {
                d.child(div().absolute().inset_0().flex().items_center().justify_center().child(div().size(px(5.)).rounded_full().bg(gpui::rgb(CREAM)).opacity(0.75)))
            })
            .children(hint.map(|t| {
                div().absolute().left_0().right_0().bottom(px(h * if self.stepped { 0.03 } else { 0.105 })).flex().justify_center().child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(tag(key))
                        .child(shadowed(t, 32.)),
                )
            }))
            // what they're saying, as they write it
            .children(self.words.clone().map(|w| {
                let left = if w.is_empty() { "say something".to_string() } else { w.clone() };
                div().absolute().left_0().right_0().bottom(px(h * 0.20)).flex().justify_center().child(
                    div()
                        .relative()
                        .min_w(px(300.))
                        .max_w(px(w_max(w.chars().count(), 760.)))
                        .h(px(70.))
                        .px(px(34.))
                        .flex()
                        .items_center()
                        .child(img(art("tag.png")).absolute().inset_0().size_full().object_fit(ObjectFit::Fill))
                        .child(pen(34.).relative().whitespace_nowrap().text_color(gpui::rgb(INK)).opacity(if w.is_empty() { 0.5 } else { 1. }).child(left))
                        .child(div().relative().ml(px(3.)).w(px(2.5)).h(px(30.)).bg(gpui::rgb(RED))),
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
            Panel::Settings => "settings".into(),
            Panel::Keys => "the keys".into(),
            Panel::Ask => "who's coming?".into(),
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
        // (a longer list is written a little smaller: there's how to get about under it)
        let long = matches!(panel, Panel::Main | Panel::Settings | Panel::Ask);
        let fits = if long { 9 } else { 8 };
        let tight = (6.8 / items.len().clamp(1, fits) as f32).min(1.);
        let row = 58. * k * if long { tight } else { 1. };
        let word = 40. * k * if long { tight.powf(0.6) } else { 1. };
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
                            // what does what
                            .children((panel == Panel::Keys).then(|| {
                                let all: &[(&str, &str)] = if self.pad { &PAD } else { &KEYS };
                                div().flex().flex_col().w_full().pb(px(10. * k)).children(
                                    all.iter().map(|(key, what)| {
                                        div()
                                            .flex()
                                            .items_baseline()
                                            .h(px(34. * k))
                                            .child(pen(30. * k).w(px(190. * k)).flex_none().text_color(gpui::rgb(RED)).child(key.to_string()))
                                            .child(pen(30. * k).whitespace_nowrap().text_color(gpui::rgb(INK)).child(what.to_string()))
                                    })
                                )
                            }))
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
                                            .child(pen(word).whitespace_nowrap().text_ellipsis().text_color(gpui::rgb(if i == pick { RED } else { INK })).child(name))
                                            // underlined as it's picked
                                            .when(draw > 0.02, |d| {
                                                d.child(div().absolute().left(px(-4. * k)).bottom(px(-11. * k)).h(px(17. * k)).w(gpui::relative(draw.clamp(0., 1.) * 1.03)).child(img(art("line.png")).size_full().object_fit(ObjectFit::Fill)))
                                            }),
                                    )
                                    .children(ticked.then(|| img(art("tick.png")).ml(px(14. * k)).w(px(36. * k)).h(px(32. * k)).flex_none()))
                            }))
                            .children(more.then(|| pen(30. * k).text_color(gpui::rgb(INK)).child("..."))),
                    )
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

pub fn minutes(v: &Option<Value>) -> u32 {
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
