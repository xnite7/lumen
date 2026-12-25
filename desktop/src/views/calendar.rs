//! The release calendar: what's coming, day by day — next episodes of what
//! you watch, films on your list, things from who you follow, and the big
//! releases (switch those off up top).
use crate::api::{self, Meta};
use crate::theme;
use gpui::{div, prelude::*, px, Context, FontWeight, ScrollHandle, Window};
use serde_json::{json, Value};

pub struct Calendar {
    items: Option<Vec<Value>>,
    hits: bool,
    mine_only: bool,
    scroll: ScrollHandle,
}

impl Calendar {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let hits = couch::state::get().core.settings().general.calendar_hits;
        let me = Self { items: None, hits, mine_only: false, scroll: ScrollHandle::new() };
        Self::load(hits, cx);
        me
    }
    fn load(hits: bool, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let r = api::call::<Vec<Value>>("calendar_get", json!({ "hits": hits })).await.unwrap_or_default();
            let _ = this.update(cx, |c, cx| {
                c.items = Some(r);
                cx.notify();
            });
        })
        .detach();
    }
}

/// The first thing of yours that's still to come: its title, and "S2 E4, tomorrow"
pub fn first(items: &[Value]) -> Option<(Meta, String)> {
    let today = couch::integrations::tmdb::today_str();
    let i = items.iter().filter(|i| i["source"] != "hit" && i["date"].as_str().unwrap_or("") >= today.as_str()).min_by_key(|i| i["date"].as_str().unwrap_or("").to_string())?;
    let t = |k: &str| i[k].as_str().map(String::from);
    let m = Meta { id: t("imdb").or(t("id")).unwrap_or_default(), kind: t("type").unwrap_or("movie".into()), name: t("name").unwrap_or_default(), poster: t("poster"), background: t("still").or(t("background")), ..Default::default() };
    let day = day_name(i["date"].as_str()?, &today);
    let day = if matches!(day.as_str(), "Today" | "Tomorrow") { day.to_lowercase() } else { day };
    let words = [m.name.clone(), [t("label").unwrap_or_default(), day].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")].join("  ·  ");
    Some((m, words))
}

fn day_name(d: &str, today: &str) -> String {
    if d == today {
        return "Today".into();
    }
    let tomorrow = couch::integrations::tmdb::day_str(1);
    if d == tomorrow {
        return "Tomorrow".into();
    }
    for k in 2..7 {
        if d == couch::integrations::tmdb::day_str(k) {
            return weekday(d);
        }
    }
    format!("{} {}", weekday(d), &d[5..].replace('-', "/"))
}

fn weekday(d: &str) -> String {
    // Zeller-ish: days since 1970-01-01 (a Thursday)
    let p: Vec<i64> = d.split('-').filter_map(|x| x.parse().ok()).collect();
    if p.len() != 3 {
        return d.into();
    }
    let (y, m, dd) = (p[0], p[1], p[2]);
    let a = (14 - m) / 12;
    let yy = y + 4800 - a;
    let mm = m + 12 * a - 3;
    let jdn = dd + (153 * mm + 2) / 5 + 365 * yy + yy / 4 - yy / 100 + yy / 400 - 32045;
    ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"][(jdn % 7) as usize].into()
}

impl Render for Calendar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let g = theme::GUTTER;
        let today = couch::integrations::tmdb::today_str();
        let mine_only = self.mine_only;
        let hits = self.hits;
        let toggle = |id: &'static str, label: &str, on: bool| {
            div()
                .id(id)
                .px(px(16.))
                .h(px(38.))
                .flex()
                .items_center()
                .rounded_full()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .when(on, |d| d.bg(theme::text()).text_color(gpui::rgb(0x000000)))
                .when(!on, |d| d.bg(theme::white(0.1)).hover(|s| s.bg(theme::white(0.18))))
                .child(label.to_string())
        };
        let mut page = div()
            .id("calendar")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(crate::ui::smooth::wheel(&self.scroll, "calendar"))
            .pt(px(96.))
            .px(px(g))
            .flex()
            .flex_col()
            .gap(px(18.))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_size(px(15.)).text_color(theme::label2()).child("New episodes and releases, day by day"))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(toggle("cal-all", "Everything", !mine_only).on_click(cx.listener(|c, _, _, cx| {
                                c.mine_only = false;
                                cx.notify();
                            })))
                            .child(toggle("cal-mine", "Just mine", mine_only).on_click(cx.listener(|c, _, _, cx| {
                                c.mine_only = true;
                                cx.notify();
                            })))
                            .child(toggle("cal-hits", if hits { "Big releases: on" } else { "Big releases: off" }, hits).on_click(cx.listener(|c, _, _, cx| {
                                c.hits = !c.hits;
                                let on = c.hits;
                                let core = couch::state::get().core.clone();
                                core.settings.write().general.calendar_hits = on;
                                let snap = core.settings();
                                let _ = core.db.set("settings", &snap);
                                c.items = None;
                                Self::load(on, cx);
                                cx.notify();
                            }))),
                    ),
            );
        let Some(items) = &self.items else {
            return page.child(div().text_color(theme::label2()).child("Loading…"));
        };
        let shown: Vec<&Value> = items.iter().filter(|i| i["date"].as_str().unwrap_or("") >= today.as_str() && (!mine_only || i["source"] != "hit")).collect();
        if shown.is_empty() {
            return page.child(div().text_color(theme::label2()).child("Nothing on the calendar yet. Add shows to your list or follow a studio."));
        }
        let mut days: Vec<(String, Vec<&Value>)> = vec![];
        for i in shown {
            let d = i["date"].as_str().unwrap_or("").to_string();
            match days.last_mut() {
                Some((k, l)) if *k == d => l.push(i),
                _ => days.push((d, vec![i])),
            }
        }
        for (d, list) in days {
            page = page
                .child(
                    div()
                        .flex_none()
                        .mt(px(12.))
                        .text_size(px(24.))
                        .font_weight(FontWeight::BOLD)
                        .when(d == today, |x| x.text_color(theme::lamp()))
                        .child(day_name(&d, &today)),
                )
                .child(div().flex_none().flex().flex_wrap().gap_x(px(12.)).gap_y(px(22.)).children(list.into_iter().enumerate().map(|(n, i)| {
                    let art = i["still"].as_str().map(|s| s.to_string()).or(i["background"].as_str().map(|s| s.to_string())).or(i["poster"].as_str().map(|s| s.to_string()));
                    let m = Meta {
                        id: i["imdb"].as_str().or(i["id"].as_str()).unwrap_or("").into(),
                        kind: i["type"].as_str().unwrap_or("movie").into(),
                        name: i["name"].as_str().unwrap_or("").into(),
                        poster: i["poster"].as_str().map(|s| s.into()),
                        background: i["background"].as_str().map(|s| s.into()),
                        ..Default::default()
                    };
                    let ep = i["episode"].as_str().filter(|e| !e.starts_with("Episode ")).map(|e| format!(" · {e}")).unwrap_or_default();
                    crate::ui::poster::wide(
                        format!("cal/{d}/{n}/{}", m.id),
                        &m,
                        crate::ui::poster::Wide { top: Some(m.name.clone()), sub: Some(format!("{}{ep}", i["label"].as_str().unwrap_or(""))), pic: art, ..Default::default() },
                    )
                })));
        }
        page.child(div().h(px(80.)))
    }
}

/// "2026-12-25" as "25 Dec" (with the year when it isn't this one)
pub fn pretty(d: &str) -> String {
    const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let p: Vec<&str> = d.split('-').collect();
    let (Some(y), Some(m), Some(day)) = (p.first(), p.get(1).and_then(|m| m.parse::<usize>().ok()).and_then(|m| M.get(m.wrapping_sub(1))), p.get(2).and_then(|d| d.parse::<u32>().ok())) else { return d.to_string() };
    if couch::integrations::tmdb::today_str().starts_with(y) { format!("{day} {m}") } else { format!("{day} {m} {y}") }
}
