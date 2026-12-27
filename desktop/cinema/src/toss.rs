//! Popcorn, thrown. A few kernels at a time: they go where you're looking, bounce off whoever's there, and lie about
//! on the carpet for a while.
use crate::scene::Info;
use crate::visit;
use glam::{EulerRot, Mat4, Quat, Vec3, vec3};

const G: f32 = 9.8;
/// (popcorn's nearly all air: it slows down in no time)
const DRAG: f32 = 0.20;
/// how long it lies there
const LIE: f32 = 45.;
const MOST: usize = 120;
/// (in the air they're a bit bigger than in the tub, or nobody'd see them)
const BIG: f32 = 1.75;

pub struct Bit {
    pub p: Vec3,
    v: Vec3,
    turn: Vec3,
    spin: Vec3,
    t: f32,
    still: bool,
    /// which kernel, and who threw it (they can't hit themselves)
    which: usize,
    from: usize,
    hit: bool,
}

/// Somebody it could land on: where their head is, how big, and who they are
#[derive(Clone, Copy, Debug)]
pub struct Head {
    pub at: Vec3,
    pub foot: f32,
    pub r: f32,
    pub who: usize,
}

#[derive(Default)]
pub struct Toss {
    pub bits: Vec<Bit>,
    rng: fastrand::Rng,
}

impl Toss {
    /// three or four, from here, that way
    pub fn throw(&mut self, at: Vec3, dir: Vec3, with: Vec3, from: usize) {
        for i in 0..8 {
            let r = |s: &mut fastrand::Rng| s.f32() * 2. - 1.;
            let off = vec3(r(&mut self.rng), r(&mut self.rng), r(&mut self.rng));
            let v = dir.normalize_or(-Vec3::Z) * (6.2 + 0.9 * r(&mut self.rng)) + Vec3::Y * 1.15 + off * 0.52 + with;
            let spin = vec3(r(&mut self.rng), r(&mut self.rng), r(&mut self.rng)) * 16.;
            self.bits.push(Bit { p: at + off * 0.035, v, turn: off * 3., spin, t: 0., still: false, which: i % 3, from, hit: false });
        }
        while self.bits.len() > MOST {
            self.bits.remove(0);
        }
    }

    /// `hit`: somebody it bounced off, how fast it was going and from where
    pub fn step(&mut self, dt: f32, room: bool, i: &Info, heads: &[Head], hit: &mut dyn FnMut(usize, usize, Vec3), land: &mut dyn FnMut(Vec3, f32)) {
        let n = (dt / 0.006).ceil().clamp(1., 12.);
        let h = dt / n;
        for b in &mut self.bits {
            b.t += dt;
            if b.still {
                continue;
            }
            for _ in 0..n as i32 {
                b.v += (-Vec3::Y * G - b.v * b.v.length() * DRAG) * h;
                let was = b.p;
                b.p += b.v * h;
                b.turn += b.spin * h;
                for q in heads.iter().filter(|q| q.who != b.from) {
                    // (a head, and a body under it)
                    let low = vec3(q.at.x, b.p.y.min(q.at.y - q.r).max(q.foot + 0.10), q.at.z);
                    for (c, r) in [(q.at, q.r), (low, q.r * 0.86)] {
                        let d = b.p - c;
                        if d.length() < r {
                            let out = d.normalize_or(Vec3::Y);
                            let go = b.v.dot(out);
                            if go < 0. {
                                if !b.hit && b.v.length() > 1.2 {
                                    hit(q.who, b.from, b.v);
                                }
                                b.hit = true;
                                b.v = (b.v - out * go * 1.35) * 0.45;
                                b.spin *= 0.6;
                            }
                            b.p = c + out * r;
                        }
                    }
                }
                let g = if room { visit::floor(i, b.p.x, b.p.z) } else { ground(b.p) };
                let stuck = shut(room, i, b.p);
                if stuck {
                    // off the wall, whichever way it came
                    let (x, z) = (shut(room, i, vec3(was.x, b.p.y, b.p.z)), shut(room, i, vec3(b.p.x, b.p.y, was.z)));
                    if !x || z {
                        b.v.x *= -0.28;
                    }
                    if !z || x {
                        b.v.z *= -0.28;
                    }
                    b.p = vec3(was.x, b.p.y, was.z);
                }
                if b.p.y < g + 0.018 {
                    // (a step up it can't climb is a wall)
                    if g - was.y > 0.05 {
                        (b.v.x, b.v.z) = (b.v.x * -0.25, b.v.z * -0.25);
                        b.p = was;
                        continue;
                    }
                    b.p.y = g + 0.018;
                    if b.v.y < -0.9 {
                        land(b.p, -b.v.y);
                    }
                    b.v.y = if b.v.y < -0.5 { b.v.y * -0.24 } else { 0. };
                    (b.v.x, b.v.z) = (b.v.x * 0.55, b.v.z * 0.55);
                    b.spin *= 0.5;
                    if b.v.length() < 0.12 {
                        b.still = true;
                        break;
                    }
                }
            }
        }
        self.bits.retain(|b| b.t < LIE);
    }

