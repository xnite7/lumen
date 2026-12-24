//! Who else is in tonight: someone on the popcorn, someone on the doors, and a few in the seats.
use crate::doll::{Cloth, Guest, Wear, hex};
use crate::sack::{Act, Sack};
use crate::scene::{Info, Look, clamp};
use crate::sound::Fx;
use glam::{Vec3, vec3};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq)]
enum Job {
    /// serves the popcorn
    Counter,
    /// tears the tickets
    Doors,
    /// here for the film
    Seat(usize),
    /// yours: comes along
    Yours,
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
}

pub struct Crowd {
    all: Vec<Person>,
    rng: fastrand::Rng,
    had: bool,
    ticket: bool,
    pub taken: Vec<usize>,
    /// where you've walked, for yours to come after you
    trail: std::collections::VecDeque<Vec3>,
    beside: Option<usize>,
    /// how long you've been standing still, and where
    still: (f32, Vec3),
    /// his way round to in front of you
    round: std::collections::VecDeque<Vec3>,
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
        let mut c = Self { all: vec![], rng: fastrand::Rng::new(), had: false, ticket: false, taken: vec![], trail: Default::default(), beside: None, still: (0., Vec3::ZERO), round: Default::default() };
        let mut add = |job: Job, at: Vec3, yaw: f32, floor: f32, look: usize, seed: u64| {
            let mut s = Sack::new(joints, at, yaw, outfit(look, None), seed);
            if let Job::Seat(_) = job {
                s.do_(Act::Sit(0.46));
                s.look = Some(vec3(0., 3.2, 0.));
            }
            c.all.push(Person { s, job, floor, home: at, met: false, next: 3., busy: 0. });
        };
        // (on a box: the counter is taller than they are)
        add(Job::Counter, vec3(-1.15, 0., -10.86), 0.1, 0.44, 5, 3);
        add(Job::Doors, vec3(5.75, 0., -7.55), -1.2, 0., 6, 4);
        for k in 0..3 {
            let i = (0..20).map(|_| c.rng.usize(12..info.spots.len().max(13))).find(|i| !c.taken.contains(i) && Some(*i) != mine && !c.taken.iter().any(|t| t.abs_diff(*i) < 2));
            let Some(i) = i else { continue };
            let s = info.spots[i];
            c.taken.push(i);
            let mut s_ = Sack::new(joints, vec3(s[0], 0., -(s[1] - 0.15)), 0., outfit(1 + k * 2 % 5, None), 20 + k as u64);
            s_.do_(Act::Sit(0.46));
            s_.look = Some(vec3(0., 3.2, 0.));
            c.all.push(Person { s: s_, job: Job::Seat(i), floor: s[2], home: s_at(s), met: false, next: 2. + k as f32 * 3., busy: 0. });
        }
        c
    }

    /// your own one, in what you dressed him in. The first time he's just inside, waiting for you
    pub fn yours(&mut self, joints: &[(String, i32, Vec3)], wear: Arc<Wear>) {
        if let Some(p) = self.all.iter_mut().find(|p| p.job == Job::Yours) {
            p.s.wear = wear;
            p.met = false;
            return;
        }
        let at = vec3(0.25, 0., -3.7);
        self.all.push(Person { s: Sack::new(joints, at, -0.35, wear, 9), job: Job::Yours, floor: 0., home: at, met: false, next: 4., busy: 0. });
    }

    /// yours has the seat next to yours
    pub fn next_to(&mut self, mine: Option<usize>, info: &Info) {
        let want = mine.and_then(|m| {
            let at = info.spots.get(m)?;
            // (not over the aisle, and whoever's there budges)
            (0..info.spots.len()).filter(|i| *i != m && (info.spots[*i][1] - at[1]).abs() < 0.2 && (info.spots[*i][0] - at[0]).abs() < 0.9).min_by(|a, b| info.spots[*a][0].abs().total_cmp(&info.spots[*b][0].abs()))
        }).filter(|_| self.all.iter().any(|p| p.job == Job::Yours));
        if want == self.beside {
            return;
        }
        if let Some(b) = self.beside {
            self.taken.retain(|t| *t != b);
        }
        self.beside = want;
        if let Some(i) = want {
            self.make_room(want);
            self.taken.push(i);
        }
    }

    /// they never take the seat you've just bought
    pub fn make_room(&mut self, mine: Option<usize>) {
        if let Some(i) = mine {
            self.all.retain(|p| p.job != Job::Seat(i));
            self.taken.retain(|t| *t != i);
        }
    }

    pub fn step(&mut self, dt: f32, l: &Look, info: &Info, sound: &mut dyn FnMut(Fx, f32, Vec3)) {
        let corn = l.bucket.is_some() && !self.had;
        let ticket = l.ticket.is_some() && !self.ticket;
        self.had |= l.bucket.is_some();
        self.ticket |= l.ticket.is_some();
        let you = vec3(l.eye.x, 0., l.eye.z);
        if l.in_room {
            self.trail.clear();
        } else if self.trail.back().is_none_or(|b| b.distance(you) > 0.22) {
            self.trail.push_back(you);
            if self.trail.len() > 160 {
                self.trail.pop_front();
            }
        }
        if let Some(p) = self.all.iter_mut().find(|p| p.job == Job::Yours) {
            let r = self.rng.f32();
            p.next -= dt;
            p.busy -= dt;
            if l.in_room {
                if let Some(s) = self.beside.and_then(|i| info.spots.get(i)) {
                    let at = vec3(s[0], 0., -(s[1] - 0.15));
                    if p.s.at.distance(at) > 0.3 {
                        p.s = Sack::new(&p.s.joints(), at, 0., p.s.wear.clone(), 9);
                        p.s.do_(Act::Sit(0.46));
                        p.next = 5.;
                    }
                    p.floor = s[2];
                    let near = at.distance(you);
                    if p.next < 0. {
                        p.s.do_(if r < 0.62 { Act::Munch(0.46) } else if r < 0.72 && l.house < 0.3 { Act::Doze(0.46) } else { Act::Sit(0.46) });
                        p.next = 7. + 16. * self.rng.f32();
                        p.busy = if self.rng.f32() < 0.4 { 1.6 } else { 0. };
                    }
                    // mostly the film. now and then, you
                    p.s.look = Some(if (near > 0.9 && l.house > 0.4) || p.busy > 0. { l.eye } else { vec3(0., 3.2, 0.) });
                }
            } else {
                if matches!(p.s.act, Act::Sit(_) | Act::Munch(_) | Act::Doze(_)) {
                    // back out in the lobby
                    let at = self.trail.front().copied().unwrap_or(you) + vec3(0.7, 0., 0.);
                    p.s = Sack::new(&p.s.joints(), at, 0., p.s.wear.clone(), 9);
                    p.floor = 0.;
                }
                let far = p.s.at.distance(you);
                p.s.look = Some(l.eye);
                while self.trail.len() > 1 && self.trail[0].distance(p.s.at) < 0.42 {
                    self.trail.pop_front();
                }
                if self.still.1.distance(you) > 0.10 {
                    self.still = (0., you);
                    if !self.round.is_empty() {
                        self.round.clear();
                        p.s.go = None;
                    }
                }
                self.still.0 += dt;
                // stood about for a bit? he comes round to where you can see him
                let ahead = vec3(-l.yaw.sin(), 0., -l.yaw.cos());
                let right = vec3(-ahead.z, 0., ahead.x);
                let hidden = (p.s.at - you).normalize_or_zero().dot(ahead) < 0.6;
                if self.still.0 > 0.8 && hidden && p.met && p.busy <= 0. && self.round.is_empty() {
                    let way = |a: Vec3, b: Vec3| (0..=12).all(|i| { let q = a.lerp(b, i as f32 / 12.); crate::visit::clear(q.x, q.z, 0.28) && q.distance(you) > 0.70 });
                    let near = if (p.s.at - you).dot(right) > 0. { 1. } else { -1. };
                    for s in [near, -near] {
                        let (via, spot) = (you + right * s * 1.20 + ahead * 0.1, you + ahead * 2.0 + right * s * 0.75);
                        if way(p.s.at, spot) {
                            self.round = [spot].into();
                        } else if way(p.s.at, via) && way(via, spot) {
                            self.round = [via, spot].into();
                        } else {
                            continue;
                        }
                        break;
                    }
                    // (nowhere to go: not every moment, then)
                    p.busy = 0.5;
                }
                if !p.met && far > 2.6 {
                    // not noticed you yet
                } else if let Some(&to) = self.round.front() {
                    p.s.pace = 1.25;
                    p.s.go = Some(to);
                    if p.s.act != Act::Stand {
                        p.s.do_(Act::Stand);
                    }
                    if p.s.at.distance(to) < if self.round.len() > 1 { 0.35 } else { 0.12 } {
                        self.round.pop_front();
                        if self.round.is_empty() {
                            p.s.go = None;
                            p.s.do_(if r < 0.5 { Act::Wave } else { Act::Up });
                            p.busy = 3.4;
                        }
                    }
                } else if far > 2.3 || (p.s.go.is_some() && far > 1.6) {
                    p.s.pace = clamp(far * 0.50, 0.42, 1.30);
                    p.s.go = self.trail.get(2.min(self.trail.len().saturating_sub(1))).copied();
                    if p.s.act != Act::Stand {
                        p.s.do_(Act::Stand);
                    }
                    p.busy = 0.;
                } else {
                    p.s.go = None;
                    if !p.met && far < 2.8 {
                        p.met = true;
                        p.s.do_(Act::Wave);
                        p.busy = 3.6;
                    }
                    if corn || ticket {
                        p.s.do_(Act::Hop(2));
                        p.busy = 2.8;
                    }
                    if p.busy < 0. {
                        if p.s.act != Act::Stand && !matches!(p.s.act, Act::Hop(_)) {
                            p.s.do_(Act::Stand);
                        }
                        if p.next < 0. {
                            p.next = 7. + 9. * self.rng.f32();
                            p.s.do_(if r < 0.4 { Act::Up } else if r < 0.7 { Act::Shy } else { Act::Wave });
                            p.busy = 3.2;
                        }
                    }
                }
            }
            p.s.step(dt, p.floor);
            for (f, v) in p.s.noise.drain(..) {
                sound(f, v, p.s.at + Vec3::Y * p.floor);
            }
        }
        for p in self.all.iter_mut().filter(|p| p.job != Job::Yours) {
            let seat = matches!(p.job, Job::Seat(_));
            if seat != l.in_room {
                continue;
            }
            p.next -= dt;
            p.busy -= dt;
            let near = p.s.at.distance(vec3(l.eye.x, 0., l.eye.z));
            let r = self.rng.f32();
            if seat {
                if p.next < 0. {
                    // somebody always nods off, but only once it's dark
                    p.s.do_(if r < 0.55 { Act::Munch(0.46) } else if r < 0.70 && l.house < 0.3 { Act::Doze(0.46) } else { Act::Sit(0.46) });
                    p.next = 6. + 14. * self.rng.f32();
                }
                // a look round when you come past
                p.s.look = Some(if near < 1.9 && l.house > 0.5 { l.eye } else { vec3(0., 3.2, 0.) });
            } else {
                p.s.look = (near < 5.2).then_some(l.eye);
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
    }

    pub fn guests(&self, l: &Look) -> Vec<Guest> {
        self.all.iter().filter(|p| if p.job == Job::Yours { !l.in_room || self.beside.is_some() } else { matches!(p.job, Job::Seat(_)) == l.in_room }).map(|p| p.s.guest(p.floor)).collect()
    }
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
