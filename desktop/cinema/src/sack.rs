//! How they move. Nothing here is a recorded animation: each one is a stuffed sack on strings. An act (wave, hop,
//! sit) only says where it would like its arms and feet to be; weight, floppiness and wobble do the rest.
use crate::doll::{BONES, Guest, Wear};
use crate::scene::clamp;
use crate::sound::Fx;
use glam::{EulerRot, Mat4, Quat, Vec3, vec3};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Stand,
    Wave,
    /// up in the air with joy, so many times
    Hop(u8),
    /// hands over the eyes, and a peek
    Hide,
    /// hands to the mouth, shuffling
    Shy,
    /// on a seat this high, legs over the edge
    Sit(f32),
    Munch(f32),
    Doze(f32),
    /// both arms up at someone: pick me up
    Up,
    /// on a seat, and someone's in the way: what are you doing?
    Huh(f32),
    /// leaning round them for a look at the picture (`tilt` says how far, and which way)
    Peek(f32),
    /// given up: slumped, nearly crying
    Sulk(f32),
}
/// beats a second, for dancing to nothing in particular
pub const BEAT: f32 = 1.9;
/// the time of day in thousandths of a second (set every frame): what keeps everyone who's dancing together
pub static CLOCK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn beat() -> f32 {
    (CLOCK.load(std::sync::atomic::Ordering::Relaxed) % 3_200_000) as f32 / 1000. * BEAT
}

