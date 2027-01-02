// No console window behind the app on Windows (release builds).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod bar;
mod shelves;
mod assets;
mod host;
mod net;
mod parties;
mod pip;
mod playback;
mod theatre;
mod together;
mod update;
mod theme;
mod mini;
mod jump;
mod tile;
mod packaged;
mod uninstall;
mod media;
mod notify;
mod pad;
mod timer;
mod ui;
mod views;
mod seen;
mod season;
mod tour;
mod trial;
mod devices;
mod voice;
#[cfg(target_os = "macos")]
mod macapp;

thread_local! {
    static FPS_ON: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static FRAMES: std::cell::RefCell<std::collections::VecDeque<std::time::Instant>> = std::cell::RefCell::new(std::collections::VecDeque::new());
}

static ON_PLAYER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// couch's window to the front (restored if minimised). Call it only when
/// nothing is mid-update: Windows messages the window synchronously.
fn bring_to_front() {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE};
        let h = windows::Win32::Foundation::HWND(mini::main_hwnd() as *mut _);
        if h.0.is_null() {
            return;
        }
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let _ = SetForegroundWindow(h);
    }
}

// the intro's frames (and how long each shows), decoded off the main thread at launch
thread_local! {
    /// when the film went to the corner (the mini bar slides up from then)
    static MINI_AT: std::cell::RefCell<Option<std::time::Instant>> = const { std::cell::RefCell::new(None) };
}

static INTRO: std::sync::OnceLock<Vec<(std::sync::Arc<gpui::RenderImage>, f32)>> = std::sync::OnceLock::new();

/// the loading couch (the old app's wobble), for the player
static WOBBLE: std::sync::OnceLock<Vec<(std::sync::Arc<gpui::RenderImage>, f32)>> = std::sync::OnceLock::new();

fn frames_of(path: &str) -> Vec<(std::sync::Arc<gpui::RenderImage>, f32)> {
    use image::AnimationDecoder;
    let Some(b) = assets::bytes(path) else { return vec![] };
    let Ok(mut d) = image::codecs::webp::WebPDecoder::new(std::io::Cursor::new(b)) else { return vec![] };
    let _ = d.set_background_color(image::Rgba([0, 0, 0, 0]));
    let mut out = vec![];
    for f in d.into_frames().flatten() {
        let (n, dn) = f.delay().numer_denom_ms();
        let secs = (n as f32 / dn.max(1) as f32 / 1000.).max(0.016);
        let mut f = f;
        for px in f.buffer_mut().chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        out.push((std::sync::Arc::new(gpui::RenderImage::new(vec![f])), secs));
    }
    out
}

fn decode_intro() {
    std::thread::spawn(|| {
        let out = frames_of("brand/intro.webp");
        if !out.is_empty() {
            let _ = INTRO.set(out);
        }
        let j = frames_of("brand/nav-jiggle.webp");
        if !j.is_empty() {
            let _ = JIGGLE.set(j);
        }
        let w = frames_of("brand/couch-wobble.webp");
        if !w.is_empty() {
            let _ = WOBBLE.set(w);
        }
    });
}

/// the couch mark's jiggle (hovering it), on a loop: the frame `t` seconds in
pub fn couch_jiggle_frame(t: f32) -> Option<std::sync::Arc<gpui::RenderImage>> {
    frame_at(JIGGLE.get()?, t)
}

/// the intro's couch turning, on a loop (the trailer waits with it)
pub fn couch_spin_frame(t: f32) -> Option<std::sync::Arc<gpui::RenderImage>> {
    let fr = INTRO.get()?;
    // a short rest on the last frame each turn
    let total: f32 = fr.iter().map(|x| x.1).sum::<f32>() + 0.5;
    frame_at(fr, t % total)
}

fn frame_at(fr: &[(std::sync::Arc<gpui::RenderImage>, f32)], t: f32) -> Option<std::sync::Arc<gpui::RenderImage>> {
    let total: f32 = fr.iter().map(|x| x.1).sum();
    if total <= 0. {
        return None;
    }
    let t = t % total;
    let mut acc = 0.;
    fr.iter().find(|x| {
        acc += x.1;
        acc > t
    })
    .or(fr.last())
    .map(|x| x.0.clone())
}

static JIGGLE: std::sync::OnceLock<Vec<(std::sync::Arc<gpui::RenderImage>, f32)>> = std::sync::OnceLock::new();

/// The loading couch, on a loop: the frame for this moment (None while it decodes).
pub fn couch_loading_frame() -> Option<std::sync::Arc<gpui::RenderImage>> {
    static T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let fr = WOBBLE.get()?;
    let total: f32 = fr.iter().map(|x| x.1).sum();
    if total <= 0. {
        return None;
    }
    let t = T0.get_or_init(std::time::Instant::now).elapsed().as_secs_f32() % total;
    let mut acc = 0.;
    fr.iter().find(|x| {
        acc += x.1;
        acc > t
    })
    .or(fr.last())
    .map(|x| x.0.clone())
}

