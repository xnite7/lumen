//! The show: turns the film's picture into light, with some sense.
//!
//! - every lamp and key has its own spot in the picture, not one colour for all
//! - a cut is a cut: the lights jump with it. Inside a scene they drift.
//! - colour counts for more than grey, so a red dress in a grey street is what the room picks up;
//!   plain white becomes lamp light, never hospital light
//! - a dark scene is a dark room, and a black moment between scenes doesn't blink
//! - strobes are held down (three flashes a second is the line for people they make ill)
//! - pause, and the room comes up; the credits bring it up slowly, like a cinema does

use crate::picture::{lum, Bars, Picture, H, W};

/// The picture as light comes off it: 16 x 9 patches
pub const CW: usize = 16;
pub const CH: usize = 9;
const N: usize = CW * CH;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    Film,
    Paused,
    Credits,
    /// the film can't be seen (something's in front of it)
    Away,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Feel {
    Calm,
    Film,
    Vivid,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Options {
    pub feel: Feel,
    /// 0.1..1
    pub bright: f32,
    /// the room comes up when it's paused
    pub pause: bool,
    /// and for the credits
    pub credits: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self { feel: Feel::Film, bright: 0.8, pause: true, credits: true }
    }
}

/// What one lamp, key or zone should be: the colour (light, its strongest part at 1) and how bright, as eyes see it (0..1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lit {
    pub rgb: [f32; 3],
    pub level: f32,
}
impl Lit {
    pub const OFF: Lit = Lit { rgb: [1., 0.72, 0.42], level: 0. };
    /// for keys and mice: 0..255 each. Their lamps are dimmed by switching, so that's light, not screen values;
    /// a little fuller at the dark end than it should be, or they'd just look off.
    pub fn rgb8(&self) -> [u8; 3] {
        let v = self.level.clamp(0., 1.).powf(1.7);
        self.rgb.map(|c| (c * v * 255.).round().clamp(0., 255.) as u8)
    }
    fn light(&self) -> [f32; 3] {
        let v = self.level.powf(2.2);
        self.rgb.map(|c| c * v)
    }
    fn of(l: [f32; 3]) -> Lit {
        let m = l[0].max(l[1]).max(l[2]);
        if m < 1e-6 {
            return Lit::OFF;
        }
        Lit { rgb: l.map(|c| c / m), level: m.powf(1. / 2.2).min(1.) }
    }
    fn mix(a: Lit, b: Lit, t: f32) -> Lit {
        if t <= 0. {
            return a;
        }
        if t >= 1. {
            return b;
        }
        let (x, y) = (a.light(), b.light());
        Lit::of(std::array::from_fn(|k| x[k] + (y[k] - x[k]) * t))
    }
}

/// Where a lamp looks: patches of the picture and how much each counts. Made once per lamp.
#[derive(Clone, Debug)]
pub struct Spot {
    at: Vec<(u8, f32)>,
    /// how bright this one may get next to the others (behind you: less)
    pub share: f32,
}
impl Spot {
    /// u: 0 left .. 1 right, v: 0 top .. 1 bottom, wide: how far around that it looks (shares of the picture's width)
    pub fn new(u: f32, v: f32, wide: f32) -> Spot {
        let wide = wide.max(0.04);
        let mut at: Vec<(u8, f32)> = (0..N)
            .map(|i| {
                let (x, y) = (((i % CW) as f32 + 0.5) / CW as f32 - u, (((i / CW) as f32 + 0.5) / CH as f32 - v) * 9. / 16.);
                (i as u8, (-(x * x + y * y) / (2. * wide * wide)).exp())
            })
            .filter(|(_, w)| *w > 0.02)
            .collect();
        if at.is_empty() {
            let (x, y) = ((u.clamp(0., 0.999) * CW as f32) as usize, (v.clamp(0., 0.999) * CH as f32) as usize);
            at.push(((y * CW + x) as u8, 1.));
        }
        let s: f32 = at.iter().map(|a| a.1).sum();
        at.iter_mut().for_each(|a| a.1 /= s);
        Spot { at, share: 1. }
    }
    pub fn share(mut self, s: f32) -> Spot {
        self.share = s;
        self
    }
    /// A Hue lamp, by where it was put in the room on the Hue app's map: x left (-1) to right, y behind you (-1) to the
    /// screen's wall, z floor (-1) to ceiling. By the screen it takes the edge of the picture next to it; the further
    /// behind you, the wider it looks and the softer it is.
    pub fn room(x: f32, y: f32, z: f32) -> Spot {
        let back = ((0.6 - y) / 1.6).clamp(0., 1.);
        Spot::new((x * 0.95 + 1.) / 2., (1. - z * 0.9) / 2., 0.13 + 0.3 * back).share(1. - 0.35 * back)
    }
}

