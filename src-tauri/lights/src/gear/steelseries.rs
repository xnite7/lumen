//! SteelSeries GG (GameSense): https://github.com/SteelSeries/gamesense-sdk
use super::{key, mouse, round, Gear};
use crate::show::{Look, Spot};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const GAME: &str = "COUCH";
const ONE: [&str; 12] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];

pub struct SteelSeries {
    agent: ureq::Agent,
    base: String,
    /// (event, the keyboard's picture is in it, what its frame holds)
    events: Vec<(String, bool, Vec<(String, Spot)>)>,
    keys: Vec<Spot>,
    last: Vec<[u8; 3]>,
    at: Instant,
}

/// Things with so many zones: what each zone looks at. They don't say which thing it is, only how many zones.
fn zones(n: usize) -> Vec<Spot> {
    match n {
        1 => vec![mouse(0.5, 0.5)],
        // a headset's two ears, or a mouse's wheel and logo, or a mat's two halves
        2 => vec![Spot::new(0.25, 0.6, 0.2), Spot::new(0.75, 0.6, 0.2)],
        12 => (0..n).map(|i| round(i as f32 / 11.)).collect(),
        _ => (0..n).map(|i| key(i as f32 / (n - 1) as f32, 0.6)).collect(),
    }
}

impl SteelSeries {
    pub(super) fn address() -> Option<String> {
        if let Ok(a) = std::env::var("COUCH_GAMESENSE") {
            return Some(a);
        }
        let root = std::path::PathBuf::from(std::env::var_os("PROGRAMDATA")?).join("SteelSeries");
        let props = ["SteelSeries GG", "SteelSeries Engine 3"].iter().find_map(|d| std::fs::read_to_string(root.join(d).join("coreProps.json")).ok())?;
        serde_json::from_str::<Value>(&props).ok()?.get("address")?.as_str().map(|s| s.to_string())
    }

    pub fn connect() -> Option<SteelSeries> {
        let base = format!("http://{}", Self::address()?);
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_millis(600)).build();
        agent
            .post(&format!("{base}/game_metadata"))
            .send_json(json!({ "game": GAME, "game_display_name": "midnite couch", "developer": "midnite", "deinitialize_timer_length_ms": 10000 }))
            .ok()?;
        let handlers = |n: usize| -> Vec<Value> {
            (0..n).map(|i| json!({ "device-type": format!("rgb-{n}-zone"), "zone": ONE[i], "mode": "context-color", "context-frame-key": format!("z{n}-{}", i + 1) })).collect()
        };
        let frame = |n: usize| -> Vec<(String, Spot)> { zones(n).into_iter().enumerate().map(|(i, s)| (format!("z{n}-{}", i + 1), s)).collect() };
        let board = json!({ "device-type": "rgb-per-key-zones", "mode": "bitmap" });
        let bind = |event: &str, h: Vec<Value>| agent.post(&format!("{base}/bind_game_event")).send_json(json!({ "game": GAME, "event": event, "value_optional": true, "handlers": h })).is_ok();
        let known = [1, 2, 3, 5, 8, 12];
        let mut events = Vec::new();
        // all of it in one, so a frame is one message...
        let mut all = vec![board.clone()];
        known.iter().for_each(|n| all.extend(handlers(*n)));
        if bind("FILM", all) {
            events.push(("FILM".to_string(), true, known.iter().flat_map(|n| frame(*n)).collect()));
        } else {
            // ...or one by one, so a kind this GG doesn't know can't spoil the rest
            if bind("KEYS", vec![board]) {
                events.push(("KEYS".to_string(), true, vec![]));
            }
            for n in known {
                if bind(&format!("ZONES{n}"), handlers(n)) {
                    events.push((format!("ZONES{n}"), false, frame(n)));
                }
            }
        }
        // (newer kinds, not in their papers: if it takes them, good)
        for n in [4, 6, 9, 10] {
            if bind(&format!("ZONES{n}"), handlers(n)) {
                events.push((format!("ZONES{n}"), false, frame(n)));
            }
        }
        if events.is_empty() {
            return None;
        }
        let keys = (0..132).map(|i| key((i % 22) as f32 / 21., (i / 22) as f32 / 5.)).collect();
        Some(SteelSeries { agent, base, events, keys, last: vec![], at: Instant::now() })
    }
}

fn dict(c: [u8; 3]) -> Value {
    json!({ "red": c[0], "green": c[1], "blue": c[2] })
}

impl Gear for SteelSeries {
    fn send(&mut self, look: &Look) -> bool {
        let keys: Vec<[u8; 3]> = self.keys.iter().map(|s| look.at(s).rgb8()).collect();
        let mut now = keys.clone();
        let zones: Vec<Vec<[u8; 3]>> = self.events.iter().map(|e| e.2.iter().map(|(_, s)| look.at(s).rgb8()).collect()).collect();
        zones.iter().for_each(|z| now.extend(z));
        // nothing's changed: say so every few seconds, or it thinks we left
        if now == self.last && self.at.elapsed() < Duration::from_secs(4) {
            return true;
        }
        let mut here = false;
        for ((event, board, frame), z) in self.events.iter().zip(&zones) {
            let mut f = serde_json::Map::new();
            if *board {
                f.insert("bitmap".into(), json!(keys));
            }
            for ((k, _), c) in frame.iter().zip(z) {
                f.insert(k.clone(), dict(*c));
            }
            let sent = self.agent.post(&format!("{}/game_event", self.base)).send_json(json!({ "game": GAME, "event": event, "data": { "value": 1, "frame": f } }));
            // (a no is still somebody there)
            here |= !matches!(sent, Err(ureq::Error::Transport(_)));
        }
        // (not heard: the same again, next time)
        self.last = if here { now } else { vec![] };
        self.at = Instant::now();
        here
    }
    fn release(&mut self) {
        let _ = self.agent.post(&format!("{}/stop_game", self.base)).send_json(json!({ "game": GAME }));
    }
}
