//! The building itself: the lobby, screen one and everything in them, drawn with the light worked out beforehand.
use crate::gpu::{self, Canvas, Gl, Gpu, Kind, Prog, Tex};
use crate::pack::Pack;
use glam::{EulerRot, Mat3, Mat4, Quat, Vec3, Vec4, vec3};
use glow::HasContext;
use serde_json::Value;
use std::collections::HashMap;
use std::f32::consts::PI;

const HDR: u32 = glow::RGBA16F;

/// What the picture on the cinema screen comes from
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Reel {
    #[default]
    None,
    Ads,
    Film,
}

/// Where you are, and the state of everything that moves. The visit (sim) fills this in, the scene draws it.
#[derive(Clone)]
pub struct Look {
    pub t: f32,
    pub eye: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
    pub in_room: bool,
    /// house lights, the glow at the stage's foot, the doorway
    pub house: f32,
    pub foot: f32,
    pub curtain: f32,
    /// the film's light on the room: left, middle, right of the picture
    pub spill: [Vec3; 3],
    pub screen_on: f32,
    pub beam: f32,
    pub reel: Reel,
    /// light on things you carry
    pub amb: Vec3,
    pub exposure: f32,
    pub fade: f32,
    /// the ticket: where it is, if it's out
    pub ticket: Option<Mat4>,
    pub bucket: Option<(Mat4, f32)>,
    /// seat number and how far up it's folded (1 is up)
    pub seat: Option<(usize, f32)>,
    /// the lamp at the end of your row
    pub lamp: Option<(Vec3, f32)>,
    /// nothing but the people, in front of one flat colour
    pub booth: Option<Vec3>,
    /// seats that other people are sitting in
    pub taken: Vec<usize>,
    /// everyone else here
    pub guests: Vec<crate::doll::Guest>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            t: 0., eye: vec3(0., 1.63, -1.), yaw: 0., pitch: 0., roll: 0., fov: 62., in_room: false, house: 1., foot: 1., curtain: 0., spill: [Vec3::ZERO; 3], screen_on: 0., beam: 0., reel: Reel::None,
            amb: Vec3::ONE, exposure: 1., fade: 1., ticket: None, bucket: None, seat: None, lamp: None, booth: None, taken: vec![], guests: vec![],
        }
    }
}

struct Mesh {
    vao: glow::VertexArray,
    count: i32,
    ty: u32,
    centre: Vec3,
    radius: f32,
    mat: usize,
    /// how many copies (0: just the one)
    copies: i32,
    group: u8,
    glass: bool,
}

enum Slot {
    Fixed(Tex),
    Kiosk,
    Ticket,
}

struct Mat {
    prog: usize,
    num: Vec<(String, Vec<f32>)>,
    pic: Vec<(String, Slot)>,
    double: bool,
    name: String,
    emissive: Vec3,
}

pub struct Info {
    pub spots: Vec<[f32; 5]>,
    pub sides: Vec<[f32; 6]>,
    pub piv: Vec3,
    pub up: f32,
    pub screen: [f32; 4],
    pub booth: Vec3,
    pub row0: f32,
    pub pitch: f32,
    pub rise: f32,
    pub rows: i32,
    pub aisle: f32,
}

pub struct Scene {
    progs: Vec<Prog>,
    mats: Vec<Mat>,
    meshes: Vec<Mesh>,
    env: [Tex; 3],
    probe: Tex,
    pub kiosk: Tex,
    pub paper: Tex,
    pub board: Option<Tex>,
    pub posters: Vec<Option<Tex>>,
    pub low: Tex,
    black: Tex,
    ids: HashMap<&'static str, usize>,
    seats: Vec<(glow::Buffer, [f32; 3])>,
    pops: (usize, glow::Buffer),
    quad: glow::VertexArray,
    curtain: Vec<(glow::VertexArray, i32)>,
    beam: (glow::VertexArray, i32),
    dust: (glow::VertexArray, i32),
    bucket: (glow::VertexArray, i32),
    corn: Vec<(glow::VertexArray, i32, i32)>,
    slip: (glow::VertexArray, i32),
    glow_: Prog,
    pub info: Info,
    out: Option<Out>,
    folded: Option<(usize, f32)>,
    taken: Vec<usize>,
    pub drawn: (u32, u32),
    pub people: Option<crate::doll::Wardrobe>,
    here: Vec<(usize, crate::doll::Light)>,
    best: u8,
    /// what arrives at each seat from six sides: by the house lights, by a third of the picture, by the stage's foot, by the doorway
    meter: Vec<[[f32; 8]; 6]>,
}

struct Out {
    w: i32,
    h: i32,
    main: Canvas,
    mirror: Option<Canvas>,
    down: Vec<Canvas>,
    up: Vec<Canvas>,
}

fn f(v: &Value) -> f32 {
    v.as_f64().unwrap_or(0.) as f32
}
fn fs(v: &Value) -> Vec<f32> {
    v.as_array().map(|a| a.iter().map(f).collect()).unwrap_or_default()
}
fn us(v: &Value) -> usize {
    v.as_u64().unwrap_or(0) as usize
}
pub fn clamp(v: f32, a: f32, b: f32) -> f32 {
    v.max(a).min(b)
}

/// Packs a mesh's numbers together for the graphics card
struct Builder {
    data: Vec<u8>,
    at: Vec<(u32, i32, u32, bool, usize)>,
}
impl Builder {
    fn new() -> Self {
        Self { data: vec![], at: vec![] }
    }
    fn add(&mut self, loc: u32, n: i32, ty: u32, norm: bool, b: &[u8]) {
        while self.data.len() % 4 != 0 {
            self.data.push(0);
        }
        self.at.push((loc, n, ty, norm, self.data.len()));
        self.data.extend_from_slice(b);
    }
    fn floats(&mut self, loc: u32, n: i32, v: &[f32]) {
        self.add(loc, n, glow::FLOAT, false, bytes(v));
    }
    fn vao(self, gl: &Gl, idx: Option<&[u8]>) -> glow::VertexArray {
        unsafe {
            let v = gl.create_vertex_array().unwrap();
            gl.bind_vertex_array(Some(v));
            let b = gl.create_buffer().unwrap();
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(b));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &self.data, glow::STATIC_DRAW);
            for (l, n, t, norm, o) in self.at {
                gl.enable_vertex_attrib_array(l);
                gl.vertex_attrib_pointer_f32(l, n, t, norm, 0, o as i32);
            }
            if let Some(i) = idx {
                let b = gl.create_buffer().unwrap();
                gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(b));
                gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, i, glow::STATIC_DRAW);
            }
            v
        }
    }
}