/// How the room looks at one moment. Ask it what any spot should be.
#[derive(Clone)]
pub struct Look {
    /// square roots of light (steps that look even)
    cells: [[f32; 3]; N],
    feel: Feel,
    bright: f32,
    /// how much of it is the lamp instead of the film, and the lamp
    lamp: f32,
    lamp_at: Lit,
    /// coming up at the start
    up: f32,
    pub n: u64,
}
impl Default for Look {
    fn default() -> Self {
        Look { cells: [[0.; 3]; N], feel: Feel::Film, bright: 0.8, lamp: 0., lamp_at: Lit::OFF, up: 0., n: 0 }
    }
}
impl Look {
    pub fn at(&self, s: &Spot) -> Lit {
        let (mut c, mut vs, mut level, mut vivid) = ([0f32; 3], 0f32, 0f32, 0f32);
        for (i, w) in &s.at {
            let q = self.cells[*i as usize];
            let l = q.map(|v| v * v);
            let (hi, lo) = (l[0].max(l[1]).max(l[2]), l[0].min(l[1]).min(l[2]));
            // how bright it looks; a deep blue or red counts for more than its light does
            let y = lum(l).powf(1. / 2.2);
            let chroma = if hi > 1e-5 { (hi - lo) / hi } else { 0. } * hi.powf(1. / 2.2);
            let v = w * (0.1 + chroma * 1.7 + y * 0.45);
            // (by its colour more than by its light: a fire's white heart doesn't drown the orange round it)
            let v = v * hi.max(1e-5).powf(-0.6);
            for k in 0..3 {
                c[k] += l[k] * v;
            }
            vs += v;
            level += w * y.max(chroma * 0.72);
            vivid += w * chroma;
        }
        let c = c.map(|v| v / vs.max(1e-6));
        let m = c[0].max(c[1]).max(c[2]);
        let film = if m < 1e-5 {
            Lit::OFF
        } else {
            let (deep, lift) = match self.feel {
                Feel::Calm => (1.25, 0.9),
                Feel::Film => (1.7, 1.05),
                Feel::Vivid => (2.3, 1.2),
            };
            // fuller colour: what isn't the strongest part steps back
            let mut n = c.map(|v| (v / m).powf(deep));
            let sat = 1. - n[0].min(n[1]).min(n[2]);
            // and what has next to none turns to lamp light
            let warm = (1. - sat).powi(2) * 0.85;
            for (k, to) in [1f32, 0.76, 0.48].iter().enumerate() {
                n[k] *= 1. + (to - 1.) * warm;
            }
            let m = n[0].max(n[1]).max(n[2]);
            // (the dark end drops away a little, so a dark scene is a dark room)
            let l = (level * lift).clamp(0., 1.);
            Lit { rgb: n.map(|v| v / m), level: l * (0.72 + 0.28 * (l * 2.2).min(1.)) * if vivid > 0.01 { 1. } else { 0.94 } }
        };
        let mut out = Lit::mix(film, self.lamp_at, self.lamp);
        out.level *= self.bright * s.share * self.up;
        out
    }
    pub fn all(&self, spots: &[Spot]) -> Vec<Lit> {
        spots.iter().map(|s| self.at(s)).collect()
    }
}

/// How often a thing has swung there and back in the last second
#[derive(Default)]
struct Swings {
    last: f32,
    up: bool,
    at: Vec<f32>,
}
impl Swings {
    fn step(&mut self, t: f32, v: f32, big: f32) -> usize {
        let d = v - self.last;
        if (self.up && d > 0.) || (!self.up && d < 0.) {
            self.last = v;
        } else if d.abs() > big {
            self.up = d > 0.;
            self.last = v;
            self.at.push(t);
        }
        self.at.retain(|x| t - x < 1.);
        self.at.len()
    }
}

