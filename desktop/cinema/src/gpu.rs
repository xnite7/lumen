//! The graphics side: an OpenGL ES 3 context (ANGLE on Windows, so it is Direct3D 11 underneath; Mesa for tests),
//! shaders, pictures and the canvases everything is drawn into.
use glow::HasContext;
use khronos_egl as egl;
use std::collections::HashMap;
use std::sync::Arc;

pub type Gl = glow::Context;
pub type Egl = egl::DynamicInstance<egl::EGL1_4>;

pub struct Gpu {
    pub gl: Arc<Gl>,
    pub egl: Arc<Egl>,
    pub dpy: egl::Display,
    pub ctx: egl::Context,
    pub cfg: egl::Config,
    pub surf: Option<egl::Surface>,
    pub aniso: f32,
    pub samples: i32,
    pub renderer: String,
    /// compiled shaders kept between visits
    pub cache: Option<std::path::PathBuf>,
}

fn load_egl() -> Result<Egl, String> {
    #[cfg(target_os = "windows")]
    let names: Vec<std::path::PathBuf> = {
        let here = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf())).unwrap_or_default();
        vec![here.join("cinema").join("libEGL.dll"), here.join("libEGL.dll")]
    };
    #[cfg(not(target_os = "windows"))]
    let names: Vec<std::path::PathBuf> = vec!["libEGL.so.1".into(), "libEGL.so".into(), "libEGL.dylib".into()];
    let mut last = String::from("no graphics library");
    for n in names {
        // (libEGL.dll finds libGLESv2.dll beside itself)
        #[cfg(target_os = "windows")]
        let lib = unsafe { libloading::os::windows::Library::load_with_flags(&n, libloading::os::windows::LOAD_WITH_ALTERED_SEARCH_PATH) }.map(libloading::Library::from);
        #[cfg(not(target_os = "windows"))]
        let lib = unsafe { libloading::Library::new(&n) };
        match lib {
            Ok(l) => match unsafe { egl::DynamicInstance::<egl::EGL1_4>::load_required_from(l) } {
                Ok(e) => return Ok(e),
                Err(e) => last = format!("{}: {e}", n.display()),
            },
            Err(e) => last = format!("{}: {e}", n.display()),
        }
    }
    Err(last)
}

impl Gpu {
    /// A context with nothing on screen yet; `present` (Windows) or read-back (tests) shows what it draws.
    pub fn new() -> Result<Self, String> {
        let e = load_egl()?;
        #[allow(unused_mut)]
        let mut dpy: Option<egl::Display> = None;
        // the newer way of asking for a display: Direct3D 11 on Windows, no window system in tests
        type GetPlat = unsafe extern "system" fn(u32, *mut std::ffi::c_void, *const i32) -> *mut std::ffi::c_void;
        if let Some(f) = e.get_proc_address("eglGetPlatformDisplayEXT") {
            let f: GetPlat = unsafe { std::mem::transmute(f) };
            // the graphics card; with none, Windows' own drawing (slow, but it's a picture)
            #[cfg(target_os = "windows")]
            for how in [&[0x3203, 0x3208, 0x320F, 1, egl::NONE][..], &[0x3203, 0x3208, 0x3209, 0x320B, egl::NONE][..]] {
                let p = unsafe { f(0x3202, std::ptr::null_mut(), how.as_ptr()) };
                if !p.is_null() {
                    let d = unsafe { egl::Display::from_ptr(p) };
                    dpy = Some(d);
                    if e.initialize(d).is_ok() {
                        break;
                    }
                }
            }
            #[cfg(not(target_os = "windows"))]
            {
                let p = unsafe { f(0x31DD, std::ptr::null_mut(), [egl::NONE].as_ptr()) };
                if !p.is_null() {
                    dpy = Some(unsafe { egl::Display::from_ptr(p) });
                }
            }
        }
        let dpy = match dpy {
            Some(d) => d,
            None => unsafe { e.get_display(egl::DEFAULT_DISPLAY) }.ok_or("no display")?,
        };
        e.initialize(dpy).map_err(|x| format!("graphics: {x}"))?;
        e.bind_api(egl::OPENGL_ES_API).map_err(|x| x.to_string())?;
        let cfg = e
            .choose_first_config(dpy, &[egl::RENDERABLE_TYPE, 0x40, egl::SURFACE_TYPE, egl::PBUFFER_BIT, egl::RED_SIZE, 8, egl::GREEN_SIZE, 8, egl::BLUE_SIZE, 8, egl::ALPHA_SIZE, 8, egl::NONE])
            .map_err(|x| x.to_string())?
            .ok_or("no graphics mode")?;
        let ctx = e.create_context(dpy, cfg, None, &[egl::CONTEXT_CLIENT_VERSION, 3, egl::NONE]).map_err(|x| format!("context: {x}"))?;
        let surf = e.create_pbuffer_surface(dpy, cfg, &[egl::WIDTH, 16, egl::HEIGHT, 16, egl::NONE]).ok();
        e.make_current(dpy, surf, surf, Some(ctx)).map_err(|x| format!("context: {x}"))?;
        let gl = unsafe { Gl::from_loader_function(|s| e.get_proc_address(s).map_or(std::ptr::null(), |p| p as *const _)) };
        let (aniso, samples, renderer) = unsafe {
            let a = if gl.supported_extensions().contains("GL_EXT_texture_filter_anisotropic") { gl.get_parameter_f32(glow::MAX_TEXTURE_MAX_ANISOTROPY_EXT).min(8.) } else { 1. };
            (a, gl.get_parameter_i32(glow::MAX_SAMPLES), gl.get_parameter_string(glow::RENDERER))
        };
        log::info!("cinema draws on {renderer}");
        Ok(Self { gl: Arc::new(gl), egl: Arc::new(e), dpy, ctx, cfg, surf, aniso, samples, renderer, cache: None })
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        let _ = self.egl.make_current(self.dpy, None, None, None);
        if let Some(s) = self.surf.take() {
            let _ = self.egl.destroy_surface(self.dpy, s);
        }
        let _ = self.egl.destroy_context(self.dpy, self.ctx);
    }
}

