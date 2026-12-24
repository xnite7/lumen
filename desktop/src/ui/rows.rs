//! Rows of cards: drag them sideways (with a little momentum when you let
//! go), or use the round arrows at either end. Up/down on the wheel still
//! scrolls the page (see `smooth`).
use crate::ui::{bits, spring};
use gpui::{canvas, div, point, prelude::*, px, AnyElement, DispatchPhase, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ScrollHandle, Stateful, Div};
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

/// Wrap a row (a `div().id(..).overflow_x_scroll()` with its cards).
pub fn scroller(key: impl ToString, inner: Stateful<Div>) -> AnyElement {
    let key = key.to_string();
    let h = handle(&key);
    let (cur, max) = pos(&h);
    let (k1, k2, k3) = (key.clone(), key.clone(), key.clone());
    let (h1, h2, h3) = (h.clone(), h.clone(), h.clone());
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
                .on_mouse_down(MouseButton::Left, move |e: &MouseDownEvent, _, _| {
                    DRAGGED.with(|d| d.set(None));
                    TARGET.with(|t| t.borrow_mut().remove(&k1));
                    let x = f32::from(e.position.x);
                    DRAG.with(|d| *d.borrow_mut() = Some(Drag { key: k1.clone(), start_x: x, start_off: pos(&h1).0, last_x: x, last_t: Instant::now(), vel: 0., moved: false }));
                }),
        )
        // the drag itself, the momentum after it, and the arrows' glide
        .child(
            canvas(
                |_, _, _| (),
                move |_, _, window, _| {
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
                                *d = None;
                                return;
                            }
                            let x = f32::from(e.position.x);
                            if !g.moved && (x - g.start_x).abs() > 6. {
                                g.moved = true;
                                spring::let_go();
                            }
                            if g.moved {
                                let now = Instant::now();
                                let dt = now.duration_since(g.last_t).as_secs_f32().max(0.001);
                                g.vel = 0.7 * g.vel + 0.3 * ((x - g.last_x) / dt);
                                g.last_x = x;
                                g.last_t = now;
                                let max = pos(&h).1;
                                h.set_offset(point(px(-(g.start_off - (x - g.start_x)).clamp(0., max)), h.offset().y));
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
                                    let v = if g.last_t.elapsed().as_secs_f32() < 0.08 { -g.vel } else { 0. };
                                    let now = pos(&h).0;
                                    glide_to(&key, &h, rest(&h, now + v * 0.24), Some(v), 0.6);
                                    window.refresh();
                                }
                            }
                        });
                    });
                },
            )
            .absolute()
            .size_0(),
        )
        .child(arrow("rl", true, cur > 1., key.clone(), h.clone()))
        .child(arrow("rr", false, cur < max - 1., key.clone(), h.clone()))
        .into_any_element()
}
