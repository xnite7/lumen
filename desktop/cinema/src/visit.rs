//! The visit itself: walking about, buying a ticket, finding your seat, and the show.
use crate::scene::{Info, Look, Reel, clamp};
use std::collections::VecDeque;
use crate::show::{Machine, Panel, Programme, ROWS, Touch, seat_name};
use crate::sound::Fx;
use glam::{EulerRot, Mat4, Quat, Vec3, vec3};
use std::f32::consts::PI;

/// how tall he is
pub const TALL: f32 = 1.22;

/// The one you're walking about as. The visit says where he is and what he's up to; `sack.rs` gives him legs.
#[derive(Clone, Copy, Debug)]
pub struct You {
    /// where his feet are (y is the floor there)
    pub at: Vec3,
    pub vel: Vec3,
    /// which way he should be facing (0 is towards the front doors), when it isn't just wherever he's going
    pub face: Option<f32>,
    pub look: Option<Vec3>,
    pub sat: bool,
    /// jump, this hard
    pub hop: f32,
    pub cheer: bool,
    /// he's got popcorn: how full it is, and how far through a mouthful he is
    pub corn: Option<f32>,
    pub munch: f32,
    /// you're looking out of his eyes
    pub eyes: bool,
    /// his ticket, once he's got hold of it
    pub hold: Option<Hold>,
}
/// Taking the ticket: a hand goes to it, he holds it up for you to see, and it goes in his pocket.
#[derive(Clone, Copy, Debug)]
pub struct Hold {
    /// where it was lying
    pub from: Mat4,
    /// how far his hand's got to it, how far it's up, how far it's into his pocket
    pub reach: f32,
    pub up: f32,
    pub away: f32,
}
impl Default for You {
    fn default() -> Self {
        Self { at: Vec3::ZERO, vel: Vec3::ZERO, face: None, look: None, sat: false, hop: 0., cheer: false, corn: None, munch: 0., eyes: false, hold: None }
    }
}

