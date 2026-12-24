//! The visit itself: walking about, buying a ticket, finding your seat, and the show.
use crate::scene::{Info, Look, Reel, clamp};
use crate::show::{Machine, Panel, Programme, ROWS, Touch, seat_name};
use crate::sound::Fx;
use glam::{EulerRot, Mat4, Quat, Vec3, vec3};
use std::f32::consts::PI;

pub const EYE: f32 = 1.63;

/// What your hands are doing right now. The app fills this in every frame.
#[derive(Clone, Default, Debug)]
pub struct Hands {
    pub fwd: f32,
    pub side: f32,
    pub run: bool,
    /// how far the view turned since last time, in radians
    pub turn: (f32, f32),
    pub act: bool,
    pub eat: bool,
    pub back: bool,
    pub skip: bool,
    /// pointer over the window, -1 to 1, up is up
    pub point: Option<(f32, f32)>,
    pub click: bool,
    /// a controller at the ticket machine: the d-pad picks, A presses
    pub dpad: (i32, i32),
    pub press: bool,
    pub stick: (f32, f32),
    /// the button's still held
    pub down: bool,
    /// typed since last time (the craft table: words for a shirt)
    pub typed: String,
    pub rub: bool,
}

/// What the film is up to (the app's own player)
#[derive(Clone, Copy, Default, Debug)]
pub struct Film {
    /// found, opened and able to play
    pub ready: bool,
    pub failed: bool,
    pub paused: bool,
    pub ended: bool,
}