pub struct Show {
    pub opts: Options,
    look: Look,
    bars: Bars,
    /// the picture as it was, and how much it usually moves
    was: Option<[[f32; 3]; N]>,
    target: [[f32; 3]; N],
    usual: f32,
    /// since the last cut
    cut: f32,
    t: f32,
    swings: [Swings; 6],
    /// 0..1: how hard it's holding a strobe down
    pub calm: f32,
    mood: Mood,
    since: f32,
}

impl Show {
    pub fn new(opts: Options) -> Show {
        Show {
            opts,
            look: Look::default(),
            bars: Bars::default(),
            was: None,
            target: [[0.; 3]; N],
            usual: 0.02,
            cut: 9.,
            t: 0.,
            swings: Default::default(),
            calm: 0.,
            mood: Mood::Film,
            since: 9.,
        }
    }
    pub fn look(&self) -> &Look {
        &self.look
    }
    /// was there a cut just now
    pub fn cut(&self) -> bool {
        self.cut == 0.
    }

    /// `seen`: the picture, if there's a new one
    pub fn step(&mut self, dt: f32, seen: Option<Picture>, mood: Mood) -> &Look {
        let dt = dt.clamp(0., 0.25);
        self.t += dt;
        self.cut += dt;
        self.since += dt;
        if mood != self.mood {
            self.since = 0.;
            self.mood = mood;
        }
        if let Some(p) = seen {
            let p = self.bars.cut(p);
            self.see(p);
        }
        // how quickly they follow
        let follow = match self.opts.feel {
            Feel::Calm => 0.5,
            Feel::Film => 0.2,
            Feel::Vivid => 0.085,
        };
        let moving = self.was.map_or(0., |w| apart(&w, &self.look.cells)).min(0.3) / 0.3;
        let mut tau = follow * (1. - 0.5 * moving);
        if self.cut < 0.2 {
            tau = tau.min(if self.opts.feel == Feel::Calm { 0.12 } else { 0.04 });
        }
        // a strobe: too slow to flash
        tau += self.calm * 0.55;
        for (c, to) in self.look.cells.iter_mut().zip(&self.target) {
            let down = to[0] + to[1] + to[2] < c[0] + c[1] + c[2];
            // light goes down slower than it comes up, so black between two scenes is a breath and not a blink
            let k = 1. - (-dt / (tau * if down { 1.7 } else { 1. })).exp();
            for i in 0..3 {
                c[i] += (to[i] - c[i]) * k;
            }
        }
        // the lamp
        let o = self.opts;
        let (to, lamp, secs) = match mood {
            Mood::Paused if o.pause && self.since > 0.6 => (1., Lit { rgb: LAMP, level: 0.62 }, 0.9),
            Mood::Credits if o.credits => (0.72, Lit { rgb: LAMP, level: 0.5 }, 5.),
            Mood::Away if self.since > 1.5 => (0.85, Lit { rgb: LAMP, level: 0.35 }, 1.6),
            Mood::Film | Mood::Credits => (0., self.look.lamp_at, 0.7),
            _ => (self.look.lamp, self.look.lamp_at, 1.),
        };
        let k = 1. - (-dt / secs).exp();
        self.look.lamp += (to - self.look.lamp) * k;
        if self.look.lamp < 0.002 {
            self.look.lamp = 0.;
        }
        if to > 0. {
            self.look.lamp_at = if self.look.lamp < 0.02 { lamp } else { Lit::mix(self.look.lamp_at, lamp, k) };
        }
        // the house lights going down as it starts
        self.look.up += (1. - self.look.up) * (1. - (-dt / 0.6f32).exp());
        self.look.bright = o.bright;
        self.look.feel = o.feel;
        self.look.n += 1;
        &self.look
    }

