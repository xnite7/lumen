//! A title opens out of its poster and goes back into it. This keeps where every card is on screen and
//! which card the open title came from; `main.rs` draws the card growing (one spring, "title": 0 is the
//! poster in its row, 1 the title's page), and `views/detail.rs` lets its words in as it lands.
use crate::ui::spring;
use gpui::{canvas, prelude::*, Bounds, Pixels};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

/// the spring a title opens and closes with
pub const KEY: &str = "title";

#[derive(Clone, Default)]
pub struct Flight {
    pub id: String,
    /// the card it came out of (None: opened from somewhere without one)
    pub key: Option<String>,
    pub from: Option<Bounds<Pixels>>,
    pub radius: f32,
    /// the card's own picture, and the title's
    pub small: Option<String>,
    pub big: Option<String>,
    /// what the blur at its foot is made from (kept for as long as it's open, or it would change as it lands)
    pub soft: Option<String>,
}

#[derive(Default)]
struct S {
    /// each card's place on screen, by its key (as last painted)
    places: HashMap<String, Bounds<Pixels>>,
    /// the card just pressed: (title id, its key, its picture, corner radius, when)
    pressed: Option<(String, String, Option<String>, f32, Instant)>,
    /// the titles that are open, newest last
    open: Vec<Flight>,
    up: Vec<String>,
}

thread_local! {
    static Z: RefCell<S> = RefCell::new(S::default());
}