impl Act {
    /// how high the seat is, for the ones that need one
    pub fn seat(self) -> Option<f32> {
        match self {
            Act::Sit(h) | Act::Munch(h) | Act::Doze(h) | Act::Huh(h) | Act::Peek(h) | Act::Sulk(h) => Some(h),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Spring {
    x: Vec3,
    v: Vec3,
}
impl Spring {
    fn step(&mut self, to: Vec3, f: f32, z: f32, push: Vec3, dt: f32) {
        let w = TAU * f;
        self.v += ((to - self.x) * w * w - self.v * 2. * z * w + push) * dt;
        self.x += self.v * dt;
    }
}

#[derive(Clone, Copy)]
struct Foot {
    at: Vec3,
    yaw: f32,
    from: (Vec3, f32),
    to: (Vec3, f32),
    /// how far through a step (1: standing on it)
    t: f32,
    toe: f32,
    v: Vec3,
}

struct Rest {
    o: [Vec3; BONES],
    arm: [[Vec3; 4]; 2],
}

/// what an act asks of the body
#[derive(Clone, Copy)]
struct Want {
    belly: Vec3,
    chest: Vec3,
    head: Vec3,
    /// upper arm, forearm, how hard it tries
    arms: [(Vec3, Vec3, f32); 2],
    size: f32,
    hips: Vec3,
    /// curved, lopsided, wobbly
    mouth: Vec3,
}

pub struct Sack {
    rest: Rest,
    pub at: Vec3,
    pub yaw: f32,
    vel: Vec3,
    /// off the ground, and how fast
    air: f32,
    rise: f32,
    turn: f32,
    size: Spring,
    head_size: Spring,
    belly: Spring,
    chest: Spring,
    head: Spring,
    hips: Spring,
    arms: [[Vec3; 4]; 2],
    was: [[Vec3; 4]; 2],
    feet: [Foot; 2],
    last: [(Vec3, Vec3); 2],
    push: [Vec3; 2],
    cloth: [Spring; 2],
    pub act: Act,
    since: f32,
    hops: u8,
    crouch: f32,
    pub go: Option<Vec3>,
    pub look: Option<Vec3>,
    pub pace: f32,
    /// somebody else is doing the walking (you): how fast he's going, and which way he should face
    pub drive: Option<Vec3>,
    pub face: Option<f32>,
    /// his hands go to these places, whatever else he's doing, and how hard they try
    pub reach: [Option<(Vec3, f32)>; 2],
    /// how far round someone he's leaning (-1 to 1, to his own left)
    pub tilt: f32,
    /// off in a sulk: head down, fists, stamping
    pub pout: f32,
    /// saying something under his breath
    pub mutter: f32,
    /// chewing
    pub chew: f32,
    /// dancing, clapping: how much (0 to 1)
    pub groove: f32,
    pub clap: f32,
    clapped: bool,
    clapping: bool,
    /// that hurt
    pub hurt: f32,
    rag: Option<Rag>,
    /// coming back up after being knocked flat: how far along
    rise_up: Option<f32>,
    flat: [Mat4; BONES],
    t: f32,
    seed: f32,
    glance: (f32, Vec3),
    /// which foot the weight is on (-1 to 1), and when it'll get tired of that
    lean: (f32, f32, f32),
    mood: Vec3,
    mouth: Spring,
    ripple: f32,
    /// how far each arm and the middle have rubbed along since the last sound of it
    rubbed: [f32; 3],
    lifted: f32,
    age: f32,
    rng: fastrand::Rng,
    pub wear: Arc<Wear>,
    /// what could be heard since last time
    pub noise: Vec<(Fx, f32)>,
    out: [Mat4; BONES],
}

const RAG: f32 = 1. / 180.;

/// what there is to fall on: the lowest floor, a round thing to stand on (middle, how wide, how high), a wall behind (its z)
#[derive(Clone, Copy, Default, Debug)]
pub struct Stage {
    pub low: f32,
    pub reel: Option<(Vec3, f32)>,
    pub wall: Option<f32>,
}
impl Stage {
    fn floor(&self, p: Vec3) -> f32 {
        match self.reel {
            Some((c, r)) if (p.x - c.x).hypot(p.z - c.z) < r => c.y,
            _ => self.low,
        }
    }
}

/// Nobody's holding the strings: sixteen weights and what ties them together.
/// (hips, chest, neck, top of the head; shoulders; hips' sides; knees; soles; elbows; hands)
struct Rag {
    rest: [Vec3; 16],
    p: [Vec3; 16],
    was: [Vec3; 16],
    t: f32,
    calm: f32,
    stage: Stage,
    hit: f32,
}
fn rag_rest(r: &Rest) -> [Vec3; 16] {
    let o = &r.o;
    [vec3(0., 0.50, 0.), vec3(0., 0.72, 0.), vec3(0., 0.92, 0.), vec3(0., 1.13, 0.), o[4], o[7], o[10], o[13], o[11], o[14], o[12], o[15], r.arm[0][1], r.arm[1][1], r.arm[0][3], r.arm[1][3]]
}
/// which two, and how much they mind being pulled apart or squashed together
const TIES: [(usize, usize, f32, f32); 33] = [
    (0, 1, 1., 1.), (1, 2, 1., 1.), (2, 3, 1., 1.), (0, 2, 0.6, 0.34), (1, 3, 0.8, 0.22),
    (4, 5, 1., 1.), (4, 1, 1., 1.), (5, 1, 1., 1.), (4, 2, 1., 0.8), (5, 2, 1., 0.8), (4, 0, 0.7, 0.30), (5, 0, 0.7, 0.30),
    (6, 7, 1., 1.), (6, 0, 1., 1.), (7, 0, 1., 1.), (6, 1, 0.9, 0.6), (7, 1, 0.9, 0.6), (4, 6, 0.5, 0.26), (5, 7, 0.5, 0.26), (4, 7, 0.5, 0.22), (5, 6, 0.5, 0.22), (4, 3, 0.9, 0.05), (5, 3, 0.9, 0.05),
    (6, 8, 1., 1.), (7, 9, 1., 1.), (8, 10, 1., 1.), (9, 11, 1., 1.), (4, 12, 1., 1.), (5, 13, 1., 1.), (12, 14, 1., 1.), (13, 15, 1., 1.), (6, 10, 0.4, 0.05), (7, 11, 0.4, 0.05),
];
/// how fat each one is
const FAT: [f32; 16] = [0.135, 0.125, 0.10, 0.10, 0.06, 0.06, 0.08, 0.08, 0.055, 0.055, 0.045, 0.045, 0.05, 0.05, 0.05, 0.05];
impl Rag {
    /// how hard something landed
    fn tick(&mut self) -> f32 {
        self.t += RAG;
        let mut hit = 0f32;
        let mut moving = 0f32;
        for i in 0..16 {
            let v = (self.p[i] - self.was[i]).clamp_length_max(0.05);
            moving = moving.max(v.length() / RAG);
            self.was[i] = self.p[i];
            self.p[i] += v * 0.9965 - Vec3::Y * 9.8 * RAG * RAG;
        }
        self.calm = if moving < 0.35 { self.calm + RAG } else { 0. };
        for _ in 0..10 {
            for &(a, b, pull, push) in &TIES {
                let d = self.p[b] - self.p[a];
                let l = d.length().max(1e-5);
                let want = self.rest[a].distance(self.rest[b]);
                let k = if l > want { pull } else { push };
                let e = d * ((l - want) / l) * 0.5 * k;
                self.p[a] += e;
                self.p[b] -= e;
            }
            // knees and elbows only fold so far, and the head never goes inside the chest
            for (a, b, least) in [(6, 10, 0.62), (7, 11, 0.62), (4, 14, 0.42), (5, 15, 0.42), (0, 2, 0.70), (1, 3, 0.72), (3, 4, 0.60), (3, 5, 0.60)] {
                let d = self.p[b] - self.p[a];
                let l = d.length().max(1e-5);
                let least = least * self.rest[a].distance(self.rest[b]);
                if l < least {
                    let e = d / l * (least - l) * 0.5;
                    self.p[a] -= e;
                    self.p[b] += e;
                }
            }
        }
        for i in 0..16 {
            let r = FAT[i];
            let v = self.p[i] - self.was[i];
            // the wall: a thud, and he slides down it
            if let Some(z) = self.stage.wall {
                if self.p[i].z < z + r && self.p[i].y > self.stage.low - 0.1 {
                    if v.z < 0. {
                        hit = hit.max(-v.z / RAG);
                    }
                    self.p[i].z = z + r;
                    self.was[i] = self.p[i] - vec3(v.x * 0.96, v.y * 0.97, -v.z * 0.22);
                }
            }
            let v = self.p[i] - self.was[i];
            if let Some((c, wide)) = self.stage.reel {
                let d = vec3(self.p[i].x - c.x, 0., self.p[i].z - c.z);
                if d.length() < wide + r * 0.6 && self.p[i].y < c.y + r {
                    let up = c.y + r - self.p[i].y;
                    let out = wide + r * 0.6 - d.length();
                    if up < 0.09 || up < out {
                        if v.y < 0. {
                            hit = hit.max(-v.y / RAG);
                        }
                        self.p[i].y += up;
                        self.was[i] = self.p[i] - vec3(v.x * 0.80, -v.y * 0.15, v.z * 0.80);
                    } else {
                        self.p[i] += d.normalize_or(Vec3::X) * out;
                    }
                }
            }
            let v = self.p[i] - self.was[i];
            if self.p[i].y < self.stage.low + r {
                if v.y < 0. {
                    hit = hit.max(-v.y / RAG);
                }
                self.p[i].y = self.stage.low + r;
                self.was[i] = self.p[i] - vec3(v.x * 0.72, -v.y * 0.15, v.z * 0.72);
            }
        }
        hit
    }

    fn bones(&self, rest: &Rest) -> [Mat4; BONES] {
        let (p, r, o) = (&self.p, &self.rest, &rest.o);
        // which way each part of the trunk is turned, from its own up and its own across
        let frame = |up: Vec3, across: Vec3| {
            let y = up.normalize_or(Vec3::Y);
            let x = (across - y * across.dot(y)).normalize_or(y.any_orthonormal_vector());
            Quat::from_mat3(&glam::Mat3::from_cols(x, y, x.cross(y)))
        };
        let hips = frame(p[1] - p[0], p[7] - p[6]);
        let chest = frame(p[2] - p[1], p[5] - p[4]);
        let head = frame(p[3] - p[2], p[5] - p[4]);
        let bone = |at: Vec3, q: Quat, rest: Vec3| Mat4::from_rotation_translation(q, at) * Mat4::from_translation(-rest);
        let mut m = [Mat4::IDENTITY; BONES];
        // one joint hangs off the next, so nothing comes apart at the seams
        m[0] = bone((p[6] + p[7]) / 2., hips, (r[6] + r[7]) / 2.);
        m[1] = bone(m[0].transform_point3(o[1]), hips.slerp(chest, 0.5), o[1]);
        m[2] = bone(m[1].transform_point3(o[2]), chest, o[2]);
        m[3] = bone(m[2].transform_point3(o[3]), head, o[3]);
        for i in 0..2 {
            let (e, h) = (12 + i, 14 + i);
            let a = &rest.arm[i];
            let s = m[2].transform_point3(a[0]);
            let ra = arc(chest * (a[1] - a[0]), p[e] - s) * chest;
            let rb = arc(ra * (a[3] - a[1]), p[h] - p[e]) * ra;
            m[4 + i * 3] = bone(s, ra, a[0]);
            m[5 + i * 3] = bone(p[e], rb, a[1]);
            m[6 + i * 3] = m[5 + i * 3];
            let (j, k, f) = (10 + i * 3, 8 + i, 10 + i);
            let hip = m[0].transform_point3(o[j]);
            let ra = arc(hips * (o[j + 1] - o[j]), p[k] - hip) * hips;
            let rb = arc(ra * (o[j + 2] - o[j + 1]), p[f] - p[k]) * ra;
            m[j] = bone(hip, ra, o[j]);
            m[j + 1] = bone(p[k], rb, o[j + 1]);
            m[j + 2] = bone(p[f], rb, o[j + 2]);
        }
        m
    }
}

/// part of the way from one place to another, without going thin in the middle
fn between(a: Mat4, b: Mat4, k: f32, joint: Vec3) -> Mat4 {
    let (s0, r0, _) = a.to_scale_rotation_translation();
    let (s1, r1, _) = b.to_scale_rotation_translation();
    let at = a.transform_point3(joint).lerp(b.transform_point3(joint), k);
    Mat4::from_scale_rotation_translation(s0.lerp(s1, k), r0.slerp(r1, k), at) * Mat4::from_translation(-joint)
}

fn side(i: usize) -> f32 {
    if i == 0 { -1. } else { 1. }
}
fn rot(a: Vec3) -> Quat {
    Quat::from_euler(EulerRot::YXZ, a.y, a.x, a.z)
}
fn arc(a: Vec3, b: Vec3) -> Quat {
    Quat::from_rotation_arc(a.normalize_or(Vec3::Y), b.normalize_or(Vec3::Y))
}
fn ease(t: f32) -> f32 {
    let t = clamp(t, 0., 1.);
    t * t * (3. - 2. * t)
}
fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}
/// a slow wander, -1 to 1
fn drift(t: f32, s: f32) -> f32 {
    ((t * 0.71 + s * 3.1).sin() + (t * 1.27 + s * 7.7).sin() * 0.6 + (t * 0.33 + s).sin()) / 2.6
}
fn deg(x: f32, y: f32, z: f32) -> Vec3 {
    vec3(x, y, z) * (PI / 180.)
}

impl Sack {
    pub fn new(joints: &[(String, i32, Vec3)], at: Vec3, yaw: f32, wear: Arc<Wear>, seed: u64) -> Self {
        let mut o = [Vec3::ZERO; BONES];
        for (a, j) in o.iter_mut().zip(joints) {
            *a = j.2;
        }
        let tip = |i: usize| o[6 + i * 3] + (o[6 + i * 3] - o[5 + i * 3]).normalize() * 0.115;
        let arm = [0, 1].map(|i| [o[4 + i * 3], o[5 + i * 3], o[6 + i * 3], tip(i)]);
        let mut rng = fastrand::Rng::with_seed(seed);
        let q = Quat::from_rotation_y(yaw);
        let arms = arm.map(|a| a.map(|p| at + q * p));
        let foot = |i: usize| { let p = at + q * vec3(o[12 + i * 3].x, 0., o[12 + i * 3].z); Foot { at: p, yaw, from: (p, yaw), to: (p, yaw), t: 1., toe: 0., v: Vec3::ZERO } };
        let mut me = Self {
            at, yaw, vel: Vec3::ZERO, air: 0., rise: 0., turn: 0., size: Spring { x: Vec3::ONE, v: Vec3::ZERO }, head_size: Spring { x: Vec3::ONE, v: Vec3::ZERO }, belly: Spring::default(), chest: Spring::default(), head: Spring::default(), hips: Spring::default(),
            arms, was: arms, feet: [foot(0), foot(1)], last: [(at, Vec3::ZERO); 2], push: [Vec3::ZERO; 2], cloth: [Spring::default(); 2], act: Act::Stand, since: 0., hops: 0, crouch: 0., groove: 0., clap: 0., clapped: false, clapping: false, go: None, look: None, pace: 0.44, drive: None, face: None, reach: [None; 2], tilt: 0., pout: 0., mutter: 0., chew: 0., hurt: 0., rag: None, rise_up: None, flat: [Mat4::IDENTITY; BONES], t: rng.f32() * 9., seed: rng.f32() * 50.,
            glance: (1.5, Vec3::ZERO), lean: (0.8, 0., 0.), mood: vec3(1.05, 0.2, 0.), mouth: Spring { x: vec3(0.8, 0., 0.), v: Vec3::ZERO }, ripple: 0., rubbed: [0.; 3], lifted: 0., age: 0., rng, wear, noise: vec![], out: [Mat4::IDENTITY; BONES], rest: Rest { o, arm },
        };
        // hang for a moment before anyone sees
        for _ in 0..480 {
            me.tick(1. / 240., 0.);
        }
        (me.at, me.yaw, me.since, me.age) = (at, yaw, 0., 0.);
        me.noise.clear();
        me
    }

    /// the joints it was made from
    pub fn joints(&self) -> Vec<(String, i32, Vec3)> {
        self.rest.o.iter().map(|o| (String::new(), 0, *o)).collect()
    }

    pub fn do_(&mut self, a: Act) {
        if std::mem::discriminant(&a) != std::mem::discriminant(&self.act) {
            self.since = 0.;
        }
        if let Act::Hop(n) = a {
            self.hops = n;
            self.crouch = 0.;
        }
        self.act = a;
    }

    /// a pat, a tug, something pulled over their head: which way, and how hard
    pub fn nudge(&mut self, v: Vec3) {
        self.belly.v += vec3(v.z, 0., -v.x) * 0.8;
        self.chest.v += vec3(v.z, v.x * 0.4, -v.x) * 1.2;
        self.head.v += vec3(v.z, -v.x * 0.5, v.x) * 1.6;
        self.size.v.y += v.y;
    }

    fn want(&mut self) -> Want {
        let (t, u, s) = (self.t, self.since, self.seed);
        let sit = self.act.seat().is_some();
        let going = clamp(self.vel.length() / self.pace.max(0.1), 0., 1.);
        let breath = (t * TAU * 0.27).sin();
        let down = |i: usize, m: f32| { let s_ = side(i); (vec3(s_ * 0.34, -0.94, 0.03 + 0.04 * drift(t * 0.5, s + i as f32)), vec3(s_ * 0.20, -0.96, 0.14), m) };
        // on the move they hang a little away from the sides and swing by their own weight
        let out = |i: usize| { let s_ = side(i); let z = -s_ * self.lifted * 0.27; (vec3(s_ * 0.45, -0.88, 0.02 + z), vec3(s_ * 0.33, -0.92, 0.14 + z * 1.2), 0.20) };
        let mix = |a: (Vec3, Vec3, f32), b: (Vec3, Vec3, f32), k: f32| (a.0.lerp(b.0, k), a.1.lerp(b.1, k), a.2 + (b.2 - a.2) * k);
        let mut w = Want {
            belly: deg(1.3 * drift(t * 0.45, s), 1.2 * drift(t * 0.3, s + 5.), 1.4 * drift(t * 0.4, s + 4.) + 2.6 * self.lean.2),
            chest: deg(0.9 * breath + 1.3 * drift(t * 0.5, s + 9.), 2.8 * drift(t * 0.33, s + 2.), 1.3 * drift(t * 0.45, s + 6.) - 3.4 * self.lean.2),
            head: self.glance.1 + deg(0., 0., 1.6 * self.lean.2),
            arms: [0, 1].map(|i| mix(down(i, 0.12), out(i), ease(going * 1.3))),
            size: 1. + 0.004 * breath,
            hips: vec3(0.008 * drift(t * 0.35, s + 1.) + 0.017 * self.lean.2, 0., 0.006 * drift(t * 0.3, s + 8.)),
            // it's never quite still: a thread, not a drawing
            mouth: self.mood + vec3(0.12 * drift(t * 0.6, s + 11.), 0.16 * drift(t * 0.5, s + 13.), 0.08 + 0.07 * drift(t * 0.4, s + 17.)),
        };
        // tongue-out concentration, without the tongue
        w.mouth = w.mouth.lerp(vec3(0.75, 0.25 * drift(t * 1.2, s + 3.), 0.30), going * 0.7);
        let quick = clamp((self.vel.length() - 0.7) / 1.8, 0., 1.);
        w.belly.x += going * 0.055 + quick * 0.13;
        w.head.x += going * 0.03 - quick * 0.10;
        if quick > 0. {
            // at a run the elbows come up
            for i in 0..2 {
                let s_ = side(i);
                let z = -s_ * self.lifted * 0.55;
                w.arms[i] = mix(w.arms[i], (vec3(s_ * 0.62, -0.72, -0.06 + z), vec3(s_ * 0.24, -0.30, 0.62 + z * 0.7), 0.42), quick * going);
            }
        }
        if self.pout > 0. {
            // fists down, chin in, and every step a stamp
            let k = self.pout;
            let sw = self.lifted;
            for i in 0..2 {
                let s_ = side(i);
                w.arms[i] = mix(w.arms[i], (vec3(s_ * 0.40, -0.92, -0.16 - s_ * sw * 0.20), vec3(s_ * 0.16, -0.96, -0.02 - s_ * sw * 0.24), 0.62), k);
            }
            w.belly += deg(5., 7. * sw, 0.) * k;
            w.chest += deg(8., 9. * sw, 3. * sw) * k;
            w.head += deg(17., -8. * sw, 4. * sw) * k;
            w.size -= 0.02 * k;
            w.mouth = w.mouth.lerp(vec3(-0.75, 0.25, 0.10), k);
        }
        if self.air > 0.02 && !sit {
            // off the ground for a moment, arms left behind
            for i in 0..2 {
                w.arms[i].2 = 0.10;
            }
            w.mouth = vec3(1.7, 0., 0.05);
        }
        match self.act {
            Act::Stand => {}
            Act::Wave => {
                // the arm is heavy: it comes up in its own time, the hand follows the wrist, and it tires
                let k = ease(u / 0.95) * (1. - ease((u - 3.0) / 0.9));
                let wave = (u * TAU * 1.15).sin() * ease((u - 0.55) / 0.5);
                w.arms[1] = mix(w.arms[1], (vec3(0.78, 0.22, 0.36), vec3(0.20 + 0.40 * wave, 0.90, 0.26), 0.80), k);
                w.belly += deg(0., 0., 1.8 + 0.4 * wave) * k;
                w.chest += deg(-1., -2., 2.4 + 0.5 * wave) * k;
                w.head += deg(-1., 0., -6.5) * k;
                w.hips.x -= 0.010 * k;
                w.mouth = w.mouth.lerp(vec3(1.5, 0.2, 0.05), k);
            }
            Act::Hop(_) => {
                if self.air <= 0. {
                    w.mouth = if self.hops > 0 { vec3(0.95, 0.3, 0.15) } else { vec3(1.6, 0., 0.10) };
                }
                if self.air <= 0. && self.hops > 0 {
                    // gather up first
                    w.size = 0.93;
                    w.belly.x += 0.13;
                    w.head.x -= 0.05;
                    for i in 0..2 {
                        let s_ = side(i);
                        w.arms[i] = (vec3(s_ * 0.42, -0.86, -0.26), vec3(s_ * 0.30, -0.88, -0.30), 0.35);
                    }
                }
            }
            Act::Hide => {
                let peek = u > 2.2 && u < 3.5;
                let k = ease(u / 0.70);
                for i in 0..2 {
                    let s_ = side(i);
                    let open = if peek && i == 1 { 0.75 } else { 0. };
                    w.arms[i] = mix(w.arms[i], (vec3(s_ * (0.40 + 0.35 * open), -0.12 - 0.25 * open, 0.92), vec3(-s_ * (0.36 - 0.5 * open), 0.88 - 0.35 * open, 0.06 + 0.3 * open), 1.), k);
                }
                w.belly.x += 0.10 * k;
                w.chest.x += 0.12 * k;
                w.head += deg(12. - if peek { 8. } else { 0. }, 0., if peek { 12. } else { 0. }) * k;
                w.size -= 0.015 * k;
                w.mouth = if peek { vec3(1.2, 0.6, 0.05) } else { vec3(-0.35, 0., 1.0) };
            }
            Act::Shy => {
                let k = ease(u / 1.0);
                for i in 0..2 {
                    let s_ = side(i);
                    w.arms[i] = mix(w.arms[i], (vec3(s_ * 0.55, -0.52, 0.66), vec3(-s_ * 0.78, 0.42, 0.30), 0.62), k);
                }
                let sw = (u * TAU * 0.30).sin();
                w.belly += deg(2.5, 3.5 * sw, 1.0 * sw) * k;
                w.chest += deg(4., 3. * sw, 0.) * k;
                w.head += deg(9., -4. * sw, -7. + 1.5 * sw) * k;
                w.hips.x += 0.010 * sw * k;
                w.mouth = vec3(0.95 + 0.25 * sw, 0.75 * sw, 0.45);
            }
            Act::Up => {
                let k = ease(u / 1.0);
                let r = (u * TAU * 0.7).sin();
                for i in 0..2 {
                    let s_ = side(i);
                    w.arms[i] = mix(w.arms[i], (vec3(s_ * 0.48, 0.60, 0.62), vec3(s_ * (0.18 + 0.06 * r * s_), 0.80, 0.56), 0.72), k);
                }
                w.head.x -= 0.20 * k;
                w.chest.x -= 0.10 * k;
                w.mouth = vec3(1.35 + 0.25 * r, 0., 0.10);
            }
            Act::Sit(_) | Act::Munch(_) | Act::Doze(_) | Act::Huh(_) | Act::Peek(_) | Act::Sulk(_) => {
                for i in 0..2 {
                    let s_ = side(i);
                    w.arms[i] = (vec3(s_ * 0.60, -0.70, 0.40), vec3(-s_ * 0.30, -0.42, 0.86), 0.45);
                }
                w.belly.x -= 0.10;
                w.chest.x += 0.05;
            }
        }
        match self.act {
            Act::Munch(_) => {
                // one hand in the bucket on the lap, the other to the mouth and back
                let p = (u * 0.40).fract();
                let up = ease(p / 0.30) * (1. - ease((p - 0.46) / 0.30));
                w.arms[1] = (vec3(0.52, -0.62, 0.58).lerp(vec3(0.62, -0.10, 0.78), up), vec3(-0.55, -0.20, 0.72).lerp(vec3(-0.62, 0.72, 0.10), up), 0.8);
                w.arms[0] = (vec3(-0.55, -0.70, 0.46), vec3(0.62, -0.30, 0.72), 0.7);
                let chew = if p > 0.40 { (u * TAU * 1.9).sin() * (1. - ease((p - 0.85) / 0.15)) } else { 0. };
                w.head += deg(4. * up + 0.5 * chew, 0., 0.7 * chew);
                // round and round
                w.mouth = vec3(0.95 + 0.60 * chew, if p > 0.40 { 0.9 * (u * TAU * 0.95).cos() * (1. - ease((p - 0.85) / 0.15)) } else { 0.1 }, 0.25 * chew.abs());
            }
            Act::Doze(_) => {
                // sinks, catches itself, sinks again, and gone
                let nod = |a: f32, b: f32| ease((u - a) / (b - a)) * (1. - ease((u - b) / 0.42));
                let gone = ease((u - 5.4) / 2.6);
                let k = (nod(0.4, 2.3) * 0.75 + nod(2.9, 4.9)).min(1.) * (1. - gone) + gone;
                let deep = (t * TAU * 0.19).sin();
                w.head = deg(30. * k, 5. * gone, 24. * gone + 3. * k);
                w.chest = deg(9. * k + 1.6 * deep, 0., 8. * gone);
                w.belly = deg(-4. + 3. * k, 0., 5. * gone);
                w.size = 1. - 0.020 * k + 0.006 * deep;
                w.mouth = vec3(1.0 - 0.55 * k + (0.25 + 0.22 * deep) * gone, 0.30 * gone, 0.35 * k * (1. - gone));
                for a in &mut w.arms {
                    a.2 *= 1. - 0.85 * k;
                }
            }
            Act::Huh(_) => {
                // both hands thrown up at you, dropped, and up again a while later if you're still there
                let p = u % 3.1;
                let k = ease((p - 0.10) / 0.34) * (1. - ease((p - 1.25) / 0.55));
                let jab = (p * TAU * 1.5).sin() * ease((p - 0.4) / 0.2) * k;
                for i in 0..2 {
                    let s_ = side(i);
                    w.arms[i] = mix(w.arms[i], (vec3(s_ * 0.74, -0.40, 0.54), vec3(s_ * (0.62 + 0.10 * jab), 0.56 + 0.10 * jab, 0.52), 0.90), k);
                }
                w.belly += deg(7. + 2. * k, 0., 0.);
                w.chest += deg(-4. * k, 0., 2. * jab);
                w.head += deg(-5. - 3. * k, 3. * jab, 9. * k);
                w.size += 0.02 * k;
                w.mouth = vec3(-0.35 - 0.35 * k, 0.45, 0.15 + 0.4 * k);
            }
            Act::Peek(_) => {
                let l = self.tilt;
                let b = (t * TAU * 0.5).sin() * 0.6;
                w.belly += deg(3., 5. * l, -21. * l);
                w.chest += deg(2., 6. * l, -22. * l + b * l);
                // the head stays level: that's what makes it a peek
                w.head += deg(-5., -8. * l, 24. * l);
                w.hips.x += 0.050 * l;
                w.mouth = vec3(-0.15, 0.7 * l, 0.30);
            }
            Act::Sulk(_) => {
                let k = ease(u / 0.9);
                // a sob every so often
                let sob = ((t * TAU * 0.85).sin().max(0.)).powi(3) * k;
                for i in 0..2 {
                    let s_ = side(i);
                    w.arms[i] = mix(w.arms[i], (vec3(s_ * 0.46, -0.80, 0.42), vec3(-s_ * 0.42, 0.10, 0.70), 0.55), k);
                }
                w.belly += deg(9., 0., 0.) * k;
                w.chest += deg(13. - 7. * sob, 0., 0.) * k;
                w.head += deg(20. - 9. * sob, 6. * drift(t * 0.9, s), 7.) * k;
                w.size += (-0.035 + 0.028 * sob) * k;
                w.mouth = vec3(-1., 0.2, 0.75 + 0.5 * sob);
            }
            _ => {}
        }
        if self.mutter > 0. {
            let m = (t * TAU * 2.6).sin() * (0.6 + 0.4 * (t * 7.3).sin());
            w.mouth += vec3(0.55 * m, 0.5 * (t * 9.1).sin(), 0.45 * m.abs()) * self.mutter;
            w.head += deg(1.6 * m, 2.6 * (t * 5.1).sin(), 0.) * self.mutter;
        }
        if self.hurt > 0. {
            w.mouth = w.mouth.lerp(vec3(-0.95, 0.25 * drift(t * 2., s), 0.55), self.hurt.min(1.));
        }
        if self.chew > 0. {
            let c = (t * TAU * 1.9).sin();
            w.mouth = w.mouth.lerp(vec3(0.95 + 0.60 * c, 0.9 * (t * TAU * 0.95).cos(), 0.25 * c.abs()), self.chew);
        }
        if self.groove > 0. {
            // side to side, down on the beat; an arm up for this one, the other for the next. (Everybody's on the same beat.)
            let (k, p) = (ease(self.groove), beat());
            let (b, two) = ((p * PI).sin(), (p * PI * 0.25).sin());
            let low = 1. - b.abs();
            w.hips += vec3(0.034 * b, -0.016 * low, 0.) * k;
            w.belly += deg(3. * low, 9. * b, -7. * b) * k;
            w.chest += deg(-2., -13. * b, 6. * b) * k;
            w.head += deg(5. * low - 3., 7. * b, 9. * b) * k;
            w.size -= 0.028 * low * k;
            for i in 0..2 {
                let s_ = side(i);
                let up = 0.5 + 0.5 * b * s_;
                // (four beats of arms in the air, four with the elbows going)
                let high = (vec3(s_ * 0.55, 0.05 + 0.40 * up, 0.42), vec3(s_ * (0.10 + 0.25 * up), 0.55 + 0.40 * up, 0.25), 0.75);
                let elbows = (vec3(s_ * 0.80, -0.50 + 0.18 * up, 0.12 - 0.25 * b * s_), vec3(-s_ * 0.10, 0.10 + 0.45 * up, 0.85), 0.75);
                w.arms[i] = mix(w.arms[i], mix(elbows, high, ease(two * 1.6 + 0.5)), k);
            }
            w.mouth = w.mouth.lerp(vec3(1.45, 0.35 * b, 0.10 + 0.25 * low), k);
        }
        if self.clap > 0. {
            let k = ease(self.clap);
            let c = (t * TAU * 2.1 + s).cos();
            for i in 0..2 {
                let s_ = side(i);
                // (both hands to the middle of his chest: apart, together)
                let to = self.spot(2, vec3(s_ * (0.030 + 0.055 * (1. + c)), 0.60 + 0.012 * c, 0.27));
                self.reach[i] = Some((to, k));
            }
            self.clapping = true;
            w.chest += deg(-2. + 1.2 * c, 0., 0.) * k;
            w.mouth = w.mouth.lerp(vec3(1.55, 0., 0.12), k);
            if c < -0.6 && !self.clapped && k > 0.6 {
                self.noise.push((Fx::Slap, 0.20 + 0.10 * k));
            }
            self.clapped = c < -0.6;
        } else if std::mem::take(&mut self.clapping) {
            self.reach = [None; 2];
        }
        w
    }

    /// off the ground
    pub fn jump(&mut self, v: f32) {
        self.rise = v;
        if self.air >= 0. {
            self.air = self.air.max(0.0005);
        }
        self.size.v.y += 0.35 * v;
        self.noise.push((Fx::Squash, 0.26));
    }
    /// up on his feet from sitting on the floor: as hard as it takes
    pub fn spring_up(&mut self) {
        let v = (19.6 * (0.14 - self.air).max(0.05)).sqrt();
        self.do_(Act::Stand);
        self.jump(v);
    }
    pub fn in_air(&self) -> bool {
        self.air > 0.
    }
    /// the middle of his head
    pub fn head(&self) -> Vec3 {
        self.out[3].transform_point3(vec3(0., 1.04, 0.))
    }
    /// a spot on him, as he was made
    pub fn spot(&self, bone: usize, p: Vec3) -> Vec3 {
        self.out[bone].transform_point3(p)
    }
    /// where his hand is
    pub fn hand(&self, i: usize) -> Vec3 {
        self.arms[i][3]
    }
    /// a bucket held in both arms
    pub fn hug(&self) -> Mat4 {
        self.out[1] * Mat4::from_translation(vec3(0., 0.560, 0.225)) * Mat4::from_rotation_x(0.12)
    }

    /// One moment. The floor is at `floor`.
    pub fn step(&mut self, dt: f32, floor: f32) {
        // small steps: strings and stuffing don't like big ones
        let n = (dt * 240.).ceil().max(1.) as usize;
        if self.rag.is_some() {
            return self.flop(dt, floor);
        }
        for _ in 0..n.min(24) {
            self.tick(dt / n as f32, floor);
        }
        if let Some(k) = &mut self.rise_up {
            // from where he landed to sitting up
            *k += dt / 0.85;
            let m = ease(*k);
            for ((a, b), o) in self.out.iter_mut().zip(&self.flat).zip(&self.rest.o) {
                *a = between(*b, *a, m, *o);
            }
            if *k >= 1. {
                self.rise_up = None;
            }
        }
    }

    /// Hit in the middle: folds round it, arms and legs left behind. `from`: which way it came
    pub fn punch(&mut self, from: Vec3, hard: f32) {
        let q = Quat::from_rotation_y(self.yaw).inverse();
        let d = q * from.normalize_or(-Vec3::Z);
        self.belly.v += vec3(5.6 * -d.z, 0., 5. * d.x) * hard;
        self.chest.v += vec3(4.0 * -d.z, 0., 4. * d.x) * hard;
        self.head.v += vec3(3.0 * -d.z, 0., 5. * d.x) * hard;
        self.hips.v += vec3(0.65 * d.x, 0., 0.95 * d.z) * hard;
        self.size.v.y -= 0.9 * hard;
        self.fling(from.normalize_or(-Vec3::Z) * -1.6 * hard + Vec3::Y * 1.0 * hard);
        self.mouth.v += vec3(-14., 0., 12.) * hard;
        self.glance = (0.9, deg(-6., 0., 4.));
        self.noise.push((Fx::Thump, 0.85 * hard.min(1.2)));
        self.noise.push((Fx::Oof, 0.55));
    }
    /// A slap: the head goes round and brings the rest with it. `way`: 1 towards his left, -1 towards his right
    pub fn slap(&mut self, way: f32, hard: f32) {
        self.head.v += vec3(1.5, 17. * way, -7. * way) * hard;
        self.chest.v += vec3(0., 5. * way, -2.5 * way) * hard;
        self.belly.v += vec3(0., 2.2 * way, -1.5 * way) * hard;
        self.hips.v.x += 0.35 * way * hard;
        self.fling(Quat::from_rotation_y(self.yaw) * vec3(1.1 * way, 0.5, 0.) * hard);
        self.mouth.v += vec3(-8., 16. * way, 10.) * hard;
        self.glance = (0.8, Vec3::ZERO);
        self.noise.push((Fx::Slap, 0.8 * hard.min(1.2)));
    }
    fn fling(&mut self, v: Vec3) {
        for a in &mut self.was {
            for (k, p) in a.iter_mut().enumerate().skip(1) {
                *p -= v * (1. / 240.) * [0., 0.5, 0.9, 1.1][k];
            }
        }
    }
    pub fn down(&self) -> bool {
        self.rag.is_some() || self.rise_up.is_some()
    }
    /// Knocked right off his feet, this way. `wall`: there's something flat behind him (its z), `perch`: what he's standing on
    pub fn knock(&mut self, v: Vec3, floor: f32, stage: Stage) {
        let o = self.rest.o;
        let m = &self.out;
        let at = |b: usize, p: Vec3| m[b].transform_point3(p);
        let p = [
            at(0, vec3(0., 0.50, 0.)), at(2, vec3(0., 0.72, 0.)), at(3, vec3(0., 0.92, 0.)), at(3, vec3(0., 1.13, 0.)),
            at(2, o[4]), at(2, o[7]), at(0, o[10]), at(0, o[13]),
            at(10, o[11]), at(13, o[14]), at(11, o[12]), at(14, o[15]),
            self.arms[0][1], self.arms[1][1], self.arms[0][3], self.arms[1][3],
        ];
        // the higher up, the faster it goes: that's what turns him over
        let was = std::array::from_fn(|i| p[i] - (v * (0.35 + 0.75 * clamp((p[i].y - floor) / 1.1, 0., 1.2)) + self.vel) * RAG);
        self.rag = Some(Rag { rest: rag_rest(&self.rest), p, was, t: 0., calm: 0., stage, hit: 0. });
        self.rise_up = None;
        self.noise.push((Fx::Thump, 1.));
        self.noise.push((Fx::Oof, 0.7));
    }

    fn flop(&mut self, dt: f32, floor: f32) {
        let Some(mut r) = self.rag.take() else { return };
        let n = (dt / RAG).round().max(1.) as usize;
        for _ in 0..n.min(30) {
            let h = r.tick();
            if h > 0.5 && r.hit <= 0. {
                r.hit = 0.16;
                self.noise.push((Fx::Flop, clamp(h * 0.16, 0.10, 0.65)));
            }
            r.hit -= RAG;
        }
        let m = r.bones(&self.rest);
        // loose cloth and hair, thrown about as ever
        for (k, b) in [(0usize, 2usize), (1, 3)] {
            let p = m[b].transform_point3(self.rest.o[b]);
            let v = (p - self.last[k].0) / dt.max(1e-3);
            let a = ((v - self.last[k].1) / dt.max(1e-3)).clamp_length_max(26.);
            self.last[k] = (p, v);
            for _ in 0..4 {
                self.cloth[k].step(Vec3::ZERO, [1.7, 1.6][k], 0.42, -a * 0.3, dt / 4.);
            }
            self.cloth[k].x = self.cloth[k].x.clamp_length_max([0.026, 0.034][k]);
        }
        self.mouth.step(vec3(-0.5, 0., 1.0), 1.5, 0.6, Vec3::ZERO, dt.min(0.02));
        self.out = m;
        if r.t > 1.5 && (r.calm > 0.45 || r.t > 4.5) {
            // gathers himself: sits up where he is, facing the way he was
            self.flat = m;
            self.rise_up = Some(0.);
            let c = (r.p[0] + r.p[6] + r.p[7]) / 3.;
            let ground = r.stage.floor(c) - floor;
            let mut s = Sack::new(&self.joints(), vec3(c.x, self.at.y, c.z), self.yaw, self.wear.clone(), self.rng.u64(..));
            s.act = Act::Sulk(0.105 + ground);
            s.air = 0.105 + ground - 0.40;
            for _ in 0..240 {
                s.tick(1. / 240., floor);
            }
            s.noise = std::mem::take(&mut self.noise);
            (s.flat, s.rise_up, s.look) = (self.flat, self.rise_up, self.look);
            s.since = 0.;
            s.out = m;
            *self = s;
            return;
        }
        self.rag = Some(r);
    }

    fn tick(&mut self, dt: f32, floor: f32) {
        self.t += dt;
        self.age += dt;
        self.since += dt;
        let o = self.rest.o;
        let sit = self.act.seat();

        // where to: walk there, turning to face it
        let mut v = Vec3::ZERO;
        let mut face = None;
        if let Some(d) = self.drive {
            v = d;
            face = self.face.or_else(|| (d.length() > 0.25).then(|| d.x.atan2(d.z)));
        } else if let Some(g) = self.go {
            let d = vec3(g.x - self.at.x, 0., g.z - self.at.z);
            if d.length() < 0.05 {
                self.go = None;
            } else {
                let ahead = d.x.atan2(d.z);
                face = Some(ahead);
                let off = wrap(ahead - self.yaw).abs();
                v = d.normalize() * self.pace * clamp(d.length() / 0.35, 0.25, 1.) * clamp(1.4 - off, 0., 1.);
            }
        } else if let (Some(l), None) = (self.look, sit) {
            // turn round only when the neck can't manage it
            let d = l - self.at;
            let a = d.x.atan2(d.z);
            if wrap(a - self.yaw).abs() > 0.62 || self.turn.abs() > 0.25 {
                face = Some(a);
            }
        }
        if self.air > 0. && self.drive.is_none() {
            v = self.vel;
        }
        let yours = self.drive.is_some();
        self.vel += (v - self.vel) * if yours { 1. } else { 1. - (-dt * 3.4).exp() };
        self.at += self.vel * dt;
        let (most, keen) = if yours { (9., 9.) } else { (1.7, 2.6) };
        let want_turn = face.map_or(0., |f| clamp(wrap(f - self.yaw) * keen, -most, most));
        self.turn += (want_turn - self.turn) * (1. - (-dt * if yours { 18. } else { 5. }).exp());
        self.yaw += self.turn * dt;

        // eyes wander, and the mouth with them
        self.glance.0 -= dt;
        if self.glance.0 < 0. {
            let r = |g: &mut fastrand::Rng| g.f32() * 2. - 1.;
            let g = &mut self.rng;
            let calm = if self.look.is_some() { 0.45 } else { 1. };
            self.glance = (1.8 + g.f32() * 3.8, deg(5. * r(g) * calm, 17. * r(g) * calm, 6.5 * r(g)));
            self.mood = vec3(1.10 + 0.38 * r(g), 0.55 * r(g), 0.10 + 0.10 * r(g));
        }

        // nobody stands on both feet for long
        self.lean.0 -= dt;
        if self.lean.0 < 0. {
            let g = &mut self.rng;
            let to = (0.45 + 0.55 * g.f32()) * if self.lean.1 > 0. { -1. } else { 1. };
            self.lean = (2.4 + g.f32() * 4.2, if g.f32() < 0.2 { 0. } else { to }, self.lean.2);
        }
        let still = if sit.is_some() || self.air > 0. { 0. } else { 1. - clamp(self.vel.length() / 0.2, 0., 1.) };
        self.lean.2 += (self.lean.1 * still - self.lean.2) * (1. - (-dt * 2.6).exp());

        let mut w = self.want();
        // look at it: the head goes first, the body follows a bit
        if let Some(l) = self.look.filter(|_| !matches!(self.act, Act::Doze(_))) {
            let eye = self.at + Vec3::Y * (self.air + sit.unwrap_or(0.) + 1.0);
            let d = l - eye;
            let y = clamp(wrap(d.x.atan2(d.z) - self.yaw), -1.05, 1.05);
            let p = clamp(-(d.y).atan2(vec3(d.x, 0., d.z).length()), -0.55, 0.55);
            w.head += vec3(p * 0.75, y * 0.66, 0.);
            w.chest += vec3(p * 0.15, y * 0.24, 0.);
            w.belly.y += y * 0.10;
        }

        // up and down
        if let Some(h) = sit {
            let to = h - 0.40;
            if self.air > to + 0.002 || self.rise > 0. {
                self.rise -= 9.8 * dt;
                self.air += self.rise * dt;
            }
            if self.air < to {
                // plop
                self.size.v.y += self.rise * 0.9;
                self.belly.v.x -= self.rise * 0.35;
                self.head.v.x -= self.rise * 0.9;
                self.noise.push((Fx::Flop, clamp(-self.rise * 0.28, 0.05, 0.42)));
                self.air = to;
                self.rise = 0.;
            }
        } else if self.air > 0. || self.rise > 0. {
            self.rise -= 9.8 * dt;
            self.air += self.rise * dt;
            if self.air <= 0. && self.rise <= 0. {
                self.size.v.y += self.rise * 1.5;
                self.head.v.x -= self.rise * 1.1;
                self.chest.v.x -= self.rise * 0.5;
                self.noise.push((Fx::Flop, clamp(-self.rise * 0.30, 0.08, 0.55)));
                self.mouth.v.x -= 1.5;
                self.air = 0.;
                self.rise = 0.;
                for f in &mut self.feet {
                    f.at.y = 0.;
                    f.toe = 0.;
                    f.t = 1.;
                    f.v = Vec3::ZERO;
                }
            }
        }
        if let Act::Hop(_) = self.act {
            if self.air <= 0. && self.rise <= 0. {
                if self.hops > 0 {
                    self.crouch += dt;
                    if self.crouch > 0.42 {
                        self.crouch = 0.;
                        self.hops -= 1;
                        self.rise = 1.02 + self.rng.f32() * 0.16;
                        self.air = 0.0005;
                        self.size.v.y += 0.9;
                        self.noise.push((Fx::Squash, 0.30));
                        self.belly.v.z += self.rng.f32() * 0.5 - 0.25;
                    }
                } else if self.crouch > 0.9 {
                    self.act = Act::Stand;
                    self.since = 0.;
                } else {
                    self.crouch += dt;
                }
            }
        }

        // feet: one at a time, like a toddler
        let q = Quat::from_rotation_y(self.yaw);
        let speed = self.vel.length();
        let mut lifted = 0.;
        if self.air <= 0. && sit.is_none() {
            let busy = self.feet.iter().any(|f| f.t < 1.);
            let home = |i: usize| self.at + q * vec3(o[12 + i * 3].x * 1.02, 0., 0.);
            if !busy {
                let far = [0, 1].map(|i| { let h = home(i) + self.vel * 0.10; h.distance(self.feet[i].at) + wrap(self.yaw - self.feet[i].yaw).abs() * 0.12 });
                let i = if far[0] > far[1] { 0 } else { 1 };
                if far[i] > if speed > 0.08 { 0.035 } else { 0.05 } {
                    let to = home(i) + self.vel * (0.26 - 0.10 * clamp((speed - 0.7) / 1.8, 0., 1.));
                    let f = &mut self.feet[i];
                    f.from = (f.at, f.yaw);
                    f.to = (to, self.yaw);
                    f.t = 0.;
                }
            }
            // the faster they go, the more they patter
            let quick = clamp((speed - 0.6) / 1.9, 0., 1.);
            let took = (0.37 - 0.06 * clamp(speed / 0.6, 0., 1.)) * (1. - 0.52 * quick);
            let stamp = self.pout;
            for (i, f) in self.feet.iter_mut().enumerate() {
                if f.t < 1. {
                    f.t += dt / took;
                    let k = ease(f.t);
                    f.to.0 += self.vel * dt * 0.4;
                    f.at = f.from.0.lerp(f.to.0, k);
                    f.at.y = (f.t.min(1.) * PI).sin() * (0.017 + 0.020 * clamp(speed / 0.6, 0., 1.) + 0.030 * quick + 0.045 * stamp);
                    f.yaw = f.from.1 + wrap(f.to.1 - f.from.1) * k;
                    f.toe = (f.t.min(1.) * TAU).sin() * -0.20;
                    lifted = side(i) * (f.t.min(1.) * PI).sin();
                    if f.t >= 1. {
                        f.at.y = 0.;
                        f.toe = 0.;
                        self.size.v.y -= 0.10 + speed.min(1.2) * 0.20 + 0.25 * stamp;
                        self.head.v.x += 0.12 + 0.3 * stamp;
                        let v = 0.15 + 0.12 * clamp(speed, 0., 1.) + 0.16 * stamp;
                        self.noise.push((Fx::Pat, v));
                        self.noise.push((Fx::Rub, v * 0.45));
                    }
                }
            }
        }
        // the lifted side rides up, the weight goes over the other foot
        let waddle = clamp(0.45 + speed * 0.9, 0., 1.);
        self.lifted += (lifted - self.lifted) * (1. - (-dt * 9.).exp());
        let lifted = self.lifted;
        w.hips.x -= lifted * 0.030 * waddle;
        w.belly.z += lifted * 0.02;
        let hip_roll = lifted * 0.092 * waddle;

        self.size.step(vec3(1., w.size, 1.), 3.6, 0.80, Vec3::ZERO, dt);
        self.hips.step(w.hips, 1.8, 0.74, Vec3::ZERO, dt);
        let sy = clamp(self.size.x.y, 0.86, 1.03);
        let fat = |s: f32| vec3(1. / s.sqrt(), s, 1. / s.sqrt());
        // rounder ones are rounder round the middle
        let wide = |k: f32| { let b = 1. + (self.wear.build - 1.) * k; vec3(b, 1., b * (1. + (b - 1.) * 0.4)) };

        // the trunk, from the hips up. each bone's own squash isn't passed on
        let hip_at = self.at + Vec3::Y * (floor + self.air + o[0].y * if sit.is_some() { 0.40 / o[0].y + (1. - 0.40 / o[0].y) * sy } else { sy }) + q * self.hips.x + Vec3::Y * lifted.abs() * 0.004;
        let r0 = q * rot(vec3(if sit.is_some() { -0.06 } else { 0. }, lifted * -0.07 * waddle, hip_roll));
        let mut m = [Mat4::IDENTITY; BONES];
        let bone = |at: Vec3, r: Quat, s: Vec3, rest: Vec3| Mat4::from_scale_rotation_translation(s, r, at) * Mat4::from_translation(-rest);
        m[0] = bone(hip_at, r0, fat(sy) * wide(0.9), o[0]);
        let r1 = r0 * rot(self.belly.x + vec3(0., 0., -hip_roll * 0.8));
        m[1] = bone(m[0].transform_point3(o[1]), r1, fat(sy) * wide(1.), o[1]);
        let r2 = r1 * rot(self.chest.x + vec3(0., lifted * 0.115 * waddle, -hip_roll * 0.35));
        m[2] = bone(m[1].transform_point3(o[2]), r2, fat(1. + (sy - 1.) * 0.75) * wide(0.45), o[2]);
        let r3 = r2 * rot(self.head.x);
        let hs = clamp(self.head_size.x.y, 0.95, 1.02);
        m[3] = bone(m[2].transform_point3(o[3]), r3, fat(hs), o[3]);

        // what's above is thrown about by what's below
        for (k, (p, r)) in [(m[2].transform_point3(vec3(0., 0.75, 0.)), r1), (m[3].transform_point3(vec3(0., 1.04, 0.)), r3)].into_iter().enumerate() {
            let v = (p - self.last[k].0) / dt;
            let a = ((v - self.last[k].1) / dt).clamp_length_max(26.);
            self.last[k] = (p, v);
            self.push[k] += (a - self.push[k]) * (1. - (-dt * 34.).exp());
            // loose cloth, loose hair
            self.cloth[k].step(Vec3::ZERO, [1.7, 1.6][k], 0.42, -self.push[k] * [0.34, 0.42][k], dt);
            self.cloth[k].x = self.cloth[k].x.clamp_length_max([0.026, 0.034][k]);
            let _ = r;
        }
        let a = r1.inverse() * self.push[0];
        let lag = |c: f32| vec3(-a.z, 0., a.x) * c;
        self.belly.step(w.belly, 1.6, 0.66, lag(0.70), dt);
        self.chest.step(w.chest, 1.4, 0.60, lag(1.10), dt);
        // the head is the heaviest thing on the weakest string
        let sleepy = if let Act::Doze(_) = self.act { 0.55 } else { 1. };
        self.head.step(w.head, 1.12 * sleepy, 0.48, lag(2.3), dt);
        self.head.x = self.head.x.clamp(deg(-38., -78., -40.), deg(48., 78., 40.));
        // and so can stuffing, when they bend
        let bend = self.belly.v.length() + self.chest.v.length() * 0.8 + self.size.v.y.abs() * 0.5;
        self.rubbed[2] += bend * dt;
        if self.rubbed[2] > 0.62 {
            self.rubbed[2] = -0.2 * self.rng.f32();
            let v = clamp(bend / 2.2, 0., 1.);
            if v > 0.10 {
                self.noise.push((if self.rng.f32() < 0.6 { Fx::Squash } else { Fx::Rub }, 0.03 + 0.16 * v));
            }
        }
        self.head_size.step(vec3(1., 1. + (sy - 1.) * 0.25, 1.), 4., 0.8, Vec3::ZERO, dt);

        // arms: three sticks of stuffing on a string
        let (g, body0, body1, skull) = (vec3(0., -9.8, 0.), m[0].transform_point3(vec3(0., 0.50, 0.)), m[2].transform_point3(vec3(0., 0.80, 0.)), m[3].transform_point3(vec3(0., 1.04, 0.)));
        for i in 0..2 {
            let rest = self.rest.arm[i];
            let len = [rest[0].distance(rest[1]), rest[1].distance(rest[2]), rest[2].distance(rest[3])];
            let s = m[2].transform_point3(rest[0]);
            let base = (s - self.was[i][0]) / dt;
            let (d1, d2, hard) = w.arms[i];
            let (d1, d2) = (r2 * d1.normalize(), r2 * d2.normalize());
            let mut aim = [s, s + d1 * len[0], s + d1 * len[0] + d2 * len[1], s + d1 * len[0] + d2 * (len[1] + len[2])];
            let mut hard = hard;
            if let Some((to, k)) = self.reach[i] {
                // shoulder to hand, elbow out and down
                let (a, b) = (len[0], len[1] + len[2] * 0.7);
                let d = to - s;
                let l = d.length().clamp((a - b).abs() + 0.02, (a + b) * 0.995);
                let dn = d.normalize_or(q * Vec3::Z);
                let along = (a * a - b * b + l * l) / (2. * l);
                let off = (a * a - along * along).max(0.).sqrt();
                let pole = q * vec3(side(i) * 0.9, -0.7, -0.25);
                let pole = (pole - dn * pole.dot(dn)).normalize_or(-Vec3::Y);
                let e = s + dn * along + pole * off;
                let f = (s + dn * l - e).normalize_or(dn);
                aim = [s, e, e + f * len[1], e + f * (len[1] + len[2])];
                hard = k;
            }
            let p = &mut self.arms[i];
            let old = *p;
            p[0] = s;
            for k in 1..4 {
                let v = (old[k] - self.was[i][k]) / dt;
                let f = TAU * [0., 1.95, 1.60, 1.25][k] * hard.max(0.02).sqrt();
                let acc = g * (1. - hard * 0.70) + (aim[k] - old[k]) * f * f - (v - base) * 2. * 0.44 * f - (v - base) * 0.75 - v * 0.45;
                p[k] = old[k] + v * dt + acc * dt * dt;
            }
            for _ in 0..5 {
                p[0] = s;
                for k in 0..3 {
                    let d = p[k + 1] - p[k];
                    let e = d * (1. - len[k] / d.length().max(1e-5));
                    if k == 0 { p[1] -= e } else { p[k] += e * 0.4; p[k + 1] -= e * 0.6 }
                }
                // stuffing only folds so far
                for (a, b, least) in [(0, 2, 0.58 * (len[0] + len[1])), (1, 3, 0.80 * (len[1] + len[2]))] {
                    let d = p[b] - p[a];
                    let l = d.length().max(1e-5);
                    if l < least {
                        let e = d / l * (least - l);
                        if a > 0 { p[a] -= e * 0.4 }
                        p[b] += e * 0.6;
                    }
                }
                // not through the belly, the face or the floor
                let up = body1 - body0;
                for k in 1..4 {
                    let c = body0 + up * clamp((p[k] - body0).dot(up) / up.length_squared(), 0., 1.);
                    let d = p[k] - c;
                    let need = [0., 0.140, 0.172, 0.172][k] * self.wear.build;
                    if d.length() < need {
                        p[k] = c + d.normalize_or(q * Vec3::X * side(i)) * need;
                    }
                    let e = (r3.inverse() * (p[k] - skull)) / vec3(0.225, 0.175, 0.190);
                    if e.length() < 1. {
                        p[k] = skull + r3 * (e.normalize_or(Vec3::Z) * vec3(0.225, 0.175, 0.190));
                    }
                    p[k].y = p[k].y.max(floor + 0.04);
                    // hands rest on the knees, elbows on the arms of the seat
                    if let Some(h) = sit.filter(|_| self.reach[i].is_none()) {
                        p[k].y = p[k].y.max(floor + h + [0., 0.20, 0.165, 0.150][k]);
                    }
                }
            }
            // an arm going past the body can be heard, the faster the plainer
            let past = ((p[3] - old[3]) - base * dt).length();
            self.rubbed[i] += past;
            if self.rubbed[i] > 0.24 {
                // (quick ones run together: past a point it's one long rustle)
                self.rubbed[i] = -0.10 * self.rng.f32() - 0.05 * clamp(past / dt, 0., 6.);
                let v = clamp(past / dt / 2.2, 0., 1.);
                if v > 0.06 && self.age > 0.4 {
                    self.noise.push((Fx::Rub, 0.05 + 0.15 * v));
                }
            }
            self.was[i] = old;
            self.was[i][0] = s;
            let mut r = r2;
            for k in 0..3 {
                let was = r * (rest[k + 1] - rest[k]);
                r = arc(was, p[k + 1] - p[k]) * r;
                m[4 + i * 3 + k] = bone(p[k], r, Vec3::ONE, rest[k]);
            }
        }

        // legs: from the hip to wherever the foot is
        for i in 0..2 {
            let j = 10 + i * 3;
            let (hip, knee, ankle) = (o[j], o[j + 1], o[j + 2]);
            let h = m[0].transform_point3(hip);
            let (l1, l2) = (hip.distance(knee), knee.distance(ankle));
            let f = &mut self.feet[i];
            let hang = if sit.is_some() {
                // over the edge, swinging
                let kick = drift(self.t * 1.5, self.seed + i as f32 * 5.) * if let Act::Doze(_) = self.act { 1. - ease(self.since / 3.) } else { 1. };
                Some(h + q * vec3(side(i) * 0.02, -0.080 + 0.012 * kick.abs(), 0.280 + 0.040 * kick))
            } else if self.air > 0. {
                Some(h + r0 * vec3(side(i) * 0.05, -(l1 + l2) * 0.90, -0.03 - 0.02 * self.rise))
            } else {
                None
            };
            if let Some(to) = hang {
                let sole = to - Vec3::Y * ankle.y;
                let wf = TAU * if sit.is_some() { 1.5 } else { 3.2 };
                f.v += ((sole - Vec3::Y * floor - f.at) * wf * wf - (f.v - self.vel - Vec3::Y * self.rise) * 2. * 0.7 * wf) * dt;
                f.at += f.v * dt;
                f.at.y = f.at.y.max(0.);
                f.yaw = self.yaw + side(i) * 0.10;
                f.toe = clamp(0.35 - (f.v.z.abs() + f.v.y) * 0.12, -0.5, 0.7) * if sit.is_some() { -0.5 } else { 1. };
                f.t = 1.;
            }
            let fr = Quat::from_rotation_y(f.yaw + side(i) * 0.10) * Quat::from_rotation_x(f.toe);
            let a = f.at + Vec3::Y * floor + fr * vec3(0., ankle.y, ankle.z);
            let d = a - h;
            let dist = d.length().max(1e-4);
            // squash before bending: it's a sack, not a leg
            let k = clamp(dist / (l1 + l2), 0.87, 1.14);
            let (a1, a2) = (l1 * k, l2 * k);
            let reach = dist.min((a1 + a2) * 0.9995);
            let along = (a1 * a1 - a2 * a2 + reach * reach) / (2. * reach);
            let off = (a1 * a1 - along * along).max(0.).sqrt();
            let dn = d / dist;
            let pole = q * vec3(side(i) * 0.35, if sit.is_some() { 1.2 } else { 0. }, 1.);
            let pole = (pole - dn * pole.dot(dn)).normalize_or(q * Vec3::Z);
            let kn = h + dn * along + pole * off;
            let ra = arc(r0 * (knee - hip), kn - h) * r0;
            let rb = arc(ra * (ankle - knee), a - kn) * ra;
            // stretch along the leg only
            let long = |at: Vec3, r: Quat, rest: Vec3, k: f32| bone(at, r, vec3(1. / k.sqrt(), k, 1. / k.sqrt()) * wide(0.7), rest);
            m[j] = long(h, ra, hip, k);
            m[j + 1] = long(kn, rb, knee, k);
            m[j + 2] = bone(a, fr, vec3(1., 1., 1.), ankle);
        }
        self.out = m;
        // the mouth trails after the face, like the thread it is
        self.ripple = (self.ripple + dt * (1.6 + 2.4 * self.mouth.x.z.abs())) % TAU;
        self.mouth.step(w.mouth, 1.5, 0.75, vec3(-self.push[1].y * 0.8, self.push[1].dot(q * Vec3::X) * 0.6, 0.), dt);
        self.mouth.x = self.mouth.x.clamp(vec3(-1., -1.4, -1.), vec3(2.5, 1.4, 1.4));
    }

    /// what's on their knees: a bucket of popcorn sits here
    pub fn lap(&self) -> Mat4 {
        self.out[1] * Mat4::from_translation(vec3(-0.055, 0.485, 0.265)) * Mat4::from_rotation_x(0.10)
    }

    pub fn guest(&self, floor: f32) -> Guest {
        Guest { bones: self.out, at: self.at + Vec3::Y * (floor + self.air), sway: [self.cloth[0].x, self.cloth[1].x], mouth: [self.mouth.x.x, self.mouth.x.y, self.mouth.x.z, self.ripple], wear: self.wear.clone(), floor, seen: 0, near: false }
    }
}
