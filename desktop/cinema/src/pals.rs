//! Friends in the building. The app hears where they are (a few times a second) and passes it on; here they get
//! legs again: their steps, what they're holding, their name on a scrap of paper, and whatever they've just said.
use crate::doll::{Guest, Wear};
use crate::held;
use crate::sack::{Act, Sack};
use crate::scene::clamp;
use crate::sound::Fx;
use crate::visit::{Doing, Snack};
use glam::{Mat4, Quat, Vec3, vec3};
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

/// News of a friend, from the app
#[derive(Clone, Debug)]
pub enum Word {
    /// in the building (or changed their clothes): how they're dressed, and their own picture for the shirt
    In { id: String, name: String, wear: Option<String>, photo: Option<(u32, Vec<u8>)> },
    /// gone home
    Off(String),
    /// through a door you're not through
    Gone(String),
    At(String, Vec<f32>),
    Say(String, String),
}

/// Where somebody is and what they're up to: what goes down the line, in this order
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Now {
    /// in the room with the film, or out here
    pub room: bool,
    pub at: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub sat: bool,
    /// how many times they've jumped and waved (round and round, 0 to 7), so none is missed
    pub hops: u8,
    pub waves: u8,
    pub snack: Option<(Snack, f32)>,
    pub munch: f32,
    /// which bench, or which seat
    pub spot: Option<usize>,
    /// (these came later: a copy from before doesn't send them)
    pub doing: Doing,
    pub fives: u8,
    pub tosses: u8,
}
impl Now {
    pub fn write(&self) -> Vec<f32> {
        let r = |v: f32| (v * 1000.).round() / 1000.;
        let what = self.snack.map_or(0., |s| 1. + Snack::ALL.iter().position(|a| a.0 == s.0).unwrap_or(0) as f32);
        vec![
            self.room as u8 as f32, r(self.at.x), r(self.at.y), r(self.at.z), r((self.yaw + PI).rem_euclid(TAU) - PI), r(self.pitch), self.sat as u8 as f32,
            self.hops as f32, self.waves as f32, what, r(self.snack.map_or(0., |s| s.1)), r(self.munch), self.spot.map_or(-1., |n| n as f32),
            self.doing as u8 as f32, self.fives as f32, self.tosses as f32,
        ]
    }
    pub fn read(s: &[f32]) -> Option<Self> {
        if s.len() < 13 || s.iter().any(|v| !v.is_finite()) {
            return None;
        }
        // (nobody's outside the building, whatever they say)
        let at = vec3(s[1].clamp(-8., 22.), s[2].clamp(0., 4.), s[3].clamp(-15., 0.5));
        let n = |v: f32| v.clamp(0., 7.) as u8;
        Some(Self {
            room: s[0] > 0.5, at, yaw: s[4], pitch: s[5].clamp(-1.4, 1.4), sat: s[6] > 0.5, hops: n(s[7]), waves: n(s[8]),
            snack: (s[9] >= 1.).then(|| Snack::ALL.get(s[9] as usize - 1)).flatten().map(|a| (a.0, s[10].clamp(0., 1.))),
            munch: s[11].clamp(0., 1.), spot: (s[12] >= 0.).then_some(s[12] as usize),
            doing: match s.get(13) { Some(&1.) => Doing::Dance, Some(&2.) => Doing::Clap, Some(&3.) => Doing::Stroke, Some(&4.) => Doing::Play, Some(&5.) => Doing::Steal, _ => Doing::Nothing },
            fives: n(s.get(14).copied().unwrap_or(0.)), tosses: n(s.get(15).copied().unwrap_or(0.)),
        })
    }
}

/// they're drawn this far behind what's been heard, so there's always somewhere for them to be going
const BEHIND: f32 = 0.17;
const SEAT: f32 = 0.46;
/// a little bigger than the people who work here (you feel that tall yourself)
const BIG: f32 = 1.16;

pub struct Pal {
    pub id: String,
    pub name: String,
    wear: Arc<Wear>,
    sack: Option<Sack>,
    heard: VecDeque<(f32, Now)>,
    t: f32,
    pub now: Option<Now>,
    vel: Vec3,
    big: f32,
    wave: f32,
    chew: f32,
    swing: held::Swing,
    /// what they've just said, and how much longer it's up for
    pub said: Option<(String, f32)>,
    /// a hand up to yours: where, how far through; they've just put it up; they've just thrown some popcorn (from where, which way)
    pub five: Option<(Vec3, f32)>,
    pub fived: bool,
    pub tossed: Option<(Vec3, Vec3)>,
    throw: f32,
    /// a hand in somebody's popcorn: where that is, and how long it's been
    pub steal: Option<(Vec3, f32)>,
    /// what's in their hands: where, how much of it's left
    pub hold: Option<(Snack, Mat4, f32)>,
}

