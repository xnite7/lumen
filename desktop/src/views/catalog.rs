//! One catalog as a page: a streaming service's films/shows, a genre, any
//! addon catalog. A grid of posters that loads more as you scroll.
use crate::api::{self, Meta};
use crate::theme;
use crate::ui::{bits, poster, spring};
use gpui::{div, prelude::*, px, Context, FontWeight, ObjectFit, ScrollHandle, Window};
use crate::ui::img;
use serde_json::{json, Value};

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Spec {
    pub title: String,
    /// a streaming service (TMDB provider id + logo): films/shows switch
    pub service: Option<(i64, Option<String>)>,
    pub catalog: Value,
    pub genre: Option<String>,
    /// more of the catalog's own extra (a home row's genre etc.)
    pub extra: Vec<(String, String)>,
    /// a row that isn't a catalog (continue watching, who you follow): its items as they are
    pub fixed: Option<Vec<Meta>>,
}

pub fn service_catalog(id: i64, kind: &str, name: &str) -> Value {
    json!({
        "key": format!("couch/{kind}/couch-prov-{id}"),
        "addonId": "com.midnite.couch.builtin",
        "addonName": "couch",
        "transportUrl": "couch://builtin/manifest.json",
        "type": kind,
        "id": format!("couch-prov-{id}"),
        "name": name,
        "extra": [{ "name": "skip" }],
        "adult": false,
        "builtin": true,
    })
}

pub struct Catalog {
    pub spec: Spec,
    kind: String,
    items: Vec<Meta>,
    loading: bool,
    more: bool,
    seq: u64,
    scroll: ScrollHandle,
}

impl Catalog {
    pub fn new(spec: Spec, cx: &mut Context<Self>) -> Self {
        let kind = if spec.service.is_some() { "movie".to_string() } else { spec.catalog["type"].as_str().unwrap_or("movie").to_string() };
        let mut me = Self { spec, kind, items: vec![], loading: false, more: true, seq: 0, scroll: ScrollHandle::new() };
        me.page(true, cx);
        me
    }

    fn cat(&self) -> Value {
        match &self.spec.service {
            Some((id, _)) => service_catalog(*id, &self.kind, &self.spec.title),
            None => self.spec.catalog.clone(),
        }
    }

    fn page(&mut self, reset: bool, cx: &mut Context<Self>) {
        if reset {
            self.seq += 1;
            self.items.clear();
            self.more = true;
            self.loading = false;
        }
        if let Some(f) = &self.spec.fixed {
            self.items = f.clone();
            self.more = false;
            return;
        }
        if self.loading || !self.more {
            return;
        }
        self.loading = true;
        let my = self.seq;
        let cat = self.cat();
        let mut extra: Vec<(String, String)> = self.spec.extra.clone();
        if let Some(g) = &self.spec.genre {
            extra.push(("genre".into(), g.clone()));
        }
        if !self.items.is_empty() {
            extra.push(("skip".into(), self.items.len().to_string()));
        }
        cx.spawn(async move |this, cx| {
            let r = api::call::<Vec<Meta>>("catalog_fetch", json!({ "catalog": cat, "extra": extra })).await;
            let _ = this.update(cx, |v, cx| {
                if v.seq != my {
                    return;
                }
                v.loading = false;
                match r {
                    Ok(list) => {
                        let seen: std::collections::HashSet<String> = v.items.iter().map(|m| m.id.clone()).collect();
                        let fresh: Vec<Meta> = list.into_iter().filter(|m| !seen.contains(&m.id)).collect();
                        v.more = !fresh.is_empty();
                        v.items.extend(fresh);
                    }
                    Err(_) => v.more = false,
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for Catalog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let g = theme::GUTTER;
        let room = f32::from(window.viewport_size().width) - g * 2.;
        // near the bottom: the next page
        let max = f32::from(self.scroll.max_offset().y);
        let off = -f32::from(self.scroll.offset().y);
        if self.more && !self.loading && !self.items.is_empty() && max - off < 900. {
            self.page(false, cx);
        }
        let head = match &self.spec.service {
            Some((_, logo)) => {
                let chip = |k: &'static str, t: &'static str| {
                    bits::chip(format!("ck-{k}"), t, self.kind == k, false).on_click(cx.listener(move |v, _, _, cx| {
                        if v.kind != k {
                            v.kind = k.into();
                            spring::set("catalog~in", 0.);
                            v.page(true, cx);
                            cx.notify();
                        }
                    }))
                };
                div()
                    .flex()
                    .items_center()
                    .gap(px(24.))
                    .child(match logo.clone() {
                        Some(u) => img(u).h(px(58.)).max_w(px(260.)).object_fit(ObjectFit::Contain).into_any_element(),
                        None => div().text_size(px(40.)).line_height(px(48.)).font_weight(FontWeight::BOLD).child(self.spec.title.clone()).into_any_element(),
                    })
                    .child(div().flex().gap(px(8.)).child(chip("movie", "Movies")).child(chip("series", "Shows")))
                    .into_any_element()
            }
            None => div()
                .flex()
                .flex_col()
                .child(div().text_size(px(40.)).line_height(px(48.)).font_weight(FontWeight::BOLD).child(self.spec.genre.clone().unwrap_or(self.spec.title.clone())))
                .children(self.spec.genre.as_ref().map(|_| div().text_size(px(15.)).text_color(theme::label2()).child(self.spec.title.clone())))
                .into_any_element(),
        };
        let a = spring::to("catalog~in", if self.items.is_empty() { 0. } else { 1. }, 0.36, 0.95);
        // (the first look: the shape of what's coming)
        let waiting = self.loading && self.items.is_empty();
        div()
            .id("catalog")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(crate::ui::smooth::wheel(&self.scroll, "catalog"))
            .px(px(g))
            .pt(px(112.))
            .pb(px(90.))
            .flex()
            .flex_col()
            .gap(px(24.))
            .child(head)
            .child(if waiting {
                div().flex().flex_wrap().gap(px(9.)).children((0..14).map(|_| div().w(px(poster::W)).h(px(poster::W * 1.5)).rounded(px(poster::R)).bg(gpui::rgb(0x141414)))).into_any_element()
            } else if self.items.is_empty() {
                super::couch::quiet("Nothing here yet", "Try another one.")
            } else {
                div().relative().top(px(16. * (1. - a))).opacity(spring::cl(a)).child(poster::wall("catalog", &self.items, room)).into_any_element()
            })
    }
}
