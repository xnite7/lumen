//! Reads the film off the screen. The graphics card shrinks it (a 4K frame costs next to nothing), and only the film's
//! own part is looked at: no black bars, no menus, and not whatever you put in front of it.
//! Windows' old way (GDI) takes over where the new one can't.
use crate::picture::{Part, Picture, Seen};
use windows::core::Interface;
use windows::Win32::Foundation::{HMODULE, HWND, POINT, RECT};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Where the film is: couch's window, and the film's part of it
#[derive(Clone, Copy)]
pub struct Place {
    pub window: isize,
    pub part: Part,
}

#[derive(Default)]
pub struct Screen {
    card: Option<Card>,
    /// tries left before it's the old way for good
    failed: u32,
    wait: u32,
}

// (it's made, used and let go on the lights' own thread)
unsafe impl Send for Screen {}

struct Card {
    monitor: isize,
    at: RECT,
    dup: IDXGIOutputDuplication,
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    small: Option<Small>,
}
struct Small {
    w: u32,
    h: u32,
    format: DXGI_FORMAT,
    tex: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    out: ID3D11Texture2D,
    level: u32,
    ow: u32,
    oh: u32,
}

impl Screen {
    pub fn look(&mut self, p: Place) -> Seen {
        unsafe {
            let h = HWND(p.window as *mut _);
            let root = GetAncestor(h, GA_ROOT);
            if !IsWindow(Some(h)).as_bool() || !IsWindowVisible(root).as_bool() {
                return Seen::Nothing;
            }
            if IsIconic(root).as_bool() {
                return Seen::Covered;
            }
            let mut c = RECT::default();
            if GetClientRect(h, &mut c).is_err() {
                return Seen::Nothing;
            }
            let mut o = POINT::default();
            let _ = ClientToScreen(h, &mut o);
            let (cw, ch) = ((c.right - c.left) as f32, (c.bottom - c.top) as f32);
            let film = RECT {
                left: o.x + (cw * p.part.l).round() as i32,
                top: o.y + (ch * p.part.t).round() as i32,
                right: o.x + (cw * p.part.r).round() as i32,
                bottom: o.y + (ch * p.part.b).round() as i32,
            };
            if film.right - film.left < 32 || film.bottom - film.top < 18 {
                return Seen::Nothing;
            }
            if covered(&film) {
                return Seen::Covered;
            }
            if self.failed < 5 {
                if self.wait > 0 {
                    self.wait -= 1;
                } else {
                    match self.card(root, &film) {
                        Ok(s) => {
                            self.failed = 0;
                            return s;
                        }
                        Err(e) => {
                            // (the screen changed its size, a game took it over, the lock screen: it comes back)
                            self.card = None;
                            self.failed += 1;
                            self.wait = 20;
                            log::info!("lights: reading the screen: {e}");
                        }
                    }
                }
            }
            gdi(&film).map_or(Seen::Nothing, Seen::Picture)
        }
    }

    unsafe fn card(&mut self, root: HWND, film: &RECT) -> windows::core::Result<Seen> {
        let m = MonitorFromWindow(root, MONITOR_DEFAULTTONEAREST);
        if self.card.as_ref().is_some_and(|c| c.monitor != m.0 as isize) {
            self.card = None;
        }
        if self.card.is_none() {
            self.card = Some(Card::open(m)?);
        }
        self.card.as_mut().unwrap().grab(film)
    }
}

/// Is most of it behind another program's window?
unsafe fn covered(f: &RECT) -> bool {
    let me = std::process::id();
    let (w, h) = (f.right - f.left, f.bottom - f.top);
    let hidden = [(50, 50), (22, 25), (78, 25), (22, 75), (78, 75)]
        .iter()
        .filter(|(x, y)| {
            let at = WindowFromPoint(POINT { x: f.left + w * x / 100, y: f.top + h * y / 100 });
            let mut who = 0;
            GetWindowThreadProcessId(at, Some(&mut who));
            who != me
        })
        .count();
    hidden >= 3
}

