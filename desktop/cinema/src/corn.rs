//! Popcorn, and the tub it comes in. Every kernel is a burst: a few fat lobes round a scrap of hull.
use crate::doll::Light;
use crate::gpu::{self, Gl, Gpu, Kind, Prog, Tex};
use crate::paint::{At, Fonts, Page, hex};
use glam::{EulerRot, Mat4, Quat, Vec3, vec3};
use glow::HasContext;
use std::collections::HashMap;
use std::f32::consts::TAU;

const V: &str = "#version 300 es
precision highp float;in vec3 position;in vec3 normal;in vec2 uv;in mat4 instanceMatrix;in vec3 instanceColor;
uniform mat4 viewMatrix,projectionMatrix,modelMatrix;out vec3 vP,vN,vC;out vec2 vA;
void main(){mat4 m=modelMatrix*instanceMatrix;vec4 p=m*vec4(position,1.);vP=p.xyz;vN=mat3(m)*normal;vC=instanceColor;vA=uv;gl_Position=projectionMatrix*viewMatrix*p;}";
// (how tucked in, how much hull) come with each corner; (how buried, how buttery, how well done) with each kernel
const F: &str = "#version 300 es
precision highp float;in vec3 vP,vN,vC;in vec2 vA;out vec4 o;uniform vec3 sh[9],key,lamp,cameraPosition;
vec3 E(vec3 n){float x=n.x,y=n.y,z=n.z;return max(sh[0]+sh[1]*x+sh[2]*y+sh[3]*z+sh[4]*(x*y)+sh[5]*(y*z)+sh[6]*(3.*y*y-1.)+sh[7]*(x*z)+sh[8]*(x*x-z*z),vec3(0.));}
float h(vec3 p){p=fract(p*.1031);p+=dot(p,p.zyx+31.32);return fract((p.x+p.y)*p.z);}
float n3(vec3 p){vec3 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(mix(h(i),h(i+vec3(1,0,0)),f.x),mix(h(i+vec3(0,1,0)),h(i+vec3(1,1,0)),f.x),f.y),mix(mix(h(i+vec3(0,0,1)),h(i+vec3(1,0,1)),f.x),mix(h(i+vec3(0,1,1)),h(i+vec3(1,1,1)),f.x),f.y),f.z);}
void main(){vec3 N=normalize(vN),L=normalize(cameraPosition-vP);if(dot(N,L)<0.)N=-N;
float g=n3(vP*900.)*.6+n3(vP*2100.)*.4;N=normalize(N+(vec3(n3(vP*1300.),n3(vP*1300.+7.),n3(vP*1300.+13.))-.5)*.30);
float deep=vA.x,hull=vA.y;
vec3 a=mix(vec3(.93,.80,.49),vec3(.93,.60,.13),clamp(vC.y*(.40+1.1*deep)+(g-.5)*.34,0.,1.));
a=mix(a,vec3(.97,.90,.70),(1.-deep)*(1.-vC.y)*.62);
a=mix(a,vec3(.30,.115,.028),smoothstep(.35,.75,hull));a*=mix(1.,.70,vC.z*deep);
// (they shade each other: what faces down sees nothing but more popcorn)
float ao=mix(1.,.30,deep)*mix(1.,.26,vC.x)*mix(.34,1.,smoothstep(-.70,.50,N.y));
vec3 e=mix(E(N),E(vec3(0.,1.,0.)),.22)*ao;
float w=clamp(dot(N,key)*.72+.28,0.,1.);e+=lamp*(w*w-max(dot(N,key),0.))*.35*ao;
// light gets into the thin edges and comes out warmer
float nv=clamp(dot(N,L),0.,1.);vec3 c=a*e;c+=vec3(1.,.74,.40)*a*E(-N)*.30*pow(1.-nv,1.6)*(1.-hull);
vec3 H=normalize(L+key);float s=pow(max(dot(N,H),0.),46.);c+=lamp*s*(.10+.30*vC.y)*ao;
o=vec4(c,1.);}";
const TUB_V: &str = "#version 300 es
precision highp float;in vec3 position;in vec3 normal;in vec2 uv;uniform mat4 viewMatrix,projectionMatrix,modelMatrix;out vec3 vP,vN,vR;out vec2 vU;
void main(){vec4 p=modelMatrix*vec4(position,1.);vP=p.xyz;vR=position;vN=mat3(modelMatrix)*normal;vU=uv;gl_Position=projectionMatrix*viewMatrix*p;}";
const TUB_F: &str = "#version 300 es
precision highp float;in vec3 vP,vN,vR;in vec2 vU;out vec4 o;uniform sampler2D map;uniform vec3 sh[9],key,lamp,cameraPosition;
vec3 E(vec3 n){float x=n.x,y=n.y,z=n.z;return max(sh[0]+sh[1]*x+sh[2]*y+sh[3]*z+sh[4]*(x*y)+sh[5]*(y*z)+sh[6]*(3.*y*y-1.)+sh[7]*(x*z)+sh[8]*(x*x-z*z),vec3(0.));}
void main(){vec3 N=normalize(vN),L=normalize(cameraPosition-vP);bool in_=!gl_FrontFacing;if(in_)N=-N;
vec3 a=in_?vec3(.62,.55,.42):texture(map,vU).rgb;float ao=in_?mix(.16,.75,smoothstep(.10,.19,vR.y)):mix(.62,1.,smoothstep(0.,.045,vR.y))*mix(1.,.80,smoothstep(.176,.181,vR.y)*(1.-smoothstep(.181,.186,vR.y)));
vec3 e=E(N)*ao;vec3 c=a*e;float nv=clamp(dot(N,L),0.,1.);c+=E(reflect(-L,N))*(.02+.20*pow(1.-nv,4.))*ao;
vec3 H=normalize(L+key);c+=lamp*pow(max(dot(N,H),0.),30.)*.07*ao;o=vec4(c,1.);}";