/// The intro over the whole window: nothing under it can be pressed.
fn nothing_under(d: gpui::Div) -> gpui::AnyElement {
    d.id("intro")
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .occlude()
        .on_mouse_move(|_, _, cx| cx.stop_propagation())
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(gpui::MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_mouse_up(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_up(gpui::MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
        .on_key_down(|_, _, cx| cx.stop_propagation())
        .on_key_up(|_, _, cx| cx.stop_propagation())
        .into_any_element()
}

/// The intro's sound (a warm swell that lands with the couch, air rushing round you into the app, a deep tail). Off with "intro sound" in settings.
fn play_intro_sound(file: &'static str) {
    if !couch::state::get().core.db.get::<bool>("gpui_intro_sound").unwrap_or(true) {
        return;
    }
    #[cfg(not(target_os = "windows"))]
    let _ = file;
    #[cfg(target_os = "windows")]
    if let Some(b) = assets::bytes(file) {
        use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
        unsafe {
            let _ = PlaySoundW(windows::core::PCWSTR(b.as_ptr() as *const u16), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
        }
    }
}

use api::Meta;
use futures::StreamExt;
use gpui::{
    Focusable, div, prelude::*, px, size, App, Bounds, Context, Entity, FontWeight, Global, Image, ImageFormat, SharedString,
    TitlebarOptions, WeakEntity, Window, WindowBackgroundAppearance, WindowBounds, WindowControlArea, WindowOptions,
};
use crate::ui::img;
use serde_json::json;
use std::sync::Arc;
use ui::icon;

#[derive(Clone, PartialEq)]
pub enum Route {
    Home,
    Shows,
    Movies,
    Lists,
    Calendar,
    Couch,
    Search,
    Detail(Meta),
    Player,
    Settings,
    SignIn,
    Person(String, Option<u64>),
    Member(String),
    Studio(u64, String),
    Catalog(views::catalog::Spec),
    Vibe,
    Following,
    Scenes,
    Live,
    Clips,
    /// the midnite
    Cinema,
    /// who you are here, and the way to everything of yours
    Me,
    /// a collection: "holiday", "anime", "hot", or someone's list ("list/<id>")
    Set(String),
    /// your friends: add, answer, manage
    Friends,
    /// Pick Together: the start of it, or one that's going
    Pick(Option<String>),
}

/// Getting around from anywhere: `Nav::detail(&meta, cx)`.
/// TV mode made the window full screen (so leaving it puts it back)
static TV_MADE_FS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub struct Nav(WeakEntity<Root>);
impl Global for Nav {}

impl Nav {
    fn root(cx: &App) -> Option<Entity<Root>> {
        cx.try_global::<Nav>().and_then(|n| n.0.upgrade())
    }
    /// your picture changed (None = back to Discord's): the top bar and the sidebar show it at once
    pub fn my_avatar(url: Option<String>, cx: &mut App) {
        cx.defer(move |cx| {
            let Some(r) = Self::root(cx) else { return };
            r.update(cx, |r, cx| {
                let discord: serde_json::Value = couch::state::get().core.db.get("couch_user").unwrap_or_default();
                r.me["avatar"] = match &url { Some(u) => serde_json::json!(u), None => discord["avatar"].clone() };
                cx.notify();
            });
        });
    }
    // Everything here changes Root, so it happens just after whatever is
    // running now (which may be Root's own handler or render): never "Root is
    // already being updated".
    /// your library changed on another device (or on Simkl): Home and your lists take it in
    pub fn library_moved(cx: &mut App) {
        views::detail::library_changed();
        if let Some(r) = Self::root(cx) {
            r.update(cx, |r, cx| {
                r.home.update(cx, |h, cx| h.reload_cw(cx));
                if let Some(l) = r.library.clone().filter(|_| r.route == Route::Lists) {
                    l.update(cx, |_, cx| views::library::Library::load(cx));
                }
                cx.notify();
            });
        }
        cx.refresh_windows();
    }
    pub fn go(route: Route, cx: &mut App) {
        cx.defer(move |cx| Self::go_now(route, cx));
    }
    fn go_now(route: Route, cx: &mut App) {
        ui::card::let_go();
        let v = crate::ui::video::get(cx);
        v.update(cx, |v, cx| v.stop_prefix("trailer:", cx));
        // leaving Live TV: the channel stops
        if route != Route::Live {
            v.update(cx, |v, cx| v.stop_prefix("live:", cx));
        }
        if route != Route::Clips {
            v.update(cx, |v, cx| v.stop_prefix("clips:", cx));
        }
        if let Some(r) = Self::root(cx) {
            r.update(cx, |r, cx| {
                if r.route != route {
                    r.closing = false;
                    r.cats = false;
                    if let Route::Detail(m) = &route {
                        // (a fresh page for it, unless it's one you're already further in from)
                        if !r.back.iter().chain([&r.route]).any(|b| matches!(b, Route::Detail(x) if x.id == m.id)) {
                            r.details.retain(|d| d.0 != m.id);
                        }
                        ui::zoom::begin(m);
                    }
                    r.back.push(r.route.clone());
                    // walking out of the cinema any other way shuts it too
                    if r.route == Route::Cinema {
                        if let Some(c) = &r.cinema {
                            c.update(cx, |c, cx| c.leave(cx));
                        }
                    }
                    r.route = route;
                    if r.route == Route::Cinema {
                        let c = r.cinema.get_or_insert_with(|| cx.new(views::cinema::CinemaPage::new)).clone();
                        c.update(cx, |c, cx| c.enter(cx));
                    }
                    r.turned = Some((std::time::Instant::now(), false));
                    // the billboard / preview clip belongs to the page we left
                    let v = ui::video::get(cx);
                    let owner = v.read(cx).owner.clone();
                    v.update(cx, |v, cx| v.stop(&owner, cx));
                    // back home: continue watching shows where you just stopped
                    if r.route == Route::Home {
                        r.home.update(cx, |h, cx| h.reload_cw(cx));
                    }
                    // lists are fresh every visit
                    if r.route == Route::Lists {
                        if let Some(l) = &r.library {
                            l.update(cx, |_, cx| views::library::Library::load(cx));
                        }
                    }
                    if r.route == Route::Scenes {
                        if let Some(s) = &r.scenes {
                            s.update(cx, |s, cx| s.load(cx));
                        }
                    }
                    if r.route == Route::Following {
                        if let Some(f) = &r.following {
                            f.update(cx, |_, cx| views::following::Following::load(cx));
                        }
                    }
                }
                cx.notify();
            });
        }
    }
    pub fn back(cx: &mut App) {
        cx.defer(|cx| {
            let Some(r) = Self::root(cx) else { return };
            // a trailer's filling the window: out of that first
            if views::detail::theater_on() {
                views::detail::leave_theater();
                cx.refresh_windows();
                return;
            }
            // a title's card: it goes back into its poster first, and then we're back
            let card = match &r.read(cx).route {
                Route::Detail(m) if ui::card().is_some() => Some(m.id.clone()),
                _ => None,
            };
            if let Some(id) = card {
                if !r.read(cx).closing {
                    ui::card::let_go();
                    ui::zoom::closing(&id);
                    let v = ui::video::get(cx);
                    let owner = v.read(cx).owner.clone();
                    v.update(cx, |v, cx| v.stop(&owner, cx));
                    r.update(cx, |r, cx| {
                        r.closing = true;
                        cx.notify();
                    });
                }
                return;
            }
            Self::back_now(false, cx);
        });
    }
    /// The page before this one. `landed`: a title's card has just gone back into its poster.
    fn back_now(landed: bool, cx: &mut App) {
        let Some(r) = Self::root(cx) else { return };
        let v = ui::video::get(cx);
        let owner = v.read(cx).owner.clone();
        v.update(cx, |v, cx| v.stop(&owner, cx));
        r.update(cx, |r, cx| {
            if let Route::Detail(m) = &r.route {
                ui::zoom::ended(&m.id);
                let id = m.id.clone();
                if !r.back.iter().any(|b| matches!(b, Route::Detail(x) if x.id == id)) {
                    r.details.retain(|d| d.0 != id);
                }
            }
            r.closing = false;
            r.route = r.back.pop().unwrap_or(Route::Home);
            r.turned = (!landed).then(|| (std::time::Instant::now(), true));
            // (a title you're back in is simply open)
            if matches!(r.route, Route::Detail(_)) {
                ui::spring::set(ui::zoom::KEY, 1.);
                r.turned = None;
            }
            if r.route == Route::Home {
                r.home.update(cx, |h, cx| h.reload_cw(cx));
            }
            cx.notify();
        });
    }
    /// Search, with nothing typed in it yet.
    pub fn find(cx: &mut App) {
        cx.defer(|cx| {
            let Some(r) = Self::root(cx) else { return };
            if Self::route(cx) == Some(Route::Search) {
                return;
            }
            let s = r.update(cx, |r, cx| r.search.get_or_insert_with(|| cx.new(views::search::Search::new)).clone());
            s.update(cx, |s, cx| s.fresh(cx));
            Nav::go(Route::Search, cx);
        });
    }
    /// One of the four along the top (already there: up to the top of the page).
    pub fn tab(i: usize, cx: &mut App) {
        let to = [Route::Home, Route::Clips, Route::Couch, Route::Me][i.min(3)].clone();
        if Self::route(cx) == Some(to.clone()) {
            ui::smooth::go_top();
            cx.refresh_windows();
            return;
        }
        Self::go(to, cx);
    }
    /// The same page another way (Series, Movies, all of it): Back doesn't step through them.
    pub fn swap(route: Route, cx: &mut App) {
        cx.defer(move |cx| {
            Self::go_now(route, cx);
            if let Some(r) = Self::root(cx) {
                r.update(cx, |r, _| {
                    r.back.pop();
                });
            }
        });
    }
    /// out of the cinema, back to where you were (if you're still on its page)
    pub fn leave_cinema(cx: &mut App) {
        cx.defer(|cx| {
            if Self::route(cx) == Some(Route::Cinema) {
                Self::back(cx);
            }
        });
    }
    /// where we are (for things that act differently per page)
    pub fn route(cx: &App) -> Option<Route> {
        Self::root(cx).map(|r| r.read(cx).route.clone())
    }
    /// is this title's page the one on screen?
    pub fn showing_detail(id: &str, cx: &App) -> bool {
        Self::root(cx).map_or(false, |r| matches!(&r.read(cx).route, Route::Detail(m) if m.id == id))
    }
    /// the mini player, full size again
    pub fn expand(cx: &mut App) {
        Self::go(Route::Player, cx);
    }
    /// the right-click menu for a title
    pub fn menu(m: &Meta, at: gpui::Point<gpui::Pixels>, cx: &mut App) {
        let m = m.clone();
        cx.defer(move |cx| {
            if let Some(r) = Self::root(cx) {
                let me = r.read(cx).menu.clone();
                me.update(cx, |me, cx| me.show(m, at, cx));
            }
        });
    }
    pub fn detail(m: &Meta, cx: &mut App) {
        Self::go(Route::Detail(m.clone()), cx);
    }
    /// play without a trace: nothing saved, nothing shared, for as long as this title's on
    pub fn play_private(m: &Meta, video_id: Option<String>, cx: &mut App) {
        if !views::player::may("title", None, cx) {
            return;
        }
        playback::PRIVATE_NEXT.store(true, std::sync::atomic::Ordering::Relaxed);
        playback::quick_play(m.clone(), video_id, None, cx);
        Self::toast("watching privately: nothing's saved or shared".into(), cx);
    }
    pub fn play(m: &Meta, cx: &mut App) {
        // on someone's couch, what's on is theirs to pick
        if !views::player::may("title", None, cx) {
            return;
        }
        playback::quick_play(m.clone(), None, None, cx);
    }
    pub fn play_episode(m: &Meta, video_id: String, cx: &mut App) {
        if !views::player::may("episode", None, cx) {
            return;
        }
        playback::quick_play(m.clone(), Some(video_id), None, cx);
    }
    /// is the player the page on screen?
    pub fn on_player(_cx: &App) -> bool {
        // (a flag, not a read of Root: this is asked from inside Root's own handlers)
        ON_PLAYER.load(std::sync::atomic::Ordering::Relaxed)
    }
    /// the + on a title: My List, your lists, or a new one
    pub fn add(m: &Meta, cx: &mut App) {
        let m = m.clone();
        cx.defer(move |cx| {
            if let Some(r) = Self::root(cx) {
                let a = r.read(cx).addto.clone();
                a.update(cx, |a, cx| a.open(m, cx));
            }
        });
    }
    /// open "throw a watch party" for a title
    pub fn plan_party(m: &Meta, cx: &mut App) {
        let m = m.clone();
        cx.defer(move |cx| {
            if let Some(r) = Self::root(cx) {
                let p = r.read(cx).planner.clone();
                p.update(cx, |p, cx| p.open(m, cx));
            }
        });
    }
    /// your month on the couch, as a card to share
    pub fn month(cx: &mut App) {
        cx.defer(|cx| {
            if let Some(r) = Self::root(cx) {
                let m = r.read(cx).month.clone();
                m.update(cx, |m, cx| m.show(cx));
            }
        });
    }
    /// the end of a film (or the last episode out): leave the player for
    /// "watch next"
    pub fn finale(from: Meta, cx: &mut App) {
        cx.defer(move |cx| {
            // the film keeps rolling, small in the corner (the mini player),
            // except in TV mode and picture in picture, where it stops
            let tv = Self::tv_is_on(cx) || pip::is_on();
            if tv {
                playback::get(cx).update(cx, |p, cx| p.close(cx));
            }
            if Self::route(cx) == Some(Route::Player) {
                Self::back(cx);
            }
            let from = from.clone();
            cx.defer(move |cx| {
                if let Some(r) = Self::root(cx) {
                    let f = r.read(cx).finale.clone();
                    let film = playback::get(cx).read(cx).open;
                    f.update(cx, |f, cx| f.show(from, film, cx));
                }
            });
        });
    }
    /// TV mode: couch for across the room (full screen, arrows / a controller)
    pub fn tv_on(cx: &mut App) {
        cx.defer(|cx| {
            if let Some(r) = Self::root(cx) {
                r.update(cx, |r, cx| {
                    let shows = r.shows.get_or_insert_with(|| cx.new(|cx| views::home::Home::new("series", cx))).downgrade();
                    let movies = r.movies.get_or_insert_with(|| cx.new(|cx| views::home::Home::new("movie", cx))).downgrade();
                    let homes = [Some(r.home.downgrade()), Some(shows), Some(movies)];
                    r.tv.update(cx, |t, cx| t.enter(homes, cx));
                    cx.notify();
                });
                // full screen (and back to how it was after): asked of the window
                // straight away, not from inside a draw
                if let Some(h) = cx.windows().first().copied() {
                    let _ = h.update(cx, |_, window, _| {
                        let was = window.is_fullscreen();
                        TV_MADE_FS.store(!was, std::sync::atomic::Ordering::Relaxed);
                        if !was {
                            window.toggle_fullscreen();
                        }
                    });
                }
                // the page's own clip stops; TV mode has its own
                let v = ui::video::get(cx);
                let owner = v.read(cx).owner.clone();
                v.update(cx, |v, cx| v.stop(&owner, cx));
            }
        });
    }
    pub fn tv_off(cx: &mut App) {
        cx.defer(|cx| {
            if TV_MADE_FS.swap(false, std::sync::atomic::Ordering::Relaxed) {
                if let Some(h) = cx.windows().first().copied() {
                    let _ = h.update(cx, |_, window, _| {
                        if window.is_fullscreen() {
                            window.toggle_fullscreen();
                        }
                    });
                }
            }
            if let Some(r) = Self::root(cx) {
                r.update(cx, |r, cx| {
                    r.tv.update(cx, |t, cx| t.leave(cx));
                    cx.notify();
                });
            }
        });
    }
    pub fn tv_is_on(cx: &App) -> bool {
        Self::root(cx).map_or(false, |r| r.read(cx).tv.read(cx).on)
    }
    /// your year on the couch
    pub fn wrapped(cx: &mut App) {
        cx.defer(|cx| {
            if let Some(r) = Self::root(cx) {
                let w = r.read(cx).wrapped.clone();
                w.update(cx, |w, cx| w.show(cx));
            }
        });
    }
    pub fn toast(msg: String, cx: &mut App) {
        let msg = ui::cap(&msg);
        Self::note(None, &msg, None, cx);
    }
    /// A note at the foot of the window: a title's poster, a few words, and (with a title) a way to put it on
    /// one of your lists.
    pub fn note(pic: Option<String>, words: &str, list: Option<Meta>, cx: &mut App) {
        // (what the engine says starts small: a note starts with a capital)
        let mut c = words.chars();
        let words = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
        cx.defer(move |cx| {
            let Some(r) = Self::root(cx) else { return };
            r.update(cx, |r, cx| {
                r.note_n += 1;
                let n = r.note_n;
                let long = 2.6 + words.chars().count() as f32 * 0.028;
                r.toast = Some(Note { pic, words, list, gone: false });
                cx.notify();
                cx.spawn(async move |this, cx| {
                    crate::timer::after(std::time::Duration::from_secs_f32(long.min(6.))).await;
                    let _ = this.update(cx, |r, cx| {
                        if r.note_n == n {
                            if let Some(t) = r.toast.as_mut() {
                                t.gone = true;
                            }
                            cx.notify();
                        }
                    });
                })
                .detach();
            });
        });
    }
}

struct Note {
    pic: Option<String>,
    words: String,
    list: Option<Meta>,
    gone: bool,
}

pub struct Root {
    route: Route,
    back: Vec<Route>,
    home: Entity<views::home::Home>,
    shows: Option<Entity<views::home::Home>>,
    movies: Option<Entity<views::home::Home>>,
    toast: Option<Note>,
    note_n: u64,
    #[allow(dead_code)]
    mark: Arc<Image>,
    /// the pointer on the couch mark up top (it jiggles)
    mark_hover: Option<std::time::Instant>,
    /// at Christmas a bauble hangs there: when it's next drawn
    dangles: Option<std::time::Instant>,
    player: Entity<views::player::PlayerView>,
    /// the titles that are open, one in another (the one you see is the last)
    details: Vec<(String, Entity<views::detail::Detail>)>,
    /// the title's card is on its way back into its poster
    closing: bool,
    me_page: Option<Entity<views::me::Me>>,
    sets: Option<Entity<views::sets::Sets>>,
    bell: Entity<bar::Bell>,
    /// the genres are open under their chip
    cats: bool,
    search: Option<Entity<views::search::Search>>,
    library: Option<Entity<views::library::Library>>,
    calendar: Option<Entity<views::calendar::Calendar>>,
    couch: Option<Entity<views::couch::Couch>>,
    settings: Option<Entity<views::settings::Settings>>,
    signin: Option<Entity<views::signin::SignIn>>,
    /// not (or no longer) allowed on the couch: the server said so
    locked: bool,
    person: Option<Entity<views::person::Person>>,
    member: Option<Entity<views::member::Member>>,
    studio: Option<Entity<views::studio::Studio>>,
    catalog: Option<Entity<views::catalog::Catalog>>,
    vibe: Option<Entity<views::vibe::Vibe>>,
    following: Option<Entity<views::following::Following>>,
    pick: Option<Entity<views::pick::Pick>>,
    pick_gen: usize,
    scenes: Option<Entity<views::scenes::Scenes>>,
    live: Option<Entity<views::live::Live>>,
    clips: Option<Entity<views::clips::Clips>>,
    invite: Entity<views::invite::Invite>,
    pub planner: Entity<views::planner::Planner>,
    pub wrapped: Entity<views::wrapped::Wrapped>,
    pub finale: Entity<views::finale::Finale>,
    pub cinema: Option<Entity<views::cinema::CinemaPage>>,
    pub tv: Entity<views::tv::Tv>,
    pub month: Entity<views::month::Month>,
    pub addto: Entity<views::addto::AddTo>,
    pub menu: Entity<views::menu::Menu>,
    me: serde_json::Value,
    focus: gpui::FocusHandle,
    last_size: gpui::Size<gpui::Pixels>,
    /// the launch intro: when it started (None once it's done)
    splash: Option<std::time::Instant>,
    /// at Christmas couch comes out of a box instead
    gift: Option<season::Gift>,
    /// the first-time tour's step (None: not showing)
    tour: Option<usize>,
    /// when the intro's animation started playing
    intro_play: Option<std::time::Instant>,
    /// when the page last changed, and whether that was a step back (pages ease in)
    turned: Option<(std::time::Instant, bool)>,
}

impl Root {
    /// The page a title's card sits over: the last one that isn't a title. (None: it opened from somewhere
    /// that can't sit behind it, like the player: then it's a page of its own.)
    fn under(&self) -> Option<Route> {
        match self.back.iter().rev().find(|r| !matches!(r, Route::Detail(_))) {
            None => Some(Route::Home),
            Some(Route::Player | Route::Cinema | Route::SignIn | Route::Live) => None,
            Some(r) => Some(r.clone()),
        }
    }
    /// the page the bar belongs to
    fn under_route(&self) -> Route {
        match &self.route {
            Route::Detail(_) => self.under().unwrap_or(Route::Home),
            r => r.clone(),
        }
    }
    fn detail_of(&mut self, m: &Meta, cx: &mut Context<Self>) -> Entity<views::detail::Detail> {
        if let Some(d) = self.details.iter().find(|d| d.0 == m.id) {
            return d.1.clone();
        }
        let d = cx.new(|cx| views::detail::Detail::new(m.clone(), cx));
        self.details.push((m.id.clone(), d.clone()));
        if self.details.len() > 8 {
            self.details.remove(0);
        }
        d
    }
}

impl Root {
    /// keys: space play/pause, arrows seek/volume, f full screen, esc back
    fn key_up(&mut self, e: &gpui::KeyUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        // typing in a box (chat, search, a review): its keys are just letters
        // V let go: done talking (wherever the focus went meanwhile)
        if e.keystroke.key == "v" {
            voice::talk(false);
            return;
        }
        if e.keystroke.key != "space" || self.route != Route::Player || !self.focus.is_focused(window) {
            return;
        }
        // held: that was 2×, now over; a tap: play / pause
        if !views::player::hold_end(cx) {
            let pb = playback::get(cx);
            let paused = pb.read(cx).state.paused;
            if views::player::may(if paused { "play" } else { "pause" }, None, cx) {
                pb.read(cx).cmd("pause", json!({ "value": !paused }));
            }
        }
    }

    /// An invitation is up over the page (never over a film, or signing in).
    fn invited(&self, cx: &App) -> bool {
        self.invite.read(cx).open() && !matches!(self.route, Route::Player | Route::Cinema | Route::SignIn)
    }

    /// a controller button (see pad.rs), by where you are
    fn pad(&mut self, k: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.finale.read(cx).open {
            let f = self.finale.clone();
            match k {
                "right" | "next" => f.update(cx, |f, cx| f.step(1, cx)),
                "left" | "prev" => f.update(cx, |f, cx| f.step(-1, cx)),
                "enter" | "play" => f.update(cx, |f, cx| f.play(cx)),
                "escape" => f.update(cx, |f, cx| f.close(cx)),
                _ => {}
            }
            return;
        }
        if k == "escape" && (self.menu.read(cx).open.is_some() || self.addto.read(cx).meta.is_some()) {
            self.menu.update(cx, |m, cx| m.close(cx));
            self.addto.update(cx, |a, cx| {
                a.meta = None;
                cx.notify();
            });
            return;
        }
        // the cinema reads the controller itself (both sticks); only its own menu is ours
        if self.route == Route::Cinema {
            if let Some(c) = self.cinema.clone() {
                c.update(cx, |c, cx| c.pad(k, cx));
            }
            return;
        }
        if self.route == Route::Player {
            let pb = playback::get(cx);
            let (paused, pos) = (pb.read(cx).state.paused, pb.read(cx).state.pos);
            let seek = match k {
                "left" => Some(-10.),
                "right" => Some(10.),
                "prev" => Some(-30.),
                "next" => Some(30.),
                _ => None,
            };
            if let Some(d) = seek {
                views::player::kick(if d < 0. { "pl-back10" } else { "pl-fwd10" });
                if views::player::may("seek", Some((pos + d).max(0.)), cx) {
                    pb.read(cx).cmd("seek", json!({ "to": d, "relative": true }));
                }
            } else if matches!(k, "enter" | "play") {
                if views::player::may(if paused { "play" } else { "pause" }, None, cx) {
                    pb.read(cx).cmd("pause", json!({ "value": !paused }));
                }
            } else if k == "escape" {
                if self.tv.read(cx).on {
                    pb.update(cx, |p, cx| p.close(cx));
                }
                cx.defer(|cx| Nav::back(cx));
            }
            self.player.update(cx, |v, cx| v.poke(cx));
            return;
        }
        if self.tv.read(cx).on {
            let t = self.tv.clone();
            t.update(cx, |t, cx| t.press(k, cx));
            return;
        }
        let _ = window;
        match k {
            // Start, outside TV mode: into it
            "play" => Nav::tv_on(cx),
            "escape" => cx.defer(|cx| Nav::back(cx)),
            _ => {}
        }
    }

    fn key(&mut self, e: &gpui::KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = e.keystroke.key.as_str();
        // typing in a box (the couch chat, search, a review): no shortcuts,
        // except Esc to get out of it
        if !self.focus.is_focused(window) {
            // Esc just leaves the box (not the page or the film); on Search and the Smart Bar the box is the page
            if k == "escape" {
                window.focus(&self.focus, cx);
                cx.notify();
                if matches!(self.route, Route::Search | Route::Vibe) {
                    cx.defer(|cx| Nav::back(cx));
                }
            }
            return;
        }
        // ctrl+shift+f: a frame-rate meter in the corner (how smooth is it here?)
        if k == "t" && e.keystroke.modifiers.control && e.keystroke.modifiers.shift {
            if self.tv.read(cx).on {
                Nav::tv_off(cx);
            } else {
                Nav::tv_on(cx);
            }
            return;
        }
        if k == "f" && e.keystroke.modifiers.control && e.keystroke.modifiers.shift {
            FPS_ON.with(|f| f.set(!f.get()));
            cx.notify();
            return;
        }
        // esc closes a menu or sheet first
        if k == "escape" && (self.cats || self.bell.read(cx).open) {
            self.cats = false;
            self.bell.update(cx, |b, _| b.open = false);
            cx.notify();
            return;
        }
        if k == "escape" && self.menu.read(cx).open.is_some() {
            self.menu.update(cx, |m, cx| m.close(cx));
            return;
        }
        if k == "escape" && self.invited(cx) {
            self.invite.update(cx, |i, cx| i.later(cx));
            return;
        }
        if k == "escape" && self.planner.read(cx).meta.is_some() {
            self.planner.update(cx, |p, cx| {
                p.meta = None;
                cx.notify();
            });
            return;
        }
        if k == "escape" && self.addto.read(cx).meta.is_some() {
            self.addto.update(cx, |a, cx| {
                a.meta = None;
                cx.notify();
            });
            return;
        }
        if self.month.read(cx).open {
            self.month.update(cx, |m, cx| match k {
                "escape" => m.shut(cx),
                "left" => m.shift(-1, cx),
                "right" => m.shift(1, cx),
                _ => {}
            });
            return;
        }
        if self.finale.read(cx).open {
            let f = self.finale.clone();
            match k {
                "right" => f.update(cx, |f, cx| f.step(1, cx)),
                "left" => f.update(cx, |f, cx| f.step(-1, cx)),
                "enter" => f.update(cx, |f, cx| f.play(cx)),
                "escape" => f.update(cx, |f, cx| f.close(cx)),
                _ => {}
            }
            return;
        }
        if self.wrapped.read(cx).open {
            let w = self.wrapped.clone();
            match k {
                "right" | "space" => w.update(cx, |w, cx| w.step(1, cx)),
                "left" => w.update(cx, |w, cx| w.step(-1, cx)),
                "escape" => w.update(cx, |w, cx| {
                    w.open = false;
                    cx.notify();
                }),
                _ => {}
            }
            return;
        }
        if self.tv.read(cx).on && self.route != Route::Player {
            let t = self.tv.clone();
            t.update(cx, |t, cx| t.press(k, cx));
            return;
        }
        if self.route == Route::Cinema {
            if k == "f11" || (k == "enter" && e.keystroke.modifiers.alt) {
                window.toggle_fullscreen();
            } else if let Some(c) = self.cinema.clone() {
                let (k, held) = (k.to_string(), e.is_held);
                let typed = e.keystroke.key_char.clone().filter(|_| !e.keystroke.modifiers.control && !e.keystroke.modifiers.alt);
                // V, held: talk to whoever's near
                if k == "v" && c.read(cx).talks() {
                    if !held && voice::on_couch() {
                        voice::talk(true);
                    }
                    return;
                }
                c.update(cx, |c, cx| {
                    if let Some(t) = typed {
                        c.typed(&t);
                    }
                    c.key(&k, held, cx)
                });
            }
            return;
        }
        // Guess the Scene: 1 to 4 pick, space shows more
        if self.route == Route::Scenes && !e.is_held && self.scenes.clone().map_or(false, |s| s.update(cx, |s, cx| s.key(k, cx))) {
            return;
        }
        if self.route == Route::Player {
            let pb = playback::get(cx);
            // the same rules as the buttons (on someone's couch: theirs to do)
            let (paused, pos) = (pb.read(cx).state.paused, pb.read(cx).state.pos);
            let step = match k {
                "left" => Some(-5.),
                "j" => Some(-views::player::jump()),
                "right" => Some(5.),
                "l" => Some(views::player::jump()),
                _ => None,
            };
            // C: cut out a moment
            if k == "c" && !e.is_held && !e.keystroke.modifiers.control && !e.keystroke.modifiers.platform {
                self.player.update(cx, |p, cx| p.clip(cx));
                return;
            }
            // N: the player in numbers. ?: its keys
            let help = k == "?" || (k == "/" && e.keystroke.modifiers.shift) || e.keystroke.key_char.as_deref() == Some("?");
            if (k == "n" || help) && !e.keystroke.modifiers.control && !e.keystroke.modifiers.platform {
                if !e.is_held {
                    views::numbers::toggle(help, cx);
                }
                return;
            }
            // V, held: the walkie-talkie (on a couch with friends)
            if k == "v" {
                if !e.is_held && voice::on_couch() {
                    voice::talk(true);
                }
                return;
            }
            // space: a tap plays / pauses, held it's 2× until let go (decided on release)
            if k == "space" {
                if !e.is_held {
                    views::player::hold_begin(cx);
                }
                return;
            }
            if matches!(k, "k") {
                if views::player::may(if paused { "play" } else { "pause" }, None, cx) {
                    pb.read(cx).cmd("pause", json!({ "value": !paused }));
                }
                return;
            }
            if let Some(d) = step {
                views::player::kick(if d < 0. { "pl-back10" } else { "pl-fwd10" });
                if views::player::may("seek", Some((pos + d).max(0.)), cx) {
                    pb.read(cx).cmd("seek", json!({ "to": d, "relative": true }));
                }
                return;
            }
            let p = pb.read(cx);
            match k {
                "up" => p.cmd("volume", json!({ "value": (p.state.volume + 5.).min(130.) })),
                "down" => p.cmd("volume", json!({ "value": (p.state.volume - 5.).max(0.) })),
                "m" => {
                    views::player::kick("pl-mute");
                    p.cmd("mute", json!({}))
                }
                "f" => {
                    views::player::kick("pl-full");
                    window.toggle_fullscreen()
                }
                "p" | "i" => pip::toggle_in(window, cx),
                "escape" => {
                    if pip::is_on() {
                        pip::toggle(cx);
                    } else if window.is_fullscreen() && !self.tv.read(cx).on {
                        window.toggle_fullscreen();
                    } else {
                        // TV mode: the film stops (no corner picture across the room)
                        if self.tv.read(cx).on {
                            pb.update(cx, |p, cx| p.close(cx));
                        }
                        // (Nav updates Root: after this key press, not inside it)
                        cx.defer(|cx| Nav::back(cx));
                    }
                }
                _ => {}
            }
            self.player.update(cx, |v, cx| v.poke(cx));
            return;
        }
        // "/" (or ctrl F): search. 1 to 4: the places along the top
        let mods = e.keystroke.modifiers;
        if (k == "/" && !mods.modified()) || (matches!(k, "f" | "k") && mods.secondary() && !mods.shift && !mods.alt) {
            Nav::find(cx);
            return;
        }
        if let (Some(i), false, false) = (["1", "2", "3", "4"].iter().position(|n| *n == k), mods.modified(), matches!(self.route, Route::SignIn)) {
            cx.defer(move |cx| Nav::tab(i, cx));
            return;
        }
        // backspace while typing (a review, a search) is just backspace
        if k == "escape" || (k == "backspace" && matches!(self.route, Route::Detail(_)) && self.focus.is_focused(window)) {
            cx.defer(|cx| Nav::back(cx));
        }
    }
}

impl Root {
    /// The launch intro, like the webview's: the midnite sign holds, redraws
    /// itself into the couch, holds, and fades into home.
    fn intro(&mut self, window: &mut Window) -> Option<gpui::AnyElement> {
        // a short beat on the first frame (longer only while the animation is
        // still being decoded), the animation, a blink on the last frame, then
        // it rushes at you: zoom blur and fade
        const HOLD: f32 = 0.35;
        const END: f32 = 0.15;
        const FADE: f32 = 0.7;
        let start = self.splash?;
        if let Some(g) = &mut self.gift {
            let now = g.view(window, || play_intro_sound("brand/gift.wav"));
            if now.is_none() {
                self.splash = None;
                self.gift = None;
            }
            return now.map(|n| nothing_under(div().child(n)));
        }
        let t = start.elapsed().as_secs_f32();
        let frames = INTRO.get();
        // the sound leads; the couch holds its first frame a beat longer so the
        // drawing lands with the sound's landing
        const LEAD: f32 = 0.4;
        thread_local! {
            static SOUNDED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }
        if !SOUNDED.with(|x| x.get()) && t >= HOLD && (frames.is_some() || t > 3.) {
            SOUNDED.with(|x| x.set(true));
            play_intro_sound("brand/intro.wav");
        }
        if self.intro_play.is_none() && t >= HOLD + LEAD && (frames.is_some() || t > 3.) {
            self.intro_play = Some(std::time::Instant::now());
        }
        let play: f32 = frames.map_or(0., |f| f.iter().map(|x| x.1).sum());
        let p = self.intro_play.map(|a| a.elapsed().as_secs_f32());
        if p.map_or(false, |p| p > play + END + FADE) {
            self.splash = None;
            self.intro_play = None;
            return None;
        }
        window.request_animation_frame();
        let first = || img("brand/intro-first.png").size_full().object_fit(gpui::ObjectFit::Contain).into_any_element();
        // the last frame, already decoded (a path image here can stall the zoom while it loads)
        let last_r = frames.and_then(|f| f.last()).map(|x| x.0.clone());
        let last = || match last_r.clone() {
            Some(r) => img(gpui::ImageSource::Render(r)).size_full().object_fit(gpui::ObjectFit::Contain).into_any_element(),
            None => img("brand/intro-last.png").size_full().object_fit(gpui::ObjectFit::Contain).into_any_element(),
        };
        let (pic, fade) = match (p, frames) {
            (None, _) => (first(), 0.),
            (Some(p), Some(fr)) if p < play => {
                let mut acc = 0.;
                let f = fr.iter().find(|x| {
                    acc += x.1;
                    acc > p
                });
                let f = f.or(fr.last()).map(|x| x.0.clone());
                (f.map(|r| img(gpui::ImageSource::Render(r)).size_full().object_fit(gpui::ObjectFit::Contain).into_any_element()).unwrap_or_else(first), 0.)
            }
            (Some(p), _) => (last(), ((p - play - END) / FADE).clamp(0., 1.)),
        };
        let (w, h) = (240., 216.);
        // ease in, then away: slow to start so the first frames of the zoom don't jump
        let e = if fade < 0.5 { 4. * fade * fade * fade } else { 1. - (-2. * fade + 2.).powi(3) / 2. };
        let mut stage = div().relative().w(px(w)).h(px(h));
        if fade > 0. {
            // zoom blur: a few copies of the last frame, each further forward and fainter
            for k in (0..4).rev() {
                let s = 1. + e * (0.6 + k as f32 * 0.22);
                let a = ((1. - e) * if k == 0 { 1. } else { 0.38 / k as f32 }).clamp(0., 1.);
                stage = stage.child(
                    div()
                        .absolute()
                        .left(px(w * (1. - s) / 2.))
                        .top(px(h * (1. - s) / 2.))
                        .w(px(w * s))
                        .h(px(h * s))
                        .opacity(a)
                        .child(last()),
                );
            }
        } else {
            stage = stage.child(pic);
        }
        // black, fading out as the couch zooms away
        Some(nothing_under(div().bg(theme::black((1. - e * 1.05).clamp(0., 1.))).flex().items_center().justify_center().child(stage)))
    }

    /// over the mini picture: what's playing, play/pause, full size, stop
    fn mini_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pb = playback::get(cx);
        let p = pb.read(cx);
        let st = p.state.clone();
        let title = p.meta.as_ref().map(|m| m.name.clone()).unwrap_or_default();
        let logo = p.meta.as_ref().and_then(|m| m.logo.clone()).map(|u| crate::net::logo(&api::sized(&u, "w500"), 200.));
        let label = p.full.as_ref().and_then(|f| {
            let v = playback::ordered(f).into_iter().find(|v| v["id"].as_str() == Some(p.video_id.as_str()))?;
            Some(format!("S{}:E{}", v["season"].as_i64()?, v["episode"].as_i64().or(v["number"].as_i64())?))
        });
        let line = [label.unwrap_or_default(), p.episode_title.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        let paused = st.paused;
        let frac = if st.duration > 0. { (st.pos / st.duration).clamp(0., 1.) as f32 } else { 0. };
        let times = if st.duration > 0. { format!("{} / {}", views::player::clock(st.pos), views::player::clock(st.duration)) } else { String::new() };
        // slides up into place when the film goes to the corner
        let a = MINI_AT.with(|m| {
            let on_since = *m.borrow();
            match on_since {
                Some(t) => {
                    let x = (t.elapsed().as_secs_f32() / 0.45).min(1.);
                    if x < 1. {
                        window.request_animation_frame();
                    }
                    1. - (1. - x).powi(4)
                }
                None => {
                    *m.borrow_mut() = Some(std::time::Instant::now());
                    window.request_animation_frame();
                    0.
                }
            }
        });
        let b = |id: &'static str, ic: gpui::Svg, size: f32| {
            div()
                .id(id)
                .size(px(size))
                .flex_none()
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(theme::white(0.14)))
                .active(|s| s.bg(theme::white(0.22)))
                .child(ic)
        };
        let (p1, p3, p4, p5) = (pb.clone(), pb.clone(), pb.clone(), pb.clone());
        let seek = move |pb: &Entity<playback::Playback>, by: f64, cx: &mut App| {
            let st = pb.read(cx).state.clone();
            let to = (st.pos + by).clamp(0., st.duration.max(0.));
            if views::player::may("seek", Some(to), cx) {
                pb.read(cx).cmd("seek", json!({ "to": to }));
            }
        };
        let left_edge = f32::from(window.viewport_size().width) - mini::M - mini::W;
        let t0 = MINI_AT.with(|m| m.borrow().map_or(0., |t| t.elapsed().as_secs_f32()));
        if !paused && views::player::bar_moves(views::player::bar_style()) {
            window.request_animation_frame();
        }
        div()
            .absolute()
            .right(px(mini::M))
            // under the picture (the picture sits above it, see mini::BAR)
            .bottom(px(mini::MB - (1. - a) * 16.))
            // right under the picture, one piece with it: the progress line is the seam
            .h(px(mini::BAR))
            .opacity(a)
            .w(px(mini::W))
            .overflow_hidden()
            // clicks on it stay on it (nothing behind it gets them)
            .id("mini-card")
            .occlude()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(gpui::MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
            // no background of its own: the bottom of the picture, blurred, carries on under it
            .bg(theme::black(0.9))
            .shadow(vec![gpui::BoxShadow { color: theme::black(0.55), offset: gpui::point(px(0.), px(14.)), blur_radius: px(36.), spread_radius: px(0.), inset: false }])
            .children({
                let (now, prev, at) = views::player::MINI_BG.lock().clone();
                let f = at.map_or(1., |t| (t.elapsed().as_secs_f32() / 0.8).min(1.));
                if f < 1. {
                    window.request_animation_frame();
                }
                let layer = |im: std::sync::Arc<gpui::Image>, o: f32| crate::ui::img(im).absolute().top_0().left_0().size_full().object_fit(gpui::ObjectFit::Cover).opacity(o).into_any_element();
                prev.filter(|_| f < 1.).map(|p| layer(p, 1. - f)).into_iter().chain(now.map(|n| layer(n, f)))
            })
            // the same glass as the player's bar: grain on it, a touch of shade for the words
            .child(crate::ui::img("ui/grain.png").absolute().top_0().left_0().size_full().object_fit(gpui::ObjectFit::Cover).opacity(0.07))
            .child(div().absolute().top_0().left_0().size_full().bg(gpui::linear_gradient(180., gpui::linear_color_stop(theme::black(0.12), 0.), gpui::linear_color_stop(theme::black(0.34), 1.))))
            .flex()
            .flex_col()
            .child(
                // the progress first, edge to edge along the picture's bottom: a
                // click anywhere on it jumps there
                div()
                    .id("mini-track")
                    .h(px(14.))
                    .flex()
                    .items_start()
                    .cursor_pointer()
                    .on_mouse_down(gpui::MouseButton::Left, move |e, _, cx| {
                        let x = (f32::from(e.position.x) - left_edge) / mini::W;
                        let d = p5.read(cx).state.duration;
                        if d > 0. {
                            let to = x.clamp(0., 1.) as f64 * d;
                            if views::player::may("seek", Some(to), cx) {
                                p5.read(cx).cmd("seek", json!({ "to": to }));
                            }
                        }
                    })
                    .child(
                        div().w_full().h(px(4.)).bg(theme::white(0.16)).child(
                            div().relative().h_full().rounded_r_full().overflow_hidden().w(px(mini::W * frac)).child({
                                // the colours of the film's logo, like the big player's bar
                                let [c1, c2] = views::player::play_tint().unwrap_or([theme::text().into(), theme::text().into()]);
                                views::player::bar_fill(views::player::bar_style(), c1, c2, t0)
                            }),
                        ),
                    ),
            )
            .child(
                // what's on (left), the controls (middle), the time (right)
                div()
                    .flex_1()
                    .px(px(14.))
                    .pb(px(6.))
                    .flex()
                    .items_center()
                    .child(
                        div().w(px(120.)).min_w_0().flex().flex_col().children(match logo {
                            Some(u) => {
                                let t = title.clone();
                                Some(img(u).h(px(20.)).max_w(px(120.)).object_fit(gpui::ObjectFit::Contain).with_fallback(move || div().text_size(px(13.)).font_weight(FontWeight::BOLD).line_clamp(1).child(t.clone()).into_any_element()).into_any_element())
                            }
                            None => Some(div().text_size(px(13.)).font_weight(FontWeight::BOLD).line_clamp(1).text_ellipsis().child(title.clone()).into_any_element()),
                        }).children((!line.is_empty()).then(|| div().text_size(px(11.)).text_color(theme::label3()).line_clamp(1).text_ellipsis().child(line))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(6.))
                            .child(b("mini-b10", ui::icon("replay10", 18.), 32.).on_click(move |_, _, cx| seek(&p3, -10., cx)))
                            .child(
                                div()
                                    .id("mini-play")
                                    .size(px(34.))
                                    .rounded_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .bg(theme::text())
                                    .hover(|s| s.opacity(0.88))
                                    .active(|s| s.opacity(0.75))
                                    .child(if paused { ui::icon_fill("play", 15.) } else { ui::icon_fill("pause", 15.) }.text_color(gpui::rgb(0x000000)))
                                    .on_click(move |_, _, cx| {
                                        let paused = p1.read(cx).state.paused;
                                        if views::player::may(if paused { "play" } else { "pause" }, None, cx) {
                                            p1.read(cx).cmd("pause", json!({ "value": !paused }));
                                        }
                                    }),
                            )
                            .child(b("mini-f10", ui::icon("forward10", 18.), 32.).on_click(move |_, _, cx| seek(&p4, 10., cx))),
                    )
                    .child(div().w(px(120.)).flex().justify_end().text_size(px(11.5)).text_color(theme::label3()).child(times)),
            )
    }

    /// Not on the couch (no couch role in the midnite server): nothing else works.
    fn lock_screen(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        // couch is invite-only: where this account is with the owner
        let me: serde_json::Value = couch::state::get().core.db.get("couch_user").unwrap_or_default();
        let st = me["access"].as_str().unwrap_or("none").to_string();
        let can_ask = st == "none" || st == "revoked";
        let (title, words) = match st.as_str() {
            "pending" => ("You've asked", "You'll be let in soon. couch opens up by itself."),
            "denied" => ("Not this time", "Your ask wasn't accepted."),
            "revoked" => ("Your access ended", "You can ask to come back in."),
            _ => ("couch is invite-only", "Ask to come in, and couch opens once you're let in."),
        };
        let btn = |id: &'static str, label: &'static str, strong: bool| {
            div()
                .id(id)
                .px(px(20.))
                .h(px(44.))
                .flex()
                .items_center()
                .rounded(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .when(strong, |d| d.bg(theme::text()).text_color(gpui::rgb(0x000000)))
                .when(!strong, |d| d.bg(theme::white(0.1)).hover(|s| s.bg(theme::white(0.16))))
                .child(label)
        };
        div()
            .id("locked")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .bg(gpui::rgb(0x000000))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(14.))
            .child(div().absolute().top_0().left_0().w_full().h(px(40.)).window_control_area(WindowControlArea::Drag))
            .when(!cfg!(target_os = "macos"), |d| d.child(window_controls()))
            .child(img("brand/nav-mark.png").w(px(120.)).h(px(68.)).object_fit(gpui::ObjectFit::Contain).opacity(0.6))
            .child(div().text_size(px(30.)).font_weight(FontWeight::BOLD).child(title))
            .child(div().max_w(px(460.)).text_center().text_size(px(15.)).line_height(px(22.)).text_color(theme::label2()).child(words))
            .child(
                div()
                    .mt(px(10.))
                    .flex()
                    .gap(px(10.))
                    .when(can_ask, |d| {
                        d.child(btn("lock-ask", if st == "revoked" { "Ask Again" } else { "Ask to Come In" }, true).on_click(cx.listener(|_, _, _, cx| {
                            cx.spawn(async move |this, cx| {
                                let r = api::call::<String>("access_ask", json!({ "note": "" })).await;
                                let _ = this.update(cx, |_, cx| {
                                    match r {
                                        Ok(st) if st == "ok" => {}
                                        Ok(_) => Nav::toast("asked. you'll be let in soon".into(), cx),
                                        Err(e) => Nav::toast(e.to_string().into(), cx),
                                    }
                                    cx.notify();
                                });
                            })
                            .detach();
                        })))
                    })
                    .child(btn("lock-again", "Check Again", !can_ask).on_click(cx.listener(|_, _, _, cx| {
                        cx.spawn(async move |this, cx| {
                            let m = api::call::<String>("access_state", json!({})).await.unwrap_or_default();
                            let _ = this.update(cx, |r, cx| {
                                if m == "member" {
                                    r.locked = false;
                                } else {
                                    Nav::toast("not yet".into(), cx);
                                }
                                cx.notify();
                            });
                        })
                        .detach();
                    })))
                    .child(btn("lock-other", "Use Another Account", false).on_click(cx.listener(|r, _, _, cx| {
                        r.locked = false;
                        cx.spawn(async move |_, cx| {
                            let _ = api::call::<serde_json::Value>("sign_out", json!({})).await;
                            let _ = cx.update(|cx| Nav::go(Route::SignIn, cx));
                        })
                        .detach();
                        cx.notify();
                    }))),
            )
    }

    /// people asking to join my couch; my own ask while it waits
    fn together_cards(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = together::get(cx);
        let asks = t.read(cx).asks_now(cx);
        if !asks.is_empty() {
            // the time-left line runs down; the card goes when it's out
            window.request_animation_frame();
        }
        let tr = t.read(cx);
        let card = || {
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .p(px(12.))
                .pl(px(14.))
                .rounded(px(18.))
                .bg(gpui::rgba(0x1c1c1ff2))
        };
        let mut col = div().absolute().top(px(70.)).right(px(theme::GUTTER)).flex().flex_col().gap(px(10.)).w(px(420.));
        for (i, a) in asks.iter().enumerate() {
            let name = a["fromName"].as_str().unwrap_or("someone").to_string();
            let (a1, a2) = (a.clone(), a.clone());
            let (t1, t2) = (t.clone(), t.clone());
            let left = tr.ask_left(a["id"].as_str().unwrap_or(""));
            col = col.child(
                card()
                    .relative()
                    .overflow_hidden()
                    .child(div().absolute().left_0().bottom_0().h(px(3.)).w(gpui::relative(left)).bg(theme::text()))
                    .child(div().size(px(36.)).rounded(px(10.)).bg(theme::neon()).flex().items_center().justify_center().font_weight(FontWeight::BOLD).child(name.chars().next().unwrap_or('?').to_uppercase().to_string()))
                    .child(div().flex_1().flex().flex_col().child(div().font_weight(FontWeight::SEMIBOLD).child(name.clone())).child(div().text_size(px(13.)).text_color(theme::label2()).child("Wants to join your couch")))
                    .child(
                        div()
                            .id(SharedString::from(format!("deny-{i}")))
                            .size(px(34.))
                            .rounded_full()
                            .bg(theme::white(0.1))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .on_click(move |_, _, cx| {
                                // "not now": the card goes; no answer is sent, it just runs out
                                let id = a1["id"].as_str().unwrap_or("").to_string();
                                t1.update(cx, |t, cx| t.hide_ask(&id, cx))
                            })
                            .child(icon("close", 16.)),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("allow-{i}")))
                            .px(px(14.))
                            .h(px(36.))
                            .rounded_full()
                            .bg(theme::text())
                            .text_color(gpui::rgb(0x000000))
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .cursor_pointer()
                            .on_click(move |_, _, cx| t2.update(cx, |t, cx| t.answer(a2.clone(), true, cx)))
                            .child(icon("couch", 18.).text_color(gpui::rgb(0x000000)))
                            .child("Let them in"),
                    ),
            );
        }
        if let Some((_, _, name)) = &tr.asking {
            let t3 = t.clone();
            col = col.child(
                card()
                    .child(div().flex_1().text_size(px(15.)).child(format!("Waiting for {name} to let you in…")))
                    .child(
                        div()
                            .id("ask-cancel")
                            .px(px(14.))
                            .h(px(34.))
                            .rounded_full()
                            .bg(theme::white(0.12))
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .on_click(move |_, _, cx| t3.update(cx, |t, cx| t.cancel_ask(cx)))
                            .child("Cancel"),
                    ),
            );
        }
        col
    }
}

/// minimize / maximize / close, drawn by couch (the title bar is ours)
fn window_controls() -> impl IntoElement {
    let btn = |id: &'static str, glyph: &'static str, area: WindowControlArea, danger: bool| {
        div()
            .id(id)
            // on top of the top bar's drag area: Windows must see the button, not the drag
            .occlude()
            .w(px(46.))
            .h(px(34.))
            .flex()
            .items_center()
            .justify_center()
            .text_color(theme::label2())
            .text_size(px(14.))
            .hover(move |s| if danger { s.bg(gpui::rgb(0xc42b1c)).text_color(theme::text()) } else { s.bg(theme::white(0.1)).text_color(theme::text()) })
            .window_control_area(area)
            .child(glyph)
    };
    div()
        .absolute()
        .top_0()
        .right_0()
        .flex()
        .child(btn("win-min", "─", WindowControlArea::Min, false))
        .child(btn("win-max", "▢", WindowControlArea::Max, false))
        .child(btn("win-close", "✕", WindowControlArea::Close, true))
}

impl Root {
    /// Any page but a title's. `under`: it's behind a title's card (it doesn't take the keyboard).
    fn page_of(&mut self, route: &Route, under: bool, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        match route {
            Route::Home => self.home.clone().into_any_element(),
            Route::Player => self.player.clone().into_any_element(),
            Route::Cinema => self.cinema.get_or_insert_with(|| cx.new(views::cinema::CinemaPage::new)).clone().into_any_element(),
            Route::Calendar => self.calendar.get_or_insert_with(|| cx.new(views::calendar::Calendar::new)).clone().into_any_element(),
            Route::Couch | Route::Friends => {
                let c = self.couch.get_or_insert_with(|| cx.new(views::couch::Couch::new)).clone();
                let friends = *route == Route::Friends;
                c.update(cx, |c, _| c.friends_open = friends);
                c.into_any_element()
            }
            Route::Settings => self.settings.get_or_insert_with(|| cx.new(views::settings::Settings::new)).clone().into_any_element(),
            Route::SignIn => self.signin.get_or_insert_with(|| cx.new(views::signin::SignIn::new)).clone().into_any_element(),
            Route::Person(name, id) => {
                let key = format!("{name}{id:?}");
                if self.person.as_ref().map_or(true, |p| p.read(cx).key != key) {
                    let (n, i) = (name.clone(), *id);
                    self.person = Some(cx.new(|cx| views::person::Person::new(n, i, cx)));
                }
                self.person.clone().unwrap().into_any_element()
            }
            Route::Member(id) => {
                if self.member.as_ref().map_or(true, |m| &m.read(cx).id != id) {
                    let i = id.clone();
                    self.member = Some(cx.new(|cx| views::member::Member::new(i, cx)));
                }
                self.member.clone().unwrap().into_any_element()
            }
            Route::Vibe => {
                let v = self.vibe.get_or_insert_with(|| cx.new(views::vibe::Vibe::new)).clone();
                let f = v.read(cx).input.read(cx).focus_handle(cx);
                if !under && !f.contains_focused(window, cx) {
                    window.focus(&f, cx);
                }
                v.into_any_element()
            }
            Route::Catalog(spec) => {
                if self.catalog.as_ref().map_or(true, |c| &c.read(cx).spec != spec) {
                    let sp = spec.clone();
                    self.catalog = Some(cx.new(|cx| views::catalog::Catalog::new(sp, cx)));
                }
                self.catalog.clone().unwrap().into_any_element()
            }
            Route::Studio(id, name) => {
                if self.studio.as_ref().map_or(true, |s| s.read(cx).id != *id) {
                    let (i, n) = (*id, name.clone());
                    self.studio = Some(cx.new(|cx| views::studio::Studio::new(i, n, cx)));
                }
                self.studio.clone().unwrap().into_any_element()
            }
            Route::Scenes => self.scenes.get_or_insert_with(|| cx.new(views::scenes::Scenes::new)).clone().into_any_element(),
            Route::Live => self.live.get_or_insert_with(|| cx.new(views::live::Live::new)).clone().into_any_element(),
            Route::Clips => self.clips.get_or_insert_with(|| cx.new(views::clips::Clips::new)).clone().into_any_element(),
            Route::Pick(id) => {
                // (the start of one is always fresh: what's going on has moved since)
                if self.pick.as_ref().map_or(true, |p| &p.read(cx).id != id) || views::pick::asked() || (id.is_none() && self.pick_gen != self.back.len()) {
                    self.pick_gen = self.back.len();
                    let id = id.clone();
                    self.pick = Some(cx.new(|cx| views::pick::Pick::new(id, cx)));
                }
                let p = self.pick.clone().unwrap();
                let f = p.read(cx).focus_handle(cx);
                if !under && !f.contains_focused(window, cx) {
                    window.focus(&f, cx);
                }
                p.into_any_element()
            }
            Route::Following => {
                // always fresh: you may have followed someone since
                let f = self.following.get_or_insert_with(|| cx.new(views::following::Following::new)).clone();
                f.into_any_element()
            }
            Route::Lists => self.library.get_or_insert_with(|| cx.new(views::library::Library::new)).clone().into_any_element(),
            Route::Search => {
                let s = self.search.get_or_insert_with(|| cx.new(views::search::Search::new)).clone();
                let f = s.read(cx).input.read(cx).focus_handle(cx);
                if !under && !f.contains_focused(window, cx) {
                    window.focus(&f, cx);
                }
                s.into_any_element()
            }
            Route::Shows => self.shows.get_or_insert_with(|| cx.new(|cx| views::home::Home::new("series", cx))).clone().into_any_element(),
            Route::Movies => self.movies.get_or_insert_with(|| cx.new(|cx| views::home::Home::new("movie", cx))).clone().into_any_element(),
            Route::Me => self.me_page.get_or_insert_with(|| cx.new(views::me::Me::new)).clone().into_any_element(),
            Route::Set(k) => {
                if self.sets.as_ref().map_or(true, |s| &s.read(cx).key != k) {
                    let k = k.clone();
                    self.sets = Some(cx.new(|cx| views::sets::Sets::new(k, cx)));
                }
                self.sets.clone().unwrap().into_any_element()
            }
            Route::Detail(m) => self.detail_of(&m.clone(), cx).into_any_element(),
        }
    }

    /// A title as a card over the page you came from: it opens out of its poster and goes back into it, on
    /// one spring. Nothing here waits for an animation: turn it round half way and it just turns round.
    fn title_card(&mut self, m: &Meta, under: Route, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        use ui::spring::{cl, lerp, snap};
        let vs = window.viewport_size();
        let (ww, wh) = (f32::from(vs.width), f32::from(vs.height));
        // where it ends up; a trailer opens it out to the whole window
        let th = cl(ui::spring::to("theater", if views::detail::theater_on() { 1. } else { 0. }, 0.55, 1.));
        ui::set_theater(th);
        let w0 = (ww - 96.).min(1160.);
        let full = (lerp((ww - w0) / 2., 0., th), lerp(44., 0., th), lerp(w0, ww, th));
        let full_h = wh - full.1;
        ui::set_card(Some(full));
        // the trailer has the whole window: nothing else is drawn. (On Windows it plays in a window under this
        // one and shows through a gap: anything solid behind the title would cover it.)
        if th > 0.999 && views::detail::theater_on() {
            return div()
                .size_full()
                .relative()
                .child(self.detail_of(m, cx))
                .child(div().absolute().top_0().left_0().w_full().h(px(24.)).window_control_area(WindowControlArea::Drag))
                .when(!cfg!(target_os = "macos"), |d| d.child(window_controls()))
                .into_any_element();
        }
        let k = if self.closing { ui::spring::to(ui::zoom::KEY, 0., 0.4, 0.9) } else { ui::spring::to(ui::zoom::KEY, 1., 0.46, 0.84) };
        let c = cl(k);
        if self.closing && k <= 0.012 {
            cx.defer(|cx| Nav::back_now(true, cx));
        }
        let f = ui::zoom::flight(&m.id).unwrap_or_default();
        let (fx, fy, fw, fh, plain) = match f.from {
            Some(b) => (f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height), false),
            // (no poster to come out of: up from a touch smaller)
            None => (full.0 + full.2 * 0.03, full.1 + 46., full.2 * 0.94, full_h * 0.94, true),
        };
        let (x, y) = (snap(lerp(fx, full.0, k)), snap(lerp(fy, full.1, k)));
        let w = snap(lerp(fw, full.2, k).max(20.));
        let h = if k > 1. { wh - y } else { lerp(fh, full_h, k).max(20.) };
        // (its picture can't be cut to a round corner once it's scrolled half away: the corner straightens)
        let (r_top, r_foot) = (lerp(f.radius, ui::card_corner(), c), lerp(f.radius, 0., c));
        let landed = k > 0.999 && !self.closing && ui::spring::resting(ui::zoom::KEY);
        // the picture, from the poster's to the title's own (the page draws its own once it's landed)
        let art_h = lerp(h, views::detail::art_height(full.2, wh, th), cl(c * 1.05));
        let art = (!landed).then(|| {
            let scrolled = self.closing && ui::smooth::scrolled() > 30.;
            div()
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .h(px(art_h))
                .overflow_hidden()
                .rounded_t(px(r_top))
                .when(scrolled, |d| d.opacity(cl((1. - c) * 5.)))
                .children(ui::zoom::layers(&f, m, None, c, r_top, r_foot, window, cx))
                .child(div().absolute().size_full().opacity(c * (1. - th)).children(ui::hero::foot_shade(art_h)))
        });
        // one title inside another: the one before stays where it is until this one covers it
        let before = match self.back.last() {
            Some(Route::Detail(b)) if !landed => {
                let b = b.clone();
                Some(self.detail_of(&b, cx))
            }
            _ => None,
        };
        let nested = matches!(self.back.last(), Some(Route::Detail(_)));
        let page = self.page_of(&under, true, window, cx);
        let bar = self.nav_bar(window, cx);
        let detail = self.detail_of(m, cx);
        let dim = if nested { 1. } else { c };
        div()
            .size_full()
            .relative()
            .child(div().absolute().inset_0().child(page))
            .child(bar)
            .child(
                div()
                    .id("card-shade")
                    .absolute()
                    .inset_0()
                    .bg(theme::black(0.72 * dim))
                    .occlude()
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| Nav::back(cx)),
            )
            .children(before.map(|d| div().absolute().left(px(full.0)).top(px(full.1)).w(px(full.2)).h(px(full_h)).rounded_t(px(20.)).overflow_hidden().bg(theme::bg()).child(d)
                .child(div().absolute().top(px(16.)).right(px(16.)).child(ui::bits::round("card-x-under", "i-x", 40., Some(ui::bits::Look::Glass))))))
            .child(
                div()
                    .id("card")
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px(w))
                    .h(px(h))
                    .rounded_t(px(r_top))
                    .rounded_b(px(r_foot))
                    .overflow_hidden()
                    .when(plain, |d| d.opacity(cl(c * 1.8)))
                    .bg(theme::bg())
                    .shadow(vec![gpui::BoxShadow { color: theme::black(0.7 * c), offset: gpui::point(px(0.), px(26.)), blur_radius: px(80.), spread_radius: px(0.), inset: false }])
                    .occlude()
                    .children(art)
                    .child(div().absolute().top_0().left(px((w - full.2) / 2.)).w(px(full.2)).h(px(full_h)).child(detail))
                    // its own close, top right
                    .when(c > 0.67 && th < 0.5, |d| {
                        d.child(
                            div()
                                .absolute()
                                .top(px(16.))
                                .right(px(16.))
                                .opacity(cl(c * 3. - 2.) * (1. - th * 2.))
                                .child(ui::bits::round("card-x", "i-x", 40., Some(ui::bits::Look::Glass)).on_click(|_, _, cx| Nav::back(cx))),
                        )
                    }),
            )
            // the window still moves and closes from the top
            .child(div().absolute().top_0().left_0().w_full().h(px(40. * (1. - th))).window_control_area(WindowControlArea::Drag))
            .when(!cfg!(target_os = "macos"), |d| d.child(window_controls()))
            .into_any_element()
    }
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        notify::IN_FRONT.store(window.is_window_active(), std::sync::atomic::Ordering::Relaxed);
        ui::video::begin_frame();
        ui::pictures::frame(window, cx);
        let fps = FPS_ON.with(|f| f.get()).then(|| {
            // frames drawn in the last second (while it's on, it keeps drawing)
            window.request_animation_frame();
            FRAMES.with(|fr| {
                let mut fr = fr.borrow_mut();
                let now = std::time::Instant::now();
                fr.push_back(now);
                while fr.front().map_or(false, |t| now.duration_since(*t).as_secs_f32() > 1.) {
                    fr.pop_front();
                }
                fr.len()
            })
        });
        ON_PLAYER.store(self.route == Route::Player, std::sync::atomic::Ordering::Relaxed);
        // full screen is for the film: leaving the player (back, or to the corner)
        // brings the window back, with its buttons
        if self.route != Route::Player && self.route != Route::Cinema && window.is_fullscreen() && !pip::is_on() {
            // (once: Windows takes a moment to report it changed)
            thread_local! {
                static LEFT: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
            }
            if LEFT.with(|l| l.get()).map_or(true, |t| t.elapsed().as_millis() > 1500) {
                LEFT.with(|l| l.set(Some(std::time::Instant::now())));
                window.toggle_fullscreen();
            }
        }
        let scope = match self.route {
            Route::Home => "all",
            Route::Shows => "series",
            Route::Movies => "movie",
            _ => "",
        };
        cx.defer(move |cx| ui::video::set_home_scope(scope, cx));
        ui::set_scale(window.scale_factor(), f32::from(window.viewport_size().width));
        // nothing has the keyboard (the box that had it is gone): couch takes it,
        // so Esc and the other keys keep working
        if window.focused(cx).is_none() {
            window.focus(&self.focus, cx);
        }
        // mpv's window follows ours (resize, full screen, DPI)
        let size = window.viewport_size();
        if size != self.last_size {
            self.last_size = size;
            let s = window.scale_factor();
            cx.defer(move |_| mini::fit(s));
        }
        // sheets and menus over the page keep the wheel for themselves
        ui::smooth::set_overlay(self.finale.read(cx).open || self.menu.read(cx).open.is_some() || self.addto.read(cx).meta.is_some() || self.wrapped.read(cx).open || self.planner.read(cx).meta.is_some() || self.invited(cx));
        // the film keeps playing in the corner while you browse
        let want_mini = playback::get(cx).read(cx).open && self.route != Route::Player && self.route != Route::Cinema && !pip::is_on();
        if want_mini != mini::is_on() {
            // Windows calls (they message the window) wait until this update is done
            let s = window.scale_factor();
            cx.defer(move |_| mini::set(want_mini, s));
        }
        // a Mac: the film's view goes full window, to the corner, or away
        #[cfg(target_os = "macos")]
        {
            let open = playback::get(cx).read(cx).open;
            let vs = window.viewport_size();
            mini::mac_sync(open && (self.route == Route::Player || want_mini), want_mini, f32::from(vs.width), f32::from(vs.height));
        }
        // (the cinema is seen through this window, like a film)
        let playing = matches!(self.route, Route::Player | Route::Cinema);
        let tv_on = self.tv.read(cx).on;
        if playing {
            cx.defer(|_| mini::place_clip(None));
        } else {
            // the film in the corner: no bar, so no bar glass on it
            views::player::glass_off(cx);
            views::player::ambient_off(cx);
        }
        // "watch next" and TV mode cover the whole page: it isn't drawn under
        // them (it would also cover the hole their trailers show through)
        // the launch intro: nothing drawn under it until it starts fading
        // (Home's first draw, with all its pictures, stalled the animation)
        let intro_cover = self.splash.is_some() && if let Some(g) = &self.gift {
            !g.lets_through()
        } else {
            let play: f32 = INTRO.get().map_or(0., |f| f.iter().map(|x| x.1).sum());
            self.intro_play.map_or(true, |a| a.elapsed().as_secs_f32() < play + 0.15)
        };
        let covered = self.finale.read(cx).open || (tv_on && !playing) || intro_cover;
        // a title sits over the page you came from, as a card
        let title = match &self.route {
            Route::Detail(m) if !covered && f32::from(window.viewport_size().width) >= 860. => self.under().map(|u| (m.clone(), u)),
            _ => None,
        };
        let as_card = title.is_some();
        ui::zoom::showing(match &self.route {
            Route::Detail(m) => std::iter::once(m.id.clone()).chain(self.back.iter().rev().map_while(|r| if let Route::Detail(m) = r { Some(m.id.clone()) } else { None })).collect(),
            _ => vec![],
        });
        // (its box doesn't keep the keyboard once you've left Search)
        if self.route != Route::Search && self.search.as_ref().is_some_and(|s| s.read(cx).input.read(cx).focus_handle(cx).contains_focused(window, cx)) {
            window.focus(&self.focus, cx);
        }
        let mut passing = false;
        let page = match title {
            Some((m, under)) => self.title_card(&m, under, window, cx),
            None => {
                ui::set_card(None);
                ui::set_theater(0.);
                if covered {
                    div().into_any_element()
                } else {
                    let r = self.route.clone();
                    // (a page of its own is simply open)
                    if matches!(r, Route::Detail(_)) {
                        ui::spring::set(ui::zoom::KEY, 1.);
                    }
                    // search comes in over the page you were on, and goes the same way
                    let f = ui::spring::cl(ui::spring::now("find").unwrap_or(0.));
                    let still = |r: &Route| matches!(r, Route::Home | Route::Shows | Route::Movies | Route::Lists | Route::Calendar | Route::Couch | Route::Friends | Route::Settings | Route::Me | Route::Set(_) | Route::Member(_) | Route::Following);
                    let under = if r == Route::Search { self.back.last().cloned().filter(|_| f < 0.995) } else { Some(r.clone()).filter(|_| f > 0.005 && self.search.is_some()) };
                    match under.filter(still) {
                        Some(u) => {
                            passing = true;
                            let opening = r == Route::Search;
                            ui::smooth::hold(Some(("search", opening)));
                            let below = self.page_of(&u, opening, window, cx);
                            let above = self.page_of(&Route::Search, !opening, window, cx);
                            div()
                                .size_full()
                                .relative()
                                .child(div().absolute().inset_0().child(below))
                                .child(div().absolute().inset_0().bg(theme::black(f)).when(opening, |d| d.occlude()))
                                .child(div().absolute().inset_0().child(above))
                                .into_any_element()
                        }
                        None => {
                            ui::smooth::hold(None);
                            self.page_of(&r, false, window, cx)
                        }
                    }
                }
            }
        };
        // a page change eases in: it fades up from a little below (from a little
        // above when going back) instead of snapping
        const TURN: f32 = 0.32;
        let (e, dy) = match self.turned {
            // a title's card: the poster is the motion, the page holds still
            Some((at, _)) if !playing && !as_card && !passing && self.route != Route::Search && at.elapsed().as_secs_f32() < TURN => {
                let t = at.elapsed().as_secs_f32() / TURN;
                let e = 1. - (1. - t).powi(3);
                window.request_animation_frame();
                (e, (1. - e) * 16.)
            }
            _ => (1., 0.),
        };
        // (always the same wrapper, so nothing inside loses its state when the ease ends)
        let page = div().absolute().left_0().right_0().top(px(dy)).h_full().opacity(e).child(page);
        let bar = (!playing && !as_card && self.route != Route::SignIn && !views::detail::theater_on() && !tv_on && !(self.route == Route::Live && views::live::full_on())).then(|| self.nav_bar(window, cx));
        let note = self.note_card();
        div()
            .size_full()
            .relative()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_key_up(cx.listener(Self::key_up))
            // the mouse's back button: back a page (from the player: the film goes to the corner)
            .on_mouse_down(gpui::MouseButton::Navigate(gpui::NavigationDirection::Back), cx.listener(|r, _, _, cx| {
                // TV mode: a step back inside it
                if r.tv.read(cx).on && r.route != Route::Player && r.menu.read(cx).open.is_none() && r.addto.read(cx).meta.is_none() && !r.finale.read(cx).open {
                    r.tv.update(cx, |t, cx| t.press("escape", cx));
                    return;
                }
                if r.wrapped.read(cx).open || r.menu.read(cx).open.is_some() || r.addto.read(cx).meta.is_some() {
                    r.wrapped.update(cx, |w, cx| {
                        w.open = false;
                        cx.notify();
                    });
                    r.menu.update(cx, |m, cx| m.close(cx));
                    r.addto.update(cx, |a, cx| {
                        a.meta = None;
                        cx.notify();
                    });
                    return;
                }
                cx.defer(|cx| Nav::back(cx));
            }))
            // the background, with a see-through spot where a GPU clip plays
            .when(!playing, |d| d.child(ui::video::paint_bg(theme::bg().into())))
            .font_family(theme::font())
            .text_color(theme::text())
            .child(page)
            .children(bar)
            .when(tv_on && !playing && self.route != Route::SignIn, |d| d.child(gpui::deferred(self.tv.clone()).with_priority(2)))
            .when(self.route == Route::SignIn, |d| d.when(!cfg!(target_os = "macos"), |d| d.child(window_controls())))
            .children(fps.map(|n| div().absolute().bottom(px(12.)).left(px(12.)).px(px(10.)).py(px(4.)).rounded(px(8.)).bg(theme::black(0.7)).text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(if n >= 130 { gpui::rgb(0x7ee08a) } else if n >= 90 { gpui::rgb(0xf4c76a) } else { gpui::rgb(0xff6b6b) }).child(format!("{n} fps"))))
            // while playing: a strip along the top moves the window (it never pauses the film)
            .when(playing && !pip::is_on(), |d| d.child(div().absolute().top_0().left_0().right(px(150.)).h(px(24.)).window_control_area(WindowControlArea::Drag)))
            // full screen with the controls tucked away: nothing but the film
            .when(playing && !pip::is_on() && !(window.is_fullscreen() && self.player.read(cx).chrome_hidden()), |d| d.when(!cfg!(target_os = "macos"), |d| d.child(window_controls())))
            .child(self.together_cards(window, cx))
            .when(!playing && self.route != Route::SignIn, |d| d.child(self.planner.clone()).child(self.invite.clone()))
            .when(self.finale.read(cx).open, |d| d.child(gpui::deferred(self.finale.clone()).with_priority(3)))
            .when(self.menu.read(cx).open.is_some(), |d| d.child(gpui::deferred(self.menu.clone()).with_priority(3)))
            .when(self.addto.read(cx).meta.is_some(), |d| d.child(gpui::deferred(self.addto.clone()).with_priority(3)))
            .when(self.wrapped.read(cx).open, |d| d.child(self.wrapped.clone()))
            .when(self.month.read(cx).open || ui::spring::now("month~open").map_or(false, |v| v > 0.01), |d| d.child(gpui::deferred(self.month.clone()).with_priority(4)))
            .when(!mini::is_on(), |d| {
                MINI_AT.with(|m| *m.borrow_mut() = None);
                d
            })
            .when(mini::is_on(), |d| d.child(gpui::deferred(self.mini_bar(window, cx)).with_priority(2)))
            // (Windows puts its own ✕ on the picture; on the Mac couch draws one over the picture's top right)
            .when(mini::is_on() && cfg!(target_os = "macos"), |d| {
                d.child(gpui::deferred(
                    div()
                        .id("mini-x")
                        .absolute()
                        .right(px(mini::M + 10.))
                        .bottom(px(mini::MB + mini::BAR + mini::H - 10. - 32.))
                        .size(px(32.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(theme::black(0.55))
                        .hover(|s| s.bg(theme::black(0.8)))
                        .cursor_pointer()
                        .occlude()
                        .child(ui::icon("close", 15.))
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                            playback::get(cx).update(cx, |p, cx| p.close(cx));
                        }),
                ).with_priority(3))
            })
            .children(if playing { None } else { update::card(cx).map(|c| gpui::deferred(c).with_priority(2)) })
            // another of your devices is playing: "playing on …" with play here
            .children(if playing || self.route == Route::SignIn { None } else { devices::bar(cx).map(|b| gpui::deferred(b).with_priority(2)) })
            // over everything, the top bar and window buttons too
            .children(self.intro(window).map(|i| gpui::deferred(i).with_priority(10)))
            .when(self.locked, |d| d.child(gpui::deferred(self.lock_screen(cx)).with_priority(9)))
            .children({
                // the first time on Home (signed in, intro over): the tour
                if self.tour.is_none() && self.splash.is_none() && self.route == Route::Home && !playing && !tour::done() {
                    self.tour = Some(0);
                }
                let vs = window.viewport_size();
                self.tour.filter(|_| self.route == Route::Home && !playing).map(|i| {
                    let me = cx.entity().downgrade();
                    gpui::deferred(tour::view(i, f32::from(vs.width), f32::from(vs.height), move |next, cx| {
                        if next.is_none() {
                            tour::finish();
                        }
                        let _ = me.update(cx, |r, cx| {
                            r.tour = next;
                            cx.notify();
                        });
                    }))
                    .with_priority(5)
                })
            })
            .children(note)
            // last: the next frame, for as long as anything's moving
            .child(ui::spring::ticker())
    }
}

