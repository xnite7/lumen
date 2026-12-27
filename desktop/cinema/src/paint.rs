//! Drawing flat things: the ticket machine's screen, the chalkboard, posters, tickets.
use std::collections::HashMap;
use std::sync::Arc;
use tiny_skia::{Color, FillRule, FilterQuality, Mask, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke, Transform};
use ttf_parser::{Face, OutlineBuilder};

#[derive(Clone)]
pub struct Fonts(Arc<HashMap<String, Vec<u8>>>);

#[derive(Clone, Copy, PartialEq)]
pub enum At {
    Left,
    Mid,
    Right,
}

struct Pen(PathBuilder, f32, f32, f32);
impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(self.1 + x * self.3, self.2 - y * self.3);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(self.1 + x * self.3, self.2 - y * self.3);
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.0.quad_to(self.1 + a * self.3, self.2 - b * self.3, self.1 + x * self.3, self.2 - y * self.3);
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.0.cubic_to(self.1 + a * self.3, self.2 - b * self.3, self.1 + c * self.3, self.2 - d * self.3, self.1 + x * self.3, self.2 - y * self.3);
    }
    fn close(&mut self) {
        self.0.close();
    }
}

impl Fonts {
    pub fn new(p: &crate::pack::Pack) -> Result<Self, String> {
        let mut m = HashMap::new();
        for n in ["gothic", "script", "chalk", "scrawl", "anton", "alfa", "bowlby", "ultra", "chon", "hand", "inter", "interb"] {
            let b = p.get(&format!("font_{n}"))?;
            Face::parse(&b, 0).map_err(|e| format!("{n}: {e}"))?;
            m.insert(n.to_string(), b);
        }
        Ok(Self(Arc::new(m)))
    }
    fn face(&self, n: &str) -> Face<'_> {
        Face::parse(self.0.get(n).unwrap_or_else(|| &self.0["gothic"]), 0).unwrap()
    }
    pub fn width(&self, font: &str, size: f32, s: &str, track: f32) -> f32 {
        let f = self.face(font);
        let k = size / f.units_per_em() as f32;
        s.chars().filter_map(|c| f.glyph_index(c)).map(|g| f.glyph_hor_advance(g).unwrap_or(0) as f32 * k + track).sum()
    }
    /// the largest size up to `size` that fits `max` wide
    pub fn fit(&self, font: &str, size: f32, s: &str, track: f32, max: f32) -> f32 {
        let w = self.width(font, size, s, track);
        if w > max { size * max / w } else { size }
    }
    pub fn wrap(&self, font: &str, size: f32, s: &str, max: f32) -> Vec<String> {
        let (mut o, mut l) = (vec![], String::new());
        for w in s.split_whitespace() {
            let n = if l.is_empty() { w.to_string() } else { format!("{l} {w}") };
            if !l.is_empty() && self.width(font, size, &n, 0.) > max {
                o.push(std::mem::replace(&mut l, w.to_string()));
            } else {
                l = n;
            }
        }
        o.push(l);
        o
    }
    /// letters as one shape, starting at x on the line y
    pub fn shape(&self, font: &str, size: f32, s: &str, x: f32, y: f32, track: f32) -> Option<tiny_skia::Path> {
        let f = self.face(font);
        let k = size / f.units_per_em() as f32;
        let mut p = Pen(PathBuilder::new(), x, y, k);
        for c in s.chars() {
            let Some(g) = f.glyph_index(c) else { continue };
            f.outline_glyph(g, &mut p);
            p.1 += f.glyph_hor_advance(g).unwrap_or(0) as f32 * k + track;
        }
        p.0.finish()
    }
}

pub fn hex(h: u32) -> Color {
    Color::from_rgba8((h >> 16) as u8, (h >> 8) as u8, h as u8, 255)
}

/// A page to draw on, in its own units (`scale` pixels to one)
pub struct Page {
    pub px: Pixmap,
    pub fonts: Fonts,
    t: Transform,
}

