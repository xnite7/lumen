//! A person: photo, the facts, the bio, and what they've been in.
use crate::api::{self, Meta};
use crate::theme;
use crate::ui::{bits, poster, spring};
use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, ObjectFit, ScrollHandle, Window};
use crate::ui::img;
use serde_json::{json, Value};

pub struct Person {
    pub key: String,
    name: String,
    data: Option<Value>,
    scroll: ScrollHandle,
}

impl Person {
    pub fn new(name: String, tmdb_id: Option<u64>, cx: &mut Context<Self>) -> Self {
        let n = name.clone();
        cx.spawn(async move |this, cx| {
            let r = api::call::<Value>("person_get", json!({ "name": n, "tmdbId": tmdb_id, "adult": false })).await.unwrap_or_default();
            let _ = this.update(cx, |p, cx| {
                p.data = Some(r);
                cx.notify();
            });
        })
        .detach();
        Self { key: format!("{name}{tmdb_id:?}"), name, data: None, scroll: ScrollHandle::new() }
    }
}

/// "2 September 1964 (62)"
fn born(day: &str, died: Option<&str>) -> Option<String> {
    let p: Vec<i32> = day.split('-').filter_map(|x| x.parse().ok()).collect();
    let [y, m, d] = p.as_slice() else { return None };
    const M: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let end: Vec<i32> = match died {
        Some(x) => x.split('-').filter_map(|x| x.parse().ok()).collect(),
        None => couch::integrations::tmdb::today_str().split('-').filter_map(|x| x.parse().ok()).collect(),
    };
    let age = match end.as_slice() {
        [ey, em, ed] => ey - y - ((em, ed) < (m, d)) as i32,
        _ => 0,
    };
    Some(format!("{d} {} {y}{}", M[(*m as usize).clamp(1, 12) - 1], if age > 0 && age < 130 { format!(" ({age})") } else { String::new() }))
}

impl Render for Person {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let g = theme::GUTTER;
        let room = f32::from(window.viewport_size().width) - g * 2.;
        let d = self.data.clone().unwrap_or_default();
        let name = d["name"].as_str().unwrap_or(&self.name).to_string();
        let facts: Vec<AnyElement> = [
            d["knownFor"].as_str().map(|s| s.to_string()),
            d["birthday"].as_str().and_then(|b| born(b, d["deathday"].as_str())),
            d["birthplace"].as_str().map(|s| s.to_string()),
        ]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .map(|s| div().child(s).into_any_element())
        .collect();
        let credits: Vec<Meta> = d["credits"].as_array().into_iter().flatten().filter_map(|c| serde_json::from_value(c.clone()).ok()).filter(|m: &Meta| m.poster.is_some()).collect();
        let n = credits.len();
        // what they're best known for leads, big; the rest follows as a wall
        let across = poster::across(room);
        let (movies, shows): (Vec<Meta>, Vec<Meta>) = credits.iter().skip(across).cloned().partition(|m| m.kind != "series");
        let top: Vec<Meta> = credits.iter().take(across).cloned().collect();
        let here = self.data.is_some();
        let a = if here { spring::enter(&format!("person-{}", self.key), 0.5) } else { 0. };
        let section = |t: &str, k: &str, l: &[Meta]| div().flex_none().flex().flex_col().gap(px(12.)).child(bits::heading(t.to_string())).child(poster::wall(k, l, room));
        div()
            .id("person")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(crate::ui::smooth::wheel(&self.scroll, "person"))
            .pt(px(112.))
            .pb(px(90.))
            .px(px(g))
            .flex()
            .flex_col()
            .gap(px(34.))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(34.))
                    .child(
                        div()
                            .w(px(160.))
                            .h(px(240.))
                            .flex_none()
                            .rounded(px(14.))
                            .overflow_hidden()
                            .bg(theme::surface2())
                            .children(d["profile"].as_str().map(|u| img(u.to_string()).size_full().rounded(px(14.)).object_fit(ObjectFit::Cover))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .items_start()
                            .child(div().text_size(px(46.)).line_height(px(54.)).font_weight(FontWeight::BOLD).child(name.clone()))
                            .when(!facts.is_empty(), |c| c.child(div().mt(px(4.)).text_size(px(15.)).line_height(px(21.)).text_color(theme::label2()).child(bits::dots(facts))))
                            .children(d["bio"].as_str().filter(|b| !b.is_empty()).map(|b| {
                                div().mt(px(12.)).max_w(px(820.)).text_size(px(15.5)).line_height(px(23.)).line_clamp(3).text_ellipsis().text_color(theme::white(0.85)).child(b.replace(['\n', '\r'], " "))
                            }))
                            .children(d["id"].as_u64().map(|id| div().mt(px(16.)).child(crate::ui::follow_btn("person", id, name.clone(), d["profile"].as_str().map(String::from))))),
                    ),
            )
            .child(
                div()
                    .relative()
                    .top(px(18. * (1. - a)))
                    .opacity(spring::cl(a))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(34.))
                    .when(!top.is_empty(), |p| p.child(section("Known For", "person-top", &top)))
                    .when(!movies.is_empty(), |p| p.child(section("Movies", "person-m", &movies)))
                    .when(!shows.is_empty(), |p| p.child(section("Shows", "person-s", &shows)))
                    .when(here && n == 0, |p| p.child(super::couch::quiet("Nothing here yet", "couch doesn't know what they've been in."))),
            )
    }
}
