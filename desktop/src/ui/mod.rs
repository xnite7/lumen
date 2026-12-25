pub mod pictures;
pub use pictures::img;
pub mod spring;
pub mod bits;
pub mod gloss;
pub mod poster;
pub mod pblur;
pub mod zoom;
pub mod card;
pub mod badges;
pub mod emoji;
pub mod smooth;
pub mod lazy;
pub mod rank;
pub mod rows;
pub mod hero;
pub mod input;
pub mod video;
pub mod names;

use crate::theme;
use gpui::{prelude::*, px, svg, Svg};

/// A small label that shows when you hover something (`.tooltip(ui::tip("Share"))`).
pub struct Tip(gpui::SharedString);
impl gpui::Render for Tip {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        gpui::div()
            .px(px(10.))
            .py(px(5.))
            .rounded(px(8.))
            .bg(theme::surface2())
            .border_1()
            .border_color(theme::white(0.08))
            .text_size(px(13.))
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(theme::text())
            .child(self.0.clone())
    }
}
pub fn tip(t: impl Into<gpui::SharedString>) -> impl Fn(&mut gpui::Window, &mut gpui::App) -> gpui::AnyView + 'static {
    let t: gpui::SharedString = t.into();
    move |_, cx| cx.new(|_| Tip(t.clone())).into()
}

/// Words that start with a capital (couch's own name stays small).
pub fn cap(t: &str) -> String {
    if t.starts_with("couch") || t.starts_with("midnite") {
        return t.to_string();
    }
    let mut c = t.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// One of couch's icons (Material Symbols Rounded + couch's own marks).
pub fn icon(name: &str, size: f32) -> Svg {
    svg().path(format!("icons/{name}.svg")).size(px(size)).flex_none().text_color(theme::text())
}
pub fn icon_fill(name: &str, size: f32) -> Svg {
    let p = format!("icons/{name}-fill.svg");
    let p = if crate::assets::bytes(&p).is_some() { p } else { format!("icons/{name}.svg") };
    svg().path(p).size(px(size)).flex_none().text_color(theme::text())
}

/// 29,999
pub fn commas(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Follow an actor, director or studio: their new releases land on Home.
pub fn follow_btn(kind: &'static str, id: u64, name: String, img: Option<String>) -> gpui::Stateful<gpui::Div> {
    let on = couch::state::get()
        .core
        .db
        .get::<Vec<serde_json::Value>>("follows")
        .unwrap_or_default()
        .iter()
        .any(|f| f["kind"] == kind && f["id"].as_u64() == Some(id));
    bits::pill(format!("follow-{kind}-{id}"), on.then_some("i-check"), if on { "Following" } else { "Follow" }, if on { bits::Look::Glass } else { bits::Look::White }, 40.)
        .on_click(move |_, window, cx| {
            let (name, img) = (name.clone(), img.clone());
            let _ = window;
            cx.spawn(async move |cx| {
                let _ = crate::api::call::<serde_json::Value>("follow_toggle", serde_json::json!({ "kind": kind, "id": id, "name": name, "img": img })).await;
                let _ = cx.update(|cx| {
                    crate::Nav::toast(if on { format!("Unfollowed {name}") } else { format!("Following {name}. What they make next shows up on Home") }, cx);
                    cx.refresh_windows();
                });
            })
            .detach();
        })
}

static SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(100);

/// The window's scale factor (set every frame).
pub fn scale() -> f32 {
    SCALE.load(std::sync::atomic::Ordering::Relaxed) as f32 / 100.
}
static VIEW_W: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1600);
/// The window's width in logical pixels (set every frame, in steps of 320 so a
/// resize doesn't refetch every picture).
pub fn view_w() -> f32 {
    VIEW_W.load(std::sync::atomic::Ordering::Relaxed) as f32
}
/// A title's page opened as a card over the page you came from (Netflix's way): the card's place on screen
/// (x, y, width) while it's up. The page lays itself out in that width, and pictures fly into it, not the window.
static CARD: std::sync::Mutex<Option<(f32, f32, f32)>> = std::sync::Mutex::new(None);
pub fn set_card(c: Option<(f32, f32, f32)>) {
    *CARD.lock().unwrap() = c;
}
pub fn card() -> Option<(f32, f32, f32)> {
    *CARD.lock().unwrap()
}
/// how far a trailer has opened the title's card out to the whole window (0 to 1)
static THEATER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub fn set_theater(k: f32) {
    THEATER.store((k * 10000.) as u32, std::sync::atomic::Ordering::Relaxed);
}
/// the open title's round top corners (straight in the trailer, or once it's scrolled)
pub fn card_corner() -> f32 {
    20. * (1. - theater()) * (1. - (smooth::scrolled() / 40.).clamp(0., 1.))
}
pub fn theater() -> f32 {
    THEATER.load(std::sync::atomic::Ordering::Relaxed) as f32 / 10000.
}
static WIN_W: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1600);
/// the window's real width (view_w is rounded up, for picture sizes)
pub fn window_w() -> f32 {
    WIN_W.load(std::sync::atomic::Ordering::Relaxed) as f32
}
pub fn set_scale(s: f32, w: f32) {
    WIN_W.store(w.round() as u32, std::sync::atomic::Ordering::Relaxed);
    SCALE.store((s * 100.).round() as u32, std::sync::atomic::Ordering::Relaxed);
    VIEW_W.store(((w / 320.).ceil() * 320.) as u32, std::sync::atomic::Ordering::Relaxed);
}