impl Root {
    fn note_card(&mut self) -> Option<gpui::AnyElement> {
        use ui::spring::cl;
        let t = self.toast.as_ref()?;
        let gone = t.gone;
        if ui::spring::now("note").is_none() {
            ui::spring::set("note", 0.);
        }
        let k = if gone { ui::spring::to("note", 0., 0.3, 1.) } else { ui::spring::to("note", 1., 0.42, 0.74) };
        if gone && k <= 0.01 {
            ui::spring::set("note", 0.);
            self.toast = None;
            return None;
        }
        let list = t.list.clone();
        Some(
            gpui::deferred(
                div().absolute().bottom(px(26. - (1. - k) * 90.)).left_0().w_full().flex().justify_center().opacity(cl(k * 1.6)).child(
                    ui::bits::solid(div())
                        .id("note")
                        .occlude()
                        .min_h(px(if t.pic.is_some() { 68. } else { 50. }))
                        .max_w(px(560.))
                        .rounded(px(20.))
                        .pl(px(if t.pic.is_some() { 12. } else { 22. }))
                        .pr(px(22.))
                        .py(px(10.))
                        .flex()
                        .items_center()
                        .gap(px(14.))
                        .text_size(px(15.))
                        .line_height(px(21.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .children(t.pic.clone().map(|u| img(crate::net::fit(&api::sized(&u, "w342"), 32.)).flex_none().w(px(32.)).h(px(48.)).rounded(px(5.)).object_fit(gpui::ObjectFit::Cover)))
                        .child(div().child(t.words.clone()))
                        .children(list.map(|m| {
                            div().id("note-list").ml(px(20.)).flex_none().cursor_pointer().text_color(gpui::rgb(0x4aa3ff)).hover(|s| s.opacity(0.8)).on_click(move |_, _, cx| Nav::add(&m, cx)).child("Add to a list")
                        })),
                ),
            )
            .with_priority(5)
            .into_any_element(),
        )
    }
}

/// A page by name: "detail:series:tt123", "search", "couch", …
/// "play:series:tt…:2:5" (a notification's "watch now"): what to play
fn play_of(spec: &str) -> Option<(Meta, Option<String>)> {
    let spec = spec.trim().trim_matches('"');
    let spec = spec.strip_prefix("couch://").or(spec.strip_prefix("couch:")).unwrap_or(spec).trim_end_matches('/');
    let p: Vec<&str> = spec.split(':').collect();
    match p.as_slice() {
        ["play", "series", id, s, e] => Some((Meta { kind: "series".into(), id: (*id).into(), ..Default::default() }, Some(format!("{id}:{s}:{e}")))),
        ["play", k, id] => Some((Meta { kind: (*k).into(), id: (*id).into(), ..Default::default() }, None)),
        _ => None,
    }
}

/// "together:<friend id>:<name>" (a friend's Watch together button): ask to join them
fn together_of(spec: &str) -> Option<(String, String)> {
    let spec = spec.trim().trim_matches('"');
    let spec = spec.strip_prefix("couch://").or(spec.strip_prefix("couch:")).unwrap_or(spec).trim_end_matches('/');
    let rest = spec.strip_prefix("together:")?;
    let (id, name) = rest.split_once(':').unwrap_or((rest, "a friend"));
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None;
    }
    let name = urlencoding::decode(name).map(|n| n.into_owned()).unwrap_or_else(|_| name.to_string());
    Some((id.to_string(), name.chars().take(40).collect()))
}

/// a moment someone shared: (the title, what to play, where from). Its page has a button for it.
static MOMENT: parking_lot::Mutex<Option<(String, String, f64)>> = parking_lot::Mutex::new(None);
pub fn moment(id: &str) -> Option<(String, f64)> {
    MOMENT.lock().as_ref().filter(|m| m.0 == id).map(|m| (m.1.clone(), m.2))
}

/// The links couch's web pages open: "title/<kind>/<id>?at=62" and "list/<id>?join=<word>".
fn web_link(spec: &str, cx: &mut App) -> bool {
    let spec = spec.trim().trim_matches('"');
    let Some(spec) = spec.strip_prefix("couch://").or(spec.strip_prefix("couch:")) else { return false };
    let (path, query) = spec.split_once('?').unwrap_or((spec, ""));
    let ask = |k: &str| query.split('&').find_map(|q| q.strip_prefix(k)?.strip_prefix('=')).map(String::from);
    let p: Vec<&str> = path.trim_end_matches('/').split('/').collect();
    match p.as_slice() {
        ["title", k @ ("movie" | "series"), id] => {
            let vid = urlencoding::decode(id).map(|s| s.into_owned()).unwrap_or_else(|_| id.to_string());
            let id = vid.split(':').next().unwrap_or(&vid).to_string();
            *MOMENT.lock() = ask("at").and_then(|t| t.parse::<f64>().ok()).filter(|t| *t > 0.).map(|t| (id.clone(), vid.clone(), t));
            Nav::go(Route::Detail(Meta { kind: (*k).into(), id, ..Default::default() }), cx);
            true
        }
        ["match", id] if id.chars().all(|c| c.is_ascii_alphanumeric()) => {
            Nav::go(Route::Pick(Some(id.to_string())), cx);
            true
        }
        ["list", id] if id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') => {
            open_shared(id.to_string(), ask("join"), cx);
            true
        }
        _ => false,
    }
}