/// A compiled shader pair and where its settings live.
pub struct Prog {
    pub id: glow::Program,
    pub loc: HashMap<String, (glow::UniformLocation, u32)>,
    pub unit: HashMap<String, u32>,
    pub attr: HashMap<String, u32>,
}

/// attributes always sit in the same places, so one mesh fits every shader
pub const ATTRS: [(&str, u32); 13] =
    [("position", 0), ("normal", 1), ("uv", 2), ("uvl", 3), ("lc", 4), ("ls", 5), ("lb", 6), ("ao", 7), ("iid", 8), ("cu", 9), ("instanceColor", 10), ("d", 3), ("q", 3)];
/// takes four places, 11 to 14
pub const INSTANCE: u32 = 11;

fn fnv(s: &[&str]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for b in s.iter().flat_map(|x| x.bytes()) {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    h
}

/// Sent to the driver, not waited for: drivers build many at once.
pub struct Building {
    id: glow::Program,
    sh: Vec<glow::Shader>,
    key: std::path::PathBuf,
    cached: bool,
    src: (String, String),
}

pub fn build(g: &Gpu, vs: &str, fs: &str) -> Result<Building, String> {
    let gl = &g.gl;
    let key = g.cache.as_ref().map(|d| d.join(format!("{:016x}.bin", fnv(&[vs, fs, &g.renderer])))).unwrap_or_default();
    unsafe {
        let id = gl.create_program()?;
        if let Some((fmt, b)) = std::fs::read(&key).ok().filter(|b| b.len() > 4).map(|b| (u32::from_le_bytes(b[..4].try_into().unwrap()), b)) {
            gl.program_binary(id, &glow::ProgramBinary { buffer: b[4..].to_vec(), format: fmt });
            if gl.get_program_link_status(id) {
                return Ok(Building { id, sh: vec![], key, cached: true, src: Default::default() });
            }
            let _ = gl.get_error();
        }
        let mut sh = vec![];
        for (kind, src) in [(glow::VERTEX_SHADER, vs), (glow::FRAGMENT_SHADER, fs)] {
            let s = gl.create_shader(kind)?;
            gl.shader_source(s, src);
            gl.compile_shader(s);
            gl.attach_shader(id, s);
            sh.push(s);
        }
        for (n, i) in ATTRS {
            if vs.contains(&format!(" {n};")) || vs.contains(&format!(" {n},")) || vs.contains(&format!(",{n}")) {
                gl.bind_attrib_location(id, i, n);
            }
        }
        gl.bind_attrib_location(id, INSTANCE, "instanceMatrix");
        gl.link_program(id);
        Ok(Building { id, sh, key, cached: false, src: (vs.into(), fs.into()) })
    }
}

pub fn finish(g: &Gpu, b: Building) -> Result<Prog, String> {
    let gl = &g.gl;
    unsafe {
        if !gl.get_program_link_status(b.id) {
            let mut e = gl.get_program_info_log(b.id);
            for s in &b.sh {
                e += &gl.get_shader_info_log(*s);
            }
            return Err(format!("shader: {e}\n{}", b.src.1.lines().take(3).collect::<Vec<_>>().join("\n")));
        }
        for s in b.sh {
            gl.detach_shader(b.id, s);
            gl.delete_shader(s);
        }
        if !b.cached && !b.key.as_os_str().is_empty() {
            if let Some(bin) = gl.get_program_binary(b.id) {
                let mut o = bin.format.to_le_bytes().to_vec();
                o.extend(bin.buffer);
                let _ = b.key.parent().map(std::fs::create_dir_all);
                let _ = std::fs::write(&b.key, o);
            }
        }
        let (mut loc, mut unit) = (HashMap::new(), HashMap::new());
        gl.use_program(Some(b.id));
        for i in 0..gl.get_active_uniforms(b.id) {
            let Some(u) = gl.get_active_uniform(b.id, i) else { continue };
            let n = u.name.trim_end_matches("[0]").to_string();
            let Some(l) = gl.get_uniform_location(b.id, &u.name) else { continue };
            if u.utype == glow::SAMPLER_2D {
                let k = unit.len() as u32;
                gl.uniform_1_i32(Some(&l), k as i32);
                unit.insert(n, k);
            } else {
                loc.insert(n, (l, u.utype));
            }
        }
        let attr = (0..gl.get_active_attributes(b.id)).filter_map(|i| gl.get_active_attribute(b.id, i)).filter_map(|a| gl.get_attrib_location(b.id, &a.name).map(|l| (a.name, l))).collect();
        Ok(Prog { id: b.id, loc, unit, attr })
    }
}

pub fn prog(g: &Gpu, vs: &str, fs: &str) -> Result<Prog, String> {
    finish(g, build(g, vs, fs)?)
}

impl Prog {
    pub fn on(&self, gl: &Gl) {
        unsafe { gl.use_program(Some(self.id)) }
    }
    /// numbers of any size; what the shader doesn't have is skipped
    pub fn set(&self, gl: &Gl, n: &str, v: &[f32]) {
        let Some((l, t)) = self.loc.get(n) else { return };
        unsafe {
            match (*t, v.len()) {
                (glow::FLOAT, _) => gl.uniform_1_f32(Some(l), v[0]),
                (glow::INT | glow::BOOL, _) => gl.uniform_1_i32(Some(l), v[0] as i32),
                (glow::FLOAT_VEC2, 2..) => gl.uniform_2_f32(Some(l), v[0], v[1]),
                (glow::FLOAT_VEC3, 4..) => gl.uniform_3_f32_slice(Some(l), v),
                (glow::FLOAT_VEC3, 3) => gl.uniform_3_f32(Some(l), v[0], v[1], v[2]),
                (glow::FLOAT_VEC4, 5..) => gl.uniform_4_f32_slice(Some(l), v),
                (glow::FLOAT_VEC4, 4) => gl.uniform_4_f32(Some(l), v[0], v[1], v[2], v[3]),
                (glow::FLOAT_MAT3, 9) => gl.uniform_matrix_3_f32_slice(Some(l), false, v),
                (glow::FLOAT_MAT4, 16..) => gl.uniform_matrix_4_f32_slice(Some(l), false, v),
                _ => {}
            }
        }
    }
    pub fn tex(&self, gl: &Gl, n: &str, t: Option<glow::Texture>) {
        let Some(u) = self.unit.get(n) else { return };
        unsafe {
            gl.active_texture(glow::TEXTURE0 + u);
            gl.bind_texture(glow::TEXTURE_2D, t);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tex {
    pub id: glow::Texture,
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Copy)]
pub enum Kind {
    /// colours, brought to linear light when read
    Color,
    /// numbers, as they are
    Data,
}

/// An 8-bit picture, bottom row first (`flip` when it comes top row first).
pub fn picture(g: &Gpu, rgba: &[u8], w: u32, h: u32, kind: Kind, wrap: bool, mips: bool) -> Tex {
    let gl = &g.gl;
    unsafe {
        let id = gl.create_texture().unwrap();
        gl.bind_texture(glow::TEXTURE_2D, Some(id));
        let f = if matches!(kind, Kind::Color) { glow::SRGB8_ALPHA8 } else { glow::RGBA8 };
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
        gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, 0);
        gl.tex_image_2d(glow::TEXTURE_2D, 0, f as i32, w as i32, h as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(rgba)));
        if mips {
            gl.generate_mipmap(glow::TEXTURE_2D);
        }
        filter(gl, wrap, mips);
        if mips && g.aniso > 1. {
            gl.tex_parameter_f32(glow::TEXTURE_2D, glow::TEXTURE_MAX_ANISOTROPY_EXT, g.aniso);
        }
        Tex { id, w: w as i32, h: h as i32 }
    }
}

pub fn repaint(g: &Gpu, t: Tex, rgba: &[u8], mips: bool) {
    let gl = &g.gl;
    unsafe {
        gl.bind_texture(glow::TEXTURE_2D, Some(t.id));
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
        gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, t.w, t.h, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(rgba)));
        if mips {
            gl.generate_mipmap(glow::TEXTURE_2D);
        }
    }
}

