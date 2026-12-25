//! couch's buttons and glass: one look for all of them, and all of them give under the pointer.
use crate::theme;
use crate::ui::spring;
use gpui::{div, linear_color_stop, linear_gradient, prelude::*, px, rgba, AnyElement, BoxShadow, Div, FontWeight, Hsla, SharedString, Stateful};

fn rim(a: f32) -> BoxShadow {
    BoxShadow { color: gpui::white().opacity(a), offset: gpui::point(px(0.), px(1.)), blur_radius: px(0.), spread_radius: px(0.), inset: true }
}
pub fn drop(y: f32, blur: f32, a: f32) -> BoxShadow {
    BoxShadow { color: gpui::black().opacity(a), offset: gpui::point(px(0.), px(y)), blur_radius: px(blur), spread_radius: px(0.), inset: false }
}

/// See-through dark glass, for things that sit on a picture.
pub fn glass<E: Styled>(d: E) -> E {
    d.bg(linear_gradient(180., linear_color_stop(rgba(0x4a4a508c), 0.), linear_color_stop(rgba(0x26262a99), 1.)))
        .border_1()
        .border_color(gpui::white().opacity(0.1))
        .shadow(vec![rim(0.13), drop(6., 22., 0.3)])
}

/// Nearly solid: the bar's capsule, menus, notes.
pub fn solid<E: Styled>(d: E) -> E {
    d.bg(linear_gradient(180., linear_color_stop(rgba(0x2c2c30f0), 0.), linear_color_stop(rgba(0x1c1c1ff5), 1.)))
        .border_1()
        .border_color(gpui::white().opacity(0.09))
        .shadow(vec![rim(0.1), drop(12., 36., 0.5)])
}

#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    White,
    Glass,
    Card,
}

fn face(look: Look, h: f32) -> Div {
    let d = div();
    match look {
        Look::White => d.bg(gpui::white().opacity(1. - 0.06 * h)).shadow(vec![drop(5., 20., 0.3)]),
        Look::Glass => glass(d),
        Look::Card => d.bg(gpui::rgb(0x1c1c1c)),
    }
    .when(look != Look::White && h > 0.01, |d| d.child(div().absolute().size_full().rounded(px(200.)).bg(gpui::white().opacity(0.08 * h.min(1.)))))
}

/// A capsule button: icon and words. It comes up a little under the pointer and drops when pressed.
pub fn pill(id: impl Into<SharedString>, icon: Option<&str>, label: impl Into<SharedString>, look: Look, h: f32) -> Stateful<Div> {
    pill_with(id, icon, vec![div().child(label.into()).into_any_element()], look, h)
}

pub fn pill_with(id: impl Into<SharedString>, icon: Option<&str>, words: Vec<AnyElement>, look: Look, h: f32) -> Stateful<Div> {
    let id: SharedString = id.into();
    let (up, down) = spring::feel(&id);
    let y = spring::rise(up, down, 2.);
    let ink: Hsla = if look == Look::White { gpui::black() } else { gpui::white() };
    let size = if h >= 46. { 16.5 } else if h >= 38. { 15. } else { 14. };
    let d = div()
        .id(id.clone())
        .relative()
        .flex_none()
        .h(px(h))
        .px(px(h * 0.6))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(9.))
        .cursor_pointer()
        .whitespace_nowrap()
        .text_size(px(size))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ink)
        .child(face(look, up).absolute().top(px(y)).left_0().w_full().h_full().rounded(px(h)))
        .children(icon.map(|n| {
            let k = 1. + pop(&id);
            div().relative().top(px(y)).size(px(size + 0.5)).flex().items_center().justify_center().child(crate::ui::icon(n, (size + 0.5) * k).text_color(ink))
        }))
        .children(words.into_iter().map(|w| div().relative().top(px(y)).child(w)));
    spring::hot(d, &id)
}

/// how much bigger an icon is right now, after `spring::kick("<id>~pop", ..)`
fn pop(id: &str) -> f32 {
    let k = format!("{id}~pop");
    if spring::now(&k).is_some() { spring::to(&k, 0., 0.36, 0.5) } else { 0. }
}
/// the icon of button `id` pops (something was just switched on)
pub fn popped(id: &str) {
    spring::kick(&format!("{id}~pop"), Some(-0.45), 6.);
}

/// A round button with an icon.
pub fn round(id: impl Into<SharedString>, icon: &str, size: f32, look: Option<Look>) -> Stateful<Div> {
    let id: SharedString = id.into();
    let (up, down) = spring::feel(&id);
    let y = spring::rise(up, down, 2.);
    let ink: Hsla = if look == Some(Look::White) { gpui::black() } else { gpui::white() };
    let i = size * 0.5 * (1. + pop(&id));
    let d = div()
        .id(id.clone())
        .relative()
        .flex_none()
        .size(px(size))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .child(match look {
            Some(l) => face(l, up).absolute().top(px(y)).left_0().size_full().rounded_full(),
            None => div().absolute().top(px(y)).left_0().size_full().rounded_full().bg(gpui::white().opacity(0.12 * spring::cl(up))),
        })
        .child(div().relative().top(px(y)).child(crate::ui::icon(icon, i).text_color(ink)));
    spring::hot(d, &id)
}

