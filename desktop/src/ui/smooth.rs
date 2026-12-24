//! Smooth scrolling. GPUI jumps a whole notch at a time on a mouse wheel;
//! this catches the wheel over a page first, keeps a target, and glides the
//! page there over a few frames (like a browser). Up/down over a row of
//! cards scrolls the page, not the row; sideways still moves the row.
use gpui::{canvas, fill, point, prelude::*, px, size, Bounds, DispatchPhase, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollDelta, ScrollHandle, ScrollWheelEvent};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

thread_local! {
    static TARGET: RefCell<HashMap<&'static str, f32>> = RefCell::new(HashMap::new());
    /// when each page last moved a step (for the time-based glide)
    static LAST: RefCell<HashMap<&'static str, std::time::Instant>> = RefCell::new(HashMap::new());
    /// a sheet or menu is open over the page: leave the wheel to it
    pub static OVERLAY: Cell<bool> = const { Cell::new(false) };
    /// how far the page on screen is scrolled (the top bar darkens with it)
    pub static SCROLLED: Cell<f32> = const { Cell::new(0.) };
    /// middle-click free scrolling: which page, where it was clicked, where the pointer is
    static AUTO: RefCell<Option<Auto>> = const { RefCell::new(None) };
}

struct Auto {
    key: &'static str,
    anchor: Point<Pixels>,
    mouse: Point<Pixels>,
    since: std::time::Instant,
    last: std::time::Instant,
}

/// pointer this far from the anchor before anything moves
const DEAD: f32 = 14.;

/// how far the page on screen is scrolled down, in pixels
pub fn scrolled() -> f32 {
    SCROLLED.with(|s| s.get())
}

/// how far one notch goes, and how quickly the page catches up: it closes
/// the gap with a time constant (same feel at 60, 144 or 240 Hz)
const NOTCH: f32 = 1.9;
const TAU: f32 = 0.085;


/// Forget any glide in progress (a page opening fresh at its top).
pub fn reset(key: &'static str) {
    TARGET.with(|m| m.borrow_mut().remove(key));
    LAST.with(|l| l.borrow_mut().remove(key));
}

thread_local! {
    static UP: Cell<bool> = const { Cell::new(false) };
}
/// The page on screen glides back to its top.
pub fn go_top() {
    UP.with(|u| u.set(true));
}

pub fn set_overlay(on: bool) {
    OVERLAY.with(|o| o.set(on));
}