impl Card {
    /// the card the screen's plugged into (a laptop has two), and a copy of what it shows
    unsafe fn open(m: HMONITOR) -> windows::core::Result<Card> {
        let f: IDXGIFactory1 = CreateDXGIFactory1()?;
        for a in 0.. {
            let Ok(adapter) = f.EnumAdapters1(a) else { break };
            for o in 0.. {
                let Ok(out) = adapter.EnumOutputs(o) else { break };
                let d = out.GetDesc()?;
                if d.Monitor != m {
                    continue;
                }
                let (mut device, mut ctx) = (None, None);
                let levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_1];
                D3D11CreateDevice(&adapter, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, Some(&levels), D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut ctx))?;
                let (device, ctx): (ID3D11Device, ID3D11DeviceContext) = (device.unwrap(), ctx.unwrap());
                // (an HDR screen gives its real light this way)
                let dup = match out.cast::<IDXGIOutput5>().and_then(|o| o.DuplicateOutput1(&device, 0, &[DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_B8G8R8A8_UNORM])) {
                    Ok(d) => d,
                    Err(_) => out.cast::<IDXGIOutput1>()?.DuplicateOutput(&device)?,
                };
                let turned = dup.GetDesc().Rotation;
                if turned != DXGI_MODE_ROTATION_IDENTITY && turned != DXGI_MODE_ROTATION_UNSPECIFIED {
                    return Err(windows::core::Error::new(DXGI_ERROR_UNSUPPORTED, "a screen on its side"));
                }
                log::info!("lights: the graphics card shrinks the picture ({} x {})", d.DesktopCoordinates.right - d.DesktopCoordinates.left, d.DesktopCoordinates.bottom - d.DesktopCoordinates.top);
                return Ok(Card { monitor: m.0 as isize, at: d.DesktopCoordinates, dup, device, ctx, small: None });
            }
        }
        Err(windows::core::Error::new(DXGI_ERROR_NOT_FOUND, "no card shows that screen"))
    }

    unsafe fn grab(&mut self, film: &RECT) -> windows::core::Result<Seen> {
        let (mut info, mut res) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
        match self.dup.AcquireNextFrame(0, &mut info, &mut res) {
            Ok(()) => {}
            Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(Seen::Same),
            Err(e) => return Err(e),
        }
        let r = (|| {
            // (only the mouse moved)
            if info.LastPresentTime == 0 && self.small.is_some() {
                return Ok(Seen::Same);
            }
            let desk: ID3D11Texture2D = res.as_ref().unwrap().cast()?;
            self.shrink(&desk, film)
        })();
        let _ = self.dup.ReleaseFrame();
        r
    }

    unsafe fn shrink(&mut self, desk: &ID3D11Texture2D, film: &RECT) -> windows::core::Result<Seen> {
        let mut d = D3D11_TEXTURE2D_DESC::default();
        desk.GetDesc(&mut d);
        let clip = |v: i32, from: i32, n: u32| (v - from).clamp(0, n as i32) as u32;
        let b = D3D11_BOX {
            left: clip(film.left, self.at.left, d.Width),
            right: clip(film.right, self.at.left, d.Width),
            top: clip(film.top, self.at.top, d.Height),
            bottom: clip(film.bottom, self.at.top, d.Height),
            front: 0,
            back: 1,
        };
        if b.right <= b.left + 16 || b.bottom <= b.top + 9 {
            return Ok(Seen::Nothing);
        }
        let (w, h) = (b.right - b.left, b.bottom - b.top);
        if self.small.as_ref().is_none_or(|s| (s.w, s.h, s.format) != (w, h, d.Format)) {
            self.small = Some(self.make(w, h, d.Format)?);
        }
        let s = self.small.as_ref().unwrap();
        self.ctx.CopySubresourceRegion(&s.tex, 0, 0, 0, 0, desk, 0, Some(&b));
        self.ctx.GenerateMips(&s.view);
        self.ctx.CopySubresourceRegion(&s.out, 0, 0, 0, 0, &s.tex, s.level, None);
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        self.ctx.Map(&s.out, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
        let (ow, oh, stride) = (s.ow as usize, s.oh as usize, m.RowPitch as usize);
        let deep = s.format == DXGI_FORMAT_R16G16B16A16_FLOAT;
        let data = std::slice::from_raw_parts(m.pData as *const u8, stride * (oh - 1) + ow * if deep { 8 } else { 4 });
        let p = if deep { Picture::hdr(data, ow, oh, stride, Part::ALL, 200.) } else { Picture::bgra(data, ow, oh, stride, Part::ALL) };
        self.ctx.Unmap(&s.out, 0);
        Ok(p.map_or(Seen::Nothing, Seen::Picture))
    }

    unsafe fn make(&self, w: u32, h: u32, format: DXGI_FORMAT) -> windows::core::Result<Small> {
        let mut level = 0;
        while (w >> level) > 192 && (h >> level) > 108 {
            level += 1;
        }
        let mut d = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: level + 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
        };
        let (mut tex, mut view, mut out) = (None, None, None);
        self.device.CreateTexture2D(&d, None, Some(&mut tex))?;
        let tex: ID3D11Texture2D = tex.unwrap();
        self.device.CreateShaderResourceView(&tex, None, Some(&mut view))?;
        let (ow, oh) = ((w >> level).max(1), (h >> level).max(1));
        d = D3D11_TEXTURE2D_DESC { Width: ow, Height: oh, MipLevels: 1, Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: 0, ..d };
        self.device.CreateTexture2D(&d, None, Some(&mut out))?;
        Ok(Small { w, h, format, tex, view: view.unwrap(), out: out.unwrap(), level, ow, oh })
    }
}

/// The old way: Windows shrinks it on the processor.
unsafe fn gdi(f: &RECT) -> Option<Picture> {
    const W: i32 = 96;
    const H: i32 = 54;
    let screen = GetDC(None);
    let mem = CreateCompatibleDC(Some(screen));
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: W, biHeight: -H, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
        ..Default::default()
    };
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let mut p = None;
    if let Ok(dib) = CreateDIBSection(Some(mem), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
        let old = SelectObject(mem, dib.into());
        SetStretchBltMode(mem, COLORONCOLOR);
        let ok = StretchBlt(mem, 0, 0, W, H, Some(screen), f.left, f.top, f.right - f.left, f.bottom - f.top, SRCCOPY).as_bool();
        if ok && !bits.is_null() {
            let raw = std::slice::from_raw_parts(bits as *const u8, (W * H * 4) as usize);
            p = Picture::bgra(raw, W as usize, H as usize, (W * 4) as usize, Part::ALL);
        }
        SelectObject(mem, old);
        let _ = DeleteObject(dib.into());
    }
    let _ = DeleteDC(mem);
    ReleaseDC(None, screen);
    p
}