unsafe fn filter(gl: &Gl, wrap: bool, mips: bool) {
    unsafe {
        let w = if wrap { glow::REPEAT } else { glow::CLAMP_TO_EDGE } as i32;
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, w);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, w);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, if mips { glow::LINEAR_MIPMAP_LINEAR } else { glow::LINEAR } as i32);
    }
}

/// half floats (reflections) or floats (the seats' light)
pub fn floats(g: &Gpu, data: &[u8], w: i32, h: i32, half: bool) -> Tex {
    let gl = &g.gl;
    unsafe {
        let id = gl.create_texture().unwrap();
        gl.bind_texture(glow::TEXTURE_2D, Some(id));
        let (f, t) = if half { (glow::RGBA16F, glow::HALF_FLOAT) } else { (glow::RGBA32F, glow::FLOAT) };
        gl.tex_image_2d(glow::TEXTURE_2D, 0, f as i32, w, h, 0, glow::RGBA, t, glow::PixelUnpackData::Slice(Some(data)));
        filter(gl, false, false);
        if !half {
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
        }
        Tex { id, w, h }
    }
}

/// Somewhere to draw: a picture, with (for the main views) smoothing and depth.
pub struct Canvas {
    pub tex: Tex,
    fbo: glow::Framebuffer,
    ms: Option<(glow::Framebuffer, glow::Renderbuffer)>,
    depth: Option<glow::Renderbuffer>,
}

