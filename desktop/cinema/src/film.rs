//! Pictures that move: mpv draws them straight onto a canvas on the graphics card.
use crate::gpu::{Canvas, Gl, Gpu};
use glam::{Vec3, vec3};
use glow::HasContext;
use libmpv2_sys as sys;
use std::ffi::{CStr, CString, c_char, c_void};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

type Procs = Arc<crate::gpu::Egl>;

unsafe extern "C" fn proc_address(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    let e = unsafe { &*(ctx as *const crate::gpu::Egl) };
    let Ok(n) = unsafe { CStr::from_ptr(name) }.to_str() else { return std::ptr::null_mut() };
    e.get_proc_address(n).map_or(std::ptr::null_mut(), |p| p as *mut c_void)
}
unsafe extern "C" fn fresh(d: *mut c_void) {
    unsafe { &*(d as *const AtomicBool) }.store(true, Ordering::Release);
}

/// One mpv (ours, or the app's own player) drawing into the cinema.
pub struct Projector {
    mpv: *mut sys::mpv_handle,
    ctx: *mut sys::mpv_render_context,
    own: bool,
    new: Box<AtomicBool>,
    _egl: Procs,
    canvas: Option<Canvas>,
    /// has drawn a picture since it was (re)started
    pub drawn: bool,
    /// how far into the first of them to go, as soon as it's open
    seek: Option<f64>,
}

/// Which of these to start with, and how far into it, to be so many seconds into them all
fn into(long: &[f64], mut from: f64) -> (usize, f64) {
    for (i, l) in long.iter().enumerate() {
        if from < *l || i + 1 == long.len() {
            return (i, from.min((l - 0.1).max(0.)));
        }
        from -= l;
    }
    (0, 0.)
}
/// how long a video is: it says so in its own `mvhd` box
fn length(f: &std::path::Path) -> f64 {
    let Ok(b) = std::fs::read(f) else { return 0. };
    let Some(i) = b.windows(4).position(|w| w == b"mvhd") else { return 0. };
    let n = |o: usize| b.get(i + o..i + o + 4).map_or(0, |x| u32::from_be_bytes(x.try_into().unwrap()));
    let (scale, long) = if b.get(i + 4) == Some(&1) { (n(24), n(32)) } else { (n(16), n(20)) };
    long as f64 / scale.max(1) as f64
}

fn prop(m: *mut sys::mpv_handle, n: &str) -> Option<f64> {
    let n = CString::new(n).ok()?;
    let mut v = 0f64;
    (unsafe { sys::mpv_get_property(m, n.as_ptr(), sys::mpv_format_MPV_FORMAT_DOUBLE, &mut v as *mut f64 as *mut c_void) } >= 0).then_some(v)
}
fn set(m: *mut sys::mpv_handle, n: &str, v: &str) -> i32 {
    let (n, v) = (CString::new(n).unwrap(), CString::new(v).unwrap());
    unsafe { sys::mpv_set_property_string(m, n.as_ptr(), v.as_ptr()) }
}

impl Projector {
    /// Draw what `mpv` plays. It must be told `vo=libmpv` after this, and given another `vo` before this goes.
    pub fn attach(g: &Gpu, mpv: *mut sys::mpv_handle, own: bool) -> Result<Self, String> {
        let egl = g.egl.clone();
        let api = CString::new("opengl").unwrap();
        let mut init = sys::mpv_opengl_init_params { get_proc_address: Some(proc_address), get_proc_address_ctx: Arc::as_ptr(&egl) as *mut c_void };
        let mut p = [
            sys::mpv_render_param { type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_API_TYPE, data: api.as_ptr() as *mut c_void },
            sys::mpv_render_param { type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_INIT_PARAMS, data: &mut init as *mut _ as *mut c_void },
            sys::mpv_render_param { type_: 0, data: std::ptr::null_mut() },
        ];
        let mut ctx = std::ptr::null_mut();
        let rc = unsafe { sys::mpv_render_context_create(&mut ctx, mpv, p.as_mut_ptr()) };
        if rc < 0 || ctx.is_null() {
            return Err(format!("the projector didn't start ({rc})"));
        }
        let new = Box::new(AtomicBool::new(false));
        unsafe { sys::mpv_render_context_set_update_callback(ctx, Some(fresh), &*new as *const AtomicBool as *mut c_void) };
        Ok(Self { mpv, ctx, own, new, _egl: egl, canvas: None, drawn: false, seek: None })
    }