fn bytes<T: Copy>(v: &[T]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v)) }
}

/// copies of a mesh: where each one stands, and a colour or a number of its own
unsafe fn copies(gl: &Gl, m: &[Mat4], extra: Option<(u32, i32, Vec<f32>)>, moving: bool) -> glow::Buffer {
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
        if let Some((l, n, v)) = extra {
            let c = gl.create_buffer().unwrap();
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(c));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(&v), glow::STATIC_DRAW);
            gl.enable_vertex_attrib_array(l);
            gl.vertex_attrib_pointer_f32(l, n, glow::FLOAT, false, 0, 0);
            gl.vertex_attrib_divisor(l, 1);
        }
        b
    }
}

struct Raw {
    pos: Vec<f32>,
    centre: Vec3,
    radius: f32,
}
fn unpack(b: &[u8], m: &Value) -> Raw {
    let (nv, p, lo, hi) = (us(&m["nv"]), us(&m["p"]), fs(&m["lo"]), fs(&m["hi"]));
    let mut pos = Vec::with_capacity(nv * 3);
    let (mut a, mut z) = (Vec3::splat(1e9), Vec3::splat(-1e9));
    for i in 0..nv {
        let mut v = [0f32; 3];
        for k in 0..3 {
            let o = p + i * 8 + k * 2;
            v[k] = lo[k] + u16::from_le_bytes([b[o], b[o + 1]]) as f32 / 65535. * (hi[k] - lo[k]);
        }
        a = a.min(v.into());
        z = z.max(v.into());
        pos.extend(v);
    }
    let centre = (a + z) / 2.;
    let radius = pos.chunks(3).map(|q| Vec3::from_slice(q).distance(centre)).fold(0., f32::max);
    Raw { pos, centre, radius }
}

/// one mesh out of the pack; `more` names its other numbers (light, shade) and where they go
fn mesh(gl: &Gl, b: &[u8], m: &Value, more: &[(&str, u32)]) -> (glow::VertexArray, i32, u32, Vec3, f32) {
    let r = unpack(b, m);
    let nv = us(&m["nv"]);
    let mut q = Builder::new();
    q.floats(0, 3, &r.pos);
    let at = |k: &str, n: usize| &b[us(&m[k])..us(&m[k]) + n];
    q.add(1, 4, glow::BYTE, true, at("n", nv * 4));
    q.add(2, 2, glow::FLOAT, false, at("u", nv * 8));
    if m["l"].is_u64() {
        q.add(3, 2, glow::UNSIGNED_SHORT, true, at("l", nv * 4));
    }
    for (k, l) in more {
        if m[*k].is_u64() {
            q.add(*l, 4, glow::UNSIGNED_BYTE, true, at(k, nv * 4));
        }
    }
    let wide = m["w"].as_bool().unwrap_or(false);
    let ni = us(&m["ni"]);
    let v = q.vao(gl, Some(at("i", ni * if wide { 4 } else { 2 })));
    (v, ni as i32, if wide { glow::UNSIGNED_INT } else { glow::UNSIGNED_SHORT }, r.centre, r.radius)
}

/// Blender's z is up, here y is
fn y_up() -> (Mat4, Mat4) {
    let m = Mat4::from_cols(Vec4::new(1., 0., 0., 0.), Vec4::new(0., 0., -1., 0.), Vec4::new(0., 1., 0., 0.), Vec4::W);
    (m, m.inverse())
}

const GLOW_V: &str = "#version 300 es\nprecision highp float;in vec3 position;in vec2 uv;uniform mat4 viewMatrix,projectionMatrix;uniform vec3 at;uniform float size;out vec2 v;void main(){v=uv*2.-1.;vec4 p=viewMatrix*vec4(at,1.);p.xy+=position.xy*.5*size;gl_Position=projectionMatrix*p;}";
const GLOW_F: &str = "#version 300 es\nprecision highp float;in vec2 v;uniform float o;out vec4 c;void main(){float r=length(v);float a=mix(.55,.16,smoothstep(0.,.07,r));a=mix(a,.045,smoothstep(.07,.22,r));a=mix(a,.010,smoothstep(.22,.55,r));a*=1.-smoothstep(.55,1.,r);vec3 k=mix(vec3(1.,.52,.16),vec3(1.,.36,.07),smoothstep(0.,.5,r));c=vec4(k*a*o,0.);}";