impl Canvas {
    pub fn new(g: &Gpu, w: i32, h: i32, fmt: u32, samples: i32, depth: bool) -> Self {
        let gl = &g.gl;
        let (w, h) = (w.max(1), h.max(1));
        let samples = samples.min(g.samples);
        unsafe {
            let id = gl.create_texture().unwrap();
            gl.bind_texture(glow::TEXTURE_2D, Some(id));
            gl.tex_storage_2d(glow::TEXTURE_2D, 1, fmt, w, h);
            filter(gl, false, false);
            let fbo = gl.create_framebuffer().unwrap();
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(id), 0);
            let ms = (samples > 1).then(|| {
                let f = gl.create_framebuffer().unwrap();
                let c = gl.create_renderbuffer().unwrap();
                gl.bind_renderbuffer(glow::RENDERBUFFER, Some(c));
                gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, samples, fmt, w, h);
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(f));
                gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::RENDERBUFFER, Some(c));
                (f, c)
            });
            let depth = depth.then(|| {
                let d = gl.create_renderbuffer().unwrap();
                gl.bind_renderbuffer(glow::RENDERBUFFER, Some(d));
                if samples > 1 {
                    gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, samples, glow::DEPTH_COMPONENT24, w, h);
                } else {
                    gl.renderbuffer_storage(glow::RENDERBUFFER, glow::DEPTH_COMPONENT24, w, h);
                }
                gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::RENDERBUFFER, Some(d));
                d
            });
            let st = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            if st != glow::FRAMEBUFFER_COMPLETE {
                log::warn!("canvas {w}x{h} incomplete: {st:x}");
            }
            Self { tex: Tex { id, w, h }, fbo, ms, depth }
        }
    }
    pub fn fbo(&self) -> glow::Framebuffer {
        self.fbo
    }
    pub fn raw_fbo(&self) -> i32 {
        self.fbo.0.get() as i32
    }
    pub fn on(&self, gl: &Gl) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.ms.map_or(self.fbo, |m| m.0)));
            gl.viewport(0, 0, self.tex.w, self.tex.h);
        }
    }
    /// smooth the edges into the picture
    pub fn done(&self, gl: &Gl) {
        let Some((f, _)) = self.ms else { return };
        unsafe {
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(f));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(self.fbo));
            gl.blit_framebuffer(0, 0, self.tex.w, self.tex.h, 0, 0, self.tex.w, self.tex.h, glow::COLOR_BUFFER_BIT, glow::NEAREST);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(f));
            gl.invalidate_framebuffer(glow::READ_FRAMEBUFFER, &[glow::COLOR_ATTACHMENT0, glow::DEPTH_ATTACHMENT]);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
    }
    pub fn read(&self, gl: &Gl) -> Vec<u8> {
        let mut o = vec![0u8; (self.tex.w * self.tex.h * 4) as usize];
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 4);
            gl.read_pixels(0, 0, self.tex.w, self.tex.h, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut o)));
        }
        o
    }
    pub fn free(self, gl: &Gl) {
        unsafe {
            gl.delete_framebuffer(self.fbo);
            gl.delete_texture(self.tex.id);
            if let Some((f, c)) = self.ms {
                gl.delete_framebuffer(f);
                gl.delete_renderbuffer(c);
            }
            if let Some(d) = self.depth {
                gl.delete_renderbuffer(d);
            }
        }
    }
}
