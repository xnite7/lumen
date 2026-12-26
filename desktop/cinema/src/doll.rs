//! The people of the midnite: stuffed, hand-knitted, a bit falling apart. This draws them; `sack.rs` moves them.
use crate::gpu::{self, Canvas, Gl, Gpu, Kind, Prog, Tex};
use crate::pack::Pack;
use glam::{Mat4, Vec3, vec3};
use glow::HasContext;
use serde_json::Value;
use std::collections::HashMap;

pub const BONES: usize = 16;

/// What a piece is made of
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Cloth {
    Knit,
    Wool,
    Cotton,
    Denim,
    Felt,
    Cord,
    Rib,
    Shiny,
    Plain,
}
impl Cloth {
    /// picture, how many metres one goes, bumps, soft edge glow, how long the fluff is (metres), fluff layers, how thick it grows
    fn look(self) -> (&'static str, [f32; 2], f32, f32, f32, i32, f32) {
        match self {
            Cloth::Knit => ("knit", [0.19, 0.19], 1.0, 0.55, 0.0105, 12, 0.30),
            Cloth::Wool => ("ply", [1., 4.5], 0.9, 0.45, 0.0050, 4, 0.34),
            Cloth::Cotton => ("cotton", [0.13, 0.13], 0.4, 0.30, 0.0036, 4, 0.10),
            Cloth::Denim => ("denim", [0.15, 0.15], 0.9, 0.16, 0., 0, 0.),
            Cloth::Felt => ("felt", [0.24, 0.24], 1.0, 0.45, 0.0024, 3, 0.35),
            Cloth::Cord => ("cord", [0.17, 0.17], 1.0, 0.40, 0., 0, 0.),
            Cloth::Rib => ("rib", [0.15, 0.15], 1.0, 0.40, 0.0030, 3, 0.20),
            Cloth::Shiny | Cloth::Plain => ("", [1., 1.], 0., 0., 0., 0, 0.),
        }
    }
}

/// What there is to choose from: the kind of thing, then each one (the first is what they start with)
pub const RAIL: [(&str, &[&str]); 9] = [
    ("hair", &["mop", "bob", "curls", "bun", "none"]),
    ("eyes", &["buttons", "big", "beads", "stitched"]),
    ("mouth", &["smile", "smirk", "flat", "oh"]),
    ("brows", &["none", "soft", "stern"]),
    ("glasses", &["none", "round"]),
    ("tache", &["none", "big"]),
    ("hat", &["none", "beanie", "usher"]),
    ("top", &["tee", "jumper", "shirt"]),
    ("bottom", &["trousers", "shorts"]),
];

/// Everything someone chose for theirs
#[derive(Clone)]
pub struct Wear {
    /// which one of each thing on the rail
    pub picks: HashMap<String, String>,
    /// just the clothes, nobody in them (for the pictures on the fitting card)
    pub empty: bool,
    /// how round: 1 is slim, up to 1.35
    pub build: f32,
    pub of: HashMap<String, (Cloth, [f32; 3])>,
    /// picture on the shirt: middle (across, up), width, height; in metres on the doll at rest
    pub decal: Option<(Tex, [f32; 4])>,
    /// which picture that is ("" is none), and the words when it's words
    pub print: String,
    pub words: String,
}
pub fn hex(s: &str) -> [f32; 3] {
    let n = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0);
    [16, 8, 0].map(|k| (((n >> k) & 255) as f32 / 255.).powf(2.2))
}
const CLOTHS: [(&str, Cloth); 9] = [("knit", Cloth::Knit), ("wool", Cloth::Wool), ("cotton", Cloth::Cotton), ("denim", Cloth::Denim), ("felt", Cloth::Felt), ("cord", Cloth::Cord), ("rib", Cloth::Rib), ("shiny", Cloth::Shiny), ("plain", Cloth::Plain)];
impl Wear {
    /// as it's kept: {"picks":{"hair":"mop"},"cloth":{"skin":["knit","c08a5c"]},"build":1.1}
    pub fn read(v: &Value) -> Self {
        let mut w = Self::default();
        for (k, o) in v["picks"].as_object().into_iter().flatten() {
            if let Some(o) = o.as_str().filter(|o| *o == "none" || RAIL.iter().any(|(n, l)| n == k && l.contains(o))) {
                w.picks.insert(k.clone(), o.into());
            }
        }
        for (k, c) in v["cloth"].as_object().into_iter().flatten() {
            let f = CLOTHS.iter().find(|(n, _)| Some(*n) == c[0].as_str());
            if let (Some((_, f)), Some(h)) = (f, c[1].as_str()) {
                w.of.insert(k.clone(), (*f, hex(h)));
            }
        }
        // (kept from before each shoe had its own colour: a pair)
        if v["cloth"]["shoe2"].is_null() {
            if let Some(c) = w.of.get("shoe").copied() {
                w.of.insert("shoe2".into(), c);
            }
        }
        w.build = v["build"].as_f64().unwrap_or(1.).clamp(0.92, 1.35) as f32;
        w.print = v["print"].as_str().unwrap_or("").chars().take(24).collect();
        w.words = v["words"].as_str().unwrap_or("").chars().take(40).collect();
        w
    }
    pub fn write(&self) -> Value {
        let h = |c: &[f32; 3]| c.iter().map(|v| format!("{:02x}", (v.powf(1. / 2.2) * 255.).round().clamp(0., 255.) as u8)).collect::<String>();
        let cloth: serde_json::Map<String, Value> = self.of.iter().map(|(k, (f, c))| (k.clone(), serde_json::json!([CLOTHS.iter().find(|(_, x)| x == f).map_or("felt", |x| x.0), h(c)]))).collect();
        serde_json::json!({ "picks": self.picks, "cloth": cloth, "build": self.build, "print": self.print, "words": self.words })
    }
}
impl Default for Wear {
    fn default() -> Self {
        use Cloth::*;
        let of = [
            ("skin", Knit, "c08a5c"), ("yarn", Wool, "4a2716"), ("mouth", Wool, "6b2018"), ("button", Shiny, "2a1a14"), ("button2", Shiny, "6b3a1e"), ("hole", Plain, "080504"), ("sew", Plain, "efe3c8"), ("thread", Plain, "efe3c8"),
            ("thread2", Plain, "b3402c"), ("shirt", Cotton, "e6dac0"), ("trim", Rib, "b3402c"), ("trousers", Denim, "38517a"), ("patch", Cord, "a8622c"), ("shoe", Felt, "b8372a"), ("shoe2", Felt, "b8372a"), ("sole", Plain, "efe4cc"),
            ("button3", Shiny, "efe4cc"), ("stitch", Wool, "1c1412"), ("yarn2", Wool, "4a2716"), ("frame", Shiny, "1a1210"), ("beanie", Knit, "d79a2b"), ("beaniecuff", Rib, "d79a2b"), ("hat", Felt, "9c1f22"), ("brassy", Shiny, "d9a441"),
        ];
        Self { of: of.into_iter().map(|(n, c, h)| (n.to_string(), (c, hex(h)))).collect(), decal: None, print: String::new(), words: String::new(), empty: false, build: 1., picks: RAIL.iter().map(|(k, v)| (k.to_string(), v[0].to_string())).collect() }
    }
}