    fn see(&mut self, p: Picture) {
        // 3 x 3 dots a patch
        for (i, c) in self.target.iter_mut().enumerate() {
            let (x, y) = (i % CW * W / CW, i / CW * H / CH);
            let mut s = [0f32; 3];
            for yy in y..y + H / CH {
                for xx in x..x + W / CW {
                    let q = p.px[yy * W + xx];
                    for k in 0..3 {
                        s[k] += q[k];
                    }
                }
            }
            *c = s.map(|v| (v / (H / CH * W / CW) as f32).max(0.).sqrt().min(1.));
        }
        if let Some(was) = &self.was {
            let d = apart(was, &self.target);
            if d > 0.07 && d > self.usual * 3.5 {
                self.cut = 0.;
            }
            self.usual += (d.min(0.08) - self.usual) * 0.08;
        } else {
            self.cut = 0.;
        }
        self.was = Some(self.target);
        // flashing? the left, the middle and the right, how bright and how red
        let mut most = 0;
        for third in 0..3 {
            let (mut y, mut r, mut n) = (0., 0., 0.);
            for (i, c) in self.target.iter().enumerate() {
                if i % CW * 3 / CW == third {
                    y += lum(c.map(|v| v * v)).sqrt();
                    r += c[0] - c[2];
                    n += 1.;
                }
            }
            most = most.max(self.swings[third].step(self.t, y / n, 0.13)).max(self.swings[3 + third].step(self.t, r / n, 0.22));
        }
        // (one flash is there and back: two swings)
        let hold = ((most as f32 - 4.) / 3.).clamp(0., 1.);
        self.calm = if hold > self.calm { hold } else { (self.calm - 0.012).max(hold) };
    }
}

/// 2200 K or so: a lamp with a shade
const LAMP: [f32; 3] = [1., 0.48, 0.14];

