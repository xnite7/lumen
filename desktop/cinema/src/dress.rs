//! What's he wearing tonight? A craft table: he stands on a cotton reel, his clothes are pegged on a line,
//! the cloth is pinned up in scraps and the wool sits in an egg box. The table and everything on it are photographs
//! cut into pieces (each with its own shadow); he, and the clothes, are the real thing, drawn in between.
use crate::doll::{Cloth, Guest, Light, RAIL, Wardrobe, Wear, hex};
use crate::gpu::{self, Canvas, Gl, Gpu, Kind, Prog, Tex};
use crate::pack::Pack;
use crate::paint::{At, Fonts, Page as Sheet};
use crate::sack::{Act, Sack, Stage};
use crate::scene::clamp;
use crate::sound::Fx;
use crate::visit::{Hands, Say};
use glam::{Mat4, Vec2, Vec3, Vec4, vec2, vec3};
use glow::HasContext;
use serde_json::Value;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

/// how much of the table always shows: across, and up
const W: f32 = 4.36;
const H: f32 = W * 9. / 16.;
/// the camera the photographs were taken with
const FAR: f32 = 8.7;
const EYE: Vec3 = vec3(0., 2.30, 8.4);
const TO: Vec3 = vec3(0., 1.005, -0.2);
/// the lamp, for shadows
const LAMP: Vec3 = vec3(-1.9, 3.5, 2.5);
/// where he stands
const REEL: Vec3 = vec3(-1.06, 0.212, 0.18);
const FACE: f32 = 0.24;

pub const PAGES: [&str; 7] = ["face", "hair", "hat", "top", "legs", "feet", "picture"];
const WOOL: [&str; 12] = ["efe4cc", "b8452c", "8f1f22", "a87a3e", "5a3a24", "2f5a45", "c98a2e", "4f6b52", "27374f", "38517a", "8fa2a6", "1c1a1b"];
const SCRAPS: [Cloth; 5] = [Cloth::Cotton, Cloth::Knit, Cloth::Felt, Cloth::Cord, Cloth::Denim];
const SKINS: [(Cloth, &str); 6] = [(Cloth::Knit, "e2b88e"), (Cloth::Felt, "cf9a68"), (Cloth::Knit, "c08a5c"), (Cloth::Felt, "8a5a38"), (Cloth::Knit, "55341f"), (Cloth::Felt, "8d97a8")];
const ACROSS: [f32; 4] = [0.08, 0.63, 1.18, 1.73];
const PRINTS: [&str; 8] = ["m", "moon", "ghost", "popcorn", "heart", "bolt", "reel", "midnite"];
const PAPERS: [f32; 4] = [-0.18, 0.46, 1.10, 1.74];

/// Something you can touch
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Thing {
    Flag(usize),
    /// on the line (which one, along this page's line)
    Hung(usize),
    Scrap(usize),
    Ball(usize),
    Eyes(usize),
    Mouth(usize),
    Bit(usize),
    Skin(usize),
    Print(usize),
    Words,
    Photo,
    Zip,
    Dice,
    Done,
    Him,
}

/// what hangs on each page's line: how far along, the slot and which one, how big
fn line(page: usize) -> &'static [(f32, &'static str, &'static str, f32)] {
    match page {
        1 => &[(-0.22, "hair", "mop", 1.12), (0.47, "hair", "bob", 1.12), (1.15, "hair", "curls", 1.12), (1.80, "hair", "bun", 1.12)],
        2 => &[(0.16, "hat", "beanie", 1.35), (1.27, "hat", "usher", 2.3)],
        3 => &[(-0.18, "top", "tee", 0.95), (0.65, "top", "jumper", 0.92), (1.50, "top", "shirt", 0.92)],
        4 => &[(0.16, "bottom", "trousers", 0.86), (1.24, "bottom", "shorts", 1.0)],
        5 => &[(0.24, "foot", "left", 1.), (1.22, "foot", "right", 1.)],
        _ => &[],
    }
}
fn sag(x: f32) -> f32 {
    1.605 - 0.055 * ((x + 0.66) / 2.72 * PI).sin()
}
/// a point on the cardboard
fn card(x: f32, y: f32) -> Vec3 {
    vec3(x, y, -0.42 - 0.02 * y)
}

fn axes() -> (Vec3, Vec3, Vec3) {
    let f = (TO - EYE).normalize();
    let r = f.cross(Vec3::Y).normalize();
    (r, r.cross(f), f)
}
/// where something in the room is on the photograph
fn shot(p: Vec3) -> Vec2 {
    let (r, u, f) = axes();
    let d = p - EYE;
    vec2(d.dot(r), d.dot(u)) * (FAR / d.dot(f))
}
/// and back: the spot under the pointer, this far from the cardboard
fn under(p: Vec2, z: f32) -> Vec3 {
    let (r, u, f) = axes();
    let d = r * p.x + u * p.y + f * FAR;
    EYE + d * ((z - EYE.z) / d.z)
}

struct Cut {
    tex: Tex,
    at: [f32; 4],
    pivot: Vec2,
}

/// how a cut-out is put down
#[derive(Clone, Copy)]
struct Put {
    /// its pivot goes here (None: where it was photographed)
    to: Option<Vec2>,
    turn: f32,
    size: f32,
    /// how far its loose end is blown, sideways and up
    sway: Vec2,
    lit: f32,
    alpha: f32,
}
const PUT: Put = Put { to: None, turn: 0., size: 1., sway: Vec2::ZERO, lit: 1., alpha: 1. };

/// how touched something is, and how it's swinging
#[derive(Clone, Copy, Default)]
struct Feel {
    up: f32,
    a: f32,
    v: f32,
}

/// on its way from the line to him, or back
struct Flight {
    slot: String,
    opt: String,
    /// where along the line it belongs
    i: usize,
    home: bool,
    from: Mat4,
    t: f32,
}

/// Wool: from its hole in the egg box to whatever it's knitted into
struct Yarn {
    ball: usize,
    p: Vec<Vec3>,
    was: Vec<Vec3>,
    /// how much of it is out
    out: f32,
    /// being wound back in
    back: bool,
    /// the ball's still on its way over (0 to 1)
    fly: f32,
    /// what it's for, once it's there
    page: usize,
    long: f32,
}
const KNOTS: usize = 64;

pub struct Dress {
    cuts: HashMap<String, Cut>,
    prints: HashMap<String, Tex>,
    snips: HashMap<String, Tex>,
    ring: Tex,
    fonts: Fonts,
    plate: Tex,
    pic: Prog,
    ink: Prog,
    flat: Prog,
    pen: Prog,
    wool: Prog,
    blur: Prog,
    fin: Prog,
    grid: (glow::VertexArray, i32),
    /// where each ball of wool sits
    holes: Vec<Vec3>,
    rope: (glow::VertexArray, glow::Buffer),
    main: Option<Canvas>,
    soft: Vec<Canvas>,
    size: (i32, i32),
    quality: u8,

    pub page: usize,
    pub wear: Wear,
    /// how each thing on the line is dyed, worn or not
    style: HashMap<String, Vec<(String, Cloth, [f32; 3])>>,
    doll: Sack,
    feel: HashMap<Thing, Feel>,
    hot: Option<Thing>,
    /// picked with a controller or the arrow keys
    picked: Option<Thing>,
    pads: bool,
    pointer: Vec2,
    pointer_was: Vec2,
    /// how long he's been at it
    acting: f32,
    drag: Option<Thing>,
    dragged: f32,
    flights: Vec<Flight>,
    yarns: Vec<Yarn>,
    /// the line being pulled out to one side, and the page it was
    slide: f32,
    old: Option<usize>,
    t: f32,
    since: f32,
    wrote: f32,
    foot: Option<usize>,
    zip: f32,
    tooth: i32,
    dice: (usize, f32),
    glance: Option<(Vec3, f32)>,
    leave: f32,
    said: bool,
    fade: f32,
    words: [Option<Tex>; 3],
    photo: Option<Tex>,
    /// our words, not theirs yet: the first letter they type takes their place
    ours: bool,
    /// what things are called, once somebody's asked: drawn, how wide for how high
    names: HashMap<&'static str, (Tex, f32)>,
    /// what's pointed at, and for how long
    named: (Option<Thing>, f32),
    /// how much he's had to put up with lately, and what he said about it (word, where, for how long)
    hits: f32,
    cry: Option<(&'static str, Vec2, f32)>,
    /// where he was hit, and when
    dent: Option<(Vec2, f32)>,
    /// holding where it hurts: his middle (0), or that cheek (-1, 1); for how long still
    sore: (f32, f32),
    /// down off the reel: how long he's sat there, then on his way back up
    fell: Option<(f32, Vec3)>,
    rng: fastrand::Rng,
    say: Vec<Say>,
}

const PIC_V: &str = "#version 300 es
precision highp float;in vec2 position;uniform vec4 at,view;uniform vec2 pivot,off,sway;uniform float turn,size;out vec2 vU;
void main(){vU=position;vec2 p=mix(at.xy,at.zw,position)-pivot;float d=clamp(-p.y/max(.05,pivot.y-at.y),0.,1.2);p+=sway*d*sqrt(d);p*=size;float c=cos(turn),s=sin(turn);p=vec2(c*p.x-s*p.y,s*p.x+c*p.y)+pivot+off;gl_Position=vec4(p*view.xy+view.zw,0.,1.);}";
const PIC_F: &str = "#version 300 es
precision highp float;in vec2 vU;out vec4 o;uniform sampler2D a,cut;uniform float lit,alpha,snip;uniform vec4 hole;
void main(){vec4 c=texture(a,vU);
if(snip>.001){vec2 h=(vU-hole.xy)/hole.zw+.5;if(all(greaterThan(h,vec2(0.)))&&all(lessThan(h,vec2(1.)))){float m=mix(1.,texture(cut,h).r,snip),k=mix(1.,texture(cut,h+vec2(-.045,.055)).r,snip);float in_=1.-m;c=c*m+vec4(0.,0.,0.,in_*k*.55+in_*.10);}}
c.rgb*=lit;o=c*alpha;}";
const INK_V: &str = "#version 300 es
precision highp float;in vec2 position;uniform vec3 a,b,c,d;uniform mat4 pv;out vec2 vU;void main(){vU=position;gl_Position=pv*vec4(mix(mix(a,b,position.x),mix(d,c,position.x),position.y),1.);gl_Position.z=0.;}";
const INK_F: &str = "#version 300 es
precision highp float;in vec2 vU;out vec4 o;uniform sampler2D t;uniform float now;uniform vec3 dark,red;uniform float only;
void main(){vec4 c=texture(t,vU);if(only>.5){o=vec4(c.rgb,c.a)*now;return;}float w=1.-smoothstep(now-.006,now,c.b);float a=min(1.,c.r*1.16)*w,b=min(1.,c.g*1.14)*w;o=vec4(dark*a+red*b,min(a+b,1.));}";
const FLAT_V: &str = "#version 300 es
precision highp float;in vec2 position;uniform vec4 at,view;uniform float turn;out vec2 vU;void main(){vU=position*2.-1.;float c=cos(turn),s=sin(turn);vec2 q=vU*at.zw;gl_Position=vec4((at.xy+vec2(c*q.x-s*q.y,s*q.x+c*q.y))*view.xy+view.zw,0.,1.);}";
const FLAT_F: &str = "#version 300 es
precision highp float;in vec2 vU;out vec4 o;uniform vec4 col;uniform float soft;uniform sampler2D mask;uniform float use_;uniform vec2 px;
void main(){float a=use_>.5?texture(mask,gl_FragCoord.xy*px).r:1.-smoothstep(1.-soft,1.,length(vU));o=vec4(col.rgb*a*col.a,a*col.a);}";
const PEN_F: &str = "#version 300 es
precision highp float;in vec2 vU;out vec4 o;uniform sampler2D t;uniform vec4 col;void main(){float a=texture(t,vU*.5+.5).a*col.a;o=vec4(col.rgb*a,a);}";
const WOOL_V: &str = "#version 300 es
precision highp float;in vec2 position;in vec2 uv;uniform vec4 view;out vec2 vU;void main(){vU=uv;gl_Position=vec4(position*view.xy+view.zw,0.,1.);}";
const WOOL_F: &str = "#version 300 es
precision highp float;in vec2 vU;out vec4 o;uniform vec3 col;uniform float shadow;
void main(){float x=vU.x;if(shadow>0.){float a=exp(-x*x*3.2)*shadow;o=vec4(0.,0.,0.,a);return;}
float e=1.-smoothstep(.80,1.,abs(x));float z=sqrt(max(1.-x*x,0.));float s=vU.y*30.+x*1.9;float ply=.5+.5*cos(s*3.14159);float n=fract(sin(floor(vU.y*420.)*12.9+floor(x*7.)*78.2)*43758.5);
float l=mix(.30,1.,clamp(-x*.42+z*.72+.10,0.,1.))*mix(.46,1.10,sqrt(ply))*mix(.88,1.08,n);o=vec4(col*l,1.)*e;}";
const BLUR_V: &str = "#version 300 es
precision highp float;in vec2 position;out vec2 vU;void main(){vU=position;gl_Position=vec4(position*2.-1.,0.,1.);}";
const BLUR_F: &str = "#version 300 es
precision highp float;in vec2 vU;out vec4 o;uniform sampler2D t;uniform vec2 step_;
void main(){vec4 s=vec4(0.);float w=0.;for(int i=-7;i<=7;i++){float k=exp(-float(i*i)/22.);s+=texture(t,vU+step_*float(i))*k;w+=k;}o=s/w;}";
const FIN_F: &str = "#version 300 es
precision highp float;in vec2 vU;out vec4 o;uniform sampler2D t;uniform float fade,flip,now;uniform vec2 asp;
float h(vec2 p){vec3 q=fract(vec3(p.xyx)*.1031);q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);}
void main(){vec2 u=flip>.5?vec2(vU.x,1.-vU.y):vU;vec3 c=texture(t,u).rgb;vec2 d=(u-vec2(.44,.52))*asp;c*=1.-.26*smoothstep(.45,1.10,length(d));c*=fade;
c=mix(c*12.92,1.055*pow(max(c,vec3(.0031308)),vec3(1./2.4))-.055,step(.0031308,c));c+=(h(gl_FragCoord.xy+fract(now)*61.)-.5)*.012;o=vec4(clamp(c,0.,1.),1.);}";

