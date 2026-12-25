//! My Lists: My List, what you're in the middle of, what you've finished, your favourites, the lists you
//! made (public, or edited with other people, the same ones as on the iPhone) and what's saved here.
use crate::api::{self, Meta};
use crate::theme;
use crate::ui::input::{Submitted, TextInput};
use crate::ui::{bits, poster, spring};
use crate::Nav;
use gpui::{div, prelude::*, px, AnyElement, ClipboardItem, Context, Entity, Focusable, FontWeight, ObjectFit, ScrollHandle, SharedString, Window};
use crate::ui::img;
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Plan,
    Watching,
    Completed,
    Favs,
    Lists,
    Downloads,
}

const TABS: &[(Tab, &str)] = &[(Tab::Plan, "My List"), (Tab::Watching, "Watching"), (Tab::Completed, "Watched"), (Tab::Favs, "Favourites"), (Tab::Lists, "Your Lists"), (Tab::Downloads, "Downloads")];

pub struct Library {
    tab: Tab,
    kind: &'static str,
    plan: Vec<Meta>,
    watching: Vec<Meta>,
    completed: Vec<Meta>,
    favs: Vec<Meta>,
    /// your lists, as couch::extras keeps them
    lists: Vec<Value>,
    open_list: Option<String>,
    renaming: bool,
    /// waiting on the server (making it public, an invitation)
    busy: bool,
    /// "Delete List" was pressed once
    sure: bool,
    loaded: bool,
    new_name: Entity<TextInput>,
    rename: Entity<TextInput>,
    scroll: ScrollHandle,
}

thread_local! {
    /// the list to open next time the page does (you were just let onto it)
    pub static OPEN_NEXT: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}
/// the list of yours that's open (the right-click menu can take a title off it)
static OPEN: parking_lot::Mutex<Option<(String, String)>> = parking_lot::Mutex::new(None);
pub fn open_one() -> Option<(String, String)> {
    OPEN.lock().clone()
}

fn metas(v: &Value) -> Vec<Meta> {
    v.as_array().into_iter().flatten().filter_map(|m| serde_json::from_value(m.clone()).ok()).filter(|m: &Meta| !m.id.is_empty()).collect()
}

/// My List, what you're in the middle of, and what you've finished: Simkl's when it's connected, else
/// sorted out of what's been added and watched in couch.
pub async fn three() -> (Vec<Meta>, Vec<Meta>, Vec<Meta>) {
    let simkl = api::call::<Value>("my_lists", json!({})).await.unwrap_or(json!({ "simkl": false }));
    let (mut plan, mut watching, mut completed) = (vec![], vec![], vec![]);
    if simkl["simkl"].as_bool() == Some(true) {
        plan = metas(&simkl["plan"]);
        watching = metas(&simkl["watching"]);
        completed = metas(&simkl["completed"]);
    } else {
        // sort the couch library into the same three lists
        let items = api::call::<Vec<Value>>("library_list", json!({})).await.unwrap_or_default();
        let mut items: Vec<Value> = items;
        items.sort_by(|a, b| b["state"]["lastWatched"].as_str().unwrap_or("").cmp(a["state"]["lastWatched"].as_str().unwrap_or("")));
        for i in items {
            let st = &i["state"];
            let times = st["timesWatched"].as_i64().unwrap_or(0);
            let flagged = crate::api::flag(&st["flaggedWatched"]);
            if i["removed"].as_bool() == Some(true) && times == 0 && !flagged {
                continue;
            }
            if i["temp"].as_bool() == Some(true) && st["timeOffset"].as_f64().unwrap_or(0.) == 0. && times == 0 {
                continue;
            }
            let m = Meta {
                id: i["_id"].as_str().unwrap_or("").into(),
                kind: i["type"].as_str().unwrap_or("").into(),
                name: i["name"].as_str().unwrap_or("").into(),
                poster: i["poster"].as_str().map(|s| s.into()),
                background: i["background"].as_str().map(|s| s.into()),
                logo: i["logo"].as_str().map(|s| s.into()),
                ..Default::default()
            };
            let done = flagged || times > 0;
            let going = !done && (st["timeOffset"].as_f64().unwrap_or(0.) > 0. || st["watchedIds"].as_array().map_or(false, |a| !a.is_empty()));
            if done {
                completed.push(m)
            } else if going {
                watching.push(m)
            } else {
                plan.push(m)
            }
        }
    }
    (plan, watching, completed)
}

