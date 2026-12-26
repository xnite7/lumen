//! The visit itself: walking about, buying a ticket, finding your seat, and the show.
use crate::scene::{Info, Look, Reel, clamp};
use std::collections::VecDeque;
use crate::show::{ACROSS, DEEP, Machine, Panel, Programme, ROWS, Touch, When, seat_name};
use crate::sound::Fx;
use glam::{EulerRot, Mat4, Quat, Vec3, vec3};
use std::f32::consts::PI;

/// how tall he is
pub const TALL: f32 = 1.22;
/// how high you look from, standing and sat down
const EYES: f32 = 1.24;
const LOW: f32 = 1.13;

/// what they've got on the counter
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Snack {
    Corn,
    Nachos,
    HotDog,
    Slush,
    Soda,
    Sweets,
    Choc,
}
impl Snack {
    /// what it's called, where it is, how many mouthfuls
    pub const ALL: [(Snack, &'static str, Vec3, u32); 7] = [
        (Snack::Corn, "popcorn", vec3(-2.72, 1.08, -10.05), 12),
        (Snack::Nachos, "nachos", vec3(-1.42, 0.88, -9.95), 9),
        (Snack::HotDog, "hot dog", vec3(-0.52, 0.83, -9.85), 6),
        (Snack::Slush, "slush", vec3(1.40, 0.90, -9.95), 10),
        (Snack::Soda, "soda", vec3(2.55, 0.90, -9.95), 10),
        (Snack::Sweets, "moon gums", vec3(0.10, 0.50, -9.72), 9),
        (Snack::Choc, "choc ice", vec3(4.25, 0.70, -10.08), 6),
    ];
    pub fn all(self) -> (&'static str, Vec3, u32) {
        let a = Self::ALL.iter().find(|a| a.0 == self).unwrap();
        (a.1, a.2, a.3)
    }
    /// eaten with your fingers out of what it comes in, not bitten
    pub fn picked(self) -> bool {
        matches!(self, Snack::Corn | Snack::Nachos | Snack::Sweets)
    }
    pub fn drunk(self) -> bool {
        matches!(self, Snack::Soda | Snack::Slush)
    }
}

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
    /// he's got something from the counter: how much of it's left, and how far through a mouthful he is
    pub snack: Option<(Snack, f32)>,
    pub munch: f32,
    /// you're looking out of his eyes
    pub eyes: bool,
    /// his ticket, once he's got hold of it
    pub hold: Option<Hold>,
    /// both hands out to something (a tap, a dryer)
    pub reach: Option<[Vec3; 2]>,
    /// a hand on the cat: how far along its back
    pub stroke: Option<f32>,
    /// waving: how much longer for
    pub wave: f32,
    pub doing: Doing,
    /// a hand up to somebody else's: where they meet, and how far through it is
    pub five: Option<(Vec3, f32)>,
    /// helping himself to somebody's popcorn: where it is, and for how long he's been at it
    pub steal: Option<(Vec3, f32)>,
    /// throwing some of his popcorn: how far through that is, and (the moment it leaves his hand) which way it goes
    pub throw: f32,
    pub toss: Option<Vec3>,
}
/// what he's up to besides walking about
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Doing {
    #[default]
    Nothing,
    Dance,
    Clap,
    /// down by the cat
    Stroke,
    /// at the machine by the doors
    Play,
    /// a hand in somebody else's popcorn
    Steal,
}
/// how far a hand's got, helping itself to somebody's popcorn, `t` seconds in: into the tub, then to a mouth
pub fn helped(t: f32) -> (f32, f32) {
    let go = |a: f32, b: f32| { let k = clamp((t - a) / (b - a), 0., 1.); k * k * (3. - 2. * k) };
    if t < 1.40 { (go(0., 0.62), go(0.82, 1.36)) } else { (0., 1. - go(1.52, HELP)) }
}
const HELP: f32 = 2.0;
/// How somebody likes it (couch keeps these)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Likes {
    /// how fast the mouse turns your head, 1 to 9
    pub mouse: u8,
    /// up is down
    pub flip: bool,
    /// how much you see at once: 0 less, 1, 2 more
    pub wide: u8,
    /// your head goes up and down as you walk
    pub bob: bool,
    /// the building's own sounds, 0 to 10 (the film has its own)
    pub sounds: u8,
}
impl Default for Likes {
    fn default() -> Self {
        Self { mouse: 5, flip: false, wide: 1, bob: true, sounds: 10 }
    }
}
impl Likes {
    /// radians for each step the mouse takes
    pub fn speed(&self) -> f32 {
        0.0017 * 1.26f32.powi(self.mouse.clamp(1, 9) as i32 - 5)
    }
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
        Self { at: Vec3::ZERO, vel: Vec3::ZERO, face: None, look: None, sat: false, hop: 0., cheer: false, snack: None, munch: 0., eyes: true, hold: None, reach: None, stroke: None, wave: 0., doing: Doing::Nothing, five: None, steal: None, throw: 0., toss: None }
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
    pub wave: bool,
    pub dance: bool,
    pub clap: bool,
    pub toss: bool,
    /// take a picture of what you're looking at
    pub snap: bool,
    /// lean in for a better look
    pub close: bool,
    /// it's a controller turning your head (a mouse is followed exactly)
    pub stick_turns: bool,
}

/// What the film is up to (the app's own player)
#[derive(Clone, Copy, Default, Debug)]
pub struct Film {
    /// found, opened and able to play
    pub ready: bool,
    pub failed: bool,
    pub paused: bool,
    pub ended: bool,
    /// how wide the picture is for its height (0: not known yet)
    pub shape: f32,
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
    /// the lights are going down (or went down this many seconds ago)
    Lights(f32),
    /// ready for the film, when everyone else is
    Want,
    Sound(Fx, f32, f32),
    /// dressed: what in, to be kept
    Dressed(String),
    /// a picture of your own for the shirt, please
    Photo,
    /// a game on the machine by the doors is over: this many
    Score(u32),
}

/// The showing you've a ticket for, as everyone who's at it has it: friends' lights go down when yours do
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct House {
    /// is there a clock at all (you're on your own till there is)
    pub on: bool,
    pub st: Told,
    /// how long ago the lights began to go down
    pub since: f32,
    /// which of the pieces that take turns it is
    pub turn: usize,
    /// how many friends are at it
    pub with: usize,
}
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum Told {
    #[default]
    Idle,
    Show,
    Film,
}
/// how long the lights take, and then the curtain; and how far into the curtain the first of what's before the film comes on
const LIGHTS: f32 = 8.2;
const CURTAIN: f32 = 6.2;
const FIRST: f32 = 3.4;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Doorway,
    Walk,
    Machine,
    Moving,
    Seat,
    /// on a bench, for the sake of it
    Rest,
    /// playing on the machine by the doors, reading the board
    Arcade,
    Board,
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
    /// out of his own eyes
    Eyes,
    /// up at the ticket machine, and down at its tray
    Machine,
    Tray,
    /// in your seat, where the film has hold of you
    Seat,
    /// in front of a cutout with his face in it
    Photo,
    Arcade,
    Board,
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
    /// down on a bench
    Bench,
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
    /// behind a cutout, and back round to the front of it
    Behind(usize),
    Front(usize),
}