pub struct Heap {
    vao: glow::VertexArray,
    count: i32,
    copies: i32,
}

pub struct Corn {
    prog: Prog,
    tub: Prog,
    /// what's printed round the tubs
    pub paper: Tex,
    side: (glow::VertexArray, i32),
    full: Vec<Heap>,
    pub heaps: Vec<Heap>,
    pop: (Heap, glow::Buffer),
    /// what he picks out at a time
    few: Vec<Heap>,
}

/// a ball of triangles, all about the same size
fn ball(times: usize) -> (Vec<Vec3>, Vec<[usize; 3]>) {
    let t = (1. + 5f32.sqrt()) / 2.;
    let mut v: Vec<Vec3> = [(-1., t, 0.), (1., t, 0.), (-1., -t, 0.), (1., -t, 0.), (0., -1., t), (0., 1., t), (0., -1., -t), (0., 1., -t), (t, 0., -1.), (t, 0., 1.), (-t, 0., -1.), (-t, 0., 1.)].map(|p: (f32, f32, f32)| vec3(p.0, p.1, p.2).normalize()).into();
    let mut f: Vec<[usize; 3]> = vec![[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]];
    for _ in 0..times {
        let mut mid: HashMap<(usize, usize), usize> = HashMap::new();
        let mut o = Vec::with_capacity(f.len() * 4);
        for [a, b, c] in f {
            let mut m = |a: usize, b: usize| *mid.entry((a.min(b), a.max(b))).or_insert_with(|| { v.push(((v[a] + v[b]) / 2.).normalize()); v.len() - 1 });
            let (x, y, z) = (m(a, b), m(b, c), m(c, a));
            o.extend([[a, x, z], [b, y, x], [c, z, y], [x, y, z]]);
        }
        f = o;
    }
    (v, f)
}