thread_local! {
    static HOLD: Cell<Option<(&'static str, bool)>> = const { Cell::new(None) };
}
/// Two pages are on screen for a moment, one coming in over the other: `(key, true)`, only that one
/// scrolls; `(key, false)`, all but that one do.
pub fn hold(h: Option<(&'static str, bool)>) {
    HOLD.with(|c| c.set(h));
}

/// Put inside a page that uses `.overflow_y_scroll().track_scroll(h)`.
pub fn wheel(h: &ScrollHandle, key: &'static str) -> impl IntoElement {
    let h = h.clone();
    canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            // a title's card is up: the page behind it holds still (it's drawn first, so it would
            // hear the wheel first and keep it from the card)
            if crate::ui::card().is_some() && key != "detail" {
                return;
            }
            if HOLD.with(|h| h.get()).is_some_and(|(k, only)| (k == key) != only) {
                return;
            }
            if UP.with(|u| u.replace(false)) {
                TARGET.with(|m| m.borrow_mut().insert(key, 0.));
                window.request_animation_frame();
            }
            // glide toward the target
            let cur = -f32::from(h.offset().y);
            let max = f32::from(h.max_offset().y).max(0.);
            if (SCROLLED.with(|s| s.get()) - cur).abs() > 0.5 {
                SCROLLED.with(|s| s.set(cur));
                window.refresh();
            }
            if let Some(t) = TARGET.with(|m| m.borrow().get(key).copied()) {
                let t = t.clamp(0., max);
                let d = t - cur;
                let now = std::time::Instant::now();
                let dt = LAST.with(|l| l.borrow_mut().insert(key, now)).map_or(1. / 120., |p| now.duration_since(p).as_secs_f32()).clamp(0.001, 0.05);
                if d.abs() < 0.4 {
                    h.set_offset(point(h.offset().x, px(-t)));
                    TARGET.with(|m| m.borrow_mut().remove(key));
                    LAST.with(|l| l.borrow_mut().remove(key));
                } else {
                    let k = 1. - (-dt / TAU).exp();
                    h.set_offset(point(h.offset().x, px(-(cur + d * k))));
                    window.request_animation_frame();
                }
            }
            // middle-click free scrolling: the page runs toward the pointer,
            // faster the further it is from where you clicked
            let auto = AUTO.with(|a| a.borrow().as_ref().filter(|a| a.key == key).map(|a| (a.anchor, a.mouse, a.last)));
            if let Some((anchor, mouse, last)) = auto {
                let now = std::time::Instant::now();
                let dt = now.duration_since(last).as_secs_f32().clamp(0.0, 0.05);
                AUTO.with(|a| if let Some(a) = a.borrow_mut().as_mut() { a.last = now });
                let off = f32::from(mouse.y - anchor.y);
                let far = (off.abs() - DEAD).max(0.);
                let v = off.signum() * (far * 5. + far * far * 0.035);
                if v != 0. {
                    TARGET.with(|m| m.borrow_mut().remove(key));
                    let cur = -f32::from(h.offset().y);
                    h.set_offset(point(h.offset().x, px(-(cur + v * dt).clamp(0., max))));
                }
                // the anchor: a soft dot with a ring where you clicked
                window.paint_quad(fill(Bounds::new(anchor - point(px(15.), px(15.)), size(px(30.), px(30.))), gpui::black().opacity(0.55)).corner_radii(px(15.)));
                window.paint_quad(gpui::outline(Bounds::new(anchor - point(px(15.), px(15.)), size(px(30.), px(30.))), gpui::white().opacity(0.85), gpui::BorderStyle::Solid).corner_radii(px(15.)));
                window.paint_quad(fill(Bounds::new(anchor - point(px(3.), px(3.)), size(px(6.), px(6.))), gpui::white()).corner_radii(px(3.)));
                window.request_animation_frame();
            }
            let h3 = h.clone();
            window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let on = AUTO.with(|a| a.borrow().is_some());
                if on {
                    // any click ends it (and does nothing else)
                    AUTO.with(|a| *a.borrow_mut() = None);
                    cx.stop_propagation();
                    window.refresh();
                    return;
                }
                if e.button != MouseButton::Middle || OVERLAY.with(|o| o.get()) || !h3.bounds().contains(&e.position) || f32::from(h3.max_offset().y) <= 0. {
                    return;
                }
                let now = std::time::Instant::now();
                AUTO.with(|a| *a.borrow_mut() = Some(Auto { key, anchor: e.position, mouse: e.position, since: now, last: now }));
                cx.stop_propagation();
                window.refresh();
            });
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, _| {
                if phase == DispatchPhase::Capture {
                    AUTO.with(|a| if let Some(a) = a.borrow_mut().as_mut().filter(|a| a.key == key) { a.mouse = e.position });
                }
            });
            window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || e.button != MouseButton::Middle {
                    return;
                }
                // held and dragged: letting go ends it; a quick click leaves it on
                let end = AUTO.with(|a| a.borrow().as_ref().filter(|a| a.key == key).map_or(false, |a| a.since.elapsed().as_millis() > 350 || (f32::from(a.mouse.y - a.anchor.y)).abs() > DEAD));
                if end {
                    AUTO.with(|a| *a.borrow_mut() = None);
                    cx.stop_propagation();
                    window.refresh();
                }
            });
            let h2 = h.clone();
            window.on_mouse_event(move |e: &ScrollWheelEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || OVERLAY.with(|o| o.get()) || !h2.bounds().contains(&e.position) {
                    return;
                }
                let d = e.delta.pixel_delta(window.line_height());
                let (dx, dy) = (f32::from(d.x), f32::from(d.y));
                // sideways (trackpad / shift): the row under the pointer handles it
                if dy.abs() <= dx.abs() || dy == 0. {
                    return;
                }
                let max = f32::from(h2.max_offset().y).max(0.);
                let cur = -f32::from(h2.offset().y);
                match e.delta {
                    // a mouse wheel: glide
                    ScrollDelta::Lines(_) => {
                        let base = TARGET.with(|m| m.borrow().get(key).copied()).unwrap_or(cur);
                        let t = (base - dy * NOTCH).clamp(0., max);
                        TARGET.with(|m| m.borrow_mut().insert(key, t));
                    }
                    // a trackpad already moves smoothly: follow it directly
                    ScrollDelta::Pixels(_) => {
                        TARGET.with(|m| m.borrow_mut().remove(key));
                        h2.set_offset(point(h2.offset().x, px(-(cur - dy).clamp(0., max))));
                    }
                }
                cx.stop_propagation();
                window.refresh();
            });
        },
    )
    .absolute()
    .size_0()
}
