//! Kernel Panic: the machine by the doors. A minute till the film, a tub, and popcorn going everywhere. Catch it, mind
//! the burnt ones. Friends' best scores are on it.
use crate::gpu::{self, Gpu, Kind, Tex};
use crate::paint::{At, Fonts, Page, hex};
use crate::scene::clamp;
use crate::sound::Fx;
use glam::{Vec2, vec2};
use std::f32::consts::TAU;
use tiny_skia::{Color, Pixmap};

/// the screen, in its own units, and how many dots to each
const W: f32 = 540.;
const H: f32 = 600.;
const DOTS: f32 = 1.35;
/// a game, in seconds
const LONG: f32 = 60.;
const FLOOR: f32 = 548.;
const G: f32 = 700.;
const KETTLE: Vec2 = vec2(270., 142.);

const CREAM: u32 = 0xf4e8ce;
const RED: u32 = 0xa31c18;
const GOLD: u32 = 0xecb24a;
const DARK: u32 = 0x230b0c;

#[derive(Clone, Copy, PartialEq)]
enum What {
    Corn,
    Gold,
    Burnt,
    Butter,
}

struct Bit {
    p: Vec2,
    v: Vec2,
    turn: f32,
    spin: f32,
    what: What,
    t: f32,
}
struct Crumb {
    p: Vec2,
    v: Vec2,
    t: f32,
    c: u32,
    r: f32,
}
struct Word {
    p: Vec2,
    s: String,
    t: f32,
    c: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    /// nobody's playing
    Idle,
    Ready,
    On,
    Over,
}

/// somebody's best: who, how many, and whether that's you
pub type Best = (String, u32, bool);

/// What the player's doing with it
#[derive(Clone, Copy, Default)]
pub struct Play {
    /// how far the mouse moved the tub, and a stick or the keys (-1 to 1)
    pub slide: f32,
    pub push: f32,
    pub go: bool,
}

/// the game itself, no picture
pub struct Game {
    pub state: State,
    t: f32,
    left: f32,
    pub score: u32,
    combo: u32,
    best_combo: u32,
    lives: u32,
    tub: f32,
    speed: f32,
    /// the tub gives as something lands in it
    give: (f32, f32),
    wide: f32,
    pop: f32,
    lid: (f32, f32),
    shake: f32,
    bits: Vec<Bit>,
    crumbs: Vec<Crumb>,
    words: Vec<Word>,
    rng: fastrand::Rng,
    pub bests: Vec<Best>,
    /// this game's was your best yet
    record: bool,
}

/// and the machine it's on
pub struct Arcade {
    pub game: Game,
    pics: [Pixmap; 4],
    back: Page,
    page: Page,
    pub tex: Tex,
    due: f32,
}

/// popped: a few fat lobes round a scrap of hull
fn kernel(f: &Fonts, what: What) -> Pixmap {
    let s = 64.;
    let mut g = Page::new(f, 64, 64, 1.);
    let (skin, shine, hull, edge) = match what {
        What::Corn => (CREAM, 0xfffaec, 0xce8a34, 0x4a2213),
        What::Gold => (0xf0b440, 0xffdf8a, 0xa8641c, 0x5a2a0c),
        What::Burnt => (0x35241e, 0x59443a, 0xff7a3a, 0xc4532e),
        What::Butter => (0xf2c84e, 0xfff0b0, 0xd89a28, 0x5a2a0c),
    };
    if what == What::Butter {
        // a pat of it
        g.round(9., 16., 46., 34., 7., 7., hex(edge));
        g.round(12., 19., 40., 28., 5., 5., hex(skin));
        g.round(12., 19., 40., 11., 5., 2., hex(shine));
        return g.px;
    }
    let r = 17.5;
    let l = [(-0.62, -0.10, 0.50), (-0.22, 0.56, 0.42), (0.66, -0.34, 0.40), (-0.10, -0.56, 0.66), (0.46, 0.34, 0.62), (0.0, 0.02, 0.62)];
    for (x, y, k) in l {
        g.oval(s / 2. + x * r, s / 2. + y * r, k * r + 2.6, k * r + 2.6, hex(edge));
    }
    for (x, y, k) in l {
        g.oval(s / 2. + x * r, s / 2. + y * r, k * r, k * r, hex(skin));
    }
    for (x, y, k) in &l[2..5] {
        g.oval(s / 2. + x * r - k * r * 0.10, s / 2. + y * r - k * r * 0.18, k * r * 0.52, k * r * 0.50, hex(shine));
    }
    g.oval(s / 2. - 3., s / 2. + 5.5, 4., 3., hex(hull));
    g.px
}