/// One of them, somewhere, right now
#[derive(Clone)]
pub struct Guest {
    pub bones: [Mat4; BONES],
    pub at: Vec3,
    /// which way the loose bits are being thrown: clothes, hair
    pub sway: [Vec3; 2],
    /// the mouth is one thread: how curved, how lopsided, how wobbly, and where the wobble's got to
    pub mouth: [f32; 4],
    pub wear: std::sync::Arc<Wear>,
    /// how far off the floor they are, and where the floor is
    pub floor: f32,
    /// 1: only as he's seen by himself (no head on him). 2: only in a mirror
    pub seen: u8,
    /// your own, with something in your hands: those are drawn in front of whatever you're standing up against
    pub near: bool,
}

struct Part {
    cloth: String,
    slot: String,
    opt: String,
    /// only there with these (arms, when the sleeves are short)
    need: Vec<(String, Vec<String>)>,
    vao: glow::VertexArray,
    count: i32,
    /// its corners, at rest
    lo: Vec3,
    hi: Vec3,
}

/// The light at a spot, from every side: nine numbers a colour, and the strongest lamp picked out of them
#[derive(Clone, Copy)]
pub struct Light {
    pub sh: [Vec3; 9],
    pub key: Vec3,
    pub lamp: Vec3,
}
impl Light {
    pub fn new(mut sh: [Vec3; 9]) -> Self {
        // nine numbers are a bit too smooth for lamps: a touch more side to it
        sh[0] *= 1.16;
        for s in &mut sh[1..4] {
            *s *= 1.14;
        }
        let lum = |c: Vec3| c.dot(vec3(0.3, 0.55, 0.15));
        let d = vec3(lum(sh[1]), lum(sh[2]), lum(sh[3]));
        let key = (d + vec3(0., 1e-4, 0.)).normalize();
        let along = (sh[1] * key.x + sh[2] * key.y + sh[3] * key.z).max(Vec3::ZERO);
        let mut l = Self { sh, key, lamp: Vec3::ZERO };
        l.lamp = (along * 1.7).min(l.on(key) * 0.9);
        l
    }
    pub fn on(&self, n: Vec3) -> Vec3 {
        let (x, y, z, s) = (n.x, n.y, n.z, &self.sh);
        (s[0] + s[1] * x + s[2] * y + s[3] * z + s[4] * (x * y) + s[5] * (y * z) + s[6] * (3. * y * y - 1.) + s[7] * (x * z) + s[8] * (x * x - z * z)).max(Vec3::ZERO)
    }
    /// from lamps far away (which way each is, and how much arrives), and a bit from everywhere
    pub fn lamps(l: &[(Vec3, Vec3)], all: Vec3) -> Self {
        let mut s = [Vec3::ZERO; 9];
        s[0] = all;
        for (d, c) in l {
            let d = d.normalize();
            let q = *c * (5. / 32.);
            s[0] += *c * 0.25;
            s[1] += *c * 0.5 * d.x;
            s[2] += *c * 0.5 * d.y;
            s[3] += *c * 0.5 * d.z;
            s[4] += q * 6. * d.x * d.y;
            s[5] += q * 6. * d.y * d.z;
            s[6] += q * (1.5 * d.y * d.y - 0.5);
            s[7] += q * 6. * d.x * d.z;
            s[8] += q * 1.5 * (d.x * d.x - d.z * d.z);
        }
        Self::new(s)
    }
    /// from a six-sided meter: right, left, up, down, back, front
    pub fn six(f: [Vec3; 6]) -> Self {
        let c = f.iter().copied().sum::<Vec3>() / 6.;
        let a = |i: usize| (f[i] + f[i + 1]) / 2. - c;
        Self::new([c, (f[0] - f[1]) / 2., (f[2] - f[3]) / 2., (f[4] - f[5]) / 2., Vec3::ZERO, Vec3::ZERO, a(2) / 2., Vec3::ZERO, (a(0) - a(4)) / 2.])
    }
}

