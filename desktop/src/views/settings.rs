//! Settings: a list of sections down the left (with a search box that finds
//! any setting by name), the chosen section on the right.
use crate::api;
use crate::theme;
use crate::ui::input::{Changed, Submitted, TextInput};
use crate::ui::{bits, icon, spring};
use crate::Nav;
use gpui::{div, prelude::*, px, AnyElement, Context, Entity, FontWeight, ScrollHandle, SharedString, Window};
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Playing,
    Video,
    Subtitles,
    Couch,
    Alerts,
    Simkl,
    Lights,
    Network,
    Storage,
    About,
}

const TABS: [(Tab, &str, &str, &str); 10] = [
    (Tab::Playing, "playing", "play", "what plays next, how loud, which files"),
    (Tab::Video, "picture", "tv", "the picture, the glow around it, the bar under it"),
    (Tab::Subtitles, "subtitles", "subtitles", "how they look"),
    (Tab::Couch, "couch", "couch", "Home, and what your friends see"),
    (Tab::Alerts, "alerts", "bell", "what couch tells you about"),
    (Tab::Simkl, "Simkl", "checkCircle", "keep what you've watched, everywhere"),
    (Tab::Lights, "lights", "bulb", "your keyboard, mouse and lamps follow the film"),
    (Tab::Network, "network", "globe", "getting past blocks"),
    (Tab::Storage, "storage", "storage", "what couch keeps on this PC"),
    (Tab::About, "about", "info", "this couch, your account"),
];

/// which page to open at, when something asked for one
pub static OPEN_AT: parking_lot::Mutex<Option<String>> = parking_lot::Mutex::new(None);

/// One plain row: a switch, or a choice of a few values. Paths are into the
/// settings as JSON ("streams.sort").
enum R {
    Switch(&'static str, &'static str, &'static str),
    Choice(&'static str, &'static str, Vec<(Value, &'static str)>),
}
use R::*;

fn rows(tab: Tab) -> Vec<R> {
    match tab {
        Tab::Playing => vec![
            Switch("next episode by itself", "at the credits, after a short countdown", "playback.autoplayNext"),
            Switch("skip intros", "from a show's second episode on", "playback.skipIntros"),
            Switch("skip recaps", "\"previously on…\"", "playback.autoSkipRecap"),
            Choice("speed", "playback.startSpeed", vec![(json!(0.75), "0.75×"), (json!(1.0), "normal"), (json!(1.25), "1.25×"), (json!(1.5), "1.5×"), (json!(2.0), "2×")]),
            Choice("skip buttons", "playback.seekSmall", vec![(json!(5), "5 s"), (json!(10), "10 s"), (json!(30), "30 s")]),
            Choice("sound", "playback.audioLanguages", vec![(json!(["eng", "jpn"]), "English"), (json!(["ara", "eng"]), "Arabic"), (json!(["jpn", "eng"]), "Japanese"), (json!(["kor", "eng"]), "Korean"), (json!([]), "as made")]),
            Choice("highest quality", "streams.maxHeight", vec![(json!(0), "best there is"), (json!(1080), "1080p"), (json!(720), "720p")]),
            Switch("even volume", "quiet films turned up, loud ones down, so you're not riding the remote", "playback.evenVolume"),
            Switch("volume up to 130%", "for quiet films on weak speakers", "playback.volumeBoost"),
            Switch("prefer HDR", "off for a screen without HDR: plain versions first", "streams.preferHdr"),
            Switch("hide cam recordings", "never pick a cinema camera rip", "streams.hideCam"),
            Switch("hide 3D releases", "", "streams.hide3d"),
            Choice("largest file", "streams.maxSizeGb", vec![(json!(0.0), "any"), (json!(5.0), "5 GB"), (json!(10.0), "10 GB"), (json!(20.0), "20 GB"), (json!(40.0), "40 GB")]),
        ],
        Tab::Video => vec![
            Choice("picture", "playback.aspect", vec![(json!("fit"), "fit"), (json!("fill"), "fill"), (json!("stretch"), "stretch")]),
            Switch("HDR passthrough", "send HDR straight to an HDR screen", "playback.hdrPassthrough"),
            Switch("debanding", "smooths colour bands in dark scenes", "playback.deband"),
            Switch("smooth motion", "frame interpolation (needs a good GPU)", "playback.interpolation"),
            Choice("hardware decoding", "playback.hwdec", vec![(json!("auto-safe"), "auto"), (json!("nvdec"), "NVDEC"), (json!("d3d11va"), "D3D11"), (json!("no"), "off")]),
            Choice("renderer", "playback.vo", vec![(json!("gpu-next"), "GPU Next"), (json!("gpu"), "GPU")]),
        ],
        Tab::Subtitles => vec![
            Switch("on by default", "", "subtitles.enabledByDefault"),
            Choice("language", "subtitles.languages", vec![(json!(["eng", "ara"]), "English"), (json!(["ara", "eng"]), "Arabic"), (json!(["fre", "eng"]), "French"), (json!(["spa", "eng"]), "Spanish")]),
            Switch("hide [sound descriptions]", "", "subtitles.hideSdh"),
            Choice("font", "subtitles.font", vec![(json!("Figtree"), "Figtree"), (json!("Satoshi"), "Satoshi"), (json!("Segoe UI"), "Segoe"), (json!("Arial"), "Arial"), (json!("Georgia"), "Georgia"), (json!("Consolas"), "mono")]),
            Choice("style", "subtitles.background", vec![(json!("box"), "box"), (json!("glass"), "glass"), (json!("outline"), "outline"), (json!("shadow"), "shadow"), (json!("none"), "none")]),
            Choice("background", "subtitles.bgOpacity", vec![(json!(0.0), "clear"), (json!(0.25), "light"), (json!(0.45), "medium"), (json!(0.65), "dark"), (json!(0.85), "solid")]),
            Choice("size", "subtitles.size", vec![(json!(0.8), "small"), (json!(1.0), "medium"), (json!(1.15), "large"), (json!(1.3), "larger"), (json!(1.5), "huge")]),
            Choice("weight", "subtitles.weight", vec![(json!(400), "regular"), (json!(500), "medium"), (json!(600), "semibold"), (json!(750), "bold"), (json!(900), "black")]),
            Choice("colour", "subtitles.color", vec![(json!("#ffffff"), "white"), (json!("#fff4d6"), "cream"), (json!("#ffe14a"), "yellow"), (json!("#bfe9ff"), "ice"), (json!("#b8ffb0"), "mint")]),
            Choice("height", "subtitles.bottomOffset", vec![(json!(4.0), "low"), (json!(7.0), "normal"), (json!(12.0), "raised"), (json!(18.0), "high")]),
        ],
        Tab::Couch => vec![
            Switch("billboard clips", "the big title on Home plays its trailer", "general.heroTrailers"),
            Switch("previews on hover", "posters play a clip when you rest on them", "general.hoverPreviews"),
            Switch("big releases on the calendar", "", "general.calendarHits"),
            Switch("Discord status", "\"watching …\" on your Discord profile", "integrations.discordPresence"),
        ],
        Tab::Alerts => vec![Switch("new episodes", "when something you watch is out", "general.episodeAlerts")],
        Tab::Simkl => vec![
            Switch("mark what I watch on Simkl", "as you finish things", "integrations.simklScrobble"),
            Switch("keep my watchlist in sync", "", "integrations.simklSyncWatchlist"),
            Switch("log rewatches", "Simkl Pro / VIP: pressing Rewatch on a title counts it again", "integrations.simklRewatches"),
        ],
        Tab::Network => vec![
            Switch("private DNS", "look up addresses over HTTPS (gets past blocks)", "network.doh"),
            Choice("DNS provider", "network.dohProvider", vec![(json!("cloudflare"), "Cloudflare"), (json!("google"), "Google"), (json!("quad9"), "Quad9")]),
        ],
        _ => vec![],
    }
}

/// words that find the sections that aren't plain rows
fn keywords(tab: Tab) -> &'static str {
    match tab {
        Tab::Simkl => "simkl connect account watch history watchlist sync ratings",
        Tab::Couch => "friends see what i'm watching private gatekeeper my list page share",
        Tab::Alerts => "alerts notifications friend requests watch parties friends watching guess the scene scores bell",
        Tab::Lights => "philips hue lights bridge room ambilight dim couch mode rgb keyboard mouse steelseries razer chroma corsair icue sync",
        Tab::Storage => "storage cache clear space",
        Tab::About => "about version update text smooth sharp sign out account delete remove uninstall intro sound profile picture avatar pfp photo google apple connect account",
        _ => "",
    }
}

fn get<'a>(v: &'a Value, path: &str) -> &'a Value {
    path.split('.').fold(v, |v, k| &v[k])
}

