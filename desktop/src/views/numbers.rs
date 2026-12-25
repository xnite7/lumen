//! The player in numbers (N): what the picture and the sound really are, whether the graphics card
//! keeps up, how much is loaded. And its keys (?).
use crate::theme;
use gpui::{div, prelude::*, px, AnyElement, App, Context, FontWeight, Global, Window};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
enum Show {
    Nothing,
    Numbers,
    Keys,
}

pub struct Numbers {
    show: Show,
    said: Value,
    turn: u64,
}
pub struct Handle(pub gpui::Entity<Numbers>);
impl Global for Handle {}
pub fn get(cx: &App) -> gpui::Entity<Numbers> {
    cx.global::<Handle>().0.clone()
}

pub fn init(cx: &mut App) {
    let pb = crate::playback::get(cx);
    let n = cx.new(|cx| {
        cx.observe(&pb, |v: &mut Numbers, pb, cx| {
            if !pb.read(cx).open && v.show != Show::Nothing {
                (v.show, v.said) = (Show::Nothing, Value::Null);
                cx.notify();
            }
        })
        .detach();
        Numbers { show: Show::Nothing, said: Value::Null, turn: 0 }
    });
    cx.set_global(Handle(n));
}

pub fn on(cx: &App) -> bool {
    get(cx).read(cx).show == Show::Numbers
}
pub fn toggle(keys: bool, cx: &mut App) {
    get(cx).update(cx, |v, cx| {
        let want = if keys { Show::Keys } else { Show::Numbers };
        v.show = if v.show == want { Show::Nothing } else { want };
        v.turn += 1;
        let turn = v.turn;
        cx.notify();
        if v.show != Show::Numbers {
            return;
        }
        cx.spawn(async move |this, cx| loop {
            let r = numbers().await;
            let still = this.update(cx, |v, cx| {
                if v.turn != turn {
                    return false;
                }
                v.said = r;
                cx.notify();
                true
            });
            if !still.unwrap_or(false) {
                return;
            }
            crate::timer::after(Duration::from_millis(900)).await;
        })
        .detach();
    });
}

async fn numbers() -> Value {
    #[cfg(feature = "trial")]
    if let Some(v) = crate::trial::pretend("numbers", &Value::Null).filter(|_| crate::trial::PRETEND.load(std::sync::atomic::Ordering::Relaxed)) {
        return v;
    }
    crate::api::call::<Value>("player_cmd", json!({ "cmd": "numbers", "args": {} })).await.unwrap_or(Value::Null)
}

fn rate(bits: f64) -> Option<String> {
    (bits > 1000.).then(|| if bits >= 950_000. { format!("{:.1} Mb/s", bits / 1e6) } else { format!("{:.0} kb/s", bits / 1e3) })
}

/// how the codec is called by people
fn codec(c: &str) -> String {
    let l = c.to_ascii_lowercase();
    for (k, name) in [("hevc", "HEVC"), ("h265", "HEVC"), ("h264", "H.264"), ("av1", "AV1"), ("vp9", "VP9"), ("mpeg4", "MPEG-4"), ("eac3", "Dolby Digital+"), ("ac3", "Dolby Digital"), ("truehd", "Dolby TrueHD"), ("dts", "DTS"), ("aac", "AAC"), ("opus", "Opus"), ("flac", "FLAC"), ("mp3", "MP3")] {
        if l.starts_with(k) {
            return name.into();
        }
    }
    c.to_uppercase()
}

fn range(gamma: &str, prim: &str, dv: bool) -> &'static str {
    match (gamma, prim) {
        _ if dv => "Dolby Vision",
        ("pq", _) => "HDR10",
        ("hlg", _) => "HLG",
        (_, "bt.2020") => "Wide colour",
        _ => "SDR",
    }
}