/// A studio logo, readable on a dark picture: its black and dark-grey parts
/// turn white; coloured parts (Marvel's red box) keep their colour.
pub fn readable_logo(bytes: &[u8]) -> Option<std::sync::Arc<gpui::Image>> {
    let mut im = image::load_from_memory(bytes).ok()?.to_rgba8();
    let dark = |p: &image::Rgba<u8>| {
        let (r, g, b) = (p[0] as f32 / 255., p[1] as f32 / 255., p[2] as f32 / 255.);
        let lum = 0.299 * r + 0.587 * g + 0.114 * b;
        let sat = r.max(g).max(b) - r.min(g).min(b);
        lum < 0.4 && sat < 0.22
    };
    let (mut n, mut d, mut opaque) = (0u64, 0u64, 0u64);
    let total = (im.width() as u64 * im.height() as u64).max(1);
    for p in im.pixels() {
        if p[3] > 128 {
            n += 1;
            if dark(p) {
                d += 1;
            }
        }
        if p[3] > 250 {
            opaque += 1;
        }
    }
    // a logo on its own box (no transparency): leave it be
    let boxed = opaque as f64 / total as f64 > 0.9;
    if n > 0 && !boxed && d as f64 / n as f64 > 0.12 {
        for p in im.pixels_mut() {
            if p[3] > 0 && dark(p) {
                p[0] = 255;
                p[1] = 255;
                p[2] = 255;
            }
        }
    }
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(im).write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(std::sync::Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, out.into_inner())))
}

/// "S3 · E7 · The Strings That Bind" → ("S3:E7", "The Strings That Bind")
pub fn split_episode(s: &str) -> (Option<String>, Option<String>) {
    let mut it = s.splitn(3, " · ");
    let (a, b, c) = (it.next().unwrap_or(""), it.next().unwrap_or(""), it.next());
    if a.starts_with('S') && b.starts_with('E') {
        (Some(format!("{a}:{b}")), c.map(|t| t.to_string()).filter(|t| !t.trim().is_empty()))
    } else {
        (None, Some(s.to_string()).filter(|t| !t.trim().is_empty()))
    }
}

/// a soft shadow, so faces and names read on any picture
pub fn lift() -> Vec<gpui::BoxShadow> {
    vec![gpui::BoxShadow { color: theme::black(0.55), offset: gpui::point(px(0.), px(2.)), blur_radius: px(10.), spread_radius: px(0.), inset: false }]
}

/// "S3:E7", heavy, for the corner of a picture
pub fn ep_badge(t: String) -> impl IntoElement {
    gpui::div()
        .px(px(9.))
        .py(px(3.))
        .rounded(px(8.))
        .bg(theme::black(0.55))
        .shadow(lift())
        .text_size(px(14.))
        .font_weight(gpui::FontWeight::BOLD)
        .text_color(theme::text())
        .child(t)
}

/// faces at the top of the screen: their names show under them
pub fn faces_below(key: &str, people: Vec<(Option<String>, String)>, size: f32) -> impl IntoElement {
    faces_at(key, people, size, false)
}

