//! The tree in the lobby, for as long as it's Christmas: felt and wool, like everyone else in there.
use crate::doll::{BONES, Cloth, Guest, Wear};
use glam::{Mat4, Vec3, vec3};
use std::sync::Arc;

/// where it stands, how far round it you can't walk
pub const AT: Vec3 = vec3(4.50, 0., -4.72);
pub const ROUND: f32 = 0.46;

pub struct Tree {
    wear: Arc<Wear>,
    lamps: Vec<Vec3>,
}

impl Tree {
    /// (an older pack hasn't got one)
    pub fn new(p: &crate::pack::Pack) -> Option<Self> {
        let v: serde_json::Value = serde_json::from_slice(&p.get("x_tree_info").ok()?).ok()?;
        let lamps = v["lamps"].as_array()?.iter().map(|l| Vec3::from_array([0, 1, 2].map(|k| l[k].as_f64().unwrap_or(0.) as f32))).collect();
        let c = |h: &str, k: Cloth| (k, crate::doll::hex(h));
        let of = [
            ("pot", c("8f1f1c", Cloth::Felt)), ("cream", c("efe4cc", Cloth::Knit)), ("bark", c("5a3a22", Cloth::Cord)), ("tree", c("2c5a36", Cloth::Felt)), ("wool", c("f0e6cf", Cloth::Wool)), ("red", c("b01f1c", Cloth::Shiny)),
            ("gold", c("d9a441", Cloth::Shiny)), ("cream2", c("efe0c2", Cloth::Shiny)), ("bulb", c("fff0c8", Cloth::Plain)), ("gold2", c("f6c65c", Cloth::Felt)), ("paper", c("c79a62", Cloth::Cotton)), ("red2", c("a3241f", Cloth::Rib)), ("paper2", c("3f6b57", Cloth::Cotton)),
        ];
        let wear = Wear { picks: [("tree".to_string(), "tree".to_string())].into(), empty: true, of: of.into_iter().map(|(k, v)| (format!("tree.{k}"), v)).collect(), ..Default::default() };
        Some(Self { wear: Arc::new(wear), lamps })
    }
    pub fn guest(&self) -> Guest {
        Guest { bones: [Mat4::from_translation(AT); BONES], at: AT, sway: [Vec3::ZERO; 2], mouth: [0.; 4], wear: self.wear.clone(), floor: 0., seen: 0, near: false }
    }
    /// its lamps, each coming and going in its own time: where, how big, how bright
    pub fn sparks(&self, t: f32, eye: Vec3) -> Vec<(Vec3, f32, f32)> {
        self.lamps.iter().enumerate().map(|(i, l)| {
            let at = AT + *l;
            let f = i as f32;
            // (three strings of them, one after another, slowly)
            let wave = 0.5 + 0.5 * (t * 0.9 + (i % 3) as f32 * 2.094).sin();
            let own = 0.85 + 0.15 * (t * (2.1 + (f * 0.37).fract()) + f * 1.7).sin();
            (at + (eye - at).normalize_or_zero() * 0.045, 0.40, (0.55 + 1.65 * wave) * own)
        }).chain([(AT + Vec3::Y * 1.715 + (eye - AT - Vec3::Y * 1.715).normalize_or_zero() * 0.07, 0.95, 1.1 + 0.12 * (t * 1.3).sin())]).collect()
    }
}
