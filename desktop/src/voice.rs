//! The couch's walkie-talkie. Hold V while watching with friends and they
//! hear you over the film (which dips while anyone talks). Their voices come
//! out placed around you, as if they sat beside you on the couch: each
//! person has a seat to your left or right, and their voice reaches the
//! nearer ear first, louder and brighter, and the far ear a moment later,
//! softer and duller (the cues the head itself gives). Headphones make the
//! most of it; speakers still put each person on their side.
//!
//! Voice travels as small pieces (a tenth of a second, 16 kHz, the old
//! telephone coding, so the phone app reads it too) down the couch's live
//! line. Nothing is recorded or kept.

use base64::Engine;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use parking_lot::Mutex;
use serde_json::json;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;

const RATE: f64 = 16_000.;
/// where people sit, in order of who speaks first: degrees left (-) or right (+) of straight ahead
const SEATS: [f32; 6] = [-42., 42., -72., 72., -18., 18.];

static LINE: Mutex<Option<UnboundedSender<String>>> = Mutex::new(None);
static TALKING: AtomicBool = AtomicBool::new(false);
static OUT_ON: AtomicBool = AtomicBool::new(false);
static SEQ: AtomicU64 = AtomicU64::new(0);
static LAST: Mutex<Option<Instant>> = Mutex::new(None);
static DUCKED: AtomicBool = AtomicBool::new(false);
static VOICES: std::sync::LazyLock<Mutex<HashMap<String, Seat>>> = std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

struct Seat {
    /// what's waiting to be heard (16 kHz)
    buf: VecDeque<f32>,
    /// how far into the next sample the output has got
    frac: f64,
    /// playing (a little is gathered first, so a late piece doesn't leave a gap)
    going: bool,
    pan: f32,
    /// how loud: somebody across the lobby is quieter than somebody next to you
    gain: f32,
    /// the far ear hears it late: a short line of what the near ear already heard
    late: VecDeque<f32>,
    /// …and duller
    dull: f32,
}

pub fn set_line(l: Option<UnboundedSender<String>>) {
    let off = l.is_none();
    *LINE.lock() = l;
    if off {
        talk(false);
        VOICES.lock().clear();
    }
}

pub fn on_couch() -> bool {
    LINE.lock().is_some()
}

fn send(v: serde_json::Value) {
    if let Some(l) = LINE.lock().as_ref() {
        let _ = l.send(v.to_string());
    }
}

/// someone is talking (me or them): the film dips, and comes back a moment after the last word
fn active() {
    *LAST.lock() = Some(Instant::now());
    if DUCKED.swap(true, Ordering::Relaxed) {
        return;
    }
    couch::rt::spawn(async {
        let _ = couch::dispatch::invoke("player_cmd", json!({ "cmd": "duck", "args": { "on": true } })).await;
        loop {
            tokio::time::sleep(Duration::from_millis(200)).await;
            let quiet = LAST.lock().map_or(true, |t| t.elapsed() > Duration::from_millis(900));
            if quiet && !TALKING.load(Ordering::Relaxed) {
                break;
            }
        }
        DUCKED.store(false, Ordering::Relaxed);
        let _ = couch::dispatch::invoke("player_cmd", json!({ "cmd": "duck", "args": { "on": false } })).await;
    });
}

// ---- hearing the others ----

/// A piece of someone's voice arrived.
pub fn heard(from: &str, data: &str) {
    if from.is_empty() || data.is_empty() {
        return;
    }
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data) else { return };
    if bytes.is_empty() || bytes.len() > 4000 {
        return;
    }
    {
        let mut v = VOICES.lock();
        let n = v.len();
        let s = v.entry(from.to_string()).or_insert_with(|| Seat {
            buf: VecDeque::new(),
            frac: 0.,
            going: false,
            pan: (SEATS[n % SEATS.len()]).to_radians().sin(),
            gain: 1.,
            late: VecDeque::new(),
            dull: 0.,
        });
        // (never more than a second behind: old words are dropped, not queued up)
        if s.buf.len() > RATE as usize {
            let over = s.buf.len() - RATE as usize / 2;
            s.buf.drain(..over);
        }
        s.buf.extend(bytes.iter().map(|b| decode(*b) as f32 / 32768. * 1.5));
    }
    active();
    speakers();
}

