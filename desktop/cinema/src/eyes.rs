//! Keys, mouse and controller, read straight from Windows every frame so looking around has no lag.
//! (Presses, E, F, Esc and clicks, come from couch's window: it knows when they're meant for something else.)
#![cfg_attr(not(target_os = "windows"), allow(dead_code, unused_variables, unused_mut))]
use crate::visit::{Hands, Likes};

#[derive(Default)]
pub struct Eyes {
    /// the mouse is ours: kept in the middle, its movements turn your head
    held: bool,
    buttons: u16,
    pub pad: bool,
    next_look: Option<std::time::Instant>,
    /// Start was pressed on the controller
    pub menu: bool,
    #[cfg(target_os = "windows")]
    raw: Option<raw::Mouse>,
    /// it's been asked for (once is enough)
    tried: bool,
    /// the pointer's moving and the mouse says it isn't (a remote desktop, a tablet): go by the pointer
    odd: u8,
}

/// The mouse itself, before Windows speeds it up or rounds it to whole pixels
#[cfg(target_os = "windows")]
mod raw {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::Input::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::w;

    pub struct Mouse {
        hwnd: HWND,
    }
    impl Mouse {
        /// (a window nobody sees, on this thread, for the news to be sent to)
        pub fn new() -> Option<Self> {
            unsafe {
                let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None).ok()?;
                let d = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: RIDEV_INPUTSINK, hwndTarget: hwnd };
                if RegisterRawInputDevices(&[d], size_of::<RAWINPUTDEVICE>() as u32).is_err() {
                    let _ = DestroyWindow(hwnd);
                    return None;
                }
                Some(Self { hwnd })
            }
        }
        /// how far it's gone since last time
        pub fn moved(&self) -> (i32, i32) {
            let (mut x, mut y) = (0, 0);
            unsafe {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, Some(self.hwnd), WM_INPUT, WM_INPUT, PM_REMOVE).as_bool() {
                    let mut r = RAWINPUT::default();
                    let mut n = size_of::<RAWINPUT>() as u32;
                    let got = GetRawInputData(HRAWINPUT(m.lParam.0 as *mut _), RID_INPUT, Some(&mut r as *mut _ as *mut _), &mut n, size_of::<RAWINPUTHEADER>() as u32);
                    if got != u32::MAX && r.header.dwType == RIM_TYPEMOUSE.0 && r.data.mouse.usFlags.0 & 1 == 0 {
                        x += r.data.mouse.lLastX;
                        y += r.data.mouse.lLastY;
                    }
                    DefWindowProcW(self.hwnd, m.message, WPARAM(m.wParam.0), LPARAM(m.lParam.0));
                }
            }
            (x, y)
        }
    }
    impl Drop for Mouse {
        fn drop(&mut self) {
            unsafe {
                let d = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: RIDEV_REMOVE, hwndTarget: HWND::default() };
                let _ = RegisterRawInputDevices(&[d], size_of::<RAWINPUTDEVICE>() as u32);
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

#[cfg(target_os = "windows")]
impl Eyes {
    /// `look`: the mouse turns your head (else it points at things). `dt` for the stick.
    pub fn poll(&mut self, hwnd: isize, look: bool, dt: f32, likes: &Likes, fov: f32, h: &mut Hands) {
        use windows::Win32::Foundation::{HWND, POINT, RECT};
        use windows::Win32::Graphics::Gdi::ClientToScreen;
        use windows::Win32::UI::Input::KeyboardAndMouse::*;
        use windows::Win32::UI::WindowsAndMessaging::*;
        self.menu = false;
        if !self.tried {
            self.tried = true;
            self.raw = raw::Mouse::new();
            log::info!("cinema: the mouse {}", if self.raw.is_some() { "as it is" } else { "by its pointer" });
        }
        // (always emptied, or it all arrives at once when you're back from the menu)
        let raw = self.raw.as_ref().map(|r| r.moved());
        // (leaning in, everything's nearer: turn less)
        let k = likes.speed() * (fov.min(76.) / 64.);
        let up = if likes.flip { -1. } else { 1. };
        unsafe {
            let main = GetAncestor(HWND(hwnd as *mut _), GA_ROOT);
            // another window is in front: hands off
            if GetForegroundWindow() != main {
                self.held = false;
                return;
            }
            let down = |k: VIRTUAL_KEY| GetAsyncKeyState(k.0 as i32) < 0;
            if look {
                let ax = |a: bool, b: bool| a as i32 as f32 - b as i32 as f32;
                h.fwd += ax(down(VK_W) || down(VK_UP), down(VK_S) || down(VK_DOWN));
                h.side += ax(down(VK_D) || down(VK_RIGHT), down(VK_A) || down(VK_LEFT));
                h.run |= down(VK_SHIFT);
                h.close |= down(VK_RBUTTON);
                let mut r = RECT::default();
                let _ = GetClientRect(main, &mut r);
                let mut mid = POINT { x: r.right / 2, y: r.bottom / 2 };
                let _ = ClientToScreen(main, &mut mid);
                let mut at = POINT::default();
                let _ = GetCursorPos(&mut at);
                if self.held {
                    let (dx, dy) = ((at.x - mid.x).clamp(-400, 400) as f32, (at.y - mid.y).clamp(-400, 400) as f32);
                    let (mx, my) = raw.map_or((0., 0.), |r| (r.0 as f32, r.1 as f32));
                    self.odd = if (mx, my) != (0., 0.) { 0 } else if (dx, dy) != (0., 0.) { self.odd.saturating_add(1) } else { self.odd };
                    let (mx, my) = if raw.is_none() || self.odd > 3 { (dx, dy) } else { (mx, my) };
                    h.turn.0 += mx * k;
                    h.turn.1 += my * k * up;
                    if dx != 0. || dy != 0. {
                        let _ = SetCursorPos(mid.x, mid.y);
                    }
                } else {
                    let _ = SetCursorPos(mid.x, mid.y);
                    self.held = true;
                }
            } else {
                self.held = false;
            }
        }
        self.controller(look, dt, up, fov.min(76.) / 64., h);
    }

    fn controller(&mut self, look: bool, dt: f32, up: f32, near: f32, h: &mut Hands) {
        use windows::Win32::UI::Input::XboxController::{XINPUT_STATE, XInputGetState};
        // nobody plugged in: look once every two seconds (asking is slow)
        if !self.pad {
            if self.next_look.is_some_and(|t| std::time::Instant::now() < t) {
                return;
            }
            self.next_look = Some(std::time::Instant::now() + std::time::Duration::from_secs(2));
        }
        let mut st = XINPUT_STATE::default();
        self.pad = (0..4).any(|i| unsafe { XInputGetState(i, &mut st) } == 0);
        if !self.pad {
            return;
        }
        let g = st.Gamepad;
        let stick = |x: i16, y: i16, dead: f32| {
            let (x, y) = (x as f32 / 32767., y as f32 / 32767.);
            let l = x.hypot(y);
            if l < dead { (0., 0.) } else { let k = ((l - dead) / (1. - dead)).min(1.) / l; (x * k, y * k) }
        };
        let (lx, ly) = stick(g.sThumbLX, g.sThumbLY, 0.24);
        let (rx, ry) = stick(g.sThumbRX, g.sThumbRY, 0.20);
        if look {
            h.side += lx;
            h.fwd += ly;
            // gentle near the middle, quick at the edge
            h.turn.0 += rx * rx.abs() * 2.7 * near * dt;
            h.turn.1 -= ry * ry.abs() * 1.9 * near * up * dt;
            h.stick_turns = rx != 0. || ry != 0.;
            h.close |= g.bLeftTrigger > 60;
            h.run |= g.bRightTrigger > 60 || g.wButtons.0 & 0x0040 != 0;
        } else {
            h.stick = (lx + rx, ly + ry);
        }
        let new = g.wButtons.0 & !self.buttons;
        self.buttons = g.wButtons.0;
        h.act |= new & 0x1000 != 0;
        h.press |= new & 0x1000 != 0;
        h.back |= new & 0x2000 != 0;
        h.eat |= new & 0x4000 != 0;
        h.skip |= new & 0x8000 != 0;
        // (the two buttons on top: wave, throw)
        h.wave |= look && new & 0x0100 != 0;
        h.toss |= look && new & 0x0200 != 0;
        self.menu |= new & 0x0010 != 0;
        for (bit, d) in [(1u16, (0, -1)), (2, (0, 1)), (4, (-1, 0)), (8, (1, 0))] {
            if new & bit != 0 {
                h.dpad = d;
            }
        }
        if look {
            h.dance |= new & 1 != 0;
            h.clap |= new & 2 != 0;
        }
    }
}

#[cfg(not(target_os = "windows"))]
impl Eyes {
    pub fn poll(&mut self, _hwnd: isize, _look: bool, _dt: f32, _likes: &Likes, _fov: f32, _h: &mut Hands) {}
}
