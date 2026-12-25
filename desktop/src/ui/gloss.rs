//! The light on a picture you come up to: the reflection a glossy fridge magnet has. A print under clear resin,
//! which starts a little way in from the edge: a window across the room shows in it as a wide, see-through band
//! with a clean outer side that thins out towards the middle, and faintly on the flat of it. It comes in at the
//! top left and drifts, slowly, round to the top right.
//!
//! GPUI can't draw that itself, so the frames are worked out here, once for each size, away from the drawing thread.
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use gpui::{canvas, div, prelude::*, px, Div, RenderImage};

use super::spring;

/// places the light is drawn at, between its two ends (two neighbours are shown at once, so it never steps)
const STEPS: usize = 24;
type Frames = Arc<OnceLock<Arc<Vec<Arc<RenderImage>>>>>;

thread_local! {
    static MADE: RefCell<HashMap<(u16, u16, u16), Frames>> = RefCell::new(HashMap::new());
}

/// How far the light has come in, and how far along it is (0 the top left, 1 the top right), for the thing `key`.
/// Two slow springs one behind the other: it sets off gently and arrives gently.
pub fn light(key: &str, over: bool) -> (f32, f32) {
    let on = if over { 1. } else { 0. };
    let a = spring::to(&format!("{key}~g1"), on, 1.05, 1.);
    let at = spring::to(&format!("{key}~g2"), a, 1.05, 1.);
    let seen = spring::to(&format!("{key}~g3"), on, if over { 0.8 } else { 1.0 }, 1.);
    (spring::cl(seen), spring::cl(at))
}

/// The reflection on the picture this is laid over, whose corners are `r`. Goes last on it. `over`: the pointer's on it.
pub fn on(key: &str, over: bool, r: f32) -> Option<Div> {
    let (seen, at) = light(key, over);
    if seen < 0.004 {
        return None;
    }
    let x = at * (STEPS - 1) as f32;
    let i = (x as usize).min(STEPS - 2);
    let f = x - i as f32;
    let one = |k: usize, a: f32| {
        div().absolute().top_0().left_0().size_full().opacity(a).child(
            canvas(
                |_, _, _| (),
                move |b, _, window, _| {
                    let Some(fr) = frames(f32::from(b.size.width), f32::from(b.size.height), r) else { return spring::more() };
                    let _ = window.paint_image(b, b, gpui::Corners::all(px(0.)), fr[k].clone(), 0, false);
                },
            )
            .size_full(),
        )
    };
    Some(div().absolute().top_0().left_0().size_full().child(one(i, seen * (1. - f))).when(f > 0.01, |d| d.child(one(i + 1, seen * f))))
}

/// The light at every place it stops, for one size (None while they're being worked out).
fn frames(w: f32, h: f32, r: f32) -> Option<Arc<Vec<Arc<RenderImage>>>> {
    // (a card as wide as the window doesn't get new ones for every pixel it's dragged)
    let by = |x: f32| if x > 420. { ((x / 24.).round() * 24.) as u16 } else { x.round() as u16 };
    let size = (by(w), by(h), r.round() as u16);
    MADE.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() > 24 && !m.contains_key(&size) {
            m.clear();
        }
        m.entry(size)
            .or_insert_with(|| {
                let f: Frames = Default::default();
                let g = f.clone();
                std::thread::spawn(move || {
                    let _ = g.set(Arc::new(make(size.0 as f32, size.1 as f32, size.2 as f32)));
                });
                f
            })
            .get()
            .cloned()
    })
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let u = ((x - a) / (b - a)).clamp(0., 1.);
    u * u * (3. - 2. * u)
}

/// one reflection: how white each point is (0 to 1), `at` of the way from the top left to the top right
pub fn pane(w: f32, h: f32, r: f32, at: f32, x: f32, y: f32) -> f32 {
    let short = w.min(h);
    // the clear print starts this far in, and the light on it is this wide
    let inset = (short * 0.034).clamp(4., 8.);
    let wide = (short * 0.21).clamp(12., 44.);
    // how deep inside the sides this is (corners rounder further in, as the resin sits), and which way is out
    let r = (r + inset * 0.6).max(short * 0.10).min(short / 2.);
    let (cx, cy) = (x - w / 2., y - h / 2.);
    let (qx, qy) = (cx.abs() - (w / 2. - r), cy.abs() - (h / 2. - r));
    let (ox, oy) = (qx.max(0.), qy.max(0.));
    let len = (ox * ox + oy * oy).sqrt();
    let deep = r - len - qx.max(qy).min(0.) - inset;
    // the window, up and across the room: from over the left shoulder to over the right one
    let (ax, ay) = (w * (0.10 + 0.80 * at), h * (0.10 - 0.05 * (at * std::f32::consts::PI).sin()));
    let (dx, dy) = ((x - ax) / (w * 0.92), (y - ay) / (h * 0.66).min(w * 1.05));
    let d = (dx * dx + dy * dy).sqrt();
    let near = 1. - smooth(0., 1., d);
    // the band: a clean outer edge, and it thins out towards the middle
    let t = (deep / wide).clamp(0., 1.);
    let band = smooth(-0.7, 0.9, deep) * (1. - t) * (1. - t) * (0.55 + 0.45 * (1. - t));
    // and the same window in the flat of it, barely there
    let flat = smooth(-0.7, 0.9, deep) * near * near;
    0.62 * band * near + 0.10 * flat
}

fn make(w: f32, h: f32, r: f32) -> Vec<Arc<RenderImage>> {
    // (soft but for its outer edge: a little under full size is plenty, and big cards less still)
    let k = if w.max(h) > 420. { 0.5 } else { 0.8 };
    let (pw, ph) = ((w * k).ceil().max(2.) as u32, (h * k).ceil().max(2.) as u32);
    (0..STEPS)
        .map(|s| {
            let at = s as f32 / (STEPS - 1) as f32;
            let mut b = image::RgbaImage::new(pw, ph);
            for (i, p) in b.pixels_mut().enumerate() {
                let (x, y) = ((i as u32 % pw) as f32 + 0.5, (i as u32 / pw) as f32 + 0.5);
                let a = pane(w, h, r, at, x * w / pw as f32, y * h / ph as f32);
                // (a grain finer than one step of the screen, so the slow parts don't band)
                let n = ((x * 0.7548777 + y * 0.5698403 + s as f32 * 0.618).fract() - 0.5) * 0.9;
                *p = image::Rgba([255, 255, 255, (a * 255. + n).clamp(0., 255.) as u8]);
            }
            Arc::new(RenderImage::new(vec![image::Frame::new(b)]))
        })
        .collect()
}
