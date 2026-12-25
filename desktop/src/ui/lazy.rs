//! Only draw what's on screen. Each section of a long page is measured the
//! first time it's drawn; while it's well off screen, a blank of the same
//! height stands in for it (so the page doesn't jump), which keeps each
//! frame light enough to scroll at the screen's full refresh rate.
use gpui::{canvas, prelude::*, px, AnyElement, Pixels, ScrollHandle};
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    /// section → (top within the page, height), from the last time it was drawn
    static SEEN: RefCell<HashMap<String, (f32, f32)>> = RefCell::new(HashMap::new());
}

/// how far past the edges of the screen sections are still drawn
const MARGIN: f32 = 900.;

/// Draw `build()` if `key` is on (or near) the screen, else a blank of its size.
pub fn section(key: String, scroll: &ScrollHandle, viewport_h: Pixels, build: impl FnOnce() -> gpui::Div) -> AnyElement {
    let off = -f32::from(scroll.offset().y);
    let vh = f32::from(viewport_h);
    if let Some((top, h)) = SEEN.with(|s| s.borrow().get(&key).copied()) {
        let visible = top + h > off - MARGIN && top < off + vh + MARGIN;
        if !visible {
            return gpui::div().w_full().h(px(h)).into_any_element();
        }
    }
    let s = scroll.clone();
    build()
        .relative()
        .child(
            canvas(
                move |bounds, _, _| {
                    // where it sits in the page (not on screen): add the scroll back
                    let page_top = f32::from(s.bounds().origin.y);
                    let top = f32::from(bounds.origin.y) - page_top - f32::from(s.offset().y);
                    let h = f32::from(bounds.size.height);
                    SEEN.with(|m| m.borrow_mut().insert(key, (top, h)));
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .into_any_element()
}

/// A long column of rows whose heights are known before they're drawn: only those on (or near) the screen are built, with a
/// blank above and one below in place of the rest. `key`: where it sits in the page is remembered under it.
pub fn rows<T>(key: String, scroll: &ScrollHandle, viewport_h: Pixels, gap: f32, all: &[(f32, T)], window: &mut gpui::Window, mut build: impl FnMut(&T) -> gpui::Div) -> gpui::Div {
    let at = SEEN.with(|s| s.borrow().get(&key).copied()).map(|p| p.0);
    let off = -f32::from(scroll.offset().y);
    // (not drawn before: what a screen holds from its top, and the rest as soon as it's known where it is)
    let (from, to) = match at {
        Some(top) => (off - MARGIN - top, off + f32::from(viewport_h) + MARGIN - top),
        None => {
            window.request_animation_frame();
            (0., f32::from(viewport_h))
        }
    };
    let mut col = gpui::div().relative().flex().flex_col();
    let (mut y, mut above, mut below) = (0f32, 0f32, 0f32);
    let mut some = false;
    for (h, r) in all {
        let step = h + gap;
        if y + h < from {
            above += step;
        } else if y > to {
            below += step;
        } else {
            if !some && above > 0. {
                col = col.child(gpui::div().flex_none().w_full().h(px(above)));
            }
            some = true;
            col = col.child(build(r).flex_none().h(px(*h)).mb(px(gap)));
        }
        y += step;
    }
    // (scrolled past all of it: just its height)
    let rest = if some { below } else { above + below };
    if rest > 0. {
        col = col.child(gpui::div().flex_none().w_full().h(px(rest)));
    }
    let s = scroll.clone();
    col.child(
        canvas(
            move |bounds, _, _| {
                let top = f32::from(bounds.origin.y) - f32::from(s.bounds().origin.y) - f32::from(s.offset().y);
                SEEN.with(|m| m.borrow_mut().insert(key, (top, f32::from(bounds.size.height))));
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full(),
    )
}