impl Library {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let new_name = cx.new(|cx| TextInput::new("Halloween, with dad…", cx));
        cx.subscribe(&new_name, |l: &mut Self, i, _: &Submitted, cx| {
            let n = i.read(cx).content.clone();
            if let Some(made) = crate::views::addto::new_list(&n, None, cx) {
                i.update(cx, |i, cx| i.set_text("", cx));
                l.lists = crate::views::addto::load();
                l.show(made["id"].as_str().map(String::from), cx);
            }
        })
        .detach();
        let rename = cx.new(|cx| TextInput::new("Its name", cx));
        cx.subscribe(&rename, |l: &mut Self, i, _: &Submitted, cx| {
            let n = i.read(cx).content.clone();
            if let Some(id) = &l.open_list {
                couch::extras::rename(&couch::state::get().core, id, &n);
            }
            l.renaming = false;
            l.fresh(cx);
        })
        .detach();
        let me = Self {
            tab: Tab::Plan,
            kind: "all",
            plan: vec![],
            watching: vec![],
            completed: vec![],
            favs: vec![],
            lists: vec![],
            open_list: None,
            renaming: false,
            busy: false,
            sure: false,
            loaded: false,
            new_name,
            rename,
            scroll: ScrollHandle::new(),
        };
        Self::load(cx);
        // a list edited together keeps up while you're looking at it, and so does anything saving
        cx.spawn(async move |this, cx| {
            let mut n = 0;
            loop {
                crate::timer::after(Duration::from_secs(1)).await;
                n += 1;
                let Ok(look) = this.update(cx, |l, cx| {
                    if Nav::route(cx) != Some(crate::Route::Lists) {
                        return None;
                    }
                    if l.tab == Tab::Downloads {
                        cx.notify();
                    }
                    (n % 4 == 0 && l.open().map_or(false, couch::extras::together)).then_some(())
                }) else { return };
                if look.is_some() && together().await {
                    let _ = this.update(cx, |l, cx| l.fresh(cx));
                }
            }
        })
        .detach();
        me
    }

    pub fn load(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let _ = this.update(cx, |l, cx| l.fresh(cx));
            let (plan, watching, completed) = three().await;
            let _ = this.update(cx, |l, cx| {
                (l.plan, l.watching, l.completed) = (plan, watching, completed);
                l.loaded = true;
                cx.notify();
            });
            let favs = api::call::<Value>("crew_social", json!({ "method": "GET", "path": "/v1/favs", "body": Value::Null })).await.map(|v| metas(&v["favs"])).unwrap_or_default();
            together().await;
            let _ = this.update(cx, |l, cx| {
                l.favs = favs;
                l.fresh(cx);
            });
        })
        .detach();
    }

    /// your lists, as they are now
    fn fresh(&mut self, cx: &mut Context<Self>) {
        self.lists = crate::views::addto::load();
        if let Some(id) = OPEN_NEXT.with(|o| o.borrow_mut().take()) {
            self.show(Some(id), cx);
        }
        if self.open_list.as_ref().map_or(false, |id| !self.lists.iter().any(|l| l["id"] == id.as_str())) {
            self.show(None, cx);
        }
        self.tell();
        cx.notify();
    }
    fn open(&self) -> Option<&Value> {
        let id = self.open_list.as_ref()?;
        self.lists.iter().find(|l| l["id"] == id.as_str())
    }
    fn tell(&self) {
        *OPEN.lock() = self.open().map(|l| (l["id"].as_str().unwrap_or("").to_string(), l["name"].as_str().unwrap_or("").to_string()));
    }
    fn show(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        self.open_list = id;
        self.tab = Tab::Lists;
        (self.renaming, self.sure) = (false, false);
        self.scroll.set_offset(gpui::point(px(0.), px(0.)));
        spring::set("lib~in", 0.);
        self.tell();
        cx.notify();
    }

    fn public(&mut self, id: String, on: bool, cx: &mut Context<Self>) {
        self.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let r = couch::rt::spawn(async move { couch::extras::set_public(&couch::state::get().core, &id, on).await }).await;
            let _ = this.update(cx, |l, cx| {
                l.busy = false;
                if let Ok(Err(e)) = r {
                    Nav::toast(crate::ui::cap(&e.to_string()), cx);
                }
                l.fresh(cx);
            });
        })
        .detach();
    }
    fn invite(&mut self, id: String, cx: &mut Context<Self>) {
        self.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let r = couch::rt::spawn(async move { couch::extras::invite(&couch::state::get().core, &id).await }).await;
            let _ = this.update(cx, |l, cx| {
                l.busy = false;
                match r {
                    Ok(Ok(link)) => {
                        cx.write_to_clipboard(ClipboardItem::new_string(link));
                        Nav::toast("Invitation copied. Whoever opens it can add to this list".into(), cx);
                    }
                    Ok(Err(e)) => Nav::toast(crate::ui::cap(&e.to_string()), cx),
                    Err(_) => {}
                }
                l.fresh(cx);
            });
        })
        .detach();
    }

    // ------------------------------------------------------------ your lists

    fn list_card(&self, l: &Value, w: f32, cx: &mut Context<Self>) -> AnyElement {
        let id = l["id"].as_str().unwrap_or("").to_string();
        let key = format!("mylist-{id}");
        let items = metas(&l["items"]);
        let up = spring::cl(spring::feel(&key).0);
        let mut fan = div().relative().w(px(112.)).h(px(90.)).flex_none();
        for (k, u) in items.iter().filter_map(poster::poster_url).take(3).enumerate().collect::<Vec<_>>().into_iter().rev() {
            fan = fan.child(img(crate::net::fit(&api::sized(&u, "w185"), 60.)).absolute().left(px(k as f32 * (26. + 5. * up))).top(px(k as f32 * 4.)).w(px(60. - k as f32 * 5.)).h(px(90. - k as f32 * 7.5)).rounded(px(5.)).object_fit(ObjectFit::Cover).shadow(vec![bits::drop(4., 12., 0.5)]));
        }
        if items.is_empty() {
            fan = fan.child(div().w(px(60.)).h(px(90.)).rounded(px(5.)).bg(gpui::rgb(0x2a2a2c)));
        }
        let d = div()
            .id(SharedString::from(key.clone()))
            .relative()
            .flex_none()
            .w(px(w))
            .h(px(118.))
            .cursor_pointer()
            .on_click(cx.listener(move |l, _, _, cx| l.show(Some(id.clone()), cx)))
            .child(bits::card(&key, 18.))
            .child(
                div().relative().top(px(bits::card_y(&key))).size_full().px(px(14.)).flex().items_center().gap(px(16.)).child(fan).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().line_clamp(2).text_ellipsis().text_size(px(16.)).line_height(px(20.)).font_weight(FontWeight::SEMIBOLD).child(l["name"].as_str().unwrap_or("").to_string()))
                        .child(div().mt(px(3.)).truncate().text_size(px(13.)).line_height(px(18.)).text_color(theme::label2()).child(count(items.len())))
                        .children(who(l).map(|w| div().truncate().text_size(px(13.)).line_height(px(18.)).text_color(theme::label3()).child(w))),
                ),
            );
        spring::hot(d, &key).into_any_element()
    }

    fn lists_view(&self, room: f32, cx: &mut Context<Self>) -> AnyElement {
        let cols = ((room + 14.) / (310. + 14.)).floor().max(1.);
        let w = (room - 14. * (cols - 1.)) / cols - 0.02;
        let new = div()
            .flex_none()
            .w(px(w))
            .h(px(118.))
            .px(px(16.))
            .rounded(px(18.))
            .bg(gpui::rgb(0x121212))
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(10.))
            .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child("New List"))
            .child(bits::field(&self.new_name, Some("i-plus"), 42.));
        div().flex().flex_wrap().gap(px(14.)).child(new).children(self.lists.iter().map(|l| self.list_card(l, w, cx)).collect::<Vec<_>>()).into_any_element()
    }

    /// One of your lists, open: its name, who's on it, and what you can do with it.
    fn list_head(&self, l: &Value, cx: &mut Context<Self>) -> AnyElement {
        let id = l["id"].as_str().unwrap_or("").to_string();
        let name = l["name"].as_str().unwrap_or("").to_string();
        let (theirs, open) = (l["by"].is_string(), couch::extras::shared(l));
        let n = l["items"].as_array().map_or(0, |a| a.len());
        let words = format!("{} · {}", count(n), match who(l) {
            Some(w) if w == "Public" => "On your page, and anyone with the link can see it".into(),
            Some(w) => w,
            None => "Only you can see it".into(),
        });
        let named = if self.renaming {
            div().w(px(420.)).child(bits::field(&self.rename, None, 48.)).into_any_element()
        } else {
            div().truncate().text_size(px(38.)).line_height(px(46.)).font_weight(FontWeight::BOLD).child(name.clone()).into_any_element()
        };
        let act = |k: &'static str, ic: &str, t: &'static str| bits::pill(k, Some(ic), t, bits::Look::Card, 40.);
        let mut row = div().mt(px(6.)).flex().flex_wrap().items_center().gap(px(10.));
        if !theirs {
            let (i1, i2) = (id.clone(), id.clone());
            row = row
                .child(bits::pill("list-invite", Some("person"), if self.busy { "One Second…" } else { "Invite Someone to Edit" }, bits::Look::White, 40.).on_click(cx.listener(move |l, _, _, cx| if !l.busy { l.invite(i1.clone(), cx) })))
                .child(act("list-open", if open { "i-lock" } else { "globe" }, if open { "Make It Private" } else { "Make It Public" }).on_click(cx.listener(move |l, _, _, cx| if !l.busy { l.public(i2.clone(), !open, cx) })));
        }
        if open {
            let link = couch::extras::link(&id);
            row = row.child(act("list-link", "i-share", "Copy Link").on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(link.clone()));
                bits::popped("list-link");
                Nav::toast("Link copied".into(), cx);
            }));
        }
        if !theirs {
            row = row.child(act("list-name", "pencil", "Rename").on_click(cx.listener(move |l, _, window, cx| {
                l.renaming = !l.renaming;
                l.rename.update(cx, |i, cx| {
                    i.set_text(&name, cx);
                    window.focus(&i.focus_handle(cx), cx);
                });
                cx.notify();
            })));
        }
        let gone = if theirs { "Leave This List" } else { "Delete List" };
        row = row.child(act("list-del", if theirs { "signout" } else { "trash" }, if self.sure { "Are You Sure?" } else { gone }).on_click(cx.listener(move |l, _, _, cx| {
            if !l.sure {
                l.sure = true;
                cx.notify();
                return;
            }
            couch::extras::delete(&couch::state::get().core, &id);
            crate::views::detail::library_changed();
            l.show(None, cx);
            l.fresh(cx);
        })));
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().flex().items_center().gap(px(16.)).child(bits::round("list-back", "i-left", 42., Some(bits::Look::Glass)).on_click(cx.listener(|l, _, _, cx| l.show(None, cx)))).child(named))
            .child(div().text_size(px(15.)).text_color(theme::label2()).child(words))
            .child(row)
            .into_any_element()
    }
}