impl Scene {
    /// Everything out of the pack and onto the graphics card. `step` hears how far along it is (0 to 1).
    pub fn load(g: &Gpu, pack: &Pack, step: &mut dyn FnMut(f32)) -> Result<Self, String> {
        let gl: &Gl = &g.gl;
        let s: Value = serde_json::from_slice(&pack.get("scene")?).map_err(|e| e.to_string())?;
        // shaders go off to the driver first: it builds them while the pictures load
        let building: Vec<_> = s["progs"].as_array().ok_or("no shaders")?.iter().map(|p| gpu::build(g, p[0].as_str().unwrap_or(""), p[1].as_str().unwrap_or(""))).collect::<Result<_, _>>()?;
        step(0.05);
        // pictures are unpacked on every core, then handed over one by one
        let list: Vec<(String, bool)> = s["tex"].as_array().ok_or("no pictures")?.iter().map(|t| (t[0].as_str().unwrap_or("").to_string(), t[1].as_u64() == Some(1))).collect();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let (tx, rx) = std::sync::mpsc::sync_channel(8);
        let mut texs: HashMap<String, Tex> = HashMap::new();
        std::thread::scope(|sc| -> Result<(), String> {
            let n = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 8);
            for _ in 0..n {
                let (tx, list, next) = (tx.clone(), &list, &next);
                sc.spawn(move || {
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some((name, _)) = list.get(i) else { break };
                        let r = pack.get(name).and_then(|b| image::load_from_memory(&b).map_err(|e| format!("{name}: {e}"))).map(|m| m.flipv().into_rgba8());
                        if tx.send((i, r)).is_err() {
                            break;
                        }
                    }
                });
            }
            drop(tx);
            for k in 0..list.len() {
                let (i, r) = rx.recv().map_err(|e| e.to_string())?;
                let m = r?;
                let (name, color) = &list[i];
                let t = gpu::picture(g, m.as_raw(), m.width(), m.height(), if *color { Kind::Color } else { Kind::Data }, name != "lm", true);
                texs.insert(name.clone(), t);
                step(0.05 + 0.6 * (k + 1) as f32 / list.len() as f32);
            }
            Ok(())
        })?;
        let env = [0, 1, 2].map(|i| pack.get(&format!("env{i}")).map(|b| gpu::floats(g, &b, 768, 1024, true)));
        let [a, b, c] = env;
        let env = [a?, b?, c?];
        let kiosk = gpu::picture(g, &vec![20; 1350 * 2100 * 4], 1350, 2100, Kind::Color, false, true);
        let paper = gpu::picture(g, &vec![200; 900 * 420 * 4], 900, 420, Kind::Color, false, true);
        let low = gpu::picture(g, &[0; 24 * 10 * 4], 24, 10, Kind::Data, false, false);
        let black = gpu::picture(g, &[0, 0, 0, 255], 1, 1, Kind::Data, false, false);

        let mut progs = Vec::with_capacity(building.len());
        let total = building.len();
        for (i, b) in building.into_iter().enumerate() {
            progs.push(gpu::finish(g, b)?);
            step(0.65 + 0.3 * (i + 1) as f32 / total as f32);
        }

        // the seats' own light, a row of numbers each
        let r = &s["room"];
        let mut pr: Vec<f32> = Vec::with_capacity(18 * 96 * 4);
        let mut meter = vec![[[0f32; 8]; 6]; 96];
        for i in 0..96 {
            for k in 0..6 {
                pr.extend(fs(&r["probe"]["H"][i][k]));
                pr.push(1.);
                pr.extend(fs(&r["probe"]["S"][i][k]));
                pr.push(1.);
                pr.extend([f(&r["probe"]["B"][i][k]), f(&r["probe"]["D"][i][k]), 0., 1.]);
                let (h, s_) = (fs(&r["probe"]["H"][i][k]), fs(&r["probe"]["S"][i][k]));
                meter[i][k] = [h[0], h[1], h[2], s_[0], s_[1], s_[2], f(&r["probe"]["B"][i][k]), f(&r["probe"]["D"][i][k])];
            }
        }
        let probe = gpu::floats(g, bytes(&pr), 18, 96, false);

        // what everything is made of
        let (mut mats, mut key) = (vec![], HashMap::new());
        for (k, m) in s["mats"].as_object().ok_or("no materials")? {
            let (mut num, mut pic, mut emissive) = (vec![], vec![], Vec3::ZERO);
            for (n, v) in m["u"].as_object().into_iter().flatten() {
                if let Some(t) = v.as_str() {
                    let t = match t {
                        "kiosk" => Slot::Kiosk,
                        "ticket" => Slot::Ticket,
                        "env0" => Slot::Fixed(env[0]),
                        "env1" => Slot::Fixed(env[1]),
                        "env2" => Slot::Fixed(env[2]),
                        "probe" => Slot::Fixed(probe),
                        t => match texs.get(t) {
                            Some(t) => Slot::Fixed(*t),
                            None => continue,
                        },
                    };
                    pic.push((n.clone(), t));
                } else {
                    let v = if v.is_array() { fs(v) } else { vec![f(v)] };
                    if n == "emissive" {
                        emissive = Vec3::from_slice(&v);
                    } else {
                        num.push((n.clone(), v));
                    }
                }
            }
            key.insert(k.clone(), mats.len());
            mats.push(Mat { prog: us(&m["p"]), num, pic, double: m["side"].as_i64() == Some(2), name: m["name"].as_str().unwrap_or("").into(), emissive });
        }
        let mut ids = HashMap::new();
        for n in ["kern", "ticket", "buck", "curtain", "screen", "beam", "dust", "dn", "upm", "fin"] {
            ids.insert(n, *key.get(n).ok_or_else(|| format!("no {n}"))?);
        }

        // the lobby and the hall
        let mut meshes = vec![];
        let b = pack.get("shapes")?;
        for m in s["lobby"]["mesh"].as_array().into_iter().flatten() {
            let grp = us(&m["r"]);
            let k = format!("lob|{}{}{}", us(&m["m"]), m["k"].as_str().unwrap_or(""), grp);
            let Some(&mat) = key.get(&k) else { return Err(format!("no material {k}")) };
            let (vao, count, ty, centre, radius) = mesh(gl, &b, m, &[("c", 4)]);
            meshes.push(Mesh { vao, count, ty, centre, radius, mat, copies: 0, group: grp as u8, glass: mats[mat].name == "glass" });
        }
        // popcorn: thousands of corners from five kernels
        let (y, back) = y_up();
        let kern = &s["lobby"]["kern"];
        let geo = |k: usize| -> (Builder, Vec<u8>, i32) {
            let q = &kern["geo"][k];
            let (nv, p, n, ni, i) = (us(&q[0]), us(&q[1]), us(&q[2]), us(&q[3]), us(&q[4]));
            let turn = |o: usize| -> Vec<f32> { (0..nv).flat_map(|j| { let g = |k: usize| f32::from_le_bytes(b[o + j * 12 + k * 4..][..4].try_into().unwrap()); [g(0), g(2), -g(1)] }).collect() };
            let mut u = Builder::new();
            u.floats(0, 3, &turn(p));
            u.floats(1, 3, &turn(n));
            (u, b[i..i + ni * 2].to_vec(), ni as i32)
        };
        let rng = fastrand::Rng::with_seed(7);
        let mut rng2 = rng.clone();
        for k in 0..5 {
            let (u, i, ni) = geo(k);
            let vao = u.vao(gl, Some(&i));
            let (mut ms, mut cs) = (vec![], vec![]);
            for i in kern["inst"].as_array().into_iter().flatten().filter(|i| us(&i[7]) == k) {
                let v = fs(i);
                let m = Mat4::from_scale_rotation_translation(Vec3::splat(v[6]), Quat::from_euler(EulerRot::ZYX, v[5], v[4], v[3]), vec3(v[0], v[1], v[2]));
                ms.push(y * m * back);
                let boxed = v[2] > 1.33 && v[0] < -2.3;
                let h = if boxed { clamp((v[2] - 1.36) / 0.24, 0., 1.) } else { clamp((v[2] - 1.24) / 0.06, 0., 1.) };
                let l = (if boxed { 0.34 + 0.72 * h } else { 0.24 + 0.30 * h }) * (0.85 + rng2.f32() * 0.3);
                let y = rng2.f32() > 0.35;
                cs.extend([0.88 * l, if y { 0.72 } else { 0.62 } * l, if y { 0.42 } else { 0.22 } * l]);
            }
            let n = ms.len() as i32;
            let _ = unsafe { copies(gl, &ms, Some((10, 3, cs)), false) };
            meshes.push(Mesh { vao, count: ni, ty: glow::UNSIGNED_SHORT, centre: vec3(-2.7, 1.5, -10.), radius: 3., mat: ids["kern"], copies: n, group: 0, glass: false });
        }
        // the ones jumping under the lamp
        let pops = {
            let (u, i, ni) = geo(0);
            let vao = u.vao(gl, Some(&i));
            let buf = unsafe { copies(gl, &[Mat4::ZERO; 14], Some((10, 3, [1.1, 0.86, 0.48].repeat(14))), true) };
            meshes.push(Mesh { vao, count: ni, ty: glow::UNSIGNED_SHORT, centre: vec3(-2.7, 1.7, -10.1), radius: 1., mat: ids["kern"], copies: 14, group: 0, glass: false });
            (meshes.len() - 1, buf)
        };
        // the bucket you carry, full
        let bucket = {
            let prof = [[0.058, 0.], [0.0605, 0.004], [0.0855, 0.185], [0.0885, 0.19], [0.0855, 0.186], [0.060, 0.008f32]];
            let n = 40;
            let (mut p, mut nn, mut uv, mut ix) = (vec![], vec![], vec![], vec![]);
            for i in 0..=n {
                let a = i as f32 / n as f32 * 2. * PI;
                for (j, q) in prof.iter().enumerate() {
                    p.extend([q[0] * a.sin(), q[1], q[0] * a.cos()]);
                    let (l, r) = (prof[j.saturating_sub(1)], prof[(j + 1).min(5)]);
                    let d = glam::vec2(r[1] - l[1], l[0] - r[0]).normalize_or_zero();
                    nn.extend([d.x * a.sin(), d.y, d.x * a.cos()]);
                    uv.extend([i as f32 / n as f32, clamp(q[1] / 0.19, 0., 1.)]);
                }
            }
            for i in 0..n as u16 {
                for j in 0..5u16 {
                    let a = i * 6 + j;
                    ix.extend([a, a + 6, a + 1, a + 6, a + 7, a + 1]);
                }
            }
            let mut u = Builder::new();
            u.floats(0, 3, &p);
            u.floats(1, 3, &nn);
            u.floats(2, 2, &uv);
            (u.vao(gl, Some(bytes(&ix))), ix.len() as i32)
        };
        let mut corn = vec![];
        for k in 0..5 {
            let (u, i, ni) = geo(k);
            let vao = u.vao(gl, Some(&i));
            let (mut ms, mut cs) = (vec![], vec![]);
            for _ in 0..34 {
                let (a, r) = (rng2.f32() * 7., rng2.f32().sqrt() * 0.066);
                let p = vec3(a.cos() * r, 0.172 + (1. - (r / 0.072) * (r / 0.072)) * 0.050 * (0.5 + rng2.f32() * 0.5), a.sin() * r);
                ms.push(Mat4::from_scale_rotation_translation(Vec3::splat(0.013 + rng2.f32() * 0.006), Quat::from_euler(EulerRot::XYZ, rng2.f32() * 6., rng2.f32() * 6., 0.), p));
                let (b, y) = (0.40 + rng2.f32() * 0.26, rng2.f32() > 0.35);
                cs.extend([0.88 * b, if y { 0.72 } else { 0.6 } * b, if y { 0.42 } else { 0.2 } * b]);
            }
            unsafe { copies(gl, &ms, Some((10, 3, cs)), false) };
            corn.push((vao, ni, 34));
        }
        // the ticket, a slip of paper that can bend
        let slip = {
            let (mut p, mut n, mut uv, mut ix) = (vec![], vec![], vec![], vec![]);
            for i in 0..=12u16 {
                let u = i as f32 / 12.;
                let z = (u - 0.5) * (u - 0.5) * 0.02;
                for k in 0..2 {
                    p.extend([(u - 0.5) * 0.21, (k as f32 - 0.5) * 0.098, z]);
                    let t = glam::vec2(0.21, 0.04 * (u - 0.5)).normalize();
                    n.extend([-t.y, 0., t.x]);
                    uv.extend([u, k as f32]);
                }
                if i < 12 {
                    let a = i * 2;
                    ix.extend([a, a + 2, a + 1, a + 2, a + 3, a + 1]);
                }
            }
            let mut u = Builder::new();
            u.floats(0, 3, &p);
            u.floats(1, 3, &n);
            u.floats(2, 2, &uv);
            (u.vao(gl, Some(bytes(&ix))), ix.len() as i32)
        };

        // screen one
        let b = pack.get("shapes_room")?;
        let i = &r["info"];
        let v3 = |v: &Value| { let a = fs(v); vec3(a[0], a[1], a[2]) };
        let info = Info {
            spots: i["spots"].as_array().into_iter().flatten().map(|s| { let v = fs(s); [v[0], v[1], v[2], v[3], v[4]] }).collect(),
            sides: i["sides"].as_array().into_iter().flatten().map(|s| { let v = fs(s); [v[0], v[1], v[2], v[3], v[4], v[5]] }).collect(),
            piv: v3(&i["piv"]),
            up: f(&i["up"]),
            screen: fs(&i["screen"]).try_into().map_err(|_| "no screen")?,
            booth: v3(&i["booth"]),
            row0: f(&i["row0"]),
            pitch: f(&i["pitch"]),
            rise: f(&i["rise"]),
            rows: i["rows"].as_i64().unwrap_or(8) as i32,
            aisle: f(&i["ax"]),
        };
        for m in r["mesh"].as_array().into_iter().flatten() {
            let name = r["mats"][us(&m["m"])]["name"].as_str().unwrap_or("");
            let mat = if name == "screen" { ids["screen"] } else { let k = format!("room|{}{}", us(&m["m"]), m["k"].as_str().unwrap_or("")); *key.get(&k).ok_or_else(|| format!("no material {k}"))? };
            let (vao, count, ty, centre, radius) = mesh(gl, &b, m, &[("c", 4), ("s", 5), ("b", 6)]);
            meshes.push(Mesh { vao, count, ty, centre, radius, mat, copies: 0, group: 2, glass: false });
        }
        let stand = |s: &[f32]| Mat4::from_translation(vec3(s[0], s[2], -s[1]));
        let up = |s: &[f32]| { let p = vec3(info.piv.x, info.piv.z, -info.piv.y); stand(s) * Mat4::from_translation(p) * Mat4::from_rotation_x(info.up) * Mat4::from_translation(-p) };
        let mut seats = vec![];
        for (part, kind) in [("SBACK", 0), ("SPAN", 1), ("SSIDE", 2)] {
            for m in r["seat"][part].as_array().into_iter().flatten() {
                let k = format!("room|{}seat", us(&m["m"]));
                let mat = *key.get(&k).ok_or_else(|| format!("no material {k}"))?;
                let (vao, count, ty, ..) = mesh(gl, &b, m, &[("a", 7)]);
                let (ms, id): (Vec<Mat4>, Vec<f32>) = match kind {
                    0 => (info.spots.iter().map(|s| stand(s)).collect(), (0..96).map(|i| i as f32).collect()),
                    1 => (info.spots.iter().map(|s| up(s)).collect(), (0..96).map(|i| i as f32).collect()),
                    _ => (info.sides.iter().map(|s| stand(s)).collect(), info.sides.iter().map(|s| s[3] * 12. + s[5].min(5.) + if s[4] > 0. { 6. } else { 0. }).collect()),
                };
                let n = ms.len() as i32;
                let buf = unsafe { copies(gl, &ms, Some((8, 1, id)), kind == 1) };
                if kind == 1 {
                    seats.push((buf, [0.; 3]));
                }
                meshes.push(Mesh { vao, count, ty, centre: vec3(0., 1., -9.), radius: 99., mat, copies: n, group: 2, glass: false });
            }
        }
        // the curtain: the shader hangs it, this is just the cloth
        let curtain = [-1f32, 1.].map(|side| {
            let (n, m) = (900u32, 18u32);
            let (mut c, mut uv, mut ix) = (vec![], vec![], vec![]);
            for j in 0..=m {
                for i in 0..=n {
                    let k = j * (n + 1) + i;
                    c.extend([i as f32 / n as f32, j as f32 / m as f32, side]);
                    uv.extend([i as f32 / n as f32 * 5.32 * 1.8 / 0.8, -(j as f32) / m as f32 * 4.7 / 0.8]);
                    if i < n && j < m {
                        ix.extend([k, k + n + 1, k + n + 2, k, k + n + 2, k + 1]);
                    }
                }
            }
            let mut u = Builder::new();
            u.floats(0, 3, &vec![0.; c.len()]);
            u.floats(1, 3, &vec![1.; c.len()]);
            u.floats(2, 2, &uv);
            u.floats(9, 3, &c);
            (u.vao(gl, Some(bytes(&ix))), ix.len() as i32)
        }).to_vec();
        // light from the booth to the screen, and dust in it
        let (sw, sh, sz, sy) = (info.screen[0], info.screen[1], info.screen[2], info.screen[3]);
        let from = [info.booth.x, info.booth.z, -(info.booth.y - 0.1)];
        let beam = {
            let (mut p, mut q) = (vec![], vec![]);
            let at = |u: f32, w: f32| ([sw / 2. - u * sw, sz + w * sh, -(sy + 0.05)], u, w);
            let mut tri = |a: ([f32; 3], f32, f32), b: ([f32; 3], f32, f32)| {
                p.extend(from);
                p.extend(a.0);
                p.extend(b.0);
                q.extend([a.1, a.2, 0., a.1, a.2, 1., b.1, b.2, 1.]);
            };
            for i in 0..=16 {
                for j in 0..4 {
                    tri(at(i as f32 / 16., j as f32 / 4.), at(i as f32 / 16., (j + 1) as f32 / 4.));
                }
            }
            for j in 0..=8 {
                for i in 0..6 {
                    tri(at(i as f32 / 6., j as f32 / 8.), at((i + 1) as f32 / 6., j as f32 / 8.));
                }
            }
            let mut u = Builder::new();
            u.floats(0, 3, &p);
            u.floats(3, 3, &q);
            (u.vao(gl, None), p.len() as i32 / 3)
        };
        let dust = {
            let d: Vec<f32> = (0..520).flat_map(|_| [rng2.f32(), rng2.f32(), 0.05 + 0.75 * rng2.f32(), rng2.f32()]).collect();
            let mut u = Builder::new();
            u.floats(0, 3, &vec![0.; 520 * 3]);
            u.floats(3, 4, &d);
            (u.vao(gl, None), 520)
        };
        let quad = {
            let mut u = Builder::new();
            u.floats(0, 3, &[-1., -1., 0., 1., -1., 0., -1., 1., 0., 1., 1., 0.]);
            u.floats(1, 3, &[0., 0., 1.].repeat(4));
            u.floats(2, 2, &[0., 0., 1., 0., 0., 1., 1., 1.]);
            u.vao(gl, None)
        };
        let glow_ = gpu::prog(g, GLOW_V, GLOW_F)?;
        unsafe { gl.bind_vertex_array(None) };
        step(1.);
        Ok(Self { progs, mats, meshes, env, probe, kiosk, paper, board: None, posters: vec![], low, black, ids, seats, pops, quad, curtain, beam, dust, bucket, corn, slip, glow_, info, out: None, folded: None, taken: vec![], drawn: (0, 0), people: pack.has("x_doll_mesh").then(|| crate::doll::Wardrobe::load(g, pack)).transpose()?, here: vec![], best: 2, meter })
    }

    pub fn resize(&mut self, g: &Gpu, w: i32, h: i32, quality: u8) {
        let gl = &g.gl;
        if let Some(o) = self.out.take() {
            for c in [Some(o.main), o.mirror].into_iter().flatten().chain(o.down).chain(o.up) {
                c.free(gl);
            }
        }
        let half = |i: i32| (w >> i, h >> i);
        let plain = |i: i32| { let (a, b) = half(i); Canvas::new(g, a, b, HDR, 0, false) };
        self.best = quality;
        self.out = Some(Out {
            w,
            h,
            main: Canvas::new(g, w, h, HDR, [2, 4, 4][quality.min(2) as usize], true),
            mirror: (quality > 0).then(|| Canvas::new(g, w >> 1, h >> 1, HDR, if quality > 1 { 2 } else { 0 }, true)),
            down: (1..=6).map(plain).collect(),
            up: (1..=5).map(plain).collect(),
        });
    }

    fn dress(&self, gl: &Gl, m: usize, k: &Look, mirror: Option<Tex>, res: (f32, f32), film: Option<Tex>, view: &View) {
        let a = &self.mats[m];
        let p = &self.progs[a.prog];
        p.on(gl);
        for (n, v) in &a.num {
            p.set(gl, n, v);
        }
        for (n, t) in &a.pic {
            let t = match t {
                Slot::Fixed(t) => *t,
                Slot::Kiosk => self.kiosk,
                Slot::Ticket => self.paper,
            };
            p.tex(gl, n, Some(t.id));
        }
        // tonight's posters and the chalkboard go over what was packed
        if let Some(t) = a.name.strip_prefix("poster").and_then(|i| i.parse::<usize>().ok()).and_then(|i| self.posters.get(i).copied().flatten()).or(if a.name == "board" { self.board } else { None }) {
            p.tex(gl, "map", Some(t.id));
        }
        // lamps in the big room follow the house lights
        let (h, b) = (k.house, k.foot);
        let glow = if m == self.ids["kern"] || !k.in_room { 1. } else {
            match a.name.as_str() {
                "bulb" | "cove2" | "shell" => h,
                "footbulb" => b,
                "star" => (2.3 - 0.7 * h) / 1.6,
                _ => 1.,
            }
        };
        p.set(gl, "emissive", &(a.emissive * glow).to_array());
        view.set(gl, p, Mat4::IDENTITY);
        for (n, v) in [("uH", h), ("uB", b), ("uD", 1.), ("open", k.curtain), ("t", k.t), ("beam", k.beam), ("on", k.screen_on), ("uMirOn", mirror.is_some() as u8 as f32)] {
            p.set(gl, n, &[v]);
        }
        for (n, v) in ["uS0", "uS1", "uS2"].iter().zip(k.spill) {
            p.set(gl, n, &v.to_array());
        }
        p.set(gl, "uAmb", &k.amb.to_array());
        p.set(gl, "uRes", &[res.0, res.1]);
        p.tex(gl, "uMir", Some(mirror.unwrap_or(self.black).id));
        p.tex(gl, "film", Some(film.unwrap_or(self.black).id));
        p.tex(gl, "low", Some(self.low.id));
    }

    fn pass(&mut self, gl: &Gl, view: &View, k: &Look, mirror: Option<Tex>, res: (f32, f32), film: Option<Tex>, reflected: bool) {
        let (mut calls, mut tris) = (0, 0);
        unsafe {
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.depth_mask(true);
            gl.disable(glow::BLEND);
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);
            gl.front_face(glow::CCW);
            let b = k.booth.unwrap_or(Vec3::ZERO);
            gl.clear_color(b.x, b.y, b.z, 1.);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            if k.booth.is_some() {
                if let Some(p) = &self.people {
                    let who: Vec<_> = self.here.iter().map(|(i, l)| (&k.guests[*i], *l)).collect();
                    p.draw(gl, &who, view.view, view.proj, view.eye, self.best, self.best > 0, false);
                }
                return;
            }
            // nearest first: what's behind is never worked out
            let mut order: Vec<usize> = (0..self.meshes.len()).filter(|&i| { let m = &self.meshes[i]; (m.group == 2) == k.in_room && !m.glass && view.sees(m.centre, m.radius) }).collect();
            if reflected {
                order.retain(|&i| !matches!(self.mats[self.meshes[i].mat].name.as_str(), "checker" | "carpet"));
            }
            let far = |i: usize| { let m = &self.meshes[i]; (m.centre.distance(view.eye) - m.radius.min(4.)).max(0.) };
            order.sort_by(|&a, &b| far(a).total_cmp(&far(b)));
            let mut worn = usize::MAX;
            for i in order {
                let m = &self.meshes[i];
                if worn != m.mat {
                    self.dress(gl, m.mat, k, mirror, res, film, view);
                    if self.mats[m.mat].double { gl.disable(glow::CULL_FACE) } else { gl.enable(glow::CULL_FACE) }
                    worn = m.mat;
                }
                gl.bind_vertex_array(Some(m.vao));
                if m.copies > 0 {
                    gl.draw_elements_instanced(glow::TRIANGLES, m.count, m.ty, 0, m.copies);
                } else {
                    gl.draw_elements(glow::TRIANGLES, m.count, m.ty, 0);
                }
                calls += 1;
                tris += m.count as u32 / 3 * m.copies.max(1) as u32;
            }
            gl.disable(glow::CULL_FACE);
            if let Some(p) = &self.people {
                let who: Vec<_> = self.here.iter().map(|(i, l)| (&k.guests[*i], *l)).collect();
                if !who.is_empty() {
                    tris += p.draw(gl, &who, view.view, view.proj, view.eye, if reflected { 0 } else { self.best }, self.best > 0, !reflected && !k.in_room);
                }
            }
            if k.in_room {
                self.dress(gl, self.ids["curtain"], k, None, res, film, view);
                for (v, n) in &self.curtain {
                    gl.bind_vertex_array(Some(*v));
                    gl.draw_elements(glow::TRIANGLES, *n, glow::UNSIGNED_INT, 0);
                }
                gl.enable(glow::BLEND);
                gl.depth_mask(false);
                gl.blend_func_separate(glow::ONE, glow::ONE, glow::ZERO, glow::ONE);
                if let Some((at, o)) = k.lamp {
                    self.glow_.on(gl);
                    view.set(gl, &self.glow_, Mat4::IDENTITY);
                    self.glow_.set(gl, "at", &at.to_array());
                    self.glow_.set(gl, "size", &[0.8]);
                    self.glow_.set(gl, "o", &[o]);
                    gl.bind_vertex_array(Some(self.quad));
                    gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                }
                if k.beam > 0.002 {
                    self.dress(gl, self.ids["beam"], k, None, res, film, view);
                    gl.bind_vertex_array(Some(self.beam.0));
                    gl.draw_arrays(glow::TRIANGLES, 0, self.beam.1);
                    self.dress(gl, self.ids["dust"], k, None, res, film, view);
                    gl.bind_vertex_array(Some(self.dust.0));
                    gl.draw_arrays(glow::POINTS, 0, self.dust.1);
                }
                gl.disable(glow::BLEND);
                gl.depth_mask(true);
            } else if !reflected {
                gl.enable(glow::BLEND);
                gl.depth_mask(false);
                gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                gl.enable(glow::CULL_FACE);
                for m in self.meshes.iter().filter(|m| m.glass && view.sees(m.centre, m.radius)) {
                    self.dress(gl, m.mat, k, mirror, res, film, view);
                    gl.bind_vertex_array(Some(m.vao));
                    gl.draw_elements(glow::TRIANGLES, m.count, m.ty, 0);
                }
                gl.disable(glow::BLEND);
                gl.disable(glow::CULL_FACE);
                gl.depth_mask(true);
            }
            // in your hands
            if !reflected {
                if let Some(m) = k.ticket {
                    self.dress(gl, self.ids["ticket"], k, None, res, film, view);
                    view.set(gl, &self.progs[self.mats[self.ids["ticket"]].prog], m);
                    gl.bind_vertex_array(Some(self.slip.0));
                    gl.draw_elements(glow::TRIANGLES, self.slip.1, glow::UNSIGNED_SHORT, 0);
                }
                if let Some((m, full)) = k.bucket {
                    self.dress(gl, self.ids["buck"], k, None, res, film, view);
                    view.set(gl, &self.progs[self.mats[self.ids["buck"]].prog], m);
                    gl.bind_vertex_array(Some(self.bucket.0));
                    gl.draw_elements(glow::TRIANGLES, self.bucket.1, glow::UNSIGNED_SHORT, 0);
                    let s = 0.72 + 0.28 * full;
                    let c = m * Mat4::from_translation(vec3(0., -(1. - full) * 0.075, 0.)) * Mat4::from_scale(vec3(s, 1., s));
                    self.dress(gl, self.ids["kern"], k, None, res, film, view);
                    view.set(gl, &self.progs[self.mats[self.ids["kern"]].prog], c);
                    for (v, n, k) in &self.corn {
                        gl.bind_vertex_array(Some(*v));
                        gl.draw_elements_instanced(glow::TRIANGLES, *n, glow::UNSIGNED_SHORT, 0, *k);
                    }
                }
            }
            gl.bind_vertex_array(None);
        }
        self.drawn = (calls, tris);
    }

    /// One frame. `film` is the picture on the cinema screen, `onto` the finished frame (None: the window).
    pub fn draw(&mut self, g: &Gpu, k: &Look, film: Option<Tex>, onto: Option<&Canvas>, upside_down: bool) {
        let gl: &Gl = &g.gl;
        let Some(o) = self.out.take() else { return };
        // popcorn jumping under the lamp
        if !k.in_room {
            let m: Vec<f32> = (0..14).flat_map(|i| {
                let fi = i as f32;
                let p = (k.t * (0.8 + (i % 3) as f32 * 0.13) + fi * 0.41) % 1.9;
                let a = fi * 2.39;
                let h = if p < 0.55 { 0.36 * 4. * (p / 0.55) * (1. - p / 0.55) } else { -1. };
                Mat4::from_scale_rotation_translation(Vec3::splat(if h >= 0. { 0.0145 } else { 0. }), Quat::from_euler(EulerRot::XYZ, p * 9. + fi, p * 7., 0.), vec3(-2.72 + a.cos() * 0.20 * (0.3 + p), 1.62 + h * (0.6 + (i % 4) as f32 * 0.13), -10.11 + a.sin() * 0.13 * (0.3 + p))).to_cols_array()
            }).collect();
            unsafe {
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.pops.1));
                gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, bytes(&m));
            }
        }
        // your seat folds down as you sit
        if self.folded != k.seat || self.taken != k.taken {
            let put = |i: usize, up: f32| {
                let s = self.info.spots[i];
                let p = vec3(self.info.piv.x, self.info.piv.z, -self.info.piv.y);
                let m = Mat4::from_translation(vec3(s[0], s[2], -s[1])) * Mat4::from_translation(p) * Mat4::from_rotation_x(self.info.up * up) * Mat4::from_translation(-p);
                for (b, _) in &self.seats {
                    unsafe {
                        gl.bind_buffer(glow::ARRAY_BUFFER, Some(*b));
                        gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, (i * 64) as i32, bytes(&m.to_cols_array()));
                    }
                }
            };
            if let Some((i, _)) = self.folded.filter(|a| k.seat.is_none_or(|b| b.0 != a.0)) {
                put(i, 1.);
            }
            for &i in self.taken.iter().filter(|i| !k.taken.contains(i)) {
                put(i, 1.);
            }
            for &i in &k.taken {
                put(i, 0.);
            }
            if let Some((i, u)) = k.seat {
                put(i, u);
            }
            self.folded = k.seat;
            self.taken = k.taken.clone();
        }
        let res = (o.w as f32, o.h as f32);
        let view = View::new(k, res.0 / res.1);
        // who's in sight, and what light they're in
        self.here.clear();
        if let Some(p) = &self.people {
            let mut near: Vec<(usize, f32)> = k.guests.iter().enumerate().filter(|(_, d)| view.sees(d.at + Vec3::Y * 0.6, 1.1)).map(|(i, d)| (i, d.at.distance(view.eye))).collect();
            near.sort_by(|a, b| a.1.total_cmp(&b.1));
            let lit: Vec<_> = near.iter().map(|&(i, _)| (i, if k.booth.is_some() { crate::doll::Light::six([vec3(0.50, 0.47, 0.43), vec3(0.95, 0.92, 0.86), vec3(1.25, 1.20, 1.10), vec3(0.40, 0.36, 0.32), vec3(1.15, 1.09, 1.0), vec3(0.35, 0.33, 0.31)]) } else if k.in_room { self.seat_light(k, k.guests[i].at) } else { p.meter.at(k.guests[i].at + Vec3::Y * 0.7) })).collect();
            let who: Vec<_> = lit.iter().map(|(i, l)| (&k.guests[*i], *l)).collect();
            if !who.is_empty() {
                p.cast(gl, &who);
            }
            self.here = lit;
        }
        let mut mir = None;
        if let Some(c) = o.mirror.as_ref().filter(|_| !k.in_room) {
            c.on(gl);
            self.pass(gl, &view.mirrored(0.006), k, None, res, film, true);
            c.done(gl);
            mir = Some(c.tex);
        }
        o.main.on(gl);
        self.pass(gl, &view, k, mir, res, film, false);
        o.main.done(gl);
        // glow around bright things, film, grade
        unsafe {
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::BLEND);
            gl.bind_vertex_array(Some(self.quad));
            let dn = &self.progs[self.mats[self.ids["dn"]].prog];
            let mut s = o.main.tex;
            for (i, c) in o.down.iter().enumerate() {
                dn.on(gl);
                c.on(gl);
                dn.tex(gl, "a", Some(s.id));
                dn.set(gl, "p", &[1. / s.w as f32, 1. / s.h as f32]);
                dn.set(gl, "k", &[(i == 0) as u8 as f32]);
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                s = c.tex;
            }
            let up = &self.progs[self.mats[self.ids["upm"]].prog];
            let mut b = o.down[5].tex;
            for i in (0..5).rev() {
                up.on(gl);
                o.up[i].on(gl);
                up.tex(gl, "a", Some(b.id));
                up.tex(gl, "b", Some(o.down[i].tex.id));
                up.set(gl, "p", &[1. / b.w as f32, 1. / b.h as f32]);
                up.set(gl, "k", &[0.95]);
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                b = o.up[i].tex;
            }
            let fin = &self.progs[self.mats[self.ids["fin"]].prog];
            match onto {
                Some(c) => c.on(gl),
                None => {
                    gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                    gl.viewport(0, 0, o.w, o.h);
                }
            }
            fin.on(gl);
            fin.tex(gl, "a", Some(o.main.tex.id));
            fin.tex(gl, "b", Some(b.id));
            fin.set(gl, "t", &[k.t % 60.]);
            fin.set(gl, "r", &[res.0, res.1]);
            fin.set(gl, "fade", &[k.fade]);
            fin.set(gl, "ex", &[k.exposure]);
            fin.set(gl, "flip", &[upside_down as u8 as f32]);
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.bind_vertex_array(None);
        }
        self.out = Some(o);
    }

    /// the last picture before the film look goes on: linear light, rows from the bottom
    pub fn plain(&self, g: &Gpu) -> Vec<f32> {
        let Some(o) = &self.out else { return vec![] };
        let mut v = vec![0f32; (o.w * o.h * 4) as usize];
        unsafe {
            g.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(o.main.fbo()));
            let b = std::slice::from_raw_parts_mut(v.as_mut_ptr() as *mut u8, v.len() * 4);
            g.gl.read_pixels(0, 0, o.w, o.h, glow::RGBA, glow::FLOAT, glow::PixelPackData::Slice(Some(b)));
        }
        v
    }

    /// the light on someone in the big room: the nearest seat's meter, by what's on right now
    fn seat_light(&self, k: &Look, at: Vec3) -> crate::doll::Light {
        let d = |s: &[f32; 5]| (s[0] - at.x).powi(2) + (s[1] + at.z).powi(2);
        let i = (0..self.meter.len().min(self.info.spots.len())).min_by(|&a, &b| d(&self.info.spots[a]).total_cmp(&d(&self.info.spots[b]))).unwrap_or(0);
        let side = |j: usize| {
            let v = &self.meter[i][j];
            (vec3(v[0], v[1], v[2]) * 1.35 + vec3(0.045, 0.031, 0.020)) * k.house + vec3(1.18, 0.78, 0.46) * v[6] * k.foot + vec3(1.1, 0.80, 0.56) * v[7] + k.spill[0] * v[3] + k.spill[1] * v[4] + k.spill[2] * v[5]
        };
        // the meter's sides are Blender's: +x -x +y -y +z -z, and its +y is our -z
        crate::doll::Light::six([side(0), side(1), side(4), side(5), side(3), side(2)])
    }

    pub fn env(&self) -> usize {
        self.env.len() + self.probe.w as usize
    }
}

