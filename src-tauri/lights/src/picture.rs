//! The film's picture, small: 48 x 27 dots of real light (linear, not screen values), black bars cut off.

pub const W: usize = 48;
pub const H: usize = 27;

#[derive(Clone)]
pub struct Picture {
    /// linear light, 0..1, row by row
    pub px: Vec<[f32; 3]>,
}

/// What looking at the screen came to.
pub enum Seen {
    Picture(Picture),
    /// nothing new since last time
    Same,
    /// something else is in front of the film, or couch is minimized
    Covered,
    /// it can't be read here
    Nothing,
}

/// A part of a picture, as shares of it: left, top, right, bottom
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub l: f32,
    pub t: f32,
    pub r: f32,
    pub b: f32,
}
impl Part {
    pub const ALL: Part = Part { l: 0., t: 0., r: 1., b: 1. };
}

/// screen value (0..255) to light
pub fn light(v: u8) -> f32 {
    static T: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        std::array::from_fn(|i| {
            let v = i as f32 / 255.;
            if v > 0.04045 {
                ((v + 0.055) / 1.055).powf(2.4)
            } else {
                v / 12.92
            }
        })
    })[v as usize]
}

/// half a float (an HDR screen's picture comes in these)
pub fn half(h: u16) -> f32 {
    let (s, e, m) = (h >> 15, (h >> 10 & 31) as i32, (h & 1023) as f32);
    let v = match e {
        0 => m * 2f32.powi(-24),
        31 => 0.,
        _ => (1. + m / 1024.) * 2f32.powi(e - 15),
    };
    if s == 1 {
        -v
    } else {
        v
    }
}

pub fn lum(c: [f32; 3]) -> f32 {
    c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722
}

impl Picture {
    /// Made from any bigger one: `at(x, y)` is a dot's light. Every dot counts once, in the one it falls into.
    pub fn of(w: usize, h: usize, part: Part, at: impl Fn(usize, usize) -> [f32; 3]) -> Option<Picture> {
        let (x0, x1) = ((part.l * w as f32).round() as usize, ((part.r * w as f32).round() as usize).min(w));
        let (y0, y1) = ((part.t * h as f32).round() as usize, ((part.b * h as f32).round() as usize).min(h));
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        let (pw, ph) = (x1 - x0, y1 - y0);
        let mut px = vec![[0f32; 3]; W * H];
        for y in 0..H {
            let (a, b) = (y0 + y * ph / H, (y0 + (y + 1) * ph / H).max(y0 + y * ph / H + 1).min(y1));
            for x in 0..W {
                let (c, d) = (x0 + x * pw / W, (x0 + (x + 1) * pw / W).max(x0 + x * pw / W + 1).min(x1));
                let mut s = [0f32; 3];
                for yy in a..b {
                    for xx in c..d {
                        let p = at(xx, yy);
                        for k in 0..3 {
                            s[k] += p[k];
                        }
                    }
                }
                let n = ((b - a) * (d - c)).max(1) as f32;
                px[y * W + x] = s.map(|v| v / n);
            }
        }
        Some(Picture { px })
    }

    /// From a screen's own dots (blue, green, red, nothing), `stride` bytes a row
    pub fn bgra(data: &[u8], w: usize, h: usize, stride: usize, part: Part) -> Option<Picture> {
        if w == 0 || h == 0 || data.len() < stride * (h - 1) + w * 4 {
            return None;
        }
        Self::of(w, h, part, |x, y| {
            let i = y * stride + x * 4;
            [light(data[i + 2]), light(data[i + 1]), light(data[i])]
        })
    }

    /// From an HDR screen's (16-bit floats, 1.0 = 80 nits). `white`: how bright plain white is set on that screen.
    /// What's brighter than white rolls off instead of being cut, so an explosion keeps its colour.
    pub fn hdr(data: &[u8], w: usize, h: usize, stride: usize, part: Part, white: f32) -> Option<Picture> {
        if w == 0 || h == 0 || data.len() < stride * (h - 1) + w * 8 {
            return None;
        }
        let f = |i: usize| half(u16::from_le_bytes([data[i], data[i + 1]])).max(0.) * 80. / white.max(80.);
        Self::of(w, h, part, |x, y| {
            let i = y * stride + x * 8;
            let c = [f(i), f(i + 2), f(i + 4)];
            let m = c[0].max(c[1]).max(c[2]);
            if m <= 0.6 {
                return c;
            }
            let to = 0.6 + 0.4 * (1. - (-(m - 0.6) / 0.9f32).exp());
            c.map(|v| v * to / m)
        })
    }
}

/// Black bars inside the film itself (a wide film in a 16:9 file). Believed once they've stood still for a while,
/// dropped the moment there's picture in them.
#[derive(Default)]
pub struct Bars {
    /// rows at the top and bottom, columns left and right
    now: [usize; 4],
    maybe: [usize; 4],
    seen: u32,
}