/// The faces of who's watching, overlapping in a row; pointing at one shows the name.
pub fn faces(key: &str, people: Vec<(Option<String>, String)>, size: f32) -> impl IntoElement {
    faces_at(key, people, size, true)
}

fn faces_at(key: &str, people: Vec<(Option<String>, String)>, size: f32, above: bool) -> impl IntoElement {
    let key = key.to_string();
    let n = people.len();
    gpui::div().flex().flex_row_reverse().children(people.into_iter().enumerate().map(move |(i, (pic, name))| {
        // the one after this overlaps its left side: it's cut to make room (no outline)
        let cut = i + 1 < n;
        let group = gpui::SharedString::from(format!("face-{key}-{i}"));
        let initial = name.chars().next().unwrap_or('?').to_uppercase().to_string();
        gpui::div()
            .id(gpui::SharedString::from(format!("facei-{key}-{i}")))
            .group(group.clone())
            .relative()
            .when(i > 0, |d| d.mr(px(-size * 0.28)))
            .size(px(size))
            .flex_none()
            .rounded_full()
            .when(pic.is_none(), |d| d.bg(theme::neon()))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(size * 0.42))
            .font_weight(gpui::FontWeight::BOLD)
            .child(match pic {
                Some(u) => crate::ui::img(if cut { crate::net::face_cut(&u, size) } else { crate::net::face(&u, size) }).size_full().into_any_element(),
                None => gpui::div().child(initial).into_any_element(),
            })
            // the name, above it, while pointed at
            .child(
                gpui::div()
                    .absolute()
                    .when(above, |d| d.bottom(px(size + 6.)))
                    .when(!above, |d| d.top(px(size + 6.)))
                    .right(px(-8.))
                    .px(px(10.))
                    .py(px(4.))
                    .rounded_full()
                    .bg(gpui::rgba(0x1c1c1ff0))
                    .border_1()
                    .border_color(theme::white(0.12))
                    .shadow(lift())
                    .whitespace_nowrap()
                    .text_size(px(13.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme::text())
                    .opacity(0.)
                    .group_hover(group, |s| s.opacity(1.))
                    .child(name),
            )
    }))
}




/// A picture that fades out softly at its edges into whatever is behind it
/// (not into a flat colour: over the page's glow that left a hard line).
/// Drawn as a grid of tiles, each the same picture clipped to its square at
/// its own strength: `rows` × `cols`, strongest `alpha` in the middle, the
/// edge fades `fx` (each side) and `fy` (top and bottom) long, as fractions.
pub fn feathered(src: String, w: f32, h: f32, alpha: f32, fx: f32, fy_top: f32, fy_bottom: f32) -> gpui::AnyElement {
    use gpui::prelude::*;
    let (rows, cols) = (18usize, 16usize);
    let smooth = |t: f32| {
        let t = t.clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let (tw, th) = (w / cols as f32, h / rows as f32);
    let mut d = gpui::div().absolute().top_0().left_0().w(gpui::px(w)).h(gpui::px(h));
    for r in 0..rows {
        let y = (r as f32 + 0.5) / rows as f32;
        let ay = smooth(y / fy_top.max(0.001)).min(smooth((1. - y) / fy_bottom.max(0.001)));
        if ay <= 0.003 {
            continue;
        }
        for c in 0..cols {
            let x = (c as f32 + 0.5) / cols as f32;
            let ax = smooth(x / fx.max(0.001)).min(smooth((1. - x) / fx.max(0.001)));
            let a = alpha * ay * ax;
            if a <= 0.003 {
                continue;
            }
            d = d.child(
                gpui::div()
                    .absolute()
                    .left(gpui::px(c as f32 * tw))
                    .top(gpui::px(r as f32 * th))
                    // a hair over, so the seams don't show
                    .w(gpui::px(tw + 1.))
                    .h(gpui::px(th + 1.))
                    .overflow_hidden()
                    .child(crate::ui::img(src.clone()).absolute().left(gpui::px(-(c as f32) * tw)).top(gpui::px(-(r as f32) * th)).w(gpui::px(w)).h(gpui::px(h)).object_fit(gpui::ObjectFit::Cover).opacity(a)),
            );
        }
    }
    d.into_any_element()
}
