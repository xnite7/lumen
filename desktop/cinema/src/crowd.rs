//! Who's in tonight: you, someone on the popcorn, someone on the doors, and a few in the seats (who'd like to see the film).
use crate::cat::Cat;
use crate::held;
use crate::pals::{Pal, Word, grown};
use crate::tags::Tag;
use crate::doll::{Cloth, Guest, Wear, hex};
use crate::sack::{Act, Sack};
use crate::scene::{Info, Look, clamp};
use crate::toss::{Head, Toss};
use crate::visit::{self, Doing, Snack};
use crate::sound::Fx;
use glam::{EulerRot, Mat4, Quat, Vec3, vec3};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq)]
enum Job {
    /// serves the popcorn
    Counter,
    /// tears the tickets
    Doors,
    /// here for the film
    Seat(usize),
    /// waiting for theirs, on a bench
    Wait(usize),
    /// coming and going: in off the street, a ticket, something to eat, a film, home
    Stroll,
    /// you
    You,
}

/// how someone's evening is going, when there's somebody standing in front of it
#[derive(Clone, Copy, PartialEq, Debug)]
enum Mood {
    Fine,
    /// a look, and what are you doing
    Look,
    /// leaning round for a bit of the picture
    Peek,
    /// close to tears
    Sulk,
    /// off home, muttering
    Going,
}

struct Person {
    s: Sack,
    job: Job,
    floor: f32,
    home: Vec3,
    /// said hello already
    met: bool,
    next: f32,
    busy: f32,
    mood: Mood,
    /// how long like this, and how long they've been able to see again
    t: f32,
    clear: f32,
    /// leaning which way, and how far
    way: f32,
    path: std::collections::VecDeque<Vec3>,
    /// until the next thing they mutter
    hum: f32,
    /// waiting for you to get out of the way
    wait: f32,
    /// hit by popcorn: how much longer it bothers them, how many times now, and how far through throwing some back
    hit: f32,
    pelted: u8,
    throw: f32,
    five: Option<(Vec3, f32)>,
    /// where next, how long to stay there, and what to look at while they do
    plan: std::collections::VecDeque<(Vec3, f32, Vec3)>,
    gone: bool,
}
impl Person {
    fn new(s: Sack, job: Job, floor: f32, home: Vec3, next: f32) -> Self {
        Self { s, job, floor, home, met: false, next, busy: 0., mood: Mood::Fine, t: 0., clear: 0., way: 1., path: Default::default(), hum: 0., wait: 0., hit: 0., pelted: 0, throw: 0., five: None, plan: Default::default(), gone: false }
    }
    fn feel(&mut self, m: Mood) {
        if self.mood != m {
            (self.mood, self.t, self.clear, self.hum) = (m, 0., 0., 0.);
        }
    }
}

pub struct Crowd {
    all: Vec<Person>,
    /// friends who are here too
    pub pals: Vec<Pal>,
    /// the seats they've got tickets for
    kept: Vec<usize>,
    rng: fastrand::Rng,
    had: bool,
    was_room: bool,
    /// till somebody else comes in, and how many have
    next: f32,
    count: u64,
    clapped: bool,
    ticket: bool,
    pub taken: Vec<usize>,
    /// your ticket, while it's in his hands; and what's between his fingers
    pub paper: Option<Mat4>,
    pub pinch: Option<Mat4>,
    /// who's just had some of your popcorn
    pub robbed: Option<String>,
    /// what he's holding, how it's swinging, and where it is to anybody looking at him (or him, in a mirror)
    swing: held::Swing,
    pub shown: Option<(Snack, Mat4, f32)>,
    pub toss: Toss,
    pub cat: Option<Cat>,
    /// it's Christmas
    pub tree: Option<crate::xmas::Tree>,
    /// a friend's put a hand up to you: where their eyes are
    pub fived: Option<Vec3>,
    /// some of it hit you
    pub ouch: bool,
}

/// a few good outfits: skin, hair, two buttons, shirt, its edges, trousers, shoes
const LOOKS: [([(Cloth, &str); 2], [&str; 2], [(Cloth, &str); 2], (Cloth, &str), &str); 7] = [
    ([(Cloth::Knit, "c08a5c"), (Cloth::Wool, "4a2716")], ["2a1a14", "6b3a1e"], [(Cloth::Cotton, "e6dac0"), (Cloth::Rib, "b3402c")], (Cloth::Denim, "38517a"), "b8372a"),
    ([(Cloth::Knit, "d9bf98"), (Cloth::Wool, "a4481c")], ["7a1f1a", "15110f"], [(Cloth::Cotton, "27374f"), (Cloth::Rib, "d8a13c")], (Cloth::Cord, "6b4a2c"), "2b2622"),
    ([(Cloth::Knit, "7c4f31"), (Cloth::Wool, "17110f")], ["d9c9a6", "b98a3c"], [(Cloth::Cotton, "8f2f22"), (Cloth::Rib, "e8dcc0")], (Cloth::Felt, "2c2a2b"), "e4d6b6"),
    ([(Cloth::Felt, "a9b08e"), (Cloth::Wool, "e0cfa4")], ["1a1512", "1a1512"], [(Cloth::Cotton, "c98a2e"), (Cloth::Rib, "5a2f18")], (Cloth::Denim, "4c6079"), "5a2f18"),
    ([(Cloth::Knit, "e2c9ae"), (Cloth::Wool, "2b2320")], ["203a52", "15110f"], [(Cloth::Cotton, "2f5a45"), (Cloth::Rib, "2f5a45")], (Cloth::Cord, "a87a3e"), "efe4cc"),
    ([(Cloth::Knit, "9a6a48"), (Cloth::Wool, "8b8378")], ["15110f", "6b3a1e"], [(Cloth::Cotton, "efe6d2"), (Cloth::Rib, "8f1f1c")], (Cloth::Felt, "8f1f1c"), "17120f"),
    ([(Cloth::Knit, "c79c78"), (Cloth::Wool, "3a1712")], ["15110f", "15110f"], [(Cloth::Felt, "7a1a1a"), (Cloth::Rib, "d8a13c")], (Cloth::Felt, "1d1a1c"), "15110f"),
];

pub fn outfit(i: usize, picture: Option<(crate::gpu::Tex, [f32; 4])>) -> Arc<Wear> {
    let (body, eyes, top, legs, feet) = LOOKS[i % LOOKS.len()];
    let mut w = Wear { decal: picture, ..Default::default() };
    let mut set = |n: &str, c: Cloth, h: &str| { w.of.insert(n.into(), (c, hex(h))); };
    set("skin", body[0].0, body[0].1);
    set("yarn", body[1].0, body[1].1);
    set("button", Cloth::Shiny, eyes[0]);
    set("button2", Cloth::Shiny, eyes[1]);
    set("shirt", top[0].0, top[0].1);
    set("trim", top[1].0, top[1].1);
    set("trousers", legs.0, legs.1);
    set("shoe", Cloth::Felt, feet);
    set("shoe2", Cloth::Felt, feet);
    Arc::new(w)
}

