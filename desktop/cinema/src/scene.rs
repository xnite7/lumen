//! The building itself: the lobby, screen one and everything in them, drawn with the light worked out beforehand.
use crate::gpu::{self, Canvas, Gl, Gpu, Kind, Prog, Tex};
use crate::pack::Pack;
use glam::{EulerRot, Mat3, Mat4, Quat, Vec3, Vec4, vec3};
use glow::HasContext;
use serde_json::Value;
use std::collections::HashMap;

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
    /// the fire in the lobby: how high it's burning just now
    pub fire: f32,
    /// a tap's running: which one (how far across)
    pub tap: Option<f32>,
    /// somebody's just taken your picture
    pub flash: f32,
    /// the ticket: where it is, if it's out
    pub ticket: Option<Mat4>,
    /// popcorn between his fingers
    pub pinch: Option<Mat4>,
    /// popcorn that's been thrown: where each bit is, and which kernel it is
    pub loose: Vec<(Mat4, usize)>,
    /// the film's just finished: they liked it (0 to 1)
    pub applause: f32,
    /// little lamps: where, how big, how bright
    pub sparks: Vec<(Vec3, f32, f32)>,
    /// what's coming down in the street: nothing, snow, rain
    pub sky: u8,
    /// what he's got from the counter: where it is, how much of it's left
    pub snack: Option<(crate::visit::Snack, Mat4, f32)>,
    /// and what anyone else is holding (`true`: only to be seen in a mirror)
    pub held: Vec<(crate::visit::Snack, Mat4, f32, bool)>,
    /// friends' names, and what they've just said
    pub tags: std::sync::Arc<Vec<crate::tags::Tag>>,
    /// seat number and how far up it's folded (1 is up)
    pub seat: Option<(usize, f32)>,
    /// the lamp at the end of your row
    pub lamp: Option<(Vec3, f32)>,
    /// nothing but the people, in front of one flat colour
    pub booth: Option<Vec3>,
    /// seats that other people are sitting in
    pub taken: Vec<usize>,
    /// everyone here
    pub guests: Vec<crate::doll::Guest>,
    /// him: where he is and what he's up to
    pub you: crate::visit::You,
    /// how much the film has hold of you (0 to 1): the rest of the room steps back
    pub focus: f32,
    /// how far the black cloth round the picture is open, from the middle: across, and up (a half is all of it)
    pub mask: (f32, f32),
}