/// straight-from-the-file colours, multiplied by how much is there (so edges don't pick up a fringe)
fn solid(d: &mut [u8]) {
    let up = |c: u8| (c as f32 / 255.).powf(2.2);
    for q in d.chunks_exact_mut(4).filter(|q| q[3] < 255) {
        let a = q[3] as f32 / 255.;
        for c in &mut q[..3] {
            *c = ((up(*c) * a).powf(1. / 2.2) * 255.).round() as u8;
        }
    }
}

/// Everything out of the pack, unpacked: slow, so it's done off to the side
pub struct Box_ {
    info: Value,
    pics: Vec<(String, u32, u32, Vec<u8>, bool)>,
}
impl Box_ {
    pub fn open(p: &Pack) -> Result<Self, String> {
        let info: Value = serde_json::from_slice(&p.get("x_dress_info")?).map_err(|e| e.to_string())?;
        let mut names: Vec<String> = info["parts"].as_object().ok_or("no craft table")?.keys().cloned().collect();
        names.extend(["m_d", "m_l", "moon", "ghost_d", "ghost_l", "popcorn", "heart", "bolt", "reel_d", "reel_l", "midnite_d", "midnite_l"].map(|n| format!("print_{n}")));
        names.extend(["top", "legs", "feet", "hat", "skin"].map(|n| format!("cut_{n}")));
        names.push("ring".into());
        let files: Vec<(String, Vec<u8>)> = names.into_iter().map(|n| p.get(&format!("x_dress_{n}")).map(|b| (n, b))).collect::<Result<_, _>>()?;
        // a few at once: there are about a hundred
        let next = std::sync::atomic::AtomicUsize::new(0);
        let out = parking_lot::Mutex::new(vec![]);
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    while let Some((n, b)) = files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let Ok(m) = image::load_from_memory(b) else { continue };
                        let m = m.flipv().into_rgba8();
                        let data = n.starts_with("cut_") || n == "ring";
                        let (w, h, mut d) = (m.width(), m.height(), m.into_raw());
                        if !data && !n.starts_with("print_") {
                            solid(&mut d);
                        }
                        out.lock().push((n.clone(), w, h, d, data));
                    }
                });
            }
        });
        Ok(Self { info, pics: out.into_inner() })
    }
}

fn ease(t: f32) -> f32 {
    let t = clamp(t, 0., 1.);
    t * t * (3. - 2. * t)
}
fn toward(a: &mut f32, b: f32, k: f32) {
    *a += (b - *a) * k;
}

/// where a picture goes on a shirt
fn place(print: &str) -> [f32; 4] {
    match print {
        "words" => [0., 0.715, 0.200, 0.200],
        "photo" => [0., 0.700, 0.150, 0.150],
        _ => [0., 0.705, 0.190, 0.190],
    }
}
/// pale prints for dark shirts
fn pale(w: &Wear) -> bool {
    w.of.get("shirt").map_or(0.5, |c| c.1[0] * 0.3 + c.1[1] * 0.6 + c.1[2] * 0.1) <= 0.11
}
const INKS: [u32; 2] = [0x201a20, 0xf0e6d0];

/// words for a shirt, 512 by 512: as big as fits, on as many lines as it takes
fn lettered(fonts: &Fonts, words: &str, c: u32) -> Vec<u8> {
    let w = words.trim();
    let mut p = Sheet::new(fonts, 512, 512, 1.);
    let (mut size, mut lines) = (230f32, vec![w.to_string()]);
    while size > 60. {
        lines = fonts.wrap("hand", size, w, 470.);
        if lines.iter().all(|l| fonts.width("hand", size, l, 0.) < 484.) && lines.len() as f32 * size * 0.84 < 440. {
            break;
        }
        size *= 0.93;
    }
    let n = lines.len() as f32;
    for (j, l) in lines.iter().enumerate() {
        p.text("hand", size, l, 256., 256. + size * 0.30 + (j as f32 - (n - 1.) / 2.) * size * 0.84, crate::paint::hex(c), At::Mid, 490.);
    }
    let mut b = p.pixels();
    for q in b.chunks_exact_mut(4) {
        // straight colours: the shirt's shader wants them
        [q[0], q[1], q[2]] = [(c >> 16) as u8, (c >> 8) as u8, c as u8];
    }
    b
}

/// The picture on a shirt, without the whole table: for when he's out and about
pub fn decal(g: &Gpu, pack: &Pack, fonts: &Fonts, w: &Wear, photo: Option<&(u32, Vec<u8>)>) -> Option<(Tex, [f32; 4])> {
    let t = match w.print.as_str() {
        "" => return None,
        "words" => gpu::picture(g, &lettered(fonts, &w.words, INKS[pale(w) as usize]), 512, 512, Kind::Color, false, true),
        "photo" => photo.filter(|p| p.1.len() == (p.0 * p.0 * 4) as usize).map(|(n, b)| gpu::picture(g, &crate::paint::flip(b, *n), *n, *n, Kind::Color, false, true))?,
        n => {
            let n = PRINTS.iter().find(|p| **p == n)?;
            let b = pack.get(&format!("x_dress_print_{n}_{}", if pale(w) { "l" } else { "d" })).or_else(|_| pack.get(&format!("x_dress_print_{n}"))).ok()?;
            let m = image::load_from_memory(&b).ok()?.flipv().into_rgba8();
            gpu::picture(g, m.as_raw(), m.width(), m.height(), Kind::Color, false, true)
        }
    };
    Some((t, place(&w.print)))
}