/// somebody who's just turned up: no two alike
pub fn somebody(rng: &mut fastrand::Rng) -> Arc<Wear> {
    const SKIN: [&str; 9] = ["c08a5c", "d9bf98", "7c4f31", "a9b08e", "e2c9ae", "9a6a48", "c79c78", "5b3a26", "b9a3c4"];
    const HAIR: [&str; 9] = ["4a2716", "a4481c", "17110f", "e0cfa4", "2b2320", "8b8378", "3a1712", "7a2f3a", "33506b"];
    // (a top, its edges, trousers, shoes: put together by somebody who knows)
    const CLOTHES: [[&str; 4]; 11] = [
        ["e6dac0", "b3402c", "38517a", "b8372a"], ["27374f", "d8a13c", "6b4a2c", "2b2622"], ["8f2f22", "e8dcc0", "2c2a2b", "e4d6b6"], ["c98a2e", "5a2f18", "4c6079", "5a2f18"], ["2f5a45", "e8dcc0", "a87a3e", "efe4cc"], ["efe6d2", "8f1f1c", "8f1f1c", "17120f"],
        ["6d7f9c", "efe6d2", "2a2d3a", "efe4cc"], ["b56a5a", "f0dcc4", "4b3a35", "2b2622"], ["d8c9a4", "3f5a6b", "3f5a6b", "a8622c"], ["4a3550", "d8a13c", "2b2622", "d8a13c"], ["7d8a4e", "efe6d2", "5a4630", "efe4cc"],
    ];
    let mut w = Wear::default();
    let mut of = |n: &str, c: Cloth, h: &str| { w.of.insert(n.into(), (c, hex(h))); };
    let (skin, hair, c) = (SKIN[rng.usize(..SKIN.len())], HAIR[rng.usize(..HAIR.len())], CLOTHES[rng.usize(..CLOTHES.len())]);
    of("skin", if rng.u8(..6) == 0 { Cloth::Felt } else { Cloth::Knit }, skin);
    of("yarn", Cloth::Wool, hair);
    of("yarn2", Cloth::Wool, hair);
    of("button", Cloth::Shiny, ["2a1a14", "15110f", "203a52", "6b3a1e", "d9c9a6"][rng.usize(..5)]);
    of("button2", Cloth::Shiny, ["2a1a14", "15110f", "203a52", "6b3a1e"][rng.usize(..4)]);
    of("shirt", [Cloth::Cotton, Cloth::Cotton, Cloth::Knit, Cloth::Felt][rng.usize(..4)], c[0]);
    of("trim", Cloth::Rib, c[1]);
    of("trousers", [Cloth::Denim, Cloth::Cord, Cloth::Felt][rng.usize(..3)], c[2]);
    of("shoe", Cloth::Felt, c[3]);
    of("shoe2", Cloth::Felt, c[3]);
    of("beanie", Cloth::Knit, c[1]);
    of("beaniecuff", Cloth::Rib, c[1]);
    let mut pick = |k: &str, v: &str| { w.picks.insert(k.into(), v.into()); };
    pick("hair", ["mop", "bob", "curls", "bun", "mop", "bob"][rng.usize(..6)]);
    pick("eyes", ["buttons", "buttons", "beads", "big"][rng.usize(..4)]);
    pick("mouth", ["smile", "smile", "smirk", "flat"][rng.usize(..4)]);
    pick("glasses", if rng.u8(..4) == 0 { "round" } else { "none" });
    pick("tache", if rng.u8(..7) == 0 { "big" } else { "none" });
    pick("hat", if rng.u8(..5) == 0 { "beanie" } else { "none" });
    pick("top", ["tee", "jumper", "shirt"][rng.usize(..3)]);
    pick("bottom", if rng.u8(..5) == 0 { "shorts" } else { "trousers" });
    Arc::new(w)
}

/// your own seat, or a head between you and the film
fn in_the_way(i: usize, mine: Option<usize>) -> bool {
    mine.is_some_and(|m| i <= m && i % crate::show::ACROSS == m % crate::show::ACROSS)
}

impl Crowd {
    pub fn new(joints: &[(String, i32, Vec3)], info: &Info, mine: Option<usize>) -> Self {
        let mut c = Self { all: vec![], pals: vec![], kept: vec![], rng: fastrand::Rng::new(), had: false, was_room: false, next: 6., count: 0, clapped: false, robbed: None, ticket: false, taken: vec![], paper: None, pinch: None, swing: Default::default(), shown: None, toss: Default::default(), cat: None, tree: None, fived: None, ouch: false };
        let mut add = |job: Job, at: Vec3, yaw: f32, floor: f32, look: usize, seed: u64| {
            c.all.push(Person::new(Sack::new(joints, at, yaw, outfit(look, None), seed), job, floor, at, 3.));
        };
        // (on a box: the counter is taller than they are)
        add(Job::Counter, vec3(0.42, 0., -10.80), 0.1, 0.22, 5, 3);
        add(Job::Doors, vec3(5.95, 0., -8.40), -1.3, 0., 6, 4);
        // you, in whatever's to hand until you've been dressed
        c.all.push(Person::new(Sack::new(joints, vec3(0., 0., -0.9), PI, Arc::new(Wear::default()), 9), Job::You, 0., Vec3::ZERO, 0.));
        c.fill(joints, info, mine);
        // a few who've come early: a pair by the doors, somebody by themselves, whoever's round the middle
        let r = |c: &mut Self, v: &[usize]| v[c.rng.usize(..v.len())];
        let (a, b, d) = (r(&mut c, &[2, 3]), r(&mut c, &[5, 7]), r(&mut c, &[9, 0, 1]));
        let e = r(&mut c, &[12, 13, 15, 16]);
        for (k, n) in [a, a + 1, b, d, e].into_iter().enumerate() {
            let b = visit::BENCHES[n];
            let at = vec3(b.0, 0., b.1);
            let mut p = Sack::new(joints, at, b.2, somebody(&mut c.rng), 60 + k as u64);
            p.do_(if k % 2 == 1 { Act::Munch(SEAT) } else { Act::Sit(SEAT) });
            c.all.push(Person::new(p, Job::Wait(n), 0., at, 3. + 2. * k as f32));
        }
        c
    }

    /// a few people in the seats
    fn fill(&mut self, joints: &[(String, i32, Vec3)], info: &Info, mine: Option<usize>) {
        for k in self.all.iter().filter(|p| matches!(p.job, Job::Seat(_))).count()..2 {
            let i = (0..20).map(|_| self.rng.usize(5..info.spots.len().max(6))).find(|i| !self.taken.contains(i) && !self.kept.contains(i) && !in_the_way(*i, mine) && !self.taken.iter().any(|t| t.abs_diff(*i) < 2));
            let Some(i) = i else { continue };
            let s = info.spots[i];
            self.taken.push(i);
            let mut p = Sack::new(joints, vec3(s[0], 0., -(s[1] - 0.15)), 0., somebody(&mut self.rng), 20 + self.rng.u64(..1000));
            p.do_(Act::Sit(SEAT));
            p.look = Some(SCREEN);
            self.all.push(Person::new(p, Job::Seat(i), s[2], s_at(s), 2. + k as f32 * 3.));
        }
    }

    /// which places to sit are gone
    pub fn sat(&self) -> Vec<usize> {
        let pals = self.pals.iter().filter_map(|p| p.now.filter(|n| !n.room && n.sat).and_then(|n| n.spot));
        self.all.iter().filter_map(|p| if let Job::Wait(n) = p.job { Some(n) } else { None }).chain(pals).collect()
    }

    /// seats that are down: whoever's in the room and in one
    pub fn down(&self) -> Vec<usize> {
        let mut v = self.taken.clone();
        v.extend(self.pals.iter().filter_map(|p| p.now.filter(|n| n.room && n.sat).and_then(|n| n.spot)));
        v
    }
    /// friends' seats: nobody else takes those
    pub fn keep(&mut self, seats: Vec<usize>) {
        self.kept = seats;
    }

    /// a friend came in, moved, spoke or left
    pub fn hear(&mut self, w: Word, wear: impl FnOnce(Option<String>, Option<(u32, Vec<u8>)>) -> Arc<Wear>) {
        let find = |v: &mut Vec<Pal>, id: &str| v.iter().position(|p| p.id == id);
        match w {
            Word::In { id, name, wear: w, photo } => {
                let w = wear(w, photo);
                match find(&mut self.pals, &id) {
                    Some(i) => self.pals[i].dress(name, w),
                    None => self.pals.push(Pal::new(id, name, w)),
                }
            }
            Word::Off(id) => self.pals.retain(|p| p.id != id),
            Word::Gone(id) => {
                if let Some(i) = find(&mut self.pals, &id) {
                    self.pals[i].lost();
                }
            }
            Word::At(id, s) => {
                if let (Some(i), Some(n)) = (find(&mut self.pals, &id), crate::pals::Now::read(&s)) {
                    self.pals[i].hear(n);
                }
            }
            Word::Say(id, s) => {
                if let Some(i) = find(&mut self.pals, &id) {
                    self.pals[i].say(s);
                }
            }
        }
    }

