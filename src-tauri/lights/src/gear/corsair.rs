//! Corsair iCUE, through Corsair's own kit (iCUESDK, MIT licence), which ships next to couch:
//! https://corsairofficial.github.io/cue-sdk
//! It says where every light on everything is, so each gets its own bit of the picture.
use super::{case, ear, key, mouse, Gear};
use crate::show::{Look, Spot};
use libloading::{Library, Symbol};
use std::ffi::{c_char, c_int, c_uint, c_void, CStr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::{Duration, Instant};

#[repr(C)]
#[derive(Clone, Copy)]
struct Device {
    kind: c_int,
    id: [c_char; 128],
    serial: [c_char; 128],
    model: [c_char; 128],
    leds: c_int,
    channels: c_int,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Place {
    id: c_uint,
    x: f64,
    y: f64,
}
#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
struct Colour {
    id: c_uint,
    r: u8,
    g: u8,
    b: u8,
    a: u8,
}
#[repr(C)]
struct Filter {
    mask: c_int,
}

/// how the line to iCUE is (6: open)
static STATE: AtomicI32 = AtomicI32::new(0);
extern "C" fn changed(_: *mut c_void, e: *const c_int) {
    // (the first thing in what it gives us is the state)
    if !e.is_null() {
        STATE.store(unsafe { *e }, Ordering::SeqCst);
    }
}

struct Thing {
    id: [c_char; 128],
    name: String,
    spots: Vec<Spot>,
    now: Vec<Colour>,
    last: Vec<Colour>,
}

/// Opened once and never closed: it has threads of its own that outlive a film. (One that wouldn't open is tried again.)
static KIT: std::sync::OnceLock<Library> = std::sync::OnceLock::new();
fn kit_at(p: &PathBuf) -> Option<&'static Library> {
    if KIT.get().is_none() {
        let lib = unsafe { Library::new(p) }.map_err(|e| log::warn!("lights: Corsair's library won't open: {e}")).ok()?;
        log::info!("lights: Corsair's library is open");
        let _ = KIT.set(lib);
    }
    KIT.get()
}

/// There's one line to iCUE for all of couch: a look at who's here mustn't cut off a film's
static LINE: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
static WORN: AtomicBool = AtomicBool::new(false);
/// What's plugged in, for Settings. None: iCUE isn't there. Nothing in it: a film has the line.
pub fn who(kit: &PathBuf) -> Option<Vec<String>> {
    let _one = LINE.lock();
    if WORN.load(Ordering::SeqCst) {
        return Some(vec![]);
    }
    // (Settings asks every few seconds: iCUE needn't hear hello and goodbye each time)
    static SEEN: parking_lot::Mutex<Option<(Instant, Vec<String>)>> = parking_lot::Mutex::new(None);
    let mut seen = SEEN.lock();
    if let Some((_, what)) = seen.as_ref().filter(|(t, _)| t.elapsed() < Duration::from_secs(30)) {
        return Some(what.clone());
    }
    *seen = None;
    let mut g = Corsair::open(kit)?;
    let what = g.what();
    g.close();
    *seen = Some((Instant::now(), what.clone()));
    Some(what)
}

pub struct Corsair {
    lib: &'static Library,
    things: Vec<Thing>,
    looked: Instant,
}
// (only ever used from the thread it's on)
unsafe impl Send for Corsair {}

impl Corsair {
    pub fn connect(kit: &PathBuf) -> Option<Corsair> {
        let _one = LINE.lock();
        let g = Corsair::open(kit)?;
        WORN.store(true, Ordering::SeqCst);
        Some(g)
    }

    fn open(kit: &PathBuf) -> Option<Corsair> {
        let lib = kit_at(kit)?;
        unsafe {
            {
                let open: Symbol<unsafe extern "C" fn(extern "C" fn(*mut c_void, *const c_int), *mut c_void) -> c_int> = lib.get(b"CorsairConnect\0").ok()?;
                STATE.store(0, Ordering::SeqCst);
                if open(changed, std::ptr::null_mut()) != 0 {
                    return None;
                }
            }
            let mut me = Corsair { lib, things: vec![], looked: Instant::now() };
            let t = Instant::now();
            while STATE.load(Ordering::SeqCst) != 6 {
                // 3: nobody answered (iCUE isn't running), 4: it said no (turned off in iCUE's settings)
                if t.elapsed() > Duration::from_secs(3) || matches!(STATE.load(Ordering::SeqCst), 3 | 4) {
                    me.close();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(40));
            }
            if let Ok(f) = me.lib.get::<unsafe extern "C" fn(c_uint) -> c_int>(b"CorsairSetLayerPriority\0") {
                // over what iCUE shows by itself
                f(200);
            }
            me.look_round();
            Some(me)
        }
    }

    fn close(&mut self) {
        if let Ok(f) = unsafe { self.lib.get::<unsafe extern "C" fn() -> c_int>(b"CorsairDisconnect\0") } {
            unsafe { f() };
        }
        STATE.store(0, Ordering::SeqCst);
    }

    /// what's plugged in, and where its lights are
    fn look_round(&mut self) {
        self.looked = Instant::now();
        unsafe {
            let Ok(devices) = self.lib.get::<unsafe extern "C" fn(*const Filter, c_int, *mut Device, *mut c_int) -> c_int>(b"CorsairGetDevices\0") else { return };
            let Ok(places) = self.lib.get::<unsafe extern "C" fn(*const c_char, c_int, *mut Place, *mut c_int) -> c_int>(b"CorsairGetLedPositions\0") else { return };
            let mut all: Vec<Device> = vec![std::mem::zeroed(); 64];
            let mut n = 0;
            if devices(&Filter { mask: -1 }, 64, all.as_mut_ptr(), &mut n) != 0 {
                return;
            }
            let mut things = Vec::new();
            for d in all.iter().take(n.clamp(0, 64) as usize) {
                let mut at: Vec<Place> = vec![std::mem::zeroed(); 512];
                let mut n = 0;
                if places(d.id.as_ptr(), 512, at.as_mut_ptr(), &mut n) != 0 || n <= 0 {
                    continue;
                }
                at.truncate(n.min(512) as usize);
                let span = |f: &dyn Fn(&Place) -> f64| at.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(f(p)), b.max(f(p))));
                let (x, y) = (span(&|p| p.x), span(&|p| p.y));
                let part = |v: f64, (a, b): (f64, f64)| if b - a > 1e-6 { ((v - a) / (b - a)) as f32 } else { 0.5 };
                let spots = at
                    .iter()
                    .map(|p| {
                        let (x, y) = (part(p.x, x), part(p.y, y));
                        match d.kind {
                            1 | 0x800 => key(x, y),
                            2 => mouse(x, y),
                            4 => Spot::new(0.08 + x * 0.84, 0.3 + y * 0.62, 0.11),
                            8 | 0x10 => ear(x),
                            _ => case(x, y),
                        }
                    })
                    .collect();
                let now: Vec<Colour> = at.iter().map(|p| Colour { id: p.id, r: 0, g: 0, b: 0, a: 255 }).collect();
                let name = CStr::from_ptr(d.model.as_ptr()).to_string_lossy().trim().to_string();
                things.push(Thing { id: d.id, name, spots, now, last: vec![] });
            }
            self.things = things;
        }
    }
}

impl Gear for Corsair {
    fn send(&mut self, look: &Look) -> bool {
        if STATE.load(Ordering::SeqCst) != 6 {
            return false;
        }
        // something may have been plugged in
        if self.looked.elapsed() > Duration::from_secs(20) {
            self.look_round();
        }
        let Ok(set) = (unsafe { self.lib.get::<unsafe extern "C" fn(*const c_char, c_int, *const Colour) -> c_int>(b"CorsairSetLedColors\0") }) else { return false };
        for t in &mut self.things {
            for (c, s) in t.now.iter_mut().zip(&t.spots) {
                [c.r, c.g, c.b] = look.at(s).rgb8();
            }
            if t.now != t.last {
                unsafe { set(t.id.as_ptr(), t.now.len() as c_int, t.now.as_ptr()) };
                t.last = t.now.clone();
            }
        }
        true
    }
    fn what(&self) -> Vec<String> {
        self.things.iter().map(|t| t.name.clone()).filter(|n| !n.is_empty()).collect()
    }
    fn release(&mut self) {
        let _one = LINE.lock();
        WORN.store(false, Ordering::SeqCst);
        self.close();
    }
}
