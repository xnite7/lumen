//! What's on tonight, and everything that says so: the ticket machine, the big screen in the lobby, the ones in the poster frames, the ticket.
use crate::pack::Pack;
use crate::paint::{At, Fonts, Page, hex};
use std::sync::Arc;
use tiny_skia::{Color, Pixmap};

#[derive(Clone, Default)]
pub struct Showing {
    /// couch's own id for the film
    pub id: String,
    pub title: String,
    /// minutes
    pub length: u32,
    pub poster: Option<Arc<Pixmap>>,
    /// when it starts, minutes past midnight
    pub at: u32,
    /// friends who are at this one, and where they're sitting
    pub with: Vec<(String, (usize, usize))>,
}

#[derive(Clone, Default)]
pub struct Screen {
    pub name: String,
    pub note: String,
    pub films: Vec<Showing>,
}

/// Four screens, three films each
#[derive(Clone, Default)]
pub struct Programme {
    pub screens: Vec<Screen>,
    /// a line of its own for the night
    pub foot: String,
    /// "wed 23 dec"
    pub day: String,
    /// what the clock on the wall says, minutes past midnight
    pub now: u32,
}

/// "9:45 pm"
pub fn clock(m: u32) -> String {
    let (h, m) = ((m / 60) % 24, m % 60);
    format!("{}:{m:02} {}", if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "am" } else { "pm" })
}
/// "2h 14m"
pub fn long(m: u32) -> String {
    if m < 60 { format!("{m}m") } else if m % 60 == 0 { format!("{}h", m / 60) } else { format!("{}h {}m", m / 60, m % 60) }
}

/// how a showing's doing right now
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum When {
    Started,
    Soon,
    Later,
    Done,
}

