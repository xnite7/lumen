//! Keyboards, mice and the rest, through each maker's own local door for apps. Nothing here talks to a device itself,
//! and all of it is handed back the moment the film's over.
pub mod corsair;
pub mod razer;
pub mod steelseries;

use crate::show::{Look, Spot};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Maker {
    SteelSeries,
    Razer,
    Corsair,
}
impl Maker {
    pub const ALL: [Maker; 3] = [Maker::SteelSeries, Maker::Razer, Maker::Corsair];
    pub fn name(self) -> &'static str {
        match self {
            Maker::SteelSeries => "SteelSeries",
            Maker::Razer => "Razer",
            Maker::Corsair => "Corsair",
        }
    }
    /// the maker's program, which has to be running
    pub fn app(self) -> &'static str {
        match self {
            Maker::SteelSeries => "SteelSeries GG",
            Maker::Razer => "Razer Synapse",
            Maker::Corsair => "iCUE",
        }
    }
    /// how many times a second it's told (more than they'd show anyway makes their programs fall behind)
    fn rate(self) -> u64 {
        match self {
            Maker::SteelSeries => 25,
            Maker::Razer => 25,
            Maker::Corsair => 30,
        }
    }
    pub(crate) fn between(self) -> std::time::Duration {
        std::time::Duration::from_millis(1000 / self.rate())
    }
    /// Is its program running? And what's plugged in, if it says.
    pub fn here(self, kit: Option<&PathBuf>) -> Option<Vec<String>> {
        let door = |a: &str| {
            use std::net::ToSocketAddrs;
            a.to_socket_addrs().ok()?.any(|a| std::net::TcpStream::connect_timeout(&a, std::time::Duration::from_millis(400)).is_ok()).then(Vec::new)
        };
        match self {
            Maker::SteelSeries => door(&steelseries::SteelSeries::address()?),
            Maker::Razer => door(&razer::door().split('/').nth(2)?.to_string()),
            Maker::Corsair => corsair::who(kit?),
        }
    }
    /// Says hello. None: its program isn't there, or doesn't want us.
    pub fn connect(self, kit: Option<&PathBuf>) -> Option<Box<dyn Gear>> {
        match self {
            Maker::SteelSeries => steelseries::SteelSeries::connect().map(|g| Box::new(g) as _),
            Maker::Razer => razer::Razer::connect().map(|g| Box::new(g) as _),
            Maker::Corsair => corsair::Corsair::connect(kit?).map(|g| Box::new(g) as _),
        }
    }
}

pub trait Gear: Send {
    /// false: it's gone (its program was closed)
    fn send(&mut self, look: &Look) -> bool;
    /// what's plugged in, where they say
    fn what(&self) -> Vec<String> {
        vec![]
    }
    /// back to the lights it had
    fn release(&mut self);
}

/// Keys: the picture from a little above its middle down to the bottom edge, as if it ran on onto the desk.
/// (x, y: 0..1 across the keyboard, the row by the screen first)
pub(crate) fn key(x: f32, y: f32) -> Spot {
    Spot::new(0.03 + x * 0.94, 0.4 + y * 0.52, 0.075)
}
/// A mouse, right of the keyboard
pub(crate) fn mouse(x: f32, y: f32) -> Spot {
    Spot::new(0.8 + x * 0.16, 0.55 + y * 0.35, 0.12)
}
/// Round the edge of something flat, t: 0..1 from its top right corner, the way a clock goes
pub(crate) fn round(t: f32) -> Spot {
    let t = t.rem_euclid(1.) * 3.;
    // (mats have no lights along the top)
    let (x, y) = if t < 1. { (1., t) } else if t < 2. { (2. - t, 1.) } else { (0., 3. - t) };
    Spot::new(0.08 + x * 0.84, 0.3 + y * 0.62, 0.11)
}
/// Ears: 0 left, 1 right
pub(crate) fn ear(x: f32) -> Spot {
    Spot::new(0.12 + x * 0.76, 0.45, 0.2)
}
/// Something in the PC's case: near enough one colour, leaning to its side a little
pub(crate) fn case(x: f32, y: f32) -> Spot {
    Spot::new(0.3 + x * 0.4, 0.25 + y * 0.5, 0.22)
}
