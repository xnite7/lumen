//! The window the cinema is seen through.
//!
//! On Windows couch's window has no picture of its own for child windows to draw into, so the frame goes
//! out the way mpv's does: a Direct3D swap chain on a child window under couch's UI.
use crate::gpu::Gpu;

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use khronos_egl as egl;
    use windows::Win32::Foundation::{HMODULE, HWND, RECT};
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::Graphics::Dxgi::*;
    use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
    use windows::core::Interface;

    pub struct Glass {
        hwnd: HWND,
        dev: ID3D11Device,
        ctx: ID3D11DeviceContext,
        chain: Option<IDXGISwapChain1>,
        /// what the graphics side draws on, seen by Direct3D too
        page: Option<(ID3D11Texture2D, egl::Surface)>,
        size: (i32, i32),
    }

    fn e(what: &str) -> impl Fn(windows::core::Error) -> String + '_ {
        move |x| format!("{what}: {x}")
    }

    impl Glass {
        pub fn new(g: &Gpu, hwnd: isize) -> Result<Self, String> {
            // ANGLE's own Direct3D device: the frame never leaves the graphics card
            type QueryDisplay = unsafe extern "system" fn(*mut std::ffi::c_void, i32, *mut isize) -> u32;
            type QueryDevice = unsafe extern "system" fn(*mut std::ffi::c_void, i32, *mut isize) -> u32;
            let dev = unsafe {
                let qd: QueryDisplay = std::mem::transmute(g.egl.get_proc_address("eglQueryDisplayAttribEXT").ok_or("old graphics library")?);
                let qv: QueryDevice = std::mem::transmute(g.egl.get_proc_address("eglQueryDeviceAttribEXT").ok_or("old graphics library")?);
                let (mut d, mut p) = (0isize, 0isize);
                if qd(g.dpy.as_ptr(), 0x322C, &mut d) == 0 || qv(d as *mut _, 0x33A1, &mut p) == 0 || p == 0 {
                    return Err("no Direct3D 11 here".into());
                }
                ID3D11Device::from_raw_borrowed(&(p as *mut _)).ok_or("no Direct3D 11 here")?.clone()
            };
            let ctx = unsafe { dev.GetImmediateContext() }.map_err(e("graphics"))?;
            let _ = HMODULE::default();
            Ok(Self { hwnd: HWND(hwnd as *mut _), dev, ctx, chain: None, page: None, size: (0, 0) })
        }
        pub fn window(&self) -> (i32, i32) {
            let mut r = RECT::default();
            unsafe {
                let _ = GetClientRect(self.hwnd, &mut r);
            }
            (r.right, r.bottom)
        }
        pub fn resize(&mut self, g: &Gpu, _ww: i32, _wh: i32, w: i32, h: i32) -> Result<(), String> {
            if self.size == (w, h) && self.chain.is_some() {
                return Ok(());
            }
            let _ = g.egl.make_current(g.dpy, g.surf, g.surf, Some(g.ctx));
            if let Some((_, s)) = self.page.take() {
                let _ = g.egl.destroy_surface(g.dpy, s);
            }
            unsafe {
                match &self.chain {
                    Some(c) => c.ResizeBuffers(0, w as u32, h as u32, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0)).map_err(e("window"))?,
                    None => {
                        let f: IDXGIFactory2 = self.dev.cast::<IDXGIDevice>().and_then(|d| d.GetAdapter()).and_then(|a| a.GetParent()).map_err(e("window"))?;
                        let d = DXGI_SWAP_CHAIN_DESC1 {
                            Width: w as u32,
                            Height: h as u32,
                            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                            BufferCount: 2,
                            // drawn smaller than the window: Windows stretches it, for nothing
                            Scaling: DXGI_SCALING_STRETCH,
                            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
                            ..Default::default()
                        };
                        let c = f.CreateSwapChainForHwnd(&self.dev, self.hwnd, &d, None, None).map_err(e("window"))?;
                        let _ = f.MakeWindowAssociation(self.hwnd, DXGI_MWA_NO_ALT_ENTER | DXGI_MWA_NO_WINDOW_CHANGES);
                        self.chain = Some(c);
                    }
                }
                let d = D3D11_TEXTURE2D_DESC {
                    Width: w as u32,
                    Height: h as u32,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
                    CPUAccessFlags: 0,
                    MiscFlags: 0,
                };
                let mut t = None;
                self.dev.CreateTexture2D(&d, None, Some(&mut t)).map_err(e("page"))?;
                let t = t.ok_or("no page")?;
                // EGL_ANGLE_d3d_texture_client_buffer
                type FromBuffer = unsafe extern "system" fn(*mut std::ffi::c_void, u32, *mut std::ffi::c_void, *mut std::ffi::c_void, *const i32) -> *mut std::ffi::c_void;
                let f: FromBuffer = std::mem::transmute(g.egl.get_proc_address("eglCreatePbufferFromClientBuffer").ok_or("old graphics library")?);
                let s = f(g.dpy.as_ptr(), 0x33A3, t.as_raw(), g.cfg.as_ptr(), [egl::NONE].as_ptr());
                if s.is_null() {
                    return Err("the page couldn't be shared".into());
                }
                self.page = Some((t, egl::Surface::from_ptr(s)));
            }
            self.size = (w, h);
            Ok(())
        }
        pub fn begin(&mut self, g: &Gpu) -> Result<(), String> {
            let Some((_, s)) = &self.page else { return Ok(()) };
            g.egl.make_current(g.dpy, Some(*s), Some(*s), Some(g.ctx)).map_err(|x| x.to_string())
        }
        pub fn show(&mut self, g: &Gpu) -> Result<(), String> {
            let (Some((t, _)), Some(c)) = (&self.page, &self.chain) else { return Ok(()) };
            unsafe {
                glow::HasContext::flush(&*g.gl);
                let b: ID3D11Texture2D = c.GetBuffer(0).map_err(e("window"))?;
                self.ctx.CopyResource(&b, t);
                // waits for the screen: never faster than it can show
                let r = c.Present(1, DXGI_PRESENT(0));
                if r == DXGI_ERROR_DEVICE_REMOVED || r == DXGI_ERROR_DEVICE_RESET {
                    return Err("the graphics driver restarted".into());
                }
                if r.0 == 0x087A0001 /* covered: nobody is looking */ {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            }
            Ok(())
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::*;
    /// Nothing to see it through here: tests read the frames back instead.
    pub struct Glass;
    impl Glass {
        pub fn new(_: &Gpu, _: isize) -> Result<Self, String> {
            Err("the cinema is only on Windows for now".into())
        }
        pub fn window(&self) -> (i32, i32) {
            (0, 0)
        }
        pub fn resize(&mut self, _: &Gpu, _: i32, _: i32, _: i32, _: i32) -> Result<(), String> {
            Ok(())
        }
        pub fn begin(&mut self, _: &Gpu) -> Result<(), String> {
            Ok(())
        }
        pub fn show(&mut self, _: &Gpu) -> Result<(), String> {
            Ok(())
        }
    }
}
pub use imp::Glass;
