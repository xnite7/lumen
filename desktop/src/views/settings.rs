//! Settings: a list of sections down the left (with a search box that finds
//! any setting by name), the chosen section on the right.
use crate::api;
use crate::theme;
use crate::ui::icon;
use crate::ui::input::{Changed, Submitted, TextInput};
use crate::Nav;
use gpui::{div, prelude::*, px, AnyElement, Context, Entity, FontWeight, ScrollHandle, SharedString, Window};
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Playing,
    Video,
    Subtitles,
    Couch,
    Simkl,
    Lights,
    Network,
    Storage,
    About,
}

const TABS: [(Tab, &str, &str, &str); 9] = [
    (Tab::Playing, "playing", "play", "what plays next, how loud, which files"),
    (Tab::Video, "picture", "tv", "the picture, the glow around it, the bar under it"),
    (Tab::Subtitles, "subtitles", "subtitles", "how they look"),
    (Tab::Couch, "couch", "couch", "Home, alerts and what your crew sees"),
    (Tab::Simkl, "Simkl", "checkCircle", "keep what you've watched, everywhere"),
    (Tab::Lights, "lights", "bulb", "Philips Hue: the room dims or follows the picture"),
    (Tab::Network, "network", "globe", "getting past blocks"),
    (Tab::Storage, "storage", "storage", "what couch keeps on this PC"),
    (Tab::About, "about", "info", "this couch, your account"),
];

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
            Choice("renderer", "playback.vo", vec![(json!("gpu-next"), "gpu-next"), (json!("gpu"), "gpu")]),
        ],
        Tab::Subtitles => vec![
            Switch("on by default", "", "subtitles.enabledByDefault"),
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
            Switch("new episode alerts", "a notification when something you watch is out", "general.episodeAlerts"),
            Switch("big releases on the calendar", "", "general.calendarHits"),
            Switch("show what I'm watching on the couch", "your crew sees it on their Home", "integrations.crewShare"),
            Switch("gatekeeper", "friends see you're on the couch, not what you're watching (Discord still shows it)", "integrations.crewGatekeeper"),
            Switch("Discord status", "\"watching …\" on your Discord profile", "integrations.discordPresence"),
        ],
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
        Tab::Lights => "philips hue lights bridge room ambilight dim couch mode",
        Tab::Storage => "storage cache clear space",
        Tab::About => "about version update text smooth sharp sign out account remove uninstall intro sound profile picture avatar pfp photo",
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
}