/// measured all over the lobby
pub struct Meter {
    n: [usize; 3],
    x: (f32, f32),
    y: (f32, f32),
    z: Vec<f32>,
    v: Vec<f32>,
}
impl Meter {
    fn load(b: &[u8]) -> Self {
        let u = |i: usize| u32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap()) as usize;
        let f = |i: usize| f32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap());
        let n = [u(0), u(1), u(2)];
        Self { n, x: (f(3), f(4)), y: (f(5), f(6)), z: (0..n[2]).map(|i| f(9 + i)).collect(), v: (9 + n[2]..b.len() / 4).map(f).collect() }
    }
    pub fn at(&self, p: Vec3) -> Light {
        let grid = |v: f32, (a, d): (f32, f32), n: usize| { let t = ((v - a) / d).clamp(0., n as f32 - 1.001); (t as usize, t.fract()) };
        let (i, u) = grid(p.x, self.x, self.n[0]);
        let (j, v) = grid(-p.z, self.y, self.n[1]);
        let k = (0..self.n[2] - 2).rev().find(|&k| p.y >= self.z[k + 1]).map_or(0, |k| k + 1);
        let w = ((p.y - self.z[k]) / (self.z[k + 1] - self.z[k])).clamp(0., 1.);
        let mut sh = [Vec3::ZERO; 9];
        for (dk, a) in [(0, 1. - w), (1, w)] {
            for (dj, b) in [(0, 1. - v), (1, v)] {
                for (di, c) in [(0, 1. - u), (1, u)] {
                    let o = (((k + dk) * self.n[1] + j + dj) * self.n[0] + i + di) * 27;
                    for (q, s) in sh.iter_mut().enumerate() {
                        *s += Vec3::from_slice(&self.v[o + q * 3..]) * (a * b * c);
                    }
                }
            }
        }
        Light::new(sh)
    }
}

pub struct Wardrobe {
    parts: Vec<Part>,
    cloth: HashMap<&'static str, Tex>,
    white: Tex,
    pub logo: Tex,
    prog: Prog,
    cast: Prog,
    flat: Prog,
    ground: Prog,
    shade: Canvas,
    quad: glow::VertexArray,
    pub meter: Meter,
    /// drawn straight on to a finished picture (the craft table), not into the room's light: how bright. 0 is the room
    pub shown: std::cell::Cell<f32>,
    pub joints: Vec<(String, i32, Vec3)>,
    /// the cat's
    pub cat: Option<Vec<(String, i32, Vec3)>>,
}

const SHADE: i32 = 1024;
/// how much room round a doll its shadow picture covers
const ROOM: f32 = 0.86;

const VS: &str = "#version 300 es
precision highp float;precision highp int;
in vec3 position;in vec3 normal;in vec2 uv;in vec4 lc;in vec4 ls;in vec4 lb;
uniform mat4 bones[16];uniform mat4 viewMatrix,projectionMatrix;uniform vec3 sway[2];uniform vec4 mouth;uniform float fluff,layers,talks,mine;
out vec3 vP,vN,vR;out vec2 vU;out vec4 vL;out float vS;
void main(){
mat4 b=bones[int(ls.x+.5)]*lb.x+bones[int(ls.y+.5)]*lb.y+bones[int(ls.z+.5)]*lb.z+bones[int(ls.w+.5)]*lb.w;
vS=layers>.5?(float(gl_InstanceID)+1.)/layers:0.;
vec3 p=position;
if(talks>.5){float t=lc.w*2.-1.;float d=(mouth.x-1.)*.030*(t*t-.32)+mouth.y*.0155*t+mouth.z*.0066*sin(t*6.5+mouth.w);
vec3 c=p-vec3(0.,1.040,.004),g=normalize(c/vec3(.0331,.0196,.0225));vec3 u=normalize(vec3(0.,1.,0.)-g*g.y);p+=u*d-g*d*d*3.4;p.x+=mouth.y*.0070;}
vec3 n=normalize(mat3(b)*normal);vec3 q=(b*vec4(p,1.)).xyz;
q+=(lc.z>.5?sway[1]:sway[0])*lc.y;
q+=(n+vec3(0.,-.55,0.)*vS)*fluff*vS;
vP=q;vN=n;vU=uv;vL=lc;vR=position;gl_Position=projectionMatrix*viewMatrix*vec4(q,1.);
// (your own hands are never inside something you've walked up to: they're drawn as if they were right up by your eyes)
if(mine>.5){vec4 h=vec4(equal(ls,vec4(5.)))+vec4(equal(ls,vec4(6.)))+vec4(equal(ls,vec4(8.)))+vec4(equal(ls,vec4(9.)));if(dot(h,lb)>.5)gl_Position.z=gl_Position.z*.12-.88*gl_Position.w;}}";

