//! A collection as a page: Holidays, Anime, and New & Hot. A big name, a few words, and rows of posters.
use super::home::{shelves, Shelf};
use crate::api::Meta;
use crate::theme;
use crate::ui::{bits, poster, spring};
use gpui::{div, prelude::*, px, Context, FontWeight, ObjectFit, ScrollHandle, SharedString, Window};
use crate::ui::img;

pub struct Sets {
    pub key: String,
    name: String,
    words: String,
    rows: Vec<(String, String, Vec<Meta>)>,
    scroll: ScrollHandle,
}

pub const HOT: &str = "hot";

type Kept = std::collections::HashMap<String, (String, String, Vec<Meta>)>;
/// lists people made, waiting to be opened as a page (key "list/<id>": name, words, titles)
static LISTS: parking_lot::Mutex<Option<Kept>> = parking_lot::Mutex::new(None);
pub fn keep(key: &str, name: String, words: String, items: Vec<Meta>) {
    LISTS.lock().get_or_insert_default().insert(key.to_string(), (name, words, items));
}

/// A list someone made (as the server has it), ready to open as a page.
pub fn shared(l: &serde_json::Value) -> crate::Route {
    let key = format!("list/{}", l["id"].as_str().unwrap_or(""));
    let owner = l["ownerName"].as_str().unwrap_or("someone");
    let items = l["items"].as_array().into_iter().flatten().map(super::couch::meta_of).filter(|m| !m.id.is_empty()).collect();
    keep(&key, l["name"].as_str().unwrap_or("A list").to_string(), format!("A list by {owner}."), items);
    crate::Route::Set(key)
}

impl Sets {
    /// someone's list: keep a copy of it among yours
    fn copy(&self, cx: &mut gpui::App) {
        let Some((_, _, items)) = self.rows.first() else { return };
        let core = couch::state::get().core.clone();
        let mut all = couch::extras::lists(&core);
        let made = couch::extras::new_list(&core, &self.name, None);
        let Some(id) = made.as_ref().and_then(|l| l["id"].as_str()) else {
            return crate::Nav::toast("That's the most lists there can be".into(), cx);
        };
        let mut l = made.clone().unwrap_or_default();
        l["items"] = items.iter().filter_map(|m| serde_json::to_value(m).ok()).map(|m| couch::extras::slim(&m)).collect();
        all.insert(0, l);
        let _ = couch::extras::put_lists(&core.db, &all);
        super::detail::library_changed();
        super::library::OPEN_NEXT.with(|o| *o.borrow_mut() = Some(id.to_string()));
        crate::Nav::toast(format!("“{}” is in your lists now", self.name), cx);
        crate::Nav::go(crate::Route::Lists, cx);
    }

    pub fn new(key: String, cx: &mut Context<Self>) -> Self {
        if key == HOT {
            cx.spawn(async move |this, cx| {
                let (rows, _) = shelves().await;
                let _ = this.update(cx, |s, cx| {
                    let take = |k: &str| rows.iter().filter(|r| r.kind == k).collect::<Vec<&Shelf>>();
                    s.rows = take("row").into_iter().map(|r| ("row".to_string(), "Everyone's Watching".to_string(), r.items.clone())).collect();
                    s.rows.extend(take("soon").into_iter().map(|r| ("soon".to_string(), r.title.clone(), r.items.clone())));
                    s.rows.extend(take("top10").into_iter().map(|r| ("top10".to_string(), r.title.clone(), r.items.clone())));
                    cx.notify();
                });
            })
            .detach();
            return Self { key, name: "New & Hot".into(), words: "What everyone's watching this week, and what's on its way.".into(), rows: vec![], scroll: ScrollHandle::new() };
        }
        if let Some((name, words, items)) = LISTS.lock().as_ref().and_then(|l| l.get(&key)).cloned() {
            return Self { key, name, words, rows: vec![("grid".into(), String::new(), items)], scroll: ScrollHandle::new() };
        }
        let s = crate::shelves::set(&key);
        Self {
            name: s.map(|s| s.name.clone()).unwrap_or_default(),
            words: s.map(|s| s.words.clone()).unwrap_or_default(),
            rows: s.map(|s| s.rows.iter().map(|(t, i)| ("row".to_string(), t.clone(), i.clone())).collect()).unwrap_or_default(),
            key,
            scroll: ScrollHandle::new(),
        }
    }
}

impl Render for Sets {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vh = window.viewport_size().height;
        let y = -f32::from(self.scroll.offset().y);
        // the first title's picture, faint behind the name
        let art = self.rows.first().and_then(|r| r.2.first()).and_then(poster::art_url).map(|u| crate::net::fit(&crate::api::sized(&u, "original"), crate::ui::view_w()));
        let g = theme::GUTTER;
        let mut rows = div().relative().flex().flex_col().gap(px(30.)).pb(px(90.));
        for (n, (kind, title, items)) in self.rows.iter().enumerate() {
            let id = SharedString::from(format!("set-{}-{n}", self.key));
            // (a list someone made: all of it, as a wall of posters)
            if kind == "grid" {
                rows = rows.child(div().px(px(g)).flex().flex_wrap().gap_x(px(9.)).gap_y(px(12.)).children(items.iter().map(|m| poster::poster(format!("set-{}/{}", self.key, m.id), m, poster::W))));
                continue;
            }
            let cards: Vec<gpui::AnyElement> = items
                .iter()
                .enumerate()
                .map(|(i, m)| {
                    let k = format!("set-{}/{n}/{}", self.key, m.id);
                    if kind == "top10" && i < 10 { poster::rank(k, i, m) } else { poster::poster(k, m, if n == 0 { 184. } else { poster::W }) }
                })
                .collect();
            let a = spring::enter(&format!("in~{id}"), 0.6);
            rows = rows.child(
                div()
                    .relative()
                    .opacity(spring::cl(a))
                    .top(px((1. - a) * 24.))
                    .flex()
                    .flex_col()
                    .gap(px(11.))
                    .child(div().px(px(g)).child(bits::heading(title.clone())))
                    .child(crate::ui::rows::scroller(id.clone(), div().id(id).overflow_x_scroll().flex().gap(px(9.)).px(px(g)).children(cards))),
            );
        }
        div()
            .id("sets")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(crate::ui::smooth::wheel(&self.scroll, "sets"))
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(f32::from(vh) * 0.5))
                    .overflow_hidden()
                    .children(art.map(|u| img(u).absolute().left_0().top(px(spring::snap(y * 0.36))).w_full().h(px(f32::from(vh) * 0.72)).object_fit(ObjectFit::Cover).opacity(0.75)))
                    .children(crate::ui::hero::shades(f32::from(vh) * 0.5, 0.6))
                    .child(
                        div()
                            .absolute()
                            .left(px(g))
                            .bottom(px(34.))
                            .w(px(560.))
                            .child(div().text_size(px(46.)).line_height(px(54.)).pb(px(5.)).font_weight(FontWeight::EXTRA_BOLD).child(self.name.clone()))
                            .child(div().mt(px(10.)).text_size(px(15.5)).line_height(px(23.)).text_color(theme::white(0.85)).child(self.words.clone()))
                            .when(self.key.starts_with("list/"), |d| {
                                d.child(div().mt(px(16.)).flex().child(bits::pill("set-copy", Some("i-save"), "Save a Copy", bits::Look::White, 42.).on_click(cx.listener(|s, _, _, cx| s.copy(cx)))))
                            }),
                    ),
            )
            .child(rows)
    }
}