fn rows(v: &Value) -> Vec<(&'static str, String)> {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let n = |k: &str| v[k].as_f64().unwrap_or(0.);
    let join = |l: Vec<Option<String>>| l.into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ·  ");
    let mut out = vec![];
    if n("w") > 0. {
        let bits = n("bits");
        out.push(("Picture", join(vec![Some(format!("{} × {}", n("w"), n("h"))), Some(codec(&s("vcodec"))), (bits > 0.).then(|| format!("{bits} bit")), Some(range(&s("gamma"), &s("prim"), v["dv"].as_bool() == Some(true)).into())])));
        out.push(("Frames", join(vec![(n("fps") > 0.).then(|| format!("{} a second", (n("fps") * 1000.).round() / 1000.)), rate(n("vrate"))])));
        out.push(("Screen", join(vec![Some(format!("{} × {}", n("ow"), n("oh"))), (n("hz") > 0.).then(|| format!("{:.0} Hz", n("hz"))), v["sharp"].as_bool().filter(|x| *x).map(|_| "made sharper".into())])));
        out.push(("Decoded by", if s("hw").is_empty() || s("hw") == "no" { "the processor".into() } else { "the graphics card".into() }));
        let late = n("drops");
        out.push(("Dropped", if late < 1. { "none".into() } else { format!("{late} frames") }));
    }
    if !s("acodec").is_empty() {
        let ch = match n("ch") as i64 {
            1 => "mono".into(),
            2 => "stereo".into(),
            6 => "5.1".into(),
            8 => "7.1".into(),
            c => format!("{c} channels"),
        };
        out.push(("Sound", join(vec![Some(codec(&s("acodec"))), Some(ch), rate(n("arate"))])));
    }
    out.push(("Loaded", join(vec![Some(format!("{:.0} seconds ahead", n("ahead").max(0.))), rate(n("net") * 8.)])));
    out
}

const KEYS: &[(&str, &str)] = &[
    ("Space", "Play and pause. Held: 2×"),
    ("← →", "5 seconds back and forward"),
    ("J L", "Your own jump back and forward"),
    ("↑ ↓", "Louder and quieter"),
    ("M", "Mute"),
    ("F", "Full screen"),
    ("P", "Small window in the corner"),
    ("C", "Clip this moment"),
    ("V", "Held: talk to the couch"),
    ("N", "What's playing, in numbers"),
    ("?", "These keys"),
    ("Esc", "Back"),
];

fn panel(title: &str, lines: Vec<AnyElement>) -> AnyElement {
    div()
        .absolute()
        .top(px(84.))
        .left(px(theme::GUTTER))
        .occlude()
        .p(px(18.))
        .rounded(px(18.))
        .bg(gpui::rgba(0x101012e0))
        .shadow(vec![gpui::BoxShadow { color: theme::black(0.4), offset: gpui::point(px(0.), px(8.)), blur_radius: px(26.), spread_radius: px(0.), inset: false }])
        .flex()
        .flex_col()
        .gap(px(7.))
        .child(div().mb(px(4.)).text_size(px(15.5)).font_weight(FontWeight::BOLD).child(title.to_string()))
        .children(lines)
        .into_any_element()
}

impl Render for Numbers {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let line = |a: &str, b: String, w: f32, strong: bool| {
            div()
                .flex()
                .text_size(px(13.5))
                .line_height(px(20.))
                .child(div().flex_none().w(px(w)).text_color(if strong { theme::white(0.95) } else { theme::white(0.5) }).when(strong, |d| d.font_weight(FontWeight::SEMIBOLD)).child(a.to_string()))
                .child(div().whitespace_nowrap().text_color(theme::white(if strong { 0.72 } else { 0.92 })).child(b))
                .into_any_element()
        };
        match self.show {
            Show::Nothing => div().into_any_element(),
            Show::Numbers if self.said.is_null() => div().into_any_element(),
            Show::Numbers => panel("In numbers", rows(&self.said).into_iter().map(|(a, b)| line(a, b, 92., false)).collect()),
            Show::Keys => panel("Keys", KEYS.iter().map(|(a, b)| line(a, b.to_string(), 70., true)).collect()),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    #[test]
    fn said_plainly() {
        let v = json!({ "w": 3840, "h": 1600, "vcodec": "hevc (Main 10)", "bits": 10, "gamma": "pq", "prim": "bt.2020", "fps": 23.976023, "vrate": 18_420_000., "ow": 2560, "oh": 1440, "hz": 144., "hw": "d3d11va", "drops": 0, "acodec": "eac3", "ch": 6, "arate": 640_000., "ahead": 61.7, "net": 5_600_000. });
        let r = super::rows(&v);
        let of = |k: &str| r.iter().find(|x| x.0 == k).unwrap().1.clone();
        assert_eq!(of("Picture"), "3840 × 1600  ·  HEVC  ·  10 bit  ·  HDR10");
        assert_eq!(of("Frames"), "23.976 a second  ·  18.4 Mb/s");
        assert_eq!(of("Sound"), "Dolby Digital+  ·  5.1  ·  640 kb/s");
        assert_eq!(of("Dropped"), "none");
        assert_eq!(of("Decoded by"), "the graphics card");
        // nothing known yet: nothing made up
        assert_eq!(super::rows(&json!({ "ahead": 0. })).len(), 1);
    }
}
