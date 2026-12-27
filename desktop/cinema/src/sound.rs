//! The sounds of the place: steps, doors, popcorn, and the room they happen in.
use crate::pack::Pack;
use parking_lot::Mutex;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Fx {
    StepSoft,
    StepHard,
    DoorOpen,
    DoorShut,
    DoorStuck,
    Beep,
    Print,
    Paper,
    Bucket,
    Munch,
    Pop,
    SeatDown,
    SeatUp,
    Curtain,
    Projector,
    /// wool on wool, a stuffed foot, a whole sack landing, stuffing being pressed
    Rub,
    Pat,
    Flop,
    Squash,
    /// the craft table: a peg, one tooth of a zip, a marker's stroke, a dice, scissors
    Peg,
    Zip,
    Scribble,
    Dice,
    Snip,
    /// not words: a question, air let out crossly, something under the breath, nearly crying, winded
    Huh,
    Huff,
    Mutter,
    Whimper,
    Oof,
    /// a fist in the stuffing, a flat hand on a felt cheek
    Thump,
    Slap,
    /// a hand going about in a tub of popcorn
    Rustle,
    /// a drink poured, ice going round, a lid slid back
    Pour,
    Slush,
    Lid,
    Sip,
    Crunch,
    /// the restrooms
    Water,
    Dryer,
    Flush,
    /// somebody's taken your picture
    Shutter,
    /// a log settling in the fire
    Crackle,
    /// the cat's
    Purr,
}
/// name in the pack, how many takes there are
const TAKES: [(Fx, &str, usize); 43] = [
    (Fx::Purr, "purr", 0), (Fx::Crackle, "crackle", 6),    (Fx::Pour, "pour", 0), (Fx::Slush, "slush", 0), (Fx::Lid, "lid", 0), (Fx::Sip, "sip", 3), (Fx::Crunch, "crunch", 4), (Fx::Water, "water", 0), (Fx::Dryer, "dryer", 0), (Fx::Flush, "flush", 0), (Fx::Shutter, "shutter", 0),
    (Fx::Huh, "huh", 4), (Fx::Huff, "huff", 5), (Fx::Mutter, "mutter", 7), (Fx::Whimper, "whimper", 4), (Fx::Oof, "oof", 5), (Fx::Thump, "thump", 3), (Fx::Slap, "slap", 3), (Fx::Rustle, "rustle", 4),
    (Fx::Peg, "peg", 5), (Fx::Zip, "zip", 8), (Fx::Scribble, "scribble", 6), (Fx::Dice, "dice", 3), (Fx::Snip, "snip", 3),
    (Fx::Rub, "rub", 10), (Fx::Pat, "pat", 7), (Fx::Flop, "flop", 4), (Fx::Squash, "squash", 5),
    (Fx::StepSoft, "step_soft", 6), (Fx::StepHard, "step_hard", 6), (Fx::DoorOpen, "door_open", 0), (Fx::DoorShut, "door_shut", 0), (Fx::DoorStuck, "door_stuck", 0), (Fx::Beep, "beep", 0), (Fx::Print, "print", 0), (Fx::Paper, "paper", 0),
    (Fx::Bucket, "bucket", 0), (Fx::Munch, "munch", 5), (Fx::Pop, "pop", 8), (Fx::SeatDown, "seat_down", 0), (Fx::SeatUp, "seat_up", 0), (Fx::Curtain, "curtain", 0), (Fx::Projector, "projector", 0),
];
const SR: f32 = 44100.;

type Clip = Arc<Vec<f32>>;

struct Voice {
    clip: Clip,
    at: f64,
    speed: f64,
    left: f32,
    right: f32,
}

/// a place's own noise, going round for ever
struct Loop {
    clip: Clip,
    at: f64,
    vol: f32,
    to: f32,
}