    /// their names, and what they're saying (once the film's on, only what they're saying, and only just lit)
    pub fn tags(&self, l: &Look) -> Vec<Tag> {
        let q = Quat::from_euler(EulerRot::YXZ, l.yaw, l.pitch, 0.);
        let dark = if l.in_room { clamp((0.40 - l.house) / 0.30, 0., 1.) } else { 0. };
        let mut v = vec![];
        for p in &self.pals {
            let (Some(at), Some(n)) = (p.over(), p.now) else { continue };
            if n.room != l.in_room {
                continue;
            }
            let near = clamp((14. - at.distance(l.eye)) / 3., 0., 1.);
            // (in the dark, a look their way brings it up)
            let faced = clamp(((at - l.eye).normalize_or_zero().dot(q * -Vec3::Z) - 0.90) / 0.06, 0., 1.);
            let show = near * (1. - dark + dark * faced * 0.75 * (1. - l.focus));
            let light = if l.in_room { 0.50 - 0.40 * dark } else { 0.50 };
            v.push(Tag { text: p.name.clone(), said: false, at, show, light });
            if let Some((s, left)) = &p.said {
                v.push(Tag { text: s.clone(), said: true, at: at + Vec3::Y * 0.13, show: near * clamp(left / 0.4, 0., 1.), light: light * 1.15 });
            }
        }
        v
    }

    /// someone in this very seat (tests)
    pub fn put(&mut self, i: usize, joints: &[(String, i32, Vec3)], info: &Info) {
        self.make_room(Some(i));
        let s = info.spots[i];
        let mut p = Sack::new(joints, vec3(s[0], 0., -(s[1] - 0.15)), 0., outfit(3, None), 31);
        p.do_(Act::Sit(SEAT));
        p.look = Some(SCREEN);
        self.taken.push(i);
        self.all.push(Person::new(p, Job::Seat(i), s[2], s_at(s), 5.));
    }

    /// you've been dressed
    pub fn yours(&mut self, wear: Arc<Wear>) {
        if let Some(p) = self.all.iter_mut().find(|p| p.job == Job::You) {
            p.s.wear = wear;
        }
    }

    /// they never take the seat you've just bought, or one right in front of it
    pub fn make_room(&mut self, mine: Option<usize>) {
        let kept = self.kept.clone();
        self.all.retain(|p| !matches!(p.job, Job::Seat(i) if in_the_way(i, mine) || kept.contains(&i)));
        self.taken.retain(|i| !in_the_way(*i, mine) && !kept.contains(i));
        // (and nobody's on the bench a friend's just sat down on)
        let on: Vec<usize> = self.pals.iter().filter_map(|p| p.now.filter(|n| !n.room && n.sat).and_then(|n| n.spot)).collect();
        self.all.retain(|p| !matches!(p.job, Job::Wait(n) if on.contains(&n)));
    }

