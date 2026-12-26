//! What's in his hand. His hand has hold of it, so where one goes the other goes; and it's held loosely:
//! it dips as he walks, drags behind when he turns, and wobbles a bit when he stops.
use crate::scene::clamp;
use crate::visit::Snack;
use glam::{EulerRot, Mat4, Quat, Vec3, vec3};
use std::f32::consts::{PI, TAU};

/// where it's held out (from his eyes: right, up, back), how it leans, and where on it his fingers are
pub fn out(what: Snack) -> (Vec3, f32, Vec3) {
    match what {
        Snack::Corn => (vec3(0.170, -0.365, -0.47), 0.14, vec3(0.070, 0.128, 0.062)),
        Snack::Nachos => (vec3(0.135, -0.262, -0.43), 0.50, vec3(0.092, 0.020, 0.030)),
        Snack::Sweets => (vec3(0.170, -0.300, -0.42), 0.20, vec3(0.042, 0.062, 0.022)),
        Snack::HotDog => (vec3(0.175, -0.262, -0.41), 0.30, vec3(0.028, 0.052, 0.022)),
        Snack::Choc => (vec3(0.170, -0.222, -0.39), 0.24, vec3(0.008, 0.022, 0.016)),
        Snack::Slush | Snack::Soda => (vec3(0.185, -0.332, -0.43), 0.12, vec3(0.040, 0.092, 0.024)),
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

/// How it's swinging just now, as seen out of his eyes
#[derive(Clone, Default)]
pub struct Swing {
    /// moved: right, up, back. Tipped: forwards, round, over to the side
    o: Spring,
    r: Spring,
    was: Option<(Vec3, f32, f32)>,
    vel: Vec3,
    acc: Vec3,
    step: f32,
}

impl Swing {
    /// a knock: a mouthful, landing on his feet
    pub fn knock(&mut self, o: Vec3, r: Vec3) {
        self.o.v += o;
        self.r.v += r;
    }

    pub fn step(&mut self, dt: f32, eye: Vec3, yaw: f32, pitch: f32) {
        let dt = dt.max(1e-4);
        let (e, y, p) = self.was.replace((eye, yaw, pitch)).unwrap_or((eye, yaw, pitch));
        let go = eye - e;
        // (through a door, or a frame that took for ever: nothing to swing from)
        if go.length() > 0.6 || dt > 0.2 {
            (self.vel, self.acc) = (Vec3::ZERO, Vec3::ZERO);
            return;
        }
        let v = go / dt;
        let k = 1. - (-dt * 30.).exp();
        self.acc += ((v - self.vel) / dt - self.acc) * k;
        self.vel = v;
        let a = (Quat::from_rotation_y(-yaw) * self.acc).clamp_length_max(26.);
        let round = clamp(((yaw - y + PI).rem_euclid(TAU) - PI) / dt, -7., 7.);
        let up = clamp((pitch - p) / dt, -6., 6.);
        let speed = v.x.hypot(v.z);
        let on = clamp(speed / 1.5, 0., 1.5);
        self.step = (self.step + speed * dt / 0.78 * PI) % TAU;
        let (s, c) = (self.step.sin(), (self.step * 2.).cos());
        let to = vec3(round * 0.0085 + s * 0.009 * on, -up * 0.0075 + c * 0.0085 * on, 0.);
        let tip = vec3(-up * 0.035 + c * 0.030 * on, 0., round * 0.050 - s * 0.050 * on);
        let n = (dt * 240.).ceil().clamp(1., 48.);
        for _ in 0..n as i32 {
            self.o.step(to, 3.1, 0.36, vec3(-a.x * 0.75, -a.y * 0.5, -a.z * 0.55), dt / n);
            self.r.step(tip, 2.7, 0.20, vec3(-a.z * 2.4, 0., a.x * 3.6), dt / n);
        }
        self.o.x = self.o.x.clamp(vec3(-0.075, -0.060, -0.060), vec3(0.075, 0.045, 0.060));
        self.r.x = self.r.x.clamp(Vec3::splat(-0.55), Vec3::splat(0.55));
    }

    /// Where it is, held out in front of eyes at `eye` looking `q`: it tips round his fingers
    pub fn at(&self, what: Snack, eye: Vec3, q: Quat, more: Vec3) -> Mat4 {
        let (o, lean, grip) = out(what);
        let r = self.r.x;
        Mat4::from_rotation_translation(q * Quat::from_rotation_x(lean), eye + q * (o + more + self.o.x))
            * Mat4::from_translation(grip)
            * Mat4::from_quat(Quat::from_euler(EulerRot::ZXY, r.z, r.x, r.y))
            * Mat4::from_translation(-grip)
    }
    pub fn tipped(&self) -> Vec3 {
        self.r.x
    }
}

/// The same thing in the hand of somebody you're looking at (a friend, or him in a mirror): in his fist, upright, tipping with it
pub fn in_hand(what: Snack, hand: Vec3, yaw: f32, tip: Vec3) -> Mat4 {
    let (_, lean, grip) = out(what);
    Mat4::from_rotation_translation(Quat::from_rotation_y(yaw + PI) * Quat::from_euler(EulerRot::ZXY, tip.z, tip.x + lean * 0.5, 0.), hand + Quat::from_rotation_y(yaw) * vec3(0.012, 0.020, 0.040)) * Mat4::from_translation(-grip)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// however he's jerked about, it stays in his hand, and it settles when he does
    #[test]
    fn it_wobbles_and_settles() {
        let mut s = Swing::default();
        let (mut eye, mut yaw, mut most) = (vec3(0., 1.24, 0.), 0f32, 0f32);
        for i in 0..240 {
            let t = i as f32 / 60.;
            // runs, stops dead, spins round
            if t < 1. { eye.z -= 2.65 / 60. } else if t < 2. { yaw += 4. / 60. }
            s.step(1. / 60., eye, yaw, 0.);
            most = most.max(s.r.x.length());
            let m = s.at(Snack::Choc, eye, Quat::from_rotation_y(yaw), Vec3::ZERO);
            let hand = m.transform_point3(out(Snack::Choc).2);
            assert!(hand.distance(eye) < 0.62 && hand.distance(eye) > 0.25);
        }
        assert!(most > 0.12, "it never wobbled: {most}");
        for _ in 0..180 { s.step(1. / 60., eye, yaw, 0.); }
        assert!(s.r.x.length() < 0.01 && s.o.x.length() < 0.004, "still swinging: {:?} {:?}", s.r.x, s.o.x);
    }
}
