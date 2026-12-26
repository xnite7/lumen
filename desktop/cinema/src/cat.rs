//! The cinema's cat. It sleeps by the fire, wakes up, wanders off somewhere else and sleeps there. Where it is goes
//! by the time of day, so everybody in the building sees it in the same place. It likes being stroked.
use crate::doll::{BONES, Cloth, Guest, Wear};
use crate::scene::clamp;
use crate::sound::Fx;
use glam::{EulerRot, Mat4, Quat, Vec3, vec3};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

/// how long it stays anywhere, in seconds, and how fast it walks
const STAY: f64 = 170.;
const PACE: f32 = 0.42;
const BIG: f32 = 1.18;
/// up on the round seat: how high that is
const SEAT: f32 = 0.455;

/// where it goes: the spot (and which way it lies), and the way there
const SPOTS: [(Vec3, f32, usize); 5] = [
    (vec3(-4.32, 0., -6.28), 0.5, 0), (vec3(-2.35, 0., -0.72), 2.6, 1), (vec3(0.02, SEAT, -5.66), 2.75, 4), (vec3(3.95, 0., -4.12), -2.2, 2), (vec3(3.05, 0., -9.18), 0.4, 3),
];
/// a ring round the lobby, clear of everything
const RING: [Vec3; 5] = [vec3(-2.35, 0., -6.15), vec3(-1.95, 0., -2.6), vec3(1.95, 0., -2.75), vec3(2.15, 0., -7.3), vec3(-1.2, 0., -7.7)];

fn spot(n: i64) -> usize {
    // (two on or three on, never the same one twice running)
    (n * 2 + n.div_euclid(7)).rem_euclid(5) as usize
}