impl Bars {
    pub fn cut(&mut self, p: Picture) -> Picture {
        const DARK: f32 = 0.0016;
        let row = |y: usize| (0..W).all(|x| lum(p.px[y * W + x]) < DARK);
        let col = |x: usize| (0..H).all(|y| lum(p.px[y * W + x]) < DARK);
        let most = |n: usize, f: &dyn Fn(usize) -> bool| (0..n / 3).take_while(|i| f(*i)).count();
        let (t, b) = (most(H, &row), most(H, &|i| row(H - 1 - i)));
        let (l, r) = (most(W, &col), most(W, &|i| col(W - 1 - i)));
        // (a black picture says nothing about its edges)
        if t < H / 3 && l < W / 3 {
            // bars come in pairs
            let v = t.min(b);
            let s = l.min(r);
            let here = [v, v, s, s];
            for k in 0..4 {
                self.now[k] = self.now[k].min(here[k]);
            }
            if here == self.maybe {
                self.seen += 1;
                if self.seen > 24 {
                    self.now = here;
                }
            } else {
                (self.maybe, self.seen) = (here, 0);
            }
        }
        let [t, b, l, r] = self.now;
        if self.now == [0; 4] {
            return p;
        }
        // (one more off each side that has one: its edge is half bar, half picture)
        let e = |n: usize| if n > 0 { n + 1 } else { 0 };
        let part = Part { l: e(l) as f32 / W as f32, r: 1. - e(r) as f32 / W as f32, t: e(t) as f32 / H as f32, b: 1. - e(b) as f32 / H as f32 };
        Picture::of(W, H, part, |x, y| p.px[y * W + x]).unwrap_or(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn flat(c: [f32; 3]) -> Picture {
        Picture { px: vec![c; W * H] }
    }
    #[test]
    fn reads_a_screen() {
        // left half red, right half blue, 100 x 40 with a padded row
        let (w, h, stride) = (100, 40, 416);
        let mut d = vec![9u8; stride * h];
        for y in 0..h {
            for x in 0..w {
                let i = y * stride + x * 4;
                d[i..i + 4].copy_from_slice(if x < 50 { &[0, 0, 255, 0] } else { &[255, 0, 0, 0] });
            }
        }
        let p = Picture::bgra(&d, w, h, stride, Part::ALL).unwrap();
        assert_eq!(p.px[0], [1., 0., 0.]);
        assert_eq!(p.px[W - 1], [0., 0., 1.]);
        let right = Picture::bgra(&d, w, h, stride, Part { l: 0.5, ..Part::ALL }).unwrap();
        assert!(right.px.iter().all(|c| *c == [0., 0., 1.]));
        assert!(Picture::bgra(&d, w, h + 1, stride, Part::ALL).is_none());
        // smaller than what's made of it
        assert!(Picture::bgra(&d, 20, 10, stride, Part::ALL).is_some());
    }
    #[test]
    fn halves() {
        assert_eq!(half(0x3C00), 1.);
        assert_eq!(half(0x4000), 2.);
        assert_eq!(half(0xC000), -2.);
        assert_eq!(half(0), 0.);
        assert!((half(0x3555) - 0.3333).abs() < 1e-3);
    }
    #[test]
    fn hdr_keeps_its_colour() {
        // a fireball at 1000 nits on a screen whose white is 200
        let px: Vec<u8> = [12.5f32, 4., 1., 1.].iter().flat_map(|v| {
            let e = v.log2().floor() as i32;
            let m = ((v / 2f32.powi(e) - 1.) * 1024.) as u16;
            (((e + 15) as u16) << 10 | m).to_le_bytes()
        }).collect();
        let p = Picture::hdr(&px, 1, 1, 8, Part::ALL, 200.).unwrap().px[0];
        assert!(p[0] > 0.95 && p[0] <= 1. && (p[1] / p[0] - 0.32).abs() < 0.01, "{p:?}");
    }
    #[test]
    fn bars_go_and_come_back() {
        let mut b = Bars::default();
        let wide = || {
            let mut p = flat([0.3, 0.1, 0.05]);
            for y in (0..3).chain(H - 3..H) {
                for x in 0..W {
                    p.px[y * W + x] = [0.; 3];
                }
            }
            p
        };
        assert_eq!(b.cut(wide()).px[0], [0.; 3]);
        for _ in 0..30 {
            b.cut(wide());
        }
        assert!(lum(b.cut(wide()).px[0]) > 0.1);
        // a black moment changes nothing
        b.cut(flat([0.; 3]));
        assert!(lum(b.cut(wide()).px[0]) > 0.1);
        // the picture opens up (an IMAX scene): all of it counts at once
        let full = flat([0.2; 3]);
        b.cut(full.clone());
        assert_eq!(b.now, [0; 4]);
    }
}