fn fade(c: u32, a: f32) -> Color {
    Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, (a.clamp(0., 1.) * 255.) as u8)
}
fn commas(n: u32) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push(',');
        }
        o.push(c);
    }
    o
}

/// what never moves: the curtain, the boards
fn stage(f: &Fonts) -> Page {
    let mut g = Page::new(f, (W * DOTS) as u32, (H * DOTS) as u32, DOTS);
    g.clear(DARK);
    for i in 0..18 {
        let x = i as f32 * 30.;
        g.rect(x, 0., 15., FLOOR, hex(0x2c0f10));
        g.rect(x + 15., 0., 3., FLOOR, hex(0x1b0809));
    }
    // a soft pool of light under the kettle
    let w = g.px.width() as usize;
    let mut r = fastrand::Rng::with_seed(9);
    for (i, d) in g.px.data_mut().chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i % w) as f32 / DOTS - W / 2., (i / w) as f32 / DOTS - 330.);
        let k = (1. - (x * x + y * y) / (300. * 300.)).max(0.).powi(2) * 44.;
        // (a speck of noise, so there are no rings in it)
        for (v, c) in d.iter_mut().zip([1.0, 0.66, 0.40]) {
            *v = (*v as f32 + k * c + r.f32() - 0.5).clamp(0., 255.) as u8;
        }
    }
    g.rect(0., FLOOR, W, H - FLOOR, hex(0x6d2a1b));
    g.rect(0., FLOOR, W, 4., hex(0xb0603a));
    for i in 0..7 {
        g.rect(i as f32 * 90. + 20., FLOOR + 4., 2., H, hex(0x4c1a11));
    }
    g
}

impl Default for Game {
    fn default() -> Self {
        Self {
            state: State::Idle, t: 0., left: LONG, score: 0, combo: 0, best_combo: 0, lives: 3, tub: W / 2., speed: 0., give: (0., 0.), wide: 0., pop: 0., lid: (0., 0.), shake: 0., bits: vec![], crumbs: vec![], words: vec![], rng: fastrand::Rng::new(),
            bests: vec![], record: false,
        }
    }
}

impl Game {
    fn times(&self) -> u32 {
        (1 + self.combo / 8).min(5)
    }
    fn half(&self) -> f32 {
        if self.wide > 0. { 70. } else { 47. }
    }
    fn yours(&self) -> u32 {
        self.bests.iter().find(|b| b.2).map_or(0, |b| b.1)
    }

    fn start(&mut self, sound: &mut dyn FnMut(Fx, f32, f32)) {
        (self.state, self.t, self.left, self.score, self.combo, self.best_combo, self.lives) = (State::Ready, 0., LONG, 0, 0, 0, 3);
        (self.wide, self.pop, self.record) = (0., 0., false);
        self.bits.clear();
        self.words.clear();
        sound(Fx::Beep, 0.5, 0.8);
    }
    /// they've walked off
    pub fn leave(&mut self) {
        if self.state != State::Idle {
            (self.state, self.t) = (State::Idle, 0.);
            self.bits.clear();
            self.words.clear();
        }
    }

    fn throw(&mut self, what: What) {
        let r = &mut self.rng;
        let side = if r.bool() { 1. } else { -1. };
        let hurry = 1. - self.left / LONG;
        let v = vec2(side * (50. + r.f32() * (190. + 110. * hurry)), -(120. + r.f32() * 200.));
        self.bits.push(Bit { p: KETTLE + vec2(side * 10., -34.), v, turn: r.f32() * TAU, spin: (r.f32() - 0.5) * 9., what, t: 0. });
        self.lid.1 -= 90.;
    }
    fn burst(&mut self, p: Vec2, c: u32, n: usize) {
        for _ in 0..n {
            let a = self.rng.f32() * TAU;
            let s = 40. + self.rng.f32() * 150.;
            self.crumbs.push(Crumb { p, v: vec2(a.cos() * s, a.sin() * s - 90.), t: 0., c, r: 1.6 + self.rng.f32() * 2.6 });
        }
    }
    /// which way somebody good at it would push just now: under the lowest one worth having
    pub fn knack(&self) -> f32 {
        let to = self.bits.iter().filter(|b| b.v.y > 0. && b.what != What::Burnt).max_by(|a, b| a.p.y.total_cmp(&b.p.y)).map_or(W / 2., |b| b.p.x + b.v.x * 0.1);
        ((to - self.tub) / 40.).clamp(-1., 1.)
    }

