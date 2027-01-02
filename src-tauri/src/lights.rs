//! The room follows the film: SteelSeries, Razer and Corsair gear and Philips Hue, all wearing the picture on screen.
//! What light a picture makes, and talking to each maker, is the `couch-lights` crate (`src-tauri/lights`); this is
//! when it starts, what it's told about the film, and giving everybody their own lights back.
//!
//! - one switch (Settings, Lights); whatever's plugged in and running joins in by itself
//! - between two episodes the room waits in lamp light instead of jumping back to normal and down again
//! - Hue can also just dim ("dim"), which needs no entertainment area
use crate::{core::CoreRef, hue::Hue, player::Player};
use couch_lights::{
    gear::Maker,
    picture::Seen,
    show::{Feel, Mood, Options},
    Lights,
};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// The credits are rolling (the player knows, from the film's marks)
static CREDITS: AtomicBool = AtomicBool::new(false);
pub fn credits(on: bool) {
    CREDITS.store(on, Ordering::Relaxed);
}

pub struct Room {
    core: CoreRef,
    hue: Arc<Hue>,
    player: Arc<Player>,
    on: Mutex<Option<Lights>>,
    /// a film's on
    film: AtomicBool,
    /// which start or stop was the last one
    turn: AtomicU64,
    dimmed: AtomicBool,
    /// Hue's line, until it has put the lamps back
    line: Mutex<Option<tokio::task::JoinHandle<()>>>,
}

/// The test copy, with pretend lights (scripts/lights-friend.mjs): the switch counts as on, whatever Settings says
fn testing() -> bool {
    cfg!(feature = "trial") && std::env::var_os("COUCH_TEST_LIGHTS").is_some()
}

/// Can this computer read the film's picture? (A Mac can't yet.)
fn sees() -> bool {
    cfg!(target_os = "windows") || testing()
}

/// Corsair's library, next to couch
fn kit() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("COUCH_ICUE").filter(|_| testing()) {
        return Some(p.into());
    }
    let d = std::env::current_exe().ok()?.parent()?.to_path_buf();
    ["iCUESDK.x64_2019.dll", "libiCUESDK.dylib"].iter().map(|f| d.join(f)).find(|p| p.exists())
}

fn options(l: &crate::settings::Lights) -> Options {
    Options {
        feel: match l.feel.as_str() {
            "calm" => Feel::Calm,
            "vivid" => Feel::Vivid,
            _ => Feel::Film,
        },
        bright: (l.brightness / 100.).clamp(0.1, 1.),
        pause: l.on_pause,
        credits: l.on_credits,
    }
}

impl Room {
    pub fn new(core: CoreRef, hue: Arc<Hue>, player: Arc<Player>) -> Arc<Self> {
        Arc::new(Self { core, hue, player, on: Mutex::new(None), film: AtomicBool::new(false), turn: AtomicU64::new(0), dimmed: AtomicBool::new(false), line: Mutex::new(None) })
    }

    /// whose gear joins in
    fn makers(&self) -> Vec<Maker> {
        let l = self.core.settings.read().lights.clone();
        Maker::ALL
            .into_iter()
            .filter(|m| match m {
                Maker::SteelSeries => l.steelseries,
                Maker::Razer => l.razer,
                Maker::Corsair => l.corsair,
            })
            .collect()
    }
    fn wanted(&self) -> bool {
        self.core.settings.read().lights.enabled || testing()
    }
    fn mode(&self) -> String {
        let s = self.core.settings.read();
        if !self.hue.enabled() {
            return "off".into();
        }
        s.hue.playback_mode.clone()
    }

    /// A film started, or it's over.
    pub async fn on_playback(self: &Arc<Self>, playing: bool) {
        if self.film.swap(playing, Ordering::SeqCst) == playing {
            return;
        }
        let turn = self.turn.fetch_add(1, Ordering::SeqCst) + 1;
        if playing {
            if self.wanted() {
                self.start().await;
            }
            return;
        }
        credits(false);
        // the next episode may be seconds away: wait in lamp light before giving it all back
        let me = self.clone();
        crate::rt::spawn(async move {
            tokio::time::sleep(Duration::from_secs(6)).await;
            if me.turn.load(Ordering::SeqCst) == turn {
                me.end().await;
            }
        });
    }

    async fn start(self: &Arc<Self>) {
        if self.mode() == "dim" && !self.dimmed.swap(true, Ordering::SeqCst) {
            self.hue.dim(false).await;
        }
        if !sees() || self.on.lock().is_some() {
            return;
        }
        #[cfg(target_os = "windows")]
        self.go(self.eye());
        // (tests where no film can be seen: the made-up scenes)
        #[cfg(not(target_os = "windows"))]
        self.go(couch_lights::demo::eye());
    }

    /// Everybody wears what this eye sees.
    fn go(self: &Arc<Self>, eye: impl FnMut() -> (Mood, Seen) + Send + 'static) {
        let (makers, hue) = (self.makers(), self.mode() == "ambilight");
        if makers.is_empty() && !hue {
            return;
        }
        let o = options(&self.core.settings.read().lights);
        let l = Lights::start(eye, o, &makers, kit());
        if hue {
            let (h, w, core) = (self.hue.clone(), l.watch(), self.core.clone());
            *self.line.lock() = Some(crate::rt::spawn(async move {
                if let Err(e) = h.follow(w).await {
                    log::warn!("lights: hue: {e}");
                    core.emit("toast", json!({ "kind": "warn", "text": format!("Philips Hue: {e}") }));
                }
            }));
        }
        *self.on.lock() = Some(l);
    }

