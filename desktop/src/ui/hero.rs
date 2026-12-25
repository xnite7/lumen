//! The billboard at the top of Home: one title per visit, its logo, a line of facts, and Play, My List
//! and Details. The picture moves slower than the page as you scroll away from it.
use crate::api::{sized, Meta};
use crate::theme;
use crate::ui::{bits, poster, spring};
use gpui::{div, linear_color_stop, linear_gradient, prelude::*, px, AnyElement, App, ClickEvent, FontWeight, ObjectFit, Pixels, Window};
use crate::ui::img;

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

pub struct Billboard<'a> {
    pub m: &'a Meta,
    pub height: Pixels,
    /// how far the page is scrolled
    pub y: f32,
    pub clip: Option<(crate::ui::video::Pic, f32)>,
    /// how far up from the bottom the words sit
    pub foot: f32,
    pub saved: bool,
    pub resume: bool,
    pub on_play: Click,
    pub on_save: Click,
    pub on_info: Click,
}

/// A shade from `a` to `b` between two heights (whole pixels: where two of them meet, a hair of overlap or
/// a gap shows as a line).
fn band(top: f32, end: f32, a: f32, b: f32) -> AnyElement {
    let (top, end) = (spring::snap(top), spring::snap(end));
    div()
        .absolute()
        .left_0()
        .w_full()
        .top(px(top))
        .h(px(end - top))
        .bg(linear_gradient(180., linear_color_stop(theme::black(a), 0.), linear_color_stop(theme::black(b), 1.)))
        .into_any_element()
}

/// The shades that let words sit on a picture `h` tall and let its foot run into the page.
pub fn shades(h: f32, left: f32) -> Vec<AnyElement> {
    vec![
        div().absolute().top_0().left_0().size_full().bg(linear_gradient(90., linear_color_stop(theme::black(0.6), 0.), linear_color_stop(theme::black(0.), left))).into_any_element(),
        band(0., h * 0.26, 0.55, 0.),
        band(h * 0.46, h * 0.76, 0., 0.5),
        band(h * 0.76, h + 1., 0.5, 1.),
    ]
}

/// The foot of a title's picture running into its page.
pub fn foot_shade(h: f32) -> Vec<AnyElement> {
    vec![band(h * 0.44, h * 0.76, 0., 0.52), band(h * 0.76, h + 1., 0.52, 1.)]
}

pub fn big_name(name: &str, max: f32) -> AnyElement {
    let n = name.chars().count();
    let s = if n > 26 { 40. } else if n > 14 { 50. } else { 60. };
    div().max_w(px(max)).text_size(px(s)).line_height(px(s * 1.12)).pb(px(s * 0.14)).font_weight(FontWeight::EXTRA_BOLD).line_clamp(3).text_ellipsis().text_color(theme::text()).child(name.to_string()).into_any_element()
}

pub fn billboard(b: Billboard) -> AnyElement {
    let m = b.m;
    let h = f32::from(b.height);
    let art = poster::art_url(m).or_else(|| poster::poster_url(m)).map(|u| crate::net::fit(&sized(&u, "original"), crate::ui::view_w().max(h * 16. / 9.)));
    let logo = poster::logo_url(m).map(|u| crate::net::logo_in(&sized(&u, "large"), 430., 128.));
    let mut facts = vec![div().font_weight(FontWeight::SEMIBOLD).text_color(theme::text()).child(if m.kind == "series" { "Series" } else { "Movie" }).into_any_element()];
    for g in m.genres.iter().flatten().take(2) {
        facts.push(div().child(g.clone()).into_any_element());
    }
    if facts.len() < 3 {
        facts.extend(m.year().map(|y| div().child(y).into_any_element()));
    }
    let name = m.name.clone();
    // the picture falls behind as the page goes up
    let slip = (b.y * 0.36).clamp(0., h);
    div()
        .relative()
        .w_full()
        .h(b.height)
        .overflow_hidden()
        .child(div().absolute().left_0().w_full().top(px(spring::snap(slip))).h(px(h + 40.)).children(match &b.clip {
            Some((p, a)) => crate::ui::video::layers(art.clone(), p, *a, 0.),
            None => art.map(|u| img(u).absolute().top_0().left_0().size_full().object_fit(ObjectFit::Cover).into_any_element()).into_iter().collect(),
        }))
        .children(shades(h, 0.55))
        .children(b.clip.is_some().then(|| div().absolute().right(px(theme::GUTTER)).bottom(px(b.foot + 8.)).child(crate::ui::video::sound_button("hero:".into(), 44.))))
        .child(
            div()
                .absolute()
                .left(px(theme::GUTTER))
                .bottom(px(b.foot))
                .w(px(520.))
                .flex()
                .flex_col()
                .child(match logo {
                    Some(u) => img(u).h(px(128.)).w(px(430.)).object_fit(ObjectFit::Contain).with_fallback(move || big_name(&name, 480.)).into_any_element(),
                    None => big_name(&m.name, 480.),
                })
                .child(div().mt(px(16.)).text_size(px(14.5)).line_height(px(20.)).font_weight(FontWeight::MEDIUM).text_color(theme::white(0.82)).child(bits::dots(facts)))
                .child(
                    div()
                        .flex()
                        .gap(px(10.))
                        .mt(px(20.))
                        .child(bits::pill("hero-play", Some("i-play"), if b.resume { "Resume" } else { "Play" }, bits::Look::White, 48.).px(px(32.)).on_click(b.on_play))
                        .child(bits::pill("hero-add", Some(if b.saved { "i-check" } else { "i-plus" }), "My List", bits::Look::Glass, 48.).px(px(24.)).on_click(b.on_save))
                        .child(bits::pill("hero-info", None, "Details", bits::Look::Glass, 48.).px(px(26.)).on_click(b.on_info)),
                ),
        )
        .into_any_element()
}