    /// One step of it. `sound`: which, how loud, how fast it's played. Some(score): that's the end of a game
    pub fn step(&mut self, dt: f32, h: Option<Play>, sound: &mut dyn FnMut(Fx, f32, f32)) -> Option<u32> {
        self.t += dt;
        self.shake = (self.shake - dt * 3.).max(0.);
        let mut done = None;
        match (self.state, h) {
            (State::Idle, Some(p)) if p.go && self.t > 0.3 => self.start(sound),
            (State::Over, Some(p)) if p.go && self.t > 1.2 => self.start(sound),
            (State::Ready, _) if self.t > 2.1 => {
                (self.state, self.t) = (State::On, 0.);
                sound(Fx::Beep, 0.55, 1.25);
            }
            (State::Ready, _) => {
                // three, two, one
                let k = (self.t / 0.7) as i32;
                if k != ((self.t - dt) / 0.7) as i32 && k < 3 {
                    sound(Fx::Beep, 0.35, 0.8);
                }
            }
            _ => {}
        }
        if let (State::Ready | State::On, Some(p)) = (self.state, h) {
            let to = p.push * 620.;
            self.speed += (to - self.speed) * (1. - (-dt * 16.).exp());
            self.tub = clamp(self.tub + p.slide + self.speed * dt, self.half() + 6., W - self.half() - 6.);
        }
        // the kettle
        if self.state == State::On {
            self.left -= dt;
            self.wide = (self.wide - dt).max(0.);
            let gone = 1. - self.left / LONG;
            let last = self.left < 10.;
            self.pop -= dt;
            if self.pop <= 0. && self.left > 0.8 {
                let every = if last { 0.20 } else { 0.95 - 0.55 * gone };
                self.pop = every * (0.7 + 0.6 * self.rng.f32());
                let r = self.rng.f32();
                let burnt = if last { 0.06 } else { 0.10 + 0.16 * gone };
                let what = if r < burnt { What::Burnt } else if r < burnt + 0.09 { What::Gold } else if r < burnt + 0.115 && self.wide <= 0. && gone > 0.12 { What::Butter } else { What::Corn };
                self.throw(what);
                sound(Fx::Pop, 0.35, 0.95 + 0.15 * self.rng.f32());
            }
            if self.left <= 0. || self.lives == 0 {
                (self.state, self.t) = (State::Over, 0.);
                self.record = self.score > self.yours();
                if self.record {
                    match self.bests.iter_mut().find(|b| b.2) {
                        Some(b) => b.1 = self.score,
                        None => self.bests.push(("you".into(), self.score, true)),
                    }
                    self.rank();
                }
                done = Some(self.score);
                sound(Fx::Curtain, 0.35, 1.3);
            }
        } else if self.state == State::Idle {
            // a few for show
            self.pop -= dt;
            if self.pop <= 0. {
                self.pop = 0.55 + self.rng.f32() * 0.5;
                let gold = self.rng.f32() < 0.12;
                self.throw(if gold { What::Gold } else { What::Corn });
            }
        }
        // the lid rattles
        // (springs, in small steps: on a slow computer a big one makes them wilder, not calmer)
        let n = (dt / 0.012).ceil().max(1.);
        let d = dt / n;
        for _ in 0..n as i32 {
            self.lid.1 += (-self.lid.0 * 420. - self.lid.1 * 9.) * d;
            self.lid.0 = clamp(self.lid.0 + self.lid.1 * d, -16., 0.);
            self.give.1 += (-self.give.0 * 520. - self.give.1 * 15.) * d;
            self.give.0 += self.give.1 * d;
        }

        // what's in the air
        let (half, top, mut got) = (self.half(), FLOOR - 74., vec![]);
        let catching = self.state == State::On;
        let tub = self.tub;
        self.bits.retain_mut(|b| {
            b.t += dt;
            b.v.y += G * dt * if b.what == What::Gold { 1.18 } else { 1. } * if b.t < 0.3 { 0.8 } else { 1. };
            let was = b.p;
            b.p += b.v * dt;
            b.turn += b.spin * dt;
            if b.p.x < 16. || b.p.x > W - 16. {
                b.p.x = clamp(b.p.x, 16., W - 16.);
                b.v.x *= -0.72;
            }
            // (into the top of the tub, coming down; a near miss at the rim goes in)
            if catching && b.v.y > 0. && was.y <= top + 8. && b.p.y > top - 6. && (b.p.x - tub).abs() < half + 7. {
                got.push((b.p, b.what));
                return false;
            }
            if b.p.y > FLOOR - 9. {
                got.push((vec2(b.p.x, FLOOR - 6.), if b.what == What::Burnt { What::Burnt } else { What::Corn }));
                // (told apart by where it is)
                got.last_mut().unwrap().0.y = 999.;
                return false;
            }
            true
        });
        for (p, what) in got {
            if p.y > 900. {
                // on the floor
                self.burst(vec2(p.x, FLOOR - 6.), if what == What::Burnt { 0x4a3a32 } else { CREAM }, 4);
                if catching && what != What::Burnt {
                    if self.combo >= 8 {
                        self.words.push(Word { p: vec2(p.x, FLOOR - 30.), s: "dropped".into(), t: 0., c: 0xc9a58a });
                    }
                    self.combo = 0;
                }
                continue;
            }
            self.give.1 += 130.;
            match what {
                What::Burnt => {
                    (self.combo, self.shake) = (0, 1.);
                    self.lives = self.lives.saturating_sub(1);
                    self.words.push(Word { p: p - vec2(0., 20.), s: "burnt!".into(), t: 0., c: 0xff7a5a });
                    self.burst(p, 0x5a463c, 14);
                    sound(Fx::Crunch, 0.75, 0.75);
                    sound(Fx::Thump, 0.4, 0.8);
                }
                What::Butter => {
                    self.wide = 7.;
                    self.words.push(Word { p: p - vec2(0., 20.), s: "butter!".into(), t: 0., c: 0xffdc78 });
                    self.burst(p, 0xf2c84e, 12);
                    sound(Fx::Rustle, 0.8, 1.2);
                }
                _ => {
                    self.combo += 1;
                    self.best_combo = self.best_combo.max(self.combo);
                    let n = if what == What::Gold { 50 } else { 10 } * self.times();
                    self.score += n;
                    self.words.push(Word { p: p - vec2(0., 16.), s: format!("+{n}"), t: 0., c: if what == What::Gold { 0xffd070 } else { CREAM } });
                    self.burst(p, if what == What::Gold { GOLD } else { CREAM }, if what == What::Gold { 12 } else { 5 });
                    // (each one in a row a little higher than the last)
                    sound(Fx::Pop, if what == What::Gold { 0.95 } else { 0.70 }, 1.0 + 0.045 * (self.combo.min(24) as f32));
                    if what == What::Gold {
                        sound(Fx::Rustle, 0.5, 1.3);
                    }
                    if self.combo % 8 == 0 && self.combo <= 32 {
                        self.words.push(Word { p: vec2(W / 2., 300.), s: format!("x{}", self.times()), t: -0.35, c: GOLD });
                    }
                }
            }
        }
        for c in &mut self.crumbs {
            c.t += dt;
            c.v.y += G * 0.8 * dt;
            c.p += c.v * dt;
        }
        self.crumbs.retain(|c| c.t < 0.55);
        self.words.iter_mut().for_each(|w| w.t += dt);
        self.words.retain(|w| w.t < 0.8);
        done
    }