impl Default for Look {
    fn default() -> Self {
        Self {
            t: 0., eye: vec3(0., 1.63, -1.), yaw: 0., pitch: 0., roll: 0., fov: 62., in_room: false, house: 1., foot: 1., curtain: 0., spill: [Vec3::ZERO; 3], screen_on: 0., beam: 0., reel: Reel::None,
            amb: Vec3::ONE, exposure: 1., fade: 1., fire: 0., tap: None, flash: 0., mask: (0.5, 0.5), ticket: None, pinch: None, loose: vec![], applause: 0., sparks: vec![], sky: 0, snack: None, held: vec![], tags: Default::default(), seat: None, lamp: None, booth: None, taken: vec![], guests: vec![], you: Default::default(), focus: 0.,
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
    /// how far across the seats go, where the wall beside the stairs is, and how far back that runs
    pub aisle: f32,
    pub bar: f32,
    pub pend: f32,
    /// where the first step is, and how wide and how long the room is
    pub first: f32,
    pub wide: f32,
    pub deep: f32,
    /// it isn't as wide on the left: how far the wall is
    pub left: f32,
}

pub struct Scene {
    progs: Vec<Prog>,
    mats: Vec<Mat>,
    meshes: Vec<Mesh>,
    env: [Tex; 3],
    probe: Tex,
    pub kiosk: Tex,
    pub paper: Tex,
    /// what's on every screen in the building tonight, by its name
    pub screens: HashMap<String, Tex>,
    pub low: Tex,
    black: Tex,
    ids: HashMap<&'static str, usize>,
    seats: Vec<(glow::Buffer, [f32; 3])>,
    quad: glow::VertexArray,
    pub tags: crate::tags::Tags,
    curtain: Vec<(glow::VertexArray, i32)>,
    beam: (glow::VertexArray, i32),
    dust: (glow::VertexArray, i32),
    corn: crate::corn::Corn,
    snacks: Option<crate::snacks::Snacks>,
    /// the restroom mirror: which of the pieces it is, and how it's drawn
    glass: Option<usize>,
    silver: Prog,
    water: Prog,
    slip: (glow::VertexArray, i32),
    glow_: Prog,
    snow_: (Prog, glow::VertexArray),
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
    wall: Option<Canvas>,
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

/// The building's shaders come out of the pack as they were made. These bits have been changed since.
fn tuned(s: &str) -> String {
    let mut o = s.to_string();
    let mut swap = |a: &str, b: &str| {
        if o.contains(a) {
            o = o.replace(a, b);
        }
    };
    // a brighter lamp in the projector: dark and middling parts of the picture come up, whites stay where they are
    swap("(1.-dot(d,d)*.35)", "(1.-dot(d,d)*.16)");
    swap("vec3 f=pow(clamp(raw/2.15*1.02+g*.006,0.,1.),vec3(1./2.2));", "vec3 q=clamp(raw/2.15*1.02-.0012,0.,1.);q=q*1.55/(1.+q*.55);q=mix(vec3(dot(q,vec3(.25,.65,.10))),q,1.05);vec3 f=pow(clamp(q+g*.004,0.,1.),vec3(1./2.2));");
    // (film grain, a pinch of it: hardly any in the dark, where it only looks like a bad camera)
    swap("c+=n*.040*(1.-l*.75);c=mix(vec3(.030,.021,.018),vec3(1.),c);", "c+=n*.036*clamp(r.y/1080.,.45,1.)*(.22+1.1*l)*(1.-l*.72);c=mix(vec3(.019,.0135,.012),vec3(1.),c);");
    // glass shows what's round it, but a lamp in it is never as bright as the lamp
    swap("vec4(reflectedLight.indirectSpecular*1.2,.035)", "vec4(reflectedLight.indirectSpecular*1.2/(1.+15.*max(reflectedLight.indirectSpecular.r,max(reflectedLight.indirectSpecular.g,reflectedLight.indirectSpecular.b))),.035)");
    // black cloth comes in to frame a film that isn't as wide as the screen (or as tall)
    swap("uniform float on,uH,uB;void main(){","uniform float on,uH,uB;uniform vec2 mask;void main(){");
    swap("*on*2.15*(1.-dot(d,d)*.16)+vec3(.9,.72,.5)*(.10*uH+.02*uB)*(1.-.88*on)+on*vec3(.0035,.0036,.004),1.-on);", "*on*2.15*(1.-dot(d,d)*.16)+vec3(.9,.72,.5)*(.10*uH+.02*uB)*(1.-.88*on)+on*vec3(.0035,.0036,.004),1.-on);vec2 o_=abs(d)-mask;vec2 k_=smoothstep(vec2(0.),fwidth(d)*1.2+.0004,o_);float m_=max(k_.x,k_.y);if(m_>0.){float f_=.5+.5*sin(v.x*420.+sin(v.y*7.)*.8);float r_=max(o_.x,o_.y);vec3 b_=vec3(.95,.78,.60)*(.0016+.0050*uH+.0012*uB)*(.55+.75*f_*f_)+vec3(.0010,.0010,.0011)*on*smoothstep(.03,.0,r_);pc_fragColor=mix(pc_fragColor,vec4(b_,1.),m_);}");
    // and while you're watching, the room round it goes quieter, the sides most
    swap("uniform float t,fade,ex;", "uniform float t,fade,ex,focus;");
    swap("if(mk>.003){", "c*=1.-focus*(.20+.28*smoothstep(.22,.50,abs(d.x)));if(mk>.003){");
    o
}

const GLOW_V: &str = "#version 300 es\nprecision highp float;in vec3 position;in vec2 uv;uniform mat4 viewMatrix,projectionMatrix;uniform vec3 at;uniform float size;out vec2 v;void main(){v=uv*2.-1.;vec4 p=viewMatrix*vec4(at,1.);p.xy+=position.xy*.5*size;gl_Position=projectionMatrix*p;}";
const GLOW_F: &str = "#version 300 es\nprecision highp float;in vec2 v;uniform float o;out vec4 c;void main(){float r=length(v);float a=mix(.55,.16,smoothstep(0.,.07,r));a=mix(a,.045,smoothstep(.07,.22,r));a=mix(a,.010,smoothstep(.22,.55,r));a*=1.-smoothstep(.55,1.,r);vec3 k=mix(vec3(1.,.52,.16),vec3(1.,.36,.07),smoothstep(0.,.5,r));c=vec4(k*a*o,0.);}";

/// snow, out in the street: each flake falls in its own time and drifts about (or rain: streaks, straight down)
const SNOW_V: &str = "#version 300 es\nprecision highp float;layout(location=0)in vec4 d;uniform mat4 viewMatrix,projectionMatrix;uniform float t,tall,rain;out float a;void main(){if(rain>.5){float f=fract(d.y+t*(1.35+.5*d.w));vec3 p=vec3((d.x-.5)*12.+(f-.5)*.35,3.9-f*4.,.32+d.z*4.6);vec4 q=viewMatrix*vec4(p,1.);gl_Position=projectionMatrix*q;float s=(.16+.10*d.w)*tall/max(-q.z,.3);gl_PointSize=clamp(s,4.,90.);a=(.35+.65*fract(d.w*3.1))*smoothstep(0.,.05,f);return;}float f=fract(d.y+t*(.035+.040*d.w));vec3 p=vec3((d.x-.5)*12.+sin(t*(.5+d.w)+d.x*40.)*.16+sin(t*.23+d.z*9.)*.25,3.9-f*4.0,.32+d.z*4.6);vec4 q=viewMatrix*vec4(p,1.);gl_Position=projectionMatrix*q;float s=(.016+.024*fract(d.w*7.3))*tall/max(-q.z,.3);gl_PointSize=clamp(s,1.4,26.);a=min(1.,s/1.4)*smoothstep(0.,.05,f)*(.45+.55*fract(d.w*3.1));}";
const SNOW_F: &str = "#version 300 es\nprecision highp float;in float a;uniform float rain;out vec4 c;void main(){if(rain>.5){vec2 q=gl_PointCoord*2.-1.;float l=1.-smoothstep(.0,.055,abs(q.x-q.y*.05));l*=1.-q.y*q.y;l*=a*.22;c=vec4(vec3(.52,.60,.74)*l,l*.5);return;}float r=length(gl_PointCoord*2.-1.);float k=(1.-smoothstep(.35,1.,r))*a;c=vec4(vec3(.52,.58,.72)*k,k*.8);}";

/// a mirror on a wall: what was seen from the other side of it, laid back over it
const SILVER_V: &str = "#version 300 es\nprecision highp float;layout(location=0)in vec3 position;uniform mat4 viewMatrix,projectionMatrix;void main(){gl_Position=projectionMatrix*viewMatrix*vec4(position,1.);}";
const SILVER_F: &str = "#version 300 es\nprecision highp float;uniform sampler2D map;uniform vec2 res;out vec4 c;void main(){vec2 u=gl_FragCoord.xy/res;c=vec4(texture(map,vec2(1.-u.x,u.y)).rgb*vec3(.90,.93,.91),1.);}";
/// water out of a tap: a strip that always faces you, never still
const WATER_V: &str = "#version 300 es\nprecision highp float;layout(location=0)in vec3 position;uniform mat4 viewMatrix,projectionMatrix;uniform vec3 at;uniform float tall;out vec2 v;void main(){v=position.xy;vec3 side=normalize(vec3(viewMatrix[0][0],0.,viewMatrix[2][0]));vec3 p=at+side*position.x*.011+vec3(0.,(position.y*.5-.5)*tall,0.);gl_Position=projectionMatrix*viewMatrix*vec4(p,1.);}";
const WATER_F: &str = "#version 300 es\nprecision highp float;in vec2 v;uniform float t;out vec4 c;void main(){float w=.62+.16*sin(v.y*9.+t*31.)+.10*sin(v.y*23.-t*47.);float e=smoothstep(w,w-.35,abs(v.x));float s=smoothstep(.30,.0,abs(v.x+.25*sin(v.y*6.+t*19.)));float a=e*(.16+.34*s);c=vec4(vec3(.86,.96,.95)*a*1.15,a);}";
/// where that mirror is
const FLAKES: usize = 700;
const MIRROR: f32 = -13.018;
/// the restrooms are a room of their own: nothing of them shows from the lobby
const REST: u8 = 3;
fn in_rest(e: Vec3) -> bool {
    e.x > 5.9 && e.x < 10.4 && e.z < -9.0
}

impl Scene {
    /// Everything out of the pack and onto the graphics card. `step` hears how far along it is (0 to 1).
    pub fn load(g: &Gpu, pack: &Pack, step: &mut dyn FnMut(f32)) -> Result<Self, String> {
        let gl: &Gl = &g.gl;
        let s: Value = serde_json::from_slice(&pack.get("scene")?).map_err(|e| e.to_string())?;
        // shaders go off to the driver first: it builds them while the pictures load
        let building: Vec<_> = s["progs"].as_array().ok_or("no shaders")?.iter().map(|p| gpu::build(g, p[0].as_str().unwrap_or(""), &tuned(p[1].as_str().unwrap_or("")))).collect::<Result<_, _>>()?;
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
        let chairs = r["info"]["spots"].as_array().map_or(0, |a| a.len());
        let mut pr: Vec<f32> = Vec::with_capacity(18 * chairs * 4);
        let mut meter = vec![[[0f32; 8]; 6]; chairs];
        for i in 0..chairs {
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
        let probe = gpu::floats(g, bytes(&pr), 18, chairs as i32, false);

        // popcorn: where each kernel in the lobby lies (Blender's up is away)
        let old: Vec<[f32; 8]> = s["lobby"]["kern"]["inst"].as_array().into_iter().flatten().map(|i| { let v = fs(i); [v[0], v[2], -v[1], v[3], v[4], v[5], v[6], v[7]] }).collect();
        let corn = crate::corn::Corn::new(g, &crate::paint::Fonts::new(pack)?, &old)?;
        // (the tubs on the counter are the same ones)
        texs.insert("t38".into(), corn.paper);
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
        for n in ["ticket", "curtain", "screen", "beam", "dust", "dn", "upm", "fin"] {
            ids.insert(n, *key.get(n).ok_or_else(|| format!("no {n}"))?);
        }

        // the lobby and the hall
        let (mut meshes, mut glass) = (vec![], None);
        let b = pack.get("shapes")?;
        for m in s["lobby"]["mesh"].as_array().into_iter().flatten() {
            let grp = us(&m["r"]);
            let k = format!("lob|{}{}{}", us(&m["m"]), m["k"].as_str().unwrap_or(""), grp);
            let Some(&mat) = key.get(&k) else { return Err(format!("no material {k}")) };
            let (vao, count, ty, centre, radius) = mesh(gl, &b, m, &[("c", 4)]);
            if grp as u8 == REST && mats[mat].name == "mirror" {
                glass = Some(meshes.len());
            }
            meshes.push(Mesh { vao, count, ty, centre, radius, mat, copies: 0, group: grp as u8, glass: mats[mat].name == "glass" });
        }
        let mut rng2 = fastrand::Rng::with_seed(7);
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
            first: f(&i["y0"]),
            bar: f(&i["bar"]),
            pend: f(&i["pend"]),
            wide: f(&i["hw"]),
            deep: f(&i["dep"]),
            left: f(&i["left"]),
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
                    0 => (info.spots.iter().map(|s| stand(s)).collect(), (0..chairs).map(|i| i as f32).collect()),
                    1 => (info.spots.iter().map(|s| up(s)).collect(), (0..chairs).map(|i| i as f32).collect()),
                    _ => (info.sides.iter().map(|s| stand(s)).collect(), info.sides.iter().map(|s| s[3] * crate::show::ACROSS as f32 + s[5]).collect()),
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
                        // (the two halves are mirror images: both have to face the seats)
                        ix.extend(if side > 0. { [k, k + n + 1, k + n + 2, k, k + n + 2, k + 1] } else { [k, k + n + 2, k + n + 1, k, k + 1, k + n + 2] });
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
        let snow_ = (gpu::prog(g, SNOW_V, SNOW_F)?, {
            let mut r = fastrand::Rng::with_seed(24);
            let v: Vec<f32> = (0..FLAKES * 4).map(|_| r.f32()).collect();
            let mut b = Builder::new();
            b.floats(0, 4, &v);
            b.vao(gl, None)
        });
        unsafe { gl.bind_vertex_array(None) };
        step(1.);
        let tags = crate::tags::Tags::new(g, quad)?;
        Ok(Self { tags, progs, mats, meshes, env, probe, kiosk, paper, screens: HashMap::new(), low, black, ids, seats, quad, curtain, beam, dust, corn, snacks: pack.has("x_snacks").then(|| crate::snacks::Snacks::new(g, pack)).transpose()?, glass, silver: gpu::prog(g, SILVER_V, SILVER_F)?, water: gpu::prog(g, WATER_V, WATER_F)?, slip, glow_, snow_, info, out: None, folded: None, taken: vec![], drawn: (0, 0), people: pack.has("x_doll_mesh").then(|| crate::doll::Wardrobe::load(g, pack)).transpose()?, here: vec![], best: 2, meter })
    }

    pub fn resize(&mut self, g: &Gpu, w: i32, h: i32, quality: u8) {
        let gl = &g.gl;
        if let Some(o) = self.out.take() {
            for c in [Some(o.main), o.mirror, o.wall].into_iter().flatten().chain(o.down).chain(o.up) {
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
            wall: (quality > 0).then(|| Canvas::new(g, w * 3 / 4, h * 3 / 4, HDR, if quality > 1 { 4 } else { 2 }, true)),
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
        // the screens on the walls show what's on tonight
        if let Some(t) = self.screens.get(&a.name) {
            p.tex(gl, "map", Some(t.id));
            p.tex(gl, "emissiveMap", Some(t.id));
        }
        // lamps in the big room follow the house lights
        let (h, b) = (k.house, k.foot);
        let glow = if !k.in_room { 1. } else {
            match a.name.as_str() {
                "cove2" => h * h * (0.4 + 0.6 * h),
                "bulb" | "shell" | "shade" | "dome" => h,
                "footbulb" => b,
                "star" => (2.3 - 0.7 * h) / 1.6,
                _ => 1.,
            }
        };
        p.set(gl, "emissive", &(a.emissive * glow).to_array());
        view.set(gl, p, Mat4::IDENTITY);
        for (n, v) in [("uH", h), ("uB", b), ("uD", 1. + 1.4 * (1. - h)), ("open", k.curtain), ("t", k.t), ("beam", k.beam), ("on", k.screen_on), ("uMirOn", mirror.is_some() as u8 as f32)] {
            p.set(gl, n, &[v]);
        }
        for (n, v) in ["uS0", "uS1", "uS2"].iter().zip(k.spill) {
            p.set(gl, n, &v.to_array());
        }
        p.set(gl, "mask", &[k.mask.0, k.mask.1]);
        p.set(gl, "uAmb", &k.amb.to_array());
        p.set(gl, "uRes", &[res.0, res.1]);
        p.tex(gl, "uMir", Some(mirror.unwrap_or(self.black).id));
        p.tex(gl, "film", Some(film.unwrap_or(self.black).id));
        p.tex(gl, "low", Some(self.low.id));
    }

    fn pass(&mut self, gl: &Gl, view: &View, k: &Look, mirror: Option<Tex>, res: (f32, f32), film: Option<Tex>, reflected: u8, wall: Option<Tex>) {
        // (1: up from under a polished floor, 2: back out of the mirror on the wall)
        let from = reflected;
        let reflected = reflected > 0;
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
                    p.draw(gl, &who, view.view, view.proj, view.eye, self.best, self.best > 0, 0.);
                }
                return;
            }
            // (the restrooms are only there from the hall, and from in there the lobby isn't)
            let within = !k.in_room && in_rest(k.eye);
            let near = !k.in_room && k.eye.x < 13.5;
            // nearest first: what's behind is never worked out
            let mut order: Vec<usize> = (0..self.meshes.len()).filter(|&i| { let m = &self.meshes[i]; (m.group == 2) == k.in_room && !m.glass && self.mats[m.mat].name != "fire" && Some(i) != self.glass.filter(|_| reflected || wall.is_some()) && (m.group != REST || near) && (m.group != 0 || !within) && view.sees(m.centre, m.radius) }).collect();
            if from == 1 {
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
            if !k.in_room && !within {
                self.corn.lobby(gl, view.view, view.proj, view.eye);
            }
            gl.disable(glow::CULL_FACE);
            if let Some(p) = &self.people {
                let who: Vec<_> = self.here.iter().map(|(i, l)| (&k.guests[*i], *l)).filter(|(g, _)| g.seen != if reflected { 1 } else { 2 }).collect();
                if !who.is_empty() {
                    tris += p.draw(gl, &who, view.view, view.proj, view.eye, if reflected { 0 } else { self.best }, self.best > 0, if reflected { 0. } else if k.in_room { 0.50 } else { 1.25 });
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
                if let (Some(t), Some(m)) = (wall, self.glass.map(|i| &self.meshes[i])) {
                    let p = &self.silver;
                    p.on(gl);
                    p.set(gl, "viewMatrix", &view.view.to_cols_array());
                    p.set(gl, "projectionMatrix", &view.proj.to_cols_array());
                    p.set(gl, "res", &[res.0, res.1]);
                    p.tex(gl, "map", Some(t.id));
                    gl.bind_vertex_array(Some(m.vao));
                    gl.draw_elements(glow::TRIANGLES, m.count, m.ty, 0);
                }
                gl.enable(glow::BLEND);
                gl.depth_mask(false);
                gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                if k.fire > 0. && !within {
                    // the flames are only light: nothing's hidden behind them
                    gl.blend_func_separate(glow::ONE, glow::ONE, glow::ZERO, glow::ONE);
                    for m in self.meshes.iter().filter(|m| self.mats[m.mat].name == "fire" && view.sees(m.centre, m.radius)) {
                        self.dress(gl, m.mat, k, None, res, film, view);
                        gl.bind_vertex_array(Some(m.vao));
                        gl.draw_elements(glow::TRIANGLES, m.count, m.ty, 0);
                    }
                    gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                    // what the flames throw about
                    self.glow_.on(gl);
                    view.set(gl, &self.glow_, Mat4::IDENTITY);
                    gl.bind_vertex_array(Some(self.quad));
                    for (at, size, o) in [([-5.12, 0.36, -6.0], 1.5, 0.55), ([-4.9, 0.30, -6.0], 3.6, 0.42)] {
                        self.glow_.set(gl, "at", &at);
                        self.glow_.set(gl, "size", &[size * (0.94 + 0.06 * k.fire)]);
                        self.glow_.set(gl, "o", &[o * k.fire]);
                        gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                    }
                    // the lamps on the tree
                    for (at, size, o) in &k.sparks {
                        self.glow_.set(gl, "at", &at.to_array());
                        self.glow_.set(gl, "size", &[*size]);
                        self.glow_.set(gl, "o", &[*o]);
                        gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                    }
                }
                if k.sky > 0 && from == 0 && view.sees(vec3(0., 1.5, 1.8), 3.0) {
                    gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                    let (p, vao) = &self.snow_;
                    p.on(gl);
                    p.set(gl, "viewMatrix", &view.view.to_cols_array());
                    p.set(gl, "projectionMatrix", &view.proj.to_cols_array());
                    p.set(gl, "t", &[k.t]);
                    p.set(gl, "rain", &[(k.sky == 2) as u8 as f32]);
                    p.set(gl, "tall", &[res.1 * view.proj.y_axis.y * 0.5]);
                    gl.bind_vertex_array(Some(*vao));
                    gl.draw_arrays(glow::POINTS, 0, FLAKES as i32);
                }
                if let Some(x) = k.tap {
                    let p = &self.water;
                    p.on(gl);
                    p.set(gl, "viewMatrix", &view.view.to_cols_array());
                    p.set(gl, "projectionMatrix", &view.proj.to_cols_array());
                    p.set(gl, "at", &[x, 1.022, -12.87]);
                    p.set(gl, "tall", &[0.185]);
                    p.set(gl, "t", &[k.t]);
                    gl.bind_vertex_array(Some(self.quad));
                    gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                }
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
            if from != 1 {
                if let Some(m) = k.ticket.filter(|_| !reflected) {
                    self.dress(gl, self.ids["ticket"], k, None, res, film, view);
                    view.set(gl, &self.progs[self.mats[self.ids["ticket"]].prog], m);
                    gl.bind_vertex_array(Some(self.slip.0));
                    gl.draw_elements(glow::TRIANGLES, self.slip.1, glow::UNSIGNED_SHORT, 0);
                }
                let hand = |what: crate::visit::Snack, m: Mat4, full: f32, l: &crate::doll::Light, proj: Mat4| {
                    if what == crate::visit::Snack::Corn {
                        self.corn.tub(gl, view.view, proj, view.eye, m, full, l);
                    } else if let Some(s) = &self.snacks {
                        s.draw(gl, view.view, proj, view.eye, what, m, full, l);
                    }
                };
                // (as near as the hand that's got hold of it: see doll.rs)
                let mine = Mat4::from_cols(Vec4::X, Vec4::Y, Vec4::new(0., 0., 0.12, 0.), Vec4::new(0., 0., -0.88, 1.)) * view.proj;
                let lit = |at: Vec3| if k.in_room { self.seat_light(k, at) } else { self.people.as_ref().map_or(crate::doll::Light::lamps(&[(Vec3::Y, Vec3::ONE)], Vec3::splat(0.5)), |p| p.meter.at(at)) };
                for (what, m, full, _) in k.held.iter().filter(|h| !h.3 || from == 2) {
                    let at = m.transform_point3(vec3(0., 0.10, 0.));
                    if from == 2 || view.sees(at, 0.3) {
                        hand(*what, *m, *full, &lit(at), view.proj);
                    }
                }
                if !k.loose.is_empty() && from == 0 {
                    let seen: Vec<_> = k.loose.iter().filter(|b| view.sees(b.0.w_axis.truncate(), 0.05)).copied().collect();
                    self.corn.loose(gl, view.view, view.proj, view.eye, &seen, &lit);
                }
                // (yours, as you see it: not in a mirror)
                if let (None, Some(p), 0) = (&k.snack, k.pinch, from) {
                    // (a few, out of somebody else's tub)
                    let l = lit(p.w_axis.truncate());
                    self.corn.pinch(gl, view.view, mine, view.eye, p, &l);
                }
                if let Some((what, m, full)) = k.snack.filter(|_| from == 0) {
                    let l = lit(m.transform_point3(vec3(0., 0.15, 0.)));
                    // up by your own face: the film lights its edge, and enough comes back off the seats to see what you're eating
                    let l = if k.in_room && k.you.eyes {
                        let to = (vec3(0., 0.35, 0.) + Quat::from_rotation_y(k.yaw) * vec3(-0.25, 0.55, -1.)).normalize();
                        let film = l.on(Quat::from_rotation_y(k.yaw) * vec3(0., 0.3, -0.95)).max(l.on(Vec3::Y));
                        crate::doll::Light::lamps(&[(to, film * 2.4), (Vec3::Y, film * 0.8)], film * 0.55 + vec3(0.006, 0.0045, 0.003))
                    } else {
                        l
                    };
                    hand(what, m, full, &l, if k.you.reach.is_none() { mine } else { view.proj });
                    if let Some(p) = k.pinch.filter(|_| what == crate::visit::Snack::Corn) {
                        // (no brighter than the hand they're in)
                        let l = if k.you.eyes && k.in_room { crate::doll::Light { sh: l.sh.map(|c| c * 0.62), key: l.key, lamp: l.lamp * 0.62 } } else { l };
                        self.corn.pinch(gl, view.view, mine, view.eye, p, &l);
                    }
                }
            }
            if !k.tags.is_empty() && from == 0 {
                gl.enable(glow::BLEND);
                gl.depth_mask(false);
                gl.disable(glow::CULL_FACE);
                gl.blend_func_separate(glow::ONE, glow::ONE_MINUS_SRC_ALPHA, glow::ZERO, glow::ONE);
                self.tags.draw(gl, view.view, view.proj, view.eye, &k.tags);
                gl.disable(glow::BLEND);
                gl.depth_mask(true);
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
            self.corn.jump(gl, k.t);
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
            let mut near: Vec<(usize, f32)> = k.guests.iter().enumerate().filter(|(_, d)| d.seen == 2 || view.sees(d.at + Vec3::Y * 0.6, 1.1)).map(|(i, d)| (i, d.at.distance(view.eye))).collect();
            near.sort_by(|a, b| a.1.total_cmp(&b.1));
            let lit: Vec<_> = near.iter().map(|&(i, _)| (i, if k.booth.is_some() { crate::doll::Light::six([vec3(0.50, 0.47, 0.43), vec3(0.95, 0.92, 0.86), vec3(1.25, 1.20, 1.10), vec3(0.40, 0.36, 0.32), vec3(1.15, 1.09, 1.0), vec3(0.35, 0.33, 0.31)]) } else if k.in_room { self.seat_light(k, k.guests[i].at) } else { p.meter.at(k.guests[i].at + Vec3::Y * 0.7) })).collect();
            let who: Vec<_> = lit.iter().map(|(i, l)| (&k.guests[*i], *l)).filter(|(g, _)| g.seen != 1).collect();
            if !who.is_empty() {
                p.cast(gl, &who);
            }
            self.here = lit;
        }
        let mut mir = None;
        if let Some(c) = o.mirror.as_ref().filter(|_| !k.in_room) {
            c.on(gl);
            self.pass(gl, &view.mirrored(0.006), k, None, res, film, 1, None);
            c.done(gl);
            mir = Some(c.tex);
        }
        // the mirror over the basins
        let mut wall = None;
        if let (Some(c), Some(m)) = (o.wall.as_ref(), self.glass.map(|i| &self.meshes[i])) {
            if !k.in_room && k.eye.z > MIRROR + 0.05 && k.eye.z < -7.2 && k.eye.x > 5.6 && k.eye.x < 11. && view.sees(m.centre, m.radius) {
                c.on(gl);
                self.pass(gl, &view.behind(MIRROR), k, None, (c.tex.w as f32, c.tex.h as f32), film, 2, None);
                c.done(gl);
                wall = Some(c.tex);
            }
        }
        o.main.on(gl);
        self.pass(gl, &view, k, mir, res, film, 0, wall);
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
            fin.set(gl, "ex", &[k.exposure * (1. + 14. * k.flash)]);
            fin.set(gl, "focus", &[k.focus]);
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
            (vec3(v[0], v[1], v[2]) * 1.7 + vec3(0.030, 0.020, 0.012)) * k.house + vec3(1.18, 0.78, 0.46) * v[6] * k.foot + vec3(1.1, 0.80, 0.56) * v[7] * (1. + 1.4 * (1. - k.house)) + k.spill[0] * v[3] + k.spill[1] * v[4] + k.spill[2] * v[5]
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

/// the near edge of the picture, laid along a plane (as the eye sees it)
fn laid(mut p: Mat4, plane: Vec4) -> Mat4 {
    let q = p.inverse() * Vec4::new(plane.x.signum(), plane.y.signum(), 1., 1.);
    let c = plane * (2. / plane.dot(q));
    let row = c - Vec4::new(p.x_axis.w, p.y_axis.w, p.z_axis.w, p.w_axis.w);
    p.x_axis.z = row.x;
    p.y_axis.z = row.y;
    p.z_axis.z = row.z;
    p.w_axis.z = row.w;
    p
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
        let p = laid(self.proj, plane);
        let eye = vec3(self.eye.x, -self.eye.y, self.eye.z);
        // (seen things are picked with the plain view: the tilted one has no sensible far end)
        let mut v = Self::from(view, self.proj, eye);
        v.proj = p;
        v
    }
    /// From behind a mirror on the wall at `z`, looking back out of it. (Left and right are swapped back when it's hung.)
    fn behind(&self, z: f32) -> Self {
        let flip = Mat4::from_scale(vec3(-1., 1., 1.));
        let view = flip * self.view * Mat4::from_translation(vec3(0., 0., 2. * z)) * Mat4::from_scale(vec3(1., 1., -1.));
        let plane = view.inverse().transpose() * Vec4::new(0., 0., 1., -z);
        let eye = vec3(self.eye.x, self.eye.y, 2. * z - self.eye.z);
        let mut v = Self::from(view, self.proj, eye);
        v.proj = laid(self.proj, plane);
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