    /// through a door: what's on the floor out there stays out there, and it'll have been swept
    pub fn sweep(&mut self) {
        self.bits.clear();
    }

    pub fn shown(&self) -> Vec<(Mat4, usize)> {
        self.bits.iter().map(|b| {
            let k = ((LIE - b.t) / 1.5).clamp(0.01, 1.) * BIG;
            (Mat4::from_scale_rotation_translation(Vec3::splat(k), Quat::from_euler(EulerRot::XYZ, b.turn.x, b.turn.y, b.turn.z), b.p), b.which)
        }).collect()
    }
}

/// the floor, or what it's landed on
fn ground(p: Vec3) -> f32 {
    let r = (p.x - visit::ROUND.0).hypot(p.z - visit::ROUND.1);
    if r < visit::ROUND.2 && p.y > 0.42 { 0.45 } else { 0. }
}

/// is there something solid there
fn shut(room: bool, i: &Info, p: Vec3) -> bool {
    if !room {
        // (things you can throw over: the counter, the seats, the plants)
        let low = |w: &[f32; 4]| (w[1] - w[0]).min(w[3] - w[2]) < 1.2 && (w[1] - w[0]).max(w[3] - w[2]) < 7.2;
        // (the round seat: a cushion to land on, and the middle of it to bounce off)
        let r = (p.x - visit::ROUND.0).hypot(p.z - visit::ROUND.1);
        if r < visit::ROUND.2 && p.y < 0.42 || r < 0.46 && p.y < 0.92 {
            return true;
        }
        return visit::WALLS.iter().any(|w| p.x > w[0] && p.x < w[1] && p.z > w[2] && p.z < w[3] && !(low(w) && p.y > 0.85)) || p.y > 3.6;
    }
    let y = -p.z;
    if p.x > i.wide - 0.05 || p.x < 0.05 - i.left || y < i.screen[3] + 0.04 || y > i.deep - 0.1 {
        return true;
    }
    if (i.bar..i.bar + 0.14).contains(&p.x) && y > i.first - i.pitch / 2. && p.y < i.rise * i.rows as f32 + 1.05 {
        return true;
    }
    // the armchairs: a seat, and a back behind it
    i.spots.iter().any(|s| {
        let (dx, dz) = ((p.x - s[0]).abs(), y - s[1]);
        dx < 0.36 && (dz > -0.30 && dz < 0.42 && p.y < s[2] + 0.44 || dz > 0.24 && dz < 0.42 && p.y < s[2] + 1.02)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a handful goes a few metres, comes to rest on the floor, and never ends up in a wall or under the carpet
    #[test]
    fn it_lands_and_lies_there() {
        let i = visit::tests::screen_one();
        for (room, at, way) in [(false, vec3(0., 1.3, -2.), vec3(0.3, 0.1, -1.)), (false, vec3(4.6, 1.3, -6.), vec3(1., 0., 0.2)), (false, vec3(0., 1.3, -8.6), vec3(0., 0.2, -1.)), (true, vec3(3.0, 1.9, -7.6), vec3(-1., 0., 0.)), (true, vec3(3.0, 1.2, -3.), vec3(0., 0.4, 1.))] {
            let mut t = Toss::default();
            for _ in 0..6 {
                t.throw(at, way, Vec3::ZERO, 0);
            }
            for _ in 0..60 * 6 {
                t.step(1. / 60., room, &i, &[], &mut |_, _, _| {}, &mut |_, _| {});
            }
            for b in &t.bits {
                assert!(b.p.is_finite() && b.p.y > -0.01 && b.p.y < 3.6, "{room} {:?}", b.p);
                assert!(b.v.length() < 0.6, "still going: {:?} at {:?}", b.v, b.p);
                assert!(b.p.distance(at) > 0.3 && b.p.distance(at) < 11., "{:?}", b.p);
            }
        }
        // (and somebody in the way gets it)
        let mut t = Toss::default();
        t.throw(vec3(0., 1.3, -2.), vec3(0., 0.05, -1.), Vec3::ZERO, 0);
        let mut hits = 0;
        for _ in 0..90 {
            t.step(1. / 60., false, &i, &[Head { at: vec3(0., 1.25, -4.), foot: 0., r: 0.2, who: 3 }], &mut |w, f, _| { assert_eq!((w, f), (3, 0)); hits += 1; }, &mut |_, _| {});
        }
        assert!(hits > 0);
        // (something as wide as it's tall, like the bottom of the Christmas tree)
        let mut t = Toss::default();
        t.throw(vec3(0., 1.3, -2.), vec3(0., -0.2, -1.), Vec3::ZERO, 0);
        for _ in 0..200 {
            t.step(1. / 60., false, &i, &[Head { at: vec3(0., 0.62, -3.), foot: 0.42, r: 0.42, who: 900 }], &mut |_, _, _| {}, &mut |_, _| {});
        }
        assert!(t.bits.iter().all(|b| b.p.is_finite()));
    }
}