/// One burst kernel, about 1 across: where it is, which way out, (how tucked in, how much hull)
fn kernel(seed: u64, fine: usize) -> (Vec<f32>, Vec<u16>) {
    let mut r = fastrand::Rng::with_seed(seed);
    let dir = |r: &mut fastrand::Rng| { let z = r.f32() * 2. - 1.; let a = r.f32() * TAU; let q = (1. - z * z).sqrt(); vec3(q * a.cos(), z, q * a.sin()) };
    // the hull's underneath; the lobes come out everywhere else, each a different size, some of them split again
    let under = -Vec3::Y;
    let mut lobes: Vec<(Vec3, f32)> = vec![(vec3(0., -0.06, 0.), 0.30)];
    let mut tries = 0;
    while lobes.len() < 5 + (seed % 3) as usize && tries < 400 {
        tries += 1;
        let d = dir(&mut r);
        let big = 0.20 + 0.17 * r.f32() * r.f32() + 0.03;
        let p = d * (0.36 + 0.16 * r.f32());
        if d.dot(under) > 0.62 || lobes[1..].iter().any(|(q, s)| q.distance(p) < (s + big) * 0.84) {
            continue;
        }
        lobes.push((p, big));
    }
    for i in 1..lobes.len() {
        for _ in 0..2 {
            let (p, s) = lobes[i];
            let d = (p.normalize() * 0.7 + dir(&mut r)).normalize();
            lobes.push((p + d * s * 0.62, s * (0.50 + 0.25 * r.f32())));
        }
    }
    // the outside of all of them melted together, felt for from the middle
    // (and crinkled, the way foam sets)
    let phase = vec3(r.f32() * 9., r.f32() * 9., r.f32() * 9.);
    let crinkle = |p: Vec3| {
        let q = p * 11. + phase;
        ((q.x + (q.y * 1.3).sin() * 1.4).sin() * (q.y + (q.z * 1.1).cos() * 1.5).sin() + ((q.z * 1.7 + (q.x * 1.9).sin()).sin()) * 0.6) * 0.017
    };
    let field = |p: Vec3| lobes.iter().map(|(c, s)| (-(p.distance(*c) - s) * 34.).exp()).sum::<f32>().ln() / 34. + crinkle(p);
    let (dirs, tris) = ball(fine);
    let at: Vec<(Vec3, f32)> = dirs.iter().map(|d| {
        let mut l = 1.05;
        while l > 0.05 && field(*d * l) < 0. {
            l -= 0.012;
        }
        (*d * (l + 0.012 * (field(*d * l) / 0.2).min(0.)), l)
    }).collect();
    let mean = at.iter().map(|a| a.1).sum::<f32>() / at.len() as f32;
    let mut out = Vec::with_capacity(at.len() * 8);
    for (d, (p, l)) in dirs.iter().zip(&at) {
        let e = 0.016;
        let g = vec3(field(*p + Vec3::X * e) - field(*p - Vec3::X * e), field(*p + Vec3::Y * e) - field(*p - Vec3::Y * e), field(*p + Vec3::Z * e) - field(*p - Vec3::Z * e));
        let n = (-g).normalize_or(*d);
        // creases: nearer the middle than most, or facing another lobe
        let near = field(*p + n * 0.085).exp();
        let deep = (((mean - l) / 0.20).clamp(0., 1.) * 0.75 + ((near - 0.42) * 1.6).clamp(0., 0.6)).clamp(0., 1.);
        let hull = ((d.dot(under) - 0.66) / 0.18).clamp(0., 1.) * 0.9 + if deep > 0.75 && seed % 2 == 0 { 0.35 } else { 0. };
        out.extend([p.x, p.y, p.z, n.x, n.y, n.z, deep, hull]);
    }
    (out, tris.iter().flatten().map(|i| *i as u16).collect())
}

fn bytes<T: Copy>(v: &[T]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v)) }
}

unsafe fn shape(gl: &Gl, v: &[f32], i: &[u16]) -> glow::VertexArray {
    unsafe {
        let a = gl.create_vertex_array().unwrap();
        gl.bind_vertex_array(Some(a));
        for (t, b) in [(glow::ARRAY_BUFFER, bytes(v)), (glow::ELEMENT_ARRAY_BUFFER, bytes(i))] {
            let q = gl.create_buffer().unwrap();
            gl.bind_buffer(t, Some(q));
            gl.buffer_data_u8_slice(t, b, glow::STATIC_DRAW);
        }
        for (l, n, o) in [(0, 3, 0), (1, 3, 12), (2, 2, 24)] {
            gl.enable_vertex_attrib_array(l);
            gl.vertex_attrib_pointer_f32(l, n, glow::FLOAT, false, 32, o);
        }
        a
    }
}
/// many of them: where each is, and (how buried, how buttery, how well done)
unsafe fn many(gl: &Gl, m: &[Mat4], c: &[f32], moving: bool) -> glow::Buffer {
    unsafe {
        let b = gl.create_buffer().unwrap();
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(b));
        let v: Vec<f32> = m.iter().flat_map(|m| m.to_cols_array()).collect();
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(&v), if moving { glow::DYNAMIC_DRAW } else { glow::STATIC_DRAW });
        for k in 0..4 {
            gl.enable_vertex_attrib_array(gpu::INSTANCE + k);
            gl.vertex_attrib_pointer_f32(gpu::INSTANCE + k, 4, glow::FLOAT, false, 64, (k * 16) as i32);
            gl.vertex_attrib_divisor(gpu::INSTANCE + k, 1);
        }
        let q = gl.create_buffer().unwrap();
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(q));
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(c), glow::STATIC_DRAW);
        gl.enable_vertex_attrib_array(10);
        gl.vertex_attrib_pointer_f32(10, 3, glow::FLOAT, false, 0, 0);
        gl.vertex_attrib_divisor(10, 1);
        b
    }
}