/// change one setting (by path) and save
fn set(path: &str, val: Value) {
    set_many(&[(path, val)]);
}

/// change several at once (one save, so they can't land out of order)
fn set_many(changes: &[(&str, Value)]) {
    let core = couch::state::get().core.clone();
    let mut v = serde_json::to_value(core.settings()).unwrap_or_default();
    for (path, val) in changes {
        let mut cur = &mut v;
        let keys: Vec<&str> = path.split('.').collect();
        for k in &keys[..keys.len() - 1] {
            cur = &mut cur[*k];
        }
        cur[keys[keys.len() - 1]] = val.clone();
    }
    if let Ok(s) = serde_json::from_value::<couch::settings::Settings>(v.clone()) {
        *core.settings.write() = s;
    }
    couch::rt::spawn(async move {
        let _ = couch::dispatch::invoke("settings_set", json!({ "settings": v })).await;
    });
}

pub struct Settings {
    tab: Tab,
    find: Entity<TextInput>,
    secrets: Value,
    hue_ip: Entity<TextInput>,
    /// your TorBox API key (for browser links): typed, Enter, kept on this computer
    torbox: Entity<TextInput>,
    bridges: Vec<Value>,
    hue: Value,
    hue_busy: bool,
    /// whose lights are here: { sees, on, makers: [{ name, app, here, what }] }
    gear: Value,
    /// "Try it" is on
    testing: bool,
    cache: Value,
    scroll: ScrollHandle,
    /// (the progress bar samples' clock)
    opened: std::time::Instant,
    /// "remove couch" / "disconnect" ask once more before they go
    confirm_remove: bool,
    confirm_simkl: bool,
    confirm_out: bool,
    /// a new profile picture is on its way up
    pic_busy: bool,
    /// the browser is open on Simkl's page
    simkl_waiting: bool,
    /// which sign-ins are ready for computers: (Google, Apple)
    ways: Option<(bool, bool)>,
    /// signing in with one of them, to keep the account: the four characters its page shows
    joining: Option<String>,
    /// My List is on your page
    list_open: Option<bool>,
}

