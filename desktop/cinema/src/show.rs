//! What's on tonight, and everything that says so: the ticket machine, the chalkboard, the posters, the ticket.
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
    /// the chalkboard's last line
    pub foot: String,
    /// "wed 23 dec"
    pub day: String,
}

pub fn clock(m: u32) -> String {
    let (h, m) = ((m / 60) % 24, m % 60);
    format!("{}.{m:02}", if h % 12 == 0 { 12 } else { h % 12 })
}

impl Programme {
    /// start times from now on: the first film of every screen is about to begin, the next follows it
    pub fn timed(mut self, now: u32) -> Self {
        for (i, s) in self.screens.iter_mut().enumerate() {
            let mut t = (now + 5 + i as u32 * 5).div_ceil(5) * 5;
            for f in &mut s.films {
                f.at = t % 1440;
                t = (t + f.length.max(70) + 20).div_ceil(5) * 5;
            }
        }
        self
    }
    pub fn film(&self, n: usize) -> Option<(&Showing, usize)> {
        self.screens.get(n / 3).and_then(|s| s.films.get(n % 3)).map(|f| (f, n / 3))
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
    /// seats friends are in
    pub taken: Vec<(usize, usize, String)>,
    pub hits: Vec<([f32; 4], Touch)>,
}

impl Default for Machine {
    fn default() -> Self {
        Self { panel: Panel::List, half: 0, film: 0, seat: None, over: None, down: None, taken: vec![], hits: vec![] }
    }
}

pub const ROWS: &str = "ABCDEFGH";
pub fn seat_name(s: (usize, usize)) -> String {
    format!("{}{}", &ROWS[s.0..s.0 + 1], s.1 + 1)
}

const CREAM: u32 = 0xeedebe;
const DIM: u32 = 0x9b876a;
const GOLD: u32 = 0xe2aa54;
const LINE: u32 = 0x3a2820;
const HOT: u32 = 0xfff6e2;

impl Machine {
    pub fn touch(&self, x: f32, y: f32) -> Option<Touch> {
        self.hits.iter().rev().find(|(r, _)| x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3]).map(|h| h.1)
    }