impl Dress {
    pub fn new(g: &Gpu, b: Box_, fonts: &Fonts, people: &Wardrobe, had: Option<&Value>) -> Result<Self, String> {
        let gl: &Gl = &g.gl;
        let four = |v: &Value| [0, 1, 2, 3].map(|i| v[i].as_f64().unwrap_or(0.) as f32);
        let (mut cuts, mut prints, mut snips) = (HashMap::new(), HashMap::new(), HashMap::new());
        let (mut plate, mut ring) = (None, None);
        for (n, w, h, d, data) in b.pics {
            let tex = gpu::picture(g, &d, w, h, if data { Kind::Data } else { Kind::Color }, false, true);
            if n == "plate" {
                plate = Some(tex);
            } else if n == "ring" {
                ring = Some(tex);
            } else if let Some(k) = n.strip_prefix("print_") {
                prints.insert(k.to_string(), tex);
            } else if let Some(k) = n.strip_prefix("cut_") {
                snips.insert(k.to_string(), tex);
            } else {
                let v = &b.info["parts"][&n];
                let at = four(&v["at"]);
                let pivot = if v["pivot"].is_array() { let p = four(&v["pivot"]); vec2(p[0], p[1]) } else { vec2((at[0] + at[2]) / 2., (at[1] + at[3]) / 2.) };
                cuts.insert(n, Cut { tex, at, pivot });
            }
        }
        // (across, away, up, as Blender has it)
        let holes = (0..12).map(|i| { let p = four(&b.info["parts"][format!("ball{i}")]["xyz"]); vec3(p[0], p[2], -p[1]) }).collect();
        // a sheet of little squares, so cloth can bend
        let grid = unsafe {
            const N: usize = 12;
            let mut v = vec![];
            for j in 0..N {
                for i in 0..N {
                    let f = |a: usize, b: usize| [a as f32 / N as f32, b as f32 / N as f32];
                    for q in [f(i, j), f(i + 1, j), f(i + 1, j + 1), f(i, j), f(i + 1, j + 1), f(i, j + 1)] {
                        v.extend(q);
                    }
                }
            }
            let a = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(a));
            let b = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(b));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(&v), glow::STATIC_DRAW);
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 0, 0);
            gl.bind_vertex_array(None);
            (a, (v.len() / 2) as i32)
        };
        let rope = unsafe {
            let a = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(a));
            let b = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(b));
            gl.buffer_data_size(glow::ARRAY_BUFFER, (KNOTS * 4 * 2 * 16) as i32, glow::DYNAMIC_DRAW);
            for (l, o) in [(0, 0), (2, 8)] {
                gl.enable_vertex_attrib_array(l);
                gl.vertex_attrib_pointer_f32(l, 2, glow::FLOAT, false, 16, o);
            }
            gl.bind_vertex_array(None);
            (a, b)
        };
        let wear = had.map(Wear::read).unwrap_or_else(|| {
            let mut w = Wear { print: "m".into(), ..Default::default() };
            for (k, c, h) in [("shirt", Cloth::Cotton, "efe4cc"), ("trim", Cloth::Rib, "b8452c"), ("yarn", Cloth::Wool, "5a3a24"), ("yarn2", Cloth::Wool, "5a3a24"), ("shoe", Cloth::Felt, "b8452c"), ("shoe2", Cloth::Felt, "b8452c")] {
                w.of.insert(k.into(), (c, hex(h)));
            }
            w
        });
        let mut style: HashMap<String, Vec<(String, Cloth, [f32; 3])>> = HashMap::new();
        for (o, l) in [
            ("tee", &[("shirt", Cloth::Cotton, "efe4cc"), ("trim", Cloth::Rib, "b8452c")][..]),
            ("jumper", &[("shirt", Cloth::Knit, "c98a2e"), ("trim", Cloth::Rib, "c98a2e")]),
            ("shirt", &[("shirt", Cloth::Felt, "8f1f22"), ("trim", Cloth::Felt, "d9a441"), ("button3", Cloth::Shiny, "d9a441")]),
            ("trousers", &[("trousers", Cloth::Denim, "38517a")]),
            ("shorts", &[("trousers", Cloth::Cord, "a87a3e")]),
            ("beanie", &[("beanie", Cloth::Knit, "c98a2e"), ("beaniecuff", Cloth::Rib, "c98a2e")]),
            ("usher", &[("hat", Cloth::Felt, "8f1f22")]),
        ] {
            style.insert(o.into(), l.iter().map(|(k, c, h)| (k.to_string(), *c, hex(h))).collect());
        }
        // what he came in is how those are dyed
        for s in ["top", "bottom", "hat"] {
            if let Some(l) = wear.picks.get(s).and_then(|o| style.get_mut(o)) {
                for q in l {
                    if let Some((c, h)) = wear.of.get(&q.0) {
                        (q.1, q.2) = (*c, *h);
                    }
                }
            }
        }
        let doll = Sack::new(&people.joints, vec3(REEL.x, 0., REEL.z), FACE, Arc::new(wear.clone()), 7);
        let zip = (wear.build - 0.92) / (1.35 - 0.92);
        let mut d = Self {
            cuts, prints, snips, ring: ring.ok_or("no ring")?, plate: plate.ok_or("no table")?, fonts: fonts.clone(),
            pic: gpu::prog(g, PIC_V, PIC_F)?, ink: gpu::prog(g, INK_V, INK_F)?, flat: gpu::prog(g, FLAT_V, FLAT_F)?, pen: gpu::prog(g, FLAT_V, PEN_F)?, wool: gpu::prog(g, WOOL_V, WOOL_F)?, blur: gpu::prog(g, BLUR_V, BLUR_F)?, fin: gpu::prog(g, BLUR_V, FIN_F)?,
            grid, rope, holes, main: None, soft: vec![], size: (0, 0), quality: 2, page: 3, wear, style, doll, feel: HashMap::new(), hot: None, picked: None, pads: false, pointer: vec2(-0.35, 1.15), pointer_was: vec2(-0.35, 1.15), acting: 0., drag: None, dragged: 0., flights: vec![], yarns: vec![], slide: 2.9, old: None, t: 0., since: 0., wrote: 0.,
            foot: None, zip, tooth: 0, dice: (0, 1.), glance: None, leave: 0., said: false, fade: 0., words: [None; 3], photo: None, ours: false, names: HashMap::new(), named: (None, 0.), hits: 0., cry: None, dent: None, sore: (0., 0.), fell: None, rng: fastrand::Rng::new(), say: vec![],
        };
        d.letters(g);
        d.dressed();
        d.thread();
        // he's been standing there a while
        for _ in 0..75 {
            d.doll.at = vec3(REEL.x, 0., REEL.z);
            d.doll.step(1. / 30., REEL.y);
            d.wind(1. / 30.);
        }
        d.doll.noise.clear();
        d.say.clear();
        Ok(d)
    }
    /// straight to a page
    pub fn open(&mut self, page: usize) {
        self.page = page.min(6);
        self.yarns.clear();
        self.thread();
        for _ in 0..60 {
            self.wind(1. / 30.);
        }
        self.say.clear();
    }

    /// all put away. What he's wearing (and the picture on it) comes back
    pub fn free(self, gl: &Gl) -> Wear {
        let keep = self.wear.decal.map(|d| d.0.id);
        unsafe {
            for t in self.cuts.values().map(|c| c.tex).chain(self.prints.into_values()).chain(self.snips.into_values()).chain([self.ring, self.plate]).chain(self.words.into_iter().flatten()).chain(self.photo).chain(self.names.into_values().map(|n| n.0)).filter(|t| Some(t.id) != keep) {
                gl.delete_texture(t.id);
            }
            for p in [&self.pic, &self.ink, &self.flat, &self.pen, &self.wool, &self.blur, &self.fin] {
                gl.delete_program(p.id);
            }
            gl.delete_vertex_array(self.grid.0);
            gl.delete_vertex_array(self.rope.0);
            gl.delete_buffer(self.rope.1);
        }
        for c in self.main.into_iter().chain(self.soft) {
            c.free(gl);
        }
        self.wear
    }

    fn sound(&mut self, f: Fx, v: f32, x: f32) {
        self.say.push(Say::Sound(f, v, clamp(x / 3., -0.7, 0.7)));
    }

    // ── what he's got on

    /// the pieces this page dyes
    fn keys(&self, page: usize) -> Vec<&'static str> {
        let hat = self.wear.picks.get("hat").map(String::as_str);
        match page {
            1 => vec!["yarn", "yarn2"],
            2 if hat == Some("beanie") => vec!["beanie", "beaniecuff"],
            2 if hat == Some("usher") => vec!["hat"],
            3 => vec!["shirt"],
            4 => vec!["trousers"],
            5 => match self.foot {
                Some(0) => vec!["shoe"],
                Some(_) => vec!["shoe2"],
                None => vec!["shoe", "shoe2"],
            },
            _ => vec![],
        }
    }
    fn now(&self, page: usize) -> Option<(Cloth, [f32; 3])> {
        self.keys(page).first().and_then(|k| self.wear.of.get(*k)).copied()
    }
    /// which ball it was knitted from
    fn ball(&self, page: usize) -> Option<usize> {
        let (_, c) = self.now(page)?;
        // (two odd shoes: no one ball)
        if self.keys(page).iter().any(|k| page == 5 && self.wear.of.get(*k).is_some_and(|q| q.1 != c)) {
            return None;
        }
        let d = |h: &str| { let q = hex(h); (0..3).map(|i| (q[i].sqrt() - c[i].sqrt()).powi(2)).sum::<f32>() };
        (0..12).map(|i| (i, d(WOOL[i]))).min_by(|a, b| a.1.total_cmp(&b.1)).filter(|b| b.1 < 0.006).map(|b| b.0)
    }
    fn worn(&self, slot: &str, opt: &str) -> bool {
        match slot {
            "foot" => false,
            _ => self.wear.picks.get(slot).is_some_and(|o| o == opt),
        }
    }

    fn dye(&mut self, page: usize, cloth: Option<Cloth>, col: Option<[f32; 3]>) {
        for k in self.keys(page) {
            let Some(q) = self.wear.of.get_mut(k) else { continue };
            q.0 = cloth.filter(|_| page != 1).unwrap_or(q.0);
            q.1 = col.unwrap_or(q.1);
            if k == "beaniecuff" && q.0 == Cloth::Knit {
                q.0 = Cloth::Rib;
            }
        }
        if page == 3 {
            let s = self.wear.of["shirt"];
            let top = self.wear.picks.get("top").cloned().unwrap_or_default();
            if let Some(t) = self.wear.of.get_mut("trim") {
                if top == "jumper" {
                    *t = (if s.0 == Cloth::Knit { Cloth::Rib } else { s.0 }, s.1);
                } else if t.1 == s.1 {
                    // an edge you can see
                    t.1 = hex(if s.1 == hex("efe4cc") { "b8452c" } else { "efe4cc" });
                }
            }
        }
        for s in ["top", "bottom", "hat"] {
            if let Some(l) = self.wear.picks.get(s).and_then(|o| self.style.get_mut(o)) {
                for q in l {
                    if let Some((c, h)) = self.wear.of.get(&q.0) {
                        (q.1, q.2) = (*c, *h);
                    }
                }
            }
        }
        self.dressed();
    }

    /// he's put it on: he should look like it
    fn dressed(&mut self) {
        let pale = pale(&self.wear);
        let t = match self.wear.print.as_str() {
            "" => None,
            "words" => self.words[pale as usize],
            "photo" => self.photo,
            n => self.prints.get(&format!("{n}_{}", if pale { "l" } else { "d" })).or_else(|| self.prints.get(n)).copied(),
        };
        self.wear.decal = t.map(|t| (t, place(&self.wear.print)));
        self.doll.wear = Arc::new(self.wear.clone());
    }

    fn put_on(&mut self, slot: &str, opt: &str) {
        self.wear.picks.insert(slot.into(), opt.into());
        if let Some(l) = self.style.get(opt) {
            for (k, c, h) in l {
                self.wear.of.insert(k.clone(), (*c, *h));
            }
        }
        self.dressed();
    }

    /// bare headed, and he's asked for a colour: it had better be on something
    fn something(&mut self) {
        let (s, o) = match self.page { 1 => ("hair", "mop"), 2 => ("hat", "beanie"), _ => return };
        if self.wear.picks.get(s).is_none_or(|p| p == "none") {
            self.put_on(s, o);
            self.doll.nudge(vec3(0., -0.9, 0.9));
            self.sound(Fx::Flop, 0.4, -1.);
        }
    }

    /// the words, drawn: dark, light, and on the bit of tape
    fn letters(&mut self, g: &Gpu) {
        for (i, c) in INKS.into_iter().enumerate() {
            let b = lettered(&self.fonts, &self.wear.words, c);
            match self.words[i] {
                Some(t) => gpu::repaint(g, t, &b, true),
                None => self.words[i] = Some(gpu::picture(g, &b, 512, 512, Kind::Color, false, true)),
            }
        }
        let mut p = Sheet::new(&self.fonts, 1024, 160, 1.);
        // (empty: a pencilled suggestion)
        let none = self.wear.words.is_empty();
        p.text("hand", 118., if none { "say something" } else { &self.wear.words }, 512., 116., if none { tiny_skia::Color::from_rgba8(90, 84, 78, 90) } else { crate::paint::hex(0x1d1a22) }, At::Mid, 980.);
        let b = p.pixels();
        match self.words[2] {
            Some(t) => gpu::repaint(g, t, &b, true),
            None => self.words[2] = Some(gpu::picture(g, &b, 1024, 160, Kind::Color, false, true)),
        }
    }

    /// a picture of their own (square, top row first)
    pub fn picture(&mut self, g: &Gpu, side: u32, rgba: &[u8], wear: bool) {
        if rgba.len() != (side * side * 4) as usize {
            return;
        }
        let t = gpu::picture(g, &crate::paint::flip(rgba, side), side, side, Kind::Color, false, true);
        if let Some(o) = self.photo.replace(t) {
            unsafe { g.gl.delete_texture(o.id) };
        }
        if wear {
            self.wear.print = "photo".into();
            self.pleased(0.5);
        }
        self.dressed();
    }

    fn pleased(&mut self, v: f32) {
        self.doll.nudge(vec3(0., -0.5 * v, 0.5 * v));
        // he has a look at himself
        self.glance = Some((vec3(REEL.x + 0.05, 0.55, 1.0), 1.0));
    }

    /// what it says when you point at it. (nothing's labelled until then: it's a table, not a form)
    fn name(&self, t: Thing) -> Option<&'static str> {
        Some(match t {
            Thing::Hung(i) => match line(self.page).get(i)?.2 {
                "mop" => "just got up",
                "bob" => "neat",
                "curls" => "curly",
                "bun" => "up in a bun",
                "beanie" => "woolly",
                "usher" => "don't tell the usher",
                "tee" => "tee",
                "jumper" => "jumper",
                "shirt" => "the posh one",
                "trousers" => "long ones",
                "shorts" => "short ones",
                _ => "just this one",
            },
            Thing::Scrap(i) => ["cotton", "wool", "felt", "cord", "denim"][i.min(4)],
            Thing::Eyes(i) => ["buttons", "odd pair", "beads", "kisses"][i.min(3)],
            Thing::Mouth(i) => ["happy", "up to something", "not impressed", "oh!"][i.min(3)],
            Thing::Bit(i) => ["soft", "cross", "glasses", "moustache"][i.min(3)],
            Thing::Words => "type something",
            Thing::Photo => "your own picture",
            Thing::Zip => "more or less stuffing",
            Thing::Dice => "surprise me",
            _ => return None,
        })
    }

    /// Where on him that landed: 1 his face, 0 his middle
    fn part(&self, p: Vec2) -> Option<u8> {
        let head = shot(self.doll.head());
        if ((p - head) / vec2(0.215, 0.185)).length() < 1. {
            return Some(1);
        }
        let mid = shot(self.doll.spot(1, vec3(0., 0.60, 0.10)));
        (((p - mid) / vec2(0.19 * self.wear.build, 0.22)).length() < 1.).then_some(0)
    }

    /// You hit him. He lets you, up to a point
    fn hit(&mut self, face: bool, p: Vec2) {
        let hard = 1. + 0.10 * self.hits.min(4.);
        self.hits += 1.;
        let kick = if self.rng.bool() { 1. } else { -1. };
        // which cheek: whichever side of his face you're on
        let way = if p.x > shot(self.doll.head()).x { -1. } else { 1. };
        self.dent = Some((p, 0.));
        self.glance = Some((EYE - Vec3::Y * 0.3, 1.5));
        self.acting = 0.;
        if self.doll.act != Act::Stand {
            self.doll.do_(Act::Stand);
        }
        let above = shot(self.doll.head()) + vec2(0.30 * -way, 0.24);
        if self.hits > 3.7 {
            // that's enough of that
            self.hits = 0.;
            let v = if face { vec3(way * 2.0, 1.5, -1.9) } else { vec3(kick * 0.5, 1.4, -3.7) };
            self.doll.knock(v, REEL.y, Stage { low: 0., reel: Some((REEL, 0.315)), wall: Some(-0.40) });
            self.fell = Some((0., Vec3::ZERO));
            self.sore = (0., 0.);
            self.cry = Some(("aaah!", above, 0.));
            return;
        }
        if face {
            self.doll.slap(way, hard);
            self.sore = (way, 1.15);
            self.cry = Some((["ow!", "hey!", "rude.", "OW."][self.rng.usize(0..4)], above, 0.));
        } else {
            self.doll.punch(vec3(kick * 0.15, 0., -1.), hard);
            self.sore = (0., 0.95);
            self.cry = Some((["oof!", "hff!", "urk.", "why?"][self.rng.usize(0..4)], above, 0.));
        }
    }

    // ── where things are

    fn hung(&self, page: usize, i: usize) -> (Vec3, f32) {
        let x = line(page)[i].0;
        let f = self.feel.get(&Thing::Hung(i)).copied().unwrap_or_default();
        (vec3(x + if page == self.page || self.old == Some(page) { self.slide } else { 0. }, sag(x), -0.285), f.a)
    }
    /// something from the line, hanging there
    fn hang(&self, people: &Wardrobe, page: usize, i: usize) -> Mat4 {
        let (_, slot, opt, s) = line(page)[i];
        let (p, a) = self.hung(page, i);
        let (lo, hi) = people.size(slot, opt);
        // gripped a little below its top edge
        let grip = match slot { "top" => 0.868, "hair" => hi.y - 0.045, "hat" => hi.y - 0.030, _ => hi.y - 0.022 };
        let mid = vec3((lo.x + hi.x) / 2., grip, (lo.z + hi.z) / 2.);
        let up = 1. + 0.05 * self.feel.get(&Thing::Hung(i)).map_or(0., |f| f.up);
        Mat4::from_translation(p) * Mat4::from_rotation_z(a) * Mat4::from_scale(vec3(s * up, s * up, s * 0.62)) * Mat4::from_translation(-mid)
    }
    fn on_him(&self) -> Mat4 {
        Mat4::from_translation(vec3(self.doll.at.x, REEL.y, self.doll.at.z)) * Mat4::from_rotation_y(self.doll.yaw)
    }

    fn just(&self, slot: &str, opt: &str) -> Wear {
        let mut w = Wear { empty: true, ..Default::default() };
        for v in w.picks.values_mut() {
            *v = "none".into();
        }
        w.picks.insert(slot.into(), opt.into());
        w.of = self.wear.of.clone();
        for (k, c, h) in self.style.get(opt).into_iter().flatten() {
            w.of.insert(k.clone(), (*c, *h));
        }
        if slot == "top" && opt == "tee" {
            w.decal = self.wear.decal.filter(|_| self.worn("top", "tee"));
        }
        w
    }
    fn thing(&self, m: Mat4, wear: Wear, mouth: [f32; 4]) -> Guest {
        Guest { bones: [m; 16], at: m.transform_point3(Vec3::ZERO), sway: [Vec3::ZERO; 2], mouth, wear: Arc::new(wear), floor: 0., seen: 0, near: false }
    }

    /// everything that can be touched right now, and roughly how big it is
    pub fn spots(&self) -> Vec<(Thing, [f32; 4])> {
        let mut o = vec![];
        let at = |p: Vec3, w: f32, h: f32| { let c = shot(p); [c.x - w / 2., c.y - h / 2., c.x + w / 2., c.y + h / 2.] };
        for i in 0..7 {
            let p = self.cuts.get(&format!("flag_{}", PAGES[i])).map_or(Vec2::ZERO, |c| c.pivot);
            o.push((Thing::Flag(i), [p.x - 0.19, p.y - 0.37, p.x + 0.19, p.y + 0.04]));
        }
        o.push((Thing::Zip, at(card(-1.86, 1.27), 0.30, 0.86)));
        o.push((Thing::Dice, at(vec3(-0.50, 0.086, 0.20), 0.26, 0.26)));
        o.push((Thing::Done, at(vec3(-1.78, 0.20, 0.44), 0.56, 0.32)));
        o.push((Thing::Him, at(vec3(REEL.x, REEL.y + 0.60, REEL.z), 0.62, 1.20)));
        for (i, (_, slot, _, _)) in line(self.page).iter().enumerate() {
            let (p, _) = self.hung(self.page, i);
            let (w, h) = match *slot { "top" => (0.66, 0.50), "bottom" => (0.42, 0.52), "foot" => (0.40, 0.34), _ => (0.52, 0.46) };
            o.push((Thing::Hung(i), at(p - Vec3::Y * (h / 2. - 0.06), w, h)));
        }
        if (2..=5).contains(&self.page) {
            for i in 0..5 {
                o.push((Thing::Scrap(i), at(vec3(0.16 + i as f32 * 0.425, 0.835, -0.34), 0.40, 0.29)));
            }
        }
        if (1..=5).contains(&self.page) {
            for i in 0..12 {
                if let Some(c) = self.cuts.get(&format!("ball{i}")) {
                    o.push((Thing::Ball(i), [c.pivot.x - 0.125, c.pivot.y - 0.125, c.pivot.x + 0.125, c.pivot.y + 0.125]));
                }
            }
        }
        if self.page == 0 {
            for (i, x) in ACROSS.into_iter().enumerate() {
                o.push((Thing::Eyes(i), at(card(x, 1.455), 0.48, 0.34)));
                o.push((Thing::Mouth(i), at(card(x, 1.055), 0.48, 0.34)));
                o.push((Thing::Bit(i), at(card(x, 0.70), 0.48, 0.30)));
            }
            for i in 0..6 {
                o.push((Thing::Skin(i), at(vec3(0.30 + i as f32 * 0.335, 0.30, -0.29), 0.32, 0.29)));
            }
        }
        if self.page == 6 {
            for i in 0..8 {
                let p = self.paper(i).0;
                o.push((Thing::Print(i), at(p - Vec3::Y * 0.18, 0.40, 0.44)));
            }
            o.push((Thing::Words, at(card(0.62, 0.355), 1.10, 0.26)));
            o.push((Thing::Photo, at(vec3(1.76, 0.37, -0.35), 0.40, 0.44)));
        }
        o
    }
    /// where a print's bit of paper is held, and how it hangs
    fn paper(&self, i: usize) -> (Vec3, f32) {
        let f = self.feel.get(&Thing::Print(i)).copied().unwrap_or_default();
        let x = PAPERS[i % 4];
        if i < 4 { (vec3(x + self.slide, sag(x), -0.29), f.a) } else { (vec3(x, 1.085, -0.35), f.a) }
    }

    /// where the wool goes in
    fn hem(&self, page: usize) -> Vec3 {
        let (b, p) = match page {
            1 => (3, vec3(0.165, 0.985, 0.03)),
            2 => (3, vec3(0.150, 1.120, 0.05)),
            4 => (11 + 3, vec3(0.115, 0.115, 0.045)),
            5 if self.foot == Some(0) => (12, vec3(-0.075, 0.075, 0.085)),
            5 => (15, vec3(0.110, 0.080, 0.085)),
            _ => (0, vec3(0.090, 0.468, 0.085)),
        };
        self.doll.guest(REEL.y).bones[b].transform_point3(p)
    }
    fn hole(&self, i: usize) -> Vec3 {
        self.holes.get(i).copied().unwrap_or(Vec3::ZERO)
    }

    /// wool from the right ball to what it's in, or none
    fn thread(&mut self) {
        let want = if (1..=5).contains(&self.page) { self.ball(self.page) } else { None };
        for y in &mut self.yarns {
            if Some(y.ball) != want || y.page != self.page {
                y.back = true;
            }
        }
        if let Some(b) = want.filter(|_| !self.yarns.iter().any(|y| !y.back)) {
            self.yarn(b, true);
        }
    }
    fn yarn(&mut self, ball: usize, there: bool) {
        let a = self.hole(ball) + vec3(0.01, -0.03, 0.05);
        let b = self.hem(self.page);
        // laid out along the table to begin with
        let way = [a, a + vec3(-0.04, 0.03, 0.12), vec3(a.x - 0.10, 0.03, 0.42), vec3(a.x * 0.5 - 0.15, 0.012, 0.50), vec3(-0.35, 0.012, 0.46), vec3(-0.68, 0.02, 0.56), vec3(REEL.x + 0.22, 0.16, 0.56), vec3(b.x + 0.04, b.y * 0.55, b.z + 0.10), b];
        let p: Vec<Vec3> = (0..KNOTS).map(|i| { let t = i as f32 / (KNOTS - 1) as f32 * 8.; let k = (t as usize).min(7); if there { way[k].lerp(way[k + 1], t - k as f32) } else { a } }).collect();
        self.yarns.push(Yarn { ball, was: p.clone(), p, out: if there { 1. } else { 0.04 }, back: false, fly: if there { 1. } else { 0. }, page: self.page, long: a.distance(b) + if self.page < 3 { 1.25 } else { 0.62 } });
    }

    // ── what you do

    fn turn_to(&mut self, page: usize) {
        if page == self.page {
            return;
        }
        self.old = Some(self.page);
        self.page = page;
        self.since = 0.;
        self.wrote = 0.;
        self.foot = None;
        self.picked = Some(Thing::Flag(page)).filter(|_| self.pads);
        let v = 3. + self.rng.f32() * 2.;
        self.feel.entry(Thing::Flag(page)).or_default().v += v;
        self.thread();
        self.sound(Fx::Rub, 0.35, 0.8);
        self.sound(Fx::Peg, 0.30, 1.2);
    }

    fn touch(&mut self, g: &Gpu, t: Thing) {
        let kick = if self.rng.bool() { 1. } else { -1. };
        let x = self.spots().iter().find(|s| s.0 == t).map_or(0., |s| (s.1[0] + s.1[2]) / 2.);
        let toggle = |w: &mut Wear, slot: &str, opt: &str| {
            let on = w.picks.get(slot).is_some_and(|o| o == opt);
            w.picks.insert(slot.into(), if on { "none" } else { opt }.into());
        };
        match t {
            Thing::Flag(i) => self.turn_to(i),
            Thing::Hung(i) => {
                let Some(&(_, slot, opt, _)) = line(self.page).get(i) else { return };
                if slot == "foot" {
                    self.foot = if self.foot == Some(i) { None } else { Some(i) };
                    self.sound(Fx::Scribble, 0.5, x);
                    self.thread();
                    return;
                }
                if self.flights.iter().any(|f| !f.home) {
                    return;
                }
                self.sound(Fx::Peg, 0.6, x);
                self.feel.entry(t).or_default().v += kick * 1.5;
                if self.worn(slot, opt) {
                    // (he can go without a hat, or hair. not without trousers)
                    if matches!(slot, "hat" | "hair") {
                        self.flights.push(Flight { slot: slot.into(), opt: opt.into(), i, home: true, from: self.on_him(), t: 0. });
                        self.wear.picks.insert(slot.into(), "none".into());
                        self.dressed();
                        self.doll.nudge(vec3(0., 0.4, -0.6));
                        self.thread();
                    }
                    return;
                }
                self.flights.push(Flight { slot: slot.into(), opt: opt.into(), i, home: false, from: Mat4::IDENTITY, t: 0. });
                self.sound(Fx::Rub, 0.5, x);
            }
            Thing::Scrap(i) => {
                self.something();
                self.dye(self.page, Some(SCRAPS[i]), None);
                self.sound(Fx::Snip, 0.55, x);
                self.pleased(0.5);
            }
            Thing::Ball(i) => {
                self.something();
                if self.yarns.iter().any(|y| !y.back && y.ball == i) {
                    return;
                }
                for y in &mut self.yarns {
                    y.back = true;
                }
                self.yarn(i, false);
                self.sound(Fx::Rub, 0.6, x);
            }
            Thing::Eyes(i) => {
                self.wear.picks.insert("eyes".into(), RAIL[1].1[i].into());
                for (k, h) in [("button", ["3a2116", "8a1f1a", "0c0a0a", "0c0a0a"][i]), ("button2", ["6b3a1e", "24506b", "0c0a0a", "0c0a0a"][i]), ("stitch", "b3402c")] {
                    self.wear.of.insert(k.into(), (if k == "stitch" { Cloth::Wool } else { Cloth::Shiny }, hex(h)));
                }
                self.dressed();
                self.sound(Fx::Pat, 0.6, x);
                self.doll.nudge(vec3(0.2 * kick, 0., 0.5));
            }
            Thing::Mouth(i) => {
                self.wear.picks.insert("mouth".into(), RAIL[2].1[i].into());
                self.dressed();
                self.sound(Fx::Rub, 0.5, x);
            }
            Thing::Bit(i) => {
                let (s, o) = [("brows", "soft"), ("brows", "stern"), ("glasses", "round"), ("tache", "big")][i];
                toggle(&mut self.wear, s, o);
                self.dressed();
                self.sound(Fx::Pat, 0.6, x);
                self.doll.nudge(vec3(0., 0., 0.4));
            }
            Thing::Skin(i) => {
                self.wear.of.insert("skin".into(), (SKINS[i].0, hex(SKINS[i].1)));
                self.dressed();
                self.sound(Fx::Snip, 0.5, x);
                self.pleased(0.6);
            }
            Thing::Print(i) => {
                let on = self.wear.print == PRINTS[i];
                self.wear.print = if on { String::new() } else { PRINTS[i].into() };
                self.dressed();
                self.feel.entry(t).or_default().v += kick * 2.;
                self.sound(if on { Fx::Paper } else { Fx::Pat }, 0.7, x);
                if !on {
                    // pressed on, with a thump
                    self.doll.nudge(vec3(0., -0.4, -1.3));
                    self.glance = Some((vec3(REEL.x + 0.05, 0.55, 1.0), 1.1));
                }
            }
            Thing::Words => {
                self.wear.print = if self.wear.print == "words" { String::new() } else { "words".into() };
                if self.wear.words.is_empty() {
                    self.wear.words = "hello".into();
                    self.ours = true;
                    self.letters(g);
                }
                self.dressed();
                self.sound(Fx::Scribble, 0.7, x);
            }
            Thing::Photo => {
                if self.photo.is_some() && self.wear.print != "photo" {
                    self.wear.print = "photo".into();
                    self.dressed();
                    self.pleased(0.5);
                } else {
                    self.say.push(Say::Photo);
                }
                self.sound(Fx::Paper, 0.6, x);
            }
            Thing::Zip => {}
            Thing::Dice => self.luck(g),
            Thing::Done => self.leave(),
            Thing::Him if self.doll.down() || self.fell.is_some() => {}
            Thing::Him if !self.pads && self.part(self.pointer).is_some() => {
                let p = self.pointer;
                let face = self.part(p) == Some(1);
                self.hit(face, p);
            }
            Thing::Him => {
                let r = self.rng.u8(0..4);
                self.doll.do_(match r { 0 => Act::Wave, 1 => Act::Hop(2), 2 => Act::Shy, _ => Act::Hide });
                self.sound(Fx::Squash, 0.6, -1.);
                self.doll.nudge(vec3(kick, -0.6, 0.));
                self.glance = None;
            }
        }
    }

    pub fn leave(&mut self) {
        if self.leave == 0. {
            self.leave = 0.001;
            if self.fell.is_none() {
                self.doll.do_(Act::Hop(1));
            }
            self.sound(Fx::Pat, 0.6, -1.7);
        }
    }

    /// pot luck
    fn luck(&mut self, g: &Gpu) {
        if self.dice.1 < 1. {
            return;
        }
        let mut n = self.rng.usize(0..6);
        if n == self.dice.0 {
            n = (n + 1) % 6;
        }
        self.dice = (n, 0.);
        self.sound(Fx::Dice, 0.8, -0.5);
        let r = |g: &mut fastrand::Rng, l: &[&str]| l[g.usize(0..l.len())].to_string();
        for (s, l) in RAIL {
            let v = match s {
                "hat" => r(&mut self.rng, &["none", "none", "beanie", "usher"]),
                "brows" | "glasses" | "tache" => if self.rng.f32() < 0.72 { "none".into() } else { r(&mut self.rng, &l[1..]) },
                "hair" => r(&mut self.rng, &l[..4]),
                "eyes" => { let i = self.rng.usize(0..4); for (k, h) in [("button", ["3a2116", "8a1f1a", "0c0a0a", "0c0a0a"][i]), ("button2", ["6b3a1e", "24506b", "0c0a0a", "0c0a0a"][i])] { self.wear.of.insert(k.into(), (Cloth::Shiny, hex(h))); } l[i].to_string() }
                _ => r(&mut self.rng, l),
            };
            self.put_on(s, &v);
        }
        let skin = SKINS[self.rng.usize(0..6)];
        self.wear.of.insert("skin".into(), (skin.0, hex(skin.1)));
        self.foot = None;
        // colours that go: one loud, one quiet, one dark, shuffled
        let mut c = [r(&mut self.rng, &["b8452c", "c98a2e", "8f1f22", "2f5a45"]), r(&mut self.rng, &["efe4cc", "a87a3e", "8fa2a6", "4f6b52"]), r(&mut self.rng, &["27374f", "5a3a24", "38517a", "1c1a1b"])];
        self.rng.shuffle(&mut c);
        for (p, h) in [(3, c[0].clone()), (4, c[1].clone()), (5, c[2].clone()), (2, c[2].clone()), (1, r(&mut self.rng, &["5a3a24", "1c1a1b", "a87a3e", "b8452c", "efe4cc", "8f1f22"]))] {
            let cl = SCRAPS[match p { 5 => 2, 2 => [1, 2, 3][self.rng.usize(0..3)], _ => self.rng.usize(0..5) }];
            self.dye(p, Some(cl), Some(hex(&h)));
        }
        self.wear.print = if self.rng.f32() < 0.35 { String::new() } else { PRINTS[self.rng.usize(0..8)].into() };
        self.dressed();
        self.letters(g);
        self.flights.clear();
        self.thread();
        self.doll.nudge(vec3(self.rng.f32() * 2. - 1., 0.8, 0.6));
        self.doll.do_(Act::Hop(1));
    }

    /// One moment. What the app should hear about comes back.
    pub fn step(&mut self, g: &Gpu, people: &Wardrobe, dt: f32, h: &Hands) -> Vec<Say> {
        self.t += dt;
        self.since += dt;
        let soft = |k: f32| 1. - (-dt * k).exp();
        toward(&mut self.fade, if self.leave > 0.95 { 0. } else { 1. }, soft(if self.leave > 0. { 7. } else { 5. }));

        // the line's pulled along: the old things go off to one side, the new ones come back the same way
        if self.old.is_some() {
            self.slide += dt * (2. + self.slide * 16.);
            if self.slide > 2.9 {
                self.slide = 2.9;
                self.old = None;
                for (i, _) in line(self.page).iter().enumerate() {
                    self.feel.insert(Thing::Hung(i), Feel::default());
                }
            }
        } else if self.slide > 0. {
            let was = self.slide;
            toward(&mut self.slide, 0., soft(6.5));
            if self.slide < 0.002 {
                self.slide = 0.;
            }
            let v = (was - self.slide) / dt.max(1e-3);
            for i in 0..4 {
                for t in [Thing::Hung(i), Thing::Print(i)] {
                    self.feel.entry(t).or_default().v -= v * dt * 3.2;
                }
            }
        }

        // the marker goes round what's picked
        if self.since > 0.12 {
            self.wrote = (self.wrote + dt * 2.7).min(1.2);
        }

        // pointing
        let view = self.view();
        if let Some((x, y)) = h.point {
            let p = vec2(x * view.x / 2., y * view.y / 2.);
            if p.distance(self.pointer) > 0.004 {
                self.pads = false;
            }
            self.pointer = p;
        }
        let spots = self.spots();
        let gone = self.leave > 0.;
        if h.dpad != (0, 0) && !gone {
            self.pads = true;
            let mid = |s: &[f32; 4]| vec2((s[0] + s[2]) / 2., (s[1] + s[3]) / 2.);
            let from = self.picked.and_then(|p| spots.iter().find(|s| s.0 == p)).map(|s| mid(&s.1));
            let d = vec2(h.dpad.0 as f32, -h.dpad.1 as f32);
            self.picked = match from {
                None => Some(Thing::Flag(self.page)),
                Some(_) if self.picked == Some(Thing::Zip) && d.y != 0. => {
                    self.zip_to(clamp(self.zip - d.y * 0.12, 0., 1.));
                    self.picked
                }
                Some(f) => spots
                    .iter()
                    .filter(|s| Some(s.0) != self.picked)
                    .filter_map(|s| { let v = mid(&s.1) - f; let a = v.dot(d); (a > 0.04).then(|| (s.0, a + (v - d * a).length() * 2.4)) })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|s| s.0)
                    .or(self.picked),
            };
        }
        let inside = |s: &[f32; 4], p: Vec2| p.x > s[0] && p.x < s[2] && p.y > s[1] && p.y < s[3];
        let hot = if gone { None } else if self.pads { self.picked } else if self.drag.is_some() { self.drag } else {
            // (small things first: he takes up a lot of room)
            spots.iter().filter(|s| inside(&s.1, self.pointer)).min_by(|a, b| { let k = |s: &[f32; 4]| (s[2] - s[0]) * (s[3] - s[1]); k(&a.1).total_cmp(&k(&b.1)) }).map(|s| s.0)
        };
        if hot != self.hot {
            if let Some(t) = hot {
                let way = if self.rng.bool() { 0.9 } else { -0.9 };
                self.feel.entry(t).or_default().v += way;
                if !matches!(t, Thing::Him | Thing::Zip) {
                    let x = self.pointer.x;
                    self.sound(Fx::Rub, 0.10, x);
                }
            }
            self.hot = hot;
        }
        if (h.click || h.press) && !gone {
            if let Some(t) = hot {
                if h.click && matches!(t, Thing::Zip | Thing::Him) {
                    self.drag = Some(t);
                    self.dragged = 0.;
                } else {
                    self.touch(g, t);
                }
            }
        }
        if h.back && !gone {
            self.leave();
        }
        // held: the zip follows your hand, and he turns round
        if let Some(t) = self.drag {
            if !h.down {
                if t == Thing::Him && self.dragged.abs() < 0.03 {
                    self.touch(g, t);
                }
                self.drag = None;
            } else if t == Thing::Zip {
                let y = under(self.pointer, -0.40).y;
                self.zip_to(clamp((1.585 - y) / 0.585, 0., 1.));
            }
        }
        let was = self.pointer_was;
        if self.drag == Some(Thing::Him) && h.down && self.fell.is_none() {
            let dx = self.pointer.x - was.x;
            self.dragged += dx.abs();
            if self.dragged > 0.03 {
                self.doll.yaw += dx * 4.2;
                self.doll.nudge(vec3(dx * 4., 0., 0.));
            }
        }
        self.pointer_was = self.pointer;

        // typing, for the words
        if self.page == 6 && !gone && (!h.typed.is_empty() || h.rub) {
            if self.wear.print != "words" || std::mem::take(&mut self.ours) {
                self.wear.words.clear();
                self.wear.print = "words".into();
            }
            if h.rub {
                self.wear.words.pop();
            }
            for c in h.typed.chars().filter(|c| !c.is_control()) {
                if self.wear.words.chars().count() < 28 {
                    self.wear.words.push(c);
                }
            }
            self.letters(g);
            self.dressed();
            self.sound(Fx::Scribble, 0.35, 0.5);
        }

        if hot == self.named.0 { self.named.1 += dt } else { self.named = (hot, 0.) }
        self.hits = (self.hits - dt * 0.62).max(0.);
        if let Some(c) = &mut self.cry {
            c.2 += dt;
        }
        self.cry = self.cry.filter(|c| c.2 < 1.1);
        if let Some(d) = &mut self.dent {
            d.1 += dt;
        }
        self.dent = self.dent.filter(|d| d.1 < 0.34);

        // everything settles
        for (t, f) in self.feel.iter_mut() {
            f.up += ((Some(*t) == hot) as u8 as f32 - f.up) * soft(14.);
            let k = match t { Thing::Hung(_) | Thing::Print(0..=3) => (26., 1.5), Thing::Flag(_) => (90., 4.), _ => (130., 7.) };
            f.v += (-f.a * k.0 - f.v * k.1) * dt;
            f.a = clamp(f.a + f.v * dt, -0.7, 0.7);
        }
        if self.dice.1 < 1. {
            self.dice.1 = (self.dice.1 + dt / 0.62).min(1.);
        }

        self.fly(people, dt);
        self.wind(dt);
        // stuffing takes a moment to move
        let want = 0.92 + 0.43 * self.zip;
        if (self.wear.build - want).abs() > 0.0005 {
            toward(&mut self.wear.build, want, soft(7.));
            self.dressed();
        }

        // him: he watches what you're doing
        if let Some(q) = &mut self.glance {
            q.1 -= dt;
            if q.1 < 0. {
                self.glance = None;
            }
        }
        let at = if self.pads { hot.and_then(|p| spots.iter().find(|s| s.0 == p)).map_or(self.pointer, |s| vec2((s.1[0] + s.1[2]) / 2., (s.1[1] + s.1[3]) / 2.)) } else { self.pointer };
        self.doll.look = if self.drag == Some(Thing::Him) { None } else if self.leave > 0. { Some(EYE) } else {
            Some(match self.glance {
                Some((p, _)) => p - Vec3::Y * REEL.y,
                None => { let p = under(at, 0.9); vec3(REEL.x + (p.x - REEL.x) * 0.42, 0.95 + (p.y - REEL.y - 0.95) * 0.7, 1.35) }
            })
        };
        if self.fell.is_none() && self.doll.act != Act::Stand && !matches!(self.doll.act, Act::Hop(_)) {
            self.acting += dt;
            if self.acting > 3.3 {
                self.doll.do_(Act::Stand);
            }
        } else {
            self.acting = 0.;
        }
        // where it hurts
        self.doll.hurt += ((self.sore.1 > 0. || self.fell.is_some()) as u8 as f32 - self.doll.hurt) * soft(if self.sore.1 > 0. { 14. } else { 2.2 });
        self.doll.reach = [None; 2];
        if self.sore.1 > 0. {
            self.sore.1 -= dt;
            let k = clamp(self.sore.1 / 0.25, 0., 1.) * 0.95;
            let q = glam::Quat::from_rotation_y(self.doll.yaw);
            if self.sore.0 == 0. {
                for (i, x) in [-0.045, 0.045].into_iter().enumerate() {
                    self.doll.reach[i] = Some((self.doll.spot(1, vec3(x, 0.60, 0.185 * self.wear.build)), k));
                }
            } else {
                // (his head went that way, so it's the other cheek)
                let i = if self.sore.0 > 0. { 0 } else { 1 };
                self.doll.reach[i] = Some((self.doll.head() + q * vec3(-self.sore.0 * 0.175, -0.05, 0.11), k));
            }
        }
        // (he stays on his reel, unless you've had him off it)
        match &mut self.fell {
            None => self.doll.at = vec3(REEL.x, 0., REEL.z),
            Some((t, from)) => {
                if !self.doll.down() {
                    let was = *t;
                    if was == 0. {
                        *from = self.doll.at;
                    }
                    *t += dt;
                    // sits there a moment, has a think, and up he gets
                    const THINK: f32 = 1.35;
                    if was < THINK && *t >= THINK {
                        self.doll.spring_up();
                    }
                    if *t >= THINK {
                        let k = ease((*t - THINK) / 0.42);
                        self.doll.at = from.lerp(vec3(REEL.x, 0., REEL.z), k);
                    }
                    if *t > THINK + 0.55 {
                        self.fell = None;
                        self.glance = Some((EYE - Vec3::Y * 0.3, 1.8));
                        self.cry = Some((["right.", "ok. ok.", "finished?"][self.rng.usize(0..3)], shot(vec3(REEL.x, REEL.y + 1.05, REEL.z)) + vec2(0.32, 0.22), 0.));
                    }
                }
            }
        }
        self.doll.step(dt, REEL.y);
        let noise: Vec<_> = self.doll.noise.drain(..).collect();
        for (f, v) in noise {
            self.sound(f, v * 0.9, REEL.x);
        }

        if self.leave > 0. {
            self.leave += dt;
            if self.leave > 1.45 && !self.said {
                self.said = true;
                self.say.push(Say::Dressed(self.wear.write().to_string()));
            }
        }
        std::mem::take(&mut self.say)
    }

    fn zip_to(&mut self, z: f32) {
        self.zip = z;
        let tooth = (z * 34.) as i32;
        if tooth != self.tooth {
            self.tooth = tooth;
            self.sound(Fx::Zip, 0.8, -1.8);
            self.doll.nudge(vec3(0., 0.10, 0.));
        }
    }

    /// clothes on their way over
    fn fly(&mut self, people: &Wardrobe, dt: f32) {
        let mut land = vec![];
        for f in &mut self.flights {
            f.t += dt / if f.home { 0.46 } else { 0.38 };
            if f.t >= 1. {
                land.push((f.slot.clone(), f.opt.clone(), f.i, f.home));
            }
        }
        self.flights.retain(|f| f.t < 1.);
        for (slot, opt, i, home) in land {
            if home {
                self.feel.entry(Thing::Hung(i)).or_default().v += 2.2;
                self.sound(Fx::Peg, 0.5, line(self.page).get(i).map_or(0., |l| l.0));
                continue;
            }
            // what he had on goes back where it was
            let had = self.wear.picks.get(&slot).cloned().unwrap_or_default();
            if let Some(j) = line(self.page).iter().position(|l| l.1 == slot && l.2 == had) {
                self.flights.push(Flight { slot: slot.clone(), opt: had, i: j, home: true, from: self.on_him(), t: 0. });
            }
            self.put_on(&slot, &opt);
            let k = if matches!(slot.as_str(), "hat" | "hair") { 1. } else { 0.6 };
            self.doll.nudge(vec3(self.rng.f32() * 1.2 - 0.6, -0.9 * k, 0.9));
            self.glance = Some((vec3(REEL.x + 0.05, 0.55, 1.0), 1.0));
            self.sound(Fx::Flop, 0.5, -1.);
            self.thread();
        }
        let _ = people;
    }

    /// wool: hangs, lies on the table, and doesn't go through the reel
    fn wind(&mut self, dt: f32) {
        let hem = self.hem(self.page);
        let holes: Vec<Vec3> = self.yarns.iter().map(|y| self.hole(y.ball)).collect();
        let mut knitted = None;
        let mut home = vec![];
        for (y, hole) in self.yarns.iter_mut().zip(&holes) {
            if y.back {
                y.out -= dt * 3.4;
            } else {
                y.out = (y.out + dt * 2.6).min(1.);
                if y.fly < 1. {
                    y.fly += dt / 0.52;
                    if y.fly >= 1. {
                        knitted = Some((y.page, y.ball));
                    }
                }
            }
            if y.out <= 0.02 {
                home.push(y.ball);
                continue;
            }
            let a = *hole + vec3(0.01, -0.03, 0.05);
            let k = ease(y.fly);
            let end = a.lerp(hem, k) + Vec3::Y * (k * (1. - k) * 2.2) + Vec3::Z * (k * (1. - k) * 1.2);
            let step = y.long / (KNOTS - 1) as f32 * y.out;
            let n = 4;
            let q = dt / n as f32;
            for _ in 0..n {
                for i in 0..KNOTS {
                    let p = y.p[i];
                    let v = (p - y.was[i]) * (1. - 2.2 * q).max(0.);
                    y.was[i] = p;
                    y.p[i] = p + v.clamp_length_max(0.10) - Vec3::Y * 9.8 * q * q;
                }
                for _ in 0..10 {
                    y.p[0] = a;
                    if !y.back {
                        y.p[KNOTS - 1] = end;
                    }
                    for i in 0..KNOTS - 1 {
                        let d = y.p[i + 1] - y.p[i];
                        let l = d.length().max(1e-6);
                        let e = d * ((l - step) / l) * if l > step { 0.5 } else { 0.12 };
                        y.p[i] += e;
                        y.p[i + 1] -= e;
                    }
                    // (wool's springy: it doesn't kink)
                    for i in 0..KNOTS - 2 {
                        let d = y.p[i + 2] - y.p[i];
                        let l = d.length().max(1e-6);
                        let least = step * 1.86;
                        if l < least {
                            let e = d * ((l - least) / l) * 0.32;
                            y.p[i] += e;
                            y.p[i + 2] -= e;
                        }
                    }
                    for i in 1..KNOTS - 1 {
                        let p = &mut y.p[i];
                        if p.y < 0.012 {
                            p.y = 0.012;
                            // the table holds on to it
                            let w = y.was[i];
                            p.x += (w.x - p.x) * 0.35;
                            p.z += (w.z - p.z) * 0.35;
                        }
                        // in front of the egg box, round the reel, clear of his legs
                        if p.x > 0.10 && p.y < 0.52 {
                            p.z = p.z.max(0.16 + (0.52 - p.y) * 0.20 - (if i < 8 { 0.10 } else { 0. }));
                        }
                        let d = vec2(p.x - REEL.x, p.z - REEL.z);
                        let r = if p.y < 0.225 { 0.335 } else if p.y < 0.85 && i < KNOTS - 5 { 0.17 } else { 0. };
                        if d.length() < r {
                            let d = d.normalize_or(Vec2::Y) * r;
                            (p.x, p.z) = (REEL.x + d.x, REEL.z + d.y);
                        }
                    }
                }
            }
        }
        self.yarns.retain(|y| y.out > 0.02);
        for b in home {
            // back in its hole, with a bounce
            self.feel.entry(Thing::Ball(b)).or_default().v += 5.;
        }
        if let Some((p, b)) = knitted {
            self.dye(p, None, Some(hex(WOOL[b])));
            self.sound(Fx::Pat, 0.5, -1.);
            self.pleased(0.7);
        }
    }

    // ── drawing

    pub fn resize(&mut self, g: &Gpu, w: i32, h: i32, quality: u8) {
        if (w, h, quality) == (self.size.0, self.size.1, self.quality) && self.main.is_some() {
            return;
        }
        (self.size, self.quality) = ((w, h), quality);
        for c in self.main.take().into_iter().chain(self.soft.drain(..)) {
            c.free(&g.gl);
        }
        self.main = Some(Canvas::new(g, w, h, glow::RGBA16F, [2, 4, 4][quality.min(2) as usize], true));
        self.soft = (0..4).map(|_| Canvas::new(g, w / 3, h / 3, glow::RGBA8, 0, false)).collect();
    }
    /// how much of the table's in the window
    fn view(&self) -> Vec2 {
        let a = self.size.0.max(1) as f32 / self.size.1.max(1) as f32;
        if a >= W / H { vec2(H * a, H) } else { vec2(W, W / a) }
    }

    pub fn draw(&mut self, g: &Gpu, people: &Wardrobe, onto: Option<&Canvas>, upside_down: bool) {
        let gl: &Gl = &g.gl;
        for n in [self.named.0.and_then(|t| self.name(t)), self.cry.map(|c| c.0)].into_iter().flatten() {
            if !self.names.contains_key(n) {
                let w = (self.fonts.width("hand", 92., n, 0.) + 28.).ceil();
                let mut p = Sheet::new(&self.fonts, w as u32, 128, 1.);
                p.text("hand", 92., n, w / 2., 90., tiny_skia::Color::WHITE, At::Mid, 0.);
                self.names.insert(n, (gpu::picture(g, &p.pixels(), w as u32, 128, Kind::Data, false, true), w / 128.));
            }
        }
        let (Some(main), soft) = (self.main.take(), std::mem::take(&mut self.soft)) else { return };
        let v = self.view();
        let scale = [2. / v.x, 2. / v.y, 0., 0.];
        let (r, u, f) = axes();
        let see = Mat4::look_at_rh(EYE, EYE + f, u);
        let proj = Mat4::perspective_rh_gl(2. * (v.y / 2. / FAR).atan(), v.x / v.y, 1., 30.);
        let _ = r;

        // who's in the picture
        let light = Light::lamps(&[(vec3(-1.8, 2.55, 2.7), vec3(1.0, 0.86, 0.68) * 2.35), (vec3(2.8, 1.2, 3.6), vec3(0.74, 0.86, 1.0) * 0.62), (vec3(0.4, 2.0, 0.9), vec3(1., 0.84, 0.64) * 0.40)], vec3(0.40, 0.355, 0.315));
        let him = self.doll.guest(REEL.y);
        let mut near: Vec<Guest> = vec![];
        for page in [Some(self.page).filter(|_| self.old.is_none()), self.old].into_iter().flatten() {
            for (i, (_, slot, opt, _)) in line(page).iter().enumerate() {
                if *slot != "foot" && !self.worn(slot, opt) && !self.flights.iter().any(|f| f.i == i && f.slot == *slot) {
                    let mut t = self.thing(self.hang(people, page, i), self.just(slot, opt), [1., 0., 0., 0.]);
                    let v = self.feel.get(&Thing::Hung(i)).map_or(0., |f| f.v);
                    t.sway = [vec3(-v * 0.012, 0., 0.006 * (self.t * 1.3 + i as f32 * 2.).sin()); 2];
                    near.push(t);
                }
            }
        }
        let mut flying: Vec<Guest> = vec![];
        for f in &self.flights {
            let (Some(_), line) = (line(self.page).get(f.i), self.hang(people, self.page, f.i)) else { continue };
            let (a, b) = if f.home { (f.from, line) } else { (line, self.on_him()) };
            let k = ease(f.t);
            let (s0, r0, t0) = a.to_scale_rotation_translation();
            let (s1, r1, t1) = b.to_scale_rotation_translation();
            let up = (k * PI).sin();
            let m = Mat4::from_scale_rotation_translation(s0.lerp(s1, k), r0.slerp(r1, k) * glam::Quat::from_rotation_z(up * 0.35 * if f.home { -1. } else { 1. }), t0.lerp(t1, k) + vec3(0., up * 0.16, up * 0.55));
            let mut t = self.thing(m, self.just(&f.slot, &f.opt), [1., 0., 0., 0.]);
            t.sway = [vec3(if f.home { -0.03 } else { 0.03 } * up, 0.01 * up, 0.); 2];
            flying.push(t);
        }
        let mut stuck: Vec<Guest> = vec![];
        if self.page == 0 {
            let show = ease((self.since - 0.05) / 0.3);
            for (i, x) in ACROSS.into_iter().enumerate() {
                let sets: [(&str, &str, f32, f32, f32, Thing, f32); 3] = [
                    ("eyes", RAIL[1].1[i], 1.485, 1.75, -0.326, Thing::Eyes(i), 0.85),
                    ("mouth", RAIL[2].1[i], 1.10, 2.7, -0.330, Thing::Mouth(i), 0.25),
                    [("brows", "soft", 0.735, 2.3, -0.325, Thing::Bit(i), 0.5), ("brows", "stern", 0.735, 2.3, -0.325, Thing::Bit(i), 0.5), ("glasses", "round", 0.735, 1.55, -0.325, Thing::Bit(i), 0.5), ("tache", "big", 0.735, 2.2, -0.325, Thing::Bit(i), 0.5)][i],
                ];
                for (slot, opt, y, s, z, t, flat) in sets {
                    if self.worn(slot, opt) {
                        continue;
                    }
                    let (lo, hi) = people.size(slot, opt);
                    let f = self.feel.get(&t).copied().unwrap_or_default();
                    let s = s * show * (1. + 0.08 * f.up);
                    let m = Mat4::from_translation(vec3(x, y, z)) * Mat4::from_rotation_z(f.a * 0.6) * Mat4::from_scale(vec3(s, s * if slot == "tache" { 1.7 } else { 1. }, s * flat)) * Mat4::from_translation(-(lo + hi) / 2.);
                    let mut w = self.just(slot, opt);
                    if slot == "eyes" {
                        for (k, h) in [("button", ["3a2116", "8a1f1a", "0c0a0a", "0c0a0a"][i]), ("button2", ["6b3a1e", "24506b", "0c0a0a", "0c0a0a"][i])] {
                            w.of.insert(k.into(), (Cloth::Shiny, hex(h)));
                        }
                        w.of.insert("stitch".into(), (Cloth::Wool, hex("b3402c")));
                    }
                    stuck.push(self.thing(m, w, [1.1, 0., 0., 0.]));
                }
            }
        }

        unsafe {
            // their shadows on the cardboard, as the lamp throws them
            let wall = |z: f32| {
                let l = LAMP;
                // (everything negative, so what's in front stays in front)
                Mat4::from_cols(Vec4::new(l.z - z, 0., 0., 0.), Vec4::new(0., l.z - z, 0., 0.), Vec4::new(-l.x, -l.y, -z, -1.), Vec4::new(l.x * z, l.y * z, l.z * z, l.z))
            };
            gl.disable(glow::BLEND);
            gl.disable(glow::DEPTH_TEST);
            for (c, who) in [(0usize, vec![&him]), (1, near.iter().chain(&stuck).collect::<Vec<_>>())] {
                soft[c * 2].on(gl);
                gl.clear_color(0., 0., 0., 0.);
                gl.clear(glow::COLOR_BUFFER_BIT);
                // (what's sewn to a card throws its shadow on the card)
                people.shape(gl, &who, see * wall(if c == 1 && self.page == 0 { -0.362 } else { -0.44 }), proj);
                gl.bind_vertex_array(Some(self.grid.0));
                self.blur.on(gl);
                let wide = [0.0125, 0.0036][c];
                for (a, b, s) in [(c * 2, c * 2 + 1, [wide / v.x, 0.]), (c * 2 + 1, c * 2, [0., wide / v.y])] {
                    soft[b].on(gl);
                    self.blur.tex(gl, "t", Some(soft[a].tex.id));
                    self.blur.set(gl, "step_", &s);
                    gl.draw_arrays(glow::TRIANGLES, 0, self.grid.1);
                }
            }

            // the shadows people throw on themselves
            people.shown.set(std::env::var("SHOWN").ok().and_then(|v| v.parse().ok()).unwrap_or(0.37));
            let mut who: Vec<(&Guest, Light)> = vec![(&him, light)];
            who.extend(flying.iter().chain(&near).chain(&stuck).map(|g| (g, light)));
            people.cast(gl, &who);

            main.on(gl);
            gl.clear_color(0.004, 0.003, 0.003, 1.);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.depth_mask(false);
        }
        let d = Draw { gl, s: self, scale, res: self.size };
        d.picture(self.plate, [-3., -1.65, 3., 1.65], vec2(0., 0.), &PUT, None);
        d.shade(soft[0].tex, 0.62);
        let show = ease((self.since - 0.02) / 0.28);
        let feel = |t: Thing| self.feel.get(&t).copied().unwrap_or_default();
        let breeze = |k: f32| vec2(0.006 * (self.t * 1.1 + k * 2.3).sin(), 0.);

        // the zip
        d.cut(&format!("zip{:02}", (self.zip * 12.).round() as usize), &Put { lit: 1. + 0.10 * feel(Thing::Zip).up, ..PUT }, None);
        // flags: the one you're on is bigger
        for i in 0..7 {
            let (f, on) = (feel(Thing::Flag(i)), i == self.page);
            let n = format!("flag_{}", PAGES[i]);
            let k = if on { 0.80 + 0.20 * ease(self.since / 0.22) + 0.05 * (self.since * 11.).sin() * (-self.since * 7.).exp() } else { 0.72 };
            d.cut(&n, &Put { size: k * (1. + 0.05 * f.up), turn: f.a * 0.35, sway: breeze(i as f32) + vec2(f.a * 0.10, 0.), lit: if on { 1.06 } else { 0.80 + 0.22 * f.up }, ..PUT }, None);
        }
        let pegged = (1..=6).contains(&self.page) || self.old.is_some_and(|o| o > 0);
        if pegged {
            d.cut("line", &Put { alpha: if self.page == 0 { 1. - show } else if self.old == Some(0) { show } else { 1. }, ..PUT }, None);
        }
        let pop = |i: f32| ease((self.since - 0.06 - i * 0.035) / 0.20);
        if (1..=5).contains(&self.page) {
            let rise = if self.old.is_none_or(|o| (1..=5).contains(&o)) { 1. } else { show };
            d.cut("box", &Put { alpha: rise, ..PUT }, None);
            for i in 0..12 {
                if self.yarns.iter().any(|y| y.ball == i) {
                    continue;
                }
                let f = feel(Thing::Ball(i));
                let c = self.cuts.get(&format!("ball{i}")).map_or(Vec2::ZERO, |c| c.pivot);
                d.cut(&format!("ball{i}"), &Put { to: Some(c + vec2(0., 0.022 * f.up + f.a.abs() * 0.10)), turn: f.a * 0.8 - f.up * 0.14, size: 1. + 0.05 * f.up, alpha: rise, lit: 1. + 0.10 * f.up, ..PUT }, None);
            }
        }
        if (2..=5).contains(&self.page) {
            let now = self.now(self.page).map(|c| c.0);
            for (i, s) in SCRAPS.iter().enumerate() {
                let f = feel(Thing::Scrap(i));
                let p = pop(i as f32);
                let on = now == Some(*s);
                let mid = shot(vec3(0.16 + i as f32 * 0.425, 0.835 + if i % 2 == 0 { 0.014 } else { -0.014 }, -0.345));
                d.cut(&format!("scrap{i}"), &Put { turn: f.a * 0.4 + (1. - p) * 0.3, size: (0.8 + 0.2 * p) * (1. + 0.05 * f.up), sway: breeze(i as f32 + 9.) + vec2(f.a * 0.06, 0.), alpha: p, lit: 1. + 0.08 * f.up, ..PUT }, on.then_some((PAGES[self.page], mid, vec2(0.375, 0.281))));
            }
        }
        if self.page == 0 {
            for i in 0..4 {
                let f = feel(Thing::Eyes(i));
                let p = pop(i as f32);
                d.cut(&format!("card{i}"), &Put { turn: f.a * 0.3 + (1. - p) * 0.2, alpha: p, lit: 1. + 0.05 * f.up, ..PUT }, None);
            }
            d.cut("sampler", &Put { alpha: pop(3.), ..PUT }, None);
            d.cut("strip", &Put { alpha: pop(4.), ..PUT }, None);
            let skin = self.wear.of.get("skin").copied();
            for i in 0..6 {
                let f = feel(Thing::Skin(i));
                let p = pop(4. + i as f32);
                let on = skin.is_some_and(|s| s.0 == SKINS[i].0 && (0..3).all(|k| (s.1[k] - hex(SKINS[i].1)[k]).abs() < 0.01));
                let mid = shot(vec3(0.30 + i as f32 * 0.335, 0.30 + if i % 2 == 0 { 0.012 } else { -0.012 }, -0.30));
                d.cut(&format!("skin{i}"), &Put { turn: f.a * 0.4 + (1. - p) * 0.3, size: 1. + 0.05 * f.up, sway: vec2(f.a * 0.05, 0.), alpha: p, lit: 1. + 0.06 * f.up, ..PUT }, on.then_some(("skin", mid, vec2(0.300, 0.225))));
            }
            // where his came from: just the holes
            let eyes = self.wear.picks.get("eyes").and_then(|e| RAIL[1].1.iter().position(|o| o == e));
            if let Some(i) = eyes {
                for (a, b, c) in [(-1., -1., 1.), (-1., 1., 1.), (1., -1., 1.), (1., 1., 1.), (-1., -1., -1.), (-1., 1., -1.), (1., -1., -1.), (1., 1., -1.)] {
                    d.dot(vec3(ACROSS[i] + a * 0.112 + b * 0.014, 1.484 + c * 0.014, -0.352), 0.0046, [0.02, 0.012, 0.01], 0.85, 0.3);
                }
            }
            if let Some(i) = self.wear.picks.get("mouth").and_then(|e| RAIL[2].1.iter().position(|o| o == e)) {
                for k in 0..9 {
                    let u = k as f32 / 4. - 1.;
                    let y = [0.040 * u * u, 0.026 * u + 0.03 * u.max(0.) * u, 0., 0.][i];
                    let p = if i == 3 { vec3(ACROSS[i] + 0.04 * (u * PI).cos(), 1.10 + 0.045 * (u * PI).sin(), -0.336) } else { vec3(ACROSS[i] + u * [0.115, 0.115, 0.07, 0.][i], 1.088 + y, -0.336) };
                    d.dot(p, 0.0050, [0.045, 0.02, 0.01], 0.85, 0.3);
                }
            }
        }
        if self.page == 6 || self.old == Some(6) {
            for i in 0..8 {
                if self.old == Some(6) && i > 3 {
                    continue;
                }
                let (p, a) = self.paper(i);
                let f = feel(Thing::Print(i));
                let k = if i < 4 { 1. } else { pop(i as f32) };
                let to = shot(p);
                d.cut(&format!("paper{}", i % 3), &Put { to: Some(to), turn: a + if i > 3 { (1. - k) * 0.3 } else { 0. }, size: 1. + 0.05 * f.up, sway: breeze(i as f32 + 3.), lit: 1. + 0.04 * f.up, alpha: k }, None);
                let n = PRINTS[i];
                if let Some(t) = self.prints.get(n).or_else(|| self.prints.get(&format!("{n}_d"))) {
                    d.print(*t, to, a, vec2(0., -0.185) * (1. + 0.05 * f.up), 0.125 * (1. + 0.05 * f.up), k);
                }
                if i > 3 {
                    d.cut(&format!("pin{}", (i * 3 + 1) % 4), &Put { to: Some(to), alpha: k, ..PUT }, None);
                }
            }
            if self.page == 6 {
                d.cut("strip2", &Put { alpha: pop(4.), ..PUT }, None);
                let c = shot(card(0.62, 0.352));
                if let Some(t) = self.words[2] {
                    d.picture(t, [c.x - 0.48, c.y - 0.075, c.x + 0.48, c.y + 0.075], c, &Put { alpha: pop(4.) * 0.93, turn: 0.02, ..PUT }, None);
                }
                let f = feel(Thing::Photo);
                d.cut("polaroid", &Put { turn: f.a * 0.3, size: 1. + 0.04 * f.up, alpha: pop(6.), ..PUT }, None);
                if let Some(t) = self.photo {
                    let c = shot(vec3(1.763, 0.395, -0.338));
                    d.picture(t, [c.x - 0.129, c.y - 0.129, c.x + 0.129, c.y + 0.129], self.cuts.get("polaroid").map_or(c, |p| p.pivot), &Put { turn: f.a * 0.3 - 0.06, size: 1. + 0.04 * f.up, lit: 0.62, alpha: pop(6.), ..PUT }, None);
                }
            }
        }
        d.shade(soft[2].tex, 0.50);
        // the dice, thrown
        {
            let f = feel(Thing::Dice);
            let k = self.dice.1;
            let c = self.cuts.get("dice0").map_or(Vec2::ZERO, |c| c.pivot);
            let hop = (k * PI).sin() * 0.42 * (1. - k * 0.25) + if k > 0.80 && k < 1. { ((k - 0.80) / 0.20 * PI).sin() * 0.03 } else { 0. };
            let n = if k < 1. { (self.dice.0 + 5 - (k * 5.) as usize) % 6 } else { self.dice.0 };
            d.cut(&format!("dice{n}"), &Put { to: Some(c + vec2(0., hop + 0.012 * f.up)), turn: if k < 1. { (1. - k) * -TAU * 1.5 } else { f.a * 0.3 }, ..PUT }, None);
        }
        let f = feel(Thing::Done);
        d.cut("sign", &Put { turn: f.a * 0.25, size: 1. + 0.05 * f.up, lit: 1. + 0.08 * f.up, ..PUT }, None);
        // where his feet press on the reel
        for b in [12usize, 15] {
            let w = him.bones[b].transform_point3(vec3(if b == 12 { -0.095 } else { 0.095 }, 0.0, 0.045));
            let up = (w.y - REEL.y).max(0.);
            let c = shot(vec3(w.x + 0.012, REEL.y, w.z - 0.01));
            d.blob(c, vec2(0.105 + up, 0.030 + up * 0.3), 0., [0., 0., 0.], 0.62 / (1. + up * 14.), 1.);
        }

        // him, and the clothes
        unsafe {
            gl.disable(glow::BLEND);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_mask(true);
            gl.front_face(glow::CCW);
            gl.cull_face(glow::BACK);
            let mut who: Vec<(&Guest, Light)> = vec![(&him, light)];
            who.extend(flying.iter().chain(&near).chain(&stuck).map(|g| (g, light)));
            people.draw(gl, &who, see, proj, EYE, self.quality.max(1), self.quality > 0, 0.);
            people.shown.set(0.);
            gl.disable(glow::DEPTH_TEST);
            gl.depth_mask(false);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.disable(glow::CULL_FACE);
        }

        // pegs over the top of them
        for page in [Some(self.page).filter(|_| self.old.is_none()), self.old].into_iter().flatten() {
            for (i, (x, slot, opt, _)) in line(page).iter().enumerate() {
                let (p, a) = self.hung(page, i);
                let away = self.worn(slot, opt) || self.flights.iter().any(|f| f.i == i && f.slot == *slot);
                let f = feel(Thing::Hung(i));
                let gap = match *slot { _ if away || *slot == "foot" => 0.088, "top" => 0.088, "bottom" => 0.075, "hair" => 0.10, _ if *opt == "beanie" => 0.155, _ => 0.125 };
                if *slot == "foot" {
                    d.cut(["note_left", "note_right"][i.min(1)], &Put { to: Some(shot(p)), turn: a, size: 1.18 * (1. + 0.05 * f.up), sway: breeze(i as f32), ..PUT }, None);
                } else if away && !self.flights.iter().any(|f| f.i == i) {
                    d.cut("note_on", &Put { to: Some(shot(p)), turn: a, size: 1. + 0.04 * f.up, sway: breeze(i as f32), ..PUT }, None);
                }
                for s in [-1., 1.] {
                    let q = vec3(p.x + s * gap, sag(x + s * gap), -0.262);
                    d.cut(&format!("peg{}", (i * 2 + (s > 0.) as usize) % 3), &Put { to: Some(shot(q)), turn: a * 0.5, ..PUT }, None);
                }
            }
        }
        if self.page == 6 || self.old == Some(6) {
            for i in 0..4 {
                let (p, a) = self.paper(i);
                for s in [-0.095, 0.095] {
                    d.cut(&format!("peg{}", (i + (s > 0.) as usize) % 3), &Put { to: Some(shot(vec3(p.x + s, sag(PAPERS[i] + s), -0.262))), turn: a * 0.5, ..PUT }, None);
                }
            }
        }
        if self.page == 0 {
            for (i, x) in ACROSS.into_iter().enumerate() {
                let up = if i == 2 { 0.075 } else if i == 3 { 0.045 } else { 0.02 };
                d.cut(&format!("pin{}", [2, 0, 3, 1][i]), &Put { to: Some(shot(vec3(x + 0.01, 0.735 + up, -0.34))), alpha: pop(i as f32 + 3.), ..PUT }, None);
            }
        }
        // rings round what's picked, where nothing's missing to show it
        let ring = |t: Thing, now: f32| {
            if let Some((_, s)) = self.spots().into_iter().find(|s| s.0 == t) {
                d.ring(vec2((s[0] + s[2]) / 2., (s[1] + s[3]) / 2.), vec2(s[2] - s[0], s[3] - s[1]) * 0.60, now);
            }
        };
        if self.old.is_none() && self.slide < 0.05 {
            if self.page == 5 {
                if let Some(i) = self.foot {
                    ring(Thing::Hung(i), 1.);
                }
            }
            if self.page == 6 {
                match self.wear.print.as_str() {
                    "words" => ring(Thing::Words, self.wrote),
                    "photo" => ring(Thing::Photo, self.wrote),
                    n => {
                        if let Some(i) = PRINTS.iter().position(|p| *p == n) {
                            ring(Thing::Print(i), self.wrote);
                        }
                    }
                }
            }
        }
        if let Some(t) = self.picked.filter(|_| self.pads && self.leave == 0.) {
            ring(t, 1.);
        }
        // wool
        for y in &self.yarns {
            d.yarn(y);
            if !y.back && y.fly < 1. {
                let k = ease(y.fly);
                let e = y.p[KNOTS - 1];
                d.cut(&format!("ball{}", y.ball), &Put { to: Some(shot(e)), turn: -y.fly * 9., size: 1.05 - 0.75 * k * k, ..PUT }, None);
            }
        }
        // what it's called, in marker, under it
        let word = |n: &'static str, c: Vec2, size: f32, turn: f32, a: f32, col: [f32; 3]| {
            if let Some((t, w)) = self.names.get(n) {
                d.word(*t, c, vec2(size * w, size), turn, a, col);
            }
        };
        const PEN: [f32; 3] = [0.016, 0.012, 0.015];
        const RED: [f32; 3] = [0.47, 0.030, 0.018];
        if let (Some(t), k) = self.named {
            if let (Some(n), Some((_, s))) = (self.name(t).filter(|_| self.leave == 0. && self.old.is_none()), self.spots().into_iter().find(|s| s.0 == t)) {
                let k = ease(k / 0.14);
                let x = (s[0] + s[2]) / 2.;
                let y = match t { Thing::Dice => s[3] + 0.075, Thing::Hung(_) => s[1] - 0.055, _ => s[1] - 0.030 };
                word(n, vec2(clamp(x, -1.80, 1.62), y - 0.014 * (1. - k)), 0.098, 0.025 * (x * 7.).sin(), k * 0.95, PEN);
            }
        }
        // and what he thinks of you
        if let Some((n, at, t)) = self.cry {
            let k = ease(t / 0.09);
            let big = 1. + 0.35 * (-t * 16.).exp() * (t * 40.).cos();
            word(n, at + vec2(0., 0.05 * ease(t / 1.1)), 0.165 * big, 0.12, k * (1. - ease((t - 0.75) / 0.35)), RED);
        }
        if let Some((at, t)) = self.dent {
            let a = 1. - ease((t - 0.14) / 0.20);
            for i in 0..9 {
                // short strokes flying off it
                let w = i as f32 / 9. * TAU + 0.35 + at.x * 9.;
                let (l, o) = (0.050 + 0.022 * ((i * 5) % 3) as f32, 0.085 + 0.20 * ease(t / 0.20));
                d.blob(at + vec2(w.cos(), w.sin()) * o, vec2(l * (1. - 0.5 * ease(t / 0.3)), 0.0065), w, RED, a * 0.95, 0.35);
            }
        }
        unsafe {
            gl.disable(glow::BLEND);
            main.done(gl);
            match onto {
                Some(c) => c.on(gl),
                None => {
                    gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                    gl.viewport(0, 0, self.size.0, self.size.1);
                }
            }
            self.fin.on(gl);
            self.fin.tex(gl, "t", Some(main.tex.id));
            self.fin.set(gl, "fade", &[self.fade]);
            self.fin.set(gl, "flip", &[upside_down as u8 as f32]);
            self.fin.set(gl, "now", &[self.t]);
            self.fin.set(gl, "asp", &[v.x / v.y, 1.]);
            gl.bind_vertex_array(Some(self.grid.0));
            gl.draw_arrays(glow::TRIANGLES, 0, self.grid.1);
            gl.bind_vertex_array(None);
        }
        self.main = Some(main);
        self.soft = soft;
    }
}

