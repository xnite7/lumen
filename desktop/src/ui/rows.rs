//! Rows of cards: drag them sideways (with a little momentum when you let
//! go), or use the round arrows at either end. Pulled past its end, a row
//! gives a little and comes back, so even one that fits moves with your hand.
//! Up/down on the wheel still scrolls the page (see `smooth`).
use crate::ui::{bits, spring};
use gpui::{canvas, div, point, prelude::*, px, AnyElement, CursorStyle, DispatchPhase, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ScrollHandle, Stateful, Div};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::Instant;

struct Drag {
    key: String,
    start_x: f32,
    start_off: f32,
    last_x: f32,
    last_t: Instant,
    vel: f32,
    moved: bool,
}

thread_local! {
    static HANDLES: RefCell<HashMap<String, ScrollHandle>> = RefCell::new(HashMap::new());
    /// where each row is gliding to (arrows, momentum)
    static TARGET: RefCell<HashMap<String, (f32, f32)>> = RefCell::new(HashMap::new());
    static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) };
    /// rows still to be put where one of their cards is in view
    static SHOW: RefCell<HashMap<String, usize>> = RefCell::new(HashMap::new());
    /// the press that just ended was a drag: it isn't a click on a card
    /// (when a drag last ended: only the click that very press makes is ignored;
    /// a stale flag used to swallow the next click on any page without rows)
    static DRAGGED: Cell<Option<Instant>> = const { Cell::new(None) };
    /// the row the pointer is over (its arrows show); arrows are drawn
    /// deferred, where a group hover can't reach them
    static OVER: RefCell<Option<String>> = const { RefCell::new(None) };
    /// the arrow the pointer is on (the arrow covers the row, so the row
    /// itself reads as "not hovered" then: the arrow keeps itself showing)
    static ON_ARROW: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// how far a row's box reaches above and under its cards
const ROOM: (f32, f32) = (14., 28.);

/// Was the last press a drag? (cards ignore the click then)
pub fn dragged() -> bool {
    DRAGGED.with(|d| d.get()).map_or(false, |t| t.elapsed().as_millis() < 250)
}

fn handle(key: &str) -> ScrollHandle {
    HANDLES.with(|h| h.borrow_mut().entry(key.to_string()).or_default().clone())
}

/// current sideways scroll (positive = moved right) and how far it can go
fn pos(h: &ScrollHandle) -> (f32, f32) {
    (-f32::from(h.offset().x), f32::from(h.max_offset().x).max(0.))
}

/// The scroll that puts a card's left edge at the row's margin, nearest to `x`.
fn rest(h: &ScrollHandle, x: f32) -> f32 {
    let max = pos(h).1;
    if x >= max || h.children_count() == 0 {
        return x.clamp(0., max);
    }
    let first = h.bounds_for_item(0).map_or(0., |b| f32::from(b.origin.x));
    let mut best = 0f32;
    for i in 0..h.children_count() {
        let Some(b) = h.bounds_for_item(i) else { continue };
        let at = f32::from(b.origin.x) - first;
        if (at - x).abs() < (best - x).abs() {
            best = at;
        }
    }
    if (max - x).abs() < (best - x).abs() { max } else { best.clamp(0., max) }
}

/// Glide there on a spring, from wherever it is and at whatever speed it's going.
fn glide_to(key: &str, h: &ScrollHandle, to: f32, speed: Option<f32>, response: f32) {
    let k = format!("row~{key}");
    let going = TARGET.with(|t| t.borrow().contains_key(key));
    if !going {
        spring::set(&k, pos(h).0);
    }
    if let Some(v) = speed {
        spring::kick(&k, Some(pos(h).0), v);
    }
    TARGET.with(|t| t.borrow_mut().insert(key.to_string(), (to, response)));
    spring::more();
}

/// How far a row follows a pull past its end: less and less the further it goes.
fn give(over: f32, width: f32) -> f32 {
    let w = width.max(200.);
    over.signum() * (1. - 1. / (over.abs() * 0.55 / w + 1.)) * w
}

/// How far a row is pulled past its end right now (it comes back by itself once it's let go).
fn pulled(key: &str) -> f32 {
    let k = format!("pull~{key}");
    let held = DRAG.with(|d| d.borrow().as_ref().is_some_and(|g| g.key == key && g.moved));
    match spring::now(&k) {
        None => 0.,
        Some(v) if held => v,
        Some(_) => spring::px_to(&k, 0., 0.5, 1.),
    }
}

