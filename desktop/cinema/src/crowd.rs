//! Who's in tonight: you, someone on the popcorn, someone on the doors, and a few in the seats (who'd like to see the film).
use crate::doll::{Cloth, Guest, Wear, hex};
use crate::sack::{Act, Sack};
use crate::scene::{Info, Look, clamp};
use crate::visit;
use crate::sound::Fx;
use glam::{EulerRot, Mat4, Quat, Vec3, vec3};
use std::f32::consts::PI;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq)]
enum Job {
    /// serves the popcorn
    Counter,
    /// tears the tickets
    Doors,
    /// here for the film
    Seat(usize),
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
    gone: bool,
}
impl Person {
    fn new(s: Sack, job: Job, floor: f32, home: Vec3, next: f32) -> Self {
        Self { s, job, floor, home, met: false, next, busy: 0., mood: Mood::Fine, t: 0., clear: 0., way: 1., path: Default::default(), hum: 0., wait: 0., gone: false }
    }
    fn feel(&mut self, m: Mood) {
        if self.mood != m {
            (self.mood, self.t, self.clear, self.hum) = (m, 0., 0., 0.);
        }
    }
}

pub struct Crowd {
    all: Vec<Person>,
    rng: fastrand::Rng,
    had: bool,
    ticket: bool,
    pub taken: Vec<usize>,
    /// your ticket, while it's in his hands; and what's between his fingers
    pub paper: Option<Mat4>,
    pub pinch: Option<Mat4>,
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

impl Crowd {
    pub fn new(joints: &[(String, i32, Vec3)], info: &Info, mine: Option<usize>) -> Self {
        let mut c = Self { all: vec![], rng: fastrand::Rng::new(), had: false, ticket: false, taken: vec![], paper: None, pinch: None };
        let mut add = |job: Job, at: Vec3, yaw: f32, floor: f32, look: usize, seed: u64| {
            c.all.push(Person::new(Sack::new(joints, at, yaw, outfit(look, None), seed), job, floor, at, 3.));
        };
        // (on a box: the counter is taller than they are)
        add(Job::Counter, vec3(-1.15, 0., -10.86), 0.1, 0.44, 5, 3);
        add(Job::Doors, vec3(5.75, 0., -7.55), -1.2, 0., 6, 4);
        // you, in whatever's to hand until you've been dressed
        c.all.push(Person::new(Sack::new(joints, vec3(0., 0., -0.9), PI, Arc::new(Wear::default()), 9), Job::You, 0., Vec3::ZERO, 0.));
        c.fill(joints, info, mine);
        c
    }

    /// a few people in the seats
    fn fill(&mut self, joints: &[(String, i32, Vec3)], info: &Info, mine: Option<usize>) {
        for k in self.all.iter().filter(|p| matches!(p.job, Job::Seat(_))).count()..3 {
            let i = (0..20).map(|_| self.rng.usize(12..info.spots.len().max(13))).find(|i| !self.taken.contains(i) && Some(*i) != mine && !self.taken.iter().any(|t| t.abs_diff(*i) < 2));
            let Some(i) = i else { continue };
            let s = info.spots[i];
            self.taken.push(i);
            let mut p = Sack::new(joints, vec3(s[0], 0., -(s[1] - 0.15)), 0., outfit(1 + k * 2 % 5, None), 20 + self.rng.u64(..1000));
            p.do_(Act::Sit(SEAT));
            p.look = Some(SCREEN);
            self.all.push(Person::new(p, Job::Seat(i), s[2], s_at(s), 2. + k as f32 * 3.));
        }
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

    /// they never take the seat you've just bought
    pub fn make_room(&mut self, mine: Option<usize>) {
        if let Some(i) = mine {
            self.all.retain(|p| p.job != Job::Seat(i));
            self.taken.retain(|t| *t != i);
        }
    }

    /// you: the visit does the walking, this gives it legs. Where the bucket is comes back
    fn you(&mut self, dt: f32, l: &Look, sound: &mut dyn FnMut(Fx, f32, Vec3)) -> Option<(Mat4, f32)> {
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
        // the bucket: hugged, and on his knees when he's sat (look down and there it is)
        let mut at = None;
        p.s.reach = [None; 2];
        let me = Quat::from_rotation_y(p.s.yaw);
        self.pinch = None;
        if let Some(full) = y.corn {
            let dip = clamp(y.munch / 0.30, 0., 1.);
            let m = p.s.hug();
            let q = Quat::from_euler(EulerRot::YXZ, l.yaw, l.pitch, 0.);
            let hand = |x: f32, y: f32, z: f32| m.transform_point3(vec3(x, y, z));
            p.s.reach[0] = Some((hand(0., 0.07, 0.) + me * vec3(-0.085, 0., 0.02), 1.));
            let hold = hand(0., 0.05, 0.) + me * vec3(0.090, 0., 0.02);
            let into = hand(0., 0.215 - 0.09 * (1. - full), 0.);
            // up to his mouth. Out of his own eyes: his fingers come up into the bottom of the picture with a few in them, and in
            let half = (l.fov.to_radians() / 2.).tan();
            let (show, mouth) = if y.eyes {
                (l.eye + q * vec3(-0.045, -half * 0.27 + 0.002, -0.27), l.eye + q * vec3(-0.020, -half * 0.18 - 0.085, -0.18))
            } else {
                let m = p.s.head() + me * vec3(0.03, -0.09, 0.21);
                (m, m)
            };
            let g = |a: f32, b: f32| smooth((y.munch - a) / (b - a));
            let to = if y.munch <= 0. { hold } else if y.munch < 0.30 { hold.lerp(into, dip) + Vec3::Y * 0.05 * (dip * PI).sin() } else if y.munch < 0.58 { into.lerp(show, g(0.30, 0.50)) } else if y.munch < 0.74 { show.lerp(mouth, g(0.58, 0.72)) } else { mouth.lerp(hold, g(0.74, 1.)) };
            p.s.reach[1] = Some((to, 1.));
            at = Some((m, full));
        }
        // his ticket: taken, held up for you to see, put away. (With a bucket under one arm it's the other one's job.)
        self.paper = None;
        if let Some(h) = y.hold {
            let one = y.corn.is_some();
            let show = Mat4::from_rotation_translation(me * Quat::from_euler(EulerRot::XYZ, -0.24, 0., if one { -0.10 } else { 0. }), p.s.spot(2, if one { vec3(0.205, 0.80, 0.25) } else { vec3(0., 0.815, 0.330) }));
            let pocket = Mat4::from_scale_rotation_translation(Vec3::splat(0.55), me * Quat::from_euler(EulerRot::XYZ, 0., 1.35, 0.), p.s.spot(0, vec3(0.150, 0.40, 0.07)));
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
                p.s.reach[1] = Some((edge(0.03, -0.080), 1.));
            } else {
                // the second hand takes the other side as it comes up
                p.s.reach[1] = Some((edge(0.145, -0.020), 1.));
                p.s.reach[0] = Some((edge(-0.145, -0.020), smooth(h.up)));
            }
            self.paper = Some(m);
        }
        p.s.chew += ((y.munch > 0.68) as u8 as f32 - p.s.chew) * (1. - (-dt * if y.munch > 0.68 { 12. } else { 1.6 }).exp());
        p.s.step(dt, p.floor);
        // (a few in his fingers on the way up)
        if y.corn.is_some() && (0.27..0.70).contains(&y.munch) {
            self.pinch = Some(Mat4::from_rotation_translation(me, p.s.hand(1) + Vec3::Y * 0.019 + me * vec3(-0.030, 0., if y.eyes { -0.026 } else { 0.012 })));
        }
        for (f, v) in p.s.noise.drain(..) {
            sound(f, v, y.at);
        }
        at
    }