fn turn(a: f32, b: f32) -> f32 {
    (b - a + PI).rem_euclid(TAU) - PI
}

impl Pal {
    pub fn new(id: String, name: String, wear: Arc<Wear>) -> Self {
        Self { id, name, wear, sack: None, heard: VecDeque::new(), t: 0., now: None, vel: Vec3::ZERO, big: BIG, wave: 0., chew: 0., swing: Default::default(), said: None, five: None, fived: false, tossed: None, throw: 0., steal: None, hold: None }
    }
    pub fn dress(&mut self, name: String, wear: Arc<Wear>) {
        if let Some(s) = &mut self.sack {
            s.wear = wear.clone();
        }
        (self.name, self.wear) = (name, wear);
    }
    pub fn hear(&mut self, n: Now) {
        if let Some(&(t, last)) = self.heard.back() {
            // they'd been standing still: they were there till just now
            if self.t - t > 0.30 {
                self.heard.push_back((self.t - 0.12, last));
            }
            if last.room != n.room {
                self.lost();
            }
        }
        self.heard.push_back((self.t, n));
        while self.heard.len() > 40 {
            self.heard.pop_front();
        }
    }
    /// out of sight, till there's more of them
    pub fn lost(&mut self) {
        self.heard.clear();
        (self.sack, self.now, self.hold) = (None, None, None);
    }
    pub fn say(&mut self, s: String) {
        let long = 3.2 + s.chars().count() as f32 * 0.06;
        self.said = Some((s, long));
    }

    /// where they were a moment ago, between the two places heard either side of it
    fn seen(&mut self) -> Option<Now> {
        let p = self.t - BEHIND;
        while self.heard.len() > 1 && self.heard[1].0 <= p {
            self.heard.pop_front();
        }
        let (a, b) = (*self.heard.front()?, self.heard.get(1).copied());
        let Some(b) = b.filter(|b| b.1.at.distance(a.1.at) < 1.6) else { return Some(a.1) };
        let k = clamp((p - a.0) / (b.0 - a.0).max(1e-3), 0., 1.);
        let mut n = if k < 0.5 { a.1 } else { b.1 };
        n.at = a.1.at.lerp(b.1.at, k);
        n.yaw = a.1.yaw + turn(a.1.yaw, b.1.yaw) * k;
        n.pitch = a.1.pitch + (b.1.pitch - a.1.pitch) * k;
        n.munch = if b.1.munch > a.1.munch && a.1.munch > 0. { a.1.munch + (b.1.munch - a.1.munch) * k } else { n.munch };
        Some(n)
    }