    /// You: the visit does the walking, this gives it legs. Where what you're holding is comes back
    fn you(&mut self, dt: f32, l: &Look, sound: &mut dyn FnMut(Fx, f32, Vec3)) -> Option<(Snack, Mat4, f32)> {
        let y = l.you;
        let p = self.all.iter_mut().find(|p| p.job == Job::You)?;
        let from = y.at - vec3(y.vel.x, 0., y.vel.z) * dt;
        if vec3(p.s.at.x - from.x, 0., p.s.at.z - from.z).length() > 1.2 {
            // (through a door)
            let w = p.s.wear.clone();
            p.s = Sack::new(&p.s.joints(), vec3(y.at.x, 0., y.at.z), y.face.unwrap_or(p.s.yaw), w, 9);
        }
        p.floor = y.at.y;
        p.s.at = vec3(from.x, 0., from.z);
        p.s.drive = Some(vec3(y.vel.x, 0., y.vel.z));
        p.s.face = y.face;
        if let Some(f) = y.face.filter(|_| y.eyes) {
            p.s.yaw = f;
        }
        p.s.pace = 1.45;
        p.s.look = y.look;
        if y.hop > 0. {
            p.s.jump(y.hop);
        }
        match (y.sat, p.s.act.seat()) {
            (true, None) => p.s.do_(Act::Sit(SEAT)),
            (false, Some(_)) => p.s.do_(Act::Stand),
            _ => {}
        }
        if p.s.act == Act::Stand && y.cheer {
            p.s.do_(Act::Hop(1));
        }
        let mut at = None;
        self.shown = None;
        self.swing.step(dt, l.eye, l.yaw, l.pitch);
        if y.hop > 0. {
            self.swing.knock(vec3(0., -0.35, 0.), vec3(1.6, 0., 0.));
        }
        p.s.reach = [None; 2];
        let me = Quat::from_rotation_y(p.s.yaw);
        self.pinch = None;
        let q = Quat::from_euler(EulerRot::YXZ, l.yaw, l.pitch, 0.);
        let half = (l.fov.to_radians() / 2.).tan();
        let g = |a: f32, b: f32| smooth((y.munch - a) / (b - a));
        if let Some((what, full)) = y.snack.filter(|_| y.eyes) {
            // sat down the tub's on his knees; anything else is held out in front, low and to one side, and swings a bit
            let sat = y.sat && what == Snack::Corn;
            let lag = Quat::from_euler(EulerRot::YXZ, l.yaw, l.pitch * if l.pitch < 0. { 0.35 } else { 0.8 }, 0.);
            let grip = held::out(what).2;
            let m = if sat {
                p.s.hug()
            } else {
                let t = l.t * 1.3;
                let sway = vec3(0.0022 * t.sin(), 0.0026 * (t * 1.7).sin(), 0.) + if y.sat { vec3(0.02, -0.035, 0.02) } else { Vec3::ZERO };
                let rest = self.swing.at(what, l.eye, lag, sway);
                if what.picked() {
                    rest
                } else {
                    // up to his mouth and back
                    let up = if y.munch <= 0. { 0. } else if y.munch < 0.60 { g(0.04, 0.38) } else { 1. - g(0.60, 0.94) };
                    let top = match what { Snack::HotDog => 0.165 * full.max(0.25), Snack::Choc => 0.17 * full.max(0.3), _ => 0.235 };
                    let r = q * Quat::from_rotation_x(1.0);
                    let there = Mat4::from_rotation_translation(r, l.eye + q * vec3(0.012, -half * 0.17 - if what.drunk() { 0.004 } else { 0.020 }, -0.17) - r * Vec3::Y * top);
                    let ((_, ra, pa), (_, rb, pb)) = (rest.to_scale_rotation_translation(), there.to_scale_rotation_translation());
                    Mat4::from_rotation_translation(ra.slerp(rb, up), pa.lerp(pb, up))
                }
            };
            let on = |v: Vec3| m.transform_point3(v);
            // where your fingers go in
            let dip = match what { Snack::Corn => 0.215 - 0.09 * (1. - full), Snack::Nachos => 0.075, Snack::Sweets => 0.150, _ => 0. };
            if what.picked() {
                let (one, two) = if sat {
                    // (hugged: a hand round each side)
                    let side = |x: f32, h: f32| on(vec3(0., h, 0.)) + me * vec3(x, 0., 0.02);
                    (side(-0.088, 0.070), side(0.088, 0.052))
                } else {
                    (on(grip), on(vec3(-grip.x - 0.010, grip.y * 0.80, grip.z)))
                };
                p.s.reach[0] = Some((one, 1.));
                let into = on(vec3(0., dip, 0.));
                let k = clamp(y.munch / 0.30, 0., 1.);
                // up into the bottom of the picture with a few in his fingers, and in
                let (show, mouth) = (l.eye + q * vec3(-0.045, -half * 0.27 + 0.002, -0.27), l.eye + q * vec3(-0.020, -half * 0.18 - 0.085, -0.18));
                let to = if y.munch <= 0. { two } else if y.munch < 0.30 { two.lerp(into, k) + Vec3::Y * 0.05 * (k * PI).sin() } else if y.munch < 0.58 { into.lerp(show, g(0.30, 0.50)) } else if y.munch < 0.74 { show.lerp(mouth, g(0.58, 0.72)) } else { mouth.lerp(two, g(0.74, 1.)) };
                p.s.reach[1] = Some((to, 1.));
            } else {
                p.s.reach[0] = Some((on(grip), 1.));
            }
            self.shown = Some((what, (!sat).then(|| held::in_hand(what, p.s.hand(0), p.s.yaw, self.swing.tipped())).unwrap_or(m), full));
            at = Some((what, m, full));
        }
        // both hands out to a tap
        if let Some(r) = y.reach {
            p.s.reach = [Some((r[0], 1.)), Some((r[1], 1.))];
            at = None;
        }
        // a wave: up beside the view, side to side
        if y.wave > 0. && y.eyes {
            let k = (y.wave * 4.).min(1.) * ((1.7 - y.wave) * 5.).min(1.);
            let low = l.eye + q * vec3(-0.34, -0.62, -0.34);
            p.s.reach[1] = Some((low.lerp(l.eye + q * vec3(-0.36 + 0.055 * (y.wave * 13.).sin(), -half * 0.14, -0.52), smooth(k)), 1.));
        }
        let held = y.snack.is_some();
        if y.eyes {
            let up = |i: usize| if i == 0 { 1. } else { -1. };
            if y.doing == Doing::Dance {
                // (arms going in the corners of your eyes)
                let b = (crate::sack::beat() * PI).sin();
                for i in if held { 1..2 } else { 0..2 } {
                    p.s.reach[i] = Some((l.eye + q * vec3(up(i) * (0.33 + 0.05 * b * up(i)), -half * 0.62 + 0.13 * b * up(i), -0.46), 1.));
                }
            } else if y.doing == Doing::Clap && !held {
                let c = (l.t * TAU * 2.1).cos();
                for i in 0..2 {
                    p.s.reach[i] = Some((l.eye + q * vec3(up(i) * (0.062 + 0.055 * (1. + c)), -half * 0.52 + 0.01 * c, -0.44), 1.));
                }
                if c < -0.8 && !self.clapped {
                    sound(Fx::Slap, 0.42, y.at);
                }
                self.clapped = c < -0.8;
            }
            if y.throw > 0. {
                // back past your ear, and away
                let rest = p.s.reach[1].map_or(l.eye + q * vec3(-0.10, -0.40, -0.40), |r| r.0);
                let (back, away) = (l.eye + q * vec3(-0.34, 0.02, -0.20), l.eye + q * vec3(-0.13, 0.03, -0.62));
                let t = y.throw;
                let to = if t < 0.34 { rest.lerp(back, smooth(t / 0.34)) } else if t < 0.58 { back.lerp(away, smooth((t - 0.34) / 0.24)) } else { away.lerp(rest, smooth((t - 0.58) / 0.42)) };
                p.s.reach[1] = Some((to, 1.));
            }
            if let (Some(k), Some(c)) = (y.stroke, &mut self.cat) {
                // down its back, and round again
                let i = if held { 1 } else { 0 };
                let (down, back) = (clamp(k / 0.68, 0., 1.), clamp((k - 0.68) / 0.32, 0., 1.));
                p.s.reach[i] = Some((if back > 0. { c.back(1.).lerp(c.back(0.), smooth(back)) + Vec3::Y * 0.07 * (back * PI).sin() } else { c.back(smooth(down)) }, 1.));
                c.stroke();
            }
            if let Some((tub, t)) = y.steal {
                let (into, eat) = visit::helped(t);
                // (whichever hand's free, and nearer)
                let i = if held || (tub - l.eye).dot(me * -Vec3::X) < 0. { 1 } else { 0 };
                let low = l.eye + me * vec3(up(i) * -0.24, -0.52, 0.26);
                let mouth = l.eye + q * vec3(up(i) * 0.020, -half * 0.18 - 0.085, -0.18);
                p.s.reach[i] = Some((low.lerp(tub - Vec3::Y * 0.02, into).lerp(mouth, eat), 1.));
                if (0.66..1.36).contains(&t) {
                    self.pinch = Some(Mat4::from_rotation_translation(me, p.s.reach[i].unwrap().0 + Vec3::Y * 0.019 + me * vec3(-0.030 * -up(i), 0., -0.026)));
                }
            }
            if let Some((to, k)) = y.five {
                let low = l.eye + q * vec3(-0.30, -0.55, -0.30);
                p.s.reach[1] = Some((low.lerp(to, up_and_back(k)), 1.));
            }
        }
        p.s.groove += ((y.doing == Doing::Dance) as u8 as f32 - p.s.groove) * (1. - (-dt * 6.).exp());
        // his ticket: taken, held up for you to see, put away. (With something in one hand it's the other one's job.)
        self.paper = None;
        if let Some(h) = y.hold {
            let one = y.snack.is_some();
            let show = Mat4::from_rotation_translation(q * Quat::from_euler(EulerRot::XYZ, -0.10, 0., if one { 0.06 } else { 0. }), l.eye + q * vec3(if one { -0.10 } else { 0. }, -half * 0.36 * 0.40, -0.36));
            let pocket = Mat4::from_scale_rotation_translation(Vec3::splat(0.7), q * Quat::from_euler(EulerRot::XYZ, -0.9, 0.5, 0.), l.eye + Quat::from_rotation_y(l.yaw) * vec3(-0.14, -0.62, -0.16));
            let mix = |a: Mat4, b: Mat4, k: f32, over: f32| {
                let ((sa, ra, pa), (sb, rb, pb)) = (a.to_scale_rotation_translation(), b.to_scale_rotation_translation());
                Mat4::from_scale_rotation_translation(sa.lerp(sb, k), ra.slerp(rb, k), pa.lerp(pb, k) + Vec3::Y * over * (k * PI).sin())
            };
            let mut m = mix(h.from, show, smooth(h.up), 0.04);
            if h.away > 0. {
                m = mix(m, pocket, smooth(h.away), 0.03);
            }
            // (a mitten's as wide as a thumb is long: from the sides, and a little behind it)
            let edge = |x: f32, y: f32| m.transform_point3(vec3(x, y, -0.018));
            if h.reach < 1. {
                // to where it's lying
                let k = smooth(h.reach);
                p.s.reach[1] = Some((p.s.hand(1).lerp(edge(0., 0.045), k), 0.4 + 0.6 * k));
                m = h.from;
            } else if one || h.away > 0. {
                p.s.reach[1] = Some((edge(-0.115, -0.045), 1.));
            } else {
                // the second hand takes the other side as it comes up
                p.s.reach[1] = Some((edge(-0.118, -0.030), 1.));
                p.s.reach[0] = Some((edge(0.118, -0.030), smooth(h.up)));
            }
            self.paper = Some(m);
        }
        p.s.chew += ((y.munch > 0.68) as u8 as f32 - p.s.chew) * (1. - (-dt * if y.munch > 0.68 { 12. } else { 1.6 }).exp());
        p.s.step(dt, p.floor);
        // (a few in his fingers on the way up)
        if y.snack.is_some_and(|s| s.0.picked()) && y.eyes && (0.27..0.70).contains(&y.munch) {
            self.pinch = Some(Mat4::from_rotation_translation(me, p.s.reach[1].map_or(p.s.hand(1), |r| r.0) + Vec3::Y * 0.019 + me * vec3(-0.030, 0., -0.026)));
        }
        for (f, v) in p.s.noise.drain(..) {
            sound(f, v, y.at);
        }
        at
    }