    pub fn rank(&mut self) {
        self.bests.sort_by(|a, b| b.1.cmp(&a.1));
    }

}

impl Arcade {
    pub fn new(g: &Gpu, f: &Fonts) -> Self {
        let page = Page::new(f, (W * DOTS) as u32, (H * DOTS) as u32, DOTS);
        let tex = gpu::picture(g, &page.pixels(), page.px.width(), page.px.height(), Kind::Color, false, true);
        Self { game: Game::default(), pics: [What::Corn, What::Gold, What::Burnt, What::Butter].map(|w| kernel(f, w)), back: stage(f), page, tex, due: 0. }
    }

    /// Redrawn sixty times a second while it's being played, less when it's only being looked at
    pub fn show(&mut self, g: &Gpu, dt: f32, near: bool) {
        self.due -= dt;
        if self.due > 0. {
            return;
        }
        self.due = if self.game.state != State::Idle { 1. / 75. } else if near { 1. / 30. } else { 1. / 12. };
        paint(&mut self.page, &self.back, &self.game, &self.pics);
        gpu::repaint(g, self.tex, &self.page.pixels(), true);
    }

}

fn paint(g: &mut Page, back: &Page, s: &Game, pics: &[Pixmap; 4]) {
    g.copy(back);
        let sh = if s.shake > 0. { vec2((s.t * 91.).sin(), (s.t * 73.).cos()) * s.shake * 7. } else { Vec2::ZERO };
        // the kettle, hung from the top
        let k = KETTLE + sh;
        for a in [-1., 1.] {
            g.rect(k.x + a * 52. - 2., 0., 4., k.y - 30., hex(0x6b5a48));
        }
        g.round(k.x - 58., k.y - 34., 116., 62., 8., 30., hex(0x2c211c));
        g.round(k.x - 55., k.y - 31., 110., 56., 6., 28., hex(0xb9a58a));
        g.round(k.x - 55., k.y - 31., 40., 56., 6., 28., hex(0xd8c8ac));
        g.rect(k.x - 58., k.y - 34., 116., 9., hex(0x8a7458));
        let l = s.lid.0;
        g.round(k.x - 62., k.y - 46. + l, 124., 13., 6., 2., hex(0x2c211c));
        g.round(k.x - 59., k.y - 44. + l, 118., 9., 5., 1., hex(0xcdb894));
        g.oval(k.x, k.y - 49. + l, 9., 6., hex(RED));

        let tub = |g: &mut Page, x: f32, half: f32, give: f32, full: f32, pics: &[Pixmap; 4]| {
            let (top, low) = (FLOOR - 74. + give, FLOOR - 1.);
            let foot = half * 0.76;
            // (what's in it, heaped)
            let n = (5. + 9. * full) as i32;
            for i in 0..n {
                let a = i as f32 / (n - 1).max(1) as f32 * 2. - 1.;
                let up = (1. - a * a) * (4. + 22. * full);
                g.sprite(&pics[0], x + a * (half - 12.), top + 3. - up * if i % 2 == 0 { 1. } else { 0.55 }, 0.56, i as f32 * 1.9, 1.);
            }
            let at = |k: f32, y: f32| x + k * (half + (foot - half) * y);
            g.blob(&[(at(-1., 0.) - 3., top - 3.), (at(1., 0.) + 3., top - 3.), (at(1., 1.) + 3., low + 1.), (at(-1., 1.) - 3., low + 1.)], hex(0x2a0c0a));
            for i in 0..9 {
                let (a, b) = (i as f32 / 9. * 2. - 1., (i + 1) as f32 / 9. * 2. - 1.);
                g.blob(&[(at(a, 0.), top), (at(b, 0.), top), (at(b, 1.), low), (at(a, 1.), low)], hex(if i % 2 == 0 { RED } else { CREAM }));
            }
            g.rect(at(-1., 0.) - 4., top - 5., (half + 4.) * 2., 8., hex(CREAM));
        };
        let full = clamp(s.score as f32 / 3000., 0., 1.);
        if s.state != State::Idle {
            tub(g, s.tub + sh.x, s.half(), s.give.0, full, pics);
        }
        for b in &s.bits {
            let pic = match b.what { What::Corn => 0, What::Gold => 1, What::Burnt => 2, What::Butter => 3 };
            let size = clamp(b.t / 0.10, 0.3, 1.) * if b.what == What::Gold { 0.80 } else { 0.72 };
            g.sprite(&pics[pic], b.p.x + sh.x, b.p.y + sh.y, size, b.turn, 1.);
        }
        for c in &s.crumbs {
            g.oval(c.p.x, c.p.y, c.r, c.r, fade(c.c, 1. - c.t / 0.55));
        }
        for w in &s.words {
            let k = clamp(w.t / 0.8, 0., 1.);
            let big = w.s.starts_with('x');
            let size = if big { 110. } else if w.s.starts_with('+') { 26. } else { 30. };
            // (all of it on the screen, wherever it happened)
            let half = g.fonts.width("alfa", size, &w.s, 0.) / 2. + 12.;
            let x = clamp(w.p.x, half, W - half);
            g.text("alfa", size, &w.s, x + 2., w.p.y - 40. * k + 2., fade(0x180606, (1. - k * k) * 0.8), At::Mid, 0.);
            g.text("alfa", size, &w.s, x, w.p.y - 40. * k, fade(w.c, (1. - k * k) * if big { 0.85 } else { 1. }), At::Mid, 0.);
        }

        match s.state {
            State::Ready | State::On => {
                g.text("interb", 34., &commas(s.score), 22., 44., hex(CREAM), At::Left, 0.);
                if s.combo >= 8 {
                    g.text("interb", 20., &format!("x{}", s.times()), 22., 70., hex(GOLD), At::Left, 0.);
                }
                let secs = s.left.max(0.).ceil() as i32;
                g.text("interb", 34., &format!("{}:{:02}", secs / 60, secs % 60), W - 22., 44., hex(if s.left < 10. && s.state == State::On { 0xff7a5a } else { CREAM }), At::Right, 0.);
                for i in 0..3 {
                    g.sprite(&pics[if i < s.lives as i32 { 0 } else { 2 }], W - 34. - i as f32 * 30., 66., 0.46, 0.3 * i as f32, if i < s.lives as i32 { 1. } else { 0.6 });
                }
                if s.wide > 0. {
                    g.rect(s.tub - 40., FLOOR + 14., 80. * s.wide / 7., 5., hex(0xf2c84e));
                }
                if s.state == State::Ready {
                    let k = 3 - ((s.t / 0.7) as i32).min(2);
                    let u = (s.t / 0.7).fract();
                    g.text("alfa", 150. - 30. * u, &k.to_string(), W / 2., 380., fade(CREAM, 1. - u * u), At::Mid, 0.);
                }
            }
            State::Idle => {
                let bob = (s.t * 1.7).sin() * 4.;
                for (t, y, c) in [("KERNEL", 268., CREAM), ("PANIC", 346., GOLD)] {
                    g.text("alfa", 88., t, W / 2. + 5., y + bob + 5., hex(0x140505), At::Mid, 0.);
                    g.text("alfa", 88., t, W / 2., y + bob, hex(c), At::Mid, 0.);
                }
                list(g, &s.bests, 392.);
                if (s.t * 0.9).fract() < 0.72 {
                    g.text("interb", 24., "Press to play", W / 2., 582., hex(CREAM), At::Mid, 0.);
                }
            }
            State::Over => {
                let k = clamp(s.t / 0.4, 0., 1.);
                g.rect(0., 0., W, H, fade(0x120506, 0.72 * k));
                let head = if s.lives == 0 { "ALL BURNT" } else { "FILM'S ON" };
                g.text("alfa", 62., head, W / 2., 130. + 20. * (1. - k), fade(CREAM, k), At::Mid, W - 60.);
                // (counted up)
                let n = (s.score as f32 * clamp((s.t - 0.3) / 0.9, 0., 1.)) as u32;
                g.text("interb", 84., &commas(n), W / 2., 232., fade(GOLD, k), At::Mid, W - 60.);
                let line = if s.record && s.score > 0 { "your best yet".to_string() } else { format!("{} in a row", s.best_combo) };
                g.text("inter", 24., &line, W / 2., 272., fade(CREAM, k * 0.85), At::Mid, 0.);
                if s.t > 0.8 {
                    list(g, &s.bests, 338.);
                }
                if s.t > 1.2 && (s.t * 0.9).fract() < 0.72 {
                    g.text("interb", 24., "Press to play again", W / 2., 572., hex(CREAM), At::Mid, 0.);
                }
            }
        }
    }