    pub fn draw(&mut self, fonts: &Fonts, p: &Programme) -> Page {
        let mut g = Page::new(fonts, 1350, 2100, 1.5);
        self.hits.clear();
        g.clear(0x120b09);
        match self.panel {
            Panel::List => {
                g.text("gothic", 104., "TONIGHT", 52., 112., hex(CREAM), At::Left, 0.);
                g.text("hand", 45., &p.day, 848., 108., hex(DIM), At::Right, 0.);
                for q in 0..2 {
                    let r = self.half * 2 + q;
                    let Some(s) = p.screens.get(r) else { continue };
                    let y = 134. + q as f32 * 580.;
                    g.rect(52., y, 796., 2., hex(LINE));
                    g.text("gothic", 58., &s.name.to_uppercase(), 52., y + 58., hex(CREAM), At::Left, 560.);
                    g.text("hand", 42., &format!("screen {}", r + 1), 848., y + 54., hex(DIM), At::Right, 0.);
                    for (i, f) in s.films.iter().enumerate().take(3) {
                        let n = r * 3 + i;
                        let (x, py) = (52. + i as f32 * 272., y + 78.);
                        let me = Some(Touch::Film(n));
                        cover(&mut g, f, x, py, 252., 336.);
                        if self.down == me {
                            g.rect(x, py, 252., 336., Color::from_rgba8(18, 11, 9, 128));
                        }
                        if self.down == me || self.over == me {
                            g.frame(x - 3., py - 3., 258., 342., 6., hex(GOLD));
                        }
                        g.text("gothic", 50., &clock(f.at), x, py + 382., hex(GOLD), At::Left, 0.);
                        let c = if self.over == me { HOT } else { CREAM };
                        for (k, l) in fonts.wrap("gothic", 44., &f.title.to_uppercase(), 252.).iter().take(2).enumerate() {
                            g.text("gothic", 44., l, x, py + 426. + k as f32 * 42., hex(c), At::Left, 252.);
                        }
                        self.hits.push(([x - 10., py - 8., 272., 486.], Touch::Film(n)));
                    }
                }
                if p.screens.len() > 2 {
                    g.rect(52., 1298., 796., 2., hex(LINE));
                    g.text("gothic", 62., if self.half > 0 { "BACK" } else { "MORE FILMS" }, 848., 1368., hex(if self.over == Some(Touch::More) { HOT } else { GOLD }), At::Right, 0.);
                    g.text("hand", 42., if self.half > 0 { "screens 3 and 4" } else { "screens 1 and 2" }, 52., 1364., hex(DIM), At::Left, 0.);
                    self.hits.push(([430., 1290., 440., 110.], Touch::More));
                }
            }
            Panel::Seats => {
                let Some((f, scr)) = p.film(self.film) else { return g };
                cover(&mut g, f, 52., 44., 156., 208.);
                let t = fonts.wrap("gothic", 84., &f.title.to_uppercase(), 600.);
                for (k, l) in t.iter().take(2).enumerate() {
                    g.text("gothic", 84., l, 236., 118. + k as f32 * 78., hex(CREAM), At::Left, 610.);
                }
                g.text("hand", 47., &format!("{}, screen {}", clock(f.at), scr + 1), 236., if t.len() > 1 { 246. } else { 172. }, hex(GOLD), At::Left, 0.);
                g.curve([(130., 316.), (450., 282.), (770., 316.)], 4., hex(CREAM));
                g.text("hand", 38., "the screen", 450., 356., hex(DIM), At::Mid, 0.);
                for r in 0..8 {
                    g.text("gothic", 40., &ROWS[r..r + 1], 66., 446. + r as f32 * 92., hex(DIM), At::Mid, 0.);
                    for s in 0..12 {
                        let (x, y) = (112. + s as f32 * 58. + if s > 5 { 18. } else { 0. }, 404. + r as f32 * 92.);
                        let me = self.seat == Some((r, s));
                        if let Some(t) = self.taken.iter().find(|t| (t.0, t.1) == (r, s)) {
                            g.round(x, y, 44., 52., 12., 5., hex(0xd8c9a6));
                            g.text("gothic", 34., &t.2.chars().next().unwrap_or(' ').to_uppercase().to_string(), x + 22., y + 38., hex(0x1a0f0b), At::Mid, 0.);
                            continue;
                        }
                        let on = self.over == Some(Touch::Seat(r, s));
                        g.round(x, y, 44., 52., 12., 5., hex(if me { GOLD } else if on { 0xa62a2c } else { 0x7c1a1d }));
                        if me {
                            g.text("gothic", 38., &(s + 1).to_string(), x + 22., y + 40., hex(0x1a0f0b), At::Mid, 0.);
                        }
                        self.hits.push(([x - 7., y - 20., 58., 92.], Touch::Seat(r, s)));
                    }
                }
                let line = self.seat.map_or("pick a seat".into(), |s| format!("row {}, seat {}", &ROWS[s.0..s.0 + 1], s.1 + 1));
                g.text("hand", 57., &line, 52., 1216., hex(if self.seat.is_some() { CREAM } else { DIM }), At::Left, 0.);
                g.rect(52., 1250., 796., 2., hex(LINE));
                g.text("gothic", 72., "BACK", 52., 1338., hex(if self.over == Some(Touch::Back) { HOT } else { DIM }), At::Left, 0.);
                self.hits.push(([20., 1260., 260., 130.], Touch::Back));
                if self.seat.is_some() {
                    g.text("gothic", 72., "PRINT TICKET", 848., 1338., hex(if self.over == Some(Touch::Print) { HOT } else { GOLD }), At::Right, 0.);
                    self.hits.push(([440., 1260., 440., 130.], Touch::Print));
                }
            }
            Panel::Printing | Panel::Take => {
                if let Some((f, _)) = p.film(self.film) {
                    cover(&mut g, f, 285., 190., 330., 440.);
                }
                let (a, b) = if self.panel == Panel::Printing { ("PRINTING", "one moment") } else { ("TAKE YOUR TICKET", "it is in the tray below") };
                g.text("gothic", 130., a, 450., 790., hex(CREAM), At::Mid, 780.);
                g.text("hand", 52., b, 450., 856., hex(DIM), At::Mid, 0.);
            }
        }
        g
    }
}