/// The row starts with this one of its cards in the middle (once it's on screen).
pub fn show(key: &str, i: usize) {
    SHOW.with(|s| s.borrow_mut().insert(key.to_string(), i));
}

/// A press on a row: it may be the start of a drag.
fn grab(key: &str, h: &ScrollHandle, e: &MouseDownEvent) {
    DRAGGED.with(|d| d.set(None));
    TARGET.with(|t| t.borrow_mut().remove(key));
    let x = f32::from(e.position.x);
    DRAG.with(|d| *d.borrow_mut() = Some(Drag { key: key.to_string(), start_x: x, start_off: pos(h).0, last_x: x, last_t: Instant::now(), vel: 0., moved: false }));
}

/// A line of buttons that can be too long for its place (seasons, categories): drag it sideways too.
pub fn strip(key: impl ToString, inner: Stateful<Div>) -> Div {
    let key = key.to_string();
    let h = handle(&key);
    let (k, h1) = (key.clone(), h.clone());
    let pull = pulled(&key);
    div()
        .relative()
        .min_w_0()
        .child(inner.track_scroll(&h).left(px(pull)).on_mouse_down(MouseButton::Left, move |e: &MouseDownEvent, _, _| grab(&k, &h1, e)))
        .child(mover(key, h, false))
}

/// Wrap a row (a `div().id(..).overflow_x_scroll()` with its cards).
pub fn scroller(key: impl ToString, inner: Stateful<Div>) -> AnyElement {
    let key = key.to_string();
    let h = handle(&key);
    let (cur, max) = pos(&h);
    let (k1, h1) = (key.clone(), h.clone());
    let pull = pulled(&key);
    let near = OVER.with(|o| o.borrow().as_deref() == Some(key.as_str())) || ON_ARROW.with(|o| o.borrow().as_deref() == Some(key.as_str()));
    let arrow = |id: &'static str, left: bool, room: bool, key: String, h: ScrollHandle| {
        let a = spring::cl(spring::to(&format!("arr~{id}~{key}"), if near && room { 1. } else { 0. }, 0.3, 1.));
        let on = near && room;
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .when(left, |d| d.left(px(12.)))
            .when(!left, |d| d.right(px(12.)))
            .flex()
            .items_center()
            .opacity(a)
            .when(a > 0.001, |d| {
                d.child(
                    bits::solid(div())
                        .id(gpui::SharedString::from(format!("{id}-{key}")))
                        .size(px(46.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        // the card under it doesn't take the pointer
                        .when(on, |d| d.occlude())
                        .on_hover({
                            let k = key.clone();
                            move |on, window, _| {
                                ON_ARROW.with(|o| {
                                    let mut o = o.borrow_mut();
                                    if *on {
                                        *o = Some(k.clone());
                                    } else if o.as_deref() == Some(k.as_str()) {
                                        *o = None;
                                    }
                                });
                                window.refresh();
                            }
                        })
                        .when(on, |d| {
                            d.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).on_click(move |_, window, _| {
                                let page = (f32::from(h.bounds().size.width) - 190.).max(300.);
                                let base = TARGET.with(|t| t.borrow().get(&key).map(|v| v.0)).unwrap_or(pos(&h).0);
                                glide_to(&key, &h, rest(&h, base + if left { -page } else { page }), None, 0.55);
                                window.refresh();
                            })
                        })
                        .child(crate::ui::icon(if left { "i-left" } else { "i-right" }, 19.)),
                )
            })
    };
    let kh = key.clone();
    div()
        .id(gpui::SharedString::from(format!("row-{key}")))
        .relative()
        .on_hover(move |on, window, _| {
            OVER.with(|o| {
                let mut o = o.borrow_mut();
                if *on {
                    *o = Some(kh.clone());
                } else if o.as_deref() == Some(kh.as_str()) {
                    *o = None;
                }
            });
            window.refresh();
        })
        .child(
            // (the row's box reaches past its cards, or a card that comes up under the pointer is cut off)
            inner
                .pt(px(ROOM.0))
                .mt(px(-ROOM.0))
                .pb(px(ROOM.1))
                .mb(px(-ROOM.1))
                .track_scroll(&h)
                .left(px(pull))
                .on_mouse_down(MouseButton::Left, move |e: &MouseDownEvent, _, _| grab(&k1, &h1, e)),
        )
        .child(mover(key.clone(), h.clone(), true))
        .child(arrow("rl", true, cur > 1., key.clone(), h.clone()))
        .child(arrow("rr", false, cur < max - 1., key.clone(), h.clone()))
        .into_any_element()
}

