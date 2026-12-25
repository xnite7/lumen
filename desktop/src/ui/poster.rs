//! The cards on every page: a poster, a wide card, a Top 10 card, and what a friend said. They come up
//! under the pointer, drop when pressed, and open into the title's page.
use crate::api::{sized, Meta};
use crate::theme;
use crate::ui::{bits, spring, zoom};
use crate::Nav;
use gpui::{div, linear_color_stop, linear_gradient, prelude::*, px, AnyElement, App, Div, FontWeight, ObjectFit, SharedString, Stateful};
use crate::ui::img;

pub const W: f32 = 150.;
pub const WIDE: f32 = 282.;
pub const R: f32 = 6.;
/// how far a card comes up under the pointer
pub const LIFT: f32 = 7.;

/// no picture given: metahub has one for every IMDb id
pub fn poster_url(m: &Meta) -> Option<String> {
    m.poster.clone().filter(|p| !p.is_empty()).or_else(|| hub(m, "poster/medium"))
}
pub fn art_url(m: &Meta) -> Option<String> {
    m.background.clone().filter(|p| !p.is_empty()).or_else(|| hub(m, "background/medium"))
}
pub fn logo_url(m: &Meta) -> Option<String> {
    m.logo.clone().filter(|p| !p.is_empty()).or_else(|| hub(m, "logo/medium"))
}
fn hub(m: &Meta, what: &str) -> Option<String> {
    m.id.starts_with("tt").then(|| format!("https://images.metahub.space/{what}/{}/img", m.id.split(':').next().unwrap_or(&m.id)))
}

/// The picture part of a card: it rises, drops, opens the title, and has the right-click menu.
/// `still`: it has buttons in it, so it stays where it is (one moving under the pointer gets misclicked) and only lights up a little.
/// `over` is drawn on the picture.
fn face(key: &SharedString, m: &Meta, w: f32, h: f32, pic: Option<String>, over: Vec<AnyElement>, still: bool, open: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut App) + 'static) -> Stateful<Div> {
    let (up, down) = spring::feel(key);
    let y = if still { 0. } else { spring::rise(up, down, LIFT) };
    // how far off the page it is (its shadow)
    let l = if still { 0. } else { spring::cl(up - down) };
    let lit = if still { spring::cl(up - down) } else { 0. };
    let away = zoom::hidden(key);
    let (zid, zkey, zpic) = (m.id.clone(), key.to_string(), pic.clone());
    let (pre, menu, name, hazy) = (m.clone(), m.clone(), m.name.clone(), pic.clone());
    let d = div()
        .id(key.clone())
        .relative()
        .flex_none()
        .w(px(w))
        .h(px(h))
        .cursor_pointer()
        .child(zoom::track(key.to_string()))
        // its page's picture is on the way too
        .when(spring::stayed(key), |d| d.children(zoom::big(m).map(|u| img(u).absolute().size(px(1.)).opacity(0.))))
        .when(!away, |d| {
            d.child(
                div()
                    .absolute()
                    .top(px(y))
                    .left_0()
                    .w_full()
                    .h_full()
                    .rounded(px(R))
                    .when(l > 0.01, |d| d.shadow(vec![bits::drop(14. * l, 34. * l, 0.6 * l)]))
                    .child(
                        bits::filled(R)
                            .bg(theme::surface2())
                            // (its name, for the moment before the picture, or when there is none)
                            .child(div().absolute().size_full().p(px(10.)).flex().items_end().text_size(px(13.)).line_height(px(17.)).font_weight(FontWeight::SEMIBOLD).text_color(theme::label2()).child(div().line_clamp(3).text_ellipsis().child(name)))
                            .children(pic.map(|u| img(u).absolute().top_0().left_0().size_full().rounded(px(R)).object_fit(ObjectFit::Cover)))
                            .when(lit > 0.01, |d| d.child(div().absolute().size_full().rounded(px(R)).bg(theme::white(0.07 * lit))))
                            .children(over),
                    ),
            )
        })
        .on_mouse_down(gpui::MouseButton::Left, move |_, _, _| zoom::pressed(&zid, &zkey, zpic.clone(), R))
        .on_mouse_down(gpui::MouseButton::Right, move |e, _, cx| {
            cx.stop_propagation();
            Nav::menu(&menu, e.position, cx)
        })
        .on_click(move |e, window, cx| {
            // (the end of a sideways drag isn't a click)
            if !crate::ui::rows::dragged() {
                open(e, window, cx)
            }
        });
    let k2 = key.to_string();
    let k3 = key.to_string();
    d.on_hover(move |on, window, cx| {
        spring::over(&k2, *on);
        window.refresh();
        if *on {
            // its page is on the way before you click it
            crate::views::detail::prefetch(&pre, cx);
            if let Some(p) = &hazy {
                crate::ui::pblur::haze(p, cx);
            }
        }
    })
    .on_mouse_down(gpui::MouseButton::Left, move |_, window, _| {
        spring::press(&k3);
        window.refresh();
    })
}