/// Inside a card: remembers where it is.
pub fn track(key: String) -> impl IntoElement {
    canvas(
        move |b, _, _| {
            Z.with(|z| {
                let mut z = z.borrow_mut();
                if z.places.len() > 3000 {
                    z.places.clear();
                }
                z.places.insert(key.clone(), b);
            });
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
}

/// A card was pressed (just before its click opens the page).
pub fn pressed(id: &str, key: &str, pic: Option<String>, radius: f32) {
    Z.with(|z| z.borrow_mut().pressed = Some((id.to_string(), key.to_string(), pic, radius, Instant::now())));
}

/// the picture at the top of `m`'s page
pub fn big(m: &crate::api::Meta) -> Option<String> {
    let u = crate::ui::poster::art_url(m).or_else(|| crate::ui::poster::poster_url(m))?;
    Some(crate::net::fit(&crate::api::sized(&u, "original"), crate::ui::view_w()))
}

fn soft(m: &crate::api::Meta) -> Option<String> {
    crate::ui::poster::art_url(m).map(|u| crate::api::sized(&u, "original"))
}

/// `m`'s page is opening: out of the card that was just pressed, if that was this title's.
pub fn begin(m: &crate::api::Meta) {
    let (big, soft) = (big(m), soft(m));
    Z.with(|z| {
        let mut z = z.borrow_mut();
        let mut f = Flight { id: m.id.clone(), radius: 6., big, soft, ..Default::default() };
        if let Some((id, key, small, radius, at)) = z.pressed.take() {
            if id == m.id && at.elapsed().as_secs_f32() < 1. {
                f.from = z.places.get(&key).copied();
                f.key = Some(key);
                f.small = small;
                f.radius = radius;
            }
        }
        if z.open.len() > 30 {
            z.open.remove(0);
        }
        z.open.push(f);
    });
    spring::set(KEY, 0.);
}

/// It's closing: back into its card, wherever that is by now.
pub fn closing(id: &str) {
    Z.with(|z| {
        let mut z = z.borrow_mut();
        let S { places, open, .. } = &mut *z;
        if let Some(f) = open.iter_mut().rev().find(|f| f.id == id) {
            if let Some(b) = f.key.as_ref().and_then(|k| places.get(k)) {
                f.from = Some(*b);
            }
        }
    });
}

/// It's gone back in: the card settles into its row with a little give.
pub fn ended(id: &str) {
    let key = Z.with(|z| {
        let mut z = z.borrow_mut();
        let i = z.open.iter().rposition(|f| f.id == id)?;
        z.open.remove(i).key
    });
    if let Some(k) = key {
        spring::set(&format!("{k}~h"), 0.);
        spring::kick(&format!("{k}~p"), Some(0.), 3.2);
    }
}

pub fn flight(id: &str) -> Option<Flight> {
    Z.with(|z| z.borrow().open.iter().rev().find(|f| f.id == id).cloned())
}

/// This card's title is open: the card itself isn't in its row meanwhile.
pub fn hidden(key: &str) -> bool {
    Z.with(|z| {
        let z = z.borrow();
        z.open.iter().any(|f| f.key.as_deref() == Some(key) && z.up.contains(&f.id))
    })
}

/// How open `id`'s page is (1 unless it's the one on the move).
pub fn progress(id: &str) -> f32 {
    let top = Z.with(|z| z.borrow().open.last().map_or(false, |f| f.id == id));
    if top { spring::cl(spring::now(KEY).unwrap_or(1.)) } else { 1. }
}
/// Is `id`'s card opening or closing right now?
pub fn moving(id: &str) -> bool {
    Z.with(|z| z.borrow().open.last().map_or(false, |f| f.id == id)) && !(spring::resting(KEY) && spring::now(KEY).unwrap_or(1.) > 0.999)
}
/// The titles open right now, the one you see last (their cards are out of their rows meanwhile).
pub fn showing(ids: Vec<String>) {
    Z.with(|z| z.borrow_mut().up = ids);
}

/// The page's parts arrive one after another as the card lands:
/// part `i` (0 first) -> (how much it shows, how far below its place it still is).
pub fn rise(id: &str, i: usize) -> (f32, f32) {
    let a = spring::cl((progress(id) - 0.5 - i as f32 * 0.045) / 0.32);
    let q = 1. - (1. - a).powi(3);
    (q, (1. - q) * 22.)
}

/// Is this picture here, ready to draw? (None: on its way, and the page is drawn again when it comes.
/// false: it isn't coming.)
fn here(url: &str, window: &mut gpui::Window, cx: &mut gpui::App) -> Option<bool> {
    window.use_asset::<gpui::ImgResourceLoader>(&gpui::Resource::Uri(gpui::SharedUri::from(url.to_string())), cx).map(|r| r.is_ok())
}

/// A title's picture, `c` of the way open (0: the poster in its row, 1: the page): the poster goes out of
/// focus as it grows, the title's own picture fades in over it once it's really there, and the blur at its
/// foot comes with that. The window draws it while the card moves and the page after that, both from here,
/// so nothing changes when one takes over. `art`: the picture the page knows by now.
pub fn layers(f: &Flight, m: &crate::api::Meta, art: Option<String>, c: f32, r_top: f32, r_foot: f32, window: &mut gpui::Window, cx: &mut gpui::App) -> Vec<gpui::AnyElement> {
    use gpui::{img, px, ImageSource, ObjectFit};
    let mut out = vec![];
    let mut put = |src: ImageSource, a: f32| {
        if a > 0.004 {
            out.push(img(src).absolute().top_0().left_0().size_full().rounded_t(px(r_top)).when(c < 0.3 && r_foot > 0., |d| d.rounded_b(px(r_foot))).object_fit(ObjectFit::Cover).opacity(a.min(1.)).into_any_element());
        }
    };
    let ease = |x: f32| {
        let x = spring::cl(x);
        x * x * (3. - 2. * x)
    };
    let big = f.big.clone().or(art.clone());
    // how much of the real picture there is: once it's come, and as the card opens
    let got = big.as_ref().and_then(|u| here(u, window, cx));
    let come = spring::cl(spring::to(&format!("art~{}", f.id), if got == Some(true) { 1. } else { 0. }, 0.42, 1.));
    let over = come * if f.small.is_some() && f.from.is_some() { ease((c - 0.1) / 0.55) } else { 1. };
    if over < 0.999 {
        if let Some(s) = &f.small {
            let haze = crate::ui::pblur::haze(s, cx);
            if haze.as_ref().map_or(false, |h| h.1 < 1.) {
                window.request_animation_frame();
            }
            // (in focus while it's still about the size of a poster)
            let sharp = 1. - ease(c / 0.3);
            match haze {
                Some((im, a)) => {
                    put(ImageSource::Render(im), if sharp > 0.99 { 0. } else { 1. });
                    put(s.clone().into(), sharp.max(1. - a));
                }
                None => put(s.clone().into(), 1.),
            }
        }
    }
    // each picture, and itself softer and softer towards the foot
    let foot = ease((c - 0.3) / 0.65);
    let mut both = |u: String, soft: Option<String>, a: f32, window: &mut gpui::Window, cx: &mut gpui::App| {
        put(u.into(), a);
        if let Some((im, s)) = soft.and_then(|u| crate::ui::pblur::get(&u, cx)) {
            if s < 1. {
                window.request_animation_frame();
            }
            put(ImageSource::Render(im), s * a * foot);
        }
    };
    if let Some(u) = big.clone() {
        both(u, f.soft.clone().or_else(|| soft(m)), over, window, cx);
    }
    // (the one it opened with stays. If that one isn't coming, the page may know another)
    if let Some(u) = art.filter(|u| Some(u) != big.as_ref() && got == Some(false)) {
        let ok = here(&u, window, cx) == Some(true);
        let a = spring::cl(spring::to(&format!("art2~{}", f.id), if ok { 1. } else { 0. }, 0.5, 1.));
        both(u, soft(m), a, window, cx);
    }
    out
}