impl Page {
    pub fn new(fonts: &Fonts, w: u32, h: u32, scale: f32) -> Self {
        Self { px: Pixmap::new(w, h).unwrap(), fonts: fonts.clone(), t: Transform::from_scale(scale, scale) }
    }
    fn ink(c: Color) -> Paint<'static> {
        let mut p = Paint::default();
        p.set_color(c);
        p.anti_alias = true;
        p
    }
    pub fn clear(&mut self, c: u32) {
        self.px.fill(hex(c));
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        if let Some(r) = Rect::from_xywh(x, y, w, h) {
            self.px.fill_rect(r, &Self::ink(c), self.t, None);
        }
    }
    pub fn round(&mut self, x: f32, y: f32, w: f32, h: f32, top: f32, bottom: f32, c: Color) {
        let mut b = PathBuilder::new();
        b.move_to(x + top, y);
        b.line_to(x + w - top, y);
        b.quad_to(x + w, y, x + w, y + top);
        b.line_to(x + w, y + h - bottom);
        b.quad_to(x + w, y + h, x + w - bottom, y + h);
        b.line_to(x + bottom, y + h);
        b.quad_to(x, y + h, x, y + h - bottom);
        b.line_to(x, y + top);
        b.quad_to(x, y, x + top, y);
        b.close();
        if let Some(p) = b.finish() {
            self.px.fill_path(&p, &Self::ink(c), FillRule::Winding, self.t, None);
        }
    }
    /// any shape, corner to corner
    pub fn blob(&mut self, pts: &[(f32, f32)], c: Color) {
        let mut b = PathBuilder::new();
        for (i, p) in pts.iter().enumerate() {
            if i == 0 { b.move_to(p.0, p.1) } else { b.line_to(p.0, p.1) }
        }
        b.close();
        if let Some(p) = b.finish() {
            self.px.fill_path(&p, &Self::ink(c), FillRule::Winding, self.t, None);
        }
    }
    pub fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, line: f32, c: Color) {
        if let Some(r) = Rect::from_xywh(x, y, w, h) {
            self.px.stroke_path(&PathBuilder::from_rect(r), &Self::ink(c), &Stroke { width: line, ..Default::default() }, self.t, None);
        }
    }
    pub fn curve(&mut self, p: [(f32, f32); 3], line: f32, c: Color) {
        let mut b = PathBuilder::new();
        b.move_to(p[0].0, p[0].1);
        b.quad_to(p[1].0, p[1].1, p[2].0, p[2].1);
        if let Some(q) = b.finish() {
            self.px.stroke_path(&q, &Self::ink(c), &Stroke { width: line, ..Default::default() }, self.t, None);
        }
    }
    pub fn dash(&mut self, a: (f32, f32), b: (f32, f32), line: f32, dash: f32, c: Color) {
        let mut p = PathBuilder::new();
        p.move_to(a.0, a.1);
        p.line_to(b.0, b.1);
        if let Some(q) = p.finish() {
            self.px.stroke_path(&q, &Self::ink(c), &Stroke { width: line, dash: tiny_skia::StrokeDash::new(vec![dash, dash], 0.), ..Default::default() }, self.t, None);
        }
    }
    /// Writing. Shrinks to fit `max` (0: as big as asked). Returns where it starts and ends.
    pub fn text(&mut self, font: &str, size: f32, s: &str, x: f32, y: f32, c: Color, at: At, max: f32) -> (f32, f32) {
        self.text_t(font, size, s, x, y, c, at, max, 0.)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn text_t(&mut self, font: &str, size: f32, s: &str, x: f32, y: f32, c: Color, at: At, max: f32, track: f32) -> (f32, f32) {
        let size = if max > 0. { self.fonts.fit(font, size, s, track, max) } else { size };
        let w = self.fonts.width(font, size, s, track);
        let x = match at {
            At::Left => x,
            At::Mid => x - w / 2.,
            At::Right => x - w,
        };
        if let Some(p) = self.fonts.shape(font, size, s, x, y, track) {
            self.px.fill_path(&p, &Self::ink(c), FillRule::Winding, self.t, None);
        }
        (x, x + w)
    }
    /// writing turned on its side, reading up
    pub fn text_up(&mut self, font: &str, size: f32, s: &str, x: f32, y: f32, c: Color) {
        let w = self.fonts.width(font, size, s, 0.);
        if let Some(p) = self.fonts.shape(font, size, s, -w / 2., 0., 0.) {
            self.px.fill_path(&p, &Self::ink(c), FillRule::Winding, self.t.pre_concat(Transform::from_rotate_at(-90., 0., 0.).post_translate(x, y)), None);
        }
    }
    /// letters pulled to fill a box, like wood type
    #[allow(clippy::too_many_arguments)]
    pub fn stretch(&mut self, font: &str, s: &str, x: f32, y: f32, w: f32, h: f32, c: Color) {
        let Some(p) = self.fonts.shape(font, 300., s, 0., 0., 0.) else { return };
        let b = p.bounds();
        let t = Transform::from_translate(-b.left(), -b.top()).post_scale(w / b.width().max(1.), h / b.height().max(1.)).post_translate(x, y);
        self.px.fill_path(&p, &Self::ink(c), FillRule::Winding, self.t.pre_concat(t), None);
    }
    /// a picture filling a box, middle first
    pub fn cover(&mut self, im: &Pixmap, x: f32, y: f32, w: f32, h: f32) {
        let k = (w / im.width() as f32).max(h / im.height() as f32);
        let (iw, ih) = (im.width() as f32 * k, im.height() as f32 * k);
        let t = self.t.pre_concat(Transform::from_scale(k, k).post_translate(x - (iw - w) / 2., y - (ih - h) / 2.));
        let mut m = Mask::new(self.px.width(), self.px.height()).unwrap();
        if let Some(r) = Rect::from_xywh(x, y, w, h) {
            m.fill_path(&PathBuilder::from_rect(r), FillRule::Winding, false, self.t);
        }
        self.px.draw_pixmap(0, 0, im.as_ref(), &PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() }, t, Some(&m));
    }
    /// the same with round corners
    pub fn cover_round(&mut self, im: &Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32) {
        // (drawn small first, so a big poster doesn't go gritty)
        let s = self.t.sx;
        let (pw, ph) = ((w * s).round().max(1.) as u32, (h * s).round().max(1.) as u32);
        let k = (pw as f32 / im.width() as f32).max(ph as f32 / im.height() as f32);
        let mut c = Pixmap::new(pw, ph).unwrap();
        let src;
        let im = if k < 0.6 {
            let b = image::RgbaImage::from_raw(im.width(), im.height(), im.data().to_vec()).unwrap();
            let b = image::imageops::thumbnail(&b, (im.width() as f32 * k).ceil() as u32, (im.height() as f32 * k).ceil() as u32);
            src = pixmap(b.width(), b.height(), b.as_raw()).unwrap();
            &src
        } else {
            im
        };
        let k = (pw as f32 / im.width() as f32).max(ph as f32 / im.height() as f32);
        let t = Transform::from_scale(k, k).post_translate((pw as f32 - im.width() as f32 * k) / 2., (ph as f32 - im.height() as f32 * k) / 2.);
        c.draw_pixmap(0, 0, im.as_ref(), &PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() }, t, None);
        let mut p = Paint { anti_alias: true, ..Default::default() };
        p.shader = tiny_skia::Pattern::new(c.as_ref(), tiny_skia::SpreadMode::Pad, FilterQuality::Bilinear, 1., Transform::from_scale(1. / s, 1. / s).post_translate(x, y));
        let mut b = PathBuilder::new();
        b.move_to(x + r, y);
        b.line_to(x + w - r, y);
        b.quad_to(x + w, y, x + w, y + r);
        b.line_to(x + w, y + h - r);
        b.quad_to(x + w, y + h, x + w - r, y + h);
        b.line_to(x + r, y + h);
        b.quad_to(x, y + h, x, y + h - r);
        b.line_to(x, y + r);
        b.quad_to(x, y, x + r, y);
        b.close();
        if let Some(q) = b.finish() {
            self.px.fill_path(&q, &p, FillRule::Winding, self.t, None);
        }
    }
    pub fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32, c: Color) {
        if let Some(p) = Rect::from_xywh(x - rx, y - ry, rx * 2., ry * 2.).and_then(PathBuilder::from_oval) {
            self.px.fill_path(&p, &Self::ink(c), FillRule::Winding, self.t, None);
        }
    }
    /// a little picture, its middle here, this big and turned this much
    pub fn sprite(&mut self, im: &Pixmap, x: f32, y: f32, k: f32, turn: f32, alpha: f32) {
        let (w, h) = (im.width() as f32, im.height() as f32);
        let t = self.t.pre_concat(Transform::from_translate(-w / 2., -h / 2.).post_scale(k, k).post_concat(Transform::from_rotate(turn.to_degrees())).post_translate(x, y));
        self.px.draw_pixmap(0, 0, im.as_ref(), &PixmapPaint { opacity: alpha.clamp(0., 1.), quality: FilterQuality::Bilinear, ..Default::default() }, t, None);
    }
    /// everything as it is on another page of the same size
    pub fn copy(&mut self, from: &Page) {
        self.px.data_mut().copy_from_slice(from.px.data());
    }
    /// for the graphics card: bottom row first
    pub fn pixels(&self) -> Vec<u8> {
        flip(self.px.data(), self.px.width())
    }
}

pub fn flip(d: &[u8], w: u32) -> Vec<u8> {
    let mut o = Vec::with_capacity(d.len());
    for r in d.chunks_exact(w as usize * 4).rev() {
        o.extend_from_slice(r);
    }
    o
}

pub fn pixmap(w: u32, h: u32, rgba: &[u8]) -> Option<Pixmap> {
    let mut p = Pixmap::new(w, h)?;
    if rgba.len() != p.data().len() {
        return None;
    }
    p.data_mut().copy_from_slice(rgba);
    for q in p.data_mut().chunks_exact_mut(4) {
        q[3] = 255;
    }
    Some(p)
}