/// how different two pictures look, 0..1
fn apart(a: &[[f32; 3]; N], b: &[[f32; 3]; N]) -> f32 {
    a.iter().zip(b).map(|(p, q)| (p[0] - q[0]).abs() + (p[1] - q[1]).abs() + (p[2] - q[2]).abs()).sum::<f32>() / (3 * N) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 1. / 30.;
    fn flat(c: [f32; 3]) -> Option<Picture> {
        Some(Picture { px: vec![c; W * H] })
    }
    fn run(s: &mut Show, secs: f32, c: [f32; 3], m: Mood) {
        for _ in 0..(secs / DT) as usize {
            s.step(DT, flat(c), m);
        }
    }
    fn middle() -> Spot {
        Spot::new(0.5, 0.5, 0.2)
    }
    #[test]
    fn each_side_gets_its_own() {
        let mut s = Show::new(Options::default());
        let p = Picture { px: (0..W * H).map(|i| if i % W < W / 2 { [0.8, 0.02, 0.02] } else { [0.02, 0.05, 0.8] }).collect() };
        for _ in 0..90 {
            s.step(DT, Some(p.clone()), Mood::Film);
        }
        let (l, r) = (s.look().at(&Spot::room(-1., 1., 0.)), s.look().at(&Spot::room(1., 1., 0.)));
        assert!(l.rgb[0] == 1. && l.rgb[2] < 0.1, "{l:?}");
        assert!(r.rgb[2] == 1. && r.rgb[0] < 0.1, "{r:?}");
        // behind you: softer
        assert!(s.look().at(&Spot::room(-1., -1., 0.)).level < l.level * 0.8);
    }
    #[test]
    fn a_cut_is_a_cut_and_a_drift_drifts() {
        let mut s = Show::new(Options::default());
        run(&mut s, 3., [0.02, 0.05, 0.3], Mood::Film);
        s.step(DT, flat([0.7, 0.3, 0.05]), Mood::Film);
        assert!(s.cut());
        for _ in 0..5 {
            s.step(DT, flat([0.7, 0.3, 0.05]), Mood::Film);
        }
        let l = s.look().at(&middle());
        assert!(l.rgb[0] == 1. && l.rgb[2] < 0.2, "a fifth of a second after the cut it's the new scene: {l:?}");
        // the same change over two seconds isn't one
        let mut s = Show::new(Options::default());
        run(&mut s, 3., [0.02, 0.05, 0.3], Mood::Film);
        for i in 0..60 {
            let k = i as f32 / 60.;
            s.step(DT, flat([0.02 + 0.68 * k, 0.05 + 0.25 * k, 0.3 - 0.25 * k]), Mood::Film);
            assert!(!s.cut(), "at {i}");
        }
    }
    #[test]
    fn colour_beats_grey_and_white_is_a_lamp() {
        let mut s = Show::new(Options::default());
        // a red dress in a grey street
        let p = Picture { px: (0..W * H).map(|i| if (20..28).contains(&(i % W)) { [0.6, 0.03, 0.04] } else { [0.25; 3] }).collect() };
        for _ in 0..90 {
            s.step(DT, Some(p.clone()), Mood::Film);
        }
        let l = s.look().at(&middle());
        assert!(l.rgb[1] < 0.42, "{l:?}");
        run(&mut s, 3., [0.7; 3], Mood::Film);
        let w = s.look().at(&middle());
        assert!(w.rgb[0] == 1. && (0.7..0.9).contains(&w.rgb[1]) && (0.4..0.7).contains(&w.rgb[2]), "{w:?}");
    }
    #[test]
    fn dark_is_dark_and_black_doesnt_blink() {
        let mut s = Show::new(Options::default());
        run(&mut s, 4., [0.002, 0.002, 0.003], Mood::Film);
        assert!(s.look().at(&middle()).level < 0.1, "{:?}", s.look().at(&middle()));
        run(&mut s, 3., [0.4, 0.2, 0.1], Mood::Film);
        let before = s.look().at(&middle()).level;
        // two black frames
        s.step(DT, flat([0.; 3]), Mood::Film);
        let l = s.step(DT, flat([0.; 3]), Mood::Film).at(&middle()).level;
        assert!(l > before * 0.25, "{l} of {before}");
    }
    #[test]
    fn strobes_are_held_down() {
        let swing = |hz: f32| {
            let mut s = Show::new(Options { feel: Feel::Vivid, ..Default::default() });
            let (mut lo, mut hi) = (1f32, 0f32);
            for i in 0..240 {
                let on = (i as f32 * DT * hz * 2.) as usize % 2 == 0;
                let l = s.step(DT, flat(if on { [0.9; 3] } else { [0.01; 3] }), Mood::Film).at(&middle()).level;
                if i > 120 {
                    (lo, hi) = (lo.min(l), hi.max(l));
                }
            }
            (hi - lo, s.calm)
        };
        let (slow, c) = swing(1.);
        assert!(slow > 0.5 && c < 0.2, "one a second is a film: {slow} {c}");
        for hz in [5., 8., 12.] {
            let (fast, c) = swing(hz);
            assert!(fast < 0.3 && c > 0.9, "{hz} a second: swings {fast}, held {c}");
        }
    }
    #[test]
    fn pause_credits_and_back() {
        let mut s = Show::new(Options::default());
        run(&mut s, 3., [0.01, 0.02, 0.12], Mood::Film);
        let film = s.look().at(&middle());
        s.step(DT, None, Mood::Paused);
        assert!((s.look().at(&middle()).level - film.level).abs() < 0.05, "not at once");
        run(&mut s, 5., [0.01, 0.02, 0.12], Mood::Paused);
        let lamp = s.look().at(&middle());
        assert!(lamp.rgb[0] == 1. && lamp.rgb[2] < 0.3 && lamp.level > 0.4, "{lamp:?}");
        run(&mut s, 5., [0.01, 0.02, 0.12], Mood::Film);
        let back = s.look().at(&middle());
        assert!(back.rgb[2] == 1. && (back.level - film.level).abs() < 0.03, "{back:?}");
        // the credits: slowly
        run(&mut s, 1., [0.; 3], Mood::Credits);
        let soon = s.look().at(&middle()).level;
        run(&mut s, 15., [0.; 3], Mood::Credits);
        assert!(soon < s.look().at(&middle()).level * 0.7);
        // and not for who doesn't want it
        s.opts.credits = false;
        run(&mut s, 8., [0.; 3], Mood::Credits);
        assert!(s.look().at(&middle()).level < 0.1);
    }
    #[test]
    fn nothing_odd_comes_out() {
        let mut s = Show::new(Options::default());
        let mut r = 7u32;
        for i in 0..3000 {
            let mut n = || {
                r = r.wrapping_mul(1664525).wrapping_add(1013904223);
                (r >> 16) as f32 / 65535.
            };
            let c = [n(), n(), n()];
            let m = [Mood::Film, Mood::Paused, Mood::Credits, Mood::Away][(n() * 3.99) as usize];
            s.step(n() * 0.4, if i % 3 == 0 { None } else { flat(c) }, m);
            for sp in [Spot::new(0., 0., 0.), Spot::new(1., 1., 9.), Spot::new(-3., 7., 0.01), Spot::room(0., 0., 0.)] {
                let l = s.look().at(&sp);
                assert!(l.level.is_finite() && (0. ..=1.).contains(&l.level) && l.rgb.iter().all(|v| v.is_finite() && (0. ..=1.0001).contains(v)), "{l:?}");
            }
        }
    }
}