    pub fn step(&mut self, dt: f32, l: &Look, info: &Info, sound: &mut dyn FnMut(Fx, f32, Vec3)) -> Option<(Mat4, f32)> {
        let y = l.you;
        let corn = y.corn.is_some() && !self.had;
        let ticket = l.ticket.is_some() && !self.ticket;
        self.had |= y.corn.is_some();
        self.ticket |= l.ticket.is_some();
        let bucket = self.you(dt, l, sound);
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
            if seat {
                p.watch(dt, l, info, me, r, sound);
                if p.next < 0. && p.mood == Mood::Fine {
                    // somebody always nods off, but only once it's dark
                    p.s.do_(if r < 0.55 { Act::Munch(SEAT) } else if r < 0.70 && l.house < 0.3 { Act::Doze(SEAT) } else { Act::Sit(SEAT) });
                    p.next = 6. + 14. * self.rng.f32();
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
            p.s.step(dt, p.floor);
            for (f, v) in p.s.noise.drain(..) {
                sound(f, v, p.s.at + Vec3::Y * p.floor);
            }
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

    /// back out in the lobby: whoever left has been replaced by the time you're in again
    pub fn again(&mut self, info: &Info, mine: Option<usize>) {
        self.all.retain(|p| !(matches!(p.job, Job::Seat(_)) && p.mood == Mood::Going));
        if let Some(j) = self.all.first().map(|p| p.s.joints()) {
            self.fill(&j, info, mine);
        }
    }

    pub fn guests(&self, l: &Look) -> Vec<Guest> {
        // (too close to see round: he's not drawn, unless you're looking out of his eyes)
        let near = !l.you.eyes && l.eye.distance(l.you.at + Vec3::Y * 0.9) < 0.62;
        self.all
            .iter()
            .filter(|p| if p.job == Job::You { !near } else { matches!(p.job, Job::Seat(_)) == l.in_room })
            .map(|p| {
                let mut g = p.s.guest(p.floor);
                if p.job == Job::You && l.you.eyes {
                    // you can't see your own head
                    let neck = p.s.spot(2, vec3(0., 0.80, -0.05));
                    g.bones[3] = Mat4::from_scale_rotation_translation(Vec3::splat(1e-4), Quat::IDENTITY, neck);
                }
                g
            })
            .collect()
    }
}

const SEAT: f32 = 0.46;
/// the middle of the picture
const SCREEN: Vec3 = vec3(0., 2.82, -0.32);

impl Person {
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
                let g = visit::floor(info, self.s.at.z);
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

/// along the row, up the aisle, out of the door: the side you're not standing on, if it can be helped
fn way_out(at: Vec3, you: Vec3, i: &Info) -> std::collections::VecDeque<Vec3> {
    let lane = at.z + 0.27;
    let s = if at.x < 0. { -1. } else { 1. };
    let (mid, wall) = (s * (i.aisle - 0.22), s * (i.aisle + 4.45));
    let shut = |x: f32| (you.z - lane).abs() < 0.45 && (you.x - at.x) * (x - at.x) > 0. && (you.x - at.x).abs() < (x - at.x).abs() + 0.2;
    let x = match (shut(mid), shut(wall)) {
        (true, false) => wall,
        (false, true) => mid,
        _ if (at.x - mid).abs() <= (at.x - wall).abs() => mid,
        _ => wall,
    };
    let door = 3.35 * s;
    [vec3(at.x, 0., lane), vec3(x, 0., lane), vec3(x, 0., -14.0), vec3(door, 0., -14.4), vec3(door, 0., -15.0)].into()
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
