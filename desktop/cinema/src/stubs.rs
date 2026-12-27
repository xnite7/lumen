//! The board by the doors: the stub of every film you've seen in here, pinned up as you come out.
use crate::paint::{At, Fonts, Page, hex, pixmap};
use tiny_skia::{Color, Pixmap};

/// what's left of a ticket
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stub {
    pub title: String,
    /// "Sat 26 Dec"
    pub day: String,
    /// "Screen 2, C4"
    pub place: String,
    /// who was there with you, if anybody
    pub with: String,
}

/// one of them, torn down the side
fn stub(f: &Fonts, s: &Stub, seed: u64) -> Pixmap {
    let (w, h) = (330u32, 196u32);
    let mut g = Page::new(f, w, h, 1.);
    let mut r = fastrand::Rng::with_seed(seed);
    let edge: Vec<(f32, f32)> = (0..=22).map(|i| (300. + r.f32() * 9., 6. + i as f32 / 22. * 184.)).collect();
    let mut p = vec![(6., 6.)];
    p.extend(&edge);
    p.push((6., 190.));
    // (its shadow on the cork)
    for k in 0..3 {
        let o = 2. + k as f32 * 1.4;
        g.blob(&p.iter().map(|q| (q.0 + o * 0.6, q.1 + o)).collect::<Vec<_>>(), Color::from_rgba8(20, 8, 0, 44));
    }
    let paper = [0xdcc99a, 0xd8c08c, 0xe2d2a8, 0xd2bd92][r.usize(..4)];
    g.blob(&p, hex(paper));
    for _ in 0..420 {
        let c = if r.bool() { Color::from_rgba8(190, 166, 116, 60) } else { Color::from_rgba8(244, 230, 192, 60) };
        g.rect(8. + r.f32() * 286., 8. + r.f32() * 180., 1. + r.f32() * 5., 1., c);
    }
    let (red, ink) = (hex(0x8a1b1a), hex(0x1d1310));
    g.rect(16., 16., 272., 2.4, red);
    g.rect(16., 178., 272., 2.4, red);
    g.rect(16., 16., 2.4, 164., red);
    g.text("script", 30., "The Theatre", 30., 47., red, At::Left, 0.);
    let t = s.title.to_uppercase();
    let lines = if f.width("gothic", 44., &t, 0.) > 262. { f.wrap("gothic", 34., &t, 256.) } else { vec![t] };
    let size = if lines.len() > 1 { 34. } else { 50. };
    let mut y = if lines.len() > 1 { 82. } else { 98. };
    for l in lines.iter().take(2) {
        g.text("gothic", size, l, 30., y, ink, At::Left, 256.);
        y += 33.;
    }
    g.text("gothic", 23., &s.day, 30., 144., ink, At::Left, 256.);
    let last = if s.with.is_empty() { s.place.clone() } else { format!("{}, with {}", s.place, s.with) };
    g.text("gothic", 21., &last, 30., 168., ink, At::Left, 256.);
    g.px
}

/// The whole board. `cork`: bare, `light`: how much of the lamp over it gets to each part (one byte a dot)
pub fn board(f: &Fonts, cork: &Pixmap, light: &[u8], all: &[Stub]) -> Vec<u8> {
    let (w, h) = (cork.width(), cork.height());
    let mut paper = Page::new(f, w, h, 1.);
    const ACROSS: usize = 4;
    const DOWN: usize = 4;
    let (cw, ch) = ((w as f32 - 70.) / ACROSS as f32, (h as f32 - 50.) / DOWN as f32);
    // (the newest on top, and the first place they go is the top left)
    for (i, s) in all.iter().take(ACROSS * DOWN).enumerate().collect::<Vec<_>>().into_iter().rev() {
        let mut r = fastrand::Rng::with_seed(s.title.bytes().chain(s.day.bytes()).fold(7u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64)));
        let p = stub(f, s, r.u64(..));
        let (x, y) = (35. + cw * (0.5 + (i % ACROSS) as f32) + (r.f32() - 0.5) * 26., 25. + ch * (0.5 + (i / ACROSS) as f32) + (r.f32() - 0.5) * 18.);
        let turn = (r.f32() - 0.5) * 0.17;
        paper.sprite(&p, x, y, 0.93, turn, 1.);
        // a brass pin
        let (px, py) = (x + turn * 70. + (r.f32() - 0.5) * 30., y - 74.);
        paper.oval(px + 2.5, py + 4., 7., 6., Color::from_rgba8(10, 4, 0, 90));
        paper.oval(px, py, 6.6, 6.6, hex(0x8a6428));
        paper.oval(px - 0.8, py - 1., 5., 5., hex(0xd0a04c));
        paper.oval(px - 1.8, py - 2.2, 1.9, 1.7, hex(0xfff0c8));
    }
    if all.is_empty() {
        let n = Stub { title: "Your first".into(), day: "goes here".into(), place: "see a film, keep the stub".into(), with: String::new() };
        let p = stub(f, &n, 5);
        paper.sprite(&p, w as f32 / 2., h as f32 / 2. - 40., 0.95, -0.05, 1.);
    }
    // in the light of the lamp
    let mut o = cork.data().to_vec();
    for (i, (d, s)) in o.chunks_exact_mut(4).zip(paper.px.data().chunks_exact(4)).enumerate() {
        let a = s[3] as u32;
        if a > 0 {
            let l = light.get(i).copied().unwrap_or(150) as u32 * 11 / 10;
            for k in 0..3 {
                d[k] = ((s[k] as u32 * l.min(300) / 255) + d[k] as u32 * (255 - a) / 255).min(255) as u8;
            }
        }
        // (a warm lamp, and this board makes its own light: up a bit)
        for (v, k) in d.iter_mut().zip([1.52f32, 1.28, 1.02]) {
            *v = (*v as f32 * k).min(255.) as u8;
        }
        d[3] = 255;
    }
    crate::paint::flip(&o, w)
}

/// the bare board and its light, out of the pack
pub fn bare(p: &crate::pack::Pack) -> Option<(Pixmap, Vec<u8>)> {
    let m = image::load_from_memory(&p.get("x_cork").ok()?).ok()?.into_rgba8();
    let l = image::load_from_memory(&p.get("x_cork_light").ok()?).ok()?.into_luma8();
    Some((pixmap(m.width(), m.height(), m.as_raw())?, l.into_raw()))
}