/// A chip under the bar: on = white.
pub fn chip(id: impl Into<SharedString>, label: impl Into<SharedString>, on: bool, down_mark: bool) -> Stateful<Div> {
    let id: SharedString = id.into();
    let (up, down) = spring::feel(&id);
    let w = spring::to(&format!("{id}~on"), if on { 1. } else { 0. }, 0.3, 1.);
    let y = spring::rise(up, down, 2.);
    let ink: Hsla = if w > 0.5 { gpui::black() } else { gpui::white() };
    let d = div()
        .id(id.clone())
        .relative()
        .flex_none()
        .h(px(38.))
        .px(px(16.))
        .flex()
        .items_center()
        .gap(px(6.))
        .cursor_pointer()
        .occlude()
        .whitespace_nowrap()
        .text_size(px(14.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ink)
        .child(glass(div()).absolute().top(px(y)).left_0().size_full().rounded(px(10.)))
        .child(div().absolute().top(px(y)).left_0().size_full().rounded(px(10.)).bg(gpui::white().opacity((0.93 * w).max(0.07 * up).clamp(0., 1.))))
        .child(div().relative().top(px(y)).child(label.into()))
        .when(down_mark, |d| d.child(div().relative().top(px(y)).child(crate::ui::icon("i-down-s", 11.).text_color(ink))));
    spring::hot(d, &id)
}

/// An icon over its name (the row of things to do with a title).
pub fn act(id: impl Into<SharedString>, icon: &str, label: impl Into<SharedString>, ink: Option<Hsla>) -> Stateful<Div> {
    let id: SharedString = id.into();
    let (up, down) = spring::feel(&id);
    let c = ink.unwrap_or(gpui::white().opacity(0.86 + 0.14 * spring::cl(up)));
    let y = spring::rise(up, down, 2.);
    let i = 22. * (1. + pop(&id));
    let d = div()
        .id(id.clone())
        .relative()
        .flex_none()
        .w(px(74.))
        .h(px(56.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .cursor_pointer()
        .child(div().absolute().size_full().rounded(px(14.)).bg(gpui::white().opacity(0.07 * spring::cl(up))))
        .child(div().relative().top(px(y)).size(px(22.)).flex().items_center().justify_center().child(crate::ui::icon(icon, i).text_color(c)))
        .child(div().relative().top(px(y)).text_size(px(11.5)).line_height(px(14.)).font_weight(FontWeight::MEDIUM).whitespace_nowrap().text_color(c).child(label.into()));
    spring::hot(d, &id)
}

/// The grey card things sit on: it comes up a little under the pointer and drops when pressed.
/// (goes first in a `relative()` parent; the parent needs `spring::hot` with the same key, and what's
/// on the card moves with it: `.top(px(bits::card_y(key)))`)
pub fn card(key: &str, r: f32) -> Div {
    let (up, _) = spring::feel(key);
    div()
        .absolute()
        .top(px(card_y(key)))
        .left_0()
        .size_full()
        .rounded(px(r))
        .bg(gpui::rgb(0x1c1c1c))
        .child(div().absolute().size_full().rounded(px(r)).bg(gpui::white().opacity(0.05 * spring::cl(up))))
}

/// how high the card `key` stands
pub fn card_y(key: &str) -> f32 {
    let (up, down) = spring::feel(key);
    spring::rise(up, down, 3.)
}

/// The light on a thing, like on a glossy fridge magnet: a bright edge that runs from one shoulder over the
/// top to the other as the thing comes up (`l`, 0 to 1). `edge` is the colour of what's one
/// pixel bigger than the picture (`rimmed`). `shine` goes last on the picture: a breath of it on the face,
/// and the far corner a little darker.
pub fn edge(l: f32) -> gpui::Background {
    let w = |a: f32| gpui::white().opacity(a);
    linear_gradient(turn(l), linear_color_stop(w(0.07 + 0.93 * l), 0.02), linear_color_stop(w(0.), 0.3 + 0.18 * l))
}
fn turn(l: f32) -> f32 {
    126. + 106. * l
}
/// the picture itself, inside its edge
pub fn rimmed(r: f32) -> Div {
    div().absolute().top(px(1.)).bottom(px(1.)).left(px(1.)).right(px(1.)).rounded(px(r - 1.)).overflow_hidden()
}
pub fn shine(l: f32, r: f32) -> Vec<Div> {
    if l < 0.01 {
        return vec![];
    }
    let sheet = |c: Hsla, a: f32, far: f32, at: f32| div().absolute().top_0().left_0().size_full().rounded(px(r - 1.)).bg(linear_gradient(at, linear_color_stop(c.opacity(a), 0.), linear_color_stop(c.opacity(0.), far)));
    vec![sheet(gpui::black(), 0.22 * l, 0.6, turn(l) - 180.), sheet(gpui::white(), 0.13 * l, 0.42, turn(l))]
}

pub type Go = Box<dyn Fn(&mut gpui::App)>;

/// A way in to somewhere: an icon on its tile, a name, a few words. `tile`: its colours, top and foot, and the icon's.
pub fn place(id: &'static str, ic: &str, tile: Option<(u32, u32, u32)>, name: impl Into<SharedString>, words: impl Into<SharedString>, go: Go) -> AnyElement {
    let (up, _) = spring::feel(id);
    let sq = div().flex_none().size(px(52.)).rounded(px(14.)).flex().items_center().justify_center();
    let d = div()
        .id(id)
        .relative()
        .h(px(84.))
        .cursor_pointer()
        .on_click(move |_, _, cx| go(cx))
        .child(card(id, 18.))
        .child(
            div()
                .relative()
                .top(px(card_y(id)))
                .size_full()
                .px(px(16.))
                .flex()
                .items_center()
                .gap(px(15.))
                .child(match tile {
                    Some((a, b, ink)) => sq.bg(linear_gradient(180., linear_color_stop(gpui::rgb(a), 0.), linear_color_stop(gpui::rgb(b), 1.))).child(crate::ui::icon(ic, 24.).text_color(gpui::rgb(ink))),
                    None => sq.bg(gpui::rgb(0x2e2e30)).child(crate::ui::icon(ic, 24.)),
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().text_size(px(16.)).line_height(px(21.)).font_weight(FontWeight::SEMIBOLD).child(name.into()))
                        .child(div().truncate().text_size(px(13.)).line_height(px(18.)).text_color(theme::label2()).child(words.into())),
                )
                .child(div().relative().left(px(3. * up)).child(crate::ui::icon("i-right", 15.).text_color(theme::label3()))),
        );
    spring::hot(d, id).into_any_element()
}

/// A box to type in, with an icon at its start.
pub fn field(input: &gpui::Entity<crate::ui::input::TextInput>, icon: Option<&str>, h: f32) -> Div {
    div()
        .h(px(h))
        .px(px(15.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(h * 0.3))
        .bg(gpui::rgb(0x2a2a2c))
        .text_size(px(15.))
        .children(icon.map(|n| crate::ui::icon(n, 17.).text_color(theme::label2())))
        .child(div().flex_1().min_w_0().child(input.clone()))
}

/// Faces side by side, each a little over the one before.
pub fn faces(people: &[(Option<String>, String)], size: f32) -> Div {
    let more = people.len().saturating_sub(5);
    let ring = |d: Div| d.p(px(2.)).rounded_full().bg(gpui::black());
    div()
        .flex()
        .items_center()
        .children(people.iter().take(5).enumerate().map(|(i, (pic, name))| ring(div()).when(i > 0, |d| d.ml(px(-size * 0.32))).child(avatar(pic.as_deref(), name, size))))
        .when(more > 0, |d| d.child(div().ml(px(6.)).text_size(px(13.)).text_color(theme::label2()).child(format!("+{more}"))))
}

/// Someone's face (or their letter on a quiet colour of their own).
pub fn avatar(pic: Option<&str>, name: &str, size: f32) -> Div {
    const COLS: [u32; 7] = [0x5b4a8a, 0x8a4a3f, 0x2f6d86, 0x86486a, 0x2f7a5a, 0x5d6470, 0x7a6330];
    let n = name.bytes().fold(7usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % COLS.len();
    div()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(size * 0.42))
        .font_weight(FontWeight::BOLD)
        .text_color(gpui::white())
        .map(|d| match pic {
            Some(u) => d.child(crate::ui::img(crate::net::face(u, size)).size_full()),
            None => d.bg(gpui::rgb(COLS[n])).child(name.chars().next().unwrap_or('?').to_uppercase().to_string()),
        })
}

/// "Movie · Thriller · 2014"
pub fn dots(parts: Vec<AnyElement>) -> Div {
    div().flex().items_center().gap(px(9.)).children(parts.into_iter().enumerate().flat_map(|(i, p)| {
        let dot = (i > 0).then(|| div().text_color(gpui::white().opacity(0.4)).child("·").into_any_element());
        dot.into_iter().chain(std::iter::once(p))
    }))
}

pub fn heading(t: impl Into<SharedString>) -> Div {
    div().text_size(px(20.)).line_height(px(26.)).font_weight(FontWeight::SEMIBOLD).text_color(theme::text()).child(t.into())
}