/// A poster, 2:3.
pub fn poster(key: impl Into<SharedString>, m: &Meta, w: f32) -> AnyElement {
    let key = key.into();
    let pic = poster_url(m).map(|u| crate::net::fit(&sized(&u, "w342"), w));
    let mm = m.clone();
    face(&key, m, w, w * 1.5, pic, vec![], false, move |_, _, cx| Nav::detail(&mm, cx)).into_any_element()
}

/// A poster that does something else when clicked.
pub fn poster_to(key: impl Into<SharedString>, m: &Meta, w: f32, on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut App) + 'static) -> AnyElement {
    let key = key.into();
    let pic = poster_url(m).map(|u| crate::net::fit(&sized(&u, "w342"), w));
    face(&key, m, w, w * 1.5, pic, vec![], false, on_click).into_any_element()
}

/// how wide each outlined number is for its height
const RANKS: [f32; 10] = [0.578, 0.848, 0.873, 0.918, 0.844, 0.874, 0.784, 0.872, 0.874, 1.316];

/// Top 10: the number, outlined, and the poster over its right side.
pub fn rank(key: impl Into<SharedString>, i: usize, m: &Meta) -> AnyElement {
    let h = 168.;
    let w = h * RANKS[i.min(9)];
    div()
        .relative()
        .flex_none()
        .w(px(w - 22. + W))
        .h(px(W * 1.5))
        .child(gpui::svg().path(format!("icons/rank{}.svg", i.min(9) + 1)).absolute().left_0().bottom_0().w(px(w)).h(px(h)).text_color(gpui::white().opacity(0.86)))
        .child(div().absolute().right_0().top_0().child(poster(key, m, W)))
        .into_any_element()
}

/// the title's logo at the foot of a wide card (its name when it has none), over a soft shade
pub fn foot(m: &Meta, h: f32, max_w: f32) -> Vec<AnyElement> {
    let name = m.name.clone();
    let words = move || div().text_size(px(17.)).line_height(px(20.)).font_weight(FontWeight::BOLD).line_clamp(2).text_ellipsis().child(name.clone());
    vec![
        div().absolute().left_0().bottom_0().w_full().h(px(h * 0.62)).bg(linear_gradient(180., linear_color_stop(theme::black(0.), 0.), linear_color_stop(theme::black(0.68), 1.))).into_any_element(),
        div()
            .absolute()
            .left(px(13.))
            .bottom(px(12.))
            .w(px(max_w))
            .h(px(42.))
            .flex()
            .items_end()
            .child(match logo_url(m) {
                Some(u) => img(crate::net::logo_in(&sized(&u, "w500"), max_w, 42.)).w(px(max_w)).h(px(42.)).object_fit(ObjectFit::Contain).with_fallback(move || words().into_any_element()).into_any_element(),
                None => words().into_any_element(),
            })
            .into_any_element(),
    ]
}

const GAP: f32 = 9.;
/// how many posters go side by side in a wall this wide
pub fn across(room: f32) -> usize {
    ((room + GAP) / (W + GAP)).floor().max(2.) as usize
}
/// A wall of posters, as many across as fit, edge to edge in `room`.
pub fn wall(key: &str, items: &[Meta], room: f32) -> Div {
    let cols = across(room) as f32;
    // (a hair under, or rounding drops the last one to the next line)
    let w = ((room - GAP * (cols - 1.)) / cols - 0.02).min(W * 1.25);
    div().flex().flex_wrap().gap_x(px(GAP)).gap_y(px(12.)).children(items.iter().enumerate().map(|(i, m)| poster(format!("{key}/{i}/{}", m.id), m, w)))
}

/// A wide card with words under it. `play` puts a round play button on the picture.
pub struct Wide {
    pub progress: Option<f32>,
    /// under the picture: a line in white, and one dimmed
    pub top: Option<String>,
    pub sub: Option<String>,
    pub play: Option<Box<dyn Fn(&mut App)>>,
    /// something else in the corner instead (Join), and faces at the top right
    pub corner: Option<AnyElement>,
    pub faces: Option<AnyElement>,
    /// a picture of its own (an episode's still)
    pub pic: Option<String>,
}
impl Default for Wide {
    fn default() -> Self {
        Self { progress: None, top: None, sub: None, play: None, corner: None, faces: None, pic: None }
    }
}