/// Someone's list: with an invitation you're on it from now on, without one you see it (and can keep a copy).
fn open_shared(id: String, join: Option<String>, cx: &mut App) {
    cx.spawn(async move |cx| {
        let i = id.clone();
        let r = couch::rt::spawn(async move {
            let core = couch::state::get().core.clone();
            match join {
                Some(code) => couch::extras::join(&core, &i, &code).await.map(|n| (Some(n), json!({}))),
                None => couch::crew::social(&core, "GET", &format!("/v1/me/lists/{i}"), None).await.map(|v| (None, v["list"].clone())),
            }
        })
        .await;
        let _ = cx.update(|cx| match r {
            Ok(Ok((Some(name), _))) => {
                Nav::toast(format!("You're on “{name}” now. It's in your lists"), cx);
                views::library::OPEN_NEXT.with(|o| *o.borrow_mut() = Some(id));
                Nav::go(Route::Lists, cx);
            }
            Ok(Ok((None, l))) => Nav::go(views::sets::shared(&l), cx),
            Ok(Err(e)) => Nav::toast(ui::cap(&e.to_string()), cx),
            Err(_) => {}
        });
    })
    .detach();
}

/// A page, a title to play, a friend to join: whatever a link or another launch asked for.
fn open_spec(spec: &str, cx: &mut App) {
    if let Some((m, vid)) = play_of(spec) {
        playback::quick_play(m, vid, None, cx);
    } else if let Some((host, name)) = together_of(spec) {
        join_friend(host, name, cx);
    } else if web_link(spec, cx) {
    } else if let Some(route) = route_of(spec) {
        Nav::go(route, cx);
    }
}