/// how high the tub is, and how wide at the bottom and the top
const HIGH: f32 = 0.186;
const LOW: f32 = 0.060;
const TOP: f32 = 0.0880;

/// red and cream stripes, printed a bit cheaply, and whose it is
fn label(f: &Fonts) -> Vec<u8> {
    let (w, h) = (2048f32, 1024f32);
    let mut g = Page::new(f, w as u32, h as u32, 1.);
    g.clear(0xeadfc4);
    let n = 16;
    for i in 0..n {
        let x = i as f32 * w / n as f32;
        g.rect(x, 0., w / n as f32 / 2., h, hex(0xa5201d));
        g.rect(x + w / n as f32 / 2. + 9., 0., 3.5, h, hex(0xa5201d));
        g.rect(x + w / n as f32 - 12., 0., 3.5, h, hex(0xa5201d));
    }
    // the name, twice round
    for k in 0..2 {
        let c = w * (0.25 + 0.5 * k as f32);
        let y = 470.;
        g.round(c - 262., y - 172., 524., 344., 172., 172., hex(0x7a1614));
        g.round(c - 250., y - 160., 500., 320., 160., 160., hex(0xeadfc4));
        g.round(c - 238., y - 148., 476., 296., 148., 148., hex(0x7a1614));
        g.round(c - 230., y - 140., 460., 280., 140., 140., hex(0xa5201d));
        g.text("hand", 84., "the", c - 96., y - 52., hex(0xf2c14e), At::Mid, 0.);
        g.text("chon", 124., "THEATRE", c, y + 44., hex(0xf6ecd2), At::Mid, 404.);
        g.text("gothic", 58., "POPCORN", c, y + 106., hex(0xf2c14e), At::Mid, 0.);
    }
    g.rect(0., 0., w, 34., hex(0xa5201d));
    g.rect(0., h - 26., w, 26., hex(0xa5201d));
    // butter gets everywhere
    let mut r = fastrand::Rng::with_seed(12);
    let mut b = g.pixels();
    let spots: Vec<(f32, f32, f32)> = (0..26).map(|_| (r.f32() * w, h * (0.35 + 0.65 * r.f32()), 14. + 46. * r.f32() * r.f32())).collect();
    for (j, q) in b.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((j % w as usize) as f32, (j / w as usize) as f32);
        let mut k = 1. - 0.035 * (((x * 0.013).sin() * (y * 0.021).cos()) * 0.5 + 0.5);
        for (a, c, s) in &spots {
            let d = (x - a).hypot((y - c) * 0.86) / s;
            if d < 1. {
                k *= 1. - 0.13 * (1. - d.powi(6)) - if d > 0.86 { 0.05 } else { 0. };
            }
        }
        let grain = ((x * 12.9898 + y * 78.233).sin() * 43758.547).fract().abs();
        k *= 0.965 + 0.05 * grain;
        for (c, m) in q[..3].iter_mut().zip([1., 0.985, 0.94]) {
            *c = (*c as f32 * k.powf(1. + (1. - m) * 3.)) as u8;
        }
    }
    b
}