impl Settings {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let find = cx.new(|cx| TextInput::new("find a setting", cx));
        cx.subscribe(&find, |s, _, _: &Changed, cx| {
            s.scroll.set_offset(gpui::point(px(0.), px(0.)));
            cx.notify();
        })
        .detach();
        let hue_ip = cx.new(|cx| TextInput::new("or the bridge's address, e.g. 192.168.1.20, and press enter", cx));
        cx.subscribe(&hue_ip, |s, i, _: &Submitted, cx| {
            let ip = i.read(cx).content.trim().to_string();
            if !ip.is_empty() {
                s.pair(ip, cx);
            }
        })
        .detach();
        let torbox = cx.new(|cx| TextInput::new("paste your TorBox API key and press enter", cx));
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
        let me = Self {
            tab: Tab::Playing,
            find,
            secrets: Value::Null,
            hue_ip,
            torbox,
            bridges: vec![],
            hue: Value::Null,
            hue_busy: false,
            testing: false,
            cache: Value::Null,
            scroll: ScrollHandle::new(),
            opened: std::time::Instant::now(),
            confirm_remove: false,
            confirm_simkl: false,
            confirm_out: false,
            pic_busy: false,
            simkl_waiting: false,
        };
        Self::load(cx);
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
            if paired {
                let hue = api::call::<Value>("hue_overview", json!({})).await.unwrap_or_default();
                let _ = this.update(cx, |s, cx| {
                    s.hue = hue;
                    cx.notify();
                });
            }
        })
        .detach();
    }
    fn go(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        self.confirm_remove = false;
        self.confirm_simkl = false;
        self.confirm_out = false;
        self.find.update(cx, |i, cx| i.set_text("", cx));
        self.scroll.set_offset(gpui::point(px(0.), px(0.)));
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
                    Ok(_) => Nav::toast("no bridge found. type its address instead".into(), cx),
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

fn toggle(on: bool) -> impl IntoElement {
    div()
        .w(px(46.))
        .h(px(28.))
        .flex_none()
        .rounded_full()
        .p(px(3.))
        .flex()
        .when(on, |d| d.bg(theme::neon()).justify_end())
        .when(!on, |d| d.bg(theme::white(0.16)))
        .child(div().size(px(22.)).rounded_full().bg(theme::text()))
}

/// a card of rows, hairlines between them
fn group(rows: Vec<AnyElement>) -> gpui::Div {
    let n = rows.len();
    div().flex_none().rounded(px(18.)).bg(theme::white(0.045)).border_1().border_color(theme::white(0.06)).overflow_hidden().children(rows.into_iter().enumerate().map(move |(i, r)| {
        div().flex().flex_col().child(r).when(i + 1 < n, |d| d.child(div().mx(px(18.)).h(px(1.)).bg(theme::white(0.06))))
    }))
}
fn line(_i: usize) -> gpui::Div {
    div().flex().items_center().gap(px(16.)).px(px(18.)).min_h(px(58.)).py(px(10.))
}
fn label(t: &str, sub: &str) -> gpui::Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(div().text_size(px(16.)).font_weight(FontWeight::MEDIUM).child(t.to_string()))
        .children((!sub.is_empty()).then(|| div().text_size(px(13.)).text_color(theme::label3()).child(sub.to_string())))
}
fn small_btn(id: SharedString, t: &str, strong: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_none()
        .px(px(16.))
        .h(px(36.))
        .flex()
        .items_center()
        .rounded_full()
        .when(strong, |d| d.bg(theme::text()).text_color(gpui::rgb(0x000000)))
        .when(!strong, |d| d.bg(theme::white(0.1)))
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(|s| s.opacity(0.85))
        .child(t.to_string())
}
fn caption(t: &str) -> gpui::Div {
    div().flex_none().mt(px(10.)).px(px(4.)).text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(theme::label3()).child(t.to_string())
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
            .h(px(250.))
            .rounded(px(18.))
            .overflow_hidden()
            // a bright, busy picture: what reads on this reads on anything
            .bg(gpui::rgb(0x2a1a0c))
            .child(gpui::img("brand/sub-preview.jpg").absolute().top_0().left_0().size_full().object_fit(gpui::ObjectFit::Cover))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .w_full()
                    .bottom(px((250. * ss.bottom_offset / 100.).max(10.)))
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
            div()
                .id(("sub-preset", i))
                .px(px(16.))
                .h(px(36.))
                .flex()
                .items_center()
                .rounded_full()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .when(on, |d| d.bg(theme::text()).text_color(gpui::rgb(0x000000)))
                .when(!on, |d| d.bg(theme::white(0.08)).hover(|s| s.bg(theme::white(0.14))))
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
                .child(p.0)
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

    fn switch_row(&self, key: String, i: usize, t: &'static str, sub: &str, path: &'static str, cur: &Value, cx: &mut Context<Self>) -> AnyElement {
        let on = get(cur, path).as_bool().unwrap_or(false);
        line(i)
            .id(SharedString::from(key))
            .cursor_pointer()
            .hover(|s| s.bg(theme::white(0.03)))
            .on_click(cx.listener(move |_, _, _, cx| {
                set(path, json!(!on));
                cx.notify();
            }))
            .child(label(t, sub))
            .child(toggle(on))
            .into_any_element()
    }
    fn choice_row(&self, key: String, i: usize, t: &'static str, path: &'static str, opts: Vec<(Value, String)>, cur: &Value, cx: &mut Context<Self>) -> AnyElement {
        let now = get(cur, path).clone();
        let same = |a: &Value, b: &Value| match (a.as_f64(), b.as_f64()) {
            (Some(x), Some(y)) => (x - y).abs() < 1e-6,
            _ => a == b,
        };
        line(i)
            .child(label(t, ""))
            .child(div().flex().flex_wrap().gap(px(4.)).p(px(3.)).rounded_full().bg(theme::white(0.08)).children(opts.into_iter().enumerate().map(|(k, (v, l))| {
                let on = same(&v, &now);
                div()
                    .id(SharedString::from(format!("{key}-{k}")))
                    .px(px(12.))
                    .h(px(30.))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .when(on, |d| d.bg(theme::text()).text_color(gpui::rgb(0x000000)))
                    .when(!on, |d| d.hover(|s| s.bg(theme::white(0.1))))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        set(path, v.clone());
                        cx.notify();
                    }))
                    .child(l)
            })))
            .into_any_element()
    }

    fn plain(&self, tab: Tab, filter: &str, cur: &Value, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let name = TABS.iter().find(|t| t.0 == tab).map(|t| t.1).unwrap_or("");
        let mut extra: Vec<AnyElement> = vec![];
        // where the tabs go: along the top, or a strip of icons down the left
        if tab == Tab::Couch && (filter.is_empty() || "sidebar tabs top bar".contains(filter)) {
            let side = crate::side_nav();
            extra.push(
                line(99)
                    .child(label("tabs", "along the top, or icons down the side"))
                    .child(div().flex().gap(px(4.)).p(px(3.)).rounded_full().bg(theme::white(0.08)).children([(false, "top bar"), (true, "sidebar")].into_iter().map(|(v, l)| {
                        let on = side == v;
                        div()
                            .id(SharedString::from(format!("navside-{v}")))
                            .px(px(12.))
                            .h(px(30.))
                            .flex()
                            .items_center()
                            .rounded_full()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .cursor_pointer()
                            .when(on, |d| d.bg(theme::text()).text_color(gpui::rgb(0x000000)))
                            .when(!on, |d| d.hover(|s| s.bg(theme::white(0.1))))
                            .on_click(cx.listener(move |_, _, window, cx| {
                                crate::set_side_nav(v);
                                window.refresh();
                                cx.notify();
                            }))
                            .child(l)
                    })))
                    .into_any_element(),
            );
        }
        // TorBox: for watching with friends in their browser
        if tab == Tab::Network && (filter.is_empty() || "torbox key browser link watch party".contains(filter)) {
            let have = self.secrets["torbox"].as_bool() == Some(true);
            extra.push(line(98).child(label("TorBox key", if have { "saved on this computer ✓ · lets friends watch with you in a browser (TorBox Pro)" } else { "lets friends watch with you in a browser, no app (TorBox Pro). From torbox.app → settings → API" })).into_any_element());
            extra.push(
                line(97)
                    .child(div().flex_1().h(px(40.)).px(px(12.)).flex().items_center().rounded(px(10.)).bg(theme::white(0.08)).child(self.torbox.clone()))
                    .when(have, |d| {
                        d.child(
                            div()
                                .id("tb-forget")
                                .px(px(14.))
                                .h(px(36.))
                                .flex()
                                .items_center()
                                .rounded_full()
                                .bg(theme::white(0.1))
                                .hover(|s| s.bg(theme::white(0.18)))
                                .cursor_pointer()
                                .text_size(px(14.))
                                .on_click(cx.listener(|_, _, _, cx| {
                                    cx.spawn(async move |this, cx| {
                                        let _ = crate::api::call::<Value>("secret_set", json!({ "name": "torbox", "value": null })).await;
                                        let _ = this.update(cx, |_, cx| Self::load(cx));
                                    })
                                    .detach();
                                }))
                                .child("forget it"),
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
            .bg(theme::white(0.045))
            .border_1()
            .border_color(if on { theme::white(0.14) } else { theme::white(0.06) })
            .flex()
            .items_center()
            .gap(px(16.))
            .child(div().size(px(52.)).flex_none().rounded(px(14.)).bg(theme::white(0.08)).flex().items_center().justify_center().child(icon(if on { "checkCircle" } else { "link" }, 26.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(div().text_size(px(20.)).font_weight(FontWeight::BLACK).child("Simkl"))
                    .child(div().text_size(px(14.)).text_color(theme::label2()).child(status)),
            )
            .child(if on {
                small_btn("simkl-off".into(), if sure { "sure? disconnect" } else { "disconnect" }, false)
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
            ("refresh", "your history is never lost", "everything you finish is saved to your Simkl account. new PC, reinstall, a wiped drive: connect again and your watched ticks and progress come back."),
            ("bookmark", "one watchlist everywhere", "add something on couch and it's on Simkl's phone app and website too, and the other way round."),
            ("star", "your ratings stay yours", "what you rate on couch is kept on your Simkl profile, not just on this PC."),
            ("tv", "it counts what you watch elsewhere", "Simkl can track Netflix, Crunchyroll and others. those ticks show up here, so couch knows what you've already seen."),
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
                                    .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child(t))
                                    .child(div().text_size(px(14.)).line_height(px(20.)).text_color(theme::label2()).child(sub)),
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

    fn lights(&self, cur: &Value, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let paired = self.secrets["hue_username"].as_bool() == Some(true);
        let mut hue: Vec<AnyElement> = vec![];
        if !paired {
            hue.push(
                line(0)
                    .child(label("find your bridge", "press the round button on the bridge, then pick it here within 30 seconds"))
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
            hue.push(line(1).child(div().flex_1().h(px(40.)).px(px(12.)).flex().items_center().rounded(px(10.)).bg(theme::white(0.08)).child(self.hue_ip.clone())).into_any_element());
        } else {
            hue.push(self.switch_row("hue-on".into(), 0, "use Hue", "", "hue.enabled", &cur, cx));
            hue.push(self.choice_row("hue-mode".into(), 1, "during playback", "hue.playbackMode", vec![(json!("off"), "nothing".to_string()), (json!("dim"), "couch mode".to_string()), (json!("ambilight"), "match the picture".to_string())], &cur, cx));
            let groups: Vec<(Value, String)> = self.hue["groups"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|g| (g["id"].clone(), g["name"].as_str().unwrap_or("room").to_string()))
                .collect();
            if !groups.is_empty() {
                hue.push(self.choice_row("hue-room".into(), 2, "room", "hue.roomId", groups, &cur, cx));
            }
            let mode = get(&cur, "hue.playbackMode").as_str().unwrap_or("off").to_string();
            if mode == "ambilight" {
                let areas: Vec<(Value, String)> = self.hue["areas"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|a| (a["id"].clone(), format!("{} ({} lights)", a["name"].as_str().unwrap_or("area"), a["channels"].as_u64().unwrap_or(0))))
                    .collect();
                if !areas.is_empty() {
                    hue.push(self.choice_row("hue-area".into(), 3, "entertainment area", "hue.areaId", areas, &cur, cx));
                }
                hue.push(self.choice_row("hue-bri".into(), 4, "brightness", "hue.syncBrightness", vec![(json!(40.0), "40%".to_string()), (json!(60.0), "60%".to_string()), (json!(80.0), "80%".to_string()), (json!(100.0), "100%".to_string())], &cur, cx));
                let testing = self.testing;
                hue.push(
                    line(5)
                        .child(label("test", "the lights follow a few colours"))
                        .child(small_btn("hue-test".into(), if testing { "stop" } else { "start sync" }, testing).on_click(cx.listener(move |s, _, _, cx| {
                            s.testing = !s.testing;
                            let on = s.testing;
                            cx.spawn(async move |_, _| {
                                let _ = api::call::<Value>("hue_test", json!({ "on": on })).await;
                            })
                            .detach();
                            cx.notify();
                        })))
                        .into_any_element(),
                );
            } else if mode == "dim" {
                hue.push(self.choice_row("hue-dim".into(), 4, "dim to", "hue.dimBrightness", vec![(json!(0.0), "off".to_string()), (json!(10.0), "10%".to_string()), (json!(25.0), "25%".to_string()), (json!(40.0), "40%".to_string())], &cur, cx));
            }
            hue.push(self.switch_row("hue-restore".into(), 6, "restore lights afterwards", "", "hue.restoreAfter", &cur, cx));
        }
        vec![group(hue).into_any_element()]
    }

    fn storage(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mb = |k: &str| self.cache[k].as_f64().map(|b| format!("{:.0} MB", b / 1_048_576.)).unwrap_or_default();
        let total = ["images", "torrents", "thumbs", "bytes", "total"].iter().map(|k| mb(k)).find(|s| !s.is_empty()).unwrap_or_default();
        vec![group(vec![line(0)
            .child(label("cache", &if total.is_empty() { "pictures and bits of video couch keeps to be quick".to_string() } else { format!("{total} · pictures and bits of video couch keeps to be quick") }))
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
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .child(div().size(px(44.)).flex_none().rounded_full().overflow_hidden().bg(theme::white(0.1)).children(shown.map(|u| gpui::img(crate::net::face(&u, 44.)).size_full())))
                    .child(label("profile picture", if own.is_some() { "your own. friends and the crew see it" } else { "the one you had. pick your own any time" })),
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
                                        crate::Nav::toast("couldn't change it. try again".into(), cx);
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
                            // square, 512 px, JPEG: small enough to send, sharp enough anywhere
                            let made = cx.background_executor().spawn(async move { square_jpeg(&path) }).await;
                            let r = match made {
                                Ok(b64) => api::call::<Value>("crew_social", json!({ "method": "PUT", "path": "/v1/me/avatar", "body": { "data": b64, "type": "image/jpeg" } })).await.map_err(|e| e.to_string()),
                                Err(e) => Err(e),
                            };
                            let _ = cx.update(|cx| match r {
                                Ok(v) => {
                                    let u = v["avatar"].as_str().unwrap_or("").to_string();
                                    let _ = couch::state::get().core.db.set("own_pic", &u);
                                    crate::Nav::my_avatar(Some(u), cx);
                                    crate::Nav::toast("picture changed".into(), cx);
                                }
                                Err(e) => crate::Nav::toast(e, cx),
                            });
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

    fn about(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let me = self.secrets["couchUser"].clone();
        let name = me["name"].as_str().unwrap_or("").to_string();
        let pro = me["pro"].as_bool() == Some(true);
        let (sure_out, sure_rm) = (self.confirm_out, self.confirm_remove);
        let mode = crate::theme::text_mode();
        let text = line(0)
            .child(label("how text is drawn", "smooth is softest. its edges settle after a restart"))
            .child(div().flex().gap(px(4.)).p(px(3.)).rounded_full().bg(theme::white(0.08)).children([("auto", "auto"), ("sharp", "sharp"), ("smooth", "smooth")].into_iter().map(|(k, l)| {
                let on = mode == k;
                div()
                    .id(SharedString::from(format!("tm-{k}")))
                    .px(px(12.))
                    .h(px(30.))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .when(on, |d| d.bg(theme::text()).text_color(gpui::rgb(0x000000)))
                    .when(!on, |d| d.hover(|s| s.bg(theme::white(0.1))))
                    .on_click(cx.listener(move |_, _, window, cx| {
                        let _ = couch::state::get().core.db.set("gpui_text_mode", &k.to_string());
                        crate::theme::apply_text_mode(cx);
                        window.refresh();
                        cx.notify();
                    }))
                    .child(l)
            })))
            .into_any_element();
        vec![
            group(vec![
                line(0).child(label("midnite™ couch", &format!("version {}", crate::update::VERSION))).child(div().text_size(px(13.)).text_color(theme::label3()).child("updates install themselves")).into_any_element(),
                text,
                {
                    let on = couch::state::get().core.db.get::<bool>("gpui_intro_sound").unwrap_or(true);
                    line(0)
                        .id("intro-sound")
                        .cursor_pointer()
                        .hover(|s| s.bg(theme::white(0.03)))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            let _ = couch::state::get().core.db.set("gpui_intro_sound", &!on);
                            cx.notify();
                        }))
                        .child(label("intro sound", "when couch opens"))
                        .child(toggle(on))
                        .into_any_element()
                },
            ])
            .into_any_element(),
            caption("account").into_any_element(),
            group(vec![self.picture_row(cx), line(0)
                .child(label(if name.is_empty() { "you" } else { &name }, if pro { "signed in · couch Pro" } else { "signed in with Apple or Google" }))
                .child(small_btn("sign-out".into(), if sure_out { "sure? sign out" } else { "sign out" }, false).on_click(cx.listener(|s, _, _, cx| {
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
                .into_any_element()])
            .into_any_element(),
            caption("this PC").into_any_element(),
            group(vec![line(0)
                .child(label("remove couch", if sure_rm { "sure? click again. your lists, ratings and sign-ins are kept" } else { "takes the app off this PC" }))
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
        let cur = serde_json::to_value(couch::state::get().core.settings()).unwrap_or_default();
        let q = self.find.read(cx).content.trim().to_lowercase();
        let tab = self.tab;

        // ---- the section list
        let side = div()
            .flex_none()
            .w(px(250.))
            .h_full()
            .pt(px(96.))
            .pb(px(28.))
            .pl(px(g))
            .flex()
            .flex_col()
            .gap(px(3.))
            .child(div().flex_none().mb(px(14.)).text_size(px(34.)).font_weight(FontWeight::BLACK).child("settings"))
            .child(
                div()
                    .flex_none()
                    .mb(px(12.))
                    .h(px(42.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded_full()
                    .bg(theme::white(0.07))
                    .border_1()
                    .border_color(theme::white(0.06))
                    .text_size(px(15.))
                    .child(icon("search", 17.).text_color(theme::label3()))
                    .child(div().flex_1().min_w_0().child(self.find.clone())),
            )
            .children(TABS.iter().enumerate().map(|(i, (t, name, ic, _))| {
                let on = q.is_empty() && *t == tab;
                let t = *t;
                div()
                    .id(("set-tab", i))
                    .flex_none()
                    .h(px(42.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .rounded(px(12.))
                    .cursor_pointer()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if on { theme::text() } else { theme::label2() })
                    .when(on, |d| d.bg(theme::white(0.09)))
                    .hover(|s| s.bg(theme::white(0.06)))
                    .on_click(cx.listener(move |s, _, _, cx| s.go(t, cx)))
                    .child(icon(ic, 19.).text_color(if on { theme::text() } else { theme::label3() }))
                    .child(name.to_string())
            }))
            .child(div().flex_1())
            .child(div().flex_none().px(px(12.)).text_size(px(13.)).text_color(theme::label3()).child(format!("couch {}", crate::update::VERSION)));

        // ---- what's chosen (or what was found)
        let mut body: Vec<AnyElement> = vec![];
        if q.is_empty() {
            let (_, name, _, about) = TABS.iter().find(|t| t.0 == tab).copied().unwrap_or(TABS[0]);
            body.push(
                div()
                    .flex_none()
                    .mb(px(6.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(div().text_size(px(26.)).font_weight(FontWeight::BLACK).child(name))
                    .child(div().text_size(px(15.)).text_color(theme::label2()).child(about))
                    .into_any_element(),
            );
            match tab {
                Tab::Simkl => body.extend(self.simkl(&cur, cx)),
                Tab::Lights => body.extend(self.lights(&cur, cx)),
                Tab::Storage => body.extend(self.storage(cx)),
                Tab::About => body.extend(self.about(cx)),
                Tab::Subtitles => {
                    body.extend(self.sub_look(cx));
                    let mut rows = self.plain(Tab::Subtitles, "", &cur, cx);
                    let at = rows.len().min(4);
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
                                .child(label("progress bar", "how the bar under the film fills"))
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
                                                .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(if on { theme::text() } else { theme::label2() }).child(l))
                                                // these follow what's on: a small mark says so
                                                .when(crate::views::player::bar_dynamic(k), |d| {
                                                    d.child(div().text_size(px(12.)).font_weight(FontWeight::BOLD).text_color(tc[0]).child("✦"))
                                                }),
                                        )
                                })))
                                .into_any_element(),
                        );
                        let on = couch::state::get().core.db.get::<bool>("gpui_immersive").unwrap_or(true);
                        rows.insert(
                            1,
                            line(0)
                                .id("immersive")
                                .cursor_pointer()
                                .hover(|s| s.bg(theme::white(0.03)))
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    let _ = couch::state::get().core.db.set("gpui_immersive", &!on);
                                    cx.notify();
                                }))
                                .child(label("ambient mode", "the film's light glows softly into the black bars, live"))
                                .child(toggle(on))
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
                        group(vec![line(0)
                            .id(("set-goto", i))
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::white(0.03)))
                            .on_click(cx.listener(move |s, _, _, cx| s.go(t, cx)))
                            .child(icon(ic, 20.))
                            .child(label(&format!("open {name}"), about))
                            .child(icon("chevron", 16.).text_color(theme::label3()))
                            .into_any_element()])
                        .into_any_element(),
                    );
                }
            }
            if !any {
                body.push(div().flex_none().pt(px(40.)).text_size(px(17.)).text_color(theme::label2()).child(format!("nothing called \"{q}\"")).into_any_element());
            }
        }
        let page = div()
            .id("settings")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(crate::ui::smooth::wheel(&self.scroll, "settings"))
            .pt(px(104.))
            .pl(px(44.))
            .pr(px(g))
            .child(div().max_w(px(760.)).flex().flex_col().gap(px(12.)).children(body).child(div().flex_none().h(px(80.))));
        div().size_full().flex().child(side).child(page)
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
