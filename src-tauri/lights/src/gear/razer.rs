//! Razer Synapse (Chroma): https://assets.razerzone.com/dev_portal/REST/html/index.html
use super::{ear, key, mouse, round, Gear};
use crate::show::{Look, Spot};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

struct Part {
    name: &'static str,
    effect: &'static str,
    /// 1: a plain list
    rows: usize,
    spots: Vec<Spot>,
    last: Vec<u32>,
}

pub struct Razer {
    agent: ureq::Agent,
    uri: String,
    /// Chroma takes a moment after hello before it listens
    ready: Instant,
    beat: Instant,
    parts: Vec<Part>,
}

fn parts() -> Vec<Part> {
    let grid = |rows: usize, cols: usize, f: &dyn Fn(f32, f32) -> Spot| -> Vec<Spot> { (0..rows * cols).map(|i| f((i % cols) as f32 / (cols - 1) as f32, (i / cols) as f32 / (rows - 1) as f32)).collect() };
    let p = |name, effect, rows, spots| Part { name, effect, rows, spots, last: vec![] };
    vec![
        p("keyboard", "CHROMA_CUSTOM", 6, grid(6, 22, &key)),
        p("mouse", "CHROMA_CUSTOM2", 9, grid(9, 7, &mouse)),
        // fifteen, from the top right corner down, along the front, and up the left
        p("mousepad", "CHROMA_CUSTOM", 1, (0..15).map(|i| round(i as f32 / 14.)).collect()),
        p("headset", "CHROMA_CUSTOM", 1, [0., 1., 0., 1., 0.5].iter().map(|x| ear(*x)).collect()),
        // the little one for your left hand
        p("keypad", "CHROMA_CUSTOM", 4, grid(4, 5, &|x, y| key(x * 0.25, y))),
        // everything else that goes by Chroma (strips, lamps, other people's): left to right
        p("chromalink", "CHROMA_CUSTOM", 1, [0.5, 0.1, 0.37, 0.63, 0.9].iter().map(|x| Spot::new(*x, 0.45, 0.16)).collect()),
    ]
}

/// Where Synapse answers (COUCH_CHROMA: a pretend one)
pub fn door() -> String {
    std::env::var("COUCH_CHROMA").unwrap_or_else(|_| "http://localhost:54235/razer/chromasdk".into())
}

impl Razer {
    pub fn connect() -> Option<Razer> {
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_millis(600)).build();
        let v: Value = agent
            .post(&door())
            .send_json(json!({
                "title": "midnite couch",
                "description": "Your lights follow the film",
                "author": { "name": "midnite", "contact": "https://midnite.club" },
                "device_supported": ["keyboard", "mouse", "headset", "mousepad", "keypad", "chromalink"],
                "category": "application"
            }))
            .ok()?
            .into_json()
            .ok()?;
        let uri = v.get("uri")?.as_str()?.trim_end_matches('/').to_string();
        Some(Razer { agent, uri, ready: Instant::now() + Duration::from_millis(1200), beat: Instant::now(), parts: parts() })
    }
}

impl Gear for Razer {
    fn send(&mut self, look: &Look) -> bool {
        if Instant::now() < self.ready {
            return true;
        }
        // (it forgets us after fifteen quiet seconds)
        if self.beat.elapsed() > Duration::from_secs(4) {
            self.beat = Instant::now();
            if self.agent.put(&format!("{}/heartbeat", self.uri)).call().is_err() {
                return false;
            }
            self.parts.iter_mut().for_each(|p| p.last.clear());
        }
        let (mut here, mut asked) = (false, false);
        for p in &mut self.parts {
            // their colours are blue, green, red
            let now: Vec<u32> = p.spots.iter().map(|s| look.at(s).rgb8()).map(|[r, g, b]| (b as u32) << 16 | (g as u32) << 8 | r as u32).collect();
            if now == p.last {
                continue;
            }
            let param = if p.rows == 1 { json!(now) } else { json!(now.chunks(now.len() / p.rows).collect::<Vec<_>>()) };
            let sent = self.agent.put(&format!("{}/{}", self.uri, p.name)).send_json(json!({ "effect": p.effect, "param": param }));
            asked = true;
            let heard = !matches!(sent, Err(ureq::Error::Transport(_)));
            here |= heard;
            p.last = if heard { now } else { vec![] };
            if !heard {
                // (the rest would only wait just as long)
                break;
            }
        }
        here || !asked
    }
    fn release(&mut self) {
        let _ = self.agent.delete(&self.uri).call();
    }
}