/// The drag itself, the momentum after it, and the arrows' glide.
fn mover(key: String, h: ScrollHandle, cards: bool) -> impl IntoElement {
    let (k2, k3) = (key.clone(), key);
    let (h2, h3) = (h.clone(), h);
    canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            if let Some(b) = SHOW.with(|s| s.borrow().get(&k2).copied()).and_then(|i| h2.bounds_for_item(i)).filter(|b| f32::from(b.size.width) > 0.) {
                let row = h2.bounds();
                let mid = f32::from(b.origin.x - row.origin.x) + (f32::from(b.size.width) - f32::from(row.size.width)) / 2.;
                h2.set_offset(point(px(-mid.clamp(0., pos(&h2).1)), h2.offset().y));
                SHOW.with(|s| s.borrow_mut().remove(&k2));
                window.request_animation_frame();
            }
            if let Some((to, response)) = TARGET.with(|t| t.borrow().get(&k2).copied()) {
                let to = to.clamp(0., pos(&h2).1);
                let k = format!("row~{k2}");
                let v = spring::px_to(&k, to, response, 1.);
                h2.set_offset(point(px(-v), h2.offset().y));
                if spring::resting(&k) {
                    TARGET.with(|t| t.borrow_mut().remove(&k2));
                } else {
                    window.request_animation_frame();
                }
            }
            // a hand that's holding it
            if DRAG.with(|d| d.borrow().as_ref().is_some_and(|g| g.key == k3 && g.moved)) {
                window.set_window_cursor_style(CursorStyle::ClosedHand);
            }
            let h = h3.clone();
            let key = k3.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, _| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                DRAG.with(|d| {
                    let mut d = d.borrow_mut();
                    let Some(g) = d.as_mut().filter(|g| g.key == key) else { return };
                    if e.pressed_button != Some(MouseButton::Left) {
                        // (let go outside the window)
                        *d = None;
                        window.refresh();
                        return;
                    }
                    let x = f32::from(e.position.x);
                    if !g.moved && (x - g.start_x).abs() > 6. {
                        g.moved = true;
                        // (it starts from here: no jump for the few pixels that told a drag from a click)
                        g.start_x = x;
                        g.start_off = pos(&h).0;
                        spring::let_go();
                    }
                    if g.moved {
                        let now = Instant::now();
                        let dt = now.duration_since(g.last_t).as_secs_f32().max(0.001);
                        g.vel = 0.7 * g.vel + 0.3 * ((x - g.last_x) / dt);
                        g.last_x = x;
                        g.last_t = now;
                        let want = g.start_off - (x - g.start_x);
                        let there = want.clamp(0., pos(&h).1);
                        h.set_offset(point(px(-there), h.offset().y));
                        spring::set(&format!("pull~{key}"), give(there - want, f32::from(h.bounds().size.width)));
                        window.refresh();
                    }
                });
            });
            let key = k3.clone();
            let h = h3.clone();
            // let go: a drag isn't a click; it carries on a little
            window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                // a drag's release never reaches what's under it, so no card,
                // feed card or episode opens when a drag ends on it
                if DRAG.with(|d| d.borrow().as_ref().map_or(false, |g| g.key == key && g.moved)) {
                    cx.stop_propagation();
                }
                DRAG.with(|d| {
                    let mut d = d.borrow_mut();
                    if d.as_ref().map_or(false, |g| g.key == key) {
                        let g = d.take().unwrap();
                        if g.moved {
                            DRAGGED.with(|x| x.set(Some(Instant::now())));
                            // thrown: it carries on with the speed it had, and comes to rest on a card
                            // (pulled past its end: it only comes back)
                            let past = spring::now(&format!("pull~{key}")).is_some_and(|p| p != 0.);
                            let v = if !past && g.last_t.elapsed().as_secs_f32() < 0.08 { -g.vel } else { 0. };
                            let to = pos(&h).0 + v * 0.24;
                            glide_to(&key, &h, if cards { rest(&h, to) } else { to.clamp(0., pos(&h).1) }, Some(v), 0.6);
                            window.refresh();
                        }
                    }
                });
            });
        },
    )
    .absolute()
    .size_0()
}