/// What the visit asks of the app
#[derive(Clone, Debug, PartialEq)]
pub enum Say {
    /// words at the bottom, for so long
    Line(String, f32),
    /// a ticket for this film is printing: go and find it
    Ticket(usize),
    /// the film should run from the start
    Roll,
    /// it's over, or you walked out: stop it
    Stop,
    /// you went back out to the street
    Street,
    /// redraw the ticket machine, or the paper ticket
    Machine,
    Paper,
    Ads(bool),
    Sound(Fx, f32, f32),
    /// dressed: what in, to be kept
    Dressed(String),
    /// a picture of your own for the shirt, please
    Photo,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Doorway,
    Walk,
    Machine,
    Moving,
    Seat,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage {
    Idle,
    /// sat down: the lights think about it
    House,
    Curtain,
    Ads,
    /// a breath of dark
    Dark,
    /// the film isn't here yet
    Waiting,
    Film,
    End,
    Over,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Then {
    Nothing,
    Walk,
    /// into the row, along it, turn round, sit
    Row,
    Turn,
    Sit,
    Seated,
    Stood,
}

struct Glide {
    a: Vec3,
    b: Vec3,
    y: (f32, f32),
    p: (f32, f32),
    f: (f32, f32),
    t: f32,
    d: f32,
    then: Then,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Dip {
    In,
    Out,
    Street,
}

/// something you could do right now
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do {
    UseMachine,
    Leave,
    TakeTicket,
    Popcorn,
    PopcornBack,
    Door(usize),
    Sit,
    Up,
    Lobby,
    Street,
}

#[derive(Clone, Copy, Default)]
struct Slip {
    t: f32,
    grab: Option<f32>,
    from: Mat4,
    held: f32,
    off: f32,
}

pub struct Visit {
    pub look: Look,
    pub mode: Mode,
    pub stage: Stage,
    pub machine: Machine,
    /// film and seat on your ticket
    pub ticket: Option<(usize, (usize, usize))>,
    pub hint: Option<(Do, String)>,
    pub fast: bool,
    st: f32,
    pos: Vec3,
    vel: Vec3,
    yaw: f32,
    pitch: f32,
    to: (f32, f32),
    fov: f32,
    glide: Option<Glide>,
    dip: Option<(f32, Dip)>,
    fade: (f32, f32),
    bob: f32,
    sway: f32,
    walked: f32,
    foot: f32,
    idle: f32,
    slip: Option<Slip>,
    corn: u32,
    munch: f32,
    reach: f32,
    seat: Option<(usize, f32, f32)>,
    ads_done: bool,
    ads_on: bool,
    has_ads: bool,
    press: f32,
    padded: Option<Option<Touch>>,
    pointed: Option<(f32, f32)>,
    rng: fastrand::Rng,
    pop: f32,
    told: u32,
    seen_ads: bool,
    out: Vec<Say>,
    aspect: f32,
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn ease(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}
/// catch up with `v`, faster for a bigger k
fn near(x: &mut f32, v: f32, k: f32, dt: f32) {
    *x += (v - *x) * (1. - (-dt * k).exp());
}
fn towards(a: Vec3, b: Vec3) -> (f32, f32) {
    let d = b - a;
    ((-d.x).atan2(-d.z), d.y.atan2(d.x.hypot(d.z)))
}

/// x from, x to, z from, z to
const WALLS: [[f32; 4]; 14] = [
    [-5.7, -5.18, -12., 0.], [5.18, 5.7, -6.12, 0.], [5.18, 5.7, -12., -8.08], [-5.4, 5.4, -12.3, -11.2], [-3.62, 3.62, -12., -9.5], [-5.4, 5.4, -0.12, 0.4], [5.4, 11.7, -6.12, -5.8],
    [5.4, 11.7, -8.4, -8.08], [11.45, 11.9, -8.2, -6.], [-5.4, -4.88, -2.0, -0.38], [4.42, 5.4, -3.7, -1.4], [3.3, 5.4, -5.55, -3.9], [4.6, 5.4, -1.05, -0.2], [-5.4, -4.9, -10.0, -9.5],
];
/// room to stand in the lobby? (`r`: how wide they are)
pub fn clear(x: f32, z: f32, r: f32) -> bool {
    !WALLS.iter().any(|w| x > w[0] - r && x < w[1] + r && z > w[2] - r && z < w[3] + r)
}
const DOORS: [(f32, f32); 4] = [(7.15, -8.15), (9.85, -8.15), (9.85, -6.05), (7.15, -6.05)];
const SLOT: Vec3 = vec3(-4.905, 0.765, -1.62);

impl Visit {
    pub fn new(aspect: f32) -> Self {
        Self {
            look: Look { fade: 0., ..Default::default() }, mode: Mode::Doorway, stage: Stage::Idle, machine: Machine::default(), ticket: None, hint: None, fast: false, st: 0., pos: vec3(-0.9, EYE, -1.9), vel: Vec3::ZERO, yaw: 0., pitch: 0., to: (0., 0.), fov: 62.,
            glide: None, dip: None, fade: (0., 1.), bob: 0., sway: 0., walked: 0., foot: 1., idle: 0., slip: None, corn: 0, munch: 0., reach: 1., seat: None, ads_done: false, ads_on: false, has_ads: true, press: 0., padded: None, pointed: None, rng: fastrand::Rng::new(), pop: 0., told: 0, seen_ads: false, out: vec![], aspect,
        }
    }

    pub fn aspect(&mut self, a: f32) {
        self.aspect = a;
    }
    pub fn no_ads(&mut self) {
        self.has_ads = false;
    }
    pub fn ads_over(&mut self) {
        self.ads_done = true;
    }
    pub fn ads_running(&self) -> bool {
        self.ads_on
    }
    pub fn in_seat(&self) -> bool {
        self.mode == Mode::Seat
    }
    /// is the view turned by the mouse, or is there something to point at
    pub fn looking(&self) -> bool {
        matches!(self.mode, Mode::Walk | Mode::Seat | Mode::Moving)
    }
    /// you've settled in and nothing has moved for a while
    pub fn settled(&self) -> bool {
        self.mode == Mode::Seat && self.idle > 3.
    }
    pub fn place(&mut self, room: bool, at: Vec3, yaw: f32, pitch: f32) {
        self.look.in_room = room;
        self.pos = at;
        self.yaw = yaw;
        self.pitch = pitch;
        self.to = (yaw, pitch);
        self.mode = Mode::Walk;
        self.glide = None;
        self.fade = (1., 1.);
    }
    pub fn give(&mut self, film: usize, seat: (usize, usize)) {
        self.ticket = Some((film, seat));
        self.machine.film = film;
        self.machine.seat = Some(seat);
    }

    fn sound(&mut self, f: Fx, vol: f32, pan: f32) {
        self.out.push(Say::Sound(f, vol, pan));
    }
    fn say(&mut self, s: impl Into<String>, secs: f32) {
        self.out.push(Say::Line(s.into(), secs));
    }

    fn go(&mut self, to: Vec3, at: Vec3, secs: f32, fov: f32, then: Then) {
        let (mut y, p) = towards(to, at);
        while y - self.yaw > PI {
            y -= 2. * PI;
        }
        while y - self.yaw < -PI {
            y += 2. * PI;
        }
        self.glide = Some(Glide { a: self.pos, b: to, y: (self.yaw, y), p: (self.pitch, p), f: (self.fov, fov), t: 0., d: secs.max(0.05), then });
    }

    fn blocked(&self, i: &Info, x: f32, z: f32) -> bool {
        if !self.look.in_room {
            return WALLS.iter().any(|w| x > w[0] - 0.2 && x < w[1] + 0.2 && z > w[2] - 0.2 && z < w[3] + 0.2);
        }
        let y = -z;
        if x.abs() > 5.82 || !(2.95..=14.95).contains(&y) {
            return true;
        }
        let r = ((y - (i.row0 - 0.35)) / i.pitch).floor();
        if r >= 0. && r < i.rows as f32 && x.abs() > i.aisle - 0.12 && x.abs() < i.aisle + 4.08 {
            let s = i.row0 + r * i.pitch + 0.16;
            return y > s - 0.30 && y < s + 0.36;
        }
        false
    }
    fn floor(&self, i: &Info, z: f32) -> f32 {
        let (y, a) = (-z, i.row0 - 0.35);
        if y < a { 0. } else { i.rise * (((y - a) / i.pitch).floor() + 1.).min(i.rows as f32) }
    }
    pub fn my_seat(&self, i: &Info) -> Option<(usize, Vec3, (usize, usize))> {
        let (_, s) = self.ticket?;
        let n = s.0 * 12 + 11 - s.1;
        let p = i.spots.get(n)?;
        Some((n, vec3(p[0], p[2], p[1]), s))
    }
    fn by(&self, x: f32, z: f32, r: f32, min: f32) -> bool {
        let (dx, dz) = (x - self.pos.x, z - self.pos.z);
        let l = dx.hypot(dz);
        l < r && (-self.yaw.sin() * dx - self.yaw.cos() * dz) / l.max(1e-4) > min
    }

    fn could(&self, i: &Info, p: &Programme) -> Option<(Do, String)> {
        if self.glide.is_some() || self.dip.is_some() {
            return None;
        }
        match self.mode {
            Mode::Seat => (self.idle < 3.2 || self.stage == Stage::Over).then(|| (Do::Up, "get up".into())),
            Mode::Machine => match self.machine.panel {
                Panel::Take => Some((Do::TakeTicket, "take your ticket".into())),
                Panel::Printing => None,
                _ => Some((Do::Leave, "step away".into())),
            },
            Mode::Walk if self.look.in_room => {
                if let Some((_, s, n)) = self.my_seat(i) {
                    let y = -self.pos.z;
                    if (y - (s.z - 0.35)).abs() < 1.05 && (self.pos.x.abs() < 1.3 || self.pos.x.abs() > 4.5 || (self.pos.x - s.x).abs() < 1.) {
                        return Some((Do::Sit, format!("sit in {}", seat_name(n))));
                    }
                }
                [-3.35, 3.35].iter().any(|x| self.by(*x, -15.2, 1.5, 0.6)).then(|| (Do::Lobby, "back to the lobby".into()))
            }
            Mode::Walk => {
                if self.by(-5., -1.62, 1.75, 0.5) {
                    return Some((Do::UseMachine, if self.ticket.is_some() { "get another ticket" } else { "use the ticket machine" }.into()));
                }
                if self.by(-2.1, -9.9, 1.55, 0.6) {
                    return Some(if self.corn > 0 { (Do::PopcornBack, "put the popcorn back".into()) } else { (Do::Popcorn, "take a popcorn".into()) });
                }
                for (n, (x, z)) in DOORS.iter().enumerate() {
                    if self.by(*x, *z, 1.15, 0.72) {
                        let on = self.ticket.filter(|t| t.0 / 3 == n).and_then(|t| p.film(t.0)).map(|f| f.0.title.clone());
                        return Some((Do::Door(n), on.map_or(format!("screen {}", n + 1), |t| format!("go in to {t}"))));
                    }
                }
                (self.pos.z > -0.95 && self.pos.x.abs() < 2.4 && self.yaw.cos() < -0.6).then(|| (Do::Street, "leave".into()))
            }
            _ => None,
        }
    }

    fn act(&mut self, d: Do, i: &Info, p: &Programme) {
        match d {
            Do::UseMachine => {
                self.mode = Mode::Machine;
                if self.machine.panel == Panel::Take {
                    self.machine.panel = Panel::List;
                }
                self.machine.over = None;
                self.out.push(Say::Machine);
                let h = (27f32).to_radians().tan();
                self.go(vec3(-4.9 + (0.43 / h).max(0.30 / (h * self.aspect)), 1.36, -1.62), vec3(-4.9, 1.335, -1.62), 0.95, 54., Then::Nothing);
            }
            Do::Leave => {
                self.mode = Mode::Moving;
                self.go(vec3(-3.75, EYE, -1.9), vec3(-1., 1.5, -4.6), 0.8, 62., Then::Walk);
            }
            Do::TakeTicket => {
                self.ticket = Some((self.machine.film, self.machine.seat.unwrap_or((4, 5))));
                if let Some(s) = &mut self.slip {
                    s.grab = Some(0.);
                    s.from = self.look.ticket.unwrap_or_default();
                }
                self.sound(Fx::Paper, 0.8, 0.);
                self.act(Do::Leave, i, p);
                let (f, s) = self.ticket.unwrap();
                self.say(format!("screen {}, row {}, seat {}", f / 3 + 1, &ROWS[s.0..s.0 + 1], s.1 + 1), 4.6);
            }
            Do::Popcorn => {
                self.corn = 12;
                self.reach = 0.;
                self.sound(Fx::Bucket, 0.8, 0.1);
            }
            Do::PopcornBack => {
                self.corn = 0;
                self.sound(Fx::Bucket, 0.6, 0.1);
            }
            Do::Door(n) => {
                if self.ticket.is_some_and(|t| t.0 / 3 == n) {
                    self.mode = Mode::Moving;
                    self.sound(Fx::DoorOpen, 0.9, 0.);
                    let (a, c) = self.yaw.sin_cos();
                    self.go(vec3(self.pos.x - a * 0.45, EYE, self.pos.z - c * 0.45), vec3(self.pos.x - a * 4., 1.6, self.pos.z - c * 4.), 0.9, 62., Then::Nothing);
                    self.dip = Some((0., Dip::In));
                    self.fade.1 = 0.;
                } else {
                    self.sound(Fx::DoorStuck, 0.7, 0.);
                    let t = self.ticket.map(|t| t.0 / 3 + 1);
                    self.say(t.map_or("you need a ticket. the machine is by the front doors".into(), |t| format!("your ticket says screen {t}")), 4.2);
                }
            }
            Do::Lobby => {
                self.mode = Mode::Moving;
                self.sound(Fx::DoorOpen, 0.8, 0.);
                self.dip = Some((0., Dip::Out));
                self.fade.1 = 0.;
            }
            Do::Street => {
                self.mode = Mode::Moving;
                self.sound(Fx::DoorOpen, 0.9, 0.);
                self.go(vec3(self.pos.x, EYE, -0.35), vec3(self.pos.x, 1.6, 4.), 0.9, 62., Then::Nothing);
                self.dip = Some((0., Dip::Street));
                self.fade.1 = 0.;
            }
            Do::Sit => {
                if self.stage == Stage::Over {
                    self.reset();
                }
                let Some((_, s, _)) = self.my_seat(i) else { return };
                self.mode = Mode::Moving;
                let lane = -(s.z - 0.52);
                if (self.pos.x - s.x).hypot(self.pos.z - lane) < 0.5 {
                    return self.then(Then::Turn, i);
                }
                let side = if self.pos.x.abs() > 4.6 { 5. } else { self.pos.x.abs().min(0.5) };
                let mid = vec3(s.x.signum() * side.max(0.5), s.y + EYE, lane);
                if (self.pos.x - mid.x).hypot(self.pos.z - mid.z) > 0.3 {
                    self.go(mid, vec3(s.x, s.y + 1.5, lane), 0.6, 60., Then::Row);
                } else {
                    self.then(Then::Row, i);
                }
            }
            Do::Up => {
                let Some((_, s, _)) = self.my_seat(i) else { return };
                self.mode = Mode::Moving;
                self.go(vec3(s.x, s.y + 1.62, -(s.z - 0.50)), vec3(s.x * 0.5, 2.6, 0.), 0.8, 62., Then::Stood);
            }
        }
    }

    fn then(&mut self, t: Then, i: &Info) {
        let seat = self.my_seat(i);
        match (t, seat) {
            (Then::Walk, _) => self.mode = Mode::Walk,
            (Then::Row, Some((_, s, _))) => {
                let lane = -(s.z - 0.52);
                let d = (self.pos.x - s.x).abs();
                let way = if s.x >= self.pos.x { 1. } else { -1. };
                self.go(vec3(s.x, s.y + 1.6, lane), vec3(s.x + way * 3., s.y + 1.5, lane), clamp(d * 0.55, 0.4, 2.6), 60., Then::Turn);
            }
            (Then::Turn, Some((_, s, _))) => {
                let lane = -(s.z - 0.52);
                self.go(vec3(s.x, s.y + 1.55, lane), vec3(s.x, s.y + 1.5, lane + 4.), 0.75, 60., Then::Sit);
            }
            (Then::Sit, Some((n, s, _))) => {
                self.seat = Some((n, 1., 0.));
                self.sound(Fx::SeatDown, 0.9, 0.);
                self.go(vec3(s.x, s.y + 1.17, -(s.z + 0.03)), vec3(0., 2.78, -0.3), 1.15, 56., Then::Seated);
            }
            (Then::Seated, _) => {
                self.mode = Mode::Seat;
                self.to = (self.yaw, self.pitch);
                self.idle = 0.;
                if self.stage == Stage::Idle {
                    self.stage(Stage::House);
                }
            }
            (Then::Stood, _) => {
                if let Some(s) = &mut self.seat {
                    s.2 = 1.;
                }
                self.sound(Fx::SeatUp, 0.8, 0.);
                self.mode = Mode::Walk;
            }
            _ => {}
        }
    }

    fn stage(&mut self, s: Stage) {
        self.stage = s;
        self.st = 0.;
        self.told = 0;
    }

    /// back to before the show: lights up, curtain shut
    fn reset(&mut self) {
        self.stage(Stage::Idle);
        self.look.house = 1.;
        self.look.foot = 1.;
        self.look.curtain = 0.;
        self.look.reel = Reel::None;
        self.look.screen_on = 0.;
        self.look.beam = 0.;
        self.ads_done = false;
        self.seat = None;
        if std::mem::take(&mut self.ads_on) {
            self.out.push(Say::Ads(false));
        }
    }

    fn dipped(&mut self, d: Dip, i: &Info) {
        self.fade.1 = 1.;
        self.glide = None;
        self.vel = Vec3::ZERO;
        self.fov = 62.;
        match d {
            Dip::In => {
                self.reset();
                self.look.in_room = true;
                self.pos = vec3(3.35, self.floor(i, -14.4) + EYE, -14.45);
                self.yaw = PI - 0.12;
                self.pitch = -0.02;
                self.mode = Mode::Walk;
                self.sound(Fx::DoorShut, 0.7, 0.3);
                if let Some((_, s)) = self.ticket {
                    self.say(format!("row {}, seat {}. walk down to the lamp", &ROWS[s.0..s.0 + 1], s.1 + 1), 5.2);
                }
            }
            Dip::Out => {
                let was = self.stage;
                self.reset();
                self.look.in_room = false;
                self.out.push(Say::Stop);
                let n = self.ticket.map_or(0, |t| t.0 / 3);
                if was == Stage::Over {
                    self.ticket = None;
                    self.machine.seat = None;
                }
                let (x, z) = DOORS[n];
                let f = if z < -7. { 1. } else { -1. };
                self.pos = vec3(x, EYE, z + f * 0.6);
                self.yaw = if f > 0. { PI } else { 0. };
                self.pitch = 0.;
                self.mode = Mode::Walk;
                self.sound(Fx::DoorShut, 0.6, 0.);
            }
            Dip::Street => {
                self.fade.1 = 0.;
                self.out.push(Say::Stop);
                self.out.push(Say::Street);
            }
        }
        self.to = (self.yaw, self.pitch);
    }

    fn steps(&mut self, dt: f32, h: &Hands, i: &Info) -> f32 {
        let (mut f, mut s) = (h.fwd, h.side);
        let l = f.hypot(s);
        if l > 1. {
            f /= l;
            s /= l;
        }
        let sp = if h.run { 3.7 } else { 2.05 };
        let (a, c) = self.yaw.sin_cos();
        let k = if l > 0.05 { 7. } else { 10. };
        near(&mut self.vel.x, (-a * f + c * s) * sp, k, dt);
        near(&mut self.vel.z, (-c * f - a * s) * sp, k, dt);
        let n = (self.vel.length() * dt / 0.1).max(1.).ceil();
        for _ in 0..n as i32 {
            let d = self.vel * dt / n;
            if self.blocked(i, self.pos.x + d.x, self.pos.z) { self.vel.x *= 0.4 } else { self.pos.x += d.x }
            if self.blocked(i, self.pos.x, self.pos.z + d.z) { self.vel.z *= 0.4 } else { self.pos.z += d.z }
        }
        if self.look.in_room {
            let g = self.floor(i, self.pos.z) + EYE;
            near(&mut self.pos.y, g, 9., dt);
        }
        let v = self.vel.x.hypot(self.vel.z);
        self.walked += v * dt;
        if self.walked > if h.run { 0.92 } else { 0.74 } {
            self.walked = 0.;
            self.footstep();
        }
        self.bob += v * dt * PI / 0.74;
        v
    }
    fn footstep(&mut self) {
        self.foot = -self.foot;
        let hard = !self.look.in_room && (self.pos.z < -8.35 || self.pos.z > -1.25 && self.pos.x.abs() < 2.6);
        let v = 0.5 + self.rng.f32() * 0.2;
        self.sound(if hard { Fx::StepHard } else { Fx::StepSoft }, v, self.foot * 0.13);
    }

    /// the lights and the curtain, by themselves
    fn show(&mut self, dt: f32, h: &Hands, film: &Film, spill: Option<[Vec3; 3]>) {
        self.st += dt;
        let st = self.st;
        let l = &mut self.look;
        match self.stage {
            Stage::House => {
                near(&mut l.house, if st > 1.4 { if st > 4.6 { 0. } else { 0.38 } } else { 1. }, if st > 4.6 { 0.62 } else { 0.9 }, dt);
                if st > 8.2 {
                    self.stage(Stage::Curtain);
                    self.sound(Fx::Curtain, 0.8, 0.);
                }
            }
            Stage::Curtain => {
                near(&mut l.house, 0.05, 0.9, dt);
                near(&mut l.foot, 0., if st > 1.2 { 0.55 } else { 0. }, dt);
                l.curtain = clamp(st / 6.2, 0., 1.);
                if st > 3.4 && l.reel == Reel::None && self.has_ads {
                    l.reel = Reel::Ads;
                    self.ads_on = true;
                    self.ads_done = false;
                    self.out.push(Say::Ads(true));
                    self.sound(Fx::Projector, 0.5, 0.);
                }
                if st > 6.2 {
                    let ads = self.has_ads;
                    self.stage(if ads { Stage::Ads } else { Stage::Dark });
                }
            }
            Stage::Ads => {
                near(&mut l.house, 0.05, 0.8, dt);
                near(&mut l.foot, 0., 0.8, dt);
                if self.ads_done || h.skip {
                    l.reel = Reel::None;
                    self.ads_on = false;
                    self.seen_ads = true;
                    self.out.push(Say::Ads(false));
                    self.stage(Stage::Dark);
                }
            }
            Stage::Dark => {
                near(&mut l.house, 0., 2., dt);
                if st > 1.5 {
                    if film.ready {
                        l.reel = Reel::Film;
                        self.out.push(Say::Roll);
                        self.stage(Stage::Film);
                    } else {
                        self.stage(Stage::Waiting);
                    }
                }
            }
            Stage::Waiting => {
                near(&mut l.house, 0.22, 0.6, dt);
                if film.ready {
                    self.stage(Stage::Dark);
                } else if self.told == 0 && st > 1.0 {
                    self.told = 1;
                    self.say("the reel is still on its way up the stairs", 6.);
                } else if film.failed && self.told < 2 {
                    self.told = 2;
                    self.say("the reel never turned up, sorry. pick another film at the machine", 9.);
                }
            }
            Stage::Film => {
                // pause it and someone brings the lights up a little
                near(&mut l.house, if film.paused { 0.20 } else { 0. }, if film.paused { 1.4 } else { 1. }, dt);
                near(&mut l.foot, 0., 0.8, dt);
                if film.ended {
                    l.reel = Reel::None;
                    self.stage(Stage::End);
                    self.sound(Fx::Curtain, 0.7, 0.);
                }
            }
            Stage::End => {
                near(&mut l.house, 0.85, 0.35, dt);
                near(&mut l.foot, 1., 0.4, dt);
                l.curtain = 1. - clamp((st - 0.6) / 6., 0., 1.);
                if st > 8. {
                    self.stage(Stage::Over);
                    self.say("that's the show. mind the step on the way out", 6.);
                }
            }
            Stage::Idle | Stage::Over => {}
        }
        let l = &mut self.look;
        let on = l.reel != Reel::None;
        near(&mut l.screen_on, on as u8 as f32, 5., dt);
        near(&mut l.beam, on as u8 as f32, 3., dt);
        let s = spill.filter(|_| on).unwrap_or_default();
        let k = 1. - (-dt * 11.).exp();
        for (a, b) in l.spill.iter_mut().zip(s) {
            *a += (b * 7.6 - *a) * k;
        }
        near(&mut l.exposure, if l.house < 0.2 { 1.22 } else { 1. }, 0.5, dt);
        let sum = l.spill[0] + l.spill[1] + l.spill[2];
        l.amb = Vec3::splat(0.55 * l.house) + sum * 0.05 + vec3(0.020, 0.018, 0.016);
    }

    /// One moment of the visit. `spill` is the light coming off the picture right now.
    pub fn step(&mut self, dt: f32, h: &Hands, i: &Info, p: &Programme, film: &Film, spill: Option<[Vec3; 3]>) -> Vec<Say> {
        self.look.t += dt;
        let t = self.look.t;
        let moved = h.turn.0.abs() + h.turn.1.abs() > 1e-4 || h.act || h.click || h.eat || h.back || h.fwd != 0. || h.side != 0.;
        self.idle = if moved { 0. } else { self.idle + dt };
        if self.looking() && self.glide.is_none() && self.mode != Mode::Moving {
            self.to.0 -= h.turn.0;
            self.to.1 = clamp(self.to.1 - h.turn.1, -1.3, 1.3);
        }
        let mut v = 0.;
        if let Some(g) = &mut self.glide {
            g.t += dt / g.d;
            let k = ease(g.t.min(1.));
            self.pos = g.a.lerp(g.b, k);
            self.yaw = lerp(g.y.0, g.y.1, k);
            self.pitch = lerp(g.p.0, g.p.1, k);
            self.fov = lerp(g.f.0, g.f.1, k);
            self.to = (self.yaw, self.pitch);
            if g.t >= 1. {
                let then = g.then;
                self.glide = None;
                self.vel = Vec3::ZERO;
                self.then(then, i);
            } else if matches!(g.then, Then::Turn) {
                // shuffling along the row
                self.walked += dt;
                if self.walked > 0.34 {
                    self.walked = 0.;
                    self.footstep();
                }
            }
        } else {
            match self.mode {
                Mode::Walk => {
                    near(&mut self.yaw, self.to.0, 26., dt);
                    near(&mut self.pitch, self.to.1, 26., dt);
                    v = self.steps(dt, h, i);
                }
                Mode::Seat => {
                    near(&mut self.yaw, self.to.0, 14., dt);
                    near(&mut self.pitch, self.to.1, 14., dt);
                    if matches!(self.stage, Stage::Curtain | Stage::Ads | Stage::Dark | Stage::Waiting | Stage::Film) {
                        if let Some((_, s, _)) = self.my_seat(i) {
                            // lean in until the picture fills your view
                            let d = s.z - 0.32;
                            let a = self.aspect;
                            let wide = 2. * (8.7 / 2. / if a > 2. { 0.60 } else { 0.72 } / d).atan();
                            let to = clamp(2. * ((wide / 2.).tan() / a).atan().to_degrees(), 24., 72.);
                            near(&mut self.fov, to, 0.42, dt);
                        }
                    }
                }
                Mode::Doorway => {
                    // in from the street, a step at a time
                    self.yaw = 0.;
                    self.pitch = 0.02;
                    self.pos = vec3(0., EYE, -0.75);
                    self.to = (0., 0.02);
                    if self.look.fade > 0.25 {
                        self.mode = Mode::Moving;
                        self.go(vec3(-0.15, EYE, -1.9), vec3(0.1, 1.62, -9.), 1.9, 62., Then::Walk);
                        self.sound(Fx::DoorShut, 0.5, 0.);
                    }
                }
                _ => {}
            }
        }
        if let Some((a, d)) = &mut self.dip {
            *a += dt;
            if *a > 0.95 {
                let d = *d;
                self.dip = None;
                self.dipped(d, i);
            }
        }
        near(&mut self.fade.0, self.fade.1, if self.fade.1 > 0.5 { 2.2 } else { 5. }, dt);

        // the ticket machine under your finger
        if self.press > 0. {
            self.press -= dt;
            if self.press <= 0. {
                if let Some(d) = self.machine.down.take() {
                    self.touched(d);
                }
                self.out.push(Say::Machine);
            }
        } else if self.mode == Mode::Machine && self.glide.is_none() {
            // the controller moves from thing to thing; the mouse takes over again as soon as it moves
            if h.dpad != (0, 0) {
                self.padded = Some(self.next(h.dpad));
            } else if h.point != self.pointed && h.point.is_some() {
                self.padded = None;
            }
            self.pointed = h.point;
            let over = match self.padded {
                Some(t) => t,
                None => h.point.and_then(|p| self.pick(p)).and_then(|(x, y)| self.machine.touch(x, y)),
            };
            if over != self.machine.over {
                self.machine.over = over;
                self.out.push(Say::Machine);
            }
            if h.click || h.press && self.padded.is_some() {
                if let Some(d) = over {
                    self.machine.down = Some(d);
                    self.press = if matches!(d, Touch::Film(_)) { 0.13 } else { 0.01 };
                    self.sound(Fx::Beep, 0.5, 0.);
                    self.out.push(Say::Machine);
                }
            }
        }

        self.hint = self.could(i, p);
        // (A on a controller presses what's picked on the machine, it doesn't walk you away from it)
        let act = h.act && !(h.press && self.mode == Mode::Machine && self.machine.panel != Panel::Take);
        if act || h.click && self.mode == Mode::Machine && self.machine.panel == Panel::Take {
            if let Some((d, _)) = self.hint.clone() {
                self.act(d, i, p);
                self.hint = None;
            }
        }
        if h.back && self.mode == Mode::Machine && self.machine.panel != Panel::Printing && self.glide.is_none() {
            self.act(Do::Leave, i, p);
        }
        if h.eat && self.corn > 0 && self.munch <= 0. {
            self.corn -= 1;
            self.munch = 1.;
            self.sound(Fx::Munch, 0.7, 0.05);
            if self.corn == 0 {
                self.say("all gone", 1.8);
            }
        }

        if self.look.in_room {
            self.show(dt, h, film, spill);
        } else {
            self.look.amb = Vec3::ONE;
            self.look.exposure = 1.;
            // popcorn popping, louder as you get near
            self.pop -= dt;
            if self.pop < 0. {
                self.pop = 0.03 + self.rng.f32().powi(2) * 0.42;
                let (dx, dz) = (-2.72 - self.pos.x, -10.1 - self.pos.z);
                let d = dx.hypot(dz);
                let pan = (self.yaw.cos() * dx - self.yaw.sin() * dz) / (d + 0.6);
                self.sound(Fx::Pop, 0.55 / (1. + d * d * 0.10), pan * 0.8);
            }
        }
        if let Some((n, k, to)) = &mut self.seat {
            near(k, *to, if *to < 0.5 { 6. } else { 9. }, dt);
            self.look.seat = Some((*n, *k));
        } else {
            self.look.seat = None;
        }

        // where your eyes are
        near(&mut self.sway, (v / 2.).min(1.), 7., dt);
        let (s, c) = self.yaw.sin_cos();
        let b = self.bob.sin();
        let seated = self.mode == Mode::Seat;
        self.look.eye = vec3(self.pos.x + c * b * 0.012 * self.sway, self.pos.y - b.abs() * 0.024 * self.sway + (t * 1.1).sin() * if seated { 0.0008 } else { 0.0022 }, self.pos.z - s * b * 0.012 * self.sway);
        self.look.yaw = self.yaw;
        self.look.pitch = self.pitch;
        self.look.roll = b * 0.0026 * self.sway;
        self.look.fov = self.fov;
        self.look.fade = self.fade.0;

        self.hands(dt, t);
        // a lamp at the end of your row
        self.look.lamp = match self.my_seat(i) {
            Some((_, s, _)) if self.look.in_room && self.mode == Mode::Walk && matches!(self.stage, Stage::Idle) => Some((vec3(s.x.signum() * (i.aisle - 0.13), s.y + 0.46, -(s.z - 0.02)), 0.50 + 0.35 * (t * 3.2).sin())),
            _ => None,
        };
        std::mem::take(&mut self.out)
    }

    fn touched(&mut self, d: Touch) {
        self.machine.over = None;
        match d {
            Touch::Film(n) => {
                self.machine.film = n;
                self.machine.seat = None;
                self.machine.panel = Panel::Seats;
            }
            Touch::More => self.machine.half = 1 - self.machine.half,
            Touch::Seat(r, s) => self.machine.seat = Some((r, s)),
            Touch::Back => self.machine.panel = Panel::List,
            Touch::Print => {
                self.machine.panel = Panel::Printing;
                self.slip = Some(Slip::default());
                self.sound(Fx::Print, 0.8, -0.1);
                self.out.push(Say::Paper);
                self.out.push(Say::Ticket(self.machine.film));
                self.go(vec3(-4.9 + 0.62, 1.12, -1.62), vec3(-4.9, 0.80, -1.62), 1.0, 50., Then::Nothing);
            }
        }
    }

    /// the nearest thing on the machine's screen in that direction
    fn next(&self, d: (i32, i32)) -> Option<Touch> {
        let mid = |r: &[f32; 4]| (r[0] + r[2] / 2., r[1] + r[3] / 2.);
        let now = self.machine.over.and_then(|o| self.machine.hits.iter().find(|h| h.1 == o)).map(|h| mid(&h.0));
        let Some(a) = now else { return self.machine.hits.first().map(|h| h.1) };
        let best = self.machine.hits.iter().filter_map(|h| {
            let b = mid(&h.0);
            let (x, y) = (b.0 - a.0, b.1 - a.1);
            let (along, side) = if d.0 != 0 { (x * d.0 as f32, y.abs()) } else { (y * d.1 as f32, x.abs()) };
            (along > 8.).then_some((along + side * 2.4, h.1))
        }).min_by(|a, b| a.0.total_cmp(&b.0));
        best.map(|b| b.1).or(self.machine.over)
    }

    /// where on the machine's screen (its own 900 by 1400) the pointer is
    fn pick(&self, p: (f32, f32)) -> Option<(f32, f32)> {
        let l = &self.look;
        let t = (l.fov.to_radians() / 2.).tan();
        let d = Quat::from_euler(EulerRot::YXZ, l.yaw, l.pitch, 0.) * vec3(p.0 * t * self.aspect, p.1 * t, -1.);
        let (c, n, u, v) = SCREEN;
        let k = (c - l.eye).dot(n) / d.dot(n);
        if k <= 0. {
            return None;
        }
        let q = l.eye + d * k - c;
        let (x, y) = (q.dot(u) / u.length_squared(), q.dot(v) / v.length_squared());
        (x.abs() <= 0.5 && y.abs() <= 0.5).then(|| ((x + 0.5) * 900., (0.5 - y) * 1400.))
    }

    /// what you're carrying
    fn hands(&mut self, dt: f32, t: f32) {
        let l = &self.look;
        let q = Quat::from_euler(EulerRot::YXZ, l.yaw, l.pitch, l.roll);
        let cam = Mat4::from_rotation_translation(q, l.eye);
        let half = (l.fov.to_radians() / 2.).tan();
        self.look.ticket = None;
        if let Some(s) = &mut self.slip {
            match &mut s.grab {
                None => {
                    s.t += dt / 1.7;
                    let k = s.t.min(1.);
                    let at = vec3(SLOT.x + 0.006 + k * 0.012, SLOT.y - 0.046 - (k * 24.).floor() / 24. * 0.085 + 0.05, SLOT.z);
                    self.look.ticket = Some(Mat4::from_rotation_translation(Quat::from_rotation_y(PI / 2.), at));
                    if k >= 1. && self.machine.panel == Panel::Printing {
                        self.machine.panel = Panel::Take;
                        self.out.push(Say::Machine);
                    }
                }
                Some(g) => {
                    *g = (*g + dt * 1.1).min(1.);
                    let k = ease(*g);
                    let side = -(half * 0.40 * self.aspect - 0.095).clamp(0., 0.17);
                    let to = cam * Mat4::from_rotation_translation(Quat::from_euler(EulerRot::XYZ, -0.42, 0.28, 0.10), vec3(side, -0.135 - s.off * 0.3, -0.40));
                    let (_, ra, pa) = s.from.to_scale_rotation_translation();
                    let (_, rb, pb) = to.to_scale_rotation_translation();
                    self.look.ticket = Some(Mat4::from_rotation_translation(ra.slerp(rb, k), pa.lerp(pb, k)));
                    if *g >= 1. {
                        s.held += dt;
                        if s.held > 4.2 {
                            s.off = (s.off + dt * 1.4).min(1.);
                        }
                        if s.off >= 1. {
                            self.slip = None;
                        }
                    }
                }
            }
        }
        self.look.bucket = None;
        self.munch = (self.munch - dt * 1.5).max(0.);
        if self.corn > 0 || self.munch > 0. {
            self.reach = (self.reach + dt * 1.8).min(1.);
            let hw = half * 0.52 * self.aspect;
            let m = (self.munch.min(1.) * PI).sin();
            let y = if self.mode == Mode::Seat { -0.46 * half / 0.6 - 0.06 + m * 0.10 } else { -0.30 };
            let at = vec3((hw * 0.62).min(0.25) - m * 0.06, y - (1. - ease(self.reach)) * 0.3 + m * 0.07 + self.bob.sin() * 0.005 * self.sway + (t * 1.3).sin() * 0.0012, -0.52 + m * 0.05);
            self.look.bucket = Some((cam * Mat4::from_rotation_translation(Quat::from_euler(EulerRot::XYZ, 0.16 + m * 0.12, -1.95, 0.05), at), self.corn as f32 / 12.));
        }
    }
}

/// the ticket machine's glass: middle, way it faces, across, up
pub static SCREEN: (Vec3, Vec3, Vec3, Vec3) = (vec3(-4.9025, 1.34, -1.62), vec3(1., 0., 0.), vec3(0., 0., -0.5), vec3(0., 0.75, 0.));