    pub fn step(&mut self, dt: f32, l: &Look, info: &Info, sound: &mut dyn FnMut(Fx, f32, Vec3)) -> Option<(Snack, Mat4, f32)> {
        let y = l.you;
        let corn = y.snack.is_some() && !self.had;
        let ticket = l.ticket.is_some() && !self.ticket;
        self.come(dt, l, sound);
        self.had = y.snack.is_some();
        self.ticket |= l.ticket.is_some();
        self.ouch = false;
        let bucket = self.you(dt, l, sound);
        if let Some(dir) = y.toss {
            let q = Quat::from_euler(EulerRot::YXZ, l.yaw, l.pitch, 0.);
            let from = l.eye + q * vec3(-0.13, 0.03, -0.60);
            self.toss.throw(from, l.eye + dir * 4. - from, vec3(y.vel.x, 0., y.vel.z), 0);
        }
        // your hand's up: whoever you've put it up to
        if let Some((to, k)) = y.five.filter(|f| f.1 < 0.2) {
            let them = to * 2. - l.eye;
            let far = |at: Vec3| vec3(at.x - them.x, 0., at.z - them.z).length();
            let pal = self.pals.iter_mut().filter(|p| p.five.is_none()).filter_map(|p| Some((far(p.eyes()?), p))).min_by(|a, b| a.0.total_cmp(&b.0));
            let one = self.all.iter_mut().filter(|p| p.job != Job::You && matches!(p.job, Job::Seat(_)) == l.in_room && p.five.is_none()).map(|p| (far(p.s.at), p)).min_by(|a, b| a.0.total_cmp(&b.0));
            match (pal, one) {
                (Some((d, p)), o) if d < 0.7 && o.as_ref().is_none_or(|o| d < o.0) => p.five = Some((to, k)),
                (_, Some((d, p))) if d < 0.7 => p.five = Some((to, k)),
                _ => {}
            }
        }
        let me = self.all.iter().find(|p| p.job == Job::You).map_or(y.at + Vec3::Y * 1.05, |p| p.s.head());
        for p in self.all.iter_mut().filter(|p| p.job != Job::You) {
            let seat = matches!(p.job, Job::Seat(_));
            if seat != l.in_room {
                continue;
            }
            p.next -= dt;
            p.busy -= dt;
            let near = vec3(p.s.at.x - y.at.x, 0., p.s.at.z - y.at.z).length();
            let r = self.rng.f32();
            if p.job == Job::Stroll {
                p.stroll(dt, l, me, near, sound);
            } else if seat {
                p.watch(dt, l, info, me, r, sound);
                if p.next < 0. && p.mood == Mood::Fine {
                    // somebody always nods off, but only once it's dark
                    p.s.do_(if r < 0.55 { Act::Munch(SEAT) } else if r < 0.70 && l.house < 0.3 { Act::Doze(SEAT) } else { Act::Sit(SEAT) });
                    p.next = 6. + 14. * self.rng.f32();
                }
            } else if let Job::Wait(n) = p.job {
                let b = visit::BENCHES[n];
                let out = p.s.at + vec3(b.2.sin(), 0.8, b.2.cos());
                if near < 2.6 && !p.met {
                    p.met = true;
                    p.busy = 2.2;
                }
                // you, when you come by; whoever's next to them; or nothing much
                let turn = (l.t * 0.13 + n as f32 * 0.7).fract();
                p.s.look = Some(if p.busy > 0. { me } else if turn < 0.40 { out + vec3(b.2.cos(), 0., -b.2.sin()) * if n % 2 == 0 { 0.8 } else { -0.8 } } else { out });
                if p.next < 0. {
                    p.s.do_(if r < 0.45 { Act::Munch(SEAT) } else if r < 0.60 { Act::Doze(SEAT) } else { Act::Sit(SEAT) });
                    p.next = 7. + 12. * self.rng.f32();
                }
            } else {
                p.s.look = (near < 5.2).then_some(me);
                if near < 3.6 && !p.met {
                    p.met = true;
                    p.s.do_(Act::Wave);
                    p.busy = 2.6;
                }
                if (corn && p.job == Job::Counter) || (ticket && p.job == Job::Doors && near < 9.) {
                    p.s.do_(Act::Hop(2));
                    p.busy = 2.8;
                }
                if p.busy < 0. {
                    if p.s.act != Act::Stand && !matches!(p.s.act, Act::Hop(_)) {
                        p.s.do_(Act::Stand);
                    }
                    if p.next < 0. {
                        p.next = 5. + 9. * self.rng.f32();
                        if near > 5.2 {
                            // nobody about: a little wander
                            p.s.go = Some(p.home + vec3(self.rng.f32() * 1.2 - 0.6, 0., if p.job == Job::Counter { 0. } else { self.rng.f32() * 0.8 - 0.4 }));
                        } else if r < 0.35 && p.met {
                            p.s.do_(Act::Shy);
                            p.busy = 2.4;
                        }
                    }
                }
            }
            // the film's over: a bit of clapping, some sooner than others
            let keen = l.applause > 0. && p.mood == Mood::Fine && matches!(p.job, Job::Seat(i) if i % 5 != 2);
            p.s.clap = clamp(p.s.clap + dt * if keen { 1.1 } else { -1.3 }, 0., 1.);
            p.antics(dt, me, &mut self.toss, sound);
            p.s.step(dt, p.floor);
            for (f, v) in p.s.noise.drain(..) {
                sound(f, v, p.s.at + Vec3::Y * p.floor);
            }
        }
        if let Some(j) = self.all.first().map(|p| p.s.joints()) {
            for p in &mut self.pals {
                p.step(dt, &j, sound);
                let here = p.now.is_some_and(|n| n.room == l.in_room);
                if let Some((from, way)) = p.tossed.take().filter(|_| here) {
                    self.toss.throw(from, way, Vec3::ZERO, usize::MAX);
                }
                // theirs is up, and you're who's in front of them
                if std::mem::take(&mut p.fived) && here && p.five.is_none() {
                    if let Some(e) = p.eyes() {
                        let to = l.eye - e;
                        if to.length() < 2.0 {
                            self.fived = Some(e);
                            p.five = Some((vec3((e.x + l.eye.x) / 2., (e.y + l.eye.y) / 2. + 0.03, (e.z + l.eye.z) / 2.), 0.));
                        }
                    }
                }
            }
            self.pals.iter_mut().filter(|p| p.now.is_some_and(|n| n.room != l.in_room)).for_each(|p| p.hold = None);
            // somebody's after some popcorn: whoever's is nearest them
            for n in 0..self.pals.len() {
                let p = &self.pals[n];
                if p.steal.is_some() || !p.now.is_some_and(|n| n.doing == Doing::Steal && n.sat && n.room == l.in_room) {
                    continue;
                }
                let Some(e) = p.eyes() else { continue };
                let mine = self.shown.filter(|s| s.0 == Snack::Corn && s.2 > 0. && l.you.sat).map(|s| (top(&s.1), true));
                let rest = self.pals.iter().enumerate().filter(|(m, _)| *m != n).filter_map(|(_, p)| p.hold.filter(|h| h.0 == Snack::Corn && h.2 > 0.).map(|h| (top(&h.1), false)));
                let far = |v: Vec3| vec3(v.x - e.x, 0., v.z - e.z).length();
                if let Some((at, yours)) = mine.into_iter().chain(rest).filter(|t| far(t.0) < BESIDE).min_by(|a, b| far(a.0).total_cmp(&far(b.0))) {
                    self.pals[n].steal = Some((at, 0.));
                    if yours {
                        self.robbed = Some(self.pals[n].name.clone());
                    }
                }
            }
        }
        self.popcorn(dt, l, info, sound);
        if let Some(c) = self.cat.as_mut().filter(|_| !l.in_room) {
            c.step(dt, crate::sack::CLOCK.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1000., l.eye, sound);
        }
        // their seat's anybody's now
        for p in self.all.iter().filter(|p| p.mood == Mood::Going) {
            if let Job::Seat(i) = p.job {
                self.taken.retain(|t| *t != i);
            }
        }
        self.all.retain(|p| !p.gone);
        bucket
    }

    /// now and then somebody comes in off the street, or out of a film
    fn come(&mut self, dt: f32, l: &Look, sound: &mut dyn FnMut(Fx, f32, Vec3)) {
        self.next -= dt;
        if l.in_room || self.next > 0. {
            return;
        }
        self.next = 9. + 22. * self.rng.f32();
        if self.all.iter().filter(|p| p.job == Job::Stroll).count() >= 2 {
            return;
        }
        let door = self.rng.usize(..4);
        let plan = plan(self.rng.usize(..4), door);
        // (never out of thin air: only where you can't see it happen)
        if watched(l, plan[0].0) {
            self.next = 1.5;
            return;
        }
        let Some(joints) = self.all.first().map(|p| p.s.joints()) else { return };
        self.count += 1;
        let (at, to) = (plan[0].0, plan[1].0);
        let s = Sack::new(&joints, at, (to.x - at.x).atan2(to.z - at.z), somebody(&mut self.rng), 300 + self.count);
        let mut p = Person::new(s, Job::Stroll, 0., at, 9.);
        p.s.pace = 0.85 + 0.25 * self.rng.f32();
        p.plan = plan.into_iter().skip(1).collect();
        sound(Fx::DoorShut, 0.35, at);
        self.all.push(p);
    }