fn count(n: usize) -> String {
    format!("{n} title{}", if n == 1 { "" } else { "s" })
}
/// who else a list is for (nothing for one that's only yours)
fn who(l: &Value) -> Option<String> {
    if let Some(by) = l["by"].as_str() {
        Some(format!("By {by}, edited together"))
    } else if l["co"] == true {
        Some("Edited together".into())
    } else {
        couch::extras::shared(l).then(|| "Public".into())
    }
}
/// the lists edited with other people, brought up to date
async fn together() -> bool {
    couch::rt::spawn(async { couch::extras::refresh_together(&couch::state::get().core).await }).await.unwrap_or(false)
}

impl Render for Library {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let g = theme::GUTTER;
        let vw = f32::from(window.viewport_size().width);
        let k = spring::to("lib~in", 1., 0.34, 0.9);
        let page = div().id("library").size_full().overflow_y_scroll().track_scroll(&self.scroll).child(crate::ui::smooth::wheel(&self.scroll, "library")).pt(px(104.)).pb(px(90.)).px(px(g)).flex().flex_col().gap(px(24.));
        let in_list = self.tab == Tab::Lists && self.open().is_some();
        let mut kinds = div().flex().gap(px(8.));
        if !matches!(self.tab, Tab::Downloads | Tab::Lists) {
            for (key, t) in [("all", "All"), ("series", "Shows"), ("movie", "Movies")] {
                kinds = kinds.child(bits::chip(format!("lk-{key}"), t, self.kind == key, false).on_click(cx.listener(move |l, _, _, cx| {
                    l.kind = key;
                    spring::set("lib~in", 0.4);
                    cx.notify();
                })));
            }
        }
        let tabs = div().flex_none().flex().flex_wrap().items_center().justify_between().gap(px(12.)).child(div().flex().flex_wrap().gap(px(8.)).children(TABS.iter().map(|(t, label)| {
            let t = *t;
            bits::chip(format!("lt-{label}"), *label, self.tab == t && !in_list, false).on_click(cx.listener(move |l, _, _, cx| {
                l.show(None, cx);
                l.tab = t;
                cx.notify();
            }))
        }))).child(kinds);
        let body = div().relative().top(px(14. * (1. - k))).opacity(spring::cl(k)).flex().flex_col().gap(px(24.));
        let (list, none): (Vec<Meta>, (&str, &str)) = match self.tab {
            Tab::Downloads => return page.child(tabs).child(body.child(self.downloads_view(cx))),
            Tab::Lists => match self.open().cloned() {
                None => return page.child(tabs).child(body.child(self.lists_view(vw - g * 2., cx))),
                Some(l) => {
                    let items = metas(&l["items"]);
                    return page.child(body.child(self.list_head(&l, cx)).child(if items.is_empty() {
                        super::couch::quiet("Nothing on it yet", "Right-click any title, then Add to a List.")
                    } else {
                        poster::wall(&format!("list-{}", l["id"].as_str().unwrap_or("")), &items, vw - g * 2.).into_any_element()
                    }));
                }
            },
            Tab::Plan => (self.plan.clone(), ("Nothing saved yet", "Press + on any title and it lands here.")),
            Tab::Watching => (self.watching.clone(), ("Nothing on the go", "Start something, and it waits here for you.")),
            Tab::Completed => (self.completed.clone(), ("Nothing finished yet", "What you've watched to the end shows up here.")),
            Tab::Favs => (self.favs.clone(), ("No favourites yet", "Press the heart on a title's page.")),
        };
        let list: Vec<Meta> = list.into_iter().filter(|m| self.kind == "all" || m.kind == self.kind).collect();
        let shown = if !list.is_empty() {
            poster::wall("lib", &list, vw - g * 2.).into_any_element()
        } else if self.loaded {
            super::couch::quiet(none.0, none.1)
        } else {
            div().into_any_element()
        };
        page.child(tabs).child(body.child(shown))
    }
}