const FS: &str = "#version 300 es
precision highp float;
in vec3 vP,vN,vR;in vec2 vU;in vec4 vL;in float vS;out vec4 o;
uniform sampler2D cloth,decal,shade;uniform vec3 col,sh[9],key,lamp,cameraPosition;uniform vec2 tile,grain;uniform float bump,sheen,gloss,thick,cover,lit,brim,flat_,shown;uniform vec4 dec,tileAt;uniform mat4 sm;
vec3 E(vec3 n){float x=n.x,y=n.y,z=n.z;return max(sh[0]+sh[1]*x+sh[2]*y+sh[3]*z+sh[4]*(x*y)+sh[5]*(y*z)+sh[6]*(3.*y*y-1.)+sh[7]*(x*z)+sh[8]*(x*x-z*z),vec3(0.));}
float h1(vec2 p){vec3 q=fract(vec3(p.xyx)*.1031);q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);}
vec2 h2(vec2 p){return vec2(h1(p),h1(p+71.7));}
vec2 soft(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(h2(i),h2(i+vec2(1,0)),f.x),mix(h2(i+vec2(0,1)),h2(i+vec2(1,1)),f.x),f.y)*2.-1.;}
float lightAt(vec3 p,vec3 n){
if(lit<.5)return 1.;
vec4 q=sm*vec4(p+n*.006,1.);vec3 c=q.xyz*.5+.5;float a=h1(gl_FragCoord.xy)*6.283,s=0.;
for(int i=0;i<10;i++){float r=sqrt((float(i)+.5)/10.)*.0085,t=a+float(i)*2.39996;vec2 w=clamp(c.xy+vec2(cos(t),sin(t))*r,.003,.997);s+=step(c.z-.0045,texture(shade,tileAt.xy+w*tileAt.zw).r);}
return s/10.;}
void main(){
vec3 N=normalize(vN),V=normalize(cameraPosition-vP);if(!gl_FrontFacing&&vS<=0.)N=-N;vec3 G=N;
if(brim>.5&&vR.y>1.100-.10*vR.z)discard;
vec3 a=col;float alpha=1.,shut=1.;
if(bump>0.){vec2 u=vU/tile;vec3 t=texture(cloth,u).xyz;
if(vS<=0.){vec3 px=dFdx(vP),py=dFdy(vP);vec2 ux=dFdx(u),uy=dFdy(u);vec3 A=cross(py,N),B=cross(N,px);vec3 T=A*ux.x+B*uy.x,Q=A*ux.y+B*uy.y;float m=inversesqrt(max(max(dot(T,T),dot(Q,Q)),1e-20));vec2 k=(t.xy*2.-1.)*bump;float z=sqrt(max(1.-dot(k,k),.04));N=normalize(T*m*k.x+Q*m*k.y+N*z);}
a*=t.z*1.06;}
if(dec.z>0.){vec2 d=(vR.xy-dec.xy)/dec.zw+.5;if(vR.z>0.&&all(greaterThan(d,vec2(0.)))&&all(lessThan(d,vec2(1.)))){vec4 c=texture(decal,d);float wear=smoothstep(.10,.22,h1(floor(vR.xy*vec2(900.,300.)))+soft(vR.xy*60.).x*.25+.12);if(shown>0.)wear=1.;a=mix(a,c.rgb*a/max(max(col.r,col.g),.05)*1.05,c.a*wear*.97);}}
if(vS>0.){
vec2 g=vU*grain;vec2 lean=soft(g*.055+3.1)*2.2+soft(g*.31)*1.1;g+=lean*vS*vS*1.6;
vec2 id=floor(g),f=fract(g)-.5;float r=h1(id);if(r>thick)discard;float len=mix(.30,1.,pow(h1(id+9.3),2.2));if(vS>len)discard;
f-=(h2(id+4.7)-.5)*.5;float w=mix(.34,.13,vS/len);float d=length(f);alpha=1.-smoothstep(w*.55,w,d);if(alpha<.03)discard;alpha*=cover;
a=mix(a,col,.6)*mix(.95,1.45,vS);}
float s=mix(1.,lightAt(vP,G),smoothstep(-.02,.34,dot(G,key)));vec3 e=max(mix(E(N),E(G),vS>0.?.7:.18),sh[0]*.30);
vec3 cut=lamp*max(dot(mix(N,G,.25),key),0.)*(1.-s);e=max(e-cut*.92,e*.16);
float ao=max(vL.x,flat_>.5?.80:.12);vec3 amb=pow(vec3(max(ao,.03)),vec3(.95,1.08,1.16));if(vS>0.)amb=mix(amb,vec3(1.),.25*vS);
float nv=clamp(dot(N,V),0.,1.);
vec3 c=a*e*amb;
c+=mix(a,vec3(dot(a,vec3(.33))),.25)*mix(e,E(normalize(G-V*.6)),.6)*pow(1.-nv,2.6)*sheen*1.6*amb;
if(gloss>0.){vec3 R=reflect(-V,N);float F=.045+.955*pow(1.-nv,5.);vec3 H=normalize(V+key);float d=max(dot(N,H),0.);c=a*e*amb*.75+E(R)*F*1.1*ao+lamp*(pow(d,1400.)*34.+pow(d,220.)*.35)*s*gloss+smoothstep(.955,.985,dot(R,normalize(V+vec3(0.,1.15,0.)+cross(vec3(0.,1.,0.),V)*.5)))*(sh[0]+.05)*.85*gloss;}
if(shown>0.){c*=shown;c=c*(2.51*c+.03)/(c*(2.43*c+.59)+.14);c=mix(vec3(dot(c,vec3(.25,.6,.15))),c,.80)*vec3(1.03,.945,.96)*.985+vec3(.007,.0055,.005);}
o=vec4(c,alpha);}";