pub fn wide(key: impl Into<SharedString>, m: &Meta, o: Wide) -> AnyElement {
    let key = key.into();
    let h = (WIDE * 9. / 16.).round();
    let pic = o.pic.clone().or_else(|| art_url(m)).or_else(|| poster_url(m)).map(|u| crate::net::fit(&sized(&u, "w780"), WIDE));
    let labelled = o.top.is_some();
    let mut over = foot(m, h, 140.);
    if let Some(p) = o.play {
        over.push(
            div()
                .absolute()
                .right(px(10.))
                .bottom(px(10.))
                .child(bits::round(SharedString::from(format!("{key}-play")), "i-play", 36., Some(bits::Look::Glass)).on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    if !crate::ui::rows::dragged() {
                        p(cx)
                    }
                }))
                .into_any_element(),
        );
    }
    over.extend(o.corner.map(|c| div().absolute().right(px(11.)).bottom(px(11.)).child(c).into_any_element()));
    over.extend(o.faces.map(|c| div().absolute().right(px(10.)).top(px(10.)).child(c).into_any_element()));
    let mm = m.clone();
    div()
        .flex_none()
        .w(px(WIDE))
        .child(face(&key, m, WIDE, h, pic, over, true, move |_, _, cx| Nav::detail(&mm, cx)))
        .children(o.progress.map(|p| {
            div().mt(px(7.)).w_full().flex().justify_center().child(
                div().w(px(WIDE * 0.6)).h(px(3.)).rounded_full().overflow_hidden().bg(theme::white(0.25)).child(div().h_full().rounded_full().bg(gpui::white()).w(gpui::relative(p.clamp(0.02, 1.)))),
            )
        }))
        .children(o.top.map(|t| div().mt(px(9.)).truncate().text_size(px(14.)).line_height(px(18.)).font_weight(FontWeight::SEMIBOLD).child(t)))
        .children(o.sub.map(|t| div().mt(px(if labelled { 2. } else { 8. })).truncate().text_size(px(13.)).line_height(px(18.)).text_color(theme::label2()).child(t)))
        .into_any_element()
}

/// Five stars out of a 1 to 10 score, halves too. Ten is one piece: gold into red.
pub fn stars(n: i64, size: f32) -> AnyElement {
    stars_lit(n as f32, size, None)
}
/// The same, with the light passing over them (0 to 1 is from the first to past the last).
/// (drawn at 14 and 40, with 2 and 8 between: `assets/stars`)
pub fn stars_lit(n: f32, size: f32, light: Option<f32>) -> AnyElement {
    let (at, gap) = if size > 20. { (40, 8.) } else { (14, 2.) };
    let (s, gap) = (size, gap * size / at as f32);
    let w = 5. * s + 4. * gap;
    let star = |what: &str| img(SharedString::from(format!("stars/{what}-{at}.svg"))).size(px(s)).flex_none();
    let row = |what: &'static str| div().absolute().top_0().left_0().w(px(w)).h(px(s)).flex().gap(px(gap)).children((0..5).map(move |_| star(what)));
    // how far along the row the score reaches
    let v = (n / 2.).clamp(0., 5.);
    let reach = v.floor() * (s + gap) + v.fract() * s;
    div()
        .relative()
        .flex_none()
        .w(px(w))
        .h(px(s))
        .when(v < 5., |d| d.child(row("off")).child(div().absolute().top_0().left_0().w(px(reach)).h(px(s)).overflow_hidden().child(row("on"))))
        .when(v >= 5., |d| d.child(img(SharedString::from(format!("stars/perfect-{at}.svg"))).absolute().top_0().left_0().w(px(w)).h(px(s))))
        .children(light.filter(|k| *k > 0.01 && *k < 0.99 && v > 0.).map(|k| {
            let band = s * 0.8;
            let x = (reach + band) * k - band;
            let (a, b) = (x.max(0.), (x + band).min(reach));
            div().absolute().top_0().left(px(a)).w(px((b - a).max(0.))).h(px(s)).overflow_hidden().opacity(0.85).child(row("white").left(px(-a)))
        }))
        .into_any_element()
}

/// What a friend said about a title: its poster with their face on its corner, and their words beside it.
pub struct Said {
    pub key: String,
    pub who: String,
    pub name: String,
    /// in place of their name (on their own page: the title's)
    pub title: Option<String>,
    pub pic: Option<String>,
    pub rating: Option<i64>,
    pub words: Option<String>,
    /// said without words: "watched it", "added it to a list"
    pub did: String,
}