    /// A little player of the cinema's own, for what comes before the film.
    pub fn reel(g: &Gpu, volume: f64) -> Result<Self, String> {
        let m = unsafe { sys::mpv_create() };
        if m.is_null() {
            return Err("no player".into());
        }
        for (k, v) in [("vo", "libmpv"), ("hwdec", "auto-safe"), ("audio-client-name", "couch"), ("terminal", "no"), ("osc", "no"), ("keep-open", "yes"), ("idle", "yes"), ("audio-display", "no"), ("ytdl", "no"), ("cache", "no")] {
            let (k, v) = (CString::new(k).unwrap(), CString::new(v).unwrap());
            unsafe { sys::mpv_set_option_string(m, k.as_ptr(), v.as_ptr()) };
        }
        if unsafe { sys::mpv_initialize(m) } < 0 {
            unsafe { sys::mpv_terminate_destroy(m) };
            return Err("the player didn't start".into());
        }
        set(m, "volume", &volume.to_string());
        Self::attach(g, m, true).inspect_err(|_| unsafe { sys::mpv_terminate_destroy(m) })
    }

    /// one after another, starting `from` seconds in
    pub fn play(&mut self, files: &[std::path::PathBuf], from: f64) {
        self.drawn = false;
        let (skip, from) = into(&files.iter().map(|f| length(f)).collect::<Vec<_>>(), from);
        self.seek = (from > 0.4).then_some(from);
        let files = &files[skip.min(files.len().saturating_sub(1))..];
        for (i, f) in files.iter().enumerate() {
            self.command(&["loadfile", &f.to_string_lossy(), if i == 0 { "replace" } else { "append" }]);
        }
        set(self.mpv, "pause", "no");
    }
    /// how fast it plays (for drawing it to files, slower than it's watched)
    pub fn speed(&self, v: f64) {
        set(self.mpv, "speed", &format!("{v:.4}"));
    }
    pub fn stop(&mut self) {
        self.command(&["stop"]);
        self.drawn = false;
    }
    pub fn pause(&self, on: bool) {
        set(self.mpv, "pause", if on { "yes" } else { "no" });
    }
    /// heard from the other side of a wall
    pub fn muffle(&self, on: bool) {
        if on {
            self.command(&["af", "add", "@wall:lavfi=[lowpass=f=300:p=2,volume=0.34]"]);
        } else {
            self.command(&["af", "remove", "@wall"]);
        }
    }
    pub fn volume(&self, v: f64) {
        set(self.mpv, "volume", &v.to_string());
    }
    fn command(&self, a: &[&str]) {
        let c: Vec<CString> = a.iter().map(|s| CString::new(*s).unwrap()).collect();
        let mut p: Vec<*const c_char> = c.iter().map(|s| s.as_ptr()).collect();
        p.push(std::ptr::null());
        unsafe { sys::mpv_command_async(self.mpv, 0, p.as_mut_ptr()) };
    }
    pub fn get(&self, n: &str) -> Option<f64> {
        prop(self.mpv, n)
    }
    /// the last file has played to its end
    pub fn over(&self) -> bool {
        let flag = |n: &str| {
            let n = CString::new(n).unwrap();
            let mut v = 0i32;
            unsafe { sys::mpv_get_property(self.mpv, n.as_ptr(), sys::mpv_format_MPV_FORMAT_FLAG, &mut v as *mut i32 as *mut c_void) >= 0 && v != 0 }
        };
        flag("eof-reached") || flag("idle-active") && self.drawn
    }

    /// Draw the newest picture, if there is one. `wide` is how many pixels across the screen really covers.
    pub fn turn(&mut self, g: &Gpu, wide: i32, aspect: f32) -> bool {
        if !self.new.swap(false, Ordering::AcqRel) && self.canvas.is_some() {
            return false;
        }
        if let Some(s) = self.seek.filter(|_| self.get("duration").is_some_and(|d| d > 0.)) {
            self.seek = None;
            self.command(&["seek", &format!("{s:.2}"), "absolute+exact"]);
        }
        let flags = unsafe { sys::mpv_render_context_update(self.ctx) };
        let fresh = flags & sys::mpv_render_update_flag_MPV_RENDER_UPDATE_FRAME as u64 != 0;
        let (w, h) = (wide.clamp(640, 3840) & !1, (wide.clamp(640, 3840) as f32 / aspect) as i32 & !1);
        let sized = self.canvas.as_ref().is_some_and(|c| (c.tex.w, c.tex.h) == (w, h));
        if !fresh && sized {
            return false;
        }
        let gl: &Gl = &g.gl;
        if !sized {
            if let Some(c) = self.canvas.take() {
                c.free(gl);
            }
            self.canvas = Some(Canvas::new(g, w, h, glow::RGBA8, 0, false));
        }
        let c = self.canvas.as_ref().unwrap();
        clean(gl);
        let mut fbo = sys::mpv_opengl_fbo { fbo: c.raw_fbo(), w, h, internal_format: glow::RGBA8 as i32 };
        let (mut flip, mut wait) = (1i32, 0i32);
        let mut p = [
            sys::mpv_render_param { type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_FBO, data: &mut fbo as *mut _ as *mut c_void },
            sys::mpv_render_param { type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_FLIP_Y, data: &mut flip as *mut i32 as *mut c_void },
            sys::mpv_render_param { type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME, data: &mut wait as *mut i32 as *mut c_void },
            sys::mpv_render_param { type_: 0, data: std::ptr::null_mut() },
        ];
        unsafe { sys::mpv_render_context_render(self.ctx, p.as_mut_ptr()) };
        self.drawn |= fresh;
        clean(gl);
        true
    }
    pub fn picture(&self) -> Option<&Canvas> {
        self.canvas.as_ref()
    }
}