/// Your eyes
pub struct View {
    view: Mat4,
    proj: Mat4,
    pub eye: Vec3,
    planes: [Vec4; 5],
}

impl View {
    pub fn new(k: &Look, aspect: f32) -> Self {
        let world = Mat4::from_rotation_translation(Quat::from_euler(EulerRot::YXZ, k.yaw, k.pitch, k.roll), k.eye);
        Self::from(world.inverse(), Mat4::perspective_rh_gl(k.fov.to_radians(), aspect, 0.04, 60.), k.eye)
    }
    fn from(view: Mat4, proj: Mat4, eye: Vec3) -> Self {
        let m = (proj * view).transpose();
        let n = |p: Vec4| p / p.truncate().length();
        let w = m.w_axis;
        Self { view, proj, eye, planes: [n(w + m.x_axis), n(w - m.x_axis), n(w + m.y_axis), n(w - m.y_axis), n(w + m.z_axis)] }
    }
    fn sees(&self, c: Vec3, r: f32) -> bool {
        self.planes.iter().all(|p| p.dot(c.extend(1.)) > -r)
    }
    /// From under the floor, looking up: what a polished floor shows. Nothing below `y` is drawn.
    fn mirrored(&self, y: f32) -> Self {
        let s = Mat4::from_scale(vec3(1., -1., 1.));
        let view = s * self.view * s;
        // the near edge of the picture is laid along the floor
        let plane = view.inverse().transpose() * Vec4::new(0., 1., 0., -y);
        let mut p = self.proj;
        let q = p.inverse() * Vec4::new(plane.x.signum(), plane.y.signum(), 1., 1.);
        let c = plane * (2. / plane.dot(q));
        let row = c - Vec4::new(p.x_axis.w, p.y_axis.w, p.z_axis.w, p.w_axis.w);
        p.x_axis.z = row.x;
        p.y_axis.z = row.y;
        p.z_axis.z = row.z;
        p.w_axis.z = row.w;
        let eye = vec3(self.eye.x, -self.eye.y, self.eye.z);
        // (seen things are picked with the plain view: the tilted one has no sensible far end)
        let mut v = Self::from(view, self.proj, eye);
        v.proj = p;
        v
    }
    fn set(&self, gl: &Gl, p: &Prog, model: Mat4) {
        let mv = self.view * model;
        p.set(gl, "modelMatrix", &model.to_cols_array());
        p.set(gl, "viewMatrix", &self.view.to_cols_array());
        p.set(gl, "projectionMatrix", &self.proj.to_cols_array());
        p.set(gl, "modelViewMatrix", &mv.to_cols_array());
        p.set(gl, "normalMatrix", &Mat3::from_mat4(mv).inverse().transpose().to_cols_array());
        p.set(gl, "cameraPosition", &self.eye.to_array());
    }
}
