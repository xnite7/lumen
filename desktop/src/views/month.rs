//! Your month: what you watched, a month at a time (from every device of yours), and a card of it to
//! paste anywhere.
use crate::api;
use crate::theme;
use crate::ui::{bits, poster, spring};
use gpui::{div, prelude::*, px, Context, FontWeight, ScrollHandle, Window};
use serde_json::{json, Value};
use std::sync::Arc;

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

pub struct Month {
    pub open: bool,
    year: i32,
    /// 1..=12
    month: u32,
    rows: Option<Vec<Value>>,
    card: Option<(Arc<gpui::Image>, Vec<u8>)>,
    scroll: ScrollHandle,
}

/// this month, counted from year 0
fn this_month() -> i32 {
    use chrono::Datelike;
    let now = chrono::Local::now();
    now.year() * 12 + now.month() as i32 - 1
}

impl Month {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { open: false, year: 2026, month: 1, rows: None, card: None, scroll: ScrollHandle::new() }
    }

    /// Open on the month that just ended (in its first week), else this one.
    pub fn show(&mut self, cx: &mut Context<Self>) {
        use chrono::Datelike;
        self.set(this_month() - (chrono::Local::now().day() <= 7) as i32, 0, cx);
        self.open = true;
        spring::set("month~open", 0.);
    }
    pub fn shut(&mut self, cx: &mut Context<Self>) {
        self.open = false;
        cx.notify();
    }

    pub fn shift(&mut self, by: i32, cx: &mut Context<Self>) {
        let now = self.year * 12 + self.month as i32 - 1;
        let to = (now + by).min(this_month());
        if to != now {
            self.set(to, by, cx);
        }
    }
    fn set(&mut self, i: i32, from: i32, cx: &mut Context<Self>) {
        self.year = i.div_euclid(12);
        self.month = (i.rem_euclid(12) + 1) as u32;
        self.rows = None;
        self.card = None;
        self.scroll.set_offset(gpui::point(px(0.), px(0.)));
        // (the next one comes in from its side)
        spring::set("month~x", from.signum() as f32);
        let (y, m) = (self.year, self.month);
        cx.spawn(async move |this, cx| {
            let rows = month_of(year(y).await, y, m);
            let _ = this.update(cx, |me, cx| {
                if (me.year, me.month) == (y, m) {
                    me.rows = Some(rows.clone());
                    cx.notify();
                }
            });
            let made = if rows.is_empty() { None } else { card(y, m, rows).await };
            let _ = this.update(cx, |me, cx| {
                if (me.year, me.month) == (y, m) {
                    me.card = made.map(|b| (Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, b.clone())), b));
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn file_name(&self) -> String {
        format!("couch-{}-{:02}.png", self.year, self.month)
    }
}

/// one month out of a year: finished first, then the newest
fn month_of(rows: Vec<Value>, year: i32, month: u32) -> Vec<Value> {
    let pre = format!("{year:04}-{month:02}");
    let mut rows: Vec<Value> = rows.into_iter().filter(|r| r["at"].as_str().map_or(false, |a| a.starts_with(&pre))).collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r["at"].as_str().unwrap_or("").to_string()));
    rows
}
fn plural(n: usize, one: &str) -> String {
    format!("{one}{}", if n == 1 { "" } else { "s" })
}

/// everything watched in a year, on any device: one row a title
pub async fn year(y: i32) -> Vec<Value> {
    api::call::<Vec<Value>>("wrapped_data", json!({ "year": y })).await.unwrap_or_default()
}
/// about how long all of it took
pub fn minutes(rows: &[Value]) -> i64 {
    rows.iter()
        .map(|r| {
            r["watchedMinutes"].as_i64().filter(|m| *m > 0).unwrap_or_else(|| {
                let m = r["minutes"].as_i64().unwrap_or(if r["type"] == "movie" { 110 } else { 40 });
                if r["type"] == "series" { m * r["eps"].as_i64().unwrap_or(1).max(1) } else { m }
            })
        })
        .sum()
}

/// The card: how much, and what.
async fn card(year: i32, month: u32, rows: Vec<Value>) -> Option<Vec<u8>> {
    let films = rows.iter().filter(|r| r["type"] == "movie").count();
    let core = couch::state::get().core.clone();
    let mut posters: Vec<String> = vec![];
    for u in rows.iter().map(super::couch::meta_of).filter_map(|m| poster::poster_url(&m)).take(9) {
        if posters.len() == 6 {
            break;
        }
        let (c, u) = (core.clone(), api::sized(&u, "w342"));
        if let Ok(Ok((b, _))) = couch::rt::spawn(async move { couch::images::load(&c, &u).await }).await {
            if let Ok(im) = image::load_from_memory(&b) {
                let im = im.resize_to_fill(300, 450, image::imageops::FilterType::CatmullRom);
                let mut out = std::io::Cursor::new(Vec::new());
                if im.to_rgb8().write_to(&mut out, image::ImageFormat::Jpeg).is_ok() {
                    use base64::Engine;
                    posters.push(base64::engine::general_purpose::STANDARD.encode(out.into_inner()));
                }
            }
        }
    }
    let me: Value = core.db.get("couch_user").unwrap_or_default();
    let who = me["name"].as_str().unwrap_or("").to_string();
    let svg = svg(year, month, rows.len(), films, minutes(&rows) / 60, &posters, &who);
    couch::rt::spawn_blocking(move || render(&svg)).await.ok().flatten()
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn svg(year: i32, month: u32, titles: usize, films: usize, hours: i64, posters: &[String], who: &str) -> String {
    use base64::Engine;
    let (w, h) = (1200, 630);
    let name = MONTHS[(month as usize - 1) % 12];
    let shows = titles - films.min(titles);
    let mark = crate::assets::bytes("brand/nav-mark.png").map(|b| base64::engine::general_purpose::STANDARD.encode(b)).unwrap_or_default();
    let t = |x: i32, y: i32, size: i32, weight: i32, a: f32, s: &str| format!(r##"<text x="{x}" y="{y}" font-family="Inter" font-weight="{weight}" font-size="{size}" fill="#ffffff" fill-opacity="{a}">{}</text>"##, esc(s));
    let mut s = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}" viewBox="0 0 {w} {h}">
<rect width="{w}" height="{h}" fill="#000000"/><rect x="24" y="24" width="{}" height="{}" rx="40" fill="#141414"/>
<image x="72" y="66" width="84" height="48" href="data:image/png;base64,{mark}"/>"##,
        w - 48,
        h - 48
    );
    s.push_str(&t(176, 101, 32, 700, 1., name));
    s.push_str(&t(176 + (name.len() as i32 * 19) + 14, 101, 32, 500, 0.45, &year.to_string()));
    s.push_str(&t(66, 372, 190, 800, 1., &titles.to_string()));
    s.push_str(&t(74, 428, 33, 600, 0.75, &format!("{} · ~{hours} {}", plural(titles, "title"), plural(hours as usize, "hour"))));
    s.push_str(&t(74, 470, 27, 500, 0.45, &format!("{films} {} · {shows} {}", plural(films, "movie"), plural(shows, "show"))));
    s.push_str(&t(74, 556, 28, 700, 1., who));
    s.push_str(&format!(r##"<text x="1126" y="556" text-anchor="end" font-family="Inter" font-weight="500" font-size="25" fill="#ffffff" fill-opacity="0.45">midnite™ couch</text>"##));
    // the posters, fanned out from the right
    let n = posters.len().min(6);
    let (pw, ph) = (178., 267.);
    for i in (0..n).rev() {
        let x = 1110. - pw - (n - 1 - i) as f32 * 92.;
        let y = 170. + (i as f32 - (n as f32 - 1.) / 2.).abs() * 7.;
        let turn = (i as f32 - (n as f32 - 1.) / 2.) * 3.2;
        s.push_str(&format!(
            r##"<g transform="rotate({turn} {} {})"><clipPath id="c{i}"><rect x="{x}" y="{y}" width="{pw}" height="{ph}" rx="14"/></clipPath><rect x="{}" y="{}" width="{}" height="{}" rx="17" fill="#141414"/><image x="{x}" y="{y}" width="{pw}" height="{ph}" preserveAspectRatio="xMidYMid slice" clip-path="url(#c{i})" href="data:image/jpeg;base64,{}"/></g>"##,
            x + pw / 2.,
            y + ph,
            x - 4.,
            y - 4.,
            pw + 8.,
            ph + 8.,
            posters[i]
        ));
    }
    s.push_str("</svg>");
    s
}

/// SVG to PNG, with couch's own fonts
pub(crate) fn render(svg: &str) -> Option<Vec<u8>> {
    let mut opt = resvg::usvg::Options::default();
    let mut db = resvg::usvg::fontdb::Database::new();
    for f in ["fonts/Inter-ExtraBold.ttf", "fonts/Inter-Bold.ttf", "fonts/Inter-SemiBold.ttf", "fonts/Inter-Medium.ttf", "fonts/Satoshi-Black.ttf", "fonts/Satoshi-Bold.ttf", "fonts/Satoshi-Medium.ttf", "fonts/Satoshi-Regular.ttf"] {
        if let Some(b) = crate::assets::bytes(f) {
            db.load_font_data(b.to_vec());
        }
    }
    opt.fontdb = Arc::new(db);
    let tree = resvg::usvg::Tree::from_str(svg, &opt).ok()?;
    let size = tree.size().to_int_size();
    let mut pm = resvg::tiny_skia::Pixmap::new(size.width(), size.height())?;
    resvg::render(&tree, resvg::tiny_skia::Transform::default(), &mut pm.as_mut());
    pm.encode_png().ok()
}

impl Render for Month {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let k = spring::to("month~open", if self.open { 1. } else { 0. }, 0.36, 0.95);
        if !self.open && k < 0.01 {
            return div().into_any_element();
        }
        let vw = f32::from(window.viewport_size().width);
        let room = (vw - theme::GUTTER * 2.).min(1240.);
        let slide = spring::to("month~x", 0., 0.38, 0.86);
        let last = self.year * 12 + self.month as i32 - 1 >= this_month();
        let rows = self.rows.clone().unwrap_or_default();
        let films = rows.iter().filter(|r| r["type"] == "movie").count();
        let hours = minutes(&rows) / 60;
        let tile = |n: String, l: String| {
            div().flex_1().px(px(20.)).py(px(15.)).rounded(px(16.)).bg(gpui::rgb(0x1c1c1c)).child(div().text_size(px(30.)).line_height(px(36.)).font_weight(FontWeight::BOLD).child(n)).child(div().text_size(px(14.)).text_color(theme::label2()).child(l))
        };
        let titles: Vec<crate::api::Meta> = rows.iter().map(super::couch::meta_of).filter(|m| !m.id.is_empty()).collect();
        let body = if self.rows.is_none() {
            div().into_any_element()
        } else if rows.is_empty() {
            super::couch::quiet("Nothing watched yet", "What you watch, on any of your devices, shows up here.")
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(22.))
                .child(div().flex().gap(px(12.)).child(tile(rows.len().to_string(), plural(rows.len(), "title"))).child(tile(films.to_string(), plural(films, "movie"))).child(tile((rows.len() - films).to_string(), plural(rows.len() - films, "show"))).child(tile(format!("~{hours}"), plural(hours as usize, "hour"))))
                .child(poster::wall("month", &titles, room))
                .into_any_element()
        };
        let head = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(bits::round("month-prev", "i-left", 42., Some(bits::Look::Glass)).on_click(cx.listener(|m, _, _, cx| m.shift(-1, cx))))
            .child(div().when(last, |d| d.opacity(0.35)).child(bits::round("month-next", "i-right", 42., Some(bits::Look::Glass)).on_click(cx.listener(|m, _, _, cx| m.shift(1, cx)))))
            .child(div().ml(px(8.)).flex().items_baseline().gap(px(12.)).text_size(px(34.)).line_height(px(42.)).font_weight(FontWeight::BOLD).child(MONTHS[(self.month as usize - 1) % 12]).child(div().text_color(theme::label3()).child(self.year.to_string())))
            .child(div().flex_1())
            .when(self.card.is_some(), |d| {
                d.child(bits::pill("month-copy", Some("i-share"), "Copy as a Card", bits::Look::White, 42.).on_click(cx.listener(|m, _, _, cx| {
                    if let Some((c, _)) = &m.card {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_image(c));
                        crate::Nav::toast("Copied. Paste it anywhere".into(), cx);
                    }
                })))
                .child(bits::pill("month-save", None, "Save", bits::Look::Card, 42.).on_click(cx.listener(|m, _, _, cx| {
                    let Some((_, b)) = m.card.clone() else { return };
                    let dir = dirs::picture_dir().unwrap_or_else(std::env::temp_dir).join("couch");
                    let ok = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join(m.file_name()), b)).is_ok();
                    crate::Nav::toast(if ok { format!("In your Pictures, in couch: {}", m.file_name()) } else { "Couldn't save it".into() }, cx);
                })))
            })
            .child(bits::round("month-close", "i-x", 42., Some(bits::Look::Glass)).on_click(cx.listener(|m, _, _, cx| m.shut(cx))));
        div()
            .id("month")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .bg(theme::bg())
            .opacity(spring::cl(k * 1.4))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(crate::ui::smooth::wheel(&self.scroll, "month"))
            .child(
                div()
                    .relative()
                    .top(px(26. * (1. - k)))
                    .mx_auto()
                    .w(px(room))
                    .pt(px(64.))
                    .pb(px(80.))
                    .flex()
                    .flex_col()
                    .gap(px(24.))
                    .child(head)
                    .child(div().relative().left(px(slide * 70.)).opacity(spring::cl(1. - slide.abs() * 1.2)).child(body)),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn card_renders() {
        use base64::Engine;
        let im = image::RgbImage::from_fn(300, 450, |x, y| image::Rgb([(x / 2) as u8, (y / 2) as u8, 120]));
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(im).write_to(&mut out, image::ImageFormat::Jpeg).unwrap();
        let p = base64::engine::general_purpose::STANDARD.encode(out.into_inner());
        let ps = vec![p; 6];
        let s = super::svg(2026, 10, 14, 5, 41, &ps, "sultan saud");
        let png = super::render(&s).expect("renders");
        std::fs::write("/tmp/month-card.png", &png).ok();
        assert!(png.len() > 10_000);
    }
}