/// What comes through walls and doors: somebody else's film, low down, as you go past; the wind out in the street
#[derive(Default)]
struct Air {
    /// how near a film is, how near the street
    film: (f32, f32),
    wind: (f32, f32),
    low: [f32; 4],
    gust: [f32; 3],
    /// something happens in the film: how loud it is just now, how loud it's getting, for how long
    swell: (f32, f32, f32),
    breath: (f32, f32, f32),
    /// rain on the glass and the pavement: how much, and what's left of the noise
    rain: (f32, f32),
    drops: [f32; 3],
}
impl Air {
    fn run(&mut self, r: &mut fastrand::Rng, dt: f32) -> (f32, f32) {
        let ease = dt * 3.;
        self.film.0 += (self.film.1 - self.film.0) * ease;
        self.wind.0 += (self.wind.1 - self.wind.0) * ease;
        self.rain.0 += (self.rain.1 - self.rain.0) * ease;
        if self.film.0 < 0.002 && self.wind.0 < 0.002 && self.rain.0 < 0.002 {
            return (0., 0.);
        }
        for (s, long, quick) in [(&mut self.swell, 2.6, 5.0), (&mut self.breath, 4.5, 0.7)] {
            s.2 -= dt;
            if s.2 < 0. {
                // (mostly talk, now and then something falls down)
                let big = r.f32();
                *s = (s.0, 0.18 + 0.82 * big * big * big, 0.15 + r.f32() * r.f32() * long);
            }
            s.0 += (s.1 - s.0) * dt * quick;
        }
        let x = r.f32() * 2. - 1.;
        // four soft corners at about 90: a rumble, nothing to make out
        let k = 1. - (-std::f32::consts::TAU * 90. * dt).exp();
        self.low.iter_mut().fold(x, |v, l| { *l += (v - *l) * k; *l });
        let film = self.low[3] * self.swell.0 * self.film.0 * 9.;
        // wind: a band that moves up as it blows harder
        let f = 260. + 340. * self.breath.0;
        let y = r.f32() * 2. - 1.;
        let g = 2. * (std::f32::consts::PI * f * dt).sin();
        self.gust[0] += g * self.gust[1];
        let high = y - self.gust[0] - 0.55 * self.gust[1];
        self.gust[1] += g * high;
        self.gust[2] += (self.gust[1] - self.gust[2]) * 0.25;
        // rain: a soft hiss with the bottom and the top taken off, and a drop landing nearby now and then
        let d = &mut self.drops;
        d[0] += (y - d[0]) * 0.42;
        d[1] += (d[0] - d[1]) * 0.12;
        if r.f32() < 26. * dt {
            d[2] = 0.25 + r.f32() * 0.75;
        }
        d[2] *= 1. - dt * 420.;
        let rain = (d[0] - d[1]) * (0.095 + 0.34 * d[2]) * self.rain.0;
        (film, self.gust[2] * self.breath.0 * self.wind.0 * 0.30 + rain)
    }
}

/// The room's echo: eight delays that feed each other, softer up high
struct Echo {
    line: Vec<Vec<f32>>,
    at: Vec<usize>,
    low: [f32; 8],
    decay: f32,
    damp: f32,
}
impl Echo {
    fn new() -> Self {
        let n = [1433, 1601, 1867, 2053, 2251, 2399, 2617, 2797];
        Self { line: n.iter().map(|n| vec![0.; *n]).collect(), at: vec![0; 8], low: [0.; 8], decay: 0.7, damp: 0.4 }
    }
    fn run(&mut self, x: f32) -> (f32, f32) {
        let mut o = [0f32; 8];
        for i in 0..8 {
            let v = self.line[i][self.at[i]];
            self.low[i] += (v - self.low[i]) * (1. - self.damp);
            o[i] = self.low[i];
        }
        let s: f32 = o.iter().sum::<f32>() * 0.25;
        for i in 0..8 {
            // each hears all the others
            self.line[i][self.at[i]] = x + (o[i] - s) * self.decay + 1e-18;
            self.at[i] = (self.at[i] + 1) % self.line[i].len();
        }
        (o[0] - o[2] + o[4] - o[6], o[1] - o[3] + o[5] - o[7])
    }
}