    pub fn step(&mut self, dt: f32, joints: &[(String, i32, Vec3)], sound: &mut dyn FnMut(Fx, f32, Vec3)) {
        self.t += dt;
        if let Some((_, t)) = &mut self.said {
            *t -= dt;
        }
        self.said.take_if(|s| s.1 <= 0.);
        let was = self.now;
        let Some(n) = self.seen() else { return };
        self.now = Some(n);
        let moved = was.map_or(Vec3::ZERO, |w| n.at - w.at);
        if self.sack.is_none() || moved.length() > 0.9 {
            self.sack = Some(Sack::new(joints, vec3(n.at.x, 0., n.at.z), n.yaw + PI, self.wear.clone(), 11 + self.id.len() as u64));
            (self.vel, self.swing) = (Vec3::ZERO, Default::default());
        } else {
            self.vel += (vec3(moved.x, 0., moved.z) / dt.max(1e-3) - self.vel) * (1. - (-dt * 16.).exp());
        }
        let s = self.sack.as_mut().unwrap();
        s.at = vec3(n.at.x, 0., n.at.z) - self.vel * dt;
        s.drive = Some(self.vel);
        s.face = Some(n.yaw + PI);
        s.pace = 1.45;
        let floor = n.at.y;
        let ahead = Quat::from_rotation_y(n.yaw) * Quat::from_rotation_x(clamp(n.pitch + 0.05, -0.6, 0.6)) * -Vec3::Z;
        s.look = Some(vec3(n.at.x, floor + 1.05, n.at.z) + ahead * 4.);
        match (n.sat, s.act.seat()) {
            (true, None) => s.do_(Act::Sit(SEAT)),
            (false, Some(_)) => s.do_(Act::Stand),
            _ => {}
        }
        if was.is_some_and(|w| w.hops != n.hops) {
            s.jump(2.35);
            self.swing.knock(vec3(0., -0.3, 0.), vec3(1.4, 0., 0.));
        }
        if was.is_some_and(|w| w.waves != n.waves) {
            self.wave = 1.7;
        }
        self.wave = (self.wave - dt).max(0.);
        self.fived |= was.is_some_and(|w| w.fives != n.fives);
        if was.is_some_and(|w| w.tosses != n.tosses) {
            self.throw = 0.40;
        }
        for (v, on) in [(&mut s.groove, n.doing == Doing::Dance), (&mut s.clap, n.doing == Doing::Clap)] {
            *v = clamp(*v + dt * if on { 3.5 } else { -3.5 }, 0., 1.);
        }
        self.big += ((if n.sat { 1. } else { BIG }) - self.big) * (1. - (-dt * 5.).exp());

        // their hands
        let me = Quat::from_rotation_y(s.yaw);
        let base = vec3(n.at.x, floor, n.at.z);
        let head = s.head();
        let mouth = head + me * vec3(0., -0.085, 0.175);
        self.swing.step(dt, head, n.yaw, n.pitch);
        s.reach = [None; 2];
        self.hold = None;
        let g = |a: f32, b: f32| { let k = clamp((n.munch - a) / (b - a), 0., 1.); k * k * (3. - 2. * k) };
        if let Some((what, left)) = n.snack {
            let up = if n.munch <= 0. { 0. } else if n.munch < 0.60 { g(0.04, 0.38) } else { 1. - g(0.60, 0.94) };
            if what == Snack::Corn {
                let m = s.hug();
                let side = |x: f32, h: f32| m.transform_point3(vec3(0., h, 0.)) + me * vec3(x, 0., 0.02);
                let into = m.transform_point3(vec3(0., 0.20, 0.));
                s.reach = [Some((side(-0.088, 0.070), 1.)), Some((if up > 0. { into.lerp(mouth, up) } else { side(0.088, 0.052) }, 1.))];
                self.hold = Some((what, m, left));
            } else {
                let rest = base + me * vec3(-0.135, if n.sat { 0.72 } else { 0.66 }, 0.260);
                let eat = mouth + me * vec3(-0.030, if what.picked() { -0.16 } else { -0.105 }, 0.050);
                s.reach[0] = Some((if what.picked() { rest } else { rest.lerp(eat, up) }, 1.));
                if what.picked() && up > 0. {
                    s.reach[1] = Some(((s.hand(0) + Vec3::Y * 0.06).lerp(mouth, up), 1.));
                }
                let tip = self.swing.tipped() * 0.8 + vec3(if what.picked() { 0. } else { up * 0.5 }, 0., 0.);
                self.hold = Some((what, held::in_hand(what, s.hand(0), s.yaw, tip), left));
            }
        }
        if self.wave > 0. {
            let k = (self.wave * 4.).min(1.) * ((1.7 - self.wave) * 5.).min(1.);
            s.reach[1] = Some((head + me * vec3(0.27 + 0.075 * (self.wave * 13.).sin(), 0.12, 0.05), k));
        }
        if self.throw > 0. {
            // (it's news from a moment ago: straight to the end of the throw)
            let t = 1. - self.throw / 0.40;
            let ear = head + me * vec3(0.26, 0.05, -0.08);
            let out = head + me * vec3(0.10, 0.05, 0.34);
            s.reach[1] = Some((if t < 0.3 { ear } else { ear.lerp(out, clamp((t - 0.3) / 0.25, 0., 1.)) }, if t < 0.6 { 1. } else { (1. - t) / 0.4 }));
            if t >= 0.5 && t - dt / 0.40 < 0.5 {
                let up = grown(base, self.big);
                let way = Quat::from_rotation_y(n.yaw) * Quat::from_rotation_x(n.pitch) * -Vec3::Z;
                self.tossed = Some((up.transform_point3(out), way));
            }
            self.throw = (self.throw - dt).max(0.);
        }
        if n.doing == Doing::Play {
            // at the machine by the doors, both hands on it
            let small = grown(base, self.big).inverse();
            s.reach = [vec3(3.232, 0.925, -0.60), vec3(3.515 - 0.02 * (self.t * 5.).sin(), 0.975, -0.625)].map(|p| Some((small.transform_point3(p), 1.)));
            self.hold = None;
        }
        // helping themselves to somebody's popcorn (whose, the crowd knows)
        if n.doing != Doing::Steal {
            self.steal = None;
        }
        if let Some((at, t)) = &mut self.steal {
            *t += dt;
            let to = grown(base, self.big).inverse().transform_point3(*at);
            let (into, eat) = crate::visit::helped(*t);
            let i = if self.hold.is_none() && (to - base).dot(me * Vec3::X) < 0. { 0 } else { 1 };
            let lap = base + me * vec3(if i == 0 { -0.12 } else { 0.12 }, 0.62, 0.20);
            s.reach[i] = Some((lap.lerp(to, into).lerp(mouth, eat), into.max(eat).min(1.)));
            s.look = Some(*at - Vec3::Y * 0.1).filter(|_| *t < 0.8).or(s.look);
        }
        if let Some((at, k)) = &mut self.five {
            *k += dt / 0.95;
            let to = grown(base, self.big).inverse().transform_point3(*at);
            let w = crate::crowd::up_and_back(*k);
            s.reach[1] = Some((s.spot(2, vec3(0.2, 0.75, 0.1)).lerp(to, w), w.min(1.)));
        }
        self.five.take_if(|f| f.1 >= 1.);
        self.chew += ((n.munch > 0.60) as u8 as f32 - self.chew) * (1. - (-dt * 9.).exp());
        s.chew = self.chew;
        s.step(dt, floor);
        for (f, v) in s.noise.drain(..) {
            sound(f, v * 0.8, n.at);
        }
        // as big as they feel
        let m = grown(base, self.big);
        if let Some(h) = &mut self.hold {
            h.1 = m * h.1;
        }
    }