struct Draw<'a> {
    gl: &'a Gl,
    s: &'a Dress,
    scale: [f32; 4],
    res: (i32, i32),
}
impl Draw<'_> {
    fn go(&self) {
        unsafe {
            self.gl.bind_vertex_array(Some(self.s.grid.0));
            self.gl.draw_arrays(glow::TRIANGLES, 0, self.s.grid.1);
        }
    }
    fn cut(&self, n: &str, p: &Put, snip: Option<(&str, Vec2, Vec2)>) {
        if let Some(c) = self.s.cuts.get(n) {
            self.picture(c.tex, c.at, c.pivot, p, snip);
        }
    }
    fn picture(&self, t: Tex, at: [f32; 4], pivot: Vec2, p: &Put, snip: Option<(&str, Vec2, Vec2)>) {
        if p.alpha <= 0.003 {
            return;
        }
        let (gl, q) = (self.gl, &self.s.pic);
        q.on(gl);
        q.tex(gl, "a", Some(t.id));
        q.set(gl, "at", &at);
        q.set(gl, "view", &self.scale);
        q.set(gl, "pivot", &pivot.to_array());
        q.set(gl, "off", &p.to.map_or(Vec2::ZERO, |t| t - pivot).to_array());
        q.set(gl, "sway", &p.sway.to_array());
        q.set(gl, "turn", &[p.turn]);
        q.set(gl, "size", &[p.size]);
        q.set(gl, "lit", &[p.lit]);
        q.set(gl, "alpha", &[p.alpha]);
        q.set(gl, "snip", &[snip.is_some() as u8 as f32]);
        q.tex(gl, "cut", Some(snip.and_then(|s| self.s.snips.get(s.0)).unwrap_or(&self.s.ring).id));
        if let Some((_, c, s)) = snip {
            let (w, h) = (at[2] - at[0], at[3] - at[1]);
            q.set(gl, "hole", &[(c.x - at[0]) / w, (c.y - at[1]) / h, s.x / w, s.y / h]);
        }
        self.go();
    }
    /// a marker ring round something
    fn ring(&self, c: Vec2, half: Vec2, now: f32) {
        let (gl, q) = (self.gl, &self.s.ink);
        q.on(gl);
        q.tex(gl, "t", Some(self.s.ring.id));
        // (flat on the photograph)
        q.set(gl, "pv", &Mat4::from_scale(vec3(self.scale[0], self.scale[1], 1.)).to_cols_array());
        let h = half * 1.22;
        for (k, x, y) in [("a", -1., -1.), ("b", 1., -1.), ("c", 1., 1.), ("d", -1., 1.)] {
            q.set(gl, k, &[c.x + h.x * x, c.y + h.y * y, 0.]);
        }
        q.set(gl, "now", &[now]);
        q.set(gl, "only", &[0.]);
        q.set(gl, "red", &[0.52, 0.036, 0.020]);
        q.set(gl, "dark", &[0.; 3]);
        self.go();
    }
    /// ink on a bit of paper that's hanging there
    fn print(&self, t: Tex, at: Vec2, a: f32, off: Vec2, half: f32, alpha: f32) {
        let gl = self.gl;
        // (prints aren't multiplied through: they are here)
        let c = at + vec2(off.x * a.cos() - off.y * a.sin(), off.x * a.sin() + off.y * a.cos());
        unsafe { gl.blend_func_separate(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA, glow::ZERO, glow::ONE) };
        self.picture(t, [c.x - half, c.y - half, c.x + half, c.y + half], c, &Put { turn: a, alpha, lit: 0.80, ..PUT }, None);
        unsafe { gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA) };
    }
    fn blob(&self, c: Vec2, half: Vec2, turn: f32, col: [f32; 3], a: f32, soft: f32) {
        let (gl, q) = (self.gl, &self.s.flat);
        q.on(gl);
        q.set(gl, "at", &[c.x, c.y, half.x, half.y]);
        q.set(gl, "view", &self.scale);
        q.set(gl, "turn", &[turn]);
        q.set(gl, "col", &[col[0], col[1], col[2], a]);
        q.set(gl, "soft", &[soft]);
        q.set(gl, "use_", &[0.]);
        self.go();
    }
    /// handwriting on nothing: c is its middle
    fn word(&self, t: Tex, c: Vec2, size: Vec2, turn: f32, a: f32, col: [f32; 3]) {
        let (gl, q) = (self.gl, &self.s.pen);
        q.on(gl);
        q.tex(gl, "t", Some(t.id));
        q.set(gl, "at", &[c.x, c.y, size.x / 2., size.y / 2.]);
        q.set(gl, "view", &self.scale);
        q.set(gl, "turn", &[turn]);
        q.set(gl, "col", &[col[0], col[1], col[2], a]);
        self.go();
    }
    fn dot(&self, p: Vec3, r: f32, col: [f32; 3], a: f32, soft: f32) {
        self.blob(shot(p), Vec2::splat(r), 0., col, a, soft);
    }
    /// a shadow that's been drawn and softened already
    fn shade(&self, t: Tex, a: f32) {
        let (gl, q) = (self.gl, &self.s.flat);
        q.on(gl);
        q.tex(gl, "mask", Some(t.id));
        // (on the cardboard: it stops where the table starts)
        let (lo, hi) = (shot(vec3(0., 0., -0.42)).y, 1. / self.scale[1]);
        q.set(gl, "at", &[0., (lo + hi) / 2., 1. / self.scale[0], (hi - lo) / 2.]);
        q.set(gl, "view", &self.scale);
        q.set(gl, "turn", &[0.]);
        q.set(gl, "col", &[0., 0., 0., a]);
        q.set(gl, "use_", &[1.]);
        q.set(gl, "px", &[1. / self.res.0 as f32, 1. / self.res.1 as f32]);
        self.go();
    }
    fn yarn(&self, y: &Yarn) {
        let gl = self.gl;
        let n = KNOTS;
        // smooth between the knots
        let at = |u: f32| {
            let i = (u as usize).min(n - 2);
            let t = u - i as f32;
            let p = |k: isize| y.p[(i as isize + k).clamp(0, n as isize - 1) as usize];
            let (a, b, c, d) = (p(-1), p(0), p(1), p(2));
            (b * 2. + (c - a) * t + (a * 2. - b * 5. + c * 4. - d) * t * t + (b * 3. - a - c * 3. + d) * t * t * t) * 0.5
        };
        let m = n * 2;
        let pts: Vec<Vec3> = (0..m).map(|i| at(i as f32 / (m - 1) as f32 * (n - 1) as f32)).collect();
        let strip = |r: f32, low: bool, f: &dyn Fn(Vec3) -> Vec2| {
            let q: Vec<Vec2> = pts.iter().map(|p| f(*p)).collect();
            let (mut v, mut l) = (vec![], 0.);
            for i in 0..m {
                let t = (q[(i + 1).min(m - 1)] - q[i.max(1) - 1]).normalize_or(Vec2::X);
                // (its shadow's only worth drawing where it's near the table)
                let s = vec2(-t.y, t.x) * r * if low { 1. - ease(pts[i].y / 0.30) } else { 1. };
                if i > 0 {
                    l += pts[i].distance(pts[i - 1]);
                }
                for k in [1., -1.] {
                    let p = q[i] + s * k;
                    v.extend([p.x, p.y, k, l]);
                }
            }
            v
        };
        let c = hex(WOOL[y.ball]);
        let q = &self.s.wool;
        q.on(gl);
        q.set(gl, "view", &self.scale);
        q.set(gl, "col", &[c[0] * 0.98 + 0.004, c[1] * 0.96 + 0.004, c[2] * 0.90 + 0.004]);
        let on_table = |p: Vec3| {
            // straight down the lamp's light on to the table
            let k = p.y / (LAMP.y - p.y).max(0.1);
            shot(vec3(p.x + (p.x - LAMP.x) * k, 0.004, p.z + (p.z - LAMP.z) * k))
        };
        for (r, f, s) in [(0.017, &on_table as &dyn Fn(Vec3) -> Vec2, 0.42), (0.0086, &shot as &dyn Fn(Vec3) -> Vec2, 0.)] {
            let v = strip(r, s > 0., f);
            q.set(gl, "shadow", &[s]);
            unsafe {
                gl.bind_vertex_array(Some(self.s.rope.0));
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.s.rope.1));
                gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, bytes(&v));
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, (v.len() / 4) as i32);
            }
        }
    }
}

fn bytes<T: Copy>(v: &[T]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v)) }
}