const CAST_F: &str = "#version 300 es
precision highp float;in vec3 vP;out vec4 o;void main(){o=vec4(gl_FragCoord.z,0.,0.,1.);}";

const FLAT_F: &str = "#version 300 es
precision highp float;in vec3 vP;out vec4 o;void main(){o=vec4(1.);}";

const GROUND_V: &str = "#version 300 es
precision highp float;in vec3 position;uniform vec4 at;uniform mat4 viewMatrix,projectionMatrix;out vec3 vP;void main(){vP=vec3(at.x+position.x*at.w,at.y,at.z-position.y*at.w);gl_Position=projectionMatrix*viewMatrix*vec4(vP,1.);}";
const GROUND_F: &str = "#version 300 es
precision highp float;in vec3 vP;out vec4 o;uniform sampler2D shade;uniform mat4 sm;uniform vec4 at,feet[3],tileAt;uniform float part,lit;
float h1(vec2 p){vec3 q=fract(vec3(p.xyx)*.1031);q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);}
void main(){float k=1.;
if(lit>.5){vec4 q=sm*vec4(vP,1.);vec3 c=q.xyz*.5+.5;float a=h1(gl_FragCoord.xy)*6.283,s=0.,far=length(vP.xz-at.xz);
for(int i=0;i<18;i++){float r=sqrt((float(i)+.5)/18.)*mix(.010,.055,clamp(far/.9,0.,1.)),t=a+float(i)*2.39996;vec2 w=c.xy+vec2(cos(t),sin(t))*r;if(all(greaterThan(w,vec2(.004)))&&all(lessThan(w,vec2(.996))))s+=step(texture(shade,tileAt.xy+w*tileAt.zw).r,c.z-.004);}
k*=1.-part*s/18.;}
for(int i=0;i<3;i++){vec2 d=(vP.xz-feet[i].xy)/feet[i].z;k*=1.-feet[i].w*exp(-dot(d,d));}
k=mix(1.,k,1.-smoothstep(.75,1.,length(vP.xz-at.xz)/at.w));o=vec4(vec3(k),1.);}";

fn bytes<T: Copy>(v: &[T]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v)) }
}

impl Part {
    fn on(&self, w: &Wear) -> bool {
        let has = |k: &str, v: &str| w.picks.get(k).is_some_and(|p| p == v);
        ((self.slot.is_empty() && !w.empty) || has(&self.slot, &self.opt)) && self.need.iter().all(|(k, v)| v.iter().any(|v| has(k, v)))
    }
}