pub struct Mixer {
    clips: std::collections::HashMap<Fx, Vec<Clip>>,
    voices: Vec<Voice>,
    loops: [Loop; 2],
    air: Air,
    echo: Echo,
    wet: f32,
    /// everything, 0 to 1
    pub volume: f32,
    rate: f32,
    rng: fastrand::Rng,
    last: std::collections::HashMap<Fx, usize>,
}

fn clip(p: &Pack, n: &str) -> Result<Clip, String> {
    let b = p.get(&format!("x_snd_{n}"))?;
    Ok(Arc::new(b[4..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.).collect()))
}

impl Mixer {
    pub fn new(p: &Pack) -> Result<Self, String> {
        let mut clips = std::collections::HashMap::new();
        for (f, n, k) in TAKES {
            // (an older pack, without the newest sounds: quiet, not broken)
            if !p.has(&format!("x_snd_{n}{}", if k == 0 { "" } else { "0" })) {
                continue;
            }
            let v = if k == 0 { vec![clip(p, n)?] } else { (0..k).filter(|i| p.has(&format!("x_snd_{n}{i}"))).map(|i| clip(p, &format!("{n}{i}"))).collect::<Result<_, _>>()? };
            clips.insert(f, v);
        }
        let l = |n: &str| clip(p, n).map(|clip| Loop { clip, at: 0., vol: 0., to: 0. });
        Ok(Self { clips, voices: vec![], loops: [l("lobby")?, l("theatre")?], air: Air::default(), echo: Echo::new(), wet: 0.10, volume: 1., rate: SR, rng: fastrand::Rng::new(), last: Default::default() })
    }
    pub fn play(&mut self, f: Fx, vol: f32, pan: f32) {
        self.play_at(f, vol, pan, 1.);
    }
    /// higher or lower than it is (1 is as it is)
    pub fn play_at(&mut self, f: Fx, vol: f32, pan: f32, pitch: f32) {
        let Some(c) = self.clips.get(&f) else { return };
        // never the same take twice running
        let mut i = self.rng.usize(..c.len());
        if c.len() > 1 && self.last.get(&f) == Some(&i) {
            i = (i + 1) % c.len();
        }
        self.last.insert(f, i);
        let vary = matches!(f, Fx::Rub | Fx::Pat | Fx::Flop | Fx::Squash | Fx::StepSoft | Fx::StepHard | Fx::Munch | Fx::Pop | Fx::Huh | Fx::Huff | Fx::Mutter | Fx::Whimper | Fx::Oof | Fx::Thump | Fx::Slap | Fx::Rustle);
        let speed = if vary { 0.93 + self.rng.f64() * 0.14 } else { 1. };
        let a = (pan.clamp(-1., 1.) + 1.) * std::f32::consts::FRAC_PI_4;
        if self.voices.len() > 40 {
            self.voices.remove(0);
        }
        self.voices.push(Voice { clip: c[i].clone(), at: 0., speed: speed * pitch as f64, left: vol * a.cos() * 1.414, right: vol * a.sin() * 1.414 });
    }
    /// where you are, and how loud the place is (the film quietens it)
    pub fn place(&mut self, room: bool, hush: f32) {
        self.loops[0].to = if room { 0. } else { 1. };
        self.loops[1].to = if room { 1. - hush } else { 0. };
        // a carpeted lobby; a big room full of velvet
        self.echo.decay = if room { 0.80 } else { 0.68 };
        self.echo.damp = if room { 0.55 } else { 0.42 };
        self.wet = if room { 0.085 } else { 0.075 };
    }
    /// how near you are to somebody else's film (through its doors), and to the street
    pub fn near(&mut self, film: f32, street: f32) {
        (self.air.film.1, self.air.wind.1) = (film, street);
    }
    /// how much of the rain you can hear
    pub fn rain(&mut self, much: f32) {
        self.air.rain.1 = much;
    }
    pub fn quiet(&mut self) {
        self.near(0., 0.);
        self.rain(0.);
        self.loops.iter_mut().for_each(|l| l.to = 0.);
    }
    /// fill `out` (left, right, left, right)
    pub fn render(&mut self, out: &mut [f32]) {
        let step = (SR / self.rate) as f64;
        let ease = 1. - (-1. / (0.5 * self.rate)).exp();
        for o in out.chunks_exact_mut(2) {
            let (mut l, mut r) = (0., 0.);
            self.voices.retain_mut(|v| {
                let i = v.at as usize;
                if i + 1 >= v.clip.len() {
                    return false;
                }
                let k = (v.at - i as f64) as f32;
                let s = v.clip[i] * (1. - k) + v.clip[i + 1] * k;
                l += s * v.left;
                r += s * v.right;
                v.at += v.speed * step;
                true
            });
            let (film, wind) = self.air.run(&mut self.rng, 1. / self.rate);
            l += film + wind;
            r += film + wind * 0.8;
            let (a, b) = self.echo.run((l + r) * 0.5);
            l += a * self.wet;
            r += b * self.wet;
            for q in &mut self.loops {
                q.vol += (q.to - q.vol) * ease;
                if q.vol < 1e-4 && q.to == 0. {
                    continue;
                }
                let n = q.clip.len() / 2;
                let i = q.at as usize;
                let k = (q.at - i as f64) as f32;
                let j = (i + 1) % n;
                l += (q.clip[i * 2] * (1. - k) + q.clip[j * 2] * k) * q.vol;
                r += (q.clip[i * 2 + 1] * (1. - k) + q.clip[j * 2 + 1] * k) * q.vol;
                q.at = (q.at + step) % n as f64;
            }
            o[0] = (l * self.volume * 0.8).tanh();
            o[1] = (r * self.volume * 0.8).tanh();
        }
    }
}