    /// what's in the air, and who it lands on
    fn popcorn(&mut self, dt: f32, l: &Look, info: &Info, sound: &mut dyn FnMut(Fx, f32, Vec3)) {
        if self.was_room != l.in_room {
            self.was_room = l.in_room;
            self.toss.sweep();
        }
        if self.toss.bits.is_empty() {
            return;
        }
        let mut heads = vec![Head { at: l.eye - Vec3::Y * 0.03, foot: l.you.at.y, r: 0.16, who: 0 }];
        for (n, p) in self.all.iter().enumerate().filter(|(_, p)| p.job != Job::You && matches!(p.job, Job::Seat(_)) == l.in_room) {
            heads.push(Head { at: p.s.head() + Vec3::Y * 0.02, foot: p.floor, r: 0.19, who: 1 + n });
        }
        for (n, p) in self.pals.iter().enumerate().filter(|(_, p)| p.now.is_some_and(|n| n.room == l.in_room)) {
            if let (Some(at), Some(now)) = (p.eyes(), p.now) {
                heads.push(Head { at, foot: now.at.y, r: 0.21, who: 1000 + n });
            }
        }
        if self.tree.is_some() && !l.in_room {
            for (h, r) in [(0.62, 0.42), (1.05, 0.30), (1.45, 0.17)] {
                heads.push(Head { at: crate::xmas::AT + Vec3::Y * h, foot: h - 0.2, r, who: 900 });
            }
        }
        let (mut hits, mut falls) = (vec![], 0);
        let cat = &mut self.cat;
        self.toss.step(dt, l.in_room, info, &heads, &mut |who, from, v| hits.push((who, from, v)), &mut |at, v| {
            falls += 1;
            if let Some(c) = cat.as_mut().filter(|_| !l.in_room) {
                c.notice(at);
            }
            if falls < 3 {
                sound(Fx::Pop, 0.05 + 0.02 * v.min(3.), at);
            }
        });
        for (who, from, v) in hits {
            let push = vec3(v.x, 0., v.z).normalize_or_zero();
            match who {
                0 => {
                    self.ouch = true;
                    sound(Fx::Pat, 0.45, l.eye + push * -0.3);
                }
                1000.. => {
                    if let Some(p) = self.pals.get_mut(who - 1000) {
                        p.bump(push);
                        sound(Fx::Pat, 0.35, p.eyes().unwrap_or(l.eye));
                    }
                }
                n => {
                    if let Some(p) = self.all.get_mut(n - 1) {
                        p.pelt(push, from == 0, sound);
                    }
                }
            }
        }
    }

    /// who's near enough to touch, for a high five
    /// popcorn within reach that isn't yours: a friend's, next to you
    pub fn beside(&self, l: &Look) -> Option<(String, Vec3)> {
        let far = |v: Vec3| vec3(v.x - l.eye.x, 0., v.z - l.eye.z).length();
        self.pals.iter().filter(|p| p.now.is_some_and(|n| n.sat && n.room == l.in_room)).filter_map(|p| {
            let h = p.hold.filter(|h| h.0 == Snack::Corn && h.2 > 0.)?;
            Some((p.name.clone(), top(&h.1)))
        }).filter(|p| far(p.1) < BESIDE).min_by(|a, b| far(a.1).total_cmp(&far(b.1)))
    }
    pub fn around(&self, l: &Look) -> Vec<(String, Vec3)> {
        let near = |at: Vec3| vec3(at.x - l.eye.x, 0., at.z - l.eye.z).length() < 1.5;
        let mut v: Vec<_> = self.pals.iter().filter(|p| p.now.is_some_and(|n| n.room == l.in_room && !n.sat)).filter_map(|p| Some((p.name.clone(), p.eyes()?))).filter(|p| near(p.1)).collect();
        if !l.in_room {
            v.extend(self.all.iter().filter(|p| p.job == Job::Doors && p.five.is_none()).map(|p| ("him".to_string(), p.s.head())).filter(|p| near(p.1)));
        }
        v
    }

    /// back out in the lobby: whoever left has been replaced by the time you're in again
    pub fn again(&mut self, info: &Info, mine: Option<usize>) {
        self.all.retain(|p| !(matches!(p.job, Job::Seat(_)) && p.mood == Mood::Going));
        if let Some(j) = self.all.first().map(|p| p.s.joints()) {
            self.fill(&j, info, mine);
        }
    }

    /// what's in everybody's hands (yours, as a mirror sees it)
    pub fn held(&self, l: &Look) -> Vec<(Snack, Mat4, f32, bool)> {
        self.shown.iter().map(|(s, m, f)| (*s, if l.you.eyes { grown(l.you.at, TALLER) * *m } else { *m }, *f, l.you.eyes)).chain(self.pals.iter().filter_map(|p| p.hold.map(|(s, m, f)| (s, m, f, false)))).collect()
    }

    pub fn guests(&self, l: &Look) -> Vec<Guest> {
        let mut v: Vec<Guest> = self.all.iter().filter(|p| p.job == Job::You || matches!(p.job, Job::Seat(_)) == l.in_room).map(|p| {
            let mut g = p.s.guest(p.floor);
            if p.five.is_some() {
                stretch(&mut g, &p.s);
            }
            if p.job == Job::You && l.you.eyes {
                // (in a mirror he's as tall as you feel: his eyes where yours are)
                let foot = vec3(l.you.at.x, p.floor, l.you.at.z);
                let m = grown(foot, TALLER);
                g.bones = g.bones.map(|b| m * b);
                g.seen = 2;
            }
            g
        }).collect();
        v.extend(self.pals.iter().filter(|p| p.now.is_some_and(|n| n.room == l.in_room)).filter_map(Pal::guest));
        v.extend(self.cat.iter().filter(|_| !l.in_room).map(Cat::guest));
        v.extend(self.tree.iter().filter(|_| !l.in_room).map(|t| t.guest()));
        if let Some(p) = self.all.iter().find(|p| p.job == Job::You && l.you.eyes) {
            // you can't see your own head
            let mut g = p.s.guest(p.floor);
            let neck = p.s.spot(2, vec3(0., 0.80, -0.05));
            g.bones[3] = Mat4::from_scale_rotation_translation(Vec3::splat(1e-4), Quat::IDENTITY, neck);
            // (his arms are short. From in here they're as long as they need to be: yarn gives)
            stretch(&mut g, &p.s);
            g.seen = 1;
            g.near = l.you.reach.is_none() && (l.you.snack.is_some() || l.you.wave > 0. || l.you.hold.is_some());
            v.push(g);
        }
        v
    }
}

/// could you see it happen, if somebody were suddenly there (or not)?
fn watched(l: &Look, at: Vec3) -> bool {
    let d = at + Vec3::Y * 0.7 - l.eye;
    let ahead = Quat::from_euler(EulerRot::YXZ, l.yaw, l.pitch, 0.) * -Vec3::Z;
    d.length() < 1.5 || d.normalize_or_zero().dot(ahead) > 0.42 && d.length() < 14.
}

/// round the lobby and the hall, clear of the furniture: where to, how long there, what to look at
pub fn plan(kind: usize, door: usize) -> Vec<(Vec3, f32, Vec3)> {
    let go = |x: f32, z: f32| (vec3(x, 0., z), 0., Vec3::ZERO);
    let stay = |x: f32, z: f32, secs: f32, see: Vec3| (vec3(x, 0., z), secs, see);
    let (dx, dz) = visit::DOORS[door];
    let film = [go(dx, -7.1), go(dx, if dz > -7. { -5.98 } else { -8.22 })];
    let street = go(0.05, -0.62);
    let (a, b, c, hall) = (go(-1.95, -2.6), go(1.95, -2.75), go(2.35, -7.2), [go(4.6, -7.1), go(6.6, -7.0)]);
    let back = |v: [(Vec3, f32, Vec3); 2]| [v[1], v[0]];
    match kind {
        // a ticket, and in
        0 => [street, a, stay(-3.95, -1.18, 7., vec3(-4.9, 1.35, -1.18)), a, b, c].into_iter().chain(hall).chain(film).collect(),
        // something to eat first
        1 => [street, b, c, stay(1.70, -9.25, 6., vec3(1.4, 1.0, -10.6)), c].into_iter().chain(hall).chain(film).collect(),
        // that was a film, home now
        2 => back(film).into_iter().chain(back(hall)).chain([c, b, street]).collect(),
        // out for a minute, and back in before they miss anything
        _ => {
            let there = [go(7.42, -7.4), go(7.42, -9.45), stay(8.75, -10.35, 12., vec3(8.8, 1., -13.))];
            back(film).into_iter().chain(there).chain([there[1], there[0]]).chain(film).collect()
        }
    }
}