/// Opens the couch page and asks the friend to let you in.
fn join_friend(host: String, name: String, cx: &mut App) {
    Nav::go(Route::Couch, cx);
    together::get(cx).update(cx, |t, cx| t.ask_to_join(host, name, cx));
}

fn route_of(spec: &str) -> Option<Route> {
    // (a couch: link from a notification carries the same spec)
    let spec = spec.trim().trim_matches('"');
    let spec = spec.strip_prefix("couch://").or(spec.strip_prefix("couch:")).unwrap_or(spec).trim_end_matches('/');
    let p: Vec<&str> = spec.split(':').collect();
    match p.as_slice() {
        ["detail", k, i @ ..] if !i.is_empty() => Some(Route::Detail(Meta { kind: (*k).into(), id: i.join(":"), ..Default::default() })),
        ["search"] => Some(Route::Search),
        ["lists"] => Some(Route::Lists),
        ["calendar"] => Some(Route::Calendar),
        ["couch"] => Some(Route::Couch),
        ["friends"] => Some(Route::Friends),
        ["settings"] => Some(Route::Settings),
        // (straight to one of its pages: couch:settings:lights)
        ["settings", page] => {
            *views::settings::OPEN_AT.lock() = Some(page.to_string());
            Some(Route::Settings)
        }
        ["shows"] => Some(Route::Shows),
        ["home"] => Some(Route::Home),
        ["movies"] => Some(Route::Movies),
        ["me"] => Some(Route::Me),
        ["clips"] => Some(Route::Clips),
        ["following"] => Some(Route::Following),
        ["scenes"] => Some(Route::Scenes),
        ["live"] => Some(Route::Live),
        ["vibe"] => Some(Route::Vibe),
        ["member", id] => Some(Route::Member((*id).into())),
        ["set", id] => Some(Route::Set((*id).into())),
        ["pick"] => Some(Route::Pick(None)),
        ["pick", id] => Some(Route::Pick(Some((*id).into()))),
        _ => None,
    }
}