/// something you could do right now
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do {
    UseMachine,
    Leave,
    TakeTicket,
    Snack(Snack),
    SnackBack(Snack),
    Door(usize),
    Sit,
    Up,
    Lobby,
    Street,
    Bench(usize),
    Cutout(usize),
    Wash(usize),
    Dry(usize),
    Flush,
    /// that friend, by where they come in `around`
    Five(usize),
    Cat,
    /// the machine by the doors, and the board with the stubs on
    Play,
    Board,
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
    pub house: House,
    /// how far into what's before the film to start (come in late, it's already going)
    pub ads_from: f32,
    asked: bool,
    /// how many jumps and waves so far, and how much longer this wave goes on
    count: (u8, u8),
    waving: f32,
    pub likes: Likes,
    /// off the ground: how high, how fast; and the give in his knees when he lands
    lift: (f32, f32),
    sag: (f32, f32),
    /// leaning in for a look, and the bit wider it gets at a run (0 to 1)
    close: f32,
    rush: f32,
    doing: (Doing, f32),
    /// high fives and handfuls of popcorn so far, round and round
    also: (u8, u8),
    five: Option<(Vec3, f32)>,
    /// friends near enough to touch: who, where their eyes are (the hall keeps this up to date)
    pub around: Vec<(String, Vec3)>,
    /// somebody next to you has popcorn: whose, and where it is; the tub your hand's in; whether you've been told you can
    pub beside: Option<(String, Vec3)>,
    tub: (Vec3, bool),
    /// where the cat is, if it's lying about; and how far down by it you are
    pub cat: Option<Vec3>,
    /// there's a tree up
    pub tree: bool,
    /// what you're doing with the machine by the doors, if you're at it; and whether a game's on
    pub play: Option<crate::arcade::Play>,
    pub playing: bool,
    kneel: (Vec3, f32),
    lean: f32,
    throw: f32,
    handful: u8,
    tossed: Option<Vec3>,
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
    /// how high your eyes are off the floor just now, how far into a step you are, and how much of one
    tall: f32,
    stride: f32,
    bob: f32,
    /// which of the two machines you're at
    at: f32,
    /// what you've got from the counter, and how many mouthfuls are left of it
    pub snack: Option<(Snack, u32)>,
    /// on this bench
    bench: Option<usize>,
    /// which seats out here have somebody in them
    pub sat_in: Vec<usize>,
    /// having your picture taken: which one, and for how long
    photo: Option<(usize, f32)>,
    /// both hands busy: with what, for how much longer
    busy: Option<(Do, f32)>,
    /// the seat: how far you've looked away from the picture, and whether it's still got hold of you
    off: (f32, f32),
    held: f32,
    free: bool,
    quiet: f32,
    dip: Option<(f32, Dip)>,
    fade: (f32, f32),
    idle: f32,
    slip: Option<Slip>,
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
    crack: f32,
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
pub const WALLS: [[f32; 4]; 33] = [
    // the machine you can play on
    [3.00, 3.72, -0.74, 0.],
    // the fire, what's round it, the lamp by the sofa
    [-5.4, -4.90, -7.12, -4.88], [-3.92, -3.28, -5.20, -4.56], [-3.92, -3.28, -7.44, -6.80], [-4.72, -4.06, -8.20, -7.62], [4.86, 5.4, -3.94, -3.62],
    // the lobby: round the outside, the counter, the ice cream, the machines, the sofa, a plant
    [-5.7, -5.18, -12., 0.], [5.18, 5.7, -5.35, 0.], [5.18, 5.7, -12., -8.85], [-5.4, 5.4, -12.3, -11.2], [-3.55, 3.55, -12., -9.74], [3.80, 4.70, -10.45, -9.76], [-5.4, 5.4, -0.12, 0.4],
    [-5.4, -4.84, -2.0, -0.32], [4.56, 5.4, -3.62, -1.38], [4.70, 5.4, -1.0, -0.2],
    // the cutouts
    [-4.80, -3.90, -8.95, -8.30], [12.90, 13.80, -6.10, -5.35],
    // the hall: its sides, its end, two benches, two plants
    [5.4, 20.6, -5.40, -5.1], [5.4, 6.85, -9.02, -8.80], [8.05, 20.6, -9.02, -8.80], [20.30, 20.8, -9., -5.3], [6.40, 8.30, -5.82, -5.3], [14.40, 16.30, -8.9, -8.38], [19.7, 20.4, -6.05, -5.3], [19.7, 20.4, -8.9, -8.15],
    // the restrooms: round the outside, the basins, the stalls, the bin
    [5.5, 5.97, -13.2, -9.0], [9.02, 10.8, -13.2, -9.0], [5.5, 10.8, -13.5, -13.03], [6.10, 9.05, -13.1, -12.48], [5.9, 6.36, -9.72, -9.0], [8.05, 9.1, -9.06, -8.8], [5.5, 6.85, -9.06, -8.8],
];
/// the round seat in the middle
pub const ROUND: (f32, f32, f32) = (0., -4.9, 1.0);
/// the middle of its screen, and which way that faces; the middle of the board
const ARCADE: Vec3 = vec3(3.36, 1.215, -0.395);
const ARCADE_OUT: Vec3 = vec3(0., 0.231, -0.973);
const BOARD: Vec3 = vec3(-3.73, 1.73, -0.042);
/// a high five, start to finish
const FIVE: f32 = 0.95;
/// how far out the stage comes
const LIP: f32 = 1.86;

/// Places to sit that aren't for a film: where, which way you'd face (0 is towards the front doors), how high
pub const BENCHES: [(f32, f32, f32, f32); 17] = [
    // (the two by the fire come first)
    (-3.62, -4.92, -PI / 2. - 0.62, 0.42), (-3.62, -7.08, -PI / 2. + 0.62, 0.42),
    (6.80, -5.62, PI, 0.44), (7.35, -5.62, PI, 0.44), (7.90, -5.62, PI, 0.44), (14.80, -8.58, 0., 0.44), (15.35, -8.58, 0., 0.44), (15.90, -8.58, 0., 0.44),
    (4.86, -1.98, -PI / 2., 0.42), (4.86, -2.50, -PI / 2., 0.42), (4.86, -3.02, -PI / 2., 0.42),
    (0., -4.20, 0., 0.44), (0.61, -4.55, PI / 3., 0.44), (0.61, -5.25, PI * 2. / 3., 0.44), (0., -5.60, PI, 0.44), (-0.61, -5.25, -PI * 2. / 3., 0.44), (-0.61, -4.55, -PI / 3., 0.44),
];

/// how far in front of it you stand up (the armchairs are deep)
fn before(n: usize) -> f32 {
    if n < 2 { 0.78 } else { 0.52 }
}

/// The cutouts: where they stand, which way they face, and whose they are
const CUTOUTS: [(Vec3, f32); 2] = [(vec3(-4.35, 0., -8.55), 0.907), (vec3(13.35, 0., -5.97), PI)];
/// the hole for your face is this much further up than your face
const BOX: f32 = 0.27;

/// The floor in screen one: flat along the sides, up in steps by the walls of the seats, a step a row between them
pub fn floor(i: &Info, x: f32, z: f32) -> f32 {
    let (right, x, y) = (x > 0., x.abs(), -z);
    let full = i.rise * i.rows as f32;
    if right && x > i.bar + 0.07 && y < i.pend {
        return 0.;
    }
    if x > i.aisle {
        return clamp(((y - i.first + i.pitch / 2.) / (i.pitch / 2.)).floor() * i.rise / 2., 0., full);
    }
    if y < i.first { 0. } else { (i.rise * (((y - i.first) / i.pitch).floor() + 1.)).min(full) }
}
pub const DOORS: [(f32, f32); 4] = [(9.6, -5.35), (12.2, -8.85), (15.4, -5.35), (17.7, -8.85)];
/// where a ticket comes out of the machine, and the corner of the tray it lands in
const SLOT: Vec3 = vec3(-4.913, 0.765, 0.);
const TRAY: Vec3 = vec3(-4.856, 0.6135, 0.);
/// the two machines
const MACHINES: [f32; 2] = [-1.62, -0.70];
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
        let pose = Pose { at: vec3(0., EYES, -0.55), yaw: 0., pitch: 0., fov: 64. };
        Self {
            look: Look { fade: 0., ..Default::default() }, mode: Mode::Doorway, stage: Stage::Idle, machine: Machine::default(), ticket: None, hint: None, fast: false, house: House::default(), ads_from: 0., asked: false, count: (0, 0), waving: 0., likes: Likes::default(), lift: (0., 0.), sag: (0., 0.), close: 0., rush: 0., doing: (Doing::Nothing, 0.), also: (0, 0), five: None, around: vec![], beside: None, tub: (Vec3::ZERO, false), cat: None, tree: false, play: None, playing: false, kneel: (Vec3::ZERO, 0.), lean: 0., throw: 0., handful: 0, tossed: None, st: 0., pos: vec3(0., 0., -0.55), vel: Vec3::ZERO, face: None, facing: PI,
            errand: None, leap: None, ready: 0., hop: 0., aloft: 0., cheer: false, sat: false, yaw: 0., pitch: 0., to: (0., 0.), shot: Shot::Eyes, pose, from: pose, mix: (1., 1.), tall: EYES, stride: 0., bob: 0., at: MACHINES[0], snack: None, bench: None, sat_in: vec![], photo: None, busy: None,
            off: (0., 0.), held: 0., free: false, quiet: 0., dip: None, fade: (0., 1.), idle: 0., slip: None, munch: 0., seat: None, ads_done: false, ads_on: false, has_ads: true, press: 0., padded: None, pointed: None, rng: fastrand::Rng::new(), pop: 0., crack: 0., told: 0, seen_ads: false, again: false, out: vec![], aspect,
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
        matches!(self.mode, Mode::Walk | Mode::Seat | Mode::Moving | Mode::Rest | Mode::Arcade | Mode::Board) && self.photo.is_none()
    }
    /// you've settled in and nothing has moved for a while
    pub fn settled(&self) -> bool {
        self.mode == Mode::Seat && self.idle > 3.
    }
    /// straight to somewhere (tests, and a computer with no graphics card)
    pub fn place(&mut self, room: bool, at: Vec3, yaw: f32, pitch: f32) {
        self.look.in_room = room;
        self.pos = at;
        (self.yaw, self.pitch, self.to) = (yaw, pitch, (yaw, pitch));
        self.facing = yaw + PI;
        self.face = Some(self.facing);
        self.mode = Mode::Walk;
        (self.errand, self.leap, self.sat, self.dip) = (None, None, false, None);
        self.shot = Shot::Eyes;
        self.mix = (1., 1.);
        (self.tall, self.bench, self.photo, self.busy) = (EYES, None, None, None);
        self.fade = (1., 1.);
    }
    pub fn give(&mut self, film: usize, seat: (usize, usize)) {
        // (a ticket from when there were more seats: the nearest there is)
        let seat = (seat.0.min(DEEP - 1), seat.1.min(ACROSS - 1));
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
        const R: f32 = 0.20;
        if !self.look.in_room {
            return WALLS.iter().any(|w| x > w[0] - R && x < w[1] + R && z > w[2] - R && z < w[3] + R) || (x - ROUND.0).hypot(z - ROUND.1) < ROUND.2 + R * 0.8 || self.tree && (x - crate::xmas::AT.x).hypot(z - crate::xmas::AT.z) < crate::xmas::ROUND + R * 0.6;
        }
        let (a, y) = (x.abs(), -z);
        if x > i.wide - 0.24 || x < 0.24 - i.left || y < LIP + 0.24 {
            return true;
        }
        // the wall beside the stairs, as far as it goes
        if (i.bar - 0.17..i.bar + 0.31).contains(&x) && y > i.first - i.pitch / 2. - 0.26 {
            return true;
        }
        if x > i.bar + 0.1 {
            // (there's a plant in the corner)
            return y > i.pend - 0.30 || (x - 4.6).hypot(y - 1.95) < 0.40;
        }
        // the cupboard along the back
        if y > i.deep - if a < 1.95 { 0.66 } else { 0.30 } {
            return true;
        }
        // a row of armchairs: there's just room to go along in front of them
        let r = ((y - i.first) / i.pitch).floor();
        if r >= 0. && r < i.rows as f32 && a < i.aisle + 0.20 {
            let s = i.spots.get(r as usize * ACROSS).map_or(0., |s| s[1]);
            return y > s - 0.58 && y < s + 0.57;
        }
        // (the first row's from in front)
        a < i.aisle + 0.20 && y > i.first - 0.02 && y < i.first
    }

    pub fn my_seat(&self, i: &Info) -> Option<(usize, Vec3, (usize, usize))> {
        let (_, s) = self.ticket?;
        let n = s.0 * ACROSS + ACROSS - 1 - s.1.min(ACROSS - 1);
        let p = i.spots.get(n)?;
        Some((n, vec3(p[0], p[2], p[1]), s))
    }

    /// everything you could do from where you're standing, and where you'd be looking to do it
    fn things(&self, i: &Info, p: &Programme) -> Vec<(Do, Vec3, f32, String)> {
        let mut v: Vec<(Do, Vec3, f32, String)> = vec![];
        if self.look.in_room {
            v.push((Do::Lobby, vec3((i.bar + i.wide) / 2., 1.1, -i.pend), 1.7, "back to the hall".into()));
            v.extend(self.around.iter().enumerate().map(|(n, (name, at))| (Do::Five(n), *at, 1.35, format!("high five {name}"))));
            return v;
        }
        for z in MACHINES {
            v.push((Do::UseMachine, vec3(-4.9, 1.35, z), 2.0, if self.ticket.is_some() { "get another ticket" } else { "get a ticket" }.into()));
        }
        for (s, name, at, n) in Snack::ALL {
            let (d, t) = match self.snack {
                Some((h, k)) if h == s && k == n => (Do::SnackBack(s), format!("put the {name} back")),
                Some((h, _)) if h == s => (Do::Snack(s), if s.drunk() || s.picked() { "fill it up again".into() } else { "get a new one".into() }),
                Some(_) => (Do::Snack(s), format!("swap it for {}{name}", if matches!(s, Snack::HotDog | Snack::Slush | Snack::Soda | Snack::Choc) { "a " } else { "" })),
                None => (Do::Snack(s), format!("get {}{name}", if matches!(s, Snack::HotDog | Snack::Slush | Snack::Soda | Snack::Choc) { "a " } else { "" })),
            };
            v.push((d, at, 1.55, t));
        }
        for (n, (x, z)) in DOORS.iter().enumerate() {
            let on = self.ticket.filter(|t| t.0 / 3 == n).and_then(|t| p.film(t.0)).map(|f| f.0.title.clone());
            v.push((Do::Door(n), vec3(*x, 1.15, *z), 1.6, on.map_or(format!("screen {}", n + 1), |t| format!("{} to {t}", if self.on() { "back in" } else { "go in" }))));
        }
        for (n, b) in BENCHES.iter().enumerate().filter(|(n, _)| !self.sat_in.contains(n)) {
            v.push((Do::Bench(n), vec3(b.0, 0.46, b.1), 1.35, "sit down".into()));
        }
        for (n, c) in CUTOUTS.iter().enumerate() {
            v.push((Do::Cutout(n), c.0 + Vec3::Y * 1.05, 1.9, "put your face in it".into()));
        }
        for n in 0..3 {
            v.push((Do::Wash(n), vec3(6.60 + 0.95 * n as f32, 0.95, -12.72), 1.1, "wash your hands".into()));
        }
        for (n, z) in [-10.35, -11.25].iter().enumerate() {
            v.push((Do::Dry(n), vec3(6.02, 1.12, *z), 1.1, "dry your hands".into()));
        }
        v.push((Do::Play, vec3(ARCADE.x, 1.15, -0.45), 1.7, "play Kernel Panic".into()));
        v.push((Do::Board, vec3(BOARD.x, 1.55, -0.05), 1.9, "look at your stubs".into()));
        if let Some(at) = self.cat {
            v.push((Do::Cat, at, 1.45, "stroke the cat".into()));
        }
        for (n, (name, at)) in self.around.iter().enumerate() {
            v.push((Do::Five(n), *at, 1.35, format!("high five {name}")));
        }
        v.push((Do::Flush, vec3(9.95, 0.6, -10.97), 1.6, "flush it".into()));
        v.push((Do::Street, vec3(0., 1.25, 0.05), 1.6, "leave".into()));
        v
    }

    fn could(&self, i: &Info, p: &Programme) -> Option<(Do, String)> {
        if self.errand.is_some() || self.leap.is_some() || self.ready > 0. || self.dip.is_some() || self.mix.0 < 0.55 || self.photo.is_some() || self.busy.is_some() {
            return None;
        }
        match self.mode {
            Mode::Seat => (self.idle < 3.2 || self.stage == Stage::Over).then(|| (Do::Up, "get up".into())),
            Mode::Rest => (self.idle < 3.2).then(|| (Do::Up, "get up".into())),
            Mode::Arcade => (!self.playing).then(|| (Do::Leave, "step away".into())),
            Mode::Board => Some((Do::Leave, "step away".into())),
            Mode::Machine => match self.machine.panel {
                Panel::Take => Some((Do::TakeTicket, "take your ticket".into())),
                Panel::Printing => None,
                _ => Some((Do::Leave, "step away".into())),
            },
            Mode::Walk => {
                if let Some((_, s, n)) = self.my_seat(i).filter(|_| self.look.in_room) {
                    // at either end of your row, or anywhere along it
                    let (a, y) = (self.pos.x.abs(), -self.pos.z);
                    if (y - (s.z - LANE)).abs() < 0.70 && a < i.bar && self.pos.y > s.y - 0.30 {
                        return Some((Do::Sit, format!("sit in {}", seat_name(n))));
                    }
                }
                // whatever you're looking at
                let eye = self.pose.at;
                let q = Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.) * -Vec3::Z;
                let mut best: Option<(f32, Do, String)> = None;
                for (d, at, far, say) in self.things(i, p) {
                    let l = (at.x - self.pos.x).hypot(at.z - self.pos.z);
                    if l > far {
                        continue;
                    }
                    let to = (at - eye).normalize_or_zero();
                    // (up and down matters less than side to side)
                    let flat = vec3(to.x, 0., to.z).normalize_or_zero().dot(vec3(q.x, 0., q.z).normalize_or_zero());
                    let k = flat * 0.72 + to.dot(q) * 0.28 - l * 0.035;
                    if flat > 0.74 && k > best.as_ref().map_or(0.62, |b| b.0) {
                        best = Some((k, d, say));
                    }
                }
                best.map(|b| (b.1, b.2))
            }
            _ => None,
        }
    }

    /// somebody's hand is up, for you
    pub fn fived(&mut self, eyes: Vec3) {
        if self.five.is_none() && self.busy.is_none() && self.photo.is_none() {
            self.five = Some((self.between(eyes), 0.));
        }
    }
    /// somebody's had a hand in your popcorn
    pub fn robbed(&mut self, name: &str) {
        if let Some((Snack::Corn, n)) = &mut self.snack {
            *n = n.saturating_sub(1);
            self.say(&format!("{name} had some of yours"), 2.4);
        }
    }
    /// a picture's just been taken: the click, and the flash a moment after
    pub fn snapped(&mut self) {
        self.sound(Fx::Shutter, 0.8, 0.);
        self.look.flash = 0.30;
    }
    /// popcorn, in the face
    pub fn flinch(&mut self) {
        self.sag.1 -= 0.16;
        self.to.1 = clamp(self.to.1 + 0.03, -1.30, 1.10);
    }
    /// where two hands meet
    fn between(&self, eyes: Vec3) -> Vec3 {
        let me = self.pose.at;
        let to = vec3(eyes.x - me.x, 0., eyes.z - me.z).normalize_or(-Vec3::Z);
        // (nearer you than halfway: from in here an arm's only so long)
        let far = vec3(eyes.x - me.x, 0., eyes.z - me.z).length() * 0.5;
        vec3(me.x, (me.y + eyes.y) / 2. + 0.03, me.z) + to * far
    }

    /// knees: up, down, and a bit of give at the bottom
    fn springs(&mut self, dt: f32) {
        if self.lift.0 > 0. {
            self.lift.1 -= 9.8 * dt;
            self.lift.0 += self.lift.1 * dt;
            if self.lift.0 <= 0. {
                self.sag.1 += self.lift.1 * 0.34;
                self.lift = (0., 0.);
            }
        }
        let n = (dt * 240.).ceil().clamp(1., 24.);
        for _ in 0..n as i32 {
            self.sag.1 += (-self.sag.0 * 190. - self.sag.1 * 17.) * dt / n;
            self.sag.0 += self.sag.1 * dt / n;
        }
    }
    /// dancing, from in here: side to side, and down on every beat
    fn groove(&self) -> (f32, f32) {
        if self.doing.0 != Doing::Dance {
            return (0., 0.);
        }
        let k = ease(clamp(self.doing.1 / 0.4, 0., 1.));
        let b = (crate::sack::beat() * PI).sin();
        (b * 0.045 * k, -(1. - b.abs()) * 0.030 * k)
    }
    /// dancing, clapping, throwing popcorn at people
    fn antics(&mut self, dt: f32, h: &Hands) {
        self.doing.1 += dt;
        let up = matches!(self.mode, Mode::Walk | Mode::Seat | Mode::Rest) && self.busy.is_none() && self.photo.is_none() && self.dip.is_none();
        if h.dance && up && !self.sat {
            self.doing = (if self.doing.0 == Doing::Dance { Doing::Nothing } else { Doing::Dance }, 0.);
        }
        if h.clap && up {
            self.doing = (Doing::Clap, 0.);
        }
        if self.doing.0 == Doing::Stroke && self.busy.is_some() {
            return;
        }
        if self.doing.0 == Doing::Steal {
            let (t, was) = (self.doing.1, self.doing.1 - dt);
            if was < 0.62 && t >= 0.62 {
                self.sound(Fx::Rustle, 0.5, 0.);
            }
            if was < 1.42 && t >= 1.42 {
                self.sound(Fx::Munch, 0.7, 0.05);
            }
        }
        if !up || self.doing.0 == Doing::Steal && (self.doing.1 > HELP || !self.sat) || self.doing.0 == Doing::Stroke || self.doing.0 == Doing::Clap && self.doing.1 > 2.6 || self.doing.0 == Doing::Dance && self.sat {
            self.doing = (Doing::Nothing, 0.);
        }
        if let Some((_, t)) = &mut self.five {
            let was = *t;
            *t += dt;
            if was < FIVE * 0.36 && *t >= FIVE * 0.36 {
                self.sound(Fx::Slap, 0.85, 0.);
                self.sag.1 -= 0.10;
            }
            self.five.take_if(|f| f.1 > FIVE);
        }
        // a handful: back, and away
        if h.toss && up && self.throw <= 0. {
            match self.snack {
                Some((Snack::Corn, n)) if n > 0 => self.throw = 0.0001,
                Some((Snack::Corn, _)) => self.say("you've run out of popcorn", 2.2),
                _ => self.say("you'd need some popcorn for that", 2.2),
            }
        }
        if self.throw > 0. {
            let was = self.throw;
            self.throw += dt / 0.52;
            if was < 0.55 && self.throw >= 0.55 {
                self.tossed = Some(Quat::from_euler(EulerRot::YXZ, self.pose.yaw, self.pose.pitch, 0.) * -Vec3::Z);
                self.also.1 = (self.also.1 + 1) % 8;
                self.handful += 1;
                self.sound(Fx::Rustle, 0.5, 0.05);
                if let (3.., Some(s)) = (self.handful, &mut self.snack) {
                    (self.handful, s.1) = (0, s.1.saturating_sub(1));
                }
            }
            if self.throw >= 1. {
                self.throw = 0.;
            }
        }
    }

    fn act(&mut self, d: Do, i: &Info, p: &Programme) {
        match d {
            Do::Cat => {
                if let Some(c) = self.cat {
                    self.busy = Some((Do::Cat, 4.2));
                    self.vel = Vec3::ZERO;
                    self.doing = (Doing::Stroke, 0.);
                    // (down beside it, on the side you came from)
                    let from = vec3(self.pos.x - c.x, 0., self.pos.z - c.z).normalize_or(Vec3::Z);
                    self.kneel.0 = vec3(c.x, c.y - 0.16, c.z) + from * 0.50 + Vec3::Y * 0.64;
                    let (y, p) = towards(self.kneel.0, c);
                    self.to = (self.yaw + turn(self.yaw, y), p);
                }
            }
            Do::Play => {
                self.mode = Mode::Arcade;
                self.send([vec3(ARCADE.x, 0., -1.03)], 1.2, Then::Stay);
                self.face = Some(0.);
                self.cut(Shot::Arcade, 0.8);
            }
            Do::Board => {
                self.mode = Mode::Board;
                self.vel = Vec3::ZERO;
                self.cut(Shot::Board, 0.8);
            }
            Do::Five(n) => {
                if let Some((_, at)) = self.around.get(n).cloned() {
                    self.fived(at);
                    self.also.0 = (self.also.0 + 1) % 8;
                }
            }
            Do::UseMachine => {
                self.mode = Mode::Machine;
                if self.machine.panel == Panel::Take {
                    self.machine.panel = Panel::List;
                }
                self.machine.over = None;
                self.at = MACHINES.into_iter().min_by(|a, b| (a - self.pos.z).abs().total_cmp(&(b - self.pos.z).abs())).unwrap_or(MACHINES[0]);
                self.out.push(Say::Machine);
                self.send([vec3(-4.02, 0., self.at)], 1.2, Then::Stay);
                self.cut(Shot::Machine, 0.85);
            }
            Do::Leave if matches!(self.mode, Mode::Arcade | Mode::Board) => {
                // where you were, looking at it
                let at = if self.mode == Mode::Arcade { ARCADE } else { BOARD };
                self.mode = Mode::Walk;
                self.errand = None;
                self.face = None;
                let (y, p) = towards(self.pos + Vec3::Y * EYES, at);
                (self.yaw, self.pitch) = (y, p);
                self.to = (y, p);
                self.cut(Shot::Eyes, 0.6);
            }
            Do::Leave => {
                self.mode = Mode::Walk;
                self.errand = None;
                // round to the hall, where the doors are
                let (y, _) = towards(self.pos, vec3(4.6, 0., -6.9));
                (self.yaw, self.pitch) = (y, -0.03);
                self.to = (self.yaw, self.pitch);
                self.cut(Shot::Eyes, 0.95);
            }
            Do::TakeTicket => {
                self.ticket = Some((self.machine.film, self.machine.seat.unwrap_or((2, 2))));
                if let Some(s) = &mut self.slip {
                    s.hold = Some(Hold { from: self.look.ticket.unwrap_or_default(), reach: 0., up: 0., away: 0. });
                }
                self.act(Do::Leave, i, p);
                let (f, s) = self.ticket.unwrap();
                self.out.push(Say::Seat(s.0, s.1));
                self.say(format!("screen {}, row {}, seat {}", f / 3 + 1, &ROWS[s.0..s.0 + 1], s.1 + 1), 4.6);
            }
            Do::Snack(s) => {
                self.snack = Some((s, s.all().2));
                self.munch = 0.;
                self.sound(match s { Snack::Corn => Fx::Bucket, Snack::Slush => Fx::Slush, Snack::Soda => Fx::Pour, Snack::Choc => Fx::Lid, _ => Fx::Paper }, 0.8, 0.05);
            }
            Do::SnackBack(_) => {
                self.snack = None;
                self.sound(Fx::Bucket, 0.6, 0.05);
            }
            Do::Bench(n) => {
                let b = BENCHES[n];
                self.mode = Mode::Moving;
                self.bench = Some(n);
                let d = before(n);
                let front = vec3(b.0 + b.2.sin() * d, 0., b.1 + b.2.cos() * d);
                self.send([front], 1.2, Then::Bench);
            }
            Do::Cutout(n) => {
                self.mode = Mode::Moving;
                self.dip = Some((0.35, Dip::Behind(n)));
                self.fade.1 = 0.;
            }
            Do::Wash(n) => {
                self.busy = Some((d, 3.4));
                self.mode = Mode::Moving;
                self.to = (self.yaw + turn(self.yaw, 0.), -0.62);
                self.send([vec3(6.60 + 0.95 * n as f32, 0., -12.16)], 1.0, Then::Stay);
                self.sound(Fx::Water, 0.8, 0.);
            }
            Do::Dry(n) => {
                self.busy = Some((d, 3.6));
                self.mode = Mode::Moving;
                self.to = (self.yaw + turn(self.yaw, PI / 2.), -0.45);
                self.send([vec3(6.44, 0., [-10.35, -11.25][n])], 1.0, Then::Stay);
                self.sound(Fx::Dryer, 0.8, 0.);
            }
            Do::Flush => self.sound(Fx::Flush, 0.8, 0.),
            Do::Door(n) => {
                if self.ticket.is_some_and(|t| t.0 / 3 == n) {
                    self.mode = Mode::Moving;
                    self.sound(Fx::DoorOpen, 0.9, 0.);
                    let (x, z) = DOORS[n];
                    let past = if z < -7. { -0.5 } else { 0.5 };
                    self.to = (if past < 0. { 0. } else { PI }, 0.);
                    self.to.0 = self.yaw + turn(self.yaw, self.to.0);
                    self.send([vec3(x, 0., z - past * 0.6), vec3(x, 0., z + past)], 1.3, Then::Stay);
                    self.dip = Some((0., Dip::In));
                    self.fade.1 = 0.;
                } else {
                    self.sound(Fx::DoorStuck, 0.7, 0.);
                    let t = self.ticket.map(|t| t.0 / 3 + 1);
                    self.say(t.map_or("you need a ticket. the machines are by the front doors".into(), |t| format!("your ticket says screen {t}")), 4.2);
                }
            }
            Do::Lobby => {
                self.mode = Mode::Moving;
                self.sound(Fx::DoorOpen, 0.8, 0.);
                let x = (i.bar + i.wide) / 2.;
                self.send([vec3(x, 0., -(i.pend + 0.4))], 1.3, Then::Stay);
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
                // in from whichever side you're on (already in the row: straight along it)
                let near = self.pos.x.abs() < i.aisle;
                let mid = vec3(self.pos.x.signum() * (i.aisle + 0.40), 0., lane);
                let path: Vec<Vec3> = if near { vec![vec3(self.pos.x, 0., lane), spot] } else { vec![mid, spot] };
                self.send(path, 1.05, Then::Turn);
                // sideways, facing the screen
                self.to = (self.yaw + turn(self.yaw, PI), -0.05);
            }
            Do::Up if self.mode == Mode::Rest => {
                let Some((b, d)) = self.bench.map(|n| (BENCHES[n], before(n))) else { return };
                self.mode = Mode::Moving;
                self.sat = false;
                self.hop = 1.2;
                self.leap = Some((self.pos, vec3(b.0 + b.2.sin() * d, self.pos.y, b.1 + b.2.cos() * d), 0., Then::Stood));
                self.sound(Fx::Rub, 0.6, 0.);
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
                (self.yaw, self.pitch) = (self.pose.yaw, self.pose.pitch);
                self.to = (self.yaw, self.pitch);
                self.cut(Shot::Eyes, 0.8);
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
                    self.out.push(Say::Lights(0.));
                }
            }
            Then::Stood => {
                self.mode = Mode::Walk;
                self.bench = None;
            }
            Then::Bench => {
                let Some(b) = self.bench.map(|n| BENCHES[n]) else { return };
                if !self.sat {
                    // round, and down on to it
                    self.face = Some(b.2);
                    self.to = (self.yaw + turn(self.yaw, b.2 + PI), -0.02);
                    self.sat = true;
                    self.hop = 1.2;
                    self.leap = Some((self.pos, vec3(b.0, self.pos.y, b.1), 0., Then::Bench));
                    self.sound(Fx::Rub, 0.7, 0.);
                } else {
                    self.mode = Mode::Rest;
                    self.idle = 0.;
                }
            }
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
        self.asked = false;
        self.ads_from = 0.;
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

    /// into a showing that's already going: the lights, the curtain and the screen as they are for everyone in there
    fn join(&mut self) {
        let e = self.house.since;
        let l = &mut self.look;
        if self.house.st == Told::Show && e < LIGHTS {
            self.stage(Stage::House);
            self.st = e;
            return;
        }
        (l.house, l.foot) = (0.05, 0.);
        if self.house.st == Told::Show && self.has_ads {
            l.curtain = clamp((e - LIGHTS) / CURTAIN, 0., 1.);
            let into = (e - LIGHTS - FIRST).max(0.);
            self.ads_from = into;
            if e < LIGHTS + CURTAIN {
                self.stage(Stage::Curtain);
                self.st = e - LIGHTS;
                return;
            }
            l.reel = Reel::Ads;
            (self.ads_on, self.ads_done) = (true, false);
            self.out.push(Say::Ads(true));
            self.stage(Stage::Ads);
        } else {
            l.curtain = 1.;
            l.reel = Reel::None;
            if std::mem::take(&mut self.ads_on) {
                self.out.push(Say::Ads(false));
            }
            self.stage(Stage::Dark);
        }
    }

    /// where you are and what you're up to, for friends to see
    pub fn now(&self, i: &Info) -> crate::pals::Now {
        let y = &self.look.you;
        crate::pals::Now {
            room: self.look.in_room, at: self.pos, yaw: if self.shot == Shot::Eyes { self.look.yaw } else { self.facing + PI }, pitch: self.look.pitch, sat: self.sat,
            hops: self.count.0, waves: self.count.1, doing: self.doing.0, fives: self.also.0, tosses: self.also.1, snack: y.snack, munch: self.munch,
            spot: if self.look.in_room { self.my_seat(i).filter(|_| self.sat).map(|s| s.0) } else { self.bench.filter(|_| self.sat) },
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

    fn dipped(&mut self, d: Dip, i: &Info, p: &Programme) {
        self.fade.1 = 1.;
        (self.errand, self.leap, self.ready, self.sat, self.bench) = (None, None, 0., false, None);
        self.vel = Vec3::ZERO;
        self.face = None;
        self.shot = Shot::Eyes;
        self.mix = (1., 1.);
        self.tall = EYES;
        match d {
            Dip::In => {
                // (it doesn't wait for you, and it doesn't start again for you either)
                let on = self.on();
                if !on {
                    self.reset();
                }
                self.seat = None;
                self.look.in_room = true;
                let x = (i.bar + i.wide) / 2.;
                self.pos = vec3(x, 0., -(i.pend - 0.30));
                self.yaw = PI;
                self.pitch = -0.02;
                self.send([vec3(x, 0., -(i.pend - 1.15))], 1.2, Then::Walk);
                self.mode = Mode::Moving;
                self.sound(Fx::DoorShut, 0.7, 0.3);
                let late = self.ticket.and_then(|t| p.film(t.0)).is_some_and(|f| p.status(f.0).1 == When::Started);
                if !on && self.house.on && self.house.st != Told::Idle {
                    self.join();
                } else if !on && late {
                    self.out.push(Say::Lights(LIGHTS + FIRST));
                    // it's started: the lights are down and what comes before the film is on
                    (self.look.house, self.look.foot, self.look.curtain) = (0.24, 0., 1.);
                    if self.has_ads {
                        self.look.reel = Reel::Ads;
                        (self.ads_on, self.ads_done) = (true, false);
                        self.out.push(Say::Ads(true));
                        self.stage(Stage::Ads);
                    } else {
                        self.stage(Stage::Dark);
                    }
                }
                if let Some((_, s)) = self.ticket {
                    self.say(format!("{}row {}, seat {}. along here, then up the stairs", if on && self.stage == Stage::Film { "it's on. " } else { "" }, &ROWS[s.0..s.0 + 1], s.1 + 1), 5.6);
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
                self.yaw = if f > 0. { PI } else { 0. };
                self.pitch = -0.02;
                self.send([vec3(x, 0., z + f * 1.05)], 1.1, Then::Walk);
                self.mode = Mode::Moving;
                self.sound(Fx::DoorShut, 0.6, 0.);
            }
            Dip::Street => {
                self.fade.1 = 0.;
                self.out.push(Say::Stop);
                self.out.push(Say::Street);
            }
            Dip::Behind(n) => {
                let (at, way) = CUTOUTS[n];
                let f = vec3(way.sin(), 0., way.cos());
                self.pos = at - f * 0.24 + Vec3::Y * BOX;
                self.face = Some(way);
                self.shot = Shot::Photo;
                self.photo = Some((n, 0.));
                self.mode = Mode::Moving;
                self.facing = way;
                return;
            }
            Dip::Front(n) => {
                let (at, way) = CUTOUTS[n];
                let f = vec3(way.sin(), 0., way.cos());
                self.photo = None;
                self.pos = at + f * 1.25;
                self.yaw = way;
                self.pitch = -0.04;
                self.mode = Mode::Walk;
            }
        }
        self.to = (self.yaw, self.pitch);
        self.facing = self.yaw + PI;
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
        if l > 0.3 {
            self.doing.0 = Doing::Nothing;
        }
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
            self.lift = (0.0001, 2.35);
            self.count.0 = (self.count.0 + 1) % 8;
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
            Shot::Eyes => {
                let v = self.vel.x.hypot(self.vel.z);
                let going = if self.sat || self.leap.is_some() || self.lift.0 > 0. { 0. } else { clamp(v / 1.5, 0., 1.35) };
                near(&mut self.bob, going * if self.likes.bob { 1. } else { 0.12 }, 7., dt);
                near(&mut self.rush, (v > 2.) as u8 as f32, 5., dt);
                self.stride += v * dt / 0.78;
                near(&mut self.tall, if self.sat { LOW } else { EYES }, 6., dt);
                // a small dip on every foot, and the weight going from one to the other
                let w = self.stride * PI;
                let (dip, sway) = ((w * 2.).cos() * 0.0095 * self.bob, w.sin() * 0.0070 * self.bob);
                let (s, c) = self.yaw.sin_cos();
                let (ahead, side) = (vec3(-s, 0., -c), vec3(c, 0., -s));
                // (a head tips from the neck: look down and your eyes come out over your chest)
                let tip = ease(clamp(-self.pitch / 1.1, 0., 1.));
                let at = self.pos + Vec3::Y * (self.tall + dip - 0.07 * tip + self.lift.0 + self.sag.0 + self.groove().1) + side * sway + ahead * (0.05 + 0.17 * tip);
                let deg = (64. + self.likes.wide.min(2) as f32 * 8. - 8. + 3.5 * self.rush) * (1. - 0.48 * ease(self.close));
                let at = (at + side * self.groove().0).lerp(self.kneel.0, ease(clamp(self.kneel.1, 0., 1.)));
                Pose { at, yaw: self.yaw, pitch: self.pitch, fov: wide(deg, self.aspect) }
            }
            Shot::Photo => {
                let (at, way) = CUTOUTS[self.photo.map_or(0, |p| p.0)];
                let t = self.photo.map_or(0., |p| p.1);
                let f = vec3((way + 0.10 - t * 0.012).sin(), 0., (way + 0.10 - t * 0.012).cos());
                Pose::to(at + f * (2.25 - t * 0.05) + Vec3::Y * 1.28, at + Vec3::Y * 0.96, 52.)
            }
            Shot::Machine => {
                let h = (30f32).to_radians().tan();
                Pose::to(vec3(-4.9 + (0.505 / h).max(0.34 / (h * self.aspect)), 1.42, self.at), vec3(-4.9, 1.405, self.at), 60.)
            }
            Shot::Arcade => Pose::to(ARCADE + ARCADE_OUT * (0.70 / (self.aspect / 1.5).clamp(0.6, 1.)) - Vec3::Y * 0.012, ARCADE - Vec3::Y * 0.022, 50.),
            Shot::Board => Pose::to(BOARD - Vec3::Z * (1.28 / (self.aspect / 1.7).clamp(0.5, 1.)), BOARD, 50.),
            Shot::Tray => Pose::to(vec3(-4.9 + 0.58, 1.17, self.at), vec3(-4.9, 0.74, self.at), 52.),
            Shot::Seat => {
                let Some((_, s, _)) = self.my_seat(i) else { return self.pose };
                let at = vec3(s.x, s.y + 1.17, -(s.z - 0.05));
                let on = self.held * (self.look.screen_on.max((self.stage == Stage::Curtain) as u8 as f32 * 0.6)).min(1.);
                // the picture, framed: as wide as it'll go with a bit of the room round it
                let (w, h) = (i.screen[0], i.screen[1]);
                let d = s.z - i.screen[3];
                let a = self.aspect;
                let by_w = (w / 2. / 0.90 / d) / a;
                let by_h = h / 2. / 0.84 / d;
                let close = clamp(2. * by_w.max(by_h).atan().to_degrees(), 20., 76.);
                let (y, p) = towards(at, vec3(0., i.screen[2] + h / 2., -i.screen[3]));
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
        // the others are further on than you are: catch up
        let rolling = self.house.on && self.house.st == Told::Film;
        if self.look.in_room && self.house.on && (self.stage == Stage::Idle && self.house.st != Told::Idle || rolling && matches!(self.stage, Stage::House | Stage::Curtain)) {
            self.join();
        }
        self.st += dt;
        let st = self.st;
        let l = &mut self.look;
        match self.stage {
            Stage::House => {
                near(&mut l.house, if st > 1.4 { if st > 4.6 { 0. } else { 0.38 } } else { 1. }, if st > 4.6 { 0.62 } else { 0.9 }, dt);
                if st > LIGHTS {
                    self.stage(Stage::Curtain);
                    self.sound(Fx::Curtain, 0.8, 0.);
                }
            }
            Stage::Curtain => {
                near(&mut l.house, 0.05, 0.9, dt);
                near(&mut l.foot, 0., if st > 1.2 { 0.55 } else { 0. }, dt);
                l.curtain = clamp(st / CURTAIN, 0., 1.);
                if st > FIRST && l.reel == Reel::None && self.has_ads {
                    l.reel = Reel::Ads;
                    self.ads_on = true;
                    self.ads_done = false;
                    self.out.push(Say::Ads(true));
                    self.sound(Fx::Projector, 0.5, 0.);
                }
                if st > CURTAIN {
                    let ads = self.has_ads;
                    self.stage(if ads { Stage::Ads } else { Stage::Dark });
                }
            }
            Stage::Ads => {
                // (enough to find your seat by, if you've come in late)
                near(&mut l.house, if self.mode == Mode::Seat { 0.05 } else { 0.24 }, 0.8, dt);
                near(&mut l.foot, 0., 0.8, dt);
                if self.ads_done || h.skip || rolling {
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
                    if film.ready && self.house.on && !rolling && st < 16. {
                        // (it starts for everybody at once: when the others have theirs)
                        if !std::mem::replace(&mut self.asked, true) {
                            self.out.push(Say::Want);
                        }
                    } else if film.ready {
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
        self.house.since += dt;
        self.waving = (self.waving - dt).max(0.);
        self.look.applause = (self.stage == Stage::End && self.st > 0.8 && self.st < 9.) as u8 as f32;
        if h.wave && self.waving <= 0. && self.busy.is_none() && self.photo.is_none() {
            self.waving = 1.7;
            self.count.1 = (self.count.1 + 1) % 8;
        }
        self.aloft = (self.aloft - dt).max(0.);
        self.springs(dt);
        near(&mut self.kneel.1, matches!(self.busy, Some((Do::Cat, t)) if t > 0.5) as u8 as f32, 4.5, dt);
        near(&mut self.close, (h.close && self.shot == Shot::Eyes) as u8 as f32, 9., dt);
        self.antics(dt, h);
        if self.mode == Mode::Seat {
            self.magnet(dt, h);
        } else if self.looking() && self.shot == Shot::Eyes {
            self.to.0 -= h.turn.0;
            self.to.1 = clamp(self.to.1 - h.turn.1, -1.30, 1.10);
            // (a mouse is followed to the letter; a stick gets a little smoothing)
            let k = if self.kneel.1 > 0.01 { 7. } else if h.stick_turns { 26. } else { 400. };
            near(&mut self.yaw, self.to.0, k, dt);
            near(&mut self.pitch, self.to.1, k, dt);
        }
        match self.mode {
            Mode::Walk => self.steps(dt, h, i),
            Mode::Doorway => {
                // in from the street
                if self.look.fade > 0.25 {
                    self.mode = Mode::Moving;
                    self.send([vec3(0., 0., -2.3)], 1.25, Then::Walk);
                    self.sound(Fx::DoorShut, 0.5, 0.);
                    if let Some((f, s)) = self.ticket {
                        self.say(format!("your ticket's still good. screen {}, row {}, seat {}", f / 3 + 1, &ROWS[s.0..s.0 + 1], s.1 + 1), 5.6);
                    }
                }
            }
            Mode::Seat => self.vel = Vec3::ZERO,
            Mode::Rest => {
                self.vel = Vec3::ZERO;
                // (any way you push, up you get)
                if h.fwd.hypot(h.side) > 0.4 && self.idle < 1. && self.st > -1. {
                    self.act(Do::Up, i, p);
                }
            }
            _ if self.photo.is_some() => self.vel = Vec3::ZERO,
            _ => self.errands(dt, i),
        }
        if self.look.in_room {
            let g = floor(i, self.pos.x, self.pos.z);
            near(&mut self.pos.y, g, 11., dt);
        } else {
            self.pos.y = if self.photo.is_some() { BOX } else { 0. };
        }
        let v = self.vel.x.hypot(self.vel.z);
        if self.shot == Shot::Eyes && self.face.is_none() {
            // he faces the way you're looking
            self.facing = self.yaw + PI;
        } else if let Some(f) = self.face {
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
                self.dipped(d, i, p);
            }
        }
        // say cheese
        if let Some((n, t)) = &mut self.photo {
            let (n, was) = (*n, *t);
            *t += dt;
            let now = *t;
            for (k, s) in [(0.9, "3"), (1.7, "2"), (2.5, "1")] {
                if was < k && now >= k {
                    self.sound(Fx::Beep, 0.5, 0.);
                    self.say(s, 0.7);
                }
            }
            if was < 3.3 && now >= 3.3 {
                self.sound(Fx::Shutter, 0.9, 0.);
                self.look.flash = 1.;
            }
            if was < 5.4 && now >= 5.4 {
                self.dip = Some((0.35, Dip::Front(n)));
                self.fade.1 = 0.;
            }
        }
        self.look.flash *= (-dt * 5.5).exp();
        if let Some((d, t)) = &mut self.busy {
            *t -= dt;
            // (walk off and you've finished)
            if *t <= 0. || self.errand.is_none() && h.fwd.hypot(h.side) > 0.4 {
                let wash = matches!(d, Do::Wash(_));
                self.busy = None;
                self.mode = Mode::Walk;
                self.errand = None;
                if wash {
                    self.say("the dryers are behind you", 2.6);
                }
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

        // the machine by the doors
        self.play = (self.mode == Mode::Arcade && self.mix.0 > 0.8).then(|| crate::arcade::Play { slide: h.turn.0 * 520., push: clamp(h.side + h.stick.0 + h.dpad.0 as f32, -1., 1.), go: h.tap || h.click || h.jump || h.press });
        if self.play.is_some() && (h.back || h.act && !h.press || h.fwd < -0.6) || self.mode == Mode::Board && self.mix.0 > 0.6 && (h.back || h.tap || h.fwd.hypot(h.side) > 0.5) {
            self.act(Do::Leave, i, p);
        }
        self.doing.0 = if self.mode == Mode::Arcade { Doing::Play } else if self.doing.0 == Doing::Play { Doing::Nothing } else { self.doing.0 };
        self.hint = self.could(i, p);
        // (A on a controller presses what's picked on the machine, it doesn't walk you away from it)
        // (the mouse does the thing in front of you, but it never gets you up or takes your popcorn off you: with nothing else
        // to do, it's a mouthful)
        let tapped = h.tap && self.mode != Mode::Arcade && self.hint.as_ref().is_some_and(|h| !matches!(h.0, Do::Up | Do::SnackBack(_)));
        let act = h.act && self.mode != Mode::Arcade && !(h.press && self.mode == Mode::Machine && self.machine.panel != Panel::Take) || tapped;
        if act || h.click && self.mode == Mode::Machine && self.machine.panel == Panel::Take {
            if let Some((d, _)) = self.hint.clone() {
                self.act(d, i, p);
                self.hint = None;
            }
        }
        if h.back && self.mode == Mode::Machine && self.machine.panel != Panel::Printing && self.mix.0 > 0.6 {
            self.act(Do::Leave, i, p);
        }
        if (h.eat || h.tap && !tapped) && self.mode != Mode::Arcade && self.snack.is_some_and(|s| s.1 > 0) && self.munch <= 0. && self.busy.is_none() {
            self.munch = 0.0001;
            if self.snack.is_some_and(|s| s.0.picked()) {
                self.sound(Fx::Rustle, 0.55, 0.05);
            }
        }
        // (nothing of your own: whoever's next to you has some)
        let none = matches!(self.mode, Mode::Seat | Mode::Rest) && self.sat && self.snack.is_none_or(|s| s.1 == 0) && self.busy.is_none();
        if let Some((name, at)) = self.beside.clone().filter(|_| none) {
            if (h.eat || h.tap && !tapped) && self.doing.0 != Doing::Steal {
                self.doing = (Doing::Steal, 0.);
                self.tub.0 = at;
            } else if !self.tub.1 && self.stage != Stage::Film {
                self.tub.1 = true;
                self.say(&format!("F, and you're into {name}'s popcorn"), 3.2);
            }
        }
        if let (true, Some((s, _))) = (self.munch > 0., self.snack) {
            let was = self.munch;
            self.munch += dt / if s.picked() { 1.40 } else { 1.75 };
            // (it's gone from what's in your hand the moment it's in your mouth)
            let bite = if s.picked() { 0.66 } else { 0.42 };
            if was < bite && self.munch >= bite {
                if let Some(s) = &mut self.snack {
                    s.1 -= 1;
                }
                self.sound(match s { Snack::Soda | Snack::Slush => Fx::Sip, Snack::Nachos => Fx::Crunch, _ => Fx::Munch }, 0.75, 0.05);
            }
            if self.munch >= 1. {
                self.munch = 0.;
                if self.snack.is_some_and(|s| s.1 == 0) {
                    self.say("all gone", 1.8);
                    // (nothing left of it to hold on to)
                    if matches!(s, Snack::HotDog | Snack::Choc) {
                        self.snack = None;
                    }
                }
            }
        } else {
            self.munch = 0.;
        }

        // (the curtain and what's before the film wait for you. The film doesn't)
        if self.look.in_room || self.again || matches!(self.stage, Stage::Film | Stage::End) {
            self.show(dt, h, film, spill);
        }
        if !self.look.in_room {
            self.look.amb = Vec3::ONE;
            self.look.exposure = 1.;
            // the fire: it never sits still, and it cracks now and then
            let f = self.look.t;
            self.look.fire = 0.80 + 0.09 * (f * 7.3).sin() + 0.07 * (f * 11.9 + 1.).sin() + 0.06 * (f * 23.1 + 2.).sin();
            self.crack -= dt;
            if self.crack < 0. {
                self.crack = 0.10 + self.rng.f32().powi(2) * 1.3;
                let (dx, dz) = (-5.2 - self.pos.x, -6.0 - self.pos.z);
                let d = dx.hypot(dz);
                let loud = 0.35 + 0.5 * self.rng.f32();
                self.sound(Fx::Crackle, loud / (1. + d * d * 0.16), (self.yaw.cos() * dx - self.yaw.sin() * dz) / (d + 0.6) * 0.8);
            }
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
        self.look.roll = if self.shot == Shot::Seat { 0.010 * k * self.held } else if self.shot == Shot::Eyes { self.groove().0 * -0.55 } else { 0. };
        self.look.fov = p.fov;
        self.look.fade = self.fade.0;

        // and where his are
        let ahead = vec3(-p.yaw.sin(), 0., -p.yaw.cos());
        let head = self.pos + Vec3::Y * 1.05;
        let see = match self.mode {
            Mode::Seat => Some(vec3(0., i.screen[2] + i.screen[1] / 2., -i.screen[3])),
            _ if self.photo.is_some() => Some(p.at),
            _ => Some(head + (ahead + Vec3::Y * clamp(p.pitch + 0.05, -0.6, 0.6)) * 4.),
        };
        let stroke = matches!(self.busy, Some((Do::Cat, t)) if t < 3.9 && t > 0.4).then(|| (self.doing.1 / 1.25).fract());
        let reach = self.busy.filter(|b| self.errand.is_none() && b.0 != Do::Cat).map(|(d, _)| {
            let j = |a: f32| (t * 7. + a).sin() * 0.018;
            match d {
                Do::Wash(n) => { let x = 6.60 + 0.95 * n as f32; [vec3(x + 0.055, 0.955 + j(0.), -12.80 + j(2.)), vec3(x - 0.055, 0.955 + j(1.6), -12.80 + j(3.4))] }
                Do::Dry(n) => { let z = [-10.35, -11.25][n]; [vec3(6.13 + j(0.), 0.90, z - 0.06 + j(1.)), vec3(6.13 + j(2.), 0.90, z + 0.06 + j(3.))] }
                _ => [p.at; 2],
            }
        });
        // (hands on the stick and the button)
        let reach = if self.mode == Mode::Arcade && self.mix.0 > 0.5 {
            let p = self.play.map_or(0., |p| clamp(p.push + p.slide * 0.05, -1., 1.));
            near(&mut self.lean, p, 14., dt);
            let press = if self.play.is_some_and(|p| p.go) { 0.012 } else { 0. };
            Some([vec3(3.232, 0.925 - press, -0.60), vec3(3.515 - 0.020 * self.lean, 0.975, -0.625)])
        } else {
            reach
        };
        self.look.tap = self.busy.and_then(|(d, t)| if let (Do::Wash(n), true) = (d, t > 0.5) { Some(6.60 + 0.95 * n as f32) } else { None });
        // (down by the cat, the rest of him's down there too: his shoulders have to be behind your eyes)
        let down = ease(clamp(self.kneel.1, 0., 1.));
        let body = if down > 0.001 {
            let back = vec3(p.yaw.sin(), 0., p.yaw.cos()) * 0.10;
            self.pos.lerp(vec3(self.kneel.0.x, self.kneel.0.y - EYES + 0.02, self.kneel.0.z) + back, down)
        } else {
            self.pos
        };
        self.look.you = You {
            at: body,
            vel: self.vel,
            face: Some(self.facing),
            look: see,
            sat: self.sat,
            hop: self.hop,
            cheer: self.cheer,
            snack: self.snack.map(|(s, n)| (s, n as f32 / s.all().2 as f32)),
            munch: self.munch,
            eyes: self.shot != Shot::Photo,
            hold: None,
            reach,
            stroke,
            wave: self.waving,
            doing: self.doing.0,
            five: self.five.map(|(p, t)| (p, t / FIVE)),
            steal: (self.doing.0 == Doing::Steal).then_some((self.tub.0, self.doing.1)),
            throw: self.throw,
            toss: self.tossed.take(),
        };

        self.hands(dt, v);
        // a lamp at the end of your row
        self.look.lamp = match self.my_seat(i) {
            Some((_, s, _)) if self.look.in_room && self.mode == Mode::Walk && self.stage != Stage::Over => Some((vec3((if self.pos.x < 0. { -1. } else { 1. }) * (i.aisle + 0.10), s.y + 0.44, -(s.z - 0.10)), 0.50 + 0.35 * (t * 3.2).sin())),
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
        let c = c + Vec3::Z * self.at;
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
            self.look.ticket = Some(Mat4::from_translation(vec3(0., 0., self.at)) * printed(s.t));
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
pub const LANE: f32 = 0.75;

/// the ticket machine's glass: middle, way it faces, across, up
pub static SCREEN: (Vec3, Vec3, Vec3, Vec3) = (vec3(-4.9025, 1.40715, 0.), vec3(1., 0., 0.), vec3(0., 0., -0.62), vec3(0., 0.9643, 0.));

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn screen_one() -> Info {
        let (first, pitch, rise, rows, aisle) = (3.5f32, 1.46f32, 0.36f32, DEEP as i32, 2.72f32);
        let spots = (0..DEEP * ACROSS).map(|n| { let (r, c) = ((n / ACROSS) as f32, (n % ACROSS) as f32); [(c - 2.) * 1.04, first + r * pitch + 0.86, rise * (r + 1.), r, c] }).collect();
        Info { spots, sides: vec![], piv: Vec3::ZERO, up: 0., screen: [6.3, 2.68, 0.68, 0.50], booth: Vec3::ZERO, row0: first + 0.35, pitch, rise, rows, aisle, bar: 3.62, pend: 9.55, first, wide: 5.02, deep: 10.9, left: 3.62 }
    }
    /// can you get along here without walking into anything?
    fn walk(v: &Visit, i: &Info, p: &[(f32, f32)]) {
        for w in p.windows(2) {
            let ((x0, z0), (x1, z1)) = (w[0], w[1]);
            let n = ((x1 - x0).hypot(z1 - z0) / 0.03).ceil() as i32;
            for k in 0..=n {
                let t = k as f32 / n.max(1) as f32;
                let (x, z) = (lerp(x0, x1, t), lerp(z0, z1, t));
                assert!(!v.blocked(i, x, z), "something's in the way at {x:.2} {z:.2}, going from {:?} to {:?}", w[0], w[1]);
            }
        }
    }

    #[test]
    fn every_seat_can_be_walked_to() {
        let i = screen_one();
        let mut v = Visit::new(1.6);
        v.look.in_room = true;
        for (n, s) in i.spots.iter().enumerate() {
            for side in [-1f32, 1.] {
                let lane = -(s[1] - LANE);
                walk(&v, &i, &[(4.32, -8.4), (4.32, -2.7), (4.1, -2.32), (side * 3.12, -2.32), (side * 3.12, lane), (s[0], lane)]);
            }
            assert!((floor(&i, s[0], -(s[1] - LANE)) - s[2]).abs() < 0.01, "seat {n}: the floor in front of it isn't the floor it's on");
            assert!((floor(&i, 3.1, -(s[1] - LANE)) - s[2]).abs() < 0.19, "seat {n}: a big step in from the stairs");
        }
        // the wall beside the stairs is a wall, the seats are seats, and the screen's not to be walked into
        for (x, z) in [(3.7, -6.), (0., -4.4), (0., -1.2), (4.95, -6.), (0., -10.6), (-3.55, -6.)] {
            assert!(v.blocked(&i, x, z), "you can walk through {x} {z}");
        }
        assert_eq!(floor(&i, 4.3, -9.), 0.);
        assert!((floor(&i, 3.1, -9.9) - 1.44).abs() < 0.01);
    }

    #[test]
    fn everything_outside_can_be_got_to() {
        let i = screen_one();
        let v = Visit::new(1.6);
        let hall = (6.0, -7.1);
        walk(&v, &i, &[(0., -0.5), (0., -2.3), (-3.2, -2.3), (-4.02, -1.62), (-4.02, -0.70)]);
        walk(&v, &i, &[(0., -2.3), (2.2, -4.9), (2.2, -7.1), hall]);
        for (_, _, at, _) in Snack::ALL {
            walk(&v, &i, &[(2.2, -7.1), (2.2, -9.0), (at.x.min(4.25), -9.35)]);
        }
        for (x, z) in DOORS {
            walk(&v, &i, &[hall, (x, -7.1), (x, if z < -7. { z + 0.55 } else { z - 0.55 })]);
        }
        walk(&v, &i, &[hall, (7.45, -7.1), (7.45, -9.6), (7.45, -11.2), (6.60, -12.16), (8.50, -12.16), (8.2, -10.97)]);
        walk(&v, &i, &[(7.45, -9.6), (6.44, -10.35), (6.44, -11.25)]);
        for (n, b) in BENCHES.iter().enumerate() {
            let (x, z) = (b.0 + b.2.sin() * before(n), b.1 + b.2.cos() * before(n));
            assert!(!v.blocked(&i, x, z), "no room to stand up from the seat at {} {}", b.0, b.1);
        }
        for (at, way) in CUTOUTS {
            assert!(!v.blocked(&i, at.x + way.sin() * 1.25, at.z + way.cos() * 1.25));
        }
        assert!(v.blocked(&i, 0., -4.9) && v.blocked(&i, 9.0, -8.9) && v.blocked(&i, 0., -10.));
    }

    #[test]
    fn the_board_says_how_long() {
        let f = |t: &str, l| crate::show::Showing { title: t.into(), length: l, ..Default::default() };
        let p = crate::show::Programme { screens: vec![crate::show::Screen { films: vec![f("a", 100), f("b", 90)], ..Default::default() }, crate::show::Screen { films: vec![f("c", 120)], ..Default::default() }], ..Default::default() }.timed(23 * 60 + 58);
        let say = |n: usize| p.status(p.film(n).unwrap().0).0;
        assert_eq!(say(0), "Started 4m ago");
        assert_eq!(say(3), "Starting in 15m");
        assert!(say(1).ends_with("am"), "{}", say(1));
        assert_eq!(p.order()[..2], [0, 3]);
    }
}