/// mpv expects a tidy desk, and so do we
fn clean(gl: &Gl) {
    unsafe {
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.use_program(None);
        gl.bind_vertex_array(None);
        gl.bind_buffer(glow::ARRAY_BUFFER, None);
        gl.disable(glow::BLEND);
        gl.disable(glow::DEPTH_TEST);
        gl.disable(glow::CULL_FACE);
        gl.disable(glow::SCISSOR_TEST);
        gl.depth_mask(true);
        gl.color_mask(true, true, true, true);
        gl.active_texture(glow::TEXTURE0);
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
        gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, 0);
    }
}

impl Drop for Projector {
    fn drop(&mut self) {
        unsafe {
            sys::mpv_render_context_set_update_callback(self.ctx, None, std::ptr::null_mut());
            sys::mpv_render_context_free(self.ctx);
            if self.own {
                sys::mpv_terminate_destroy(self.mpv);
            }
        }
    }
}

const SHRINK_V: &str = "#version 300 es\nprecision highp float;in vec3 position;in vec2 uv;out vec2 v;void main(){v=uv;gl_Position=vec4(position.xy,0.,1.);}";
const SHRINK_F: &str = "#version 300 es\nprecision highp float;in vec2 v;out vec4 c;uniform sampler2D a;uniform vec2 cell;void main(){vec3 s=vec3(0.);for(int i=0;i<6;i++)for(int j=0;j<6;j++)s+=texture(a,v+(vec2(float(i),float(j))+.5-3.)/6.*cell).rgb;c=vec4(s/36.,1.);}";

/// The film made very small: its colours light the room and the dust.
pub struct Spill {
    prog: crate::gpu::Prog,
    small: Canvas,
    vao: glow::VertexArray,
    pub light: [Vec3; 3],
}

impl Spill {
    pub fn new(g: &Gpu) -> Result<Self, String> {
        let gl = &g.gl;
        let prog = crate::gpu::prog(g, SHRINK_V, SHRINK_F)?;
        let v: [f32; 20] = [-1., -1., 0., 0., 0., 1., -1., 0., 1., 0., -1., 1., 0., 0., 1., 1., 1., 0., 1., 1.];
        let vao = unsafe {
            let a = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(a));
            let b = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(b));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, std::slice::from_raw_parts(v.as_ptr() as *const u8, 80), glow::STATIC_DRAW);
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 20, 0);
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 2, glow::FLOAT, false, 20, 12);
            gl.bind_vertex_array(None);
            a
        };
        Ok(Self { prog, small: Canvas::new(g, 24, 10, glow::RGBA8, 0, false), vao, light: [Vec3::ZERO; 3] })
    }
    pub fn low(&self) -> crate::gpu::Tex {
        self.small.tex
    }
    pub fn read(&mut self, g: &Gpu, film: &Canvas) {
        let gl: &Gl = &g.gl;
        unsafe {
            clean(gl);
            self.small.on(gl);
            self.prog.on(gl);
            self.prog.tex(gl, "a", Some(film.tex.id));
            self.prog.set(gl, "cell", &[1. / 24., 1. / 10.]);
            gl.bind_vertex_array(Some(self.vao));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.bind_vertex_array(None);
        }
        let px = self.small.read(gl);
        for (k, l) in self.light.iter_mut().enumerate() {
            let mut s = Vec3::ZERO;
            for y in 0..10 {
                for x in k * 8..k * 8 + 8 {
                    let p = &px[(y * 24 + x) * 4..];
                    s += vec3(p[0] as f32, p[1] as f32, p[2] as f32) / 255.;
                }
            }
            let p = |v: f32| (v / 80.).powf(2.2);
            *l = vec3(p(s.x), p(s.y), p(s.z));
        }
        clean(gl);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn come_in_late_and_its_already_going() {
        let l = [15.6, 28.9, 15., 2.7];
        assert_eq!(into(&l, 0.), (0, 0.));
        assert_eq!(into(&l, 10.), (0, 10.));
        let (i, t) = into(&l, 20.);
        assert!(i == 1 && (t - 4.4).abs() < 1e-6);
        // (past the end: the last moment of the last one)
        let (i, t) = into(&l, 500.);
        assert!(i == 3 && t < 2.7);
        assert_eq!(into(&[], 3.), (0, 0.));
    }
}