pub fn said(m: &Meta, s: Said) -> AnyElement {
    const PW: f32 = 112.;
    const FACE: f32 = 40.;
    let key: SharedString = s.key.clone().into();
    let h = PW * 1.5;
    let pic = poster_url(m).map(|u| crate::net::fit(&sized(&u, "w342"), PW));
    let (up, down) = spring::feel(&key);
    let l = spring::cl(up - down);
    let mm = m.clone();
    // only stars: they go on the poster, beside the face. Nothing to write next to it
    let bare = s.rating.filter(|_| s.words.is_none());
    let over = bare.map_or(vec![], |r| {
        vec![
            div().absolute().left_0().bottom_0().w_full().h(px(62.)).bg(linear_gradient(180., linear_color_stop(theme::black(0.), 0.), linear_color_stop(theme::black(0.82), 1.))).into_any_element(),
            div().absolute().left(px(7.)).bottom(px(9.)).child(stars_lit(r as f32, 14., Some(l))).into_any_element(),
        ]
    });
    let (who, long) = (s.who.clone(), s.words.as_ref().map_or(0, |w| w.chars().count()));
    let size = if long < 28 { 19. } else if long < 70 { 17. } else { 15.5 };
    div()
        .relative()
        .flex_none()
        .w(px(if bare.is_some() { PW + FACE * 0.48 + 4. } else { 270. }))
        .h(px(h + 14.))
        .child(face(&key, m, PW, h, pic, over, true, move |_, _, cx| Nav::detail(&mm, cx)))
        // their face, sitting on the poster's corner (cut out of it by a ring of the page's black)
        .child(
            div()
                .id(SharedString::from(format!("{key}-who")))
                .absolute()
                .left(px(PW - FACE * 0.52))
                .top(px(h - FACE * 0.72))
                .size(px(FACE + 8.))
                .rounded_full()
                .bg(gpui::black())
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    if !who.is_empty() && !crate::ui::rows::dragged() {
                        Nav::go(crate::Route::Member(who.clone()), cx)
                    }
                })
                .when(bare.is_some(), |d| d.tooltip(crate::ui::tip(&s.name)))
                .child(bits::avatar(s.pic.as_deref(), &s.name, FACE)),
        )
        .when(bare.is_none(), |d| d.child(
            div()
                .absolute()
                .left(px(PW + 16.))
                .top(px(4.))
                .right(px(4.))
                .flex()
                .flex_col()
                .child(div().truncate().text_size(px(14.)).line_height(px(18.)).font_weight(FontWeight::SEMIBOLD).child(s.title.clone().unwrap_or(s.name.clone())))
                .children(s.rating.map(|r| div().mt(px(5.)).child(stars(r, 12.))))
                .child(match s.words {
                    Some(w) => div()
                        .mt(px(8.))
                        .when(!crate::playback::is_rtl(&w), |d| d.font_family(theme::quote()).italic())
                        .text_size(px(size))
                        .line_height(px(size * 1.32))
                        .line_clamp(if size > 18. { 3 } else { 4 }).text_ellipsis()
                        .text_color(theme::white(0.94))
                        .child(crate::ui::emoji::text(&w, size)),
                    None => div().mt(px(6.)).text_size(px(13.5)).line_height(px(18.)).text_color(theme::label2()).line_clamp(3).text_ellipsis().child(s.did),
                }),
        ))
        .into_any_element()
}

/// Someone did something in Guess the Scene worth telling: a new high score in Endless (and the crown,
/// if they took it), or all of Today's Five at the first blink. The number is the picture.
pub struct Win {
    pub key: String,
    pub who: String,
    pub name: String,
    pub pic: Option<String>,
    pub score: i64,
    pub endless: bool,
    /// "stole", "took", "kept"
    pub crown: Option<String>,
}

