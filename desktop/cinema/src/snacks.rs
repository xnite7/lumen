//! What else they've got on the counter, for holding: nachos, a hot dog, slush, soda, moon gums, a choc ice.
use crate::doll::Light;
use crate::gpu::{self, Gl, Gpu, Kind, Prog, Tex};
use crate::pack::Pack;
use crate::visit::Snack;
use glam::{Mat4, Vec3};
use glow::HasContext;

const V: &str = "#version 300 es
precision highp float;layout(location=0)in vec3 position;layout(location=1)in vec3 normal;layout(location=2)in vec2 uv;layout(location=3)in float part;uniform mat4 viewMatrix,projectionMatrix,modelMatrix;out vec3 vP,vN,vR;out vec2 vU;out float vT;
void main(){vec4 p=modelMatrix*vec4(position,1.);vP=p.xyz;vR=position;vN=mat3(modelMatrix)*normal;vU=uv;vT=part;gl_Position=projectionMatrix*viewMatrix*p;}";
// `left`: which bits are still there. `cut`: how high it still goes, with teeth marks along the top. `raw`: what it's like inside
const F: &str = "#version 300 es
precision highp float;in vec3 vP,vN,vR;in vec2 vU;in float vT;out vec4 o;uniform sampler2D map;uniform vec3 sh[9],key,lamp,cameraPosition,raw;uniform float left,cut,tall,wet;
vec3 E(vec3 n){float x=n.x,y=n.y,z=n.z;return max(sh[0]+sh[1]*x+sh[2]*y+sh[3]*z+sh[4]*(x*y)+sh[5]*(y*z)+sh[6]*(3.*y*y-1.)+sh[7]*(x*z)+sh[8]*(x*x-z*z),vec3(0.));}
void main(){if(vT>left)discard;float e=cut+.004*sin(vR.x*420.+1.)+.0035*sin(vR.z*510.);if(vR.y>e)discard;
vec3 N=normalize(vN),L=normalize(cameraPosition-vP);bool in_=!gl_FrontFacing;if(in_)N=normalize(mix(vec3(0.,1.,0.),-N,.35));
vec3 a=in_?raw:texture(map,vU).rgb;float ao=in_?.80:mix(.60,1.,smoothstep(0.,.05,vR.y));if(!in_&&cut<tall)a=mix(raw,a,smoothstep(0.,.006,e-vR.y));
vec3 i=E(N)*ao;vec3 c=a*i;float nv=clamp(dot(N,L),0.,1.);float w=in_?.3:wet;c+=E(reflect(-L,N))*(.012+.16*pow(1.-nv,5.))*ao*w;
vec3 H=normalize(L+key);c+=lamp*pow(max(dot(N,H),0.),mix(24.,110.,wet))*mix(.03,.11,wet)*ao;o=vec4(c,1.);}";

struct One {
    kind: Snack,
    vao: glow::VertexArray,
    count: i32,
    top: f32,
}

pub struct Snacks {
    prog: Prog,
    sheet: Tex,
    all: Vec<One>,
}

impl Snacks {
    pub fn new(g: &Gpu, p: &Pack) -> Result<Self, String> {
        let gl: &Gl = &g.gl;
        let m = image::load_from_memory(&p.get("x_snack_sheet")?).map_err(|e| e.to_string())?.flipv().into_rgba8();
        let sheet = gpu::picture(g, m.as_raw(), m.width(), m.height(), Kind::Color, true, true);
        let b = p.get("x_snacks")?;
        let n = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) as usize;
        let (mut o, mut all) = (0, vec![]);
        for kind in [Snack::Nachos, Snack::HotDog, Snack::Slush, Snack::Soda, Snack::Sweets, Snack::Choc] {
            let (nv, ni) = (n(o), n(o + 4));
            let (v, i) = (o + 8, o + 8 + nv * 36);
            let top = (0..nv).map(|k| f32::from_le_bytes(b[v + k * 36 + 4..v + k * 36 + 8].try_into().unwrap())).fold(0f32, f32::max);
            let vao = unsafe {
                let a = gl.create_vertex_array()?;
                gl.bind_vertex_array(Some(a));
                for (t, d) in [(glow::ARRAY_BUFFER, &b[v..i]), (glow::ELEMENT_ARRAY_BUFFER, &b[i..i + ni * 2])] {
                    let q = gl.create_buffer()?;
                    gl.bind_buffer(t, Some(q));
                    gl.buffer_data_u8_slice(t, d, glow::STATIC_DRAW);
                }
                for (l, n, o) in [(0, 3, 0), (1, 3, 12), (2, 2, 24), (3, 1, 32)] {
                    gl.enable_vertex_attrib_array(l);
                    gl.vertex_attrib_pointer_f32(l, n, glow::FLOAT, false, 36, o);
                }
                gl.bind_vertex_array(None);
                a
            };
            all.push(One { kind, vao, count: ni as i32, top });
            o = (i + ni * 2).div_ceil(4) * 4;
        }
        Ok(Self { prog: gpu::prog(g, V, F)?, sheet, all })
    }

    /// `full`: how much of it's left (1 is all of it)
    pub fn draw(&self, gl: &Gl, view: Mat4, proj: Mat4, eye: Vec3, what: Snack, at: Mat4, full: f32, l: &Light) {
        let Some(s) = self.all.iter().find(|s| s.kind == what) else { return };
        let p = &self.prog;
        p.on(gl);
        p.set(gl, "viewMatrix", &view.to_cols_array());
        p.set(gl, "projectionMatrix", &proj.to_cols_array());
        p.set(gl, "modelMatrix", &at.to_cols_array());
        p.set(gl, "cameraPosition", &eye.to_array());
        p.set(gl, "sh", &l.sh.iter().flat_map(|c| c.to_array()).collect::<Vec<_>>());
        p.set(gl, "key", &l.key.to_array());
        p.set(gl, "lamp", &l.lamp.to_array());
        // (what you hold it by is never bitten)
        let hand = match what { Snack::HotDog => 0.055, Snack::Choc => 0.050, _ => 0. };
        let bitten = matches!(what, Snack::HotDog | Snack::Choc) && full < 1.;
        p.set(gl, "cut", &[if bitten { hand + (s.top - hand) * full } else { 9. }]);
        p.set(gl, "tall", &[s.top]);
        p.set(gl, "left", &[if what == Snack::Nachos { full } else { 9. }]);
        p.set(gl, "raw", &if what == Snack::Choc { [0.93, 0.88, 0.76] } else if what == Snack::HotDog { [0.80, 0.58, 0.32] } else { [0.62, 0.55, 0.42] });
        p.set(gl, "wet", &[match what { Snack::Soda | Snack::Slush => 1., Snack::Choc => 0.8, Snack::HotDog => 0.55, _ => 0.25 }]);
        p.tex(gl, "map", Some(self.sheet.id));
        unsafe {
            gl.disable(glow::CULL_FACE);
            gl.bind_vertex_array(Some(s.vao));
            gl.draw_elements(glow::TRIANGLES, s.count, glow::UNSIGNED_SHORT, 0);
            gl.bind_vertex_array(None);
        }
    }
}