fn size(b: f64) -> String {
    if b >= 1e9 { format!("{:.1} GB", b / 1e9) } else { format!("{:.0} MB", b / 1e6) }
}

impl Library {
    /// Downloads: what's saved and what's saving (play, pause / carry on, delete).
    fn downloads_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let list = couch::downloads::list(&couch::state::get().core).as_array().cloned().unwrap_or_default();
        if list.is_empty() {
            return super::couch::quiet("Nothing saved yet", "Download on a title's page keeps it here, to watch without internet.");
        }
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .max_w(px(960.))
            .children(list.into_iter().map(|d| {
                let id = d["id"].as_str().unwrap_or("").to_string();
                let m: Meta = serde_json::from_value(d["meta"].clone()).unwrap_or_default();
                let done = d["done"] == true;
                let active = d["active"] == true;
                let (got, total) = (d["got"].as_f64().unwrap_or(0.), d["total"].as_f64().or(d["size"].as_f64()).unwrap_or(0.));
                let frac = if done { 1. } else if total > 0. { (got / total).clamp(0., 1.) } else { 0. };
                let bar = spring::to(&format!("dl-{id}~bar"), frac as f32, 0.6, 1.);
                let status = if done {
                    format!("On this computer · {}", size(total.max(got)))
                } else if let Some(e) = d["error"].as_str() {
                    format!("Stopped: {e}")
                } else if active {
                    let sp = d["speed"].as_f64().unwrap_or(0.);
                    let left = if sp > 0. && total > got { format!(" · {} min left", ((total - got) / sp / 60.).ceil() as i64) } else { String::new() };
                    format!("Saving · {} of {} · {}/s{left}", size(got), size(total), size(sp))
                } else {
                    format!("Paused · {} saved", size(got))
                };
                let (id1, id2, id3, m1, m2) = (id.clone(), id.clone(), id.clone(), m.clone(), m.clone());
                let key = format!("dl-{id}");
                let btn = |k: &str, ic: &str| bits::round(format!("{key}-{k}"), ic, 42., Some(bits::Look::Glass));
                let row = div()
                    .id(SharedString::from(key.clone()))
                    .relative()
                    .child(bits::card(&key, 18.))
                    .child(
                        div()
                            .relative()
                            .top(px(bits::card_y(&key)))
                            .flex()
                            .items_center()
                            .gap(px(16.))
                            .p(px(12.))
                            .child(
                                div()
                                    .relative()
                                    .w(px(172.))
                                    .h(px(97.))
                                    .flex_none()
                                    .rounded(px(8.))
                                    .overflow_hidden()
                                    .bg(theme::surface2())
                                    .children(poster::art_url(&m).map(|u| img(crate::net::fit(&api::sized(&u, "w500"), 172.)).size_full().rounded(px(8.)).object_fit(ObjectFit::Cover)))
                                    .when(!done, |d| d.child(div().absolute().left(px(8.)).right(px(8.)).bottom(px(7.)).h(px(4.)).rounded(px(2.)).bg(theme::white(0.3)).child(div().h_full().rounded(px(2.)).w(px(156. * bar)).bg(gpui::white())))),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.))
                                    .child(div().truncate().text_size(px(16.5)).font_weight(FontWeight::SEMIBOLD).child(d["label"].as_str().unwrap_or(&m.name).to_string()))
                                    .child(div().truncate().text_size(px(13.5)).text_color(theme::label2()).child(status)),
                            )
                            // play (from the file once it's all here)
                            .when(done, |d| {
                                d.child(btn("play", "i-play").on_click(move |_, _, cx| {
                                    if id1.contains(':') {
                                        Nav::play_episode(&m1, id1.clone(), cx)
                                    } else {
                                        Nav::play(&m1, cx)
                                    }
                                }))
                            })
                            // pause / carry on
                            .when(!done, |d| {
                                d.child(btn("pp", if active { "pause" } else { "download" }).on_click(cx.listener(move |_, _, _, cx| {
                                    if active {
                                        couch::downloads::pause(&id2);
                                    } else {
                                        let vid = id2.contains(':').then(|| id2.clone());
                                        crate::playback::download(m2.clone(), vid, cx);
                                    }
                                    cx.notify();
                                })))
                            })
                            .child(btn("del", "trash").on_click(cx.listener(move |_, _, _, cx| {
                                couch::downloads::remove(&couch::state::get().core, &id3);
                                cx.notify();
                            }))),
                    );
                spring::hot(row, &key).into_any_element()
            }))
            .into_any_element()
    }
}