/// the film's poster, or until it's here (or if there is none) its name set like one
fn cover(g: &mut Page, f: &Showing, x: f32, y: f32, w: f32, h: f32) {
    if let Some(p) = &f.poster {
        g.cover(p, x, y, w, h);
        return;
    }
    g.rect(x, y, w, h, hex(0x2a1a14));
    let k = w / 252.;
    let t = f.title.to_uppercase();
    let l = g.fonts.wrap("anton", 46. * k, &t, w - 30. * k);
    let n = l.len().min(5);
    for (i, s) in l.iter().take(n).enumerate() {
        g.text("anton", 46. * k, s, x + w / 2., y + h / 2. + (i as f32 - (n as f32 - 1.) / 2.) * 56. * k + 16. * k, hex(0xc9b58c), At::Mid, w - 24. * k);
    }
}

/// a little of everything that makes ink look printed and chalk look drawn
#[derive(Clone)]
pub struct Studio {
    pub fonts: Fonts,
    paper: Arc<image::GrayImage>,
    wear: Arc<image::GrayImage>,
    slate: Arc<image::RgbImage>,
    grain: Arc<image::GrayImage>,
}

impl Studio {
    pub fn new(p: &Pack) -> Result<Self, String> {
        let pic = |n: &str| p.get(n).and_then(|b| image::load_from_memory(&b).map_err(|e| format!("{n}: {e}")));
        Ok(Self { fonts: Fonts::new(p)?, paper: Arc::new(pic("x_paper")?.into_luma8()), wear: Arc::new(pic("x_wear")?.into_luma8()), slate: Arc::new(pic("x_slate")?.into_rgb8()), grain: Arc::new(pic("x_grain")?.into_luma8()) })
    }