impl Wardrobe {
    pub fn load(g: &Gpu, pack: &Pack) -> Result<Self, String> {
        let gl: &Gl = &g.gl;
        let info: Value = serde_json::from_slice(&pack.get("x_doll_info")?).map_err(|e| e.to_string())?;
        // (and the cat, who's sewn the same way. An older pack hasn't got one)
        let cat = if pack.has("x_cat_info") { Some((serde_json::from_slice::<Value>(&pack.get("x_cat_info")?).map_err(|e| e.to_string())?, pack.get("x_cat_mesh")?)) } else { None };
        let tree = if pack.has("x_tree_info") { Some((serde_json::from_slice::<Value>(&pack.get("x_tree_info")?).map_err(|e| e.to_string())?, pack.get("x_tree_mesh")?)) } else { None };
        let doll = pack.get("x_doll_mesh")?;
        let mut parts = vec![];
        let all = [Some((&info, &doll)), cat.as_ref().map(|c| (&c.0, &c.1)), tree.as_ref().map(|c| (&c.0, &c.1))];
        for (m, mesh) in all.into_iter().flatten().flat_map(|(i, b)| i["parts"].as_array().into_iter().flatten().map(move |m| (m, b))) {
            let (nv, ni, at) = (m["nv"].as_u64().unwrap_or(0) as usize, m["ni"].as_u64().unwrap_or(0) as usize, m["at"].as_u64().unwrap_or(0) as usize);
            let vao = unsafe {
                let v = gl.create_vertex_array()?;
                gl.bind_vertex_array(Some(v));
                let b = gl.create_buffer()?;
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(b));
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &mesh[at..at + nv * 36], glow::STATIC_DRAW);
                let mut o = 0;
                // where, which way out, cloth, bones, how much of each, (snug, loose, which spring, mouth)
                for (l, n, t, norm, size) in [(0, 3, glow::FLOAT, false, 12), (1, 4, glow::BYTE, true, 4), (2, 2, glow::FLOAT, false, 8), (5, 4, glow::UNSIGNED_BYTE, false, 4), (6, 4, glow::UNSIGNED_BYTE, true, 4), (4, 4, glow::UNSIGNED_BYTE, true, 4)] {
                    gl.enable_vertex_attrib_array(l);
                    gl.vertex_attrib_pointer_f32(l, n, t, norm, 0, o);
                    o += nv as i32 * size;
                }
                let i = gl.create_buffer()?;
                gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(i));
                gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, &mesh[at + nv * 36..at + nv * 36 + ni * 4], glow::STATIC_DRAW);
                gl.bind_vertex_array(None);
                v
            };
            let text = |v: &Value| v.as_str().unwrap_or("").to_string();
            let need = m["need"].as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_array().map_or(vec![], |a| a.iter().map(text).collect()))).collect()).unwrap_or_default();
            let (mut lo, mut hi) = (Vec3::splat(9.), Vec3::splat(-9.));
            for c in mesh[at..at + nv * 12].chunks_exact(12) {
                let v = Vec3::from_array([0, 4, 8].map(|k| f32::from_le_bytes(c[k..k + 4].try_into().unwrap())));
                (lo, hi) = (lo.min(v), hi.max(v));
            }
            parts.push(Part { lo, hi, slot: text(&m["slot"]), opt: text(&m["opt"]), need, cloth: m["cloth"].as_str().unwrap_or("").to_string(), vao, count: ni as i32 });
        }
        let mut cloth = HashMap::new();
        for n in ["knit", "ply", "cotton", "denim", "felt", "cord", "rib"] {
            let m = image::load_from_memory(&pack.get(&format!("x_cloth_{n}"))?).map_err(|e| e.to_string())?.flipv().into_rgba8();
            cloth.insert(n, gpu::picture(g, m.as_raw(), m.width(), m.height(), Kind::Data, true, true));
        }
        let m = image::load_from_memory(&pack.get("x_doll_logo")?).map_err(|e| e.to_string())?.flipv().into_rgba8();
        let logo = gpu::picture(g, m.as_raw(), m.width(), m.height(), Kind::Color, false, true);
        let quad = unsafe {
            let v = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(v));
            let b = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(b));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(&[-1f32, -1., 0., 1., -1., 0., -1., 1., 0., 1., 1., 0.]), glow::STATIC_DRAW);
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 0, 0);
            gl.bind_vertex_array(None);
            v
        };
        let named = |v: &Value| -> Vec<(String, i32, Vec3)> { v["bones"].as_array().into_iter().flatten().map(|b| (b[0].as_str().unwrap_or("").to_string(), b[1].as_i64().unwrap_or(-1) as i32, Vec3::from_array([0, 1, 2].map(|k| b[2][k].as_f64().unwrap_or(0.) as f32)))).collect() };
        let joints = named(&info);
        let cat = cat.as_ref().map(|c| named(&c.0));
        Ok(Self {
            parts, cloth, logo, quad, joints, cat,
            white: gpu::picture(g, &[255; 4], 1, 1, Kind::Data, false, false),
            prog: gpu::prog(g, VS, FS)?,
            cast: gpu::prog(g, VS, CAST_F)?,
            flat: gpu::prog(g, VS, FLAT_F)?,
            shown: Default::default(),
            ground: gpu::prog(g, GROUND_V, GROUND_F)?,
            shade: Canvas::new(g, SHADE * 2, SHADE * 2, glow::R32F, 0, true),
            meter: Meter::load(&pack.get("x_doll_light")?),
        })
    }

    fn sun(&self, d: &Guest, l: &Light) -> Mat4 {
        // the doll as its strongest lamp sees it
        let c = d.at + Vec3::Y * 0.56;
        let up = if l.key.y.abs() > 0.95 { Vec3::X } else { Vec3::Y };
        Mat4::orthographic_rh_gl(-ROOM, ROOM, -ROOM, ROOM, 0.1, 4.1) * Mat4::look_at_rh(c + l.key * 2.1, c, up)
    }

    fn put(&self, gl: &Gl, p: &Prog, d: &Guest) {
        let b: Vec<f32> = d.bones.iter().flat_map(|m| m.to_cols_array()).collect();
        p.set(gl, "bones", &b);
        p.set(gl, "sway", &[d.sway[0].to_array(), d.sway[1].to_array()].concat());
        p.set(gl, "mouth", &d.mouth);
        p.set(gl, "talks", &[0.]);
        p.set(gl, "mine", &[d.near as u8 as f32]);
    }

    /// what's in whose way, for the four nearest
    pub fn cast(&self, gl: &Gl, who: &[(&Guest, Light)]) {
        self.shade.on(gl);
        unsafe {
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::BLEND);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_mask(true);
            gl.clear_color(1., 1., 1., 1.);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            self.cast.on(gl);
            self.cast.set(gl, "viewMatrix", &Mat4::IDENTITY.to_cols_array());
            for (i, (d, l)) in who.iter().take(4).enumerate() {
                gl.viewport(i as i32 % 2 * SHADE, i as i32 / 2 * SHADE, SHADE, SHADE);
                self.cast.set(gl, "projectionMatrix", &self.sun(d, l).to_cols_array());
                self.put(gl, &self.cast, d);
                for p in self.parts.iter().filter(|p| p.on(&d.wear) && !matches!(p.cloth.as_str(), "sew" | "hole" | "thread" | "mouth")) {
                    gl.bind_vertex_array(Some(p.vao));
                    gl.draw_elements(glow::TRIANGLES, p.count, glow::UNSIGNED_INT, 0);
                }
            }
            gl.bind_vertex_array(None);
        }
    }

    /// how big one thing on the rail is, at rest
    pub fn size(&self, slot: &str, opt: &str) -> (Vec3, Vec3) {
        self.parts.iter().filter(|p| p.slot == slot && p.opt == opt).fold((Vec3::splat(9.), Vec3::splat(-9.)), |a, p| (a.0.min(p.lo), a.1.max(p.hi)))
    }

    /// just the shape of them, all one colour, through any camera
    pub fn shape(&self, gl: &Gl, who: &[&Guest], view: Mat4, proj: Mat4) {
        unsafe {
            gl.disable(glow::CULL_FACE);
            self.flat.on(gl);
            self.flat.set(gl, "viewMatrix", &view.to_cols_array());
            self.flat.set(gl, "projectionMatrix", &proj.to_cols_array());
            for d in who {
                self.put(gl, &self.flat, d);
                for p in self.parts.iter().filter(|p| p.on(&d.wear) && !matches!(p.cloth.as_str(), "sew" | "hole" | "thread")) {
                    gl.bind_vertex_array(Some(p.vao));
                    gl.draw_elements(glow::TRIANGLES, p.count, glow::UNSIGNED_INT, 0);
                }
            }
            gl.bind_vertex_array(None);
        }
    }

    fn tile(i: usize) -> [f32; 4] {
        [(i % 2) as f32 * 0.5, (i / 2) as f32 * 0.5, 0.5, 0.5]
    }

    /// `best`: 0 no fluff, 1 half of it, 2 all. `ground`: how far round them the floor's in shadow
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, gl: &Gl, who: &[(&Guest, Light)], view: Mat4, proj: Mat4, eye: Vec3, best: u8, smooth: bool, ground: f32) -> u32 {
        let mut tris = 0;
        unsafe {
            if ground > 0. {
                gl.enable(glow::BLEND);
                gl.blend_func(glow::ZERO, glow::SRC_COLOR);
                gl.depth_mask(false);
                gl.disable(glow::CULL_FACE);
                let p = &self.ground;
                p.on(gl);
                p.set(gl, "viewMatrix", &view.to_cols_array());
                p.set(gl, "projectionMatrix", &proj.to_cols_array());
                p.tex(gl, "shade", Some(self.shade.tex.id));
                gl.bind_vertex_array(Some(self.quad));
                for (i, (d, l)) in who.iter().enumerate() {
                    let up = l.on(Vec3::Y).dot(Vec3::ONE).max(1e-3);
                    p.set(gl, "at", &[d.at.x, d.floor + 0.004, d.at.z, ground]);
                    p.set(gl, "sm", &self.sun(d, l).to_cols_array());
                    p.set(gl, "tileAt", &Self::tile(i));
                    p.set(gl, "lit", &[(i < 4) as u8 as f32]);
                    p.set(gl, "part", &[(l.lamp.dot(Vec3::ONE) * l.key.y.max(0.) / up * 0.9).clamp(0., 0.8)]);
                    // each foot and the body block the light from right above them
                    let spot = |b: usize, q: Vec3, size: f32, most: f32| {
                        let w = d.bones[b].transform_point3(q);
                        let h = (w.y - d.floor).max(0.);
                        [w.x, w.z, size + h * 0.9, most / (1. + (h / size * 1.6).powi(2))]
                    };
let f = if d.wear.picks.contains_key("tree") {
                        [spot(0, vec3(0., 0.05, 0.), 0.21, 0.85), spot(0, vec3(0., 0.30, 0.), 0.50, 0.62), spot(0, vec3(0., 0.10, 0.45), 0.30, 0.25)].concat()
                    } else if d.wear.picks.contains_key("cat") {
                        [spot(1, vec3(0., 0.10, 0.03), 0.090, 0.62), spot(0, vec3(0., 0.10, -0.09), 0.095, 0.62), spot(2, vec3(0., 0.20, 0.20), 0.070, 0.30)].concat()
                    } else {
                        [spot(12, vec3(-0.105, 0.02, 0.03), 0.105, 0.72), spot(15, vec3(0.105, 0.02, 0.03), 0.105, 0.72), spot(0, vec3(0., 0.46, 0.), 0.26, 0.55)].concat()
                    };
                    p.set(gl, "feet", &f);
                    gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                }
                gl.disable(glow::BLEND);
                gl.depth_mask(true);
            }
            let p = &self.prog;
            p.on(gl);
            p.set(gl, "viewMatrix", &view.to_cols_array());
            p.set(gl, "projectionMatrix", &proj.to_cols_array());
            p.set(gl, "cameraPosition", &eye.to_array());
            p.tex(gl, "shade", Some(self.shade.tex.id));
            p.set(gl, "shown", &[self.shown.get()]);
            for (i, (d, l)) in who.iter().enumerate() {
                self.put(gl, p, d);
                p.set(gl, "sh", &l.sh.iter().flat_map(|c| c.to_array()).collect::<Vec<_>>());
                p.set(gl, "key", &l.key.to_array());
                p.set(gl, "lamp", &l.lamp.to_array());
                p.set(gl, "sm", &self.sun(d, l).to_cols_array());
                p.set(gl, "tileAt", &Self::tile(i));
                p.set(gl, "lit", &[(i < 4) as u8 as f32]);
                p.set(gl, "cover", &[1.]);
                p.set(gl, "flat_", &[(d.wear.empty && !d.wear.picks.contains_key("cat") && !d.wear.picks.contains_key("tree")) as u8 as f32]);
                // fluff thins out with distance: past a few metres nobody can see it
                let away = d.at.distance(eye);
                for fluffy in [false, true] {
                    if fluffy && (best == 0 || away > 9.) {
                        continue;
                    }
                    if fluffy {
                        gl.depth_mask(false);
                        if smooth {
                            gl.enable(glow::SAMPLE_ALPHA_TO_COVERAGE);
                            gl.depth_mask(true);
                        } else {
                            gl.enable(glow::BLEND);
                            gl.blend_func_separate(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA, glow::ZERO, glow::ONE);
                        }
                    }
                    for part in self.parts.iter().filter(|p| p.on(&d.wear)) {
                        let Some((c, col)) = d.wear.of.get(&part.cloth) else { continue };
                        let (pic, tile, bump, sheen, long, layers, thick) = c.look();
                        let n = if !fluffy { 0 } else if best < 2 || away > 4. { (layers + 1) / 2 } else { layers };
                        if fluffy && n == 0 {
                            continue;
                        }
                        p.set(gl, "layers", &[n as f32]);
                        p.set(gl, "fluff", &[long]);
                        p.set(gl, "thick", &[thick]);
                        p.set(gl, "col", col);
                        p.set(gl, "tile", &tile);
                        // fibres a metre, whichever way the cloth is measured
                        p.set(gl, "grain", &if *c == Cloth::Wool { [26., 8.5] } else { [560., 560.] });
                        p.set(gl, "bump", &[bump]);
                        p.set(gl, "sheen", &[sheen]);
                        p.set(gl, "gloss", &[(*c == Cloth::Shiny) as u8 as f32]);
                        p.set(gl, "talks", &[(part.cloth == "mouth") as u8 as f32]);
                        // hair tucks in under a beanie
                        let brim = part.slot == "hair" && d.wear.picks.get("hat").is_some_and(|h| h == "beanie");
                        p.set(gl, "brim", &[brim as u8 as f32]);
                        let dec = d.wear.decal.filter(|_| part.cloth == "shirt");
                        p.set(gl, "dec", &dec.map_or([0.; 4], |v| v.1));
                        p.tex(gl, "decal", Some(dec.map_or(self.white, |v| v.0).id));
                        p.tex(gl, "cloth", Some(self.cloth.get(pic).unwrap_or(&self.white).id));
                        // (shirts and hair show their insides)
                        gl.disable(glow::CULL_FACE);
                        if fluffy || matches!(part.cloth.as_str(), "skin" | "button" | "button2" | "sole" | "shoe" | "shoe2") {
                            gl.enable(glow::CULL_FACE);
                        }
                        gl.bind_vertex_array(Some(part.vao));
                        if n > 0 {
                            gl.draw_elements_instanced(glow::TRIANGLES, part.count, glow::UNSIGNED_INT, 0, n);
                        } else {
                            gl.draw_elements(glow::TRIANGLES, part.count, glow::UNSIGNED_INT, 0);
                        }
                        tris += part.count as u32 / 3 * n.max(1) as u32;
                    }
                    gl.disable(glow::BLEND);
                    gl.disable(glow::SAMPLE_ALPHA_TO_COVERAGE);
                    gl.depth_mask(true);
                }
            }
            gl.disable(glow::CULL_FACE);
            gl.bind_vertex_array(None);
        }
        tris
    }
}
