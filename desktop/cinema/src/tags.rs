//! Names over friends' heads, and what they say: handwriting on scraps of paper that turn to face you.
use crate::gpu::{self, Gl, Gpu, Kind, Prog, Tex};
use crate::paint::{At, Fonts, Page, hex};
use glam::{Mat4, Vec3};
use glow::HasContext;
use std::collections::HashMap;

const V: &str = "#version 300 es
precision highp float;layout(location=0)in vec3 position;uniform mat4 viewMatrix,projectionMatrix;uniform vec3 at;uniform vec2 size;uniform float roll;out vec2 v;
void main(){v=position.xy*.5+.5;vec2 p=position.xy*size*.5;float c=cos(roll),s=sin(roll);vec4 q=viewMatrix*vec4(at,1.);q.xy+=mat2(c,s,-s,c)*p;gl_Position=projectionMatrix*q;}";
const F: &str = "#version 300 es
precision highp float;in vec2 v;out vec4 o;uniform sampler2D map;uniform float a,l;void main(){vec4 c=texture(map,v);o=vec4(c.rgb*vec3(1.,.86,.62)*l,c.a)*a;}";

struct Scrap {
    tex: Tex,
    /// how big it is, in metres
    size: (f32, f32),
    used: u32,
}

pub struct Tags {
    prog: Prog,
    quad: glow::VertexArray,
    all: HashMap<(String, bool), Scrap>,
    n: u32,
}

/// Somebody's name, or what they've said
pub struct Tag {
    pub text: String,
    pub said: bool,
    pub at: Vec3,
    pub show: f32,
    /// how lit it is
    pub light: f32,
}

/// a scrap of paper with this on it. (Torn by hand: no two edges the same)
pub fn scrap(fonts: &Fonts, text: &str, said: bool) -> Page {
    // (a name that can't be written by this hand)
    let text = if fonts.width("hand", 60., text, 0.) < 12. { if said { "..." } else { "a friend" } } else { text };
    let size = if said { 66. } else { 76. };
    let lines = if said { fonts.wrap("hand", size, text, 520.) } else { vec![text.to_string()] };
    let lines: Vec<String> = lines.into_iter().take(4).collect();
    let wide = lines.iter().map(|l| fonts.width("hand", size, l, 0.)).fold(60f32, f32::max).min(560.);
    let (pw, step) = (wide + 64., size * 0.94);
    let ph = step * lines.len() as f32 + 40.;
    let (w, h) = (pw + 20., ph + 20.);
    let mut g = Page::new(fonts, (w * 1.5) as u32, (h * 1.5) as u32, 1.5);
    let mut r = fastrand::Rng::with_seed(text.bytes().map(u64::from).sum::<u64>() + said as u64);
    let mut edge = |v: f32| v + r.f32() * 5. - 2.5;
    let mut pts = vec![];
    for i in 0..9 { pts.push((edge(10. + pw * i as f32 / 9.), edge(11.))) }
    for i in 0..4 { pts.push((edge(9. + pw), edge(10. + ph * i as f32 / 4.))) }
    for i in 0..9 { pts.push((edge(10. + pw * (1. - i as f32 / 9.)), edge(9. + ph))) }
    for i in 0..4 { pts.push((edge(11.), edge(10. + ph * (1. - i as f32 / 4.)))) }
    let low: Vec<_> = pts.iter().map(|p| (p.0 + 1.5, p.1 + 4.)).collect();
    g.blob(&low, tiny_skia::Color::from_rgba8(12, 8, 6, 120));
    g.blob(&pts, hex(if said { 0xf6efdd } else { 0xe9d9b4 }));
    for (i, l) in lines.iter().enumerate() {
        g.text("hand", size, l, 10. + pw / 2., 10. + 20. + step * (i as f32 + 0.76), hex(0x1c1410), At::Mid, pw - 40.);
    }
    g
}

impl Tags {
    pub fn new(g: &Gpu, quad: glow::VertexArray) -> Result<Self, String> {
        Ok(Self { prog: gpu::prog(g, V, F)?, quad, all: HashMap::new(), n: 0 })
    }
    /// made ready before the frame's begun (painting one makes a new picture)
    pub fn ready(&mut self, g: &Gpu, fonts: &Fonts, tags: &[Tag]) {
        self.n += 1;
        for t in tags {
            let k = (t.text.clone(), t.said);
            let n = self.n;
            self.all.entry(k).or_insert_with(|| {
                let p = scrap(fonts, &t.text, t.said);
                let (w, h) = (p.px.width(), p.px.height());
                let tex = gpu::picture(g, &p.pixels(), w, h, Kind::Color, false, true);
                Scrap { tex, size: (w as f32 / 1.5 * 0.00125, h as f32 / 1.5 * 0.00125), used: n }
            }).used = n;
        }
        // (what hasn't been up for a while goes)
        let old: Vec<_> = self.all.iter().filter(|s| self.n - s.1.used > 900).map(|s| s.0.clone()).collect();
        for k in old {
            if let Some(s) = self.all.remove(&k) {
                unsafe { g.gl.delete_texture(s.tex.id) };
            }
        }
    }
    /// (blending's on, nothing's written to depth)
    pub fn draw(&self, gl: &Gl, view: Mat4, proj: Mat4, eye: Vec3, tags: &[Tag]) {
        let p = &self.prog;
        p.on(gl);
        p.set(gl, "viewMatrix", &view.to_cols_array());
        p.set(gl, "projectionMatrix", &proj.to_cols_array());
        unsafe { gl.bind_vertex_array(Some(self.quad)) };
        let mut far: Vec<&Tag> = tags.iter().filter(|t| t.show > 0.01).collect();
        far.sort_by(|a, b| b.at.distance(eye).total_cmp(&a.at.distance(eye)));
        for t in far {
            let Some(s) = self.all.get(&(t.text.clone(), t.said)) else { continue };
            // it doesn't shrink as fast as they do: you can still read it from the far end of the hall
            let k = 0.80 + 0.16 * (t.at.distance(eye) - 1.2).clamp(0., 9.);
            let (w, h) = (s.size.0 * k, s.size.1 * k);
            p.set(gl, "at", &(t.at + Vec3::Y * h * 0.5).to_array());
            p.set(gl, "size", &[w, h]);
            p.set(gl, "roll", &[if t.text.len() % 2 == 0 { 0.028 } else { -0.022 }]);
            p.set(gl, "a", &[t.show]);
            p.set(gl, "l", &[t.light]);
            p.tex(gl, "map", Some(s.tex.id));
            unsafe { gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4) };
        }
    }
}
