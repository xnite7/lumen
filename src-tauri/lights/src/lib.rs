//! couch's lights. The film's picture is read once (`screen`), turned into light once (`show`), and everything that
//! glows wears it: keyboards, mice, mats and headsets from SteelSeries, Razer and Corsair (`gear`), and Philips Hue,
//! which couch's engine streams to itself (`Lights::look`).
//!
//! `cargo test` runs all of it with pretend makers (no lights needed); `src/bin/room.rs` draws a room from a film.
pub mod demo;
pub mod gear;
#[cfg(feature = "hue")]
pub mod hue;
pub mod picture;
#[cfg(target_os = "windows")]
pub mod screen;
pub mod show;

use gear::Maker;
use parking_lot::{Condvar, Mutex};
use picture::Seen;
use show::{Look, Mood, Options, Show};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How one maker's gear is doing, for Settings
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub maker: Maker,
    pub on: bool,
    /// what's plugged in, where they say
    pub what: Vec<String>,
}

struct Shared {
    look: Mutex<Look>,
    fresh: Condvar,
    opts: Mutex<Options>,
    found: Mutex<Vec<Found>>,
    stop: AtomicBool,
}

/// The lights following a film. Dropping it stops them, and gives everything its own lights back.
pub struct Lights {
    shared: Arc<Shared>,
    threads: Vec<std::thread::JoinHandle<()>>,
}

const FRAME: Duration = Duration::from_millis(33);

impl Lights {
    /// `eye`: what's going on and the film's picture, asked thirty times a second. `makers`: whose gear joins in.
    /// `kit`: Corsair's library.
    pub fn start(mut eye: impl FnMut() -> (Mood, Seen) + Send + 'static, opts: Options, makers: &[Maker], kit: Option<PathBuf>) -> Lights {
        let shared = Arc::new(Shared {
            look: Mutex::new(Look::default()),
            fresh: Condvar::new(),
            opts: Mutex::new(opts),
            found: Mutex::new(makers.iter().map(|m| Found { maker: *m, on: false, what: vec![] }).collect()),
            stop: AtomicBool::new(false),
        });
        let mut threads = Vec::new();
        let s = shared.clone();
        let run = move || {
            let mut show = Show::new(opts);
            let mut last = Instant::now();
            let (mut looks, mut took) = (0u32, Duration::ZERO);
            while !s.stop.load(Ordering::SeqCst) {
                let t = Instant::now();
                let dt = (t - last).as_secs_f32();
                last = t;
                let (mood, seen) = match eye() {
                    (m, Seen::Picture(p)) => (m, Some(p)),
                    (m, Seen::Same) => (m, None),
                    (Mood::Paused, _) => (Mood::Paused, None),
                    (_, Seen::Covered | Seen::Nothing) => (Mood::Away, None),
                };
                looks += 1;
                took += t.elapsed();
                if looks == 300 {
                    log::info!("lights: a look at the film takes {:.2} ms", took.as_secs_f32() * 1000. / 300.);
                }
                show.opts = *s.opts.lock();
                let look = show.step(dt, seen, mood).clone();
                *s.look.lock() = look;
                s.fresh.notify_all();
                if let Some(rest) = FRAME.checked_sub(t.elapsed()) {
                    std::thread::sleep(rest);
                }
            }
            s.fresh.notify_all();
        };
        threads.push(std::thread::Builder::new().name("lights".into()).spawn(run).expect("a thread"));
        for m in makers.iter().copied() {
            let (s, kit) = (shared.clone(), kit.clone());
            threads.push(std::thread::Builder::new().name(format!("lights {}", m.name())).spawn(move || wear(m, s, kit)).expect("a thread"));
        }
        Lights { shared, threads }
    }
    pub fn options(&self, o: Options) {
        *self.shared.opts.lock() = o;
    }
    /// the room right now (for Hue)
    pub fn look(&self) -> Look {
        self.shared.look.lock().clone()
    }
    /// gives the room right now to somebody on another thread, for as long as the film's on
    pub fn watch(&self) -> Watch {
        Watch(self.shared.clone())
    }
    pub fn found(&self) -> Vec<Found> {
        self.shared.found.lock().clone()
    }
    /// stop, and wait till everything's got its own lights back
    pub fn stop(mut self) {
        self.end();
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
    fn end(&self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        self.shared.fresh.notify_all();
    }
}
impl Drop for Lights {
    fn drop(&mut self) {
        self.end();
    }
}

#[derive(Clone)]
pub struct Watch(Arc<Shared>);
impl Watch {
    /// None: it's over
    pub fn look(&self) -> Option<Look> {
        (!self.0.stop.load(Ordering::SeqCst)).then(|| self.0.look.lock().clone())
    }
}

/// A program that doesn't answer is given this long before it counts as closed
const PATIENCE: Duration = Duration::from_secs(3);

/// One maker's gear, on its own thread: a slow one never holds up the rest, it just gets the newest look when it's ready.
fn wear(m: Maker, s: Arc<Shared>, kit: Option<PathBuf>) {
    let mut gear: Option<Box<dyn gear::Gear>> = None;
    let mut tried: Option<Instant> = None;
    // since when it hasn't answered
    let mut quiet: Option<Instant> = None;
    let mut n = 0;
    let say = |on: bool, what: Vec<String>| {
        if let Some(f) = s.found.lock().iter_mut().find(|f| f.maker == m) {
            (f.on, f.what) = (on, what);
        }
    };
    loop {
        let t = Instant::now();
        let look = {
            let mut l = s.look.lock();
            while l.n == n && !s.stop.load(Ordering::SeqCst) {
                s.fresh.wait_for(&mut l, Duration::from_millis(200));
            }
            l.clone()
        };
        if s.stop.load(Ordering::SeqCst) {
            break;
        }
        n = look.n;
        if gear.is_none() && tried.is_none_or(|t| t.elapsed() > Duration::from_secs(8)) {
            tried = Some(Instant::now());
            gear = m.connect(kit.as_ref());
            if let Some(g) = &gear {
                log::info!("lights: {} joined in {}", m.name(), g.what().join(", "));
                say(true, g.what());
            }
        }
        if let Some(g) = &mut gear {
            if g.send(&look) {
                quiet = None;
            } else if quiet.get_or_insert_with(Instant::now).elapsed() < PATIENCE {
                // (busy, most likely: dropping it would leave the lights stuck till it's found again)
                std::thread::sleep(Duration::from_millis(120));
            } else {
                quiet = None;
                log::info!("lights: {} left", m.name());
                g.release();
                gear = None;
                tried = Some(Instant::now());
                say(false, vec![]);
            }
        }
        if let Some(rest) = m.between().checked_sub(t.elapsed()) {
            std::thread::sleep(rest);
        }
    }
    if let Some(mut g) = gear {
        g.release();
    }
}

/// Who's here, without lighting anything or saying who we are (for Settings)
pub fn who(kit: Option<&PathBuf>) -> Vec<Found> {
    let ask: Vec<_> = Maker::ALL
        .iter()
        .map(|m| {
            let (m, kit) = (*m, kit.cloned());
            std::thread::spawn(move || {
                let what = m.here(kit.as_ref());
                Found { maker: m, on: what.is_some(), what: what.unwrap_or_default() }
            })
        })
        .collect();
    ask.into_iter().zip(Maker::ALL).map(|(t, m)| t.join().unwrap_or(Found { maker: m, on: false, what: vec![] })).collect()
}