/// Right-click on couch's taskbar icon: what you're in the middle of, what's
/// on your list, and quick ways in.
async fn refresh_jump_list() {
    let cw = api::call::<Vec<serde_json::Value>>("continue_watching", json!({})).await.unwrap_or_default();
    let watching: Vec<jump::Item> = cw
        .iter()
        .filter_map(|v| {
            let id = v["_id"].as_str().or(v["id"].as_str())?;
            let name = v["name"].as_str()?;
            let vid = v["state"]["video_id"].as_str().unwrap_or("");
            let p: Vec<&str> = vid.split(':').collect();
            let title = if p.len() == 3 { format!("{name} · S{} E{}", p[1], p[2]) } else { name.to_string() };
            Some(jump::Item { title, open: format!("detail:{}:{id}", v["type"].as_str().unwrap_or("movie")) })
        })
        .take(5)
        .collect();
    let lists = api::call::<serde_json::Value>("my_lists", json!({})).await.unwrap_or_default();
    let plan: Vec<jump::Item> = lists["plan"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| Some(jump::Item { title: m["name"].as_str()?.to_string(), open: format!("detail:{}:{}", m["type"].as_str().unwrap_or("movie"), m["id"].as_str()?) }))
        .take(4)
        .collect();
    let tasks = vec![
        jump::Item { title: "Search".into(), open: "search".into() },
        jump::Item { title: "Calendar".into(), open: "calendar".into() },
        jump::Item { title: "The couch".into(), open: "couch".into() },
        jump::Item { title: "My lists".into(), open: "lists".into() },
    ];
    jump::set(vec![("Continue watching".into(), watching), ("On your list".into(), plan), (String::new(), tasks)]);
}