    pub fn guest(&self) -> Option<Guest> {
        let (n, s) = (self.now?, self.sack.as_ref()?);
        let m = grown(n.at, self.big);
        let mut g = s.guest(n.at.y);
        if self.five.is_some() || self.steal.is_some() || n.doing == Doing::Play {
            crate::crowd::stretch(&mut g, s);
        }
        g.bones = g.bones.map(|b| m * b);
        Some(g)
    }
    /// some popcorn, on the head
    pub fn bump(&mut self, push: Vec3) {
        if let Some(s) = &mut self.sack {
            s.nudge(push * 1.1);
        }
    }
    /// where their eyes are, near enough
    pub fn eyes(&self) -> Option<Vec3> {
        let (n, s) = (self.now?, self.sack.as_ref()?);
        Some(grown(n.at, self.big).transform_point3(s.head() + Vec3::Y * 0.02))
    }
    /// just over their head: where their name goes
    pub fn over(&self) -> Option<Vec3> {
        let (n, s) = (self.now?, self.sack.as_ref()?);
        Some(grown(n.at, self.big).transform_point3(s.head() + Vec3::Y * 0.30))
    }
}

/// bigger, from their feet up
pub fn grown(foot: Vec3, k: f32) -> Mat4 {
    Mat4::from_translation(foot) * Mat4::from_scale(Vec3::splat(k)) * Mat4::from_translation(-foot)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32) -> Now {
        Now { at: vec3(x, 0., -5.), ..Default::default() }
    }

    #[test]
    fn it_reads_back_what_was_written() {
        let n = Now { room: true, at: vec3(1.25, 1.44, -9.5), yaw: -2.5, pitch: 0.25, sat: true, hops: 3, waves: 7, snack: Some((Snack::Choc, 0.5)), munch: 0.4, spot: Some(12), doing: Doing::Clap, fives: 5, tosses: 2 };
        assert_eq!(Now::read(&n.write()), Some(n));
        assert_eq!(Now::read(&Now::default().write()), Some(Now::default()));
        assert_eq!(Now::read(&[1., 2.]), None);
        assert_eq!(Now::read(&[f32::NAN; 13]), None);
        // (whatever's sent, nobody ends up on the moon)
        let far = Now::read(&[0., 900., 900., 900., 0., 9., 0., 900., -5., 99., 9., 9., -1.]).unwrap();
        assert!(far.at.length() < 30. && far.snack.is_none() && far.hops == 7);
    }

    /// eight places a second, a little unevenly: they still walk smoothly, and end up where they are
    #[test]
    fn they_walk_smoothly() {
        let mut p = Pal::new("a".into(), "alia".into(), Arc::new(Wear::default()));
        let (mut last, mut worst, mut sent) = (None::<f32>, 0f32, 0f32);
        for i in 0..180 {
            let t = i as f32 / 60.;
            if t >= sent {
                p.hear(at(t.min(2.) * 1.5));
                sent += if i % 2 == 0 { 0.11 } else { 0.15 };
            }
            p.t += 1. / 60.;
            let x = p.seen().unwrap().at.x;
            if let Some(l) = last {
                worst = worst.max(x - l);
                assert!(x >= l - 1e-4, "they stepped back");
            }
            last = Some(x);
        }
        assert!((last.unwrap() - 3.).abs() < 0.01);
        // (1.5 metres a second is 0.025 a frame)
        assert!(worst < 0.055, "they jumped: {worst}");
    }

    #[test]
    fn standing_still_isnt_a_long_slow_slide() {
        let mut p = Pal::new("a".into(), "alia".into(), Arc::new(Wear::default()));
        p.hear(at(0.));
        p.t = 5.;
        p.hear(at(0.2));
        assert!(p.seen().unwrap().at.x < 0.01);
        p.t = 5.3;
        assert!((p.seen().unwrap().at.x - 0.2).abs() < 0.01);
    }
}
