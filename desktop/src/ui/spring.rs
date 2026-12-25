//! Springs: everything that moves goes through these. One can be turned round half way and keeps its
//! speed, so nothing ever snaps or waits for an animation to end.
//!
//! `to("key", where, response, damping)` gives where it is this frame, and moves it on. The first time
//! a key is seen it's simply there. `ticker()` sits last in the window and keeps the frames coming for
//! as long as anything is still moving.
use gpui::{canvas, prelude::*, DispatchPhase, MouseUpEvent};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::Instant;

struct Sp {
    v: f32,
    to: f32,
    speed: f32,
    at: Instant,
}

thread_local! {
    static ALL: RefCell<HashMap<String, Sp>> = RefCell::new(HashMap::new());
    static MOVING: Cell<bool> = const { Cell::new(false) };
    static OVER: RefCell<HashMap<String, Instant>> = RefCell::new(HashMap::new());
    static DOWN: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// something moves this frame: another one is needed
pub fn more() {
    MOVING.with(|m| m.set(true));
}

/// 0 to 1 springs (opacity, how far open, how lifted)
pub fn to(key: &str, target: f32, response: f32, damping: f32) -> f32 {
    run(key, target, response, damping, 0.0008)
}

/// springs in pixels (an edge, a width)
pub fn px_to(key: &str, target: f32, response: f32, damping: f32) -> f32 {
    run(key, target, response, damping, 0.06)
}

fn run(key: &str, target: f32, response: f32, damping: f32, eps: f32) -> f32 {
    ALL.with(|a| {
        let mut a = a.borrow_mut();
        let now = Instant::now();
        let Some(p) = a.get_mut(key) else {
            if a.len() > 4000 {
                a.retain(|_, p| now.duration_since(p.at).as_secs() < 20);
            }
            a.insert(key.to_string(), Sp { v: target, to: target, speed: 0., at: now });
            return target;
        };
        let resting = p.v == p.to && p.speed == 0.;
        if resting && target == p.to {
            p.at = now;
            return p.v;
        }
        // (it was still: the time it stood there isn't part of the move)
        let dt = if resting { 0.001 } else { now.duration_since(p.at).as_secs_f32().clamp(0., 0.05) };
        p.at = now;
        p.to = target;
        let w = std::f32::consts::TAU / response.max(0.05);
        let n = (dt / 0.004).ceil().max(1.);
        let h = dt / n;
        for _ in 0..n as usize {
            p.speed += (-w * w * (p.v - target) - 2. * damping * w * p.speed) * h;
            p.v += p.speed * h;
        }
        if (p.v - target).abs() < eps && p.speed.abs() < eps * 40. {
            p.v = target;
            p.speed = 0.;
        } else {
            more();
        }
        p.v
    })
}

/// 0 the first time it's seen, on its way to 1 (a row that has just arrived).
pub fn enter(key: &str, response: f32) -> f32 {
    if now(key).is_none() {
        set(key, 0.);
    }
    to(key, 1., response, 1.)
}

/// There, now, without moving.
pub fn set(key: &str, v: f32) {
    ALL.with(|a| {
        a.borrow_mut().insert(key.to_string(), Sp { v, to: v, speed: 0., at: Instant::now() });
    });
}

/// A push (a tick that lands, a poster settling back into its row): it carries on from where it is.
pub fn kick(key: &str, from: Option<f32>, speed: f32) {
    ALL.with(|a| {
        let mut a = a.borrow_mut();
        let p = a.entry(key.to_string()).or_insert(Sp { v: 0., to: 0., speed: 0., at: Instant::now() });
        if let Some(v) = from {
            p.v = v;
        }
        p.speed = speed;
        p.at = Instant::now();
    });
    more();
}

/// Where it is, without moving it on (None: never been used).
pub fn now(key: &str) -> Option<f32> {
    ALL.with(|a| a.borrow().get(key).map(|p| p.v))
}

pub fn resting(key: &str) -> bool {
    ALL.with(|a| a.borrow().get(key).map_or(true, |p| p.v == p.to && p.speed == 0.))
}

// ---------------------------------------------- things under the pointer

/// How far a thing has come up under the pointer, and how far it's pushed in.
pub fn feel(key: &str) -> (f32, f32) {
    let over = OVER.with(|o| o.borrow().contains_key(key)) && !crate::views::menu::is_open();
    let down = DOWN.with(|d| d.borrow().as_deref() == Some(key));
    let h = to(&format!("{key}~h"), if over { 1. } else { 0. }, 0.34, 0.72);
    let p = to(&format!("{key}~p"), if down { 1. } else { 0. }, 0.22, 0.7);
    (h, p)
}

/// Where a thing stands, in pixels (less is higher): it comes up off the page under the pointer and
/// drops back onto it when pressed. Nothing changes size.
pub fn rise(up: f32, down: f32, by: f32) -> f32 {
    snap(-by * up + (by + 1.) * down)
}

/// The pointer's on it, it isn't pushed in, and nothing's open over it.
pub fn is_up(key: &str) -> bool {
    OVER.with(|o| o.borrow().contains_key(key)) && !DOWN.with(|d| d.borrow().as_deref() == Some(key)) && !crate::views::menu::is_open()
}

pub fn is_over(key: &str) -> bool {
    OVER.with(|o| o.borrow().contains_key(key))
}

/// The pointer has stayed on it a moment (not just passing over).
pub fn stayed(key: &str) -> bool {
    OVER.with(|o| o.borrow().get(key).map_or(false, |t| t.elapsed().as_millis() > 140))
}

/// The pointer's comings, goings and presses on `d`, for `feel(key)`.
pub fn hot(d: gpui::Stateful<gpui::Div>, key: &str) -> gpui::Stateful<gpui::Div> {
    let (a, b) = (key.to_string(), key.to_string());
    d.on_hover(move |on, window, _| {
        over(&a, *on);
        window.refresh();
    })
    .on_mouse_down(gpui::MouseButton::Left, move |_, window, _| {
        DOWN.with(|d| *d.borrow_mut() = Some(b.clone()));
        window.refresh();
    })
}

pub fn over(key: &str, on: bool) {
    OVER.with(|o| {
        let mut o = o.borrow_mut();
        if on {
            o.insert(key.to_string(), Instant::now());
        } else {
            o.remove(key);
        }
    });
}

pub fn press(key: &str) {
    DOWN.with(|d| *d.borrow_mut() = Some(key.to_string()));
}

/// The page changed, or a drag began: whatever was up or pushed in goes back.
pub fn let_go() {
    OVER.with(|o| o.borrow_mut().clear());
    DOWN.with(|d| *d.borrow_mut() = None);
}

/// Last in the window: the next frame, while anything's moving; and letting go of the button anywhere.
pub fn ticker() -> impl IntoElement {
    canvas(
        |_, _, _| (),
        |_, _, window, _| {
            if MOVING.with(|m| m.replace(false)) {
                window.request_animation_frame();
            }
            window.on_mouse_event(|_: &MouseUpEvent, phase, window, _| {
                if phase == DispatchPhase::Capture && DOWN.with(|d| d.borrow_mut().take()).is_some() {
                    window.refresh();
                }
            });
        },
    )
    .absolute()
    .size_0()
}

pub fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}
pub fn cl(x: f32) -> f32 {
    x.clamp(0., 1.)
}
/// on whole screen pixels (an edge between two of them shivers as it moves)
pub fn snap(v: f32) -> f32 {
    let s = crate::ui::scale().max(1.);
    (v * s).round() / s
}