impl Corn {
    /// `old`: every kernel in the lobby (across, up, away; three turns; how big; which one)
    pub fn new(g: &Gpu, fonts: &Fonts, old: &[[f32; 8]]) -> Result<Self, String> {
        let gl: &Gl = &g.gl;
        let mut r = fastrand::Rng::with_seed(5);
        let near: Vec<_> = (0..6u64).map(|k| kernel(11 + k * 7, 4)).collect();
        let far: Vec<_> = (0..5u64).map(|k| kernel(11 + k * 7, 2)).collect();
        // the ones in the machine, and in the tubs on the counter
        let mut heaps = vec![];
        for (k, (v, i)) in far.iter().enumerate() {
            let (mut m, mut c) = (vec![], vec![]);
            for q in old.iter().filter(|q| q[7] as usize == k) {
                let boxed = q[1] > 1.33 && q[0] < -2.3;
                let top = if boxed { ((q[1] - 1.36) / 0.24).clamp(0., 1.) } else { ((q[1] - 1.24) / 0.05).clamp(0., 1.) };
                m.push(Mat4::from_scale_rotation_translation(Vec3::splat(q[6] * 1.42), Quat::from_euler(EulerRot::XYZ, q[3], q[4], q[5]), vec3(q[0], q[1], q[2])));
                c.extend([0.62 * (1. - top) * (0.6 + 0.4 * r.f32()), 0.15 + 0.75 * r.f32() * r.f32(), r.f32()]);
            }
            unsafe {
                let vao = shape(gl, v, i);
                many(gl, &m, &c, false);
                heaps.push(Heap { vao, count: i.len() as i32, copies: m.len() as i32 });
            }
        }
        // a tub's worth: dropped in one at a time, each where there's most room, and heaped over the top
        let mut at: Vec<(Vec3, f32)> = vec![];
        let dome = |r: f32| 0.176 + 0.066 * (1. - (r / 0.094).powi(2)).max(0.);
        for layer in 0..3 {
            let n = [44, 38, 26][layer];
            for _ in 0..n {
                let best = (0..26).map(|_| {
                    let (a, q) = (r.f32() * TAU, r.f32().sqrt() * [0.0800, 0.075, 0.066][layer]);
                    let y = dome(q) - 0.0150 * layer as f32 - if q > 0.074 { 0.004 } else { 0. };
                    let p = vec3(a.cos() * q, y, a.sin() * q);
                    (at.iter().map(|o| o.0.distance(p)).fold(9f32, f32::min), p)
                }).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                at.push((best.1, layer as f32));
            }
        }
        // two that nearly got away
        at.push((vec3(0.089, 0.194, 0.020), 0.));
        at.push((vec3(-0.060, 0.196, 0.067), 0.));
        let mut full = vec![];
        for (k, (v, i)) in near.iter().enumerate() {
            let (mut m, mut c) = (vec![], vec![]);
            for (p, deep) in at.iter().skip(k).step_by(near.len()) {
                let s = 0.0255 + 0.0085 * r.f32();
                m.push(Mat4::from_scale_rotation_translation(Vec3::splat(s), Quat::from_euler(EulerRot::XYZ, r.f32() * TAU, r.f32() * TAU, r.f32() * TAU), *p));
                let rim = ((vec3(p.x, 0., p.z).length() - 0.066) / 0.02).clamp(0., 1.) * 0.25;
                c.extend([(0.50 * deep + rim).min(0.95), 0.10 + 0.85 * r.f32() * r.f32(), r.f32()]);
            }
            unsafe {
                let vao = shape(gl, v, i);
                many(gl, &m, &c, false);
                full.push(Heap { vao, count: i.len() as i32, copies: m.len() as i32 });
            }
        }
        let pop = unsafe {
            let vao = shape(gl, &far[1].0, &far[1].1);
            let c: Vec<f32> = (0..14).flat_map(|i| [0., 0.2 + 0.05 * (i % 5) as f32, 0.3]).collect();
            let b = many(gl, &[Mat4::ZERO; 14], &c, true);
            (Heap { vao, count: far[1].1.len() as i32, copies: 14 }, b)
        };
        let few = [vec3(-0.010, 0.002, 0.003), vec3(0.010, 0.0, 0.0), vec3(0.001, 0.014, -0.003)].iter().enumerate().map(|(k, p)| unsafe {
            let (v, i) = &near[k];
            let vao = shape(gl, v, i);
            many(gl, &[Mat4::from_scale_rotation_translation(Vec3::splat(0.0235), Quat::from_euler(EulerRot::XYZ, k as f32 * 2.1, k as f32 * 1.3, 0.6), *p)], &[0.10, 0.45, 0.3], false);
            Heap { vao, count: i.len() as i32, copies: 1 }
        }).collect();
        // the tub: paper, a little out of round, with a rolled rim
        let side = unsafe {
            let n = 72usize;
            let mut prof: Vec<(f32, f32, f32, f32)> = vec![];
            let lean = ((TOP - LOW) / HIGH).atan();
            for k in 0..=6 {
                let t = k as f32 / 6.;
                prof.push((LOW + (TOP - LOW) * t, HIGH * t, lean.cos(), -lean.sin()));
            }
            for k in 0..=10 {
                let a = -0.7 + k as f32 / 10. * 4.6;
                prof.push((TOP + 0.0018 + 0.0042 * a.cos(), HIGH + 0.0042 * a.sin(), a.cos(), a.sin()));
            }
            let (mut v, mut ix) = (vec![], vec![]);
            for i in 0..=n {
                let a = i as f32 / n as f32 * TAU;
                for (r_, y, nr, ny) in &prof {
                    // squeezed where he holds it
                    let q = 1. + 0.020 * (a * 2. + 0.6).cos() * (y / HIGH) + 0.006 * (a * 5.).sin() * (y / HIGH);
                    v.extend([r_ * q * a.sin(), *y, r_ * q * a.cos(), nr * a.sin(), *ny, nr * a.cos(), i as f32 / n as f32, (y / (HIGH + 0.0042)).clamp(0., 1.)]);
                }
            }
            let m = prof.len();
            for i in 0..n {
                for j in 0..m - 1 {
                    let a = (i * m + j) as u16;
                    let b = a + m as u16;
                    ix.extend([a, b, a + 1, b, b + 1, a + 1]);
                }
            }
            (shape(gl, &v, &ix), ix.len() as i32)
        };
        unsafe { gl.bind_vertex_array(None) };
        Ok(Self { prog: gpu::prog(g, V, F)?, tub: gpu::prog(g, TUB_V, TUB_F)?, paper: gpu::picture(g, &label(fonts), 2048, 1024, Kind::Color, true, true), side, full, heaps, pop: (pop.0, pop.1), few })
    }

