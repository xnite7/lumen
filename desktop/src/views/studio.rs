//! A studio's page: its logo and what it made (films and shows).
use crate::api::{self, Meta};
use crate::theme;
use crate::ui::{bits, poster, spring};
use gpui::{div, prelude::*, px, Context, FontWeight, ObjectFit, ScrollHandle, Window};
use crate::ui::img;
use serde_json::{json, Value};

pub struct Studio {
    pub id: u64,
    name: String,
    data: Option<Value>,
    kind: &'static str,
    /// the logo, made white when it's too dark for couch's black
    logo: Option<std::sync::Arc<gpui::Image>>,
    scroll: ScrollHandle,
}

impl Studio {
    pub fn new(id: u64, name: String, cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            let r = api::call::<Value>("company_get", json!({ "id": id })).await.ok();
            let url = r.as_ref().and_then(|d| d["logo"].as_str().map(String::from)).filter(|u| !u.ends_with(".svg"));
            let _ = this.update(cx, |s, cx| {
                if r.as_ref().map_or(false, |d| d["movies"].as_array().map_or(true, |a| a.is_empty())) {
                    s.kind = "shows";
                }
                s.data = r;
                cx.notify();
            });
            if let Some(u) = url {
                let pic = couch::rt::spawn(async move {
                    let core = couch::state::get().core.clone();
                    couch::images::load(&core, &u).await.ok().and_then(|(b, _)| crate::ui::readable_logo(&b))
                })
                .await
                .ok()
                .flatten();
                let _ = this.update(cx, |s, cx| {
                    s.logo = pic;
                    cx.notify();
                });
            }
        })
        .detach();
        Self { id, name, data: None, kind: "movies", logo: None, scroll: ScrollHandle::new() }
    }
}

impl Render for Studio {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let g = theme::GUTTER;
        let room = f32::from(window.viewport_size().width) - g * 2.;
        let d = self.data.clone().unwrap_or_default();
        let list: Vec<Meta> = d[self.kind].as_array().into_iter().flatten().filter_map(|x| serde_json::from_value(x.clone()).ok()).collect();
        let some = |k: &str| d[k].as_array().map_or(false, |a| !a.is_empty());
        let chip = |k: &'static str, t: &'static str| {
            bits::chip(format!("st-{k}"), t, self.kind == k, false).on_click(cx.listener(move |s, _, _, cx| {
                s.kind = k;
                spring::set("studio~in", 0.3);
                cx.notify();
            }))
        };
        let a = spring::to("studio~in", if self.data.is_some() { 1. } else { 0. }, 0.36, 0.95);
        let name = d["name"].as_str().unwrap_or(&self.name).to_string();
        div()
            .id("studio")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(crate::ui::smooth::wheel(&self.scroll, "studio"))
            .pt(px(112.))
            .pb(px(90.))
            .px(px(g))
            .flex()
            .flex_col()
            .gap(px(22.))
            .child(
                div()
                    .flex_none()
                    .h(px(96.))
                    .flex()
                    .items_center()
                    .gap(px(24.))
                    .child(match (&self.logo, d["logo"].as_str()) {
                        // straight on couch's black; dark logos come out white
                        (Some(i), _) => img(i.clone()).h(px(80.)).max_w(px(380.)).object_fit(ObjectFit::Contain).into_any_element(),
                        (None, Some(u)) if u.ends_with(".svg") => img(u.to_string()).h(px(80.)).max_w(px(380.)).object_fit(ObjectFit::Contain).into_any_element(),
                        (None, Some(_)) => div().h(px(80.)).into_any_element(),
                        (None, None) => div().text_size(px(46.)).font_weight(FontWeight::BOLD).child(name.clone()).into_any_element(),
                    })
                    .child(crate::ui::follow_btn("studio", self.id, name, d["logo"].as_str().map(String::from))),
            )
            .children(d["description"].as_str().filter(|t| !t.is_empty()).map(|t| div().flex_none().max_w(px(820.)).text_size(px(15.5)).line_height(px(23.)).line_clamp(3).text_ellipsis().text_color(theme::white(0.85)).child(t.to_string())))
            .when(some("movies") && some("shows"), |p| p.child(div().flex_none().flex().gap(px(8.)).child(chip("movies", "Movies")).child(chip("shows", "Shows"))))
            .child(div().relative().flex_none().top(px(16. * (1. - a))).opacity(spring::cl(a)).child(if list.is_empty() && self.data.is_some() {
                super::couch::quiet("Nothing here yet", "couch doesn't know what they've made.")
            } else {
                poster::wall(&format!("studio-{}", self.kind), &list, room).into_any_element()
            }))
    }
}