/// Where somebody is, in The Theatre: how far round to your left or right (-1 to 1), and how loud from there
pub fn place(who: &str, pan: f32, gain: f32) {
    if let Some(s) = VOICES.lock().get_mut(who) {
        s.pan += (pan.clamp(-1., 1.) - s.pan) * 0.5;
        s.gain += (gain.clamp(0., 1.) - s.gain) * 0.5;
    }
}

/// The speakers, opened when the first voice comes and closed after a quiet minute.
fn speakers() {
    if OUT_ON.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(|| {
        let run = || -> Option<cpal::Stream> {
            let dev = cpal::default_host().default_output_device()?;
            let cfg = dev.default_output_config().ok()?;
            let (sr, ch) = (cfg.sample_rate().0 as f64, cfg.channels() as usize);
            let fmt = cfg.sample_format();
            let conf: cpal::StreamConfig = cfg.into();
            let stream = match fmt {
                cpal::SampleFormat::F32 => dev.build_output_stream(&conf, move |out: &mut [f32], _| mix(out, ch, sr), |_| {}, None),
                cpal::SampleFormat::I16 => {
                    let mut tmp: Vec<f32> = vec![];
                    dev.build_output_stream(
                        &conf,
                        move |out: &mut [i16], _| {
                            tmp.resize(out.len(), 0.);
                            mix(&mut tmp, ch, sr);
                            for (o, s) in out.iter_mut().zip(&tmp) {
                                *o = (s.clamp(-1., 1.) * 32767.) as i16;
                            }
                        },
                        |_| {},
                        None,
                    )
                }
                _ => return None,
            }
            .ok()?;
            stream.play().ok()?;
            Some(stream)
        };
        if let Some(_stream) = run() {
            loop {
                std::thread::sleep(Duration::from_secs(2));
                let idle = LAST.lock().map_or(true, |t| t.elapsed() > Duration::from_secs(60));
                if idle || LINE.lock().is_none() {
                    break;
                }
            }
        }
        OUT_ON.store(false, Ordering::Relaxed);
    });
}

/// Fill the sound card's buffer: every voice, each from its seat.
fn mix(out: &mut [f32], ch: usize, sr: f64) {
    out.fill(0.);
    if ch == 0 {
        return;
    }
    let step = RATE / sr;
    // the far ear hears up to 0.66 ms late (the width of a head)
    let head = (0.00066 * sr) as usize;
    let mut voices = VOICES.lock();
    for s in voices.values_mut() {
        // gather a sixth of a second before starting, so the next piece is here when this one ends
        if !s.going {
            if s.buf.len() < (RATE * 0.16) as usize {
                continue;
            }
            s.going = true;
        }
        let side = s.pan.abs();
        let near = (0.5 * (1. + 0.75 * side)).sqrt();
        let far = (0.5 * (1. - 0.75 * side)).sqrt();
        let wait = ((head as f32) * side) as usize;
        // (the head shades the far ear: less treble the further round they sit)
        let open = 1. - 0.72 * side;
        for frame in out.chunks_mut(ch) {
            if s.buf.len() < 2 {
                s.going = false;
                break;
            }
            let x = (s.buf[0] + (s.buf[1] - s.buf[0]) * s.frac as f32) * s.gain;
            s.frac += step;
            while s.frac >= 1. {
                s.frac -= 1.;
                s.buf.pop_front();
            }
            s.late.push_back(x);
            let delayed = if s.late.len() > wait { s.late.pop_front().unwrap_or(x) } else { 0. };
            s.dull += open * (delayed - s.dull);
            let (l, r) = if s.pan <= 0. { (x * near, s.dull * far) } else { (s.dull * far, x * near) };
            if ch == 1 {
                frame[0] += (l + r) * 0.7;
            } else {
                frame[0] += l;
                frame[1] += r;
            }
        }
    }
    for x in out.iter_mut() {
        *x = x.clamp(-1., 1.);
    }
}