/// you and your friends, best first
fn list(g: &mut Page, bests: &[Best], y: f32) {
    if bests.is_empty() {
        g.text("inter", 22., "Nobody's played yet", W / 2., y + 40., fade(CREAM, 0.7), At::Mid, 0.);
        return;
    }
    for (i, (name, n, you)) in bests.iter().take(4).enumerate() {
        let (y, c) = (y + 18. + i as f32 * 37., if *you { GOLD } else { CREAM });
        g.text("interb", 22., &(i + 1).to_string(), 118., y, fade(c, 0.6), At::Left, 0.);
        g.text("interb", 24., name, 150., y, hex(c), At::Left, 170.);
        g.text("interb", 24., &commas(*n), W - 118., y, hex(c), At::Right, 0.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// however slow the computer, nothing on it gets out of hand
    #[test]
    fn slow_computers_too() {
        for dt in [0.004, 0.03, 0.05, 0.12, 0.25] {
            let mut g = Game { rng: fastrand::Rng::with_seed(5), t: 1., ..Default::default() };
            g.step(dt, Some(Play { go: true, ..Default::default() }), &mut |_, _, _| {});
            for i in 0..(70. / dt) as i32 {
                g.step(dt, Some(Play { push: (i as f32 * dt * 0.9).sin().signum(), go: i % 200 == 0, ..Default::default() }), &mut |_, _, _| {});
                assert!(g.give.0.abs() < 60. && g.lid.0.abs() < 40., "at {dt}: {:?} {:?}", g.give, g.lid);
            }
        }
    }

    /// played by somebody who goes to wherever the lowest good one is: it ends when it should, and they've scored
    fn play(seed: u64, clever: bool) -> (f32, u32, u32) {
        let mut g = Game { rng: fastrand::Rng::with_seed(seed), ..Default::default() };
        let dt = 1. / 60.;
        let mut end = None;
        let mut t = 0.;
        g.t = 1.;
        g.step(dt, Some(Play { go: true, ..Default::default() }), &mut |_, _, _| {});
        assert_eq!(g.state, State::Ready);
        while end.is_none() && t < 90. {
            let push = if clever { g.knack() } else { 0. };
            end = g.step(dt, Some(Play { push, ..Default::default() }), &mut |_, _, _| {});
            assert!(g.tub > 40. && g.tub < W - 40. && g.bits.len() < 60);
            t += dt;
        }
        (t, end.unwrap(), g.lives)
    }
    #[test]
    fn a_minute_is_a_minute() {
        let mut all = vec![];
        for seed in 0..12 {
            let (t, score, lives) = play(seed, true);
            assert!(t < 63. && (t > 61. || lives == 0), "{t} {lives}");
            all.push(score);
            let (_, idle, _) = play(seed, false);
            assert!(score > idle, "{score} against {idle} standing still");
        }
        all.sort();
        println!("{all:?}");
        // (worth playing: a fair hand gets somewhere, and nobody's in the millions)
        assert!(all[6] > 700 && all[11] < 9000, "{all:?}");
    }
    /// what it looks like: `PACK=cinema.pack cargo test pictures -- --ignored`
    #[test]
    #[ignore]
    fn pictures() {
        let f = Fonts::new(&crate::pack::Pack::open(std::path::Path::new(&std::env::var("PACK").unwrap())).unwrap()).unwrap();
        let (back, pics) = (stage(&f), [What::Corn, What::Gold, What::Burnt, What::Butter].map(|w| kernel(&f, w)));
        let mut page = Page::new(&f, (W * DOTS) as u32, (H * DOTS) as u32, DOTS);
        let mut g = Game { rng: fastrand::Rng::with_seed(4), bests: vec![("alia".into(), 1840, false), ("mari".into(), 1210, false), ("you".into(), 960, true)], ..Default::default() };
        let mut n = 0;
        let mut run = |g: &mut Game, secs: f32, go: bool, name: &str| {
            for i in 0..(secs * 60.) as i32 {
                let to = g.bits.iter().filter(|b| b.v.y > 0. && b.what != What::Burnt).max_by(|a, b| a.p.y.total_cmp(&b.p.y)).map_or(W / 2., |b| b.p.x + b.v.x * 0.1);
                let push = ((to - g.tub) / 40.).clamp(-1., 1.);
                g.step(1. / 60., Some(Play { push, go: go && i == 0, ..Default::default() }), &mut |_, _, _| {});
                n += 1;
            }
            paint(&mut page, &back, g, &pics);
            page.px.save_png(format!("/tmp/arc_{name}.png")).unwrap();
        };
        run(&mut g, 3., false, "a");
        run(&mut g, 1., true, "b");
        run(&mut g, 14., false, "c");
        run(&mut g, 36.2, false, "d");
        run(&mut g, 6., false, "e");
        run(&mut g, 5.0, false, "f");
    }
    #[test]
    fn only_a_better_one_counts() {
        let mut g = Game { bests: vec![("alia".into(), 500, false), ("you".into(), 300, true)], ..Default::default() };
        (g.state, g.left, g.score) = (State::On, 0.001, 250);
        assert_eq!(g.step(0.02, None, &mut |_, _, _| {}), Some(250));
        assert!(!g.record && g.bests[0].1 == 500 && g.yours() == 300);
        (g.state, g.left, g.score) = (State::On, 0.001, 900);
        assert_eq!(g.step(0.02, None, &mut |_, _, _| {}), Some(900));
        assert!(g.record && g.bests[0] == ("you".into(), 900, true));
        assert_eq!(commas(1234567), "1,234,567");
    }
}