    fn lit(&self, gl: &Gl, p: &Prog, view: Mat4, proj: Mat4, eye: Vec3, model: Mat4, l: &Light) {
        p.on(gl);
        p.set(gl, "viewMatrix", &view.to_cols_array());
        p.set(gl, "projectionMatrix", &proj.to_cols_array());
        p.set(gl, "modelMatrix", &model.to_cols_array());
        p.set(gl, "cameraPosition", &eye.to_array());
        p.set(gl, "sh", &l.sh.iter().flat_map(|c| c.to_array()).collect::<Vec<_>>());
        p.set(gl, "key", &l.key.to_array());
        p.set(gl, "lamp", &l.lamp.to_array());
    }

    /// the lobby's: a machine full, under its lamp, and more jumping
    pub fn lobby(&self, gl: &Gl, view: Mat4, proj: Mat4, eye: Vec3) {
        let l = Light::lamps(&[(vec3(0.10, 1., 0.18), vec3(1.55, 1.12, 0.66) * 1.25), (vec3(0.5, 0.35, 1.), vec3(0.9, 0.78, 0.60) * 0.55)], vec3(0.36, 0.28, 0.18));
        self.lit(gl, &self.prog, view, proj, eye, Mat4::IDENTITY, &l);
        unsafe {
            gl.enable(glow::CULL_FACE);
            for h in self.heaps.iter().chain([&self.pop.0]) {
                gl.bind_vertex_array(Some(h.vao));
                gl.draw_elements_instanced(glow::TRIANGLES, h.count, glow::UNSIGNED_SHORT, 0, h.copies);
            }
            gl.bind_vertex_array(None);
        }
    }