// ---- talking ----

/// Hold to talk (true), let go (false).
pub fn talk(on: bool) {
    if !on {
        if TALKING.swap(false, Ordering::Relaxed) {
            send(json!({ "k": "v", "d": "", "q": SEQ.load(Ordering::Relaxed), "e": true }));
            active();
        }
        return;
    }
    if !on_couch() || TALKING.swap(true, Ordering::Relaxed) {
        return;
    }
    active();
    std::thread::spawn(|| {
        let run = || -> Option<cpal::Stream> {
            let dev = cpal::default_host().default_input_device()?;
            let cfg = dev.default_input_config().ok()?;
            let (sr, ch) = (cfg.sample_rate().0 as f64, cfg.channels().max(1) as usize);
            let fmt = cfg.sample_format();
            let conf: cpal::StreamConfig = cfg.into();
            // (down to 16 kHz as it comes in, a tenth of a second sent at a time)
            let mut acc = 0f64;
            let mut piece: Vec<u8> = Vec::with_capacity(1600);
            let mut take = move |mono: f32| {
                acc += RATE / sr;
                if acc < 1. {
                    return;
                }
                acc -= 1.;
                piece.push(encode((mono.clamp(-1., 1.) * 32767.) as i16));
                if piece.len() >= 1600 {
                    let d = base64::engine::general_purpose::STANDARD.encode(&piece);
                    piece.clear();
                    if TALKING.load(Ordering::Relaxed) {
                        send(json!({ "k": "v", "d": d, "q": SEQ.fetch_add(1, Ordering::Relaxed) + 1 }));
                        *LAST.lock() = Some(Instant::now());
                    }
                }
            };
            let stream = match fmt {
                cpal::SampleFormat::F32 => dev.build_input_stream(
                    &conf,
                    move |data: &[f32], _| {
                        for f in data.chunks(ch) {
                            take(f.iter().sum::<f32>() / ch as f32);
                        }
                    },
                    |_| {},
                    None,
                ),
                cpal::SampleFormat::I16 => dev.build_input_stream(
                    &conf,
                    move |data: &[i16], _| {
                        for f in data.chunks(ch) {
                            take(f.iter().map(|x| *x as f32 / 32768.).sum::<f32>() / ch as f32);
                        }
                    },
                    |_| {},
                    None,
                ),
                _ => return None,
            }
            .ok()?;
            stream.play().ok()?;
            Some(stream)
        };
        match run() {
            Some(_stream) => {
                while TALKING.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(30));
                }
            }
            // (no microphone, or it wouldn't open)
            None => TALKING.store(false, Ordering::Relaxed),
        }
    });
}

// ---- the telephone coding (G.711 µ-law): 16 bits to 8 and back ----

fn encode(s: i16) -> u8 {
    let mut x = s as i32;
    let sign = if x < 0 { 0x80 } else { 0 };
    if x < 0 {
        x = -x;
    }
    x = x.min(32635) + 0x84;
    let mut exp = 7;
    let mut mask = 0x4000;
    while exp > 0 && x & mask == 0 {
        exp -= 1;
        mask >>= 1;
    }
    let mant = (x >> (exp + 3)) & 0x0F;
    (!(sign | (exp << 4) | mant) & 0xFF) as u8
}

fn decode(u: u8) -> i16 {
    let v = !u as i32 & 0xFF;
    let exp = (v >> 4) & 0x07;
    let mant = v & 0x0F;
    let x = (((mant << 3) + 0x84) << exp) - 0x84;
    (if v & 0x80 != 0 { -x } else { x }) as i16
}

#[cfg(test)]
mod tests {
    #[test]
    fn coding_round_trip() {
        for s in [-32000i16, -8000, -300, -5, 0, 5, 300, 8000, 32000] {
            let back = super::decode(super::encode(s)) as i32;
            let err = (back - s as i32).abs();
            assert!(err <= (s as i32).abs() / 16 + 16, "{s} came back as {back}");
        }
    }
}
