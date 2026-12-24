//! Keys, mouse and controller, read straight from Windows every frame so looking around has no lag.
//! (Presses, E, F, Esc and clicks, come from couch's window: it knows when they're meant for something else.)
#![cfg_attr(not(target_os = "windows"), allow(dead_code, unused_variables, unused_mut))]
use crate::visit::Hands;

#[derive(Default)]
pub struct Eyes {
    /// the mouse is ours: kept in the middle, its movements turn your head
    held: bool,
    buttons: u16,
    pub pad: bool,
    next_look: Option<std::time::Instant>,
    /// Start was pressed on the controller
    pub menu: bool,
}

#[cfg(target_os = "windows")]
impl Eyes {
    /// `look`: the mouse turns your head (else it points at things). `dt` for the stick.
    pub fn poll(&mut self, hwnd: isize, look: bool, dt: f32, h: &mut Hands) {
        use windows::Win32::Foundation::{HWND, POINT, RECT};
        use windows::Win32::Graphics::Gdi::ClientToScreen;
        use windows::Win32::UI::Input::KeyboardAndMouse::*;
        use windows::Win32::UI::WindowsAndMessaging::*;
        self.menu = false;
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
                let mut r = RECT::default();
                let _ = GetClientRect(main, &mut r);
                let mut mid = POINT { x: r.right / 2, y: r.bottom / 2 };
                let _ = ClientToScreen(main, &mut mid);
                let mut at = POINT::default();
                let _ = GetCursorPos(&mut at);
                if self.held {
                    let (dx, dy) = ((at.x - mid.x).clamp(-400, 400) as f32, (at.y - mid.y).clamp(-400, 400) as f32);
                    h.turn.0 += dx * 0.0019;
                    h.turn.1 += dy * 0.0019;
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
        self.controller(look, dt, h);
    }

    fn controller(&mut self, look: bool, dt: f32, h: &mut Hands) {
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
            h.turn.0 += rx * rx.abs() * 2.7 * dt;
            h.turn.1 -= ry * ry.abs() * 1.9 * dt;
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
        self.menu |= new & 0x0010 != 0;
        for (bit, d) in [(1u16, (0, -1)), (2, (0, 1)), (4, (-1, 0)), (8, (1, 0))] {
            if new & bit != 0 {
                h.dpad = d;
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
impl Eyes {
    pub fn poll(&mut self, _hwnd: isize, _look: bool, _dt: f32, _h: &mut Hands) {}
}
