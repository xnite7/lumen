//! "Watch privately": while it's on, what's playing leaves no trace and tells
//! no one. No resume point or watched mark, no Simkl, no Discord status, no
//! couch row, no frame, nothing on your other devices.

use std::sync::atomic::{AtomicBool, Ordering};

static ON: AtomicBool = AtomicBool::new(false);

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

pub fn set(v: bool) {
    ON.store(v, Ordering::Relaxed);
}