fn way(a: usize, b: usize) -> Vec<Vec3> {
    let (from, to) = (SPOTS[a], SPOTS[b]);
    let round = |step: i32| {
        let mut v = vec![from.0, RING[from.2]];
        let mut i = from.2 as i32;
        while i != to.2 as i32 {
            i = (i + step).rem_euclid(RING.len() as i32);
            v.push(RING[i as usize]);
        }
        v.push(to.0);
        v
    };
    let long = |v: &Vec<Vec3>| v.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
    let (x, y) = (round(1), round(-1));
    if long(&x) < long(&y) { x } else { y }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Up {
    Asleep,
    /// lying down, eyes open or nearly
    Loaf,
    Sat,
    Stretch,
    Walk,
}

/// Where it is at a moment, which way it's facing and what it's doing (and since when)
#[derive(Clone, Copy, Debug)]
pub struct Whereabouts {
    pub at: Vec3,
    pub yaw: f32,
    pub up: Up,
    pub t: f32,
}

pub fn at(secs: f64) -> Whereabouts {
    let n = (secs / STAY).floor() as i64;
    let u = (secs - n as f64 * STAY) as f32;
    let (a, b) = (spot(n - 1), spot(n));
    let p = way(a, b);
    let long: f32 = p.windows(2).map(|w| w[0].distance(w[1])).sum();
    const WAKE: f32 = 3.4;
    let there = WAKE + long / PACE;
    if u < WAKE {
        return Whereabouts { at: SPOTS[a].0, yaw: SPOTS[a].1, up: if u < 1.0 { Up::Loaf } else { Up::Stretch }, t: u };
    }
    if u < there {
        let mut d = (u - WAKE) * PACE;
        let end = long - d;
        let i = p.windows(2).position(|w| { let l = w[0].distance(w[1]); if d <= l { true } else { d -= l; false } }).unwrap_or(p.len() - 2);
        let (f, t) = (p[i], p[i + 1]);
        let l = f.distance(t).max(1e-3);
        let mut q = f.lerp(t, d / l);
        // up on the seat or down off it: a jump, not a ramp
        if (f.y - t.y).abs() > 0.1 {
            let (up, side) = (t.y > f.y, 0.42);
            let near = if up { l - d } else { d };
            let k = clamp(1. - near / side, 0., 1.);
            // (feet leave the floor that far from it)
            q.y = if near > side { 0. } else { SEAT * (1. - (1. - k).powi(2)).max(k) + 0.10 * (k * PI).sin() };
        }
        let mut way = (t - f).normalize_or_zero();
        // round the corners, not at them
        if d > l - 0.35 && i + 2 < p.len() {
            way = way.lerp((p[i + 2] - t).normalize_or_zero(), (d - l + 0.35) / 0.70);
        } else if d < 0.35 && i > 0 {
            way = way.lerp((f - p[i - 1]).normalize_or_zero(), (0.35 - d) / 0.70);
        }
        let mut yaw = way.x.atan2(way.z);
        if end < 0.3 {
            yaw += turn(yaw, SPOTS[b].1) * (1. - end / 0.3);
        }
        return Whereabouts { at: q, yaw, up: Up::Walk, t: u - WAKE };
    }
    let u = u - there;
    let up = if u < 13. { Up::Sat } else if u < 24. { Up::Loaf } else { Up::Asleep };
    Whereabouts { at: SPOTS[b].0, yaw: SPOTS[b].1, up, t: u }
}

fn turn(a: f32, b: f32) -> f32 {
    (b - a + PI).rem_euclid(TAU) - PI
}
fn smooth(t: f32) -> f32 {
    let t = clamp(t, 0., 1.);
    t * t * (3. - 2. * t)
}

pub struct Cat {
    joints: Vec<(i32, Vec3)>,
    wear: Arc<Wear>,
    t: f32,
    pub here: Whereabouts,
    /// how much it's: lying, sitting, curled up, stretching, walking (0 to 1 each)
    how: [f32; 5],
    gait: f32,
    lids: f32,
    /// where its head's turned, and wants to be
    head: Vec3,
    ears: [f32; 2],
    twitch: f32,
    blink: f32,
    /// somebody's hand on it: how happy it is about that, 0 to 1
    pub happy: f32,
    stroked: bool,
    purr: f32,
    /// something landed near it: where, and how much longer it cares
    eye: Option<(Vec3, f32)>,
    hop: (f32, f32),
    rng: fastrand::Rng,
}

impl Cat {
    pub fn new(joints: &[(String, i32, Vec3)]) -> Self {
        let c = |v: [f32; 3], k: Cloth| (k, v.map(|x: f32| x.powf(2.2)));
        // (ginger, white socks)
        let of = [
            ("cat.fur", c([0.86, 0.53, 0.25], Cloth::Knit)), ("cat.stripe", c([0.66, 0.31, 0.12], Cloth::Knit)), ("cat.cream", c([0.96, 0.90, 0.78], Cloth::Knit)), ("cat.nose", c([0.86, 0.50, 0.47], Cloth::Felt)),
            ("cat.thread", c([0.22, 0.12, 0.08], Cloth::Plain)), ("cat.eye", c([0.62, 0.66, 0.28], Cloth::Felt)), ("cat.bead", c([0.05, 0.04, 0.04], Cloth::Shiny)),
        ];
        let wear = Wear { picks: [("cat".to_string(), "cat".to_string())].into(), empty: true, of: of.into_iter().map(|(k, v)| (k.to_string(), v)).collect(), ..Default::default() };
        Self {
            joints: joints.iter().map(|j| (j.1, j.2)).collect(), wear: Arc::new(wear), t: 0., here: at(0.), how: [1., 0., 1., 0., 0.], gait: 0., lids: 1., head: Vec3::ZERO, ears: [0.; 2], twitch: 2., blink: 3.,
            happy: 0., stroked: false, purr: 0., eye: None, hop: (0., 0.), rng: fastrand::Rng::new(),
        }
    }

    /// is it somewhere you could stroke it
    pub fn still(&self) -> Option<Vec3> {
        (self.here.up != Up::Walk && self.here.up != Up::Stretch).then(|| self.here.at + Vec3::Y * 0.16)
    }
    /// a hand on its back, from its shoulders to its tail (0 to 1)
    pub fn back(&self, k: f32) -> Vec3 {
        let b = self.bones();
        let (a, z) = (b[1].transform_point3(vec3(0., 0.232, 0.075)), b[0].transform_point3(vec3(0., 0.236, -0.125)));
        a.lerp(z, k) + Vec3::Y * (0.050 + 0.016 * (k * PI).sin())
    }
    pub fn stroke(&mut self) {
        self.stroked = true;
    }
    /// something fell near it
    pub fn notice(&mut self, p: Vec3) {
        let d = p.distance(self.here.at);
        if d < 0.28 && self.hop.0 <= 0. && self.eye.is_none_or(|e| e.1 < 2.4) {
            self.hop = (0.001, 1.25);
            self.eye = Some((p, 4.5));
        } else if d < 1.7 && self.here.up != Up::Asleep {
            self.eye = Some((p, 2.5));
        }
    }

    /// `you`: where your eyes are
    pub fn step(&mut self, dt: f32, secs: f64, you: Vec3, sound: &mut dyn FnMut(Fx, f32, Vec3)) {
        self.t += dt;
        let was = self.here;
        self.here = at(secs);
        if was.at.distance(self.here.at) > 1. {
            // (the first look at it)
            self.how = [0.; 5];
            self.how[match self.here.up { Up::Asleep | Up::Loaf => 0, Up::Sat => 1, Up::Stretch => 3, Up::Walk => 4 }] = 1.;
        }
        let near = |x: &mut f32, to: f32, k: f32| *x += (to - *x) * (1. - (-dt * k).exp());
        near(&mut self.happy, std::mem::take(&mut self.stroked) as u8 as f32, 2.4);
        if let Some((_, t)) = &mut self.eye {
            *t -= dt;
        }
        self.eye.take_if(|e| e.1 <= 0.);
        if self.hop.0 > 0. {
            self.hop.1 -= 9.8 * dt;
            self.hop.0 = (self.hop.0 + self.hop.1 * dt).max(0.);
            if self.hop.0 <= 0. {
                sound(Fx::Pat, 0.30, self.here.at);
            }
        }
        let up = self.here.up;
        let woken = self.happy > 0.1 || self.eye.is_some();
        let to = [
            matches!(up, Up::Asleep | Up::Loaf) as u8 as f32, (up == Up::Sat) as u8 as f32, (up == Up::Asleep) as u8 as f32 * if woken { 0.55 } else { 1. },
            if up == Up::Stretch { smooth((self.here.t - 1.1) / 0.6) * (1. - smooth((self.here.t - 2.5) / 0.6)) } else { 0. }, (up == Up::Walk) as u8 as f32,
        ];
        for (i, k) in [3.2, 3.0, 1.5, 7., 6.].into_iter().enumerate() {
            near(&mut self.how[i], to[i], k);
        }
        // four paws, one after the other
        let go = vec3(self.here.at.x - was.at.x, 0., self.here.at.z - was.at.z).length();
        if up == Up::Walk && go < 0.5 {
            let old = self.gait;
            self.gait = (self.gait + go / 0.30) % 1.;
            if (old * 2.).floor() != (self.gait * 2.).floor() && self.here.at.distance(you) < 5. {
                sound(Fx::Pat, 0.05, self.here.at);
            }
        }
        // eyes: shut asleep, half shut being stroked, a slow blink now and then
        self.blink -= dt;
        if self.blink < -0.35 {
            self.blink = 2.5 + self.rng.f32() * 5.;
        }
        let shut = if self.eye.is_some() { 0. } else if up == Up::Asleep && self.happy < 0.35 { 1. } else if self.happy > 0.25 { 0.80 } else if up == Up::Loaf { 0.42 } else { 0.06 };
        near(&mut self.lids, if self.blink < 0. { 1. } else { shut }, if self.eye.is_some() { 14. } else { 6. });
        // an ear goes, now and then
        self.twitch -= dt;
        if self.twitch < 0. {
            self.twitch = 1.5 + self.rng.f32() * 6.;
            self.ears[self.rng.usize(..2)] = 1.;
        }
        self.ears.iter_mut().for_each(|e| *e *= (-dt * 9.).exp());
        // looks at you when you come by, unless it's asleep
        let look = self.eye.map(|e| e.0).or((up != Up::Asleep && you.distance(self.here.at) < 2.6).then_some(you));
        let want = match look {
            Some(p) => {
                let d = p - (self.here.at + Vec3::Y * 0.26);
                let y = turn(self.here.yaw, d.x.atan2(d.z));
                vec3(clamp((-d.y).atan2(d.x.hypot(d.z)), -0.85, 0.7), clamp(y, -1.15, 1.15), 0.)
            }
            None if up == Up::Sat => vec3(0., 0.55 * (self.t * 0.23).sin(), 0.),
            None => Vec3::ZERO,
        };
        // (pushes its head up into your hand)
        let want = want.lerp(vec3(-0.42, 0.22 * (self.t * 1.7).sin(), 0.24 * (self.t * 1.7).cos()), self.happy);
        self.head += (want - self.head) * (1. - (-dt * 5.).exp());
        self.purr -= dt;
        if self.happy > 0.45 && self.purr <= 0. {
            self.purr = 3.1;
            sound(Fx::Purr, 0.75, self.here.at);
        }
    }

    fn bones(&self) -> [Mat4; BONES] {
        let [lie, sit, curl, stretch, walk] = self.how;
        let t = self.t;
        let o = |i: usize| self.joints[i].1;
        let breath = (t * TAU * if curl > 0.5 { 0.22 } else { 0.32 }).sin() * (0.5 + 0.5 * lie);
        let q = |x: f32, y: f32, z: f32| Quat::from_euler(EulerRot::YXZ, y, x, z);
        let mut m = [Mat4::IDENTITY; BONES];
        let round = |p: Mat4, at: Vec3, r: Quat, move_: Vec3, s: Vec3| p * Mat4::from_translation(at + move_) * Mat4::from_scale_rotation_translation(s, r, Vec3::ZERO) * Mat4::from_translation(-at);
        // the body: down on its belly, up on its front legs, bent round itself, bottom in the air
        let step = (self.gait * TAU * 2.).sin() * 0.006 * walk;
        let bend = 0.95 * curl;
        let swell = |k: f32| vec3(1. + 0.022 * breath * k, 1. + 0.018 * breath * k, 1.);
        m[0] = round(Mat4::IDENTITY, o(0), q(-0.80 * sit + 0.34 * stretch, 0.62 * bend, 0.), vec3(0.02 * bend, -0.083 * lie - 0.070 * sit + 0.006 * stretch + step, -0.02 * sit), swell(0.6));
        m[1] = round(m[0], o(1), q(0.10 * sit + 0.16 * stretch - 0.03 * lie * (1. - curl), -1.18 * bend, 0.), Vec3::ZERO, swell(1.));
        // its head, whatever its body's up to
        let level = 0.62 * sit - 0.45 * stretch;
        let nap = vec3(0.50, -0.80, 0.34) * curl;
        let awake = 1. - 0.75 * curl * (1. - self.happy);
        let h = self.head * awake;
        m[2] = round(m[1], o(2), q(level + h.x + nap.x + 0.16 * lie * (1. - curl), h.y + nap.y, h.z + nap.z), vec3(0., -0.052 * curl - 0.030 * lie * (1. - curl), 0.004 * curl), Vec3::ONE);
        for (k, s) in [(0, -1.), (1, 1.)] {
            let e = self.ears[k];
            let back = 0.35 * self.happy;
            m[3 + k] = round(m[2], o(3 + k), q(-0.25 * e - back, s * (0.5 * e + back), s * 0.12 * e), Vec3::ZERO, Vec3::ONE);
        }
        // the lids are inside the head until they come down over the eyes
        let shut = clamp(self.lids, 0., 1.);
        let (up, over) = (0.029 * (1. - shut), 0.90 + 0.10 * shut);
        m[13] = m[2] * Mat4::from_translation(o(13)) * Mat4::from_scale(Vec3::new(over, over, 0.80 + 0.20 * shut)) * Mat4::from_translation(-o(13) + vec3(0., up, -0.012 * (1. - shut)));
        // the tail: up when it walks, round itself when it sleeps, and the end's never still
        let mut p = m[0];
        for k in 0..4 {
            let f = k as f32;
            let w = (t * 1.3 - f * 0.7).sin();
            let lift = [0.62, 0.22, -0.10, -0.22][k] * walk + 0.32 * stretch + 0.02 * w + [-0.92, 0.46, -0.20, -0.36][k] * lie + [-0.10, 0.42, -0.12, -0.30][k] * sit;
            let side = (0.10 + 0.05 * f) * w * (1. - 0.6 * curl) * (0.35 + 0.65 * walk + 0.4 * sit) + [1.25, 0.95, 0.85, 0.65][k] * curl - [0.25, 0.42, 0.42, 0.42][k] * (sit + 0.7 * lie * (1. - curl)).min(1.);
            m[5 + k] = round(p, o(5 + k), q(lift, side, 0.), Vec3::ZERO, Vec3::ONE);
            p = m[5 + k];
        }
        // each leg goes from where it's sewn on to where its paw is
        for (k, (x, front)) in [(-1., true), (1., true), (-1., false), (1., false)].into_iter().enumerate() {
            let j = o(9 + k);
            let paw = vec3(j.x, 0.018, j.z);
            let from = m[if front { 1 } else { 0 }].transform_point3(j);
            // (left front with right back)
            let ph = (self.gait * 2. + if (x < 0.) == front { 0. } else { 0.5 } + if front { 0.08 } else { 0. }).fract();
            let (swing, lift) = if ph < 0.5 { (1. - ph * 4., 0.) } else { ((ph - 0.5) * 4. - 1., ((ph - 0.5) * TAU).sin()) };
            let mut to = paw + vec3(-x * 0.008 * walk, 0.034 * lift * walk, 0.044 * swing * walk);
            let rest = if front { vec3(from.x * 0.85 + x * 0.004, 0.020, from.z + 0.085) } else { vec3(from.x + x * 0.018, 0.022, from.z + 0.060) };
            let tuck = if front { vec3(from.x * 0.55, 0.024, from.z + 0.030) } else { vec3(from.x, 0.026, from.z + 0.045) };
            to = to.lerp(rest.lerp(tuck, curl), lie);
            to = to.lerp(if front { vec3(x * 0.034, 0.018, from.z + 0.012) } else { vec3(x * 0.066, 0.020, j.z + 0.070) }, sit);
            to += if front { vec3(0., 0., 0.085) } else { Vec3::ZERO } * stretch;
            let (a, b) = (paw - j, to - from);
            let r = Quat::from_rotation_arc(a.normalize_or(-Vec3::Y), b.normalize_or(-Vec3::Y));
            // (as long as it needs to be)
            let long = clamp(b.length() / a.length(), 0.45, 1.9);
            m[9 + k] = Mat4::from_translation(from) * Mat4::from_quat(r) * Mat4::from_scale(vec3(1., long, 1.)) * Mat4::from_translation(-j);
        }
        let all = Mat4::from_translation(self.here.at + Vec3::Y * self.hop.0) * Mat4::from_rotation_y(self.here.yaw) * Mat4::from_scale(Vec3::splat(BIG));
        m.map(|b| all * b)
    }

    pub fn guest(&self) -> Guest {
        Guest { bones: self.bones(), at: self.here.at, sway: [Vec3::ZERO; 2], mouth: [0.; 4], wear: self.wear.clone(), floor: if self.here.at.y > 0.3 { SEAT } else { 0. }, seen: 0, near: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a day of it: it's always somewhere it can be, never jumps across the room, and gets round everything
    #[test]
    fn it_gets_about() {
        let mut last = at(0.);
        let mut been = [false; 5];
        for i in 1..24 * 60 * 30 {
            let w = at(i as f64 / 30.);
            assert!(w.at.is_finite() && w.at.distance(last.at) < 0.09, "{:?} then {:?}", last, w);
            let r = (w.at.x - crate::visit::ROUND.0).hypot(w.at.z - crate::visit::ROUND.1);
            assert!(w.at.y > 0.05 || r > crate::visit::ROUND.2, "in the seat: {w:?}");
            assert!(!crate::visit::WALLS.iter().any(|a| w.at.x > a[0] && w.at.x < a[1] && w.at.z > a[2] && w.at.z < a[3]), "in a wall: {w:?}");
            if let Some(k) = SPOTS.iter().position(|s| s.0.distance(w.at) < 0.01) {
                been[k] = true;
            }
            last = w;
        }
        assert_eq!(been, [true; 5]);
    }
}