/// Plays the mixer out of the speakers, on a thread of its own
pub struct Speaker {
    pub mix: Arc<Mutex<Mixer>>,
    stop: Arc<AtomicBool>,
}

impl Speaker {
    pub fn new(mix: Mixer) -> Self {
        let mix = Arc::new(Mutex::new(mix));
        let stop = Arc::new(AtomicBool::new(false));
        let (m, s) = (mix.clone(), stop.clone());
        let _ = std::thread::Builder::new().name("cinema-sound".into()).spawn(move || {
            use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
            // (another device picked in Windows, or headphones in: start again on that one)
            while !s.load(Ordering::Relaxed) {
                let lost = Arc::new(AtomicBool::new(false));
                let made = (|| {
                    let d = cpal::default_host().default_output_device()?;
                    let c = d.default_output_config().ok()?;
                    let (rate, ch) = (c.sample_rate().0, c.channels() as usize);
                    m.lock().rate = rate as f32;
                    let (m2, l2) = (m.clone(), lost.clone());
                    let mut buf: Vec<f32> = vec![];
                    let st = d.build_output_stream(&cpal::StreamConfig { channels: ch as u16, sample_rate: cpal::SampleRate(rate), buffer_size: cpal::BufferSize::Default }, move |out: &mut [f32], _| {
                        buf.resize(out.len() / ch.max(1) * 2, 0.);
                        m2.lock().render(&mut buf);
                        for (o, b) in out.chunks_mut(ch.max(1)).zip(buf.chunks_exact(2)) {
                            o.fill(0.);
                            if o.len() > 1 { o[..2].copy_from_slice(b) } else { o[0] = (b[0] + b[1]) * 0.5 }
                        }
                    }, move |e| { log::warn!("cinema sound: {e}"); l2.store(true, Ordering::Relaxed) }, None).ok()?;
                    st.play().ok()?;
                    Some((st, d.name().unwrap_or_default()))
                })();
                let mut waited = 0;
                while !s.load(Ordering::Relaxed) && !lost.load(Ordering::Relaxed) {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    waited += 1;
                    if made.is_none() && waited > 20 {
                        break;
                    }
                    if waited % 20 == 0 && made.as_ref().is_some_and(|x| cpal::default_host().default_output_device().and_then(|d| d.name().ok()).is_some_and(|n| n != x.1)) {
                        break;
                    }
                }
            }
        });
        Self { mix, stop }
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