impl Settings {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let find = cx.new(|cx| TextInput::new("Find a setting", cx));
        cx.subscribe(&find, |s, _, _: &Changed, cx| {
            s.scroll.set_offset(gpui::point(px(0.), px(0.)));
            cx.notify();
        })
        .detach();
        let hue_ip = cx.new(|cx| TextInput::new("Or the bridge's address, e.g. 192.168.1.20, and press enter", cx));
        cx.subscribe(&hue_ip, |s, i, _: &Submitted, cx| {
            let ip = i.read(cx).content.trim().to_string();
            if !ip.is_empty() {
                s.pair(ip, cx);
            }
        })
        .detach();
        let torbox = cx.new(|cx| TextInput::new("Paste your TorBox API key and press enter", cx));
        cx.subscribe(&torbox, |_, i, _: &Submitted, cx| {
            let key = i.read(cx).content.trim().to_string();
            if key.is_empty() {
                return;
            }
            i.update(cx, |t, cx| t.set_text("", cx));
            cx.spawn(async move |this, cx| {
                let ok = crate::api::call::<Value>("secret_set", json!({ "name": "torbox", "value": key })).await.is_ok();
                let _ = this.update(cx, |_, cx| {
                    Nav::toast(if ok { "TorBox key saved on this computer".to_string() } else { "couldn't save that key".to_string() }, cx);
                    Self::load(cx);
                });
            })
            .detach();
        })
        .detach();
        // Simkl's page sends the browser back to couch: that's this
        let mut auth = crate::host::listen("simkl-auth");
        cx.spawn(async move |this, cx| {
            use futures::StreamExt;
            while let Some(v) = auth.next().await {
                let ok = v["ok"].as_bool() == Some(true);
                let Ok(()) = this.update(cx, |s, cx| {
                    s.simkl_waiting = false;
                    Nav::toast(if ok { "Simkl connected".to_string() } else { v["error"].as_str().unwrap_or("Simkl sign-in didn't finish").to_string() }, cx);
                    Self::load(cx);
                    cx.notify();
                }) else {
                    break;
                };
                if ok {
                    let _ = api::call::<Value>("simkl_sync", json!({})).await;
                }
            }
        })
        .detach();
        let mut me = Self {
            tab: Tab::Playing,
            find,
            secrets: Value::Null,
            hue_ip,
            torbox,
            bridges: vec![],
            hue: Value::Null,
            hue_busy: false,
            gear: Value::Null,
            testing: false,
            cache: Value::Null,
            scroll: ScrollHandle::new(),
            opened: std::time::Instant::now(),
            confirm_remove: false,
            confirm_simkl: false,
            confirm_out: false,
            pic_busy: false,
            simkl_waiting: false,
            ways: None,
            joining: None,
            list_open: None,
        };
        // signed in with Google or Apple, from here: everything you had is on that account now
        let mut signed = crate::host::listen("couch-auth");
        cx.spawn(async move |this, cx| {
            use futures::StreamExt;
            while let Some(v) = signed.next().await {
                let ok = this.update(cx, |s, cx| {
                    if s.joining.take().is_some() {
                        Nav::toast(if v["ok"] == true { "Connected. Friends, lists and Pro came along".into() } else { crate::ui::cap(v["error"].as_str().unwrap_or("that didn't work. Try again")) }, cx);
                        Self::load(cx);
                    }
                    cx.notify();
                });
                if ok.is_err() {
                    break;
                }
            }
        })
        .detach();
        let mut code = crate::host::listen("couch-auth-code");
        cx.spawn(async move |this, cx| {
            use futures::StreamExt;
            while let Some(v) = code.next().await {
                let ok = this.update(cx, |s, cx| {
                    if let Some(c) = s.joining.as_mut() {
                        *c = v.as_str().unwrap_or("").to_string();
                    }
                    cx.notify();
                });
                if ok.is_err() {
                    break;
                }
            }
        })
        .detach();
        Self::load(cx);
        if let Some((tab, ..)) = OPEN_AT.lock().take().and_then(|p| TABS.iter().find(|t| t.1.eq_ignore_ascii_case(&p))) {
            me.go(*tab, cx);
        }
        me
    }
    fn load(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let secrets = api::call::<Value>("secrets_status", json!({})).await.unwrap_or_default();
            let cache = api::call::<Value>("cache_info", json!({})).await.unwrap_or_default();
            let paired = secrets["hue_username"].as_bool() == Some(true);
            let _ = this.update(cx, |s, cx| {
                s.secrets = secrets;
                s.cache = cache;
                cx.notify();
            });
            let ways = couch::rt::spawn(async { couch::integrations::couch_auth::ways(&couch::state::get().core).await }).await.ok().flatten();
            let me = couch::crew::member_id(&couch::state::get().core);
            let page = api::call::<Value>("crew_social", json!({ "method": "GET", "path": format!("/v1/profile/{me}"), "body": Value::Null })).await;
            let _ = this.update(cx, |s, cx| {
                s.ways = ways;
                s.list_open = page.ok().map(|p| p["style"]["list"] == true);
                cx.notify();
            });
            if paired {
                let hue = api::call::<Value>("hue_overview", json!({})).await.unwrap_or_default();
                // (with none picked yet, the first area's as good as any, and now it shows)
                if let (Some(a), true) = (hue["areas"][0]["id"].as_str(), couch::state::get().core.settings().hue.area_id.is_empty()) {
                    set("hue.areaId", json!(a));
                }
                let _ = this.update(cx, |s, cx| {
                    s.hue = hue;
                    cx.notify();
                });
            }
        })
        .detach();
    }
    fn go(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if self.tab != tab {
            spring::set("set~in", 0.);
        }
        self.tab = tab;
        self.confirm_remove = false;
        self.confirm_simkl = false;
        self.confirm_out = false;
        self.find.update(cx, |i, cx| i.set_text("", cx));
        self.scroll.set_offset(gpui::point(px(0.), px(0.)));
        if tab == Tab::Lights {
            self.look_for_gear(cx);
        }
        cx.notify();
    }
    fn discover(&mut self, cx: &mut Context<Self>) {
        self.hue_busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let r = api::call::<Vec<Value>>("hue_discover", json!({})).await;
            let _ = this.update(cx, |s, cx| {
                s.hue_busy = false;
                match r {
                    Ok(b) if !b.is_empty() => s.bridges = b,
                    Ok(_) => Nav::toast("no bridge found. Type its address instead".into(), cx),
                    Err(e) => Nav::toast(e, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn pair(&mut self, ip: String, cx: &mut Context<Self>) {
        self.hue_busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let r = api::call::<Value>("hue_pair", json!({ "ip": ip })).await;
            let _ = this.update(cx, |s, cx| {
                s.hue_busy = false;
                match r {
                    Ok(_) => {
                        Nav::toast("paired with your Hue bridge".into(), cx);
                        set("hue.enabled", json!(true));
                        Self::load(cx);
                    }
                    Err(e) => Nav::toast(e, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

thread_local! {
    /// where each choice sits in its picker, as last painted: (x, y, width), from the picker's corner
    static AT: std::cell::RefCell<std::collections::HashMap<String, (f32, f32, f32)>> = Default::default();
    static CORNER: std::cell::RefCell<std::collections::HashMap<String, (f32, f32)>> = Default::default();
}

/// A switch, on a spring: the knob slides over and gives a little when you press it. (`key`: its row's id)
fn toggle(key: &str, on: bool) -> gpui::Div {
    const W: f32 = 50.;
    let k = spring::to(&format!("{key}~on"), if on { 1. } else { 0. }, 0.34, 0.78);
    let (_, down) = spring::feel(key);
    let knob = 25. + 6. * down;
    let c = spring::cl(k);
    div()
        .relative()
        .flex_none()
        .w(px(W))
        .h(px(31.))
        .rounded_full()
        .bg(gpui::rgb(0x3a3a3c))
        .child(div().absolute().size_full().rounded_full().bg(theme::green()).opacity(c))
        .child(div().absolute().top(px(3.)).left(px(spring::lerp(3., W - knob - 3., k))).w(px(knob)).h(px(25.)).rounded_full().bg(gpui::white()).shadow(vec![bits::drop(2., 6., 0.35)]))
}

/// One of a few: the light patch slides to what you pick.
fn picker(key: &str, names: Vec<String>, now: Option<usize>, pick: std::rc::Rc<dyn Fn(usize, &mut Window, &mut gpui::App)>) -> gpui::Div {
    let at = now.and_then(|i| AT.with(|a| a.borrow().get(&format!("{key}/{i}")).copied()));
    let thumb = at.map(|(x, y, w)| {
        let (x, w) = (spring::px_to(&format!("{key}~x"), x, 0.32, 0.86), spring::px_to(&format!("{key}~w"), w, 0.32, 0.9));
        let y = spring::px_to(&format!("{key}~y"), y, 0.32, 0.9);
        div().absolute().left(px(x)).top(px(y)).w(px(w)).h(px(32.)).rounded(px(10.)).bg(gpui::rgb(0x5a5a5e)).shadow(vec![bits::drop(2., 8., 0.3)])
    });
    let k0 = key.to_string();
    div()
        .relative()
        .p(px(3.))
        .flex()
        .flex_wrap()
        .rounded(px(13.))
        .bg(gpui::rgb(0x2c2c2e))
        .child(gpui::canvas(move |b, _, _| CORNER.with(|c| { c.borrow_mut().insert(k0.clone(), (f32::from(b.origin.x), f32::from(b.origin.y))); }), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
        .children(thumb)
        .children(names.into_iter().enumerate().map(|(i, name)| {
            let (k, me, pick) = (key.to_string(), format!("{key}/{i}"), pick.clone());
            let on = now == Some(i);
            div()
                .id(SharedString::from(me.clone()))
                .relative()
                .px(px(13.))
                .h(px(32.))
                .flex()
                .items_center()
                .rounded(px(10.))
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if on { theme::text() } else { theme::label2() })
                .cursor_pointer()
                .when(!on, |d| d.hover(|s| s.text_color(theme::text())))
                .on_click(move |_, window, cx| pick(i, window, cx))
                .child(
                    gpui::canvas(
                        move |b, window, _| {
                            let o = CORNER.with(|c| c.borrow().get(&k).copied()).unwrap_or_default();
                            let v = (f32::from(b.origin.x) - o.0, f32::from(b.origin.y) - o.1, f32::from(b.size.width));
                            if AT.with(|a| a.borrow_mut().insert(me.clone(), v)) != Some(v) {
                                window.request_animation_frame();
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
                .child(name)
        }))
}

/// a card of rows, hairlines between them
fn group(rows: Vec<AnyElement>) -> gpui::Div {
    let n = rows.len();
    div().flex_none().rounded(px(18.)).bg(gpui::rgb(0x1c1c1c)).overflow_hidden().children(rows.into_iter().enumerate().map(move |(i, r)| {
        div().flex().flex_col().child(r).when(i + 1 < n, |d| d.child(div().ml(px(20.)).h(px(1.)).bg(theme::white(0.07))))
    }))
}
fn line(_i: usize) -> gpui::Div {
    div().relative().flex().items_center().gap(px(18.)).px(px(20.)).min_h(px(60.)).py(px(11.))
}
/// a row you can click anywhere on (it lights up a little under the pointer)
fn tap(key: &str) -> gpui::Stateful<gpui::Div> {
    let (up, _) = spring::feel(key);
    spring::hot(line(0).id(SharedString::from(key.to_string())).cursor_pointer().child(div().absolute().top_0().left_0().size_full().bg(theme::white(0.035 * spring::cl(up)))), key)
}
fn label(t: &str, sub: &str) -> gpui::Div {
    div()
        .relative()
        .flex_1()
        .min_w(px(160.))
        .flex()
        .flex_col()
        .gap(px(1.))
        .child(div().text_size(px(16.)).line_height(px(21.)).font_weight(FontWeight::MEDIUM).child(crate::ui::cap(t)))
        .children((!sub.is_empty()).then(|| div().text_size(px(13.5)).line_height(px(18.)).text_color(theme::label2()).child(crate::ui::cap(sub))))
}
/// A picture of your own from a file: square, 512 px, JPEG (small enough to send, sharp enough anywhere).
/// Gives back its address.
pub(super) async fn new_picture(path: std::path::PathBuf, cx: &mut gpui::AsyncApp) -> Result<String, String> {
    let b64 = cx.background_executor().spawn(async move { square_jpeg(&path) }).await?;
    let v = api::call::<Value>("crew_social", json!({ "method": "PUT", "path": "/v1/me/avatar", "body": { "data": b64, "type": "image/jpeg" } })).await?;
    let u = v["avatar"].as_str().unwrap_or("").to_string();
    let _ = cx.update(|cx| {
        let _ = couch::state::get().core.db.set("own_pic", &u);
        Nav::my_avatar(Some(u.clone()), cx);
    });
    Ok(u)
}

fn small_btn(id: SharedString, t: &str, strong: bool) -> gpui::Stateful<gpui::Div> {
    bits::pill(id, None, crate::ui::cap(t), if strong { bits::Look::White } else { bits::Look::Glass }, 34.)
}
fn caption(t: &str) -> gpui::Div {
    div().flex_none().mt(px(14.)).mb(px(-3.)).px(px(20.)).text_size(px(13.5)).font_weight(FontWeight::MEDIUM).text_color(theme::label2()).child(crate::ui::cap(t))
}

/// one-click looks for subtitles: (name, font, weight, colour, style, background, size)
const SUB_PRESETS: [(&str, &str, u32, &str, &str, f32, f32); 6] = [
    ("classic", "Figtree", 600, "#ffffff", "box", 0.55, 1.0),
    ("cinema", "Satoshi", 600, "#ffffff", "outline", 0.0, 1.05),
    ("clean", "Figtree", 500, "#ffffff", "shadow", 0.0, 1.0),
    ("glass", "Figtree", 600, "#ffffff", "glass", 0.35, 1.0),
    ("big & bold", "Figtree", 750, "#ffffff", "box", 0.75, 1.3),
    ("yellow", "Figtree", 700, "#ffe14a", "outline", 0.0, 1.1),
];

impl Settings {
    /// the subtitles section's top: a live preview, then the presets
    fn sub_look(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let ss = couch::state::get().core.settings().subtitles.clone();
        let preview = div()
            .flex_none()
            .relative()
            .w_full()
            .h(px(270.))
            .rounded(px(18.))
            .overflow_hidden()
            // a bright, busy picture: what reads on this reads on anything
            .bg(gpui::rgb(0x2a1a0c))
            .child(crate::ui::img("brand/sub-preview.jpg").absolute().top_0().left_0().size_full().rounded(px(18.)).object_fit(gpui::ObjectFit::Cover))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .w_full()
                    .bottom(px((270. * ss.bottom_offset / 100.).max(10.)))
                    .flex()
                    .justify_center()
                    .child(crate::views::player::sub_block("[door creaks] We made it. (whispering) Don't wake them.", 1150., &ss)),
            );
        let cur_is = |p: &(&str, &str, u32, &str, &str, f32, f32)| {
            ss.font == p.1 && ss.weight == p.2 && ss.color.eq_ignore_ascii_case(p.3) && ss.background == p.4 && (ss.bg_opacity - p.5).abs() < 0.01 && (ss.size - p.6).abs() < 0.01
        };
        let presets = div().flex_none().flex().flex_wrap().gap(px(8.)).children(SUB_PRESETS.iter().enumerate().map(|(i, p)| {
            let on = cur_is(p);
            let p = *p;
            bits::pill(format!("sub-preset-{i}"), None, crate::ui::cap(p.0), if on { bits::Look::White } else { bits::Look::Card }, 38.)
                .on_click(cx.listener(move |_, _, _, cx| {
                    set_many(&[
                        ("subtitles.font", json!(p.1)),
                        ("subtitles.weight", json!(p.2)),
                        ("subtitles.color", json!(p.3)),
                        ("subtitles.background", json!(p.4)),
                        ("subtitles.bgOpacity", json!(p.5)),
                        ("subtitles.size", json!(p.6)),
                    ]);
                    cx.notify();
                }))
        }));
        vec![preview.into_any_element(), caption("presets").into_any_element(), presets.into_any_element(), caption("your own").into_any_element()]
    }

    /// a slider from `lo` to `hi` (shown as a percent), by path
    fn slider_row(&self, id: &'static str, t: &'static str, sub: &'static str, path: &'static str, lo: f32, hi: f32, cur: &Value, cx: &mut Context<Self>) -> AnyElement {
        const W: f32 = 240.;
        let v = (get(cur, path).as_f64().unwrap_or(hi as f64) as f32).clamp(lo, hi);
        let frac = (v - lo) / (hi - lo);
        let x0 = std::rc::Rc::new(std::cell::Cell::new(0f32));
        let (x1, x2, x3) = (x0.clone(), x0.clone(), x0.clone());
        let pick = move |x: f32, x0: f32| -> f32 {
            let f = ((x - x0) / W).clamp(0., 1.);
            ((lo + f * (hi - lo)) * 20.).round() / 20.
        };
        line(0)
            .child(label(t, sub))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .id(id)
                            .w(px(W))
                            .h(px(26.))
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .on_mouse_down(gpui::MouseButton::Left, cx.listener(move |_, e: &gpui::MouseDownEvent, _, cx| {
                                set(path, json!(pick(f32::from(e.position.x), x1.get())));
                                cx.notify();
                            }))
                            .on_mouse_move(cx.listener(move |_, e: &gpui::MouseMoveEvent, _, cx| {
                                if e.pressed_button == Some(gpui::MouseButton::Left) {
                                    set(path, json!(pick(f32::from(e.position.x), x2.get())));
                                    cx.notify();
                                }
                            }))
                            .child(
                                div()
                                    .relative()
                                    .w_full()
                                    .h(px(5.))
                                    .rounded_full()
                                    .bg(theme::white(0.15))
                                    .child(gpui::canvas(move |b, _, _| x3.set(f32::from(b.origin.x)), |_, _, _, _| {}).absolute().size_full())
                                    .child(div().h_full().rounded_full().bg(theme::text()).w(px(W * frac)))
                                    .child(div().absolute().top(px(-6.)).left(px(W * frac - 8.)).size(px(17.)).rounded_full().bg(theme::text())),
                            ),
                    )
                    .child(div().w(px(42.)).text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).text_color(theme::label2()).child(format!("{}%", (v * 100.).round() as i32))),
            )
            .into_any_element()
    }

    fn switch_row(&self, key: String, _i: usize, t: &'static str, sub: &str, path: &'static str, cur: &Value, cx: &mut Context<Self>) -> AnyElement {
        let on = get(cur, path).as_bool().unwrap_or(false);
        tap(&key)
            .on_click(cx.listener(move |_, _, _, cx| {
                set(path, json!(!on));
                cx.notify();
            }))
            .child(label(t, sub))
            .child(toggle(&key, on))
            .into_any_element()
    }
    fn choice_row(&self, key: String, i: usize, t: &'static str, path: &'static str, opts: Vec<(Value, String)>, cur: &Value, cx: &mut Context<Self>) -> AnyElement {
        let now = get(cur, path).clone();
        let same = |a: &Value, b: &Value| match (a.as_f64(), b.as_f64()) {
            (Some(x), Some(y)) => (x - y).abs() < 1e-6,
            _ => a == b,
        };
        let on = opts.iter().position(|o| same(&o.0, &now));
        let names = opts.iter().map(|o| crate::ui::cap(&o.1)).collect();
        let me = cx.entity();
        let pick = std::rc::Rc::new(move |i: usize, _: &mut Window, cx: &mut gpui::App| {
            set(path, opts[i].0.clone());
            me.update(cx, |_, cx| cx.notify());
        });
        line(i).child(label(t, "")).child(picker(&key, names, on, pick)).into_any_element()
    }

    fn plain(&self, tab: Tab, filter: &str, cur: &Value, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let name = TABS.iter().find(|t| t.0 == tab).map(|t| t.1).unwrap_or("");
        let mut extra: Vec<AnyElement> = vec![];
        // TorBox: for watching with friends in their browser
        if tab == Tab::Network && (filter.is_empty() || "torbox key browser link watch party".contains(filter)) {
            let have = self.secrets["torbox"].as_bool() == Some(true);
            extra.push(line(98).child(label("TorBox key", if have { "saved on this computer ✓ · lets friends watch with you in a browser (TorBox Pro)" } else { "lets friends watch with you in a browser, no app (TorBox Pro). From torbox.app → settings → API" })).into_any_element());
            extra.push(
                line(97)
                    .child(bits::field(&self.torbox, None, 42.).flex_1())
                    .when(have, |d| {
                        d.child(
                            small_btn("tb-forget".into(), "Forget It", false)
                                .on_click(cx.listener(|_, _, _, cx| {
                                    cx.spawn(async move |this, cx| {
                                        let _ = crate::api::call::<Value>("secret_set", json!({ "name": "torbox", "value": null })).await;
                                        let _ = this.update(cx, |_, cx| Self::load(cx));
                                    })
                                    .detach();
                                })),
                        )
                    })
                    .into_any_element(),
            );
        }
        let mut out: Vec<AnyElement> = rows(tab)
            .into_iter()
            .enumerate()
            .filter_map(|(i, r)| match r {
                Switch(t, sub, path) => (filter.is_empty() || t.to_lowercase().contains(filter) || sub.to_lowercase().contains(filter)).then(|| self.switch_row(format!("set-{name}-{i}"), i, t, sub, path, cur, cx)),
                Choice(t, path, opts) => (filter.is_empty() || t.to_lowercase().contains(filter) || opts.iter().any(|o| o.1.to_lowercase().contains(filter))).then(|| {
                    let opts = opts.into_iter().map(|(v, l)| (v, l.to_string())).collect();
                    self.choice_row(format!("ch-{name}-{i}"), i, t, path, opts, cur, cx)
                }),
            })
            .collect();
        out.extend(extra);
        out
    }

    fn simkl(&self, cur: &Value, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let on = self.secrets["simkl_token"].as_bool() == Some(true);
        let who = self.secrets["simklUser"]["user"]["name"].as_str().unwrap_or("").to_string();
        let waiting = self.simkl_waiting;
        let sure = self.confirm_simkl;
        let status = if on {
            if who.is_empty() { "connected".to_string() } else { format!("connected as {who}") }
        } else if waiting {
            "waiting for you to say yes in your browser…".to_string()
        } else {
            "not connected".to_string()
        };
        let head = div()
            .flex_none()
            .p(px(22.))
            .rounded(px(18.))
            .bg(gpui::rgb(0x1c1c1c))
            .flex()
            .items_center()
            .gap(px(16.))
            .child(div().size(px(52.)).flex_none().rounded(px(14.)).bg(gpui::rgb(0x2e2e30)).flex().items_center().justify_center().child(icon(if on { "checkCircle" } else { "link" }, 26.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(div().text_size(px(20.)).font_weight(FontWeight::BOLD).child("Simkl"))
                    .child(div().text_size(px(14.)).text_color(theme::label2()).child(crate::ui::cap(&status))),
            )
            .child(if on {
                small_btn("simkl-off".into(), if sure { "sure? Disconnect" } else { "disconnect" }, false)
                    .on_click(cx.listener(|s, _, _, cx| {
                        if !s.confirm_simkl {
                            s.confirm_simkl = true;
                            cx.notify();
                            return;
                        }
                        s.confirm_simkl = false;
                        cx.spawn(async move |this, cx| {
                            let _ = api::call::<Value>("simkl_logout", json!({})).await;
                            let _ = this.update(cx, |_, cx| {
                                Nav::toast("Simkl disconnected".into(), cx);
                                Self::load(cx);
                            });
                        })
                        .detach();
                    }))
                    .into_any_element()
            } else {
                small_btn("simkl-on".into(), if waiting { "open it again" } else { "connect" }, true)
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.simkl_waiting = true;
                        cx.notify();
                        cx.spawn(async move |this, cx| {
                            if let Err(e) = api::call::<Value>("simkl_oauth_start", json!({})).await {
                                let _ = this.update(cx, |s, cx| {
                                    s.simkl_waiting = false;
                                    Nav::toast(e, cx);
                                    cx.notify();
                                });
                            }
                        })
                        .detach();
                    }))
                    .into_any_element()
            })
            .into_any_element();
        let why = [
            ("refresh", "your history is never lost", "everything you finish is saved to your Simkl account. New PC, reinstall, a wiped drive: connect again and your watched ticks and progress come back."),
            ("bookmark", "one watchlist everywhere", "add something on couch and it's on Simkl's phone app and website too, and the other way round."),
            ("star", "your ratings stay yours", "what you rate on couch is kept on your Simkl profile, not just on this PC."),
            ("tv", "it counts what you watch elsewhere", "Simkl can track Netflix, Crunchyroll and others. Those ticks show up here, so couch knows what you've already seen."),
            ("sparkles", "it's free", "a free Simkl account is all you need. couch only reads and updates your lists and history."),
        ];
        let mut out = vec![head, caption(if on { "what you're getting" } else { "why connect" }).into_any_element()];
        out.push(
            group(
                why.into_iter()
                    .map(|(ic, t, sub)| {
                        div()
                            .flex()
                            .items_start()
                            .gap(px(14.))
                            .px(px(18.))
                            .py(px(14.))
                            .child(div().mt(px(2.)).child(icon(ic, 20.)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.))
                                    .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child(crate::ui::cap(t)))
                                    .child(div().text_size(px(14.)).line_height(px(20.)).text_color(theme::label2()).child(crate::ui::cap(sub))),
                            )
                            .into_any_element()
                    })
                    .collect(),
            )
            .into_any_element(),
        );
        if on {
            out.push(caption("what couch does with it").into_any_element());
            out.push(group(self.plain(Tab::Simkl, "", cur, cx)).into_any_element());
        }
        out
    }

    /// Who's here. Asked as the page opens, and again every few seconds while it's open.
    fn look_for_gear(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| loop {
            let g = api::call::<Value>("lights_status", json!({})).await.unwrap_or_default();
            let open = this.update(cx, |s, cx| {
                if s.gear != g {
                    s.gear = g;
                    cx.notify();
                }
                s.tab == Tab::Lights
            });
            if !open.unwrap_or(false) {
                break;
            }
            cx.background_executor().timer(std::time::Duration::from_secs(5)).await;
            if !this.update(cx, |s, _| s.tab == Tab::Lights).unwrap_or(false) {
                break;
            }
        })
        .detach();
    }

    fn lights(&self, cur: &Value, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let on = get(cur, "lights.enabled").as_bool() == Some(true);
        let sees = self.gear["sees"].as_bool().unwrap_or(cfg!(target_os = "windows"));
        let mut out: Vec<AnyElement> = vec![];
        let sub = if sees { "each light takes its colour from its own side of the picture" } else { "the room goes down when a film starts" };
        let mut top = vec![self.switch_row("li-on".into(), 0, "lights follow the film", sub, "lights.enabled", cur, cx)];
        if on && sees {
            let c = |v: &str, t: &str| (json!(v), t.to_string());
            top.push(self.choice_row("li-feel".into(), 1, "feel", "lights.feel", vec![c("calm", "calm"), c("film", "film"), c("vivid", "vivid")], cur, cx));
            top.push(self.choice_row("li-bri".into(), 2, "brightness", "lights.brightness", vec![(json!(35.0), "low".to_string()), (json!(60.0), "medium".to_string()), (json!(80.0), "bright".to_string()), (json!(100.0), "full".to_string())], cur, cx));
            top.push(self.switch_row("li-pause".into(), 3, "lamp light when you pause", "", "lights.onPause", cur, cx));
            top.push(self.switch_row("li-credits".into(), 4, "come up slowly for the credits", "like a cinema", "lights.onCredits", cur, cx));
            let testing = self.testing;
            top.push(
                line(5)
                    .child(label("try it", "a sunset, the sea, a fire and a city, on everything that's here"))
                    .child(small_btn("li-try".into(), if testing { "on now" } else { "try" }, false).on_click(cx.listener(move |s, _, _, cx| {
                        if s.testing {
                            return;
                        }
                        s.testing = true;
                        cx.notify();
                        cx.spawn(async move |this, cx| {
                            let went = api::call::<bool>("lights_try", json!({})).await.unwrap_or(false);
                            if !went {
                                let _ = this.update(cx, |_, cx| Nav::toast("a film has them right now".into(), cx));
                            } else {
                                cx.background_executor().timer(std::time::Duration::from_secs(16)).await;
                            }
                            let _ = this.update(cx, |s, cx| {
                                s.testing = false;
                                cx.notify();
                            });
                        })
                        .detach();
                    })))
                    .into_any_element(),
            );
        }
        out.push(group(top).into_any_element());
        if !on {
            return out;
        }
        if sees {
            let mut pc = vec![];
            for (name, app, path) in [("SteelSeries", "SteelSeries GG", "lights.steelseries"), ("Razer", "Razer Synapse", "lights.razer"), ("Corsair", "iCUE", "lights.corsair")] {
                let m = self.gear["makers"].as_array().into_iter().flatten().find(|m| m["name"] == name);
                let what = m.map(|m| m["what"].as_array().into_iter().flatten().filter_map(|w| w.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
                let sub = match m {
                    None => "looking…".to_string(),
                    Some(m) if m["here"] != true => format!("nothing found. It needs {app} open"),
                    Some(_) if what.is_empty() => format!("ready, through {app}"),
                    Some(_) => what,
                };
                pc.push(self.switch_row(format!("li-{name}"), 0, name, &sub, path, cur, cx));
            }
            out.push(caption("on this PC").into_any_element());
            out.push(group(pc).into_any_element());
        }
        let paired = self.secrets["hue_username"].as_bool() == Some(true);
        let mut hue: Vec<AnyElement> = vec![];
        if !paired {
            hue.push(
                line(0)
                    .child(label("find your bridge", "press the round button on it, then pick it here within 30 seconds"))
                    .child(small_btn("hue-find".into(), if self.hue_busy { "searching…" } else { "search" }, false).on_click(cx.listener(|s, _, _, cx| s.discover(cx))))
                    .into_any_element(),
            );
            for (k, b) in self.bridges.iter().enumerate() {
                let ip = b["ip"].as_str().unwrap_or("").to_string();
                hue.push(
                    line(1)
                        .child(label(b["name"].as_str().unwrap_or("Hue Bridge"), &ip))
                        .child(small_btn(SharedString::from(format!("hue-pair-{k}")), "pair", true).on_click(cx.listener(move |s, _, _, cx| s.pair(ip.clone(), cx))))
                        .into_any_element(),
                );
            }
            hue.push(line(1).child(bits::field(&self.hue_ip, None, 42.).flex_1()).into_any_element());
        } else {
            hue.push(self.switch_row("hue-on".into(), 0, "use your Hue lights", "", "hue.enabled", cur, cx));
            if get(cur, "hue.enabled").as_bool() == Some(true) {
                let mut ways = vec![(json!("dim"), "dim the room".to_string())];
                if sees {
                    ways.insert(0, (json!("ambilight"), "follow the picture".to_string()));
                }
                hue.push(self.choice_row("hue-mode".into(), 1, "during a film", "hue.playbackMode", ways, cur, cx));
                let list = |k: &str| self.hue[k].as_array().cloned().unwrap_or_default();
                if sees && get(cur, "hue.playbackMode") == "ambilight" {
                    let areas: Vec<(Value, String)> = list("areas").iter().map(|a| (a["id"].clone(), a["name"].as_str().unwrap_or("area").to_string())).collect();
                    if areas.is_empty() && self.hue["areas"].is_array() {
                        hue.push(line(2).child(label("no entertainment area yet", "make one in the Hue app (Settings, Entertainment areas): it's where you say which lamp stands where")).into_any_element());
                    } else if !areas.is_empty() {
                        hue.push(self.choice_row("hue-area".into(), 2, "entertainment area", "hue.areaId", areas, cur, cx));
                    }
                } else {
                    let rooms: Vec<(Value, String)> = list("groups").iter().map(|g| (g["id"].clone(), g["name"].as_str().unwrap_or("room").to_string())).collect();
                    if !rooms.is_empty() {
                        hue.push(self.choice_row("hue-room".into(), 2, "room", "hue.roomId", rooms, cur, cx));
                    }
                    hue.push(self.choice_row("hue-dim".into(), 3, "dim to", "hue.dimBrightness", vec![(json!(0.0), "off".to_string()), (json!(10.0), "10%".to_string()), (json!(25.0), "25%".to_string()), (json!(40.0), "40%".to_string())], cur, cx));
                }
                hue.push(self.switch_row("hue-restore".into(), 4, "put them back afterwards", "just as they were before the film", "hue.restoreAfter", cur, cx));
            }
        }
        out.push(caption("Philips Hue").into_any_element());
        out.push(group(hue).into_any_element());
        out
    }

    fn storage(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mb = |k: &str| self.cache[k].as_f64().map(|b| format!("{:.0} MB", b / 1_048_576.)).unwrap_or_default();
        let total = ["images", "torrents", "thumbs", "bytes", "total"].iter().map(|k| mb(k)).find(|s| !s.is_empty()).unwrap_or_default();
        vec![group(vec![line(0)
            .child(label("Cache", &if total.is_empty() { "pictures and bits of video couch keeps to be quick".to_string() } else { format!("{total} · pictures and bits of video couch keeps to be quick") }))
            .child(small_btn("cache-clear".into(), "clear", false).on_click(cx.listener(|_, _, _, cx| {
                cx.spawn(async move |this, cx| {
                    let _ = api::call::<Value>("cache_clear", json!({})).await;
                    let _ = this.update(cx, |_, cx| {
                        Nav::toast("cache cleared".into(), cx);
                        Self::load(cx);
                    });
                })
                .detach();
            })))
            .into_any_element()])
        .into_any_element()]
    }

    /// your profile picture: one of your own (friends and the crew see it), or the one you had
    fn picture_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let own = couch::state::get().core.db.get::<String>("own_pic").filter(|u| !u.is_empty());
        let shown = own.clone().or_else(|| self.secrets["couchUser"]["avatar"].as_str().map(String::from));
        let busy = self.pic_busy;
        line(0)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .child(div().size(px(44.)).flex_none().rounded_full().overflow_hidden().bg(theme::white(0.1)).children(shown.map(|u| crate::ui::img(crate::net::face(&u, 44.)).size_full())))
                    .child(label("Profile picture", if own.is_some() { "your own. Friends and the crew see it" } else { "the one you had. Pick your own any time" })),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .children(own.is_some().then(|| {
                        small_btn("pic-reset".into(), "use the old one", false).on_click(cx.listener(|s, _, _, cx| {
                            s.pic_busy = true;
                            cx.notify();
                            cx.spawn(async move |s, cx| {
                                let r = api::call::<Value>("crew_social", json!({ "method": "DELETE", "path": "/v1/me/avatar", "body": Value::Null })).await;
                                let _ = cx.update(|cx| {
                                    if r.is_ok() {
                                        let _ = couch::state::get().core.db.set("own_pic", &String::new());
                                        crate::Nav::my_avatar(None, cx);
                                    } else {
                                        crate::Nav::toast("couldn't change it. Try again".into(), cx);
                                    }
                                });
                                let _ = s.update(cx, |s, cx| {
                                    s.pic_busy = false;
                                    cx.notify();
                                });
                            })
                            .detach();
                        }))
                    }))
                    .child(small_btn("pic-pick".into(), if busy { "uploading…" } else { "change" }, true).on_click(cx.listener(move |s, _, _, cx| {
                        if s.pic_busy {
                            return;
                        }
                        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Choose a picture".into()) });
                        cx.spawn(async move |s, cx| {
                            let Ok(Ok(Some(paths))) = rx.await else { return };
                            let Some(path) = paths.into_iter().next() else { return };
                            let _ = s.update(cx, |s, cx| {
                                s.pic_busy = true;
                                cx.notify();
                            });
                            let r = new_picture(path, cx).await;
                            let _ = cx.update(|cx| crate::Nav::toast(match r { Ok(_) => "picture changed".into(), Err(e) => e }, cx));
                            let _ = s.update(cx, |s, cx| {
                                s.pic_busy = false;
                                cx.notify();
                            });
                        })
                        .detach();
                    }))),
            )
            .into_any_element()
    }

    /// what your friends see of you
    fn seen_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let i = couch::state::get().core.settings().integrations;
        let now = if !i.crew_share { 2 } else if i.crew_gatekeeper { 1 } else { 0 };
        let me = cx.entity();
        let words = ["What you're watching, and they can ask to join", "Only that you're on the couch (Discord still shows what you watch)", "Nothing at all"][now];
        let mut out = vec![line(0)
            .child(label("Friends see", words))
            .child(picker("friends-see", ["What I'm watching", "Just that I'm on", "Nothing"].map(String::from).to_vec(), Some(now), std::rc::Rc::new(move |i, _, cx| {
                set_many(&[("integrations.crewShare", json!(i != 2)), ("integrations.crewGatekeeper", json!(i == 1))]);
                me.update(cx, |_, cx| cx.notify());
            })))
            .into_any_element()];
        if let Some(on) = self.list_open {
            out.push(
                tap("list-open")
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.list_open = Some(!on);
                        cx.notify();
                        cx.spawn(async move |this, cx| {
                            let (plan, _, _) = super::library::three().await;
                            let list: Vec<Value> = plan.iter().take(60).map(|m| json!({ "id": m.id, "type": m.kind, "name": m.name })).collect();
                            let r = api::call::<Value>("crew_social", json!({ "method": "PUT", "path": "/v1/profile/list", "body": { "open": !on, "list": list } })).await;
                            let _ = this.update(cx, |s, cx| {
                                match r {
                                    Ok(v) => s.list_open = Some(v["open"] == true),
                                    Err(e) => {
                                        s.list_open = Some(on);
                                        Nav::toast(e, cx);
                                    }
                                }
                                cx.notify();
                            });
                        })
                        .detach();
                    }))
                    .child(label("My List on your page", "Your friends can see what you've saved"))
                    .child(toggle("list-open", on))
                    .into_any_element(),
            );
        }
        out
    }

    /// what couch tells you about (the first four are the same on your phone)
    fn alert_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        [("friends", "Friend requests", "When someone wants to add you, or says yes"), ("parties", "Watch parties", "When a friend plans one"), ("watching", "Friends watching", "Only the ones whose bell is on (it's on their page)"), ("game", "Guess the Scene", "When someone passes your score. On your phone")]
            .into_iter()
            .map(|(k, t, sub)| {
                let on = crate::bar::wants(k);
                let key = format!("want-{k}");
                tap(&key)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        crate::bar::want(k, !on, cx);
                        cx.notify();
                    }))
                    .child(label(t, sub))
                    .child(toggle(&key, on))
                    .into_any_element()
            })
            .collect()
    }

    /// Signed in from before Google and Apple: connect one, and everything stays yours on it.
    fn join_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !couch::integrations::couch_auth::earlier(&couch::state::get().core) {
            return None;
        }
        let ready = self.ways.map_or(false, |w| w.0 || w.1);
        let which = match self.ways {
            Some((true, false)) => "Google",
            Some((false, true)) => "Apple",
            _ => "Google or Apple",
        };
        let words = match &self.joining {
            Some(c) if c.is_empty() => "Finish in your browser".to_string(),
            Some(c) => format!("Finish in your browser. The page should show {c}"),
            None if ready => "Use the one from your iPhone. Friends, lists and Pro come along".into(),
            None => "Not switched on yet. You stay signed in as you are".into(),
        };
        let row = line(0).child(label(&format!("Connect {which}"), &words));
        Some(if ready {
            row.child(small_btn("join-go".into(), if self.joining.is_some() { "open again" } else { "connect" }, true).on_click(cx.listener(|s, _, _, cx| {
                s.joining = Some(String::new());
                cx.notify();
                couch::rt::spawn(async {
                    let _ = couch::dispatch::invoke("couch_sign_in", json!({})).await;
                });
            })))
            .into_any_element()
        } else {
            row.into_any_element()
        })
    }

    fn about(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let me = self.secrets["couchUser"].clone();
        let name = me["name"].as_str().unwrap_or("").to_string();
        let pro = me["pro"].as_bool() == Some(true);
        let (sure_out, sure_rm) = (self.confirm_out, self.confirm_remove);
        let mode = crate::theme::text_mode();
        let text = line(0)
            .child(label("How text is drawn", "Smooth is softest. Its edges settle after a restart"))
            .child(picker("text-mode", ["auto", "sharp", "smooth"].map(crate::ui::cap).to_vec(), ["auto", "sharp", "smooth"].iter().position(|k| *k == mode), {
                let me = cx.entity();
                std::rc::Rc::new(move |i, window, cx| {
                    let _ = couch::state::get().core.db.set("gpui_text_mode", &["auto", "sharp", "smooth"][i].to_string());
                    crate::theme::apply_text_mode(cx);
                    window.refresh();
                    me.update(cx, |_, cx| cx.notify());
                })
            }))
            .into_any_element();
        vec![
            group(vec![
                line(0).child(label("midnite™ couch", &format!("version {}", crate::update::VERSION))).child(div().text_size(px(13.)).text_color(theme::label3()).child("Updates install themselves")).into_any_element(),
                text,
                {
                    let on = couch::state::get().core.db.get::<bool>("gpui_intro_sound").unwrap_or(true);
                    tap("intro-sound")
                        .on_click(cx.listener(move |_, _, _, cx| {
                            let _ = couch::state::get().core.db.set("gpui_intro_sound", &!on);
                            cx.notify();
                        }))
                        .child(label("Intro sound", "When couch opens"))
                        .child(toggle("intro-sound", on))
                        .into_any_element()
                },
            ])
            .into_any_element(),
            caption("account").into_any_element(),
            group([Some(self.picture_row(cx)), self.join_row(cx), Some(line(0)
                .child(label(if name.is_empty() { "you" } else { &name }, if sure_out && couch::integrations::couch_auth::earlier(&couch::state::get().core) { "To come back in you'll need Apple or Google" } else if pro { "signed in · couch Pro" } else { "signed in" }))
                .child(small_btn("sign-out".into(), if sure_out { "sure? Sign out" } else { "sign out" }, false).on_click(cx.listener(|s, _, _, cx| {
                    if !s.confirm_out {
                        s.confirm_out = true;
                        cx.notify();
                        return;
                    }
                    s.confirm_out = false;
                    cx.spawn(async move |_, cx| {
                        let _ = api::call::<Value>("sign_out", json!({})).await;
                        let _ = cx.update(|cx| Nav::go(crate::Route::SignIn, cx));
                    })
                    .detach();
                })))
                .into_any_element()), Some(line(0)
                .child(label("Delete your account", "Your name, friends, reviews and history leave couch's server for good"))
                .child(small_btn("delete-account".into(), "delete", false).on_click(cx.listener(|_, _, window, cx| {
                    // (the test copy goes by the real couch's sign-in: it must never touch the account)
                    if crate::trial::ON {
                        return Nav::toast("Not in the test copy".into(), cx);
                    }
                    let sure = window.prompt(gpui::PromptLevel::Critical, "Delete your couch account?", Some("Your name, friends, reviews, moments and everything you've watched leave couch's server for good, on all your devices. It can't be undone."), &["Delete It", "Keep It"], cx);
                    cx.spawn(async move |_, cx| {
                        if sure.await != Ok(0) {
                            return;
                        }
                        let r = api::call::<Value>("crew_social", json!({ "method": "DELETE", "path": "/v1/me/account", "body": Value::Null })).await;
                        if r.is_err() {
                            let _ = cx.update(|cx| Nav::toast("Couldn't reach couch's server. Nothing was deleted".into(), cx));
                            return;
                        }
                        let _ = api::call::<Value>("sign_out", json!({})).await;
                        let _ = cx.update(|cx| Nav::go(crate::Route::SignIn, cx));
                    })
                    .detach();
                })))
                .into_any_element())].into_iter().flatten().collect())
            .into_any_element(),
            caption("this PC").into_any_element(),
            group(vec![line(0)
                .child(label("Remove couch", if sure_rm { "sure? Click again. Your lists, ratings and sign-ins are kept" } else { "takes the app off this PC" }))
                .child(small_btn("remove-couch".into(), if sure_rm { "remove it" } else { "remove" }, false).on_click(cx.listener(|s, _, _, cx| {
                    if !s.confirm_remove {
                        s.confirm_remove = true;
                        cx.notify();
                        return;
                    }
                    crate::uninstall::run();
                    cx.quit();
                })))
                .into_any_element()])
            .into_any_element(),
        ]
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let g = theme::GUTTER;
        let vw = f32::from(window.viewport_size().width);
        let cur = serde_json::to_value(couch::state::get().core.settings()).unwrap_or_default();
        let q = self.find.read(cx).content.trim().to_lowercase();
        let tab = self.tab;

        // ---- the section list: a light patch slides to the one you're in
        const ROW: f32 = 44.;
        let total = 1060f32.min(vw - g * 2.);
        let at = TABS.iter().position(|t| t.0 == tab).unwrap_or(0) as f32;
        let y = spring::px_to("set~y", at * ROW, 0.34, 0.84);
        let lit = spring::cl(spring::to("set~lit", if q.is_empty() { 1. } else { 0. }, 0.3, 1.));
        let side = div()
            .flex_none()
            .w(px(236.))
            .h_full()
            .pt(px(112.))
            .pb(px(28.))
            .flex()
            .flex_col()
            .child(bits::field(&self.find, Some("i-search"), 42.).flex_none().mb(px(14.)).bg(gpui::rgb(0x1c1c1c)))
            .child(
                div()
                    .relative()
                    .flex_none()
                    .child(div().absolute().left_0().top(px(y)).w_full().h(px(ROW)).rounded(px(13.)).bg(theme::white(0.13 * lit)))
                    .children(TABS.iter().enumerate().map(|(i, (t, name, ic, _))| {
                        let on = q.is_empty() && *t == tab;
                        let t = *t;
                        let key = format!("set-tab-{i}");
                        let (up, down) = spring::feel(&key);
                        let ink = theme::white(if on { 1. } else { 0.62 + 0.38 * spring::cl(up) });
                        let d = div()
                            .id(SharedString::from(key.clone()))
                            .relative()
                            .h(px(ROW))
                            .px(px(14.))
                            .flex()
                            .items_center()
                            .gap(px(13.))
                            .cursor_pointer()
                            .text_size(px(15.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ink)
                            .on_click(cx.listener(move |s, _, _, cx| s.go(t, cx)))
                            .child(div().size(px(20.)).flex().items_center().justify_center().child(icon(ic, 20. * (1. - 0.1 * down)).text_color(ink)))
                            .child(crate::ui::cap(name));
                        spring::hot(d, &key)
                    })),
            )
            .child(div().flex_1())
            .child(div().flex_none().px(px(14.)).text_size(px(13.)).text_color(theme::label3()).child(format!("couch {}", crate::update::VERSION)));

        // ---- what's chosen (or what was found)
        let mut body: Vec<AnyElement> = vec![];
        if q.is_empty() {
            let (_, name, _, about) = TABS.iter().find(|t| t.0 == tab).copied().unwrap_or(TABS[0]);
            body.push(
                div()
                    .flex_none()
                    .mb(px(8.))
                    .px(px(2.))
                    .child(div().text_size(px(30.)).line_height(px(37.)).font_weight(FontWeight::BOLD).child(crate::ui::cap(name)))
                    .child(div().text_size(px(15.)).line_height(px(21.)).text_color(theme::label2()).child(crate::ui::cap(about)))
                    .into_any_element(),
            );
            match tab {
                Tab::Simkl => body.extend(self.simkl(&cur, cx)),
                Tab::Lights => body.extend(self.lights(&cur, cx)),
                Tab::Storage => body.extend(self.storage(cx)),
                Tab::About => body.extend(self.about(cx)),
                Tab::Couch => {
                    body.push(group(self.seen_rows(cx)).into_any_element());
                    body.push(caption("home").into_any_element());
                    body.push(group(self.plain(Tab::Couch, "", &cur, cx)).into_any_element());
                }
                Tab::Alerts => {
                    let mut rows = self.alert_rows(cx);
                    rows.extend(self.plain(Tab::Alerts, "", &cur, cx));
                    body.push(group(rows).into_any_element());
                }
                Tab::Subtitles => {
                    body.extend(self.sub_look(cx));
                    let mut rows = self.plain(Tab::Subtitles, "", &cur, cx);
                    let at = rows.len().min(4);
                    let on = crate::playback::peeks();
                    rows.insert(
                        1,
                        tap("sub-peek")
                            .on_click(cx.listener(move |_, _, _, cx| {
                                crate::playback::set_peeks(!on);
                                cx.notify();
                            }))
                            .child(label("What did they say?", "Skip back a little, or mute, and they show until you've caught up"))
                            .child(toggle("sub-peek", on))
                            .into_any_element(),
                    );
                    let at = at + 1;
                    rows.insert(at, self.slider_row("sub-opacity", "letters", "how solid the words are", "subtitles.textOpacity", 0.2, 1.0, &cur, cx));
                    body.push(group(rows).into_any_element());
                }
                t => {
                    let mut rows = self.plain(t, "", &cur, cx);
                    if t == Tab::Video {
                        let now = crate::views::player::bar_style();
                        // the samples move like the real thing
                        let t = self.opened.elapsed().as_secs_f32();
                        // samples in the colours of the title you looked at last
                        let tc: [gpui::Hsla; 2] = crate::views::player::last_tint().unwrap_or([theme::neon().into(), theme::neon_soft().into()]);
                        window.request_animation_frame();
                        rows.insert(
                            1,
                            line(0)
                                .child(label("Progress bar", "How the bar under the film fills"))
                                .child(div().flex().flex_wrap().justify_end().max_w(px(560.)).gap(px(8.)).children(crate::views::player::BAR_STYLES.iter().map(|&(k, l, _)| {
                                    let on = now == k;
                                    div()
                                        .id(SharedString::from(format!("bar-{k}")))
                                        .w(px(126.))
                                        .p(px(8.))
                                        .flex()
                                        .flex_col()
                                        .gap(px(7.))
                                        .rounded(px(12.))
                                        .cursor_pointer()
                                        .border_1()
                                        .when(on, |d| d.bg(theme::white(0.12)).border_color(theme::white(0.5)))
                                        .when(!on, |d| d.bg(theme::white(0.04)).border_color(theme::white(0.06)).hover(|s| s.bg(theme::white(0.09))))
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            let _ = couch::state::get().core.db.set("gpui_bar_style", &k.to_string());
                                            cx.notify();
                                        }))
                                        .child(div().w_full().h(px(5.)).rounded_full().bg(theme::white(0.15)).child(div().relative().h_full().w(px(80.)).rounded_full().overflow_hidden().child(crate::views::player::bar_fill(k, tc[0], tc[1], t))))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(if on { theme::text() } else { theme::label2() }).child(crate::ui::cap(l)))
                                                // these follow what's on: a small mark says so
                                                .when(crate::views::player::bar_dynamic(k), |d| {
                                                    d.child(div().text_size(px(12.)).font_weight(FontWeight::BOLD).text_color(tc[0]).child("✦"))
                                                }),
                                        )
                                })))
                                .into_any_element(),
                        );
                        let on = !crate::views::moments::get(cx).read(cx).off;
                        rows.insert(
                            1,
                            tap("friend-moments")
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    crate::views::moments::get(cx).update(cx, |m, cx| m.set_off(on, cx));
                                    cx.notify();
                                }))
                                .child(label("Moments from friends", "What they left at a second of a film comes up when you get there"))
                                .child(toggle("friend-moments", on))
                                .into_any_element(),
                        );
                        let on = couch::state::get().core.db.get::<bool>("gpui_immersive").unwrap_or(true);
                        rows.insert(
                            1,
                            tap("immersive")
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    let _ = couch::state::get().core.db.set("gpui_immersive", &!on);
                                    cx.notify();
                                }))
                                .child(label("Ambient mode", "The film's light glows softly into the black bars, live"))
                                .child(toggle("immersive", on))
                                .into_any_element(),
                        );
                    }
                    body.push(group(rows).into_any_element())
                }
            }
        } else {
            let mut any = false;
            for (i, (t, name, ic, about)) in TABS.iter().enumerate() {
                let found = if *t == Tab::Simkl && self.secrets["simkl_token"].as_bool() != Some(true) { vec![] } else { self.plain(*t, &q, &cur, cx) };
                let section = name.to_lowercase().contains(&q) || keywords(*t).contains(q.as_str());
                if found.is_empty() && !section {
                    continue;
                }
                any = true;
                body.push(caption(name).into_any_element());
                let none = found.is_empty();
                if !none {
                    body.push(group(found).into_any_element());
                }
                if section && (none || !keywords(*t).is_empty()) {
                    let t = *t;
                    body.push(
                        group(vec![tap(&format!("set-goto-{i}"))
                            .on_click(cx.listener(move |s, _, _, cx| s.go(t, cx)))
                            .child(icon(ic, 20.))
                            .child(label(&format!("open {name}"), about))
                            .child(icon("i-right", 15.).text_color(theme::label3()))
                            .into_any_element()])
                        .into_any_element(),
                    );
                }
            }
            if !any {
                body.push(div().flex_none().pt(px(40.)).text_size(px(17.)).text_color(theme::label2()).child(format!("Nothing called \"{q}\"")).into_any_element());
            }
        }
        // (a section slides up as it comes in)
        let a = spring::to("set~in", 1., 0.42, 1.);
        let page = div()
            .id("settings")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(crate::ui::smooth::wheel(&self.scroll, "settings"))
            .pt(px(108. + (1. - a) * 16.))
            .opacity(spring::cl(a))
            .child(div().flex().flex_col().gap(px(12.)).children(body).child(div().flex_none().h(px(80.))));
        div().size_full().flex().justify_center().child(div().w(px(total)).h_full().flex().gap(px(44.)).child(side).child(page))
    }
}

/// A picture file made square (the middle of it), 512 px, as base64 JPEG.
fn square_jpeg(path: &std::path::Path) -> Result<String, String> {
    use base64::Engine;
    let img = image::open(path).map_err(|_| "that isn't a picture couch can read (JPG, PNG or WebP)".to_string())?;
    let (w, h) = (img.width(), img.height());
    let side = w.min(h);
    let sq = img.crop_imm((w - side) / 2, (h - side) / 2, side, side).resize_exact(512, 512, image::imageops::FilterType::Lanczos3).to_rgb8();
    let mut out = std::io::Cursor::new(Vec::new());
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88).encode_image(&sq).map_err(|_| "couldn't read that picture".to_string())?;
    Ok(base64::engine::general_purpose::STANDARD.encode(out.into_inner()))
}