impl Programme {
    /// Start times round what the clock says: some have only just started (what comes before the film is still on),
    /// some are about to, and the rest follow them through the night
    pub fn timed(mut self, now: u32) -> Self {
        const FIRST: [i32; 4] = [-4, 15, 5, -9];
        self.now = now % 1440;
        for (i, s) in self.screens.iter_mut().enumerate() {
            let mut t = now as i32 + FIRST[i % 4];
            for f in &mut s.films {
                f.at = t.rem_euclid(1440) as u32;
                // (every start after the first is on a round five minutes, like anywhere)
                t = (t + f.length.max(70) as i32 + 20 + 4) / 5 * 5;
            }
        }
        self
    }
    pub fn film(&self, n: usize) -> Option<(&Showing, usize)> {
        self.screens.get(n / 3).and_then(|s| s.films.get(n % 3)).map(|f| (f, n / 3))
    }
    /// "started 6m ago", "starting in 15m", or the time it's on
    pub fn status(&self, f: &Showing) -> (String, When) {
        let d = (f.at as i32 - self.now as i32 + 720).rem_euclid(1440) - 720;
        match d {
            0 => ("Starting now".into(), When::Started),
            _ if d < -(f.length.max(70) as i32) => ("Finished".into(), When::Done),
            _ if d < 0 => (format!("Started {} ago", long(-d as u32)), When::Started),
            _ if d <= 60 => (format!("Starting in {d}m"), When::Soon),
            _ => (clock(f.at), When::Later),
        }
    }
    /// every film tonight, the next one to walk into first
    pub fn order(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.screens.len() * 3).filter(|&n| self.film(n).is_some()).collect();
        v.sort_by_key(|&n| (self.film(n).unwrap().0.at as i32 - self.now as i32 + 720).rem_euclid(1440));
        v
    }
    /// what's on (or next) in a screen
    pub fn on_now(&self, screen: usize) -> Option<&Showing> {
        let s = self.screens.get(screen)?;
        s.films.iter().find(|f| self.status(f).1 != When::Done).or(s.films.first())
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Touch {
    Film(usize),
    More,
    Seat(usize, usize),
    Back,
    Print,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Panel {
    List,
    Seats,
    Printing,
    Take,
}

#[derive(Clone)]
pub struct Machine {
    pub panel: Panel,
    pub half: usize,
    pub film: usize,
    pub seat: Option<(usize, usize)>,
    pub over: Option<Touch>,
    pub down: Option<Touch>,
    pub hits: Vec<([f32; 4], Touch)>,
}

impl Default for Machine {
    fn default() -> Self {
        Self { panel: Panel::List, half: 0, film: 0, seat: None, over: None, down: None, hits: vec![] }
    }
}

/// how many seats across, and how many rows of them
pub const ACROSS: usize = 5;
pub const DEEP: usize = 4;
pub const ROWS: &str = "ABCD";
pub fn seat_name(s: (usize, usize)) -> String {
    format!("{}{}", &ROWS[s.0..s.0 + 1], s.1 + 1)
}

const INK: u32 = 0x0c0a09;
const CARD: u32 = 0x1d1917;
const TEXT: u32 = 0xf6efe4;
const SOFT: u32 = 0xa89c8d;
const FAINT: u32 = 0x6b6158;
const WARM: u32 = 0xf2b457;
const RED: u32 = 0xe8604c;
const FRIEND: u32 = 0x5f7fd8;
const FRIENDS: u32 = 0xc3d0ff;

/// "With Alia", "With Alia and Mari": there's not much room under a poster
fn with(w: &[(String, (usize, usize))]) -> Option<String> {
    match w {
        [] => None,
        [a] => Some(format!("With {}", a.0)),
        [a, b] => Some(format!("With {} and {}", a.0, b.0)),
        [a, ..] => Some(format!("With {} and {} more", a.0, w.len() - 1)),
    }
}
/// "Alia's in this one", "Alia and Mari are in this one"
pub fn company(with: &[(String, (usize, usize))]) -> Option<String> {
    let n: Vec<&str> = with.iter().map(|w| w.0.as_str()).collect();
    match n[..] {
        [] => None,
        [a] => Some(format!("{a} is in this one")),
        [a, b] => Some(format!("{a} and {b} are in this one")),
        [a, ..] => Some(format!("{a} and {} more are in this one", n.len() - 1)),
    }
}

fn tone(w: When) -> u32 {
    match w {
        When::Started => RED,
        When::Soon => WARM,
        When::Later => SOFT,
        When::Done => FAINT,
    }
}
fn lines(f: &Fonts, font: &str, size: f32, s: &str, w: f32, most: usize) -> Vec<String> {
    let mut l = f.wrap(font, size, s, w);
    if l.len() > most {
        l.truncate(most);
        if let Some(e) = l.last_mut() {
            while !e.is_empty() && f.width(font, size, &format!("{e}…"), 0.) > w {
                e.pop();
            }
            *e = format!("{}…", e.trim_end());
        }
    }
    l
}

impl Machine {
    pub fn touch(&self, x: f32, y: f32) -> Option<Touch> {
        self.hits.iter().rev().find(|(r, _)| x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3]).map(|h| h.1)
    }
    /// a few pixels up when you're on it, down again when it's pressed
    fn lift(&self, t: Touch) -> f32 {
        if self.down == Some(t) { 3. } else if self.over == Some(t) { -7. } else { 0. }
    }

    pub fn draw(&mut self, fonts: &Fonts, p: &Programme) -> Page {
        let mut g = Page::new(fonts, 1350, 2100, 1.5);
        self.hits.clear();
        g.clear(INK);
        match self.panel {
            Panel::List => {
                g.text("interb", 62., "Tonight", 44., 100., hex(TEXT), At::Left, 0.);
                g.text("inter", 34., &clock(p.now), 856., 96., hex(SOFT), At::Right, 0.);
                let all = p.order();
                let (w, h, gap) = (254., 381., 25.);
                for (k, &n) in all.iter().skip(self.half * 6).take(6).enumerate() {
                    let Some((f, scr)) = p.film(n) else { continue };
                    let me = Touch::Film(n);
                    let (x, y) = (44. + (k % 3) as f32 * (w + gap), 142. + (k / 3) as f32 * 570. + self.lift(me));
                    cover(&mut g, f, x, y, w, h, 16.);
                    if self.down == Some(me) {
                        g.round(x, y, w, h, 16., 16., Color::from_rgba8(12, 10, 9, 90));
                    }
                    let (s, when) = p.status(f);
                    let y = y + h;
                    g.text("interb", 27., &s, x, y + 42., hex(tone(when)), At::Left, w);
                    let t = lines(fonts, "interb", 29., &f.title, w, 2);
                    for (i, l) in t.iter().enumerate() {
                        g.text("interb", 29., l, x, y + 78. + i as f32 * 33., hex(TEXT), At::Left, w);
                    }
                    let y2 = y + 112. + (t.len().max(1) - 1) as f32 * 33.;
                    if let Some(c) = with(&f.with) {
                        g.text("interb", 28., &c, x, y2, hex(FRIENDS), At::Left, w);
                    } else {
                        g.text("inter", 24., &format!("Screen {}, {}", scr + 1, long(f.length)), x, y2, hex(SOFT), At::Left, w);
                    }
                    self.hits.push(([x - 12., y - h - 8., w + 24., 556.], me));
                }
                if all.len() > 6 {
                    let me = Touch::More;
                    let y = 1296. + self.lift(me);
                    g.round(44., y, 812., 78., 20., 20., hex(if self.over == Some(me) { 0x2a2522 } else { CARD }));
                    g.text("interb", 31., if self.half > 0 { "Back to the first films" } else { "Later tonight" }, 450., y + 50., hex(TEXT), At::Mid, 0.);
                    self.hits.push(([44., 1290., 812., 100.], me));
                }
            }
            Panel::Seats => {
                let Some((f, scr)) = p.film(self.film) else { return g };
                cover(&mut g, f, 44., 44., 168., 252., 14.);
                let t = lines(fonts, "interb", 48., &f.title, 610., 2);
                for (k, l) in t.iter().enumerate() {
                    g.text("interb", 48., l, 244., 96. + k as f32 * 54., hex(TEXT), At::Left, 612.);
                }
                let y = 96. + t.len() as f32 * 54.;
                let (s, when) = p.status(f);
                g.text("interb", 32., &s, 244., y + 4., hex(tone(when)), At::Left, 0.);
                g.text("inter", 28., &format!("Screen {}, {}", scr + 1, long(f.length)), 244., y + 46., hex(SOFT), At::Left, 0.);
                if let Some(c) = company(&f.with) {
                    g.text("interb", 28., &c, 244., y + 88., hex(FRIENDS), At::Left, 612.);
                }
                // the picture, and what it throws on the front rows
                for k in 0..26 {
                    let a = 20 - (k as f32 * 0.76) as u8;
                    g.round(150. - k as f32 * 2.2, 374. + k as f32 * 3.4, 600. + k as f32 * 4.4, 3.6, 0., 0., Color::from_rgba8(255, 226, 180, a));
                }
                g.curve([(130., 372.), (450., 346.), (770., 372.)], 7., hex(0xfff3de));
                g.text("inter", 24., "Screen", 450., 420., hex(FAINT), At::Mid, 0.);
                for r in 0..DEEP {
                    let y = 470. + r as f32 * 160.;
                    for x in [62., 838.] {
                        g.text("inter", 28., &ROWS[r..r + 1], x, y + 70., hex(FAINT), At::Mid, 0.);
                    }
                    for s in 0..ACROSS {
                        let me = Touch::Seat(r, s);
                        let mine = self.seat == Some((r, s));
                        let (x, y0) = (110. + s as f32 * 142., y);
                        let y = y0 + if mine { 0. } else { self.lift(me) };
                        // (a lamp on the table between)
                        if s > 0 {
                            g.round(x - 19., y0 + 42., 12., 12., 6., 6., hex(WARM));
                        }
                        if let Some(t) = f.with.iter().find(|t| t.1 == (r, s)) {
                            seat(&mut g, x, y, FRIEND);
                            g.text("interb", 40., &t.0.chars().next().unwrap_or(' ').to_uppercase().to_string(), x + 58., y + 70., hex(TEXT), At::Mid, 0.);
                            continue;
                        }
                        seat(&mut g, x, y, if mine { WARM } else if self.over == Some(me) { 0x6a5f56 } else { 0x3b3430 });
                        if mine {
                            g.text("interb", 40., &(s + 1).to_string(), x + 58., y + 70., hex(INK), At::Mid, 0.);
                        }
                        self.hits.push(([x - 12., y0 - 24., 142., 160.], me));
                    }
                }
                let (a, b) = self.seat.map_or(("Pick a seat".into(), "C3 is the good one".into()), |s| (format!("Row {}, seat {}", &ROWS[s.0..s.0 + 1], s.1 + 1), match s.0 { 0 => "Right up at the front", 1 => "In the middle of it", 2 => "The good ones", _ => "At the back, by the books" }.to_string()));
                g.text("interb", 40., &a, 44., 1194., hex(TEXT), At::Left, 0.);
                g.text("inter", 27., &b, 44., 1234., hex(SOFT), At::Left, 0.);
                let me = Touch::Back;
                let y = 1272. + self.lift(me);
                g.round(44., y, 240., 92., 22., 22., hex(if self.over == Some(me) { 0x2a2522 } else { CARD }));
                g.text("interb", 32., "Back", 164., y + 58., hex(TEXT), At::Mid, 0.);
                self.hits.push(([44., 1264., 240., 110.], me));
                let me = Touch::Print;
                let on = self.seat.is_some();
                let y = 1272. + if on { self.lift(me) } else { 0. };
                g.round(304., y, 552., 92., 22., 22., hex(if on { TEXT } else { CARD }));
                g.text("interb", 32., "Print my ticket", 580., y + 58., hex(if on { INK } else { FAINT }), At::Mid, 0.);
                if on {
                    self.hits.push(([304., 1264., 552., 110.], me));
                }
            }
            Panel::Printing | Panel::Take => {
                let done = self.panel == Panel::Take;
                if let Some((f, scr)) = p.film(self.film) {
                    cover(&mut g, f, 270., 150., 360., 540., 22.);
                    let l = lines(fonts, "interb", 46., &f.title, 760., 1);
                    g.text("interb", 46., &l[0], 450., 772., hex(TEXT), At::Mid, 780.);
                    let s = self.seat.map_or(String::new(), |s| format!(", row {}, seat {}", &ROWS[s.0..s.0 + 1], s.1 + 1));
                    g.text("inter", 31., &format!("Screen {}{s}", scr + 1), 450., 822., hex(SOFT), At::Mid, 0.);
                }
                g.text("interb", 60., if done { "Take your ticket" } else { "Printing" }, 450., 1010., hex(if done { WARM } else { TEXT }), At::Mid, 0.);
                g.text("inter", 31., if done { "It's in the tray under the screen" } else { "One moment" }, 450., 1062., hex(SOFT), At::Mid, 0.);
                if done {
                    for k in 0..3 {
                        let y = 1140. + k as f32 * 54.;
                        g.curve([(410., y), (450., y + 36.), (450., y + 36.)], 9., Color::from_rgba8(242, 180, 87, 255 - k * 70));
                        g.curve([(490., y), (450., y + 36.), (450., y + 36.)], 9., Color::from_rgba8(242, 180, 87, 255 - k * 70));
                    }
                }
            }
        }
        g
    }
}

/// an armchair from above: its back, two arms, the cushion
fn seat(g: &mut Page, x: f32, y: f32, c: u32) {
    let c = hex(c);
    g.round(x + 4., y + 88., 108., 24., 8., 14., c);
    g.round(x, y + 10., 20., 92., 10., 10., c);
    g.round(x + 96., y + 10., 20., 92., 10., 10., c);
    g.round(x + 24., y + 14., 68., 70., 16., 10., c);
}

/// the film's poster, or until it's here (or if there is none) its name set like one
fn cover(g: &mut Page, f: &Showing, x: f32, y: f32, w: f32, h: f32, r: f32) {
    if let Some(p) = &f.poster {
        g.cover_round(p, x, y, w, h, r);
        return;
    }
    g.round(x, y, w, h, r, r, hex(CARD));
    let k = w / 252.;
    let l = g.fonts.wrap("interb", 34. * k, &f.title, w - 36. * k);
    let n = l.len().min(6);
    for (i, s) in l.iter().take(n).enumerate() {
        g.text("interb", 34. * k, s, x + w / 2., y + h / 2. + (i as f32 - (n as f32 - 1.) / 2.) * 42. * k + 12. * k, hex(SOFT), At::Mid, w - 24. * k);
    }
}

/// a little of everything that makes ink look printed and chalk look drawn
#[derive(Clone)]
pub struct Studio {
    pub fonts: Fonts,
    paper: Arc<image::GrayImage>,
    wear: Arc<image::GrayImage>,
}

impl Studio {
    pub fn new(p: &Pack) -> Result<Self, String> {
        let pic = |n: &str| p.get(n).and_then(|b| image::load_from_memory(&b).map_err(|e| format!("{n}: {e}")));
        Ok(Self { fonts: Fonts::new(p)?, paper: Arc::new(pic("x_paper")?.into_luma8()), wear: Arc::new(pic("x_wear")?.into_luma8()) })
    }

    /// One of the screens in a poster's frame: the poster, and along the bottom where and when. Bottom row first.
    pub fn poster(&self, i: usize, f: &Showing, p: &Programme, nr: usize) -> (u32, u32, Vec<u8>) {
        let mut g = Page::new(&self.fonts, 512, 768, 512. / 720.);
        match &f.poster {
            Some(q) => g.cover(q, 0., 0., 720., 1080.),
            None => {
                let (w, h, b) = self.printed(i, f, &p.screens[nr].name, nr + 1);
                if let Some(q) = crate::paint::pixmap(w, h, &crate::paint::flip(&b, w)) {
                    g.cover(&q, 0., 0., 720., 1080.);
                }
            }
        }
        for k in 0..40 {
            g.rect(0., 830. + k as f32 * 3.6, 720., 3.7, Color::from_rgba8(8, 6, 5, (k as f32 * 6.1) as u8));
        }
        g.rect(0., 974., 720., 106., Color::from_rgba8(8, 6, 5, 246));
        let (s, when) = p.status(f);
        g.text("interb", 42., &s, 36., 1040., hex(tone(when)), At::Left, 420.);
        g.text("interb", 42., &format!("Screen {}", nr + 1), 684., 1040., hex(TEXT), At::Right, 0.);
        (512, 768, g.pixels())
    }

    /// The big screen in the lobby: what's on, where, and how long you've got. Bottom row first.
    pub fn board(&self, p: &Programme) -> (u32, u32, Vec<u8>) {
        let mut g = Page::new(&self.fonts, 1600, 923, 1.);
        g.clear(INK);
        g.text("interb", 60., "Now showing", 60., 104., hex(TEXT), At::Left, 0.);
        g.text("inter", 44., &clock(p.now), 1540., 100., hex(SOFT), At::Right, 0.);
        for (k, n) in p.order().into_iter().take(8).enumerate() {
            let Some((f, scr)) = p.film(n) else { continue };
            let y = 146. + k as f32 * 92.;
            if k % 2 == 0 {
                g.round(36., y, 1528., 92., 14., 14., hex(0x15110f));
            }
            cover(&mut g, f, 60., y + 9., 50., 74., 6.);
            let (s, when) = p.status(f);
            let l = lines(&self.fonts, "interb", 40., &f.title, 760., 1);
            g.text("interb", 40., &l[0], 140., y + 60., hex(TEXT), At::Left, 0.);
            g.text("inter", 36., &format!("Screen {}", scr + 1), 960., y + 60., hex(SOFT), At::Left, 0.);
            g.text("interb", 38., &s, 1540., y + 60., hex(tone(when)), At::Right, 0.);
        }
        (1600, 923, g.pixels())
    }

    /// The sign over a door. Bottom row first.
    pub fn door(&self, p: &Programme, n: usize) -> (u32, u32, Vec<u8>) {
        let mut g = Page::new(&self.fonts, 1120, 300, 1.);
        g.clear(INK);
        g.text("interb", 250., &(n + 1).to_string(), 130., 240., hex(TEXT), At::Mid, 0.);
        g.rect(250., 56., 3., 188., hex(0x3a332e));
        if let Some(f) = p.on_now(n) {
            let l = lines(&self.fonts, "interb", 64., &f.title, 790., 2);
            let (s, when) = p.status(f);
            let y = if l.len() > 1 { 96. } else { 136. };
            for (k, l) in l.iter().enumerate() {
                g.text("interb", 64., l, 296., y + k as f32 * 70., hex(TEXT), At::Left, 0.);
            }
            g.text("interb", 48., &s, 296., y + l.len() as f32 * 70. + 2., hex(tone(when)), At::Left, 0.);
        }
        (1120, 300, g.pixels())
    }

    /// A wide screen between adverts: one of tonight's films. Bottom row first.
    pub fn wide(&self, p: &Programme, n: usize) -> Option<(u32, u32, Vec<u8>)> {
        let (f, scr) = p.film(n)?;
        let mut g = Page::new(&self.fonts, 1024, 576, 1024. / 1600.);
        g.clear(INK);
        if let Some(q) = &f.poster {
            // the poster, blown up and out of focus, behind itself
            let small = image::RgbaImage::from_raw(q.width(), q.height(), q.data().to_vec())?;
            let small = image::imageops::blur(&image::imageops::thumbnail(&small, 60, 90), 3.);
            if let Some(b) = crate::paint::pixmap(60, 90, small.as_raw()) {
                g.cover(&b, 0., 0., 1600., 900.);
            }
            g.rect(0., 0., 1600., 900., Color::from_rgba8(8, 6, 5, 150));
        }
        cover(&mut g, f, 120., 90., 480., 720., 26.);
        let l = lines(&self.fonts, "interb", 100., &f.title, 860., 3);
        let (s, when) = p.status(f);
        let y = 470. - (l.len() as f32 - 1.) * 55.;
        for (k, l) in l.iter().enumerate() {
            g.text("interb", 100., l, 680., y + k as f32 * 110., hex(TEXT), At::Left, 0.);
        }
        let y = y + l.len() as f32 * 110. - 10.;
        g.text("interb", 58., &s, 680., y, hex(if when == When::Later { TEXT } else { tone(when) }), At::Left, 0.);
        g.text("inter", 50., &format!("Screen {}", scr + 1), 680., y + 72., hex(0xd9cfc2), At::Left, 0.);
        Some((1024, 576, g.pixels()))
    }

    /// A letterpress poster for a film, in one of nine colourings. Bottom row first.
    fn printed(&self, i: usize, f: &Showing, screen: &str, nr: usize) -> (u32, u32, Vec<u8>) {
        const INK: [(u32, u32, u32); 9] = [(0x1b1512, 0xb3271e, 0xd9c39a), (0x12201f, 0x12201f, 0xcfc3a4), (0x7a1220, 0x1a1413, 0xd8c08e), (0x1c3550, 0x1b1512, 0xdacdac), (0xa3221c, 0x17382a, 0xe0d1ab), (0x141312, 0x9a4a18, 0xd6c49c), (0x17406b, 0x1b1512, 0xdccfb0), (0x17382a, 0xb0331f, 0xdcc894), (0x8f1d17, 0x1b1512, 0xd9c598)];
        const FACES: [&str; 5] = ["anton", "alfa", "bowlby", "gothic", "ultra"];
        let (c1, c2, pc) = INK[i % 9];
        let (w, h) = (self.paper.width(), self.paper.height());
        let white = Color::WHITE;
        let mut big = Page::new(&self.fonts, w, h, w as f32 / 720.);
        let lines = stack(&f.title);
        let wt: Vec<f32> = lines.iter().map(|l| 1. / (l.chars().count().max(2) as f32).powf(0.35)).collect();
        let sum: f32 = wt.iter().sum();
        let mut y = 205.;
        for (k, l) in lines.iter().enumerate() {
            let hh = 630. * wt[k] / sum;
            // very short words in a tall box look silly in a wide face
            let face = if l.chars().count() > 3 { FACES[(i + k * 2) % 5] } else { FACES[(i + k) % 3] };
            let wide = if l.chars().count() < 3 { 300. } else { 624. };
            big.stretch(face, l, 360. - wide / 2., y + 8., wide, hh - 16., white);
            y += hh;
        }
        let mut small = Page::new(&self.fonts, w, h, w as f32 / 720.);
        small.stretch("chon", "THE THEATRE", 48., 52., 624., 68., white);
        small.rect(48., 140., 624., 8., white);
        small.rect(48., 154., 624., 2., white);
        small.text("gothic", 31., "FOUR SCREENS  ·  OPEN LATE", 360., 191., white, At::Mid, 0.);
        small.rect(48., 850., 624., 8., white);
        small.stretch(if i % 2 == 1 { "anton" } else { "gothic" }, &screen.to_uppercase(), 48., 874., 624., 70., white);
        small.text("gothic", 58., &format!("screen {nr}, {}", clock(f.at)), 360., 1001., white, At::Mid, 0.);
        small.text("gothic", 30., "popcorn on the house", 360., 1045., white, At::Mid, 0.);
        let rgb = |c: u32| [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32];
        let (c1, c2, pc) = (rgb(c1), rgb(c2), rgb(pc));
        let mut o = vec![255u8; (w * h * 4) as usize];
        for j in 0..(w * h) as usize {
            let pa = self.paper.as_raw()[j] as f32 / 200.;
            let g = self.wear.as_raw()[j] as f32 / 255.;
            let a = big.px.data()[j * 4 + 3] as f32 / 255. * g;
            let b = small.px.data()[j * 4 + 3] as f32 / 255. * g;
            for k in 0..3 {
                let v = (pc[k] * pa) * (1. - a) + c1[k] * a;
                o[j * 4 + k] = (v * (1. - b) + c2[k] * b).clamp(0., 255.) as u8;
            }
        }
        (w, h, crate::paint::flip(&o, w))
    }

    /// a real paper ticket. Bottom row first.
    pub fn ticket(&self, f: &Showing, screen: usize, seat: (usize, usize), day: &str) -> Vec<u8> {
        let mut g = Page::new(&self.fonts, 900, 420, 1.);
        g.clear(0xd9c594);
        let mut r = fastrand::Rng::with_seed(f.title.len() as u64);
        for _ in 0..5200 {
            let c = if r.bool() { Color::from_rgba8(195, 173, 122, 48) } else { Color::from_rgba8(239, 223, 180, 48) };
            g.rect(r.f32() * 900., r.f32() * 420., 1. + r.f32() * 7., 1., c);
        }
        let (red, ink) = (hex(0x8a1b1a), hex(0x1d1310));
        g.frame(22., 22., 856., 376., 5., red);
        g.frame(32., 32., 836., 356., 2., red);
        g.dash((676., 0.), (676., 420.), 2.5, 9., hex(0x5b4630));
        g.text("script", 74., "The Theatre", 56., 112., red, At::Left, 0.);
        g.text("gothic", 112., &f.title.to_uppercase(), 58., 232., ink, At::Left, 580.);
        g.text("gothic", 43., &format!("{day}, {}", clock(f.at)), 58., 294., ink, At::Left, 0.);
        g.text("gothic", 43., "admit one", 58., 346., ink, At::Left, 0.);
        g.text_up("gothic", 58., &format!("SCREEN {}", screen + 1), 760., 210., ink);
        g.text_up("gothic", 100., &seat_name(seat), 852., 210., red);
        g.pixels()
    }
}

/// a title broken into poster lines: short words together, long ones alone (or split in two)
pub fn stack(t: &str) -> Vec<String> {
    let t = t.split(" (").next().unwrap_or(t).to_uppercase();
    let words: Vec<&str> = t.split_whitespace().collect();
    if let [one] = words[..] {
        let c: Vec<char> = one.chars().collect();
        return if c.len() > 7 { let m = c.len().div_ceil(2); vec![c[..m].iter().collect(), c[m..].iter().collect()] } else { vec![one.to_string()] };
    }
    let total: usize = words.iter().map(|w| w.chars().count()).sum::<usize>() + words.len() - 1;
    let longest = words.iter().map(|w| w.chars().count()).max().unwrap_or(1);
    let want = longest.max(total.div_ceil(4)).max(5);
    let mut o: Vec<String> = vec![];
    for w in words {
        match o.last_mut() {
            Some(l) if l.chars().count() + 1 + w.chars().count() <= want => {
                l.push(' ');
                l.push_str(w);
            }
            _ => o.push(w.to_string()),
        }
    }
    o.truncate(5);
    o
}