/// a hand going up to meet another one, and down again: how far (`k`: 0 to 1, start to finish)
pub fn up_and_back(k: f32) -> f32 {
    if k < 0.36 { smooth(k / 0.36) } else { 1. - smooth((k - 0.46) / 0.54) }
}

/// how far off somebody's popcorn can be and still be next to you
const BESIDE: f32 = 1.35;
/// the top of a tub: where a hand goes in
fn top(m: &Mat4) -> Vec3 {
    m.transform_point3(vec3(0., 0.20, 0.))
}
/// (yarn gives: an arm that's got something to reach is as long as it needs to be)
pub fn stretch(g: &mut Guest, s: &Sack) {
    for i in 0..2 {
        if let Some((to, w)) = s.reach[i] {
            let d = (to - s.hand(i)) * w;
            for (k, give) in [0.45, 0.8, 1.].into_iter().enumerate() {
                let b = &mut g.bones[4 + i * 3 + k];
                *b = Mat4::from_translation(d * give) * *b;
            }
        }
    }
}

const SEAT: f32 = 0.46;
/// how much taller you feel than they are: in a mirror you're that much bigger
const TALLER: f32 = 1.38;
/// the middle of the picture
const SCREEN: Vec3 = vec3(0., 2.02, -0.50);

impl Person {
    /// off to wherever they're going
    fn stroll(&mut self, dt: f32, l: &Look, you: Vec3, near: f32, sound: &mut dyn FnMut(Fx, f32, Vec3)) {
        self.t += dt;
        self.s.look = (near < 1.9 || self.busy > 0.).then_some(you);
        let Some(&(to, stay, see)) = self.plan.front() else {
            // (there, and nobody's looking)
            self.s.go = None;
            if !watched(l, self.s.at) {
                self.gone = true;
                sound(Fx::DoorShut, 0.35, self.s.at);
            }
            return;
        };
        let d = vec3(to.x - self.s.at.x, 0., to.z - self.s.at.z);
        // you're in the way: they'll wait, then squeeze by
        let y = vec3(l.you.at.x - self.s.at.x, 0., l.you.at.z - self.s.at.z);
        let stop = y.length() < 0.55 && y.dot(d.normalize_or_zero()) > 0.1;
        self.wait = if stop { self.wait + dt } else { (self.wait - dt).max(0.) };
        if stop && !self.met && self.wait > 0.5 {
            self.met = true;
            self.busy = 2.;
            sound(Fx::Huh, 0.5, self.s.head());
        }
        if d.length() > 0.17 {
            self.s.go = (!stop || self.wait > 1.4).then_some(to);
            self.clear = 0.;
            return;
        }
        self.s.go = None;
        self.clear += dt;
        if stay > 0. {
            self.s.look = Some(see);
            let face = (see.x - self.s.at.x).atan2(see.z - self.s.at.z);
            self.s.face = Some(face);
        }
        if self.clear >= stay {
            self.s.face = None;
            self.plan.pop_front();
        }
    }

    /// some of your popcorn, on the head
    fn pelt(&mut self, push: Vec3, yours: bool, sound: &mut dyn FnMut(Fx, f32, Vec3)) {
        let here = self.s.head();
        self.s.nudge(push * 1.1);
        sound(Fx::Pat, 0.35, here);
        if !yours || !matches!(self.mood, Mood::Fine | Mood::Look) {
            return;
        }
        if self.hit < 2.2 {
            self.pelted += 1;
            sound(if self.pelted % 3 == 1 { Fx::Huh } else { Fx::Huff }, 0.55, here);
            // (enough's enough)
            if self.pelted % 3 == 0 && self.throw <= 0. {
                self.throw = 0.0001;
            }
        }
        self.hit = 3.;
        self.next = self.next.max(3.5);
    }

    /// putting up with you: a look round after popcorn, some back if you keep it up, and a hand up to yours
    fn antics(&mut self, dt: f32, you: Vec3, toss: &mut Toss, sound: &mut dyn FnMut(Fx, f32, Vec3)) {
        let sat = self.s.act.seat().is_some();
        if self.hit > 0. {
            self.hit -= dt;
            self.s.look = Some(you);
            if self.mood == Mood::Fine && sat && !matches!(self.s.act, Act::Huh(_)) {
                self.s.do_(Act::Huh(SEAT));
            }
            if self.hit <= 0. && self.mood == Mood::Fine && sat {
                self.s.do_(Act::Sit(SEAT));
            }
        }
        let head = self.s.head();
        let to = (you - head).normalize_or(Vec3::Z);
        let side = vec3(to.z, 0., -to.x);
        if self.throw > 0. {
            let was = self.throw;
            self.throw += dt / 1.1;
            let t = self.throw;
            // (a moment to think about it first)
            let (rest, back, away) = (self.s.hand(1), head + side * 0.24 - to * 0.10 + Vec3::Y * 0.05, head + side * 0.10 + to * 0.30 + Vec3::Y * 0.05);
            let (at, k) = if t < 0.55 { (back, smooth((t - 0.15) / 0.35)) } else if t < 0.70 { (back.lerp(away, smooth((t - 0.55) / 0.15)), 1.) } else { (away.lerp(rest, smooth((t - 0.70) / 0.30)), 1. - smooth((t - 0.75) / 0.25)) };
            self.s.reach[1] = Some((at, k.max(0.)));
            if was < 0.66 && t >= 0.66 {
                let from = head + side * 0.10 + to * 0.26;
                let far = you.distance(from);
                toss.throw(from, (you - from).normalize_or(to) + Vec3::Y * (0.02 + 0.045 * far), Vec3::ZERO, usize::MAX);
                sound(Fx::Rustle, 0.4, head);
            }
            if t >= 1. {
                self.throw = 0.;
                self.s.reach[1] = None;
            }
        }
        if let Some((at, k)) = &mut self.five {
            *k += dt / 0.95;
            let (at, k) = (*at, *k);
            self.s.look = Some(you);
            self.s.reach[1] = Some((self.s.spot(2, vec3(0.2, 0.75, 0.1)).lerp(at, up_and_back(k)), up_and_back(k).min(1.)));
            if k >= 1. {
                self.five = None;
                self.s.reach[1] = None;
                self.s.do_(Act::Hop(1));
                self.busy = 1.6;
            }
        }
    }

    /// how much of the picture you're standing in front of (0 to 1), and which side of it you're more on
    fn hidden(&self, l: &Look, info: &Info) -> (f32, f32) {
        let y = &l.you;
        if y.sat {
            return (0., 0.);
        }
        let eye = self.s.head() + vec3(0., 0.02, 0.10);
        let to = vec3(SCREEN.x - eye.x, 0., SCREEN.z - eye.z);
        let far = to.length().max(0.1);
        let d = to / far;
        let rel = vec3(y.at.x - eye.x, 0., y.at.z - eye.z);
        let along = rel.dot(d);
        let across = rel.x * d.z - rel.z * d.x;
        if !(0.16..3.6).contains(&along) {
            return (0., across);
        }
        // the bottom of the picture is what goes first
        let low = eye.y + (info.screen[2] + 0.5 - eye.y) * along / far;
        let tall = clamp((y.at.y + 1.22 + 0.24 - low) / 0.30, 0., 1.);
        // (and near to, you fill more of it)
        let half = 0.20 + 0.10 / along.max(0.35);
        let wide = clamp((half + 0.16 - across.abs()) / 0.22, 0., 1.);
        (tall * wide * clamp((3.6 - along) / 1.4, 0., 1.), across)
    }