/// What your hands are doing right now. The app fills this in every frame.
#[derive(Clone, Default, Debug)]
pub struct Hands {
    pub fwd: f32,
    pub side: f32,
    pub run: bool,
    /// how far the view turned since last time, in radians
    pub turn: (f32, f32),
    pub act: bool,
    /// the mouse's button, with nothing to point at: whatever's nearest to hand (never up out of your seat)
    pub tap: bool,
    pub eat: bool,
    pub back: bool,
    pub skip: bool,
    /// pointer over the window, -1 to 1, up is up
    pub point: Option<(f32, f32)>,
    pub click: bool,
    /// a controller at the ticket machine: the d-pad picks, A presses
    pub dpad: (i32, i32),
    pub press: bool,
    pub jump: bool,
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
    /// it's in your pocket: which seat
    Seat(usize, usize),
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

/// where you're watching from
#[derive(Clone, Copy, PartialEq, Debug)]
enum Shot {
    /// over his shoulder
    Behind,
    /// up at the ticket machine, and down at its tray
    Machine,
    Tray,
    /// in from the street
    Street,
    /// from the row behind, while he shuffles along to his seat
    Row,
    /// out of his own eyes
    Seat,
}

#[derive(Clone, Copy, Debug)]
struct Pose {
    at: Vec3,
    yaw: f32,
    pitch: f32,
    fov: f32,
}
impl Pose {
    fn to(at: Vec3, see: Vec3, fov: f32) -> Self {
        let (yaw, pitch) = towards(at, see);
        Self { at, yaw, pitch, fov }
    }
    fn mix(self, b: Self, k: f32) -> Self {
        Self { at: self.at.lerp(b.at, k), yaw: self.yaw + turn(self.yaw, b.yaw) * k, pitch: lerp(self.pitch, b.pitch, k), fov: lerp(self.fov, b.fov, k) }
    }
}

/// what happens when he gets where he's going by himself
#[derive(Clone, Copy, PartialEq, Debug)]
enum Then {
    Stay,
    Walk,
    /// turn round, hop up on the seat
    Turn,
    Seated,
    Stood,
}

/// something he does without being told how
struct Errand {
    path: VecDeque<Vec3>,
    pace: f32,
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

/// the ticket, from the printer to his pocket
#[derive(Clone, Copy, Default)]
struct Slip {
    t: f32,
    hold: Option<Hold>,
    held: f32,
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
    /// his feet
    pos: Vec3,
    vel: Vec3,
    face: Option<f32>,
    /// which way he's facing, near enough
    facing: f32,
    errand: Option<Errand>,
    /// up on to the seat or off it: from, to, how far along, and what then
    leap: Option<(Vec3, Vec3, f32, Then)>,
    /// standing in front of his seat, about to
    ready: f32,
    hop: f32,
    aloft: f32,
    cheer: bool,
    sat: bool,
    /// the view: which way, where it's being turned to
    yaw: f32,
    pitch: f32,
    to: (f32, f32),
    shot: Shot,
    pose: Pose,
    from: Pose,
    /// how far from the last shot to this one, and how long that takes
    mix: (f32, f32),
    /// how far behind him you are, and where he was when you last looked
    arm: f32,
    /// something's behind you: how much further up you've gone to see over it
    climb: f32,
    neck: Vec3,
    /// the seat: how far you've looked away from the picture, and whether it's still got hold of you
    off: (f32, f32),
    held: f32,
    free: bool,
    quiet: f32,
    dip: Option<(f32, Dip)>,
    fade: (f32, f32),
    idle: f32,
    slip: Option<Slip>,
    corn: u32,
    munch: f32,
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
    /// back to a film you walked out on: it's on already, no curtain and nothing before it
    again: bool,
    out: Vec<Say>,
    aspect: f32,
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn ease(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}
/// from one way of facing to another, the short way round
fn turn(a: f32, b: f32) -> f32 {
    (b - a + PI).rem_euclid(2. * PI) - PI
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
/// the floor in screen one goes up in steps
pub fn floor(i: &Info, z: f32) -> f32 {
    let (y, a) = (-z, i.row0 - 0.35);
    if y < a { 0. } else { i.rise * (((y - a) / i.pitch).floor() + 1.).min(i.rows as f32) }
}
const DOORS: [(f32, f32); 4] = [(7.15, -8.15), (9.85, -8.15), (9.85, -6.05), (7.15, -6.05)];
/// where a ticket comes out of the machine, and the corner of the tray it lands in
const SLOT: Vec3 = vec3(-4.913, 0.765, -1.62);
const TRAY: Vec3 = vec3(-4.856, 0.6135, -1.62);
/// how tall a ticket is
const SLIP: f32 = 0.098;
/// how long it takes to come out, to be cut off, to fall (the sound's made to the same times)
const FEED: f32 = 1.16;
/// (once you've looked down at it)
const WAIT: f32 = 0.60;
const CUT: f32 = 0.15;
const FALL: f32 = 0.16;

/// a ticket with the middle of its bottom edge here, leaning back this far from lying flat
fn slip(foot: Vec3, lean: f32) -> Mat4 {
    let (s, c) = lean.sin_cos();
    let up = vec3(-c, s, 0.);
    Mat4::from_cols(vec3(0., 0., -1.).extend(0.), up.extend(0.), vec3(s, c, 0.).extend(0.), (foot + up * SLIP / 2.).extend(1.))
}
/// `t` seconds after the printer starts
fn printed(t: f32) -> Mat4 {
    let t = (t - WAIT).max(0.);
    let out = |k: f32| {
        // pushed out flat, and its own weight brings the end down
        let lean = 0.08 + 0.56 * k.powf(1.6);
        (SLOT + vec3(lean.cos(), -lean.sin(), 0.) * SLIP * 0.95 * k, lean)
    };
    if t < FEED + CUT {
        // (a line at a time)
        let k = (t / FEED).min(1.) * 30.;
        let k = ((k.floor() + ease(k.fract())) / 30.).min(1.);
        let (f, l) = out(k);
        return slip(f, l);
    }
    let rest = ((SLOT.x - 0.006 - TRAY.x).abs() / SLIP).acos();
    let (f, l) = out(1.);
    let t = t - FEED - CUT;
    let k = (t / FALL).min(1.);
    if k < 1. {
        return slip(vec3(lerp(f.x, TRAY.x, k), lerp(f.y, TRAY.y, k * k), f.z), lerp(l, rest + 0.12, k));
    }
    let t = t - FALL;
    slip(TRAY, rest + 0.12 * (-t * 13.).exp() * (t * 34.).cos())
}

impl Visit {
    pub fn new(aspect: f32) -> Self {
        let pose = Pose { at: vec3(0., 1.5, -0.45), yaw: 0., pitch: 0., fov: 58. };
        Self {
            look: Look { fade: 0., ..Default::default() }, mode: Mode::Doorway, stage: Stage::Idle, machine: Machine::default(), ticket: None, hint: None, fast: false, st: 0., pos: vec3(0., 0., -0.95), vel: Vec3::ZERO, face: None, facing: PI,
            errand: None, leap: None, ready: 0., hop: 0., aloft: 0., cheer: false, sat: false, yaw: 0., pitch: -0.10, to: (0., -0.10), shot: Shot::Street, pose, from: pose, mix: (1., 1.), arm: 1.2, climb: 0., neck: vec3(0., 1.1, -0.95), off: (0., 0.), held: 0., free: false, quiet: 0.,
            dip: None, fade: (0., 1.), idle: 0., slip: None, corn: 0, munch: 0., seat: None, ads_done: false, ads_on: false, has_ads: true, press: 0., padded: None, pointed: None, rng: fastrand::Rng::new(), pop: 0., told: 0, seen_ads: false, again: false, out: vec![], aspect,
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
    /// straight to somewhere (tests, and a computer with no graphics card)
    pub fn place(&mut self, room: bool, at: Vec3, yaw: f32, pitch: f32) {
        self.look.in_room = room;
        self.pos = at;
        self.neck = at + Vec3::Y * NECK;
        (self.yaw, self.pitch, self.to) = (yaw, pitch, (yaw, pitch));
        self.facing = yaw + PI;
        self.face = Some(self.facing);
        self.mode = Mode::Walk;
        (self.errand, self.leap, self.sat) = (None, None, false);
        self.shot = Shot::Behind;
        self.mix = (1., 1.);
        self.arm = 2.2;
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

    /// watch from somewhere else, over so many seconds
    fn cut(&mut self, s: Shot, secs: f32) {
        self.from = self.pose;
        self.shot = s;
        self.mix = (0., secs.max(0.01));
    }
    /// off he goes
    fn send(&mut self, path: impl IntoIterator<Item = Vec3>, pace: f32, then: Then) {
        self.face = None;
        self.errand = Some(Errand { path: path.into_iter().collect(), pace, then });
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

    /// is there anything in the way of looking from here?
    fn solid(&self, p: Vec3) -> bool {
        if self.look.in_room {
            return p.x.abs() > 5.95 || !(0.9..=15.08).contains(&-p.z) || p.y > 5.6;
        }
        let r = 0.13;
        // (over the counter's fine, but not through the popcorn machine)
        p.y > 3.45 || WALLS.iter().enumerate().any(|(n, w)| p.x > w[0] - r && p.x < w[1] + r && p.z > w[2] - r && p.z < w[3] + r && !(n == 4 && p.y > 1.35 && !(-3.3..-2.1).contains(&p.x) && p.z > -10.4))
    }
    /// the lowest you can look from there: over the seats, off the floor
    fn least(&self, i: &Info, p: Vec3) -> f32 {
        if !self.look.in_room {
            return 0.30;
        }
        let g = floor(i, p.z);
        let y = -p.z;
        let rows = y > i.row0 - 0.4 && y < i.row0 - 0.35 + i.pitch * i.rows as f32 && p.x.abs() > i.aisle - 0.2 && p.x.abs() < i.aisle + 4.2;
        g + if rows { 1.75 } else { 0.34 }
    }
    pub fn my_seat(&self, i: &Info) -> Option<(usize, Vec3, (usize, usize))> {
        let (_, s) = self.ticket?;
        let n = s.0 * 12 + 11 - s.1;
        let p = i.spots.get(n)?;
        Some((n, vec3(p[0], p[2], p[1]), s))
    }
    fn by(&self, x: f32, z: f32, r: f32, min: f32) -> bool {
        let (dx, dz) = (x - self.pos.x, z - self.pos.z);
        let l = dx.hypot(dz).max(1e-4);
        // (either of you looking at it will do)
        l < r && ((-self.yaw.sin() * dx - self.yaw.cos() * dz) / l).max((self.facing.sin() * dx + self.facing.cos() * dz) / l) > min
    }

    fn could(&self, i: &Info, p: &Programme) -> Option<(Do, String)> {
        if self.errand.is_some() || self.leap.is_some() || self.ready > 0. || self.dip.is_some() || self.mix.0 < 0.55 {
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
                if self.by(-5., -1.62, 2.3, 0.6) {
                    return Some((Do::UseMachine, if self.ticket.is_some() { "get another ticket" } else { "use the ticket machine" }.into()));
                }
                if self.by(-2.1, -9.9, 1.7, 0.6) {
                    return Some(match self.corn {
                        0 => (Do::Popcorn, "take a popcorn".into()),
                        12 => (Do::PopcornBack, "put the popcorn back".into()),
                        _ => (Do::Popcorn, "fill it up again".into()),
                    });
                }
                for (n, (x, z)) in DOORS.iter().enumerate() {
                    if self.by(*x, *z, 1.3, 0.72) {
                        let on = self.ticket.filter(|t| t.0 / 3 == n).and_then(|t| p.film(t.0)).map(|f| f.0.title.clone());
                        return Some((Do::Door(n), on.map_or(format!("screen {}", n + 1), |t| format!("{} to {t}", if self.on() { "back in" } else { "go in" }))));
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
                // he waits beside it, out of your way
                self.send([vec3(-4.35, 0., -2.72)], 1.2, Then::Stay);
                self.cut(Shot::Machine, 1.05);
            }
            Do::Leave => {
                self.mode = Mode::Walk;
                self.face = None;
                // (along the wall, not away from it: there's room behind him that way)
                let (y, _) = towards(self.pos, vec3(-3.1, 0., -9.));
                (self.yaw, self.pitch) = (y, -0.14);
                self.to = (self.yaw, self.pitch);
                self.arm = 2.0;
                self.neck = self.pos + Vec3::Y * NECK;
                self.cut(Shot::Behind, 1.0);
            }
            Do::TakeTicket => {
                self.ticket = Some((self.machine.film, self.machine.seat.unwrap_or((4, 5))));
                if let Some(s) = &mut self.slip {
                    s.hold = Some(Hold { from: self.look.ticket.unwrap_or_default(), reach: 0., up: 0., away: 0. });
                }
                self.act(Do::Leave, i, p);
                // (still turned to the tray)
                self.face = Some((TRAY.x - self.pos.x).atan2(TRAY.z - self.pos.z));
                let (f, s) = self.ticket.unwrap();
                self.out.push(Say::Seat(s.0, s.1));
                self.say(format!("screen {}, row {}, seat {}", f / 3 + 1, &ROWS[s.0..s.0 + 1], s.1 + 1), 4.6);
            }
            Do::Popcorn => {
                self.corn = 12;
                self.munch = 0.;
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
                    let (x, z) = DOORS[n];
                    let past = if z < -7. { -0.5 } else { 0.5 };
                    self.send([vec3(x, 0., z - past * 0.6), vec3(x, 0., z + past)], 1.3, Then::Stay);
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
                let x = 3.35 * self.pos.x.signum();
                self.send([vec3(x, 0., -15.3)], 1.3, Then::Stay);
                self.dip = Some((0., Dip::Out));
                self.fade.1 = 0.;
            }
            Do::Street => {
                self.mode = Mode::Moving;
                self.sound(Fx::DoorOpen, 0.9, 0.);
                self.send([vec3(self.pos.x.clamp(-1.5, 1.5), 0., 0.6)], 1.3, Then::Stay);
                self.dip = Some((0., Dip::Street));
                self.fade.1 = 0.;
            }
            Do::Sit => {
                if self.stage == Stage::Over {
                    self.reset();
                }
                let Some((_, s, _)) = self.my_seat(i) else { return };
                self.mode = Mode::Moving;
                let lane = -(s.z - LANE);
                let spot = vec3(s.x, 0., lane);
                let side = if self.pos.x.abs() > 4.6 { 5. } else { self.pos.x.abs().min(0.5) };
                let mid = vec3(s.x.signum() * side.max(0.5), 0., lane);
                // (already in the row: straight along it)
                let near = (self.pos.z - lane).abs() < 0.25 && self.pos.x.abs() > i.aisle && self.pos.x.abs() < 4.6;
                let path: Vec<Vec3> = if near { vec![spot] } else { vec![mid, spot] };
                self.send(path, 1.05, Then::Turn);
                self.cut(Shot::Row, 1.5);
            }
            Do::Up => {
                let Some((_, s, _)) = self.my_seat(i) else { return };
                self.mode = Mode::Moving;
                self.sat = false;
                self.hop = 1.5;
                self.leap = Some((self.pos, vec3(s.x, self.pos.y, -(s.z - LANE)), 0., Then::Stood));
                if let Some(s) = &mut self.seat {
                    s.2 = 1.;
                }
                self.sound(Fx::SeatUp, 0.8, 0.);
                // back out of his eyes, still facing the picture
                (self.yaw, self.pitch) = (PI + clamp(turn(PI, self.pose.yaw), -0.5, 0.5), -0.06);
                self.to = (self.yaw, self.pitch);
                self.arm = 1.7;
                self.neck = self.pos + Vec3::Y * NECK;
                self.cut(Shot::Behind, 1.15);
            }
        }
    }

    fn then(&mut self, t: Then, i: &Info) {
        match t {
            Then::Stay => {}
            Then::Walk => self.mode = Mode::Walk,
            Then::Turn => {
                self.face = Some(0.);
                self.ready = 0.42;
            }
            Then::Seated => {
                self.mode = Mode::Seat;
                self.idle = 0.;
                (self.off, self.held, self.free) = ((0., 0.), 0., false);
                self.cut(Shot::Seat, 1.7);
                if self.stage == Stage::Idle {
                    self.stage(Stage::House);
                }
            }
            Then::Stood => self.mode = Mode::Walk,
        }
        let _ = i;
    }

    fn stage(&mut self, s: Stage) {
        self.stage = s;
        self.st = 0.;
        self.told = 0;
    }

    /// is the film (or what comes before it) on in there?
    fn on(&self) -> bool {
        !matches!(self.stage, Stage::Idle | Stage::Over)
    }
    /// back for the rest of a film you walked out on: your ticket's still good, and it's on when you go in
    pub fn resume(&mut self, film: usize, seat: (usize, usize), on: bool) {
        self.give(film, seat);
        if on {
            self.again = true;
            (self.look.house, self.look.foot, self.look.curtain) = (0., 0., 1.);
            self.stage(Stage::Dark);
        }
    }

    /// back to before the show: lights up, curtain shut
    fn reset(&mut self) {
        self.stage(Stage::Idle);
        self.again = false;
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

    /// that's that film done with
    fn finish(&mut self) {
        if self.stage == Stage::Over {
            self.ticket = None;
            self.machine.seat = None;
        }
        self.reset();
        self.out.push(Say::Stop);
    }

    fn dipped(&mut self, d: Dip, i: &Info) {
        self.fade.1 = 1.;
        (self.errand, self.leap, self.ready, self.sat) = (None, None, 0., false);
        self.vel = Vec3::ZERO;
        self.face = None;
        self.shot = Shot::Behind;
        self.mix = (1., 1.);
        match d {
            Dip::In => {
                // (it doesn't wait for you, and it doesn't start again for you either)
                let on = self.on();
                if !on {
                    self.reset();
                }
                self.seat = None;
                self.look.in_room = true;
                self.pos = vec3(3.35, floor(i, -14.4), -14.75);
                self.yaw = PI - 0.42;
                self.pitch = -0.12;
                // a couple of steps in, so there's room behind him
                self.send([vec3(3.05, 0., -13.75)], 1.1, Then::Walk);
                self.mode = Mode::Moving;
                self.sound(Fx::DoorShut, 0.7, 0.3);
                if let Some((_, s)) = self.ticket {
                    self.say(format!("{}row {}, seat {}. walk down to the lamp", if on && self.stage == Stage::Film { "it's on. " } else { "" }, &ROWS[s.0..s.0 + 1], s.1 + 1), 5.2);
                }
            }
            Dip::Out => {
                self.look.in_room = false;
                self.seat = None;
                let n = self.ticket.map_or(0, |t| t.0 / 3);
                // the film goes on without you. (once it's over, so is your ticket)
                if !self.on() {
                    self.finish();
                }
                let (x, z) = DOORS[n];
                let f = if z < -7. { 1. } else { -1. };
                self.pos = vec3(x, 0., z + f * 0.35);
                self.yaw = if f > 0. { PI } else { 0. } + 0.9 * f;
                self.pitch = -0.12;
                self.send([vec3(x, 0., z + f * 0.95)], 1.1, Then::Walk);
                self.mode = Mode::Moving;
                self.sound(Fx::DoorShut, 0.6, 0.);
            }
            Dip::Street => {
                self.fade.1 = 0.;
                self.out.push(Say::Stop);
                self.out.push(Say::Street);
            }
        }
        self.to = (self.yaw, self.pitch);
        self.facing = self.yaw + PI;
        self.arm = 0.9;
        self.neck = self.pos + Vec3::Y * NECK;
    }

    /// you're steering
    fn steps(&mut self, dt: f32, h: &Hands, i: &Info) {
        let (mut f, mut s) = (h.fwd, h.side);
        let l = f.hypot(s);
        if l > 1. {
            f /= l;
            s /= l;
        }
        let sp = if h.run { 2.65 } else { 1.50 };
        let (a, c) = self.yaw.sin_cos();
        let k = if self.aloft > 0. { 2. } else if l > 0.05 { 7. } else { 10. };
        near(&mut self.vel.x, (-a * f + c * s) * sp, k, dt);
        near(&mut self.vel.z, (-c * f - a * s) * sp, k, dt);
        let n = (self.vel.length() * dt / 0.1).max(1.).ceil();
        for _ in 0..n as i32 {
            let d = self.vel * dt / n;
            if self.blocked(i, self.pos.x + d.x, self.pos.z) { self.vel.x *= 0.4 } else { self.pos.x += d.x }
            if self.blocked(i, self.pos.x, self.pos.z + d.z) { self.vel.z *= 0.4 } else { self.pos.z += d.z }
        }
        // (A on a controller, with nothing to press it for: a jump)
        if (h.jump || h.press && self.hint.is_none()) && self.aloft <= 0. {
            self.hop = 2.35;
            self.aloft = 0.50;
        }
    }

    /// getting somewhere by himself
    fn errands(&mut self, dt: f32, i: &Info) {
        if let Some((a, b, t, then)) = &mut self.leap {
            *t += dt / 0.40;
            let k = ease(t.min(1.));
            let at = a.lerp(*b, k);
            self.vel = vec3(at.x - self.pos.x, 0., at.z - self.pos.z) / dt.max(1e-3);
            self.pos = vec3(at.x, self.pos.y, at.z);
            if *t >= 1. {
                let then = *then;
                self.leap = None;
                self.vel = Vec3::ZERO;
                self.then(then, i);
            }
            return;
        }
        if self.ready > 0. {
            self.ready -= dt;
            near(&mut self.vel.x, 0., 12., dt);
            near(&mut self.vel.z, 0., 12., dt);
            if self.ready <= 0. {
                if let Some((n, s, _)) = self.my_seat(i) {
                    self.seat = Some((n, 1., 0.));
                    self.sound(Fx::SeatDown, 0.9, 0.);
                    self.sat = true;
                    self.hop = 1.75;
                    self.leap = Some((self.pos, vec3(s.x, self.pos.y, -(s.z - 0.15)), 0., Then::Seated));
                }
            }
            return;
        }
        let Some(e) = &mut self.errand else {
            near(&mut self.vel.x, 0., 9., dt);
            near(&mut self.vel.z, 0., 9., dt);
            return;
        };
        let Some(&to) = e.path.front() else {
            let then = e.then;
            self.errand = None;
            return self.then(then, i);
        };
        let d = vec3(to.x - self.pos.x, 0., to.z - self.pos.z);
        let last = e.path.len() == 1;
        let l = d.length();
        if l < if last { 0.05 } else { 0.16 } {
            e.path.pop_front();
            return;
        }
        let v = d / l * e.pace * if last { clamp(l / 0.30, 0.22, 1.) } else { 1. };
        near(&mut self.vel.x, v.x, 9., dt);
        near(&mut self.vel.z, v.z, 9., dt);
        // (never past it)
        let go = (self.vel * dt).clamp_length_max(l.max(0.001));
        self.pos += vec3(go.x, 0., go.z);
    }

    /// Where to watch from, right now
    fn aim(&mut self, dt: f32, i: &Info) -> Pose {
        let wide = |deg: f32, a: f32| if a < 1.5 { deg * 1.12 } else { deg };
        match self.shot {
            Shot::Behind => {
                // over his shoulder, as far back as there's room for
                let want = self.pos + Vec3::Y * NECK;
                near(&mut self.neck.x, want.x, 16., dt);
                near(&mut self.neck.z, want.z, 16., dt);
                near(&mut self.neck.y, want.y, 7., dt);
                let full = if self.look.in_room { 2.25 } else { 2.45 };
                let off = 0.30;
                let from = self.neck + Vec3::Y * 0.12;
                let way = |pitch: f32| { let q = Quat::from_euler(EulerRot::YXZ, self.yaw, pitch, 0.); (q * Vec3::Z, q * Vec3::X) };
                let room = |pitch: f32| {
                    let (back, side) = way(pitch);
                    let mut l = 0f32;
                    while l < full && !self.solid(from + back * (l + 0.10) + side * off * ((l + 0.1) / full).min(1.)) {
                        l += 0.06;
                    }
                    l.min(full)
                };
                // a wall or a counter behind you: up, and look down over his head
                let steep = |c: f32| (self.pitch - c).max(-1.22).min(self.pitch);
                let (mut best, mut over) = (room(self.pitch), 0.);
                for c in [0.14, 0.28, 0.42, 0.56, 0.70, 0.84] {
                    if best >= 1.12 {
                        break;
                    }
                    let l = room(steep(c));
                    if l > best + 0.08 {
                        (best, over) = (l, c);
                    }
                }
                near(&mut self.climb, over, 5., dt);
                let pitch = (self.pitch - self.climb).max(-1.22).min(self.pitch);
                let got = {
                    let (back, side) = { let q = Quat::from_euler(EulerRot::YXZ, self.yaw, pitch, 0.); (q * Vec3::Z, q * Vec3::X) };
                    let mut l = 0f32;
                    while l < full && !self.solid(from + back * (l + 0.10) + side * off * ((l + 0.1) / full).min(1.)) {
                        l += 0.06;
                    }
                    l.min(full)
                };
                let q = Quat::from_euler(EulerRot::YXZ, self.yaw, pitch, 0.);
                let (back, side) = (q * Vec3::Z, q * Vec3::X);
                // in at once, out again gently
                if got < self.arm { near(&mut self.arm, got, 22., dt) } else { near(&mut self.arm, got, 2.6, dt) }
                let l = self.arm;
                let mut at = from + back * l + side * off * (l / full);
                let least = self.least(i, at);
                let up = (least - at.y).max(0.);
                at.y += up;
                at.y = at.y.min(if self.look.in_room { 5.5 } else { 3.4 });
                let down = (up / (l + 0.7)).atan();
                Pose { at, yaw: self.yaw, pitch: pitch - down * 0.75, fov: wide(58., self.aspect) }
            }
            Shot::Machine => {
                let h = (27f32).to_radians().tan();
                Pose::to(vec3(-4.9 + (0.43 / h).max(0.30 / (h * self.aspect)), 1.36, -1.62), vec3(-4.9, 1.335, -1.62), 54.)
            }
            Shot::Tray => Pose::to(vec3(-4.9 + 0.62, 1.12, -1.62), vec3(-4.9, 0.80, -1.62), 50.),
            Shot::Street => Pose { at: vec3(0., 1.45, -0.42), yaw: 0., pitch: -0.06, fov: 58. },
            Shot::Row => {
                let Some((_, s, _)) = self.my_seat(i) else { return self.pose };
                let z = (-(s.z) - 2.0).max(-14.95);
                let x = lerp(self.pos.x, s.x, 0.6);
                Pose::to(vec3(x * 0.96, floor(i, z).max(s.y) + 1.85, z), vec3(x * 0.86, s.y + 1.0, -(s.z - 1.0)), 58.)
            }
            Shot::Seat => {
                let Some((_, s, _)) = self.my_seat(i) else { return self.pose };
                let at = vec3(s.x, s.y + 1.17, -(s.z - 0.05));
                let on = self.held * (self.look.screen_on.max((self.stage == Stage::Curtain) as u8 as f32 * 0.6)).min(1.);
                // the picture, framed: as wide as it'll go with a bit of the room round it
                let (w, h) = (i.screen[0], i.screen[1]);
                let d = s.z - 0.32;
                let a = self.aspect;
                let by_w = (w / 2. / 0.90 / d) / a;
                let by_h = h / 2. / 0.84 / d;
                let close = clamp(2. * by_w.max(by_h).atan().to_degrees(), 20., 76.);
                let (y, p) = towards(at, vec3(0., i.screen[2] + h / 2., -0.32));
                // nobody sits perfectly straight
                let t = self.look.t;
                let idle = ((t * 0.21).sin() * 0.0032 + 0.006, (t * 0.27 + 1.).sin() * 0.0022 - 0.004);
                let (yaw, pitch) = (y + self.off.0 + idle.0, p + self.off.1 + idle.1);
                // (a head tips from the neck: look down and your eyes come out over your chest)
                let tip = ease(clamp(-pitch / 1.1, 0., 1.));
                let at = at + vec3(-yaw.sin(), -0.10, -yaw.cos()) * 0.215 * tip;
                Pose { at, yaw, pitch, fov: lerp(60., close, ease(on)) }
            }
        }
    }

    /// the film has hold of you: pull, and it gives a little; keep pulling and it lets go; look back and it has you again
    fn magnet(&mut self, dt: f32, h: &Hands) {
        let on = matches!(self.stage, Stage::Curtain | Stage::Ads | Stage::Dark | Stage::Waiting | Stage::Film);
        let turned = h.turn.0.hypot(h.turn.1);
        self.quiet = if turned > 0.0004 { 0. } else { self.quiet + dt };
        // how stiffly the mouse moves your head
        let give = if !on || self.free { 1. } else { 0.42 };
        self.off.0 = clamp(self.off.0 - h.turn.0 * give, -2.6, 2.6);
        self.off.1 = clamp(self.off.1 - h.turn.1 * give, -1.2, 1.1);
        let far = self.off.0.hypot(self.off.1 * 1.3);
        const REACH: f32 = 0.34;
        if on && !self.free {
            // the nearer you are, the harder it holds
            let pull = 1.15 + 2.6 * (1. - clamp(far / REACH, 0., 1.)).powi(2);
            near(&mut self.off.0, 0., pull, dt);
            near(&mut self.off.1, 0., pull, dt);
            if far > REACH {
                self.free = true;
            }
        } else if on && self.free && self.quiet > 0.30 && far < REACH * 0.92 {
            self.free = false;
        }
        let want = (on && !self.free) as u8 as f32 * (1. - 0.45 * clamp(far / REACH, 0., 1.));
        let k = if want > self.held { 0.85 } else { 3.2 };
        near(&mut self.held, want, k, dt);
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
                } else if self.told == 0 && st > 1.0 && self.look.in_room {
                    self.told = 1;
                    self.say("the reel is still on its way up the stairs", 6.);
                } else if film.failed && self.told < 2 && self.look.in_room {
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
                    if self.look.in_room {
                        self.say("that's the show. mind the step on the way out", 6.);
                    } else {
                        self.finish();
                    }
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
        l.focus = self.held * l.screen_on;
        near(&mut l.exposure, if l.house < 0.2 { 1.22 } else { 1. }, 0.5, dt);
        let sum = l.spill[0] + l.spill[1] + l.spill[2];
        l.amb = Vec3::splat(0.55 * l.house) + sum * 0.05 + vec3(0.020, 0.018, 0.016);
    }

    /// One moment of the visit. `spill` is the light coming off the picture right now.
    pub fn step(&mut self, dt: f32, h: &Hands, i: &Info, p: &Programme, film: &Film, spill: Option<[Vec3; 3]>) -> Vec<Say> {
        self.look.t += dt;
        let t = self.look.t;
        let moved = h.turn.0.abs() + h.turn.1.abs() > 1e-4 || h.act || h.tap || h.click || h.eat || h.back || h.fwd != 0. || h.side != 0.;
        self.idle = if moved { 0. } else { self.idle + dt };
        (self.hop, self.cheer) = (0., false);
        self.aloft = (self.aloft - dt).max(0.);
        if self.mode == Mode::Seat {
            self.magnet(dt, h);
        } else if self.looking() && self.shot == Shot::Behind {
            self.to.0 -= h.turn.0;
            self.to.1 = clamp(self.to.1 - h.turn.1, -1.15, 0.62);
            near(&mut self.yaw, self.to.0, 26., dt);
            near(&mut self.pitch, self.to.1, 26., dt);
        }
        match self.mode {
            Mode::Walk => self.steps(dt, h, i),
            Mode::Doorway => {
                // in from the street
                if self.look.fade > 0.25 {
                    self.mode = Mode::Moving;
                    self.send([vec3(0., 0., -2.9)], 1.15, Then::Walk);
                    self.arm = 1.4;
                    self.cut(Shot::Behind, 2.4);
                    self.sound(Fx::DoorShut, 0.5, 0.);
                    if let Some((f, s)) = self.ticket {
                        self.say(format!("your ticket's still good. screen {}, row {}, seat {}", f / 3 + 1, &ROWS[s.0..s.0 + 1], s.1 + 1), 5.6);
                    }
                }
            }
            Mode::Seat => self.vel = Vec3::ZERO,
            _ => self.errands(dt, i),
        }
        if self.look.in_room {
            let g = floor(i, self.pos.z);
            near(&mut self.pos.y, g, 11., dt);
        } else {
            self.pos.y = 0.;
        }
        let v = self.vel.x.hypot(self.vel.z);
        if let Some(f) = self.face {
            self.facing = f;
            if v > 0.3 && self.mode == Mode::Walk {
                self.face = None;
            }
        } else if v > 0.25 {
            let to = self.vel.x.atan2(self.vel.z);
            self.facing += turn(self.facing, to) * (1. - (-dt * 9.).exp());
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
        } else if self.mode == Mode::Machine && self.mix.0 > 0.8 {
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
        // (the mouse does the thing in front of you, but it never gets you up or takes your popcorn off you: with nothing else
        // to do, it's a mouthful)
        let tapped = h.tap && self.hint.as_ref().is_some_and(|h| !matches!(h.0, Do::Up | Do::PopcornBack));
        let act = h.act && !(h.press && self.mode == Mode::Machine && self.machine.panel != Panel::Take) || tapped;
        if act || h.click && self.mode == Mode::Machine && self.machine.panel == Panel::Take {
            if let Some((d, _)) = self.hint.clone() {
                self.act(d, i, p);
                self.hint = None;
            }
        }
        if h.back && self.mode == Mode::Machine && self.machine.panel != Panel::Printing && self.mix.0 > 0.6 {
            self.act(Do::Leave, i, p);
        }
        if (h.eat || h.tap && !tapped) && self.corn > 0 && self.munch <= 0. {
            self.munch = 0.0001;
            self.sound(Fx::Rustle, 0.55, 0.05);
        }
        if self.munch > 0. {
            let was = self.munch;
            self.munch += dt / 1.40;
            if was < 0.66 && self.munch >= 0.66 {
                self.corn = self.corn.saturating_sub(1);
                self.sound(Fx::Munch, 0.75, 0.05);
                if self.corn == 0 {
                    self.say("all gone", 1.8);
                }
            }
            if self.munch >= 1. {
                self.munch = 0.;
            }
        }

        // (the curtain and what's before the film wait for you. The film doesn't)
        if self.look.in_room || self.again || matches!(self.stage, Stage::Film | Stage::End) {
            self.show(dt, h, film, spill);
        }
        if !self.look.in_room {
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
        self.mix.0 = (self.mix.0 + dt / self.mix.1).min(1.);
        let want = self.aim(dt, i);
        let k = ease(self.mix.0);
        self.pose = if self.mix.0 >= 1. { want } else { self.from.mix(want, k) };
        let p = self.pose;
        self.look.eye = p.at + Vec3::Y * (t * 1.1).sin() * 0.0010;
        self.look.yaw = p.yaw;
        self.look.pitch = p.pitch;
        // (a little lean of the head, watching)
        self.look.roll = if self.shot == Shot::Seat { 0.010 * k * self.held } else { 0. };
        self.look.fov = p.fov;
        self.look.fade = self.fade.0;

        // and where his are
        let ahead = vec3(-p.yaw.sin(), 0., -p.yaw.cos());
        let head = self.pos + Vec3::Y * 1.05;
        let facing = vec3(self.facing.sin(), 0., self.facing.cos());
        let see = match self.mode {
            Mode::Machine => Some(vec3(-4.9, 1.2, -1.62)),
            Mode::Seat => Some(vec3(0., 2.8, -0.3)),
            _ if self.ready > 0. || self.leap.is_some() => Some(vec3(self.pos.x * 0.5, 2.4, 0.)),
            Mode::Walk if v < 0.3 && facing.dot(ahead) > 0.1 => Some(head + (ahead + Vec3::Y * clamp(p.pitch + 0.12, -0.4, 0.5)) * 4.),
            // you've come round the front: hello
            Mode::Walk if v < 0.3 && self.idle < 30. => Some(p.at),
            _ => None,
        };
        self.look.you = You {
            at: self.pos,
            vel: self.vel,
            face: self.face.or((v <= 0.25).then_some(self.facing)),
            look: see,
            sat: self.sat,
            hop: self.hop,
            cheer: self.cheer,
            corn: (self.corn > 0 || self.munch > 0.).then_some(self.corn as f32 / 12.),
            munch: self.munch,
            eyes: self.shot == Shot::Seat && k > 0.86,
            hold: None,
        };

        self.hands(dt, v);
        // a lamp at the end of your row
        self.look.lamp = match self.my_seat(i) {
            Some((_, s, _)) if self.look.in_room && self.mode == Mode::Walk && self.stage != Stage::Over => Some((vec3(s.x.signum() * (i.aisle - 0.13), s.y + 0.46, -(s.z - 0.02)), 0.50 + 0.35 * (t * 3.2).sin())),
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
                // (another film: whatever was on isn't any more)
                self.reset();
                // he comes round to the tray, ready to take it
                self.send([vec3(-4.47, 0., -2.10)], 1.1, Then::Stay);
                self.out.push(Say::Paper);
                self.out.push(Say::Ticket(self.machine.film));
                self.cut(Shot::Tray, 1.0);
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

    /// your ticket: out of the machine and into the tray, then he takes it, holds it up for you to see, and puts it in his pocket
    fn hands(&mut self, dt: f32, v: f32) {
        self.look.ticket = None;
        let Some(s) = &mut self.slip else { return };
        if s.t < WAIT && s.t + dt >= WAIT {
            self.out.push(Say::Sound(Fx::Print, 0.9, -0.05));
        }
        s.t += dt;
        let Some(h) = &mut s.hold else {
            self.look.ticket = Some(printed(s.t));
            if self.errand.is_none() && self.mode == Mode::Machine {
                self.face = Some((TRAY.x - self.pos.x).atan2(TRAY.z - self.pos.z));
            }
            if s.t > WAIT + FEED + CUT + FALL + 0.12 && self.machine.panel == Panel::Printing {
                self.machine.panel = Panel::Take;
                self.out.push(Say::Machine);
            }
            return;
        };
        if h.reach < 1. {
            h.reach = (h.reach + dt / 0.26).min(1.);
            if h.reach >= 1. {
                self.out.push(Say::Sound(Fx::Paper, 0.8, 0.));
                // round to you with it
                self.face = Some(self.yaw);
                self.look.you.cheer = true;
            }
        } else if h.up < 1. {
            h.up = (h.up + dt / 0.42).min(1.);
        } else {
            s.held += dt;
        }
        // (off somewhere already: straight into the pocket)
        if s.held > 2.6 || h.reach >= 1. && v > 0.5 && self.mode != Mode::Machine {
            h.up = 1.;
            h.away += dt / 0.42;
            if h.away >= 1. {
                self.slip = None;
                self.out.push(Say::Sound(Fx::Pat, 0.4, 0.));
                return;
            }
        }
        self.look.ticket = Some(h.from);
        self.look.you.hold = Some(*h);
    }
}

/// how far in front of a seat you walk along the row
const LANE: f32 = 0.42;
/// from his feet to what you look at
const NECK: f32 = 0.98;

/// the ticket machine's glass: middle, way it faces, across, up
pub static SCREEN: (Vec3, Vec3, Vec3, Vec3) = (vec3(-4.9025, 1.34, -1.62), vec3(1., 0., 0.), vec3(0., 0., -0.5), vec3(0., 0.75, 0.));