pub fn win(s: Win) -> AnyElement {
    let key: SharedString = s.key.clone().into();
    let (up, down) = spring::feel(&key);
    let l = spring::cl(up - down);
    let who = s.who.clone();
    let crown = s.crown.as_deref();
    let after = match (s.endless, crown) {
        (true, Some("stole")) => "and stole the crown in Endless",
        (true, Some("took")) => "and took the crown in Endless",
        (true, Some(_)) => "and kept the crown in Endless",
        (true, None) => "in Endless",
        _ => "All five scenes, first blink",
    };
    let d = div()
        .id(key.clone())
        .relative()
        .flex_none()
        .w(px(330.))
        .h(px(168.))
        .cursor_pointer()
        .on_click(|_, _, cx| {
            if !crate::ui::rows::dragged() {
                Nav::go(crate::Route::Scenes, cx)
            }
        })
        .child(bits::still(&key, 18.))
        .child(
            div()
                .relative()
                .size_full()
                .px(px(20.))
                .py(px(17.))
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .id(SharedString::from(format!("{key}-who")))
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    if !who.is_empty() && !crate::ui::rows::dragged() {
                                        Nav::go(crate::Route::Member(who.clone()), cx)
                                    }
                                })
                                .child(bits::avatar(s.pic.as_deref(), &s.name, 30.)),
                        )
                        .child(div().flex_1().min_w_0().truncate().text_size(px(15.)).line_height(px(20.)).font_weight(FontWeight::SEMIBOLD).child(format!("{} got a {}", s.name, if s.endless { "new high score!" } else { "perfect Daily 5!" }))),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .flex()
                        .items_start()
                        .child(div().text_size(px(60.)).line_height(px(60.)).font_weight(FontWeight::EXTRA_BOLD).child(crate::ui::commas(s.score)))
                        // the crown, tipped over the end of the number
                        .when(crown.is_some(), |d| d.child(div().relative().w(px(0.)).h(px(60.)).child(img("stars/crown-46.svg").absolute().left(px(-9.)).top(px(-19.)).size(px(46.))))),
                )
                .child(
                    div()
                        .mt(px(5.))
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .when(!s.endless, |d| d.child(stars_lit(10., 14., Some(l))))
                        .child(div().text_size(px(14.)).line_height(px(19.)).font_weight(FontWeight::MEDIUM).text_color(theme::white(0.62)).child(after)),
                ),
        );
    spring::hot(d, &key).into_any_element()
}

/// One line of the activity feed, as its card (None: nothing to show for it).
pub fn told(key: String, a: &serde_json::Value, m: &Meta, did: String) -> Option<AnyElement> {
    let name = a["name"].as_str().unwrap_or("Someone").to_string();
    let (who, pic) = (a["who"].as_str().unwrap_or("").to_string(), a["avatar"].as_str().map(String::from));
    if a["kind"] == "game" || m.id == "game" {
        return Some(win(Win { key, who, name, pic, score: a["score"].as_i64()?, endless: a["mode"] == "endless", crown: a["crown"].as_str().map(String::from) }));
    }
    if m.id.is_empty() {
        return None;
    }
    Some(said(
        m,
        Said {
            key,
            who,
            name,
            title: None,
            pic,
            rating: a["rating"].as_i64().filter(|r| *r > 0),
            words: a["text"].as_str().map(str::trim).filter(|x| !x.is_empty()).map(|t| crate::playback::own_words(t, 32)),
            did,
        },
    ))
}

/// What's worth telling from the feed: everything but games, and of those only the last real win (a new
/// high score in Endless, or a perfect Daily 5).
pub fn news(feed: Vec<serde_json::Value>) -> Vec<serde_json::Value> {
    let mut one = false;
    feed.into_iter()
        .filter(|a| {
            if a["kind"] != "game" && a["title"]["id"] != "game" {
                return true;
            }
            let win = a["mode"] == "endless" || a["score"].as_i64().unwrap_or(0) >= 5000;
            let first = win && !one;
            one |= win;
            first
        })
        .collect()
}

/// A collection as a poster: its picture, its name at the foot, and it opens all of it.
pub fn collection(key: impl Into<SharedString>, m: &Meta, on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut App) + 'static) -> AnyElement {
    let key = key.into();
    let pic = m.poster.clone().map(|u| crate::net::fit(&u, W));
    let name = m.name.clone();
    face(
        &key,
        m,
        W,
        W * 1.5,
        pic,
        vec![
            div().absolute().left_0().bottom_0().w_full().h(px(110.)).bg(linear_gradient(180., linear_color_stop(theme::black(0.), 0.), linear_color_stop(theme::black(0.85), 1.))).into_any_element(),
            div()
                .absolute()
                .left(px(8.))
                .right(px(8.))
                .bottom(px(13.))
                .flex()
                .flex_col()
                .items_center()
                .child(div().text_size(px(16.)).line_height(px(20.)).font_weight(FontWeight::BOLD).text_center().child(name))
                .child(div().text_size(px(12.)).font_weight(FontWeight::MEDIUM).text_color(theme::label2()).child("Collection"))
                .into_any_element(),
        ],
        false,
        on_click,
    )
    .into_any_element()
}