    /// the ones in the air
    pub fn jump(&self, gl: &Gl, t: f32) {
        let m: Vec<f32> = (0..14).flat_map(|i| {
            let fi = i as f32;
            let p = (t * (0.8 + (i % 3) as f32 * 0.13) + fi * 0.41) % 1.9;
            let a = fi * 2.39 + ((t * (0.8 + (i % 3) as f32 * 0.13) + fi * 0.41) / 1.9).floor() * 1.7;
            let h = if p < 0.55 { 0.36 * 4. * (p / 0.55) * (1. - p / 0.55) } else { -1. };
            // (it gets bigger as it goes: that's the pop)
            let s = if h >= 0. { 0.0215 * (0.45 + 0.55 * (p / 0.09).min(1.)) } else { 0. };
            Mat4::from_scale_rotation_translation(Vec3::splat(s), Quat::from_euler(EulerRot::XYZ, p * 9. + fi, p * 7., 0.), vec3(-2.72 + a.cos() * 0.20 * (0.3 + p), 1.62 + h * (0.6 + (i % 4) as f32 * 0.13), -10.11 + a.sin() * 0.13 * (0.3 + p))).to_cols_array()
        }).collect();
        unsafe {
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.pop.1));
            gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, bytes(&m));
        }
    }

    /// three between his fingers
    pub fn pinch(&self, gl: &Gl, view: Mat4, proj: Mat4, eye: Vec3, at: Mat4, l: &Light) {
        self.lit(gl, &self.prog, view, proj, eye, at, l);
        unsafe {
            gl.enable(glow::CULL_FACE);
            for h in &self.few {
                gl.bind_vertex_array(Some(h.vao));
                gl.draw_elements_instanced(glow::TRIANGLES, h.count, glow::UNSIGNED_SHORT, 0, h.copies);
            }
            gl.disable(glow::CULL_FACE);
            gl.bind_vertex_array(None);
        }
    }

    /// thrown about: one at a time, wherever they've got to
    pub fn loose(&self, gl: &Gl, view: Mat4, proj: Mat4, eye: Vec3, bits: &[(Mat4, usize)], light: impl Fn(Vec3) -> Light) {
        unsafe { gl.enable(glow::CULL_FACE) };
        for (m, n) in bits {
            self.lit(gl, &self.prog, view, proj, eye, *m, &light(m.w_axis.truncate()));
            let h = &self.few[n % self.few.len()];
            unsafe {
                gl.bind_vertex_array(Some(h.vao));
                gl.draw_elements_instanced(glow::TRIANGLES, h.count, glow::UNSIGNED_SHORT, 0, 1);
            }
        }
        unsafe {
            gl.disable(glow::CULL_FACE);
            gl.bind_vertex_array(None);
        }
    }

    /// yours. `full`: 1 is heaped, 0 is a few at the bottom
    pub fn tub(&self, gl: &Gl, view: Mat4, proj: Mat4, eye: Vec3, at: Mat4, full: f32, l: &Light) {
        self.lit(gl, &self.tub, view, proj, eye, at, l);
        self.tub.tex(gl, "map", Some(self.paper.id));
        unsafe {
            gl.disable(glow::CULL_FACE);
            gl.bind_vertex_array(Some(self.side.0));
            gl.draw_elements(glow::TRIANGLES, self.side.1, glow::UNSIGNED_SHORT, 0);
            if full > 0. {
                // lower as it goes, and flatter, and it still fits
                let y = 0.120 * (1. - full).powf(1.2);
                let s = (LOW + (TOP - LOW) * ((0.176 - y) / HIGH)) / TOP * 0.99;
                let m = at * Mat4::from_translation(vec3(0., -y, 0.)) * Mat4::from_translation(vec3(0., 0.170, 0.)) * Mat4::from_scale(vec3(s, 0.45 + 0.55 * full, s)) * Mat4::from_translation(vec3(0., -0.170, 0.));
                self.lit(gl, &self.prog, view, proj, eye, m, l);
                gl.enable(glow::CULL_FACE);
                for h in &self.full {
                    gl.bind_vertex_array(Some(h.vao));
                    gl.draw_elements_instanced(glow::TRIANGLES, h.count, glow::UNSIGNED_SHORT, 0, h.copies);
                }
                gl.disable(glow::CULL_FACE);
            }
            gl.bind_vertex_array(None);
        }
    }
}