    /// Someone in a seat. All they want is to watch the film
    fn watch(&mut self, dt: f32, l: &Look, info: &Info, you: Vec3, r: f32, sound: &mut dyn FnMut(Fx, f32, Vec3)) {
        self.t += dt;
        self.hum -= dt;
        let here = self.s.at + Vec3::Y * (self.floor + 1.);
        let near = vec3(self.s.at.x - l.you.at.x, 0., self.s.at.z - l.you.at.z).length();
        let (hid, across) = if self.mood == Mood::Going { (0., 0.) } else { self.hidden(l, info) };
        let blocked = hid > 0.30;
        self.clear = if blocked { 0. } else { self.clear + dt };
        self.s.mutter += ((self.hum > 0. && matches!(self.mood, Mood::Going)) as u8 as f32 - self.s.mutter) * (1. - (-dt * 10.).exp());
        match self.mood {
            Mood::Fine => {
                // a look round when you come past
                self.s.look = Some(if near < 1.9 && l.house > 0.5 { you } else { SCREEN });
                self.t = if blocked { self.t.min(20.) } else { 0. };
                if blocked && self.t > 0.55 {
                    self.feel(Mood::Look);
                    self.s.do_(Act::Huh(SEAT));
                    sound(Fx::Huh, 0.75, here);
                }
            }
            Mood::Look => {
                self.s.look = Some(you);
                if self.hum < 0. && self.t > 1.9 {
                    self.hum = 2.6 + r;
                    sound(Fx::Huff, 0.62, here);
                    self.s.nudge(vec3(0., -0.25, 0.7));
                }
                if self.clear > 0.7 {
                    self.settle(sound, here);
                } else if self.t > 5.2 {
                    self.feel(Mood::Peek);
                    self.way = if across > 0. { 1. } else { -1. };
                    self.s.tilt = 0.;
                    self.s.do_(Act::Peek(SEAT));
                    sound(Fx::Huff, 0.35, here);
                }
            }
            Mood::Peek => {
                self.s.look = Some(SCREEN);
                // still can't see? further. still can't? the other side, then
                let want = if hid > 0.10 { 1. } else { self.s.tilt.abs() };
                if self.t > 5.4 && self.hum < 90. && blocked {
                    self.hum = 99.;
                    self.way = -self.way;
                    sound(Fx::Huff, 0.55, here);
                }
                let speed = if self.s.tilt.signum() != self.way && self.s.tilt != 0. { 1.3 } else { 0.34 };
                self.s.tilt += clamp(self.way * want.max(0.30) - self.s.tilt, -speed * dt, speed * dt);
                // a hand on you to lean round, if you're near enough
                let hand = if self.way > 0. { 0 } else { 1 };
                let side = Quat::from_rotation_y(self.s.yaw) * vec3(self.way, 0., 0.);
                self.s.reach = [None; 2];
                let on = l.you.at + Vec3::Y * 0.60 + side * 0.13;
                let from = self.s.spot(2, vec3(if hand == 0 { -0.11 } else { 0.11 }, 0.83, 0.));
                if on.distance(from) < 0.62 {
                    self.s.reach[hand] = Some((on, 0.95 * smooth(self.t / 0.8)));
                }
                // the other one holds on to the seat
                let arm = vec3(self.s.at.x, self.floor + 0.66, self.s.at.z) + side * 0.27 + Vec3::Z * 0.10;
                self.s.reach[1 - hand] = Some((arm, 0.8 * smooth(self.t / 0.6)));
                if self.clear > 1.6 && near > 1.5 {
                    self.settle(sound, here);
                } else if self.t > 12.5 {
                    self.feel(Mood::Sulk);
                    self.s.reach = [None; 2];
                    self.s.do_(Act::Sulk(SEAT));
                }
            }
            Mood::Sulk => {
                self.s.look = Some(if (self.t * 0.6).fract() < 0.55 { you } else { self.s.at + vec3(0., self.floor + 0.3, 1.) });
                if self.hum < 0. {
                    self.hum = 1.5 + 0.5 * r;
                    sound(Fx::Whimper, 0.60, here);
                }
                if self.clear > 0.8 {
                    self.settle(sound, here);
                } else if self.t > 4.4 {
                    // that's it
                    self.feel(Mood::Going);
                    self.s.do_(Act::Stand);
                    self.s.jump(1.5);
                    self.s.look = None;
                    self.path = way_out(self.s.at, l.you.at, info);
                    self.s.pace = 0.62;
                    sound(Fx::Huff, 0.8, here);
                }
            }
            Mood::Going => {
                self.s.pout += (1. - self.s.pout) * (1. - (-dt * 3.).exp());
                let g = visit::floor(info, self.s.at.x, self.s.at.z);
                self.floor += (g - self.floor) * (1. - (-dt * 9.).exp());
                // muttering all the way: what does he think he's doing, honestly
                if self.hum < -0.35 - 0.5 * r {
                    self.hum = 0.75 + 0.5 * r;
                    sound(if r < 0.72 { Fx::Mutter } else { Fx::Huff }, 0.55, here);
                }
                // one look back
                self.s.look = (2.6..3.5).contains(&self.t).then_some(you);
                let Some(&to) = self.path.front() else {
                    self.gone = true;
                    sound(Fx::DoorShut, 0.45, here);
                    return;
                };
                // you're in the way again. of course you are
                let ahead = (to - self.s.at).normalize_or_zero();
                let d = vec3(l.you.at.x - self.s.at.x, 0., l.you.at.z - self.s.at.z);
                let stop = d.length() < 0.50 && d.dot(ahead) > 0.1;
                self.wait = if stop { self.wait + dt } else { (self.wait - dt).max(0.) };
                if stop && self.wait - dt < 1.1 && self.wait >= 1.1 {
                    // excuse me
                    self.s.nudge(vec3(0.6, 0.2, 1.4));
                    sound(Fx::Huff, 0.8, here);
                }
                self.s.go = (!stop || self.wait > 1.1).then_some(to);
                if vec3(self.s.at.x - to.x, 0., self.s.at.z - to.z).length() < 0.16 {
                    self.path.pop_front();
                }
            }
        }
    }

    /// they can see again
    fn settle(&mut self, sound: &mut dyn FnMut(Fx, f32, Vec3), here: Vec3) {
        self.feel(Mood::Fine);
        self.s.reach = [None; 2];
        self.s.do_(Act::Sit(SEAT));
        self.s.nudge(vec3(0., -0.4, 0.2));
        self.next = 2.5;
        sound(Fx::Huff, 0.28, here);
    }
}

/// along the row, down the stairs, round the end of the wall and out: the side you're not standing on, if it can be helped
fn way_out(at: Vec3, you: Vec3, i: &Info) -> std::collections::VecDeque<Vec3> {
    let lane = at.z + visit::LANE - 0.15;
    let ends = [-(i.aisle + 0.55), i.aisle + 0.55];
    let shut = |x: f32| (you.z - lane).abs() < 0.45 && (you.x - at.x) * (x - at.x) > 0. && (you.x - at.x).abs() < (x - at.x).abs() + 0.2;
    let x = match (shut(ends[0]), shut(ends[1])) {
        (true, false) => ends[1],
        (false, true) => ends[0],
        _ if at.x < 0. => ends[0],
        _ => ends[1],
    };
    let out = (i.bar + i.wide) / 2.;
    [vec3(at.x, 0., lane), vec3(x, 0., lane), vec3(x, 0., -2.32), vec3(out - 0.2, 0., -2.32), vec3(out, 0., -(i.pend - 0.2))].into()
}

fn smooth(t: f32) -> f32 {
    let t = clamp(t, 0., 1.);
    t * t * (3. - 2. * t)
}

/// how loud something is from here, and from which side
pub fn heard(l: &Look, v: f32, at: Vec3) -> (f32, f32) {
    let d = at + Vec3::Y * 0.6 - l.eye;
    let far = d.length();
    (v / (1. + far * far * 0.10), d.normalize_or_zero().dot(vec3(l.yaw.cos(), 0., -l.yaw.sin())) * 0.8)
}

fn s_at(s: [f32; 5]) -> Vec3 {
    vec3(s[0], 0., -s[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// everywhere they walk is somewhere there's floor
    #[test]
    fn they_dont_walk_through_things() {
        for kind in 0..4 {
            for door in 0..4 {
                let p = plan(kind, door);
                for w in p.windows(2) {
                    for i in 0..=40 {
                        let q = w[0].0.lerp(w[1].0, i as f32 / 40.);
                        let hit = visit::WALLS.iter().find(|a| q.x > a[0] - 0.08 && q.x < a[1] + 0.08 && q.z > a[2] - 0.08 && q.z < a[3] + 0.08);
                        assert!(hit.is_none(), "{kind} {door}: {q:?} is in {hit:?}");
                        assert!((q.x - visit::ROUND.0).hypot(q.z - visit::ROUND.1) > visit::ROUND.2 + 0.15, "{kind}: over the seat at {q:?}");
                    }
                }
            }
        }
    }
}