    /// A letterpress poster for a film, in one of nine colourings. Bottom row first.
    pub fn poster(&self, i: usize, f: &Showing, screen: &str, nr: usize) -> (u32, u32, Vec<u8>) {
        const INK: [(u32, u32, u32); 9] = [(0x1b1512, 0xb3271e, 0xd9c39a), (0x12201f, 0x12201f, 0xcfc3a4), (0x7a1220, 0x1a1413, 0xd8c08e), (0x1c3550, 0x1b1512, 0xdacdac), (0xa3221c, 0x17382a, 0xe0d1ab), (0x141312, 0x9a4a18, 0xd6c49c), (0x17406b, 0x1b1512, 0xdccfb0), (0x17382a, 0xb0331f, 0xdcc894), (0x8f1d17, 0x1b1512, 0xd9c598)];
        const FACES: [&str; 5] = ["anton", "alfa", "bowlby", "gothic", "ultra"];
        let (c1, c2, pc) = INK[i % 9];
        let (w, h) = (self.paper.width(), self.paper.height());
        let white = Color::WHITE;
        if let Some(p) = &f.poster {
            // the film's own: printed right up to a thin border, a little sun-bleached, and creased where it was folded
            let (pw, ph) = (720., h as f32 / w as f32 * 720.);
            let mut g = Page::new(&self.fonts, w, h, w as f32 / 720.);
            g.clear(0xece3cd);
            g.cover(p, 15., 15., pw - 30., ph - 30.);
            let mut o = g.px.data().to_vec();
            let mut r = fastrand::Rng::with_seed(i as u64 + 3);
            let (fx, fy) = (w as f32 * (0.5 + 0.01 * (r.f32() - 0.5)), [0.25, 0.5, 0.75].map(|k| h as f32 * (k + 0.008 * (r.f32() - 0.5))));
            for (j, q) in o.chunks_exact_mut(4).enumerate() {
                let (x, y) = ((j as u32 % w) as f32, (j as u32 / w) as f32);
                let pa = 0.90 + 0.10 * (self.paper.as_raw()[j] as f32 / 200.);
                let rub = self.wear.as_raw()[j] as f32 / 255.;
                // a fold: a pale line down the middle of it, light on one side and dark on the other
                let fold = |d: f32| ((-(d * d) / 2.2).exp() * 0.16, (-(d - 5.).powi(2) / 26.).exp() * 0.05 - (-(d + 5.).powi(2) / 26.).exp() * 0.06);
                let mut line = fold(x - fx);
                for y0 in fy {
                    let l = fold(y - y0);
                    line = (line.0.max(l.0), line.1 + l.1);
                }
                let worn = (line.0 * (1.6 - rub)).min(0.5) + (1. - rub) * 0.05;
                for (c, k) in q[..3].iter_mut().zip([236., 227., 205.]) {
                    let v = 9. + *c as f32 * 0.955;
                    let v = v * pa * (1. + line.1);
                    *c = (v + (k - v) * worn).clamp(0., 255.) as u8;
                }
                q[3] = 255;
            }
            return (w, h, crate::paint::flip(&o, w));
        }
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

    /// The chalkboard, with tonight's films written on it. Bottom row first.
    pub fn board(&self, p: &Programme) -> (u32, u32, Vec<u8>) {
        let (w, h) = self.slate.dimensions();
        let k = w as f32 / 2600.;
        let (mut white, mut gold) = (Page::new(&self.fonts, w, h, k), Page::new(&self.fonts, w, h, k));
        let on = Color::WHITE;
        let mut wob = fastrand::Rng::with_seed(4);
        for (i, s) in p.screens.iter().enumerate().take(4) {
            let (x, y) = (130. + (i % 2) as f32 * 1230., 420. + (i / 2) as f32 * 505.);
            let (_, e) = chalk(&mut gold, &mut wob, "chalk", 150., &s.name.to_uppercase(), x + 160., y + 30., At::Left, 700., 5.);
            chalk(&mut white, &mut wob, "scrawl", 68., &s.note, e + 34., y + 24., At::Left, 1090. - (e - x), 0.);
            for (j, f) in s.films.iter().enumerate().take(3) {
                let y = y + 138. + j as f32 * 96.;
                let (_, e) = chalk(&mut white, &mut wob, "chalk", 102., &f.title.to_uppercase(), x + 162., y, At::Left, 760., 4.);
                let (b, _) = chalk(&mut gold, &mut wob, "chalk", 104., &clock(f.at), x + 1120., y, At::Right, 0., 3.);
                if e + 60. < b - 60. {
                    white.dash((e + 30., y - 12.), (b - 40., y - 12.), 2.5, 9., Color::from_rgba8(255, 255, 255, 90));
                }
            }
        }
        chalk(&mut white, &mut wob, "scrawl", 78., &p.foot, 1300., 1440., At::Mid, 2300., 0.);
        let mut o = vec![255u8; (w * h * 4) as usize];
        let (gw, gh) = self.grain.dimensions();
        for y in 0..h {
            for x in 0..w {
                let j = (y * w + x) as usize;
                let g = self.grain.as_raw()[((y % gh) * gw + x % gw) as usize] as f32 / 255.;
                let lay = |m: &Page| ((m.px.data()[j * 4 + 3] as f32 / 255. * 1.45 + g * 0.95 - 1.02) * 2.4).clamp(0., 1.) * 0.92;
                let (a, b) = (lay(&white), lay(&gold));
                for (k, (w_, y_)) in [(235., 226.), (228., 184.), (212., 78.)].into_iter().enumerate() {
                    let v = self.slate.as_raw()[j * 3 + k] as f32;
                    let v = v * (1. - a) + w_ * a;
                    o[j * 4 + k] = (v * (1. - b) + y_ * b) as u8;
                }
            }
        }
        let _ = on;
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

/// chalk letters never sit quite straight
#[allow(clippy::too_many_arguments)]
fn chalk(g: &mut Page, r: &mut fastrand::Rng, font: &str, size: f32, s: &str, x: f32, y: f32, at: At, max: f32, track: f32) -> (f32, f32) {
    let fonts = g.fonts.clone();
    let size = if max > 0. { fonts.fit(font, size, s, track, max) } else { size };
    let w = fonts.width(font, size, s, track);
    let x0 = match at {
        At::Left => x,
        At::Mid => x - w / 2.,
        At::Right => x - w,
    };
    let mut cx = x0;
    for c in s.chars() {
        let t = c.to_string();
        g.text(font, size, &t, cx, y + (r.f32() - 0.5) * size * 0.035, Color::WHITE, At::Left, 0.);
        if font == "chalk" {
            // pressed twice: the board's letters are bold
            g.text(font, size, &t, cx + size * 0.012, y, Color::WHITE, At::Left, 0.);
        }
        cx += fonts.width(font, size, &t, track);
    }
    (x0, cx)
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