    async fn end(self: &Arc<Self>) {
        let l = self.on.lock().take();
        if let Some(l) = l {
            let _ = crate::rt::spawn_blocking(move || l.stop()).await;
        }
        let line = self.line.lock().take();
        if let Some(h) = line {
            // (a bridge that's gone quiet isn't waited for)
            let _ = tokio::time::timeout(Duration::from_secs(4), h).await;
        }
        if self.dimmed.swap(false, Ordering::SeqCst) {
            self.hue.back().await;
        }
    }

    /// couch is closing, maybe in the middle of a film: everything back as it was, first.
    pub async fn leave(self: &Arc<Self>) {
        self.turn.fetch_add(1, Ordering::SeqCst);
        self.film.store(false, Ordering::SeqCst);
        let _ = tokio::time::timeout(Duration::from_secs(3), self.end()).await;
    }

    /// (the lamp comes up a little when it's paused, where Hue only dims)
    pub async fn on_pause(&self, paused: bool) {
        if self.dimmed.load(Ordering::SeqCst) && self.film.load(Ordering::SeqCst) {
            self.hue.dim(paused).await;
        }
    }

    /// Something was changed in Settings: it shows at once, film or not.
    pub async fn changed(self: &Arc<Self>, was: &crate::settings::Settings) {
        let now = self.core.settings();
        let who = |s: &crate::settings::Settings| {
            let (l, h) = (&s.lights, &s.hue);
            (l.enabled, l.steelseries, l.razer, l.corsair, h.enabled, h.playback_mode.clone(), h.area_id.clone(), h.bridge_ip.clone())
        };
        if who(was) != who(&now) {
            let film = self.film.load(Ordering::SeqCst);
            if film || self.on.lock().is_some() {
                self.turn.fetch_add(1, Ordering::SeqCst);
                self.end().await;
                if film && self.wanted() {
                    self.start().await;
                }
            }
        } else if let Some(l) = self.on.lock().as_ref() {
            l.options(options(&now.lights));
        }
    }

    /// A short show without a film. (None of it while there is one.)
    pub async fn try_it(self: &Arc<Self>) -> bool {
        if self.film.load(Ordering::SeqCst) || self.on.lock().is_some() {
            return false;
        }
        let turn = self.turn.fetch_add(1, Ordering::SeqCst) + 1;
        self.go(couch_lights::demo::eye());
        let me = self.clone();
        crate::rt::spawn(async move {
            tokio::time::sleep(Duration::from_secs_f32(couch_lights::demo::LONG)).await;
            // (a film started meanwhile: it's the film's now, from the start)
            me.end().await;
            if me.turn.load(Ordering::SeqCst) != turn && me.film.load(Ordering::SeqCst) && me.wanted() {
                me.start().await;
            }
        });
        true
    }

    /// Who's here (for Settings): each maker's program, and what's plugged in where it says.
    pub async fn status(self: &Arc<Self>) -> Value {
        let (on, running) = {
            let l = self.on.lock();
            (l.is_some(), l.as_ref().map(|l| l.found()).unwrap_or_default())
        };
        let mut all = if sees() { crate::rt::spawn_blocking(move || if on { vec![] } else { couch_lights::who(kit().as_ref()) }).await.unwrap_or_default() } else { vec![] };
        // (while they're on, asking again would only get in the way)
        if on {
            all = Maker::ALL.iter().map(|m| running.iter().find(|f| f.maker == *m).cloned().unwrap_or(couch_lights::Found { maker: *m, on: false, what: vec![] })).collect();
        }
        json!({
            "sees": sees(),
            "on": on,
            "makers": all.iter().map(|f| json!({ "name": f.maker.name(), "app": f.maker.app(), "here": f.on, "what": f.what })).collect::<Vec<_>>(),
        })
    }

    /// What the lights are told about the film: paused, in its credits, and the picture, straight off the screen.
    #[cfg(target_os = "windows")]
    fn eye(self: &Arc<Self>) -> impl FnMut() -> (Mood, Seen) + Send + 'static {
        use couch_lights::screen::{Place, Screen};
        let (core, player) = (self.core.clone(), self.player.clone());
        let mut screen = Screen::default();
        let mut place: Option<Place> = None;
        let mut n = 0u32;
        move || {
            // (where the film sits in the window: looked up twice a second)
            if n % 15 == 0 {
                place = player.part().and_then(|part| Some(Place { window: core.host.main_window()?, part }));
            }
            n = n.wrapping_add(1);
            let Some(p) = place else { return (Mood::Away, Seen::Same) };
            if player.paused() {
                return (Mood::Paused, Seen::Same);
            }
            (if CREDITS.load(Ordering::Relaxed) { Mood::Credits } else { Mood::Film }, screen.look(p))
        }
    }
}