fn main() {
    // from Windows' Apps list: remove couch (a script finishes once this closes)
    if uninstall::requested() {
        uninstall::run();
        return;
    }
    // started by the update's "restart now": the old couch is still closing,
    // so wait for it to go (else this one would hand over to it and quit too)
    if std::env::args().any(|a| a == "--after-update") {
        jump::wait_gone(std::time::Duration::from_secs(15));
    }
    // couch already open? hand it the page asked for, and stop here
    if jump::forward(Some(jump::requested().unwrap_or_else(|| "show".into()).as_str())) {
        return;
    }
    decode_intro();
    let launches = std::cell::Cell::new(Some(jump::listen()));
    // Sharp on scaled screens (125%, 150%…): without this Windows draws couch
    // at 100% and stretches the picture, which makes text and icons rough.
    #[cfg(target_os = "windows")]
    unsafe {
        use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    // if couch ever crashes, say why in a file (%LOCALAPPDATA%\\midnite couch (new)\\crash.log)
    std::panic::set_hook(Box::new(|info| {
        // (the installed couch's own folder is read-only: its log goes to %LOCALAPPDATA%\\midnite couch)
        let dir = if cfg!(target_os = "macos") {
            dirs::home_dir().map(|h| h.join("Library/Logs/couch")).unwrap_or_else(std::env::temp_dir)
        } else if packaged::is_packaged() {
            dirs::data_local_dir().map(|d| d.join("midnite couch")).unwrap_or_else(std::env::temp_dir)
        } else {
            std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(std::env::temp_dir)
        };
        let _ = std::fs::create_dir_all(&dir);
        let msg = format!("{}\n{info}\n{}\n\n", update::VERSION, std::backtrace::Backtrace::force_capture());
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("crash.log")) {
            let _ = f.write_all(msg.as_bytes());
        }
        eprintln!("{msg}");
    }));
    trial::log();
    let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,librqbit=warn,tracing=warn,naga=warn,blade_graphics=warn,cosmic_text=warn")).try_init();

    // the same folders as the webview app: settings, addons, library and
    // sign-ins carry straight over
    let data_dir = dirs::data_dir().unwrap_or_default().join(trial::ID);
    let cache_dir = dirs::cache_dir().unwrap_or_default().join(trial::ID);
    trial::borrow(&data_dir);
    let (host, mut events) = host::GpuiHost::new();
    let host = Arc::new(host);
    let st = couch::engine::boot(host.clone(), data_dir, cache_dir).expect("couch engine");
    trial::keep();

    let app = gpui_platform::application().with_assets(assets::Assets);
    // a Mac: couch: links (Discord sign-in, shared titles) arrive here, and go
    // the way a second couch's would (the page they ask for)
    #[cfg(target_os = "macos")]
    app.on_open_urls(|urls| {
        for u in urls {
            jump::forward(Some(&u));
        }
    });
    app.run(move |cx: &mut App| {
        // (one font that won't load shouldn't take all the others with it)
        if cx.text_system().add_fonts(assets::fonts()).is_err() {
            for f in assets::fonts() {
                let _ = cx.text_system().add_fonts(vec![f]);
            }
        }
        theme::choose_font(cx);
        #[cfg(target_os = "macos")]
        macapp::init(cx);
        {
            use gpui::KeyBinding;
            use ui::input::*;
            let c = Some("TextInput");
            cx.bind_keys([
                KeyBinding::new("backspace", Backspace, c),
                KeyBinding::new("delete", Delete, c),
                KeyBinding::new("left", Left, c),
                KeyBinding::new("right", Right, c),
                KeyBinding::new("shift-left", SelectLeft, c),
                KeyBinding::new("shift-right", SelectRight, c),
                KeyBinding::new("ctrl-a", SelectAll, c),
                KeyBinding::new("ctrl-v", Paste, c),
                KeyBinding::new("ctrl-c", Copy, c),
                KeyBinding::new("ctrl-x", Cut, c),
                KeyBinding::new("home", Home, c),
                KeyBinding::new("end", End, c),
                KeyBinding::new("enter", Enter, c),
            ]);
        }
        cx.set_http_client(net::CouchHttp::new(st.core.clone()));
        playback::init(cx);
        ui::pictures::init(cx);
        views::moments::init(cx);
        views::numbers::init(cx);
        ui::video::init(cx);
        together::init(cx);
        parties::init(cx);
        update::start(cx);
        tile::start(cx);
        media::start(cx);
        notify::start(cx);
        devices::start(cx);
        views::scenes::watch(cx);
        views::player::mini_backdrop(cx);
        // billboard + previews play with sound in the new couch (once; the speaker button changes it)
        {
            let core = couch::state::get().core.clone();
            if core.db.get::<bool>("gpui_sound_v1").is_none() {
                let mut st = core.settings();
                st.general.hero_muted = false;
                st.general.preview_muted = false;
                let _ = core.db.set("settings", &st);
                *core.settings.write() = st;
                let _ = core.db.set("gpui_sound_v1", &true);
            }
        }
        theme::apply_text_mode(cx);
        // smooth text: no DirectWrite contrast boost, so glyph edges fade like a browser's
        if theme::text_mode() == "smooth" {
            unsafe { std::env::set_var("COUCH_TEXT_CONTRAST", "0") };
            // and not snapped to whole pixels: soft, even edges
            unsafe { std::env::set_var("COUCH_TEXT_SOFT", "1") };
        }

        let bounds = Bounds::centered(None, size(px(1440.), px(900.)), cx);
        let window = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions { title: Some(if trial::ON { "midnite™ couch (test)" } else { "midnite™ couch" }.into()), appears_transparent: true, traffic_light_position: None }),
                    // see-through: mpv (the film, clips) draws in windows under the UI, and
                    // the new GPUI fills an "opaque" window with white first
                    window_background: WindowBackgroundAppearance::Transparent,
                    window_min_size: Some(size(px(900.), px(560.))),
                    // (installed as a package, Windows names the window itself)
                    app_id: (!packaged::is_packaged()).then(|| trial::ID.into()),
                    ..Default::default()
                },
                |window, cx| {
                    // mpv draws into this window
                    #[cfg(target_os = "windows")]
                    {
                        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
                        if let Ok(h) = HasWindowHandle::window_handle(window) {
                            if let RawWindowHandle::Win32(w) = h.as_raw() {
                                host.hwnd.store(w.hwnd.get(), std::sync::atomic::Ordering::Relaxed);
                                mini::init(w.hwnd.get());
                                season::dress(w.hwnd.get());
                            }
                        }
                    }
                    // a Mac: the film's view goes just under this window's own view
                    #[cfg(target_os = "macos")]
                    {
                        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
                        if let Ok(h) = HasWindowHandle::window_handle(window) {
                            if let RawWindowHandle::AppKit(a) = h.as_raw() {
                                couch::player::macvideo::attach(a.ns_view.as_ptr() as isize);
                                season::dress(0);
                            }
                        }
                    }
                    let _ = window;
                    let mark = Arc::new(Image::from_bytes(ImageFormat::Png, assets::bytes("brand/couch-mark.png").unwrap_or_default().to_vec()));
                    // (a test copy told to go to one page goes straight to it)
                    let opens = !trial::ON || std::env::var("COUCH_CINEMA_CRAWL").map_or(true, |v| v == "intro");
                    let root = cx.new(|cx| {
                        cx.observe(&together::get(cx), |_, _, cx| cx.notify()).detach();
                        cx.observe(&playback::get(cx), |_, _, cx| cx.notify()).detach();
                        let addto = cx.new(views::addto::AddTo::new);
                        cx.observe(&addto, |_, _, cx| cx.notify()).detach();
                        let menu = cx.new(views::menu::Menu::new);
                        cx.observe(&menu, |_, _, cx| cx.notify()).detach();
                        // the mini player follows the window around
                        cx.observe_window_bounds(window, |_, window, cx| {
                            let s = window.scale_factor();
                            cx.defer(move |_| mini::fit(s));
                            // only a real move or resize: coming back to the window
                            // also reports its bounds, and that click must still count
                            thread_local! {
                                static LAST: std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>> = const { std::cell::Cell::new(None) };
                            }
                            let b = window.bounds();
                            if let Some(o) = LAST.with(|l| l.replace(Some(b))).filter(|o| *o != b) {
                                views::player::window_moved();
                                season::moved(f32::from(o.origin.x), f32::from(b.origin.x));
                            }
                        })
                        .detach();
                        // still allowed in? (the role can be taken away any time): checked
                        // soon after launch, then every minute
                        cx.spawn(async move |this, cx| {
                            crate::timer::after(std::time::Duration::from_secs(2)).await;
                            loop {
                                let m = api::call::<String>("access_state", json!({})).await.unwrap_or_else(|_| "unknown".into());
                                let go_on = this
                                    .update(cx, |r: &mut Root, cx| {
                                        let was = r.locked;
                                        match m.as_str() {
                                            "outsider" => r.locked = true,
                                            "member" => {
                                                r.locked = false;
                                                // (it couldn't tell a moment ago, and now it can)
                                                if r.route == Route::SignIn && couch::integrations::couch_auth::earlier(&couch::state::get().core) {
                                                    Nav::go(Route::Home, cx);
                                                }
                                            }
                                            "signin" if r.route != Route::SignIn => {
                                                r.locked = false;
                                                Nav::go(Route::SignIn, cx);
                                            }
                                            _ => {}
                                        }
                                        if r.locked && !was {
                                            // the film stops too
                                            playback::get(cx).update(cx, |p, cx| p.close(cx));
                                        }
                                        cx.notify();
                                    })
                                    .is_ok();
                                if !go_on {
                                    break;
                                }
                                // (waiting to be let in: look more often)
                                let waiting = m == "outsider";
                                crate::timer::after(std::time::Duration::from_secs(if waiting { 15 } else { 60 })).await;
                            }
                        })
                        .detach();
                        // a click on the mini picture: full size again
                        cx.spawn(async move |this, cx| loop {
                            crate::timer::after(std::time::Duration::from_millis(150)).await;
                            if this.upgrade().is_none() {
                                break;
                            }
                            // (not inside an update of Root: Nav updates Root itself)
                            if mini::CLICKED.swap(false, std::sync::atomic::Ordering::Relaxed) {
                                let _ = cx.update(|cx| Nav::expand(cx));
                            }
                            if mini::CLOSE.swap(false, std::sync::atomic::Ordering::Relaxed) {
                                mini::CLICKED.store(false, std::sync::atomic::Ordering::Relaxed);
                                let _ = cx.update(|cx| playback::get(cx).update(cx, |p, cx| p.close(cx)));
                            }
                        })
                        .detach();
                        let focus = cx.focus_handle();
                        window.focus(&focus, cx);
                        // a page asked for at launch (the jump list, COUCH_START=detail:series:tt0903747)
                        let start = jump::requested().and_then(|v| route_of(&v));
                        // started from a link ("watch now", a friend's "Watch together", a shared title or
                        // list): opened once couch is up
                        if let Some(spec) = jump::requested().filter(|_| start.is_none()) {
                            cx.spawn(async move |_, cx| {
                                crate::timer::after(std::time::Duration::from_secs(3)).await;
                                let _ = cx.update(|cx| open_spec(&spec, cx));
                            })
                            .detach();
                        }
                        // later launches hand their page over here
                        let launches = launches.take();
                        cx.spawn_in(window, async move |this, cx| {
                            let Some(rx) = launches else { return };
                            loop {
                                crate::timer::after(std::time::Duration::from_millis(300)).await;
                                while let Ok(spec) = rx.try_recv() {
                                    if this.upgrade().is_none() {
                                        return;
                                    }
                                    // Nav updates Root itself, so not from inside an update of Root
                                    let _ = cx.update(|_, cx| open_spec(&spec, cx));
                                    // to the front: Windows messages couch's window right away,
                                    // so only here, with nothing of couch's in the middle of an update
                                    bring_to_front();
                                }
                            }
                        })
                        .detach();
                        // a game controller as a remote
                        cx.spawn_in(window, async move |this, cx| {
                            let mut pad = pad::Pad::default();
                            loop {
                                crate::timer::after(std::time::Duration::from_millis(33)).await;
                                let keys = pad.poll();
                                if keys.is_empty() {
                                    continue;
                                }
                                let alive = this.update_in(cx, |r, window, cx| {
                                    for k in keys {
                                        r.pad(k, window, cx);
                                    }
                                });
                                if alive.is_err() {
                                    break;
                                }
                            }
                        })
                        .detach();
                        // the test copy: straight to what's being tested
                        if trial::ON && std::env::var("COUCH_CINEMA_CRAWL").is_ok_and(|v| v == "player") {
                            trial::player(cx);
                        } else if let Some(ids) = std::env::var("COUCH_CINEMA_CRAWL").ok().filter(|_| trial::ON).and_then(|v| v.strip_prefix("walk:").map(String::from)) {
                            // one title's page after another, saying how much is kept (does it grow for ever?)
                            cx.spawn(async move |_, cx| {
                                for (i, id) in ids.split(',').enumerate() {
                                    crate::timer::after(std::time::Duration::from_millis(1900)).await;
                                    let _ = cx.update(|cx| open_spec(&format!("couch:detail:movie:{id}"), cx));
                                    crate::timer::after(std::time::Duration::from_millis(2600)).await;
                                    let (n, mb) = cx.update(|cx| {
                                        Nav::back(cx);
                                        ui::pictures::count(cx)
                                    });
                                    log::info!("walk {i}: {n} pictures, {mb} MB");
                                }
                            })
                            .detach();
                        } else if let Some(spec) = std::env::var("COUCH_CINEMA_CRAWL").ok().filter(|v| trial::ON && v.starts_with("couch:")) {
                            cx.spawn(async move |_, cx| {
                                crate::timer::after(std::time::Duration::from_millis(1200)).await;
                                let _ = cx.update(|cx| open_spec(&spec, cx));
                            })
                            .detach();
                        } else if trial::ON && std::env::var("COUCH_CINEMA_CRAWL").is_ok_and(|v| v != "home" && v != "intro") {
                            cx.spawn(async move |_, cx| {
                                crate::timer::after(std::time::Duration::from_millis(900)).await;
                                let _ = cx.update(|cx| Nav::go(Route::Cinema, cx));
                            })
                            .detach();
                        }
                        // the jump list: soon after start, then every 10 minutes
                        cx.spawn(async move |_, _| loop {
                            if trial::ON {
                                break;
                            }
                            crate::timer::after(std::time::Duration::from_secs(8)).await;
                            refresh_jump_list().await;
                            crate::timer::after(std::time::Duration::from_secs(600)).await;
                        })
                        .detach();
                        // not signed in yet: that first
                        let mut me: serde_json::Value = couch::state::get().core.db.get("couch_user").unwrap_or_default();
                        // (a picture of your own wins over the account's)
                        if let Some(u) = couch::state::get().core.db.get::<String>("own_pic").filter(|u| !u.is_empty()) {
                            if !me.is_null() {
                                me["avatar"] = serde_json::json!(u);
                            }
                        }
                        let first = if me.is_null() && !trial::ON { Route::SignIn } else { Route::Home };
                        Root {
                            route: start.unwrap_or(first),
                            back: vec![],
                            home: cx.new(|cx| views::home::Home::new("all", cx)),
                            shows: None,
                            movies: None,
                            toast: None,
                            note_n: 0,
                            mark,
                            mark_hover: None,
                            dangles: None,
                            player: cx.new(views::player::PlayerView::new),
                            details: vec![],
                            closing: false,
                            me_page: None,
                            sets: None,
                            bell: cx.new(bar::Bell::new),
                            cats: false,
                            search: None,
                            library: None,
                            calendar: None,
                            couch: None,
                            settings: None,
                            signin: None,
                            person: None,
                            member: None,
                            studio: None,
                            catalog: None,
                            vibe: None,
                            following: None,
                            pick: None,
                            pick_gen: usize::MAX,
                            scenes: None,
                            live: None,
                            clips: None,
                            invite: cx.new(views::invite::Invite::new),
                            planner: cx.new(views::planner::Planner::new),
                            wrapped: cx.new(views::wrapped::Wrapped::new),
                            finale: cx.new(views::finale::Finale::new),
                            cinema: None,
                            tv: cx.new(views::tv::Tv::new),
                            month: cx.new(views::month::Month::new),
                            addto,
                            menu,
                            me: me.clone(),
                            focus,
                            last_size: gpui::Size::default(),
                            splash: opens.then(std::time::Instant::now),
                            gift: (opens && season::christmas()).then(season::Gift::wrapped),
                            tour: None,
                            intro_play: None,
                            locked: false,
                            turned: None,
                        }
                    });
                    cx.set_global(Nav(root.downgrade()));
                    root
                },
            )
            .expect("window");
        let _ = window;
        cx.activate(true);
        // closed in the middle of a film: the keyboard, the mouse and the lamps get their own colours back first
        cx.on_app_quit(|_| {
            let lights = couch::state::lights();
            couch::rt::block_on(async move { lights.leave().await });
            async {}
        })
        .detach();

        // the engine's events: open links, toasts for alerts
        cx.spawn(async move |cx| {
            while let Some(m) = events.next().await {
                let _ = cx.update(|cx| match m {
                    host::Msg::OpenUrl(u) => cx.open_url(&u),
                    host::Msg::Notify(t, b) => Nav::toast(format!("{t} · {b}"), cx),
                    // your phone (or Simkl) changed your library: every page takes it in
                    host::Msg::Event(e, _) if e == "library-changed" => {
                        Nav::library_moved(cx);
                    }
                    host::Msg::Event(..) | host::Msg::Window(..) => {}
                });
            }
        })
        .detach();
    });
}
