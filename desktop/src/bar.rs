//! The bar along the top: where you are on the left, the four places in one capsule, search and the
//! bell on the right, and Home's chips under it (they fold away as you scroll down).
use crate::ui::{bits, icon, spring};
use crate::{api, theme, tour, views, window_controls, Nav, Root, Route};
use gpui::{div, linear_color_stop, linear_gradient, prelude::*, px, AnyElement, Context, Entity, FontWeight, SharedString, Window, WindowControlArea};
use crate::ui::img;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};

const TABS: [(&str, &str); 4] = [("Home", "i-home"), ("Clips", "i-clips"), ("My couch", ""), ("Me", "")];

thread_local! {
    /// each tab's place inside the capsule, as last painted (its left edge, its width)
    static AT: RefCell<[(f32, f32); 4]> = const { RefCell::new([(0., 0.); 4]) };
    static CAPSULE: Cell<f32> = const { Cell::new(0.) };
    /// the tab we're on, and whether the highlight last moved right
    static ON: Cell<(usize, bool)> = const { Cell::new((usize::MAX, true)) };
    /// the page's name, and the one before it
    static NAMES: RefCell<(String, String)> = const { RefCell::new((String::new(), String::new())) };
    /// how far down the page was, and how much of the chips the scroll has folded
    static FOLD: Cell<(f32, f32)> = const { Cell::new((0., 0.)) };
}

/// which of the four a page belongs to (its tab stays lit while you're in it)
pub fn tab_of(r: &Route, me: Option<&str>) -> usize {
    match r {
        Route::Clips => 1,
        Route::Couch | Route::Friends | Route::Pick(_) => 2,
        Route::Set(k) if k.starts_with("list/") => 2,
        Route::Member(id) => if me == Some(id.as_str()) { 3 } else { 2 },
        Route::Me | Route::Lists | Route::Calendar | Route::Settings | Route::Following | Route::Scenes | Route::Cinema | Route::Vibe | Route::Live => 3,
        _ => 0,
    }
}

fn name_of(r: &Route) -> String {
    match r {
        Route::Home | Route::Detail(_) | Route::Player | Route::SignIn | Route::Cinema => "Home".into(),
        Route::Shows => "Series".into(),
        Route::Movies => "Movies".into(),
        Route::Lists => "My Lists".into(),
        Route::Calendar => "Up Next".into(),
        Route::Couch => "My couch".into(),
        Route::Friends => "Friends".into(),
        Route::Pick(_) => "Pick Together".into(),
        Route::Search => "Search".into(),
        Route::Settings => "Settings".into(),
        Route::Person(..) | Route::Studio(..) | Route::Catalog(_) => String::new(),
        Route::Member(_) => String::new(),
        Route::Vibe => "Smart Bar".into(),
        Route::Following => "Following".into(),
        Route::Scenes => "Guess the Scene".into(),
        Route::Live => "Live TV".into(),
        Route::Clips => "Clips".into(),
        Route::Me => "Me".into(),
        Route::Set(k) if k == views::sets::HOT => "New & Hot".into(),
        // (its name is large on the page already)
        Route::Set(k) if k.starts_with("list/") => String::new(),
        Route::Set(k) => crate::shelves::set(k).map(|s| s.chip.clone()).unwrap_or_default(),
    }
}

/// What's waiting for you: friend requests, watch parties you haven't answered, new episodes.
pub struct Bell {
    asks: Vec<Value>,
    parties: Vec<Value>,
    pub open: bool,
    /// what's been said already (and whether this is past the first look)
    told: Vec<String>,
    settled: bool,
}

thread_local! {
    /// whose bell is on: you hear when they sit down to something (the same ones as on your phone)
    static BELLS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    /// which kinds of news you want: friends, parties, watching, game (all, until switched off)
    static KINDS: std::cell::RefCell<Value> = const { std::cell::RefCell::new(Value::Null) };
}
pub fn rings(id: &str) -> bool {
    BELLS.with(|b| b.borrow().iter().any(|x| x == id))
}
pub fn wants(kind: &str) -> bool {
    KINDS.with(|k| k.borrow()[kind] != false)
}
/// Their bell, on or off.
pub fn ring(id: String, name: String, on: bool, cx: &mut gpui::App) {
    let set = |id: &str, on: bool| BELLS.with(|b| {
        let mut b = b.borrow_mut();
        b.retain(|x| x != id);
        if on {
            b.push(id.to_string());
        }
    });
    set(&id, on);
    cx.refresh_windows();
    cx.spawn(async move |cx| {
        let r = api::call::<Value>("crew_social", json!({ "method": "PUT", "path": "/v1/me/bell", "body": { "id": id, "on": on } })).await;
        let _ = cx.update(|cx| match r {
            Ok(_) => Nav::toast(if on { format!("We'll tell you when {name} starts watching something") } else { format!("No more news when {name} starts watching") }, cx),
            Err(e) => {
                set(&id, !on);
                Nav::toast(e, cx);
            }
        });
    })
    .detach();
}
/// One kind of news, on or off (on every device of yours).
pub fn want(kind: &'static str, on: bool, cx: &mut gpui::App) {
    KINDS.with(|k| {
        let mut k = k.borrow_mut();
        if !k.is_object() {
            *k = json!({});
        }
        k[kind] = json!(on);
    });
    let mut kinds = json!({});
    kinds[kind] = json!(on);
    // (the server keeps the ones that are off: all four go, or the others would come back on)
    for k in ["friends", "parties", "watching", "game"] {
        kinds[k] = json!(wants(k));
    }
    cx.spawn(async move |cx| {
        if let Err(e) = api::call::<Value>("crew_social", json!({ "method": "PUT", "path": "/v1/me/push", "body": { "kinds": kinds } })).await {
            let _ = cx.update(|cx| Nav::toast(e, cx));
        }
    })
    .detach();
}

impl Bell {
    pub fn new(cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| loop {
            Self::read(&this, cx).await;
            crate::timer::after(std::time::Duration::from_secs(60)).await;
            if this.upgrade().is_none() {
                break;
            }
        })
        .detach();
        Self { asks: vec![], parties: vec![], open: false, told: couch::state::get().core.db.get("gpui_told").unwrap_or_default(), settled: false }
    }
    async fn read(this: &gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp) {
        let get = |p: &'static str| api::call::<Value>("crew_social", json!({ "method": "GET", "path": p, "body": Value::Null }));
        let (f, p, n) = futures::join!(get("/v1/me/friends"), get("/v1/parties"), get("/v1/me/push"));
        if let Ok(n) = n {
            BELLS.with(|b| *b.borrow_mut() = n["bells"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect());
            KINDS.with(|k| *k.borrow_mut() = n["kinds"].clone());
        }
        // (who's watching: only asked for when there's someone you want to hear about)
        let on = if BELLS.with(|b| !b.borrow().is_empty()) && wants("watching") { api::call::<Value>("crew_list", json!({})).await.ok() } else { None };
        let me = couch::state::get().core.db.get::<Value>("couch_user").and_then(|u| u["id"].as_str().map(String::from)).unwrap_or_default();
        let _ = this.update(cx, |b, cx| {
            let fresh = |v: &[Value], key: &str| -> Vec<Value> { v.iter().filter(|x| x[key].as_str().map_or(false, |id| !b.told.contains(&format!("{key}:{id}")))).cloned().collect() };
            let mut news: Vec<(String, String, String, Option<String>)> = vec![];
            let mut told: Vec<String> = vec![];
            let s = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
            if let Ok(f) = f {
                b.asks = f["incoming"].as_array().cloned().unwrap_or_default();
                for x in fresh(&b.asks, "id") {
                    told.push(format!("id:{}", s(&x, "id")));
                    if wants("friends") {
                        news.push((s(&x, "name"), "wants to be your friend".into(), "friends".into(), x["avatar"].as_str().map(String::from)));
                    }
                }
            }
            if let Ok(p) = p {
                b.parties = p["parties"].as_array().into_iter().flatten().filter(|p| p["host"].as_str() != Some(me.as_str()) && p["rsvp"][me.as_str()].is_null()).cloned().collect();
                let marked: Vec<Value> = b.parties.iter().map(|p| { let mut p = p.clone(); p["party"] = p["id"].clone(); p }).collect();
                for x in fresh(&marked, "party") {
                    told.push(format!("party:{}", s(&x, "id")));
                    if wants("parties") {
                        news.push((s(&x, "hostName"), format!("is hosting a watch party: {}", s(&x["title"], "name")), "couch".into(), x["title"]["poster"].as_str().map(String::from)));
                    }
                }
            }
            for m in on.iter().flat_map(|v| v["members"].as_array().or(v.as_array()).into_iter().flatten()) {
                let (id, w) = (s(m, "id"), &m["watching"]);
                let what = w["metaId"].as_str().or(w["title"].as_str()).unwrap_or("").split(':').next().unwrap_or("").to_string();
                if what.is_empty() || !rings(&id) {
                    continue;
                }
                let key = format!("sat:{id}:{what}");
                if !b.told.contains(&key) {
                    told.push(key);
                    let ep = w["episode"].as_str().map(|e| format!(" ({e})")).unwrap_or_default();
                    news.push((s(m, "name"), format!("is watching {}{ep}", s(w, "title")), "couch".into(), w["poster"].as_str().map(String::from)));
                }
            }
            if !told.is_empty() {
                b.told.extend(told);
                let cut = b.told.len().saturating_sub(300);
                b.told.drain(..cut);
                let _ = couch::state::get().core.db.set("gpui_told", &b.told);
            }
            // (what was already there when couch opened isn't news)
            if std::mem::replace(&mut b.settled, true) {
                for (who, what, link, pic) in news.into_iter().take(3) {
                    crate::notify::tell(who, what, &link, pic, cx);
                }
            }
            cx.notify();
        });
    }
    fn answer(&mut self, path: String, body: Value, done: &'static str, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let r = api::call::<Value>("crew_social", json!({ "method": "POST", "path": path, "body": body })).await;
            let _ = cx.update(|cx| Nav::toast(match r { Ok(_) => done.into(), Err(e) => e }, cx));
            Self::read(&this, cx).await;
        })
        .detach();
    }
}

impl Root {
    pub(crate) fn nav_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        // (a title's card sits over a page: the bar belongs to that page)
        let route = self.under_route();
        let vw = f32::from(window.viewport_size().width);
        let me = self.me["id"].as_str().map(String::from);
        let tab = tab_of(&route, me.as_deref());
        let mac = cfg!(target_os = "macos");
        let edge = if mac && !window.is_fullscreen() { 92. } else { theme::GUTTER };

        // ---- how far the page has moved under it
        // (under a title's card it stays as it was: the scrolling is the card's)
        let y = if crate::ui::card().is_some() { FOLD.with(|f| f.get().0) } else { crate::ui::smooth::scrolled() };
        let home = matches!(route, Route::Home | Route::Shows | Route::Movies);
        let (last, hid) = FOLD.with(|f| f.get());
        let hid = if y < 8. { 0. } else { (hid + (y - last) / 90.).clamp(0., 1.) };
        FOLD.with(|f| f.set((y, hid)));
        let chips = spring::to("chips", if home && hid < 0.5 { 1. } else { 0. }, 0.34, 1.);
        let shade = spring::cl(spring::to("shade", if y > 60. && route != Route::Clips { 1. } else { 0. }, 0.35, 1.));

        // ---- the page's name turns over when the page does
        let name = name_of(&route);
        let (now, before) = NAMES.with(|n| {
            let mut n = n.borrow_mut();
            if n.0 != name {
                let first = n.0.is_empty() && n.1.is_empty();
                *n = (name, std::mem::take(&mut n.0));
                spring::set("name", if first { 1. } else { 0. });
                // (the page turning over stirs the air by the bauble)
                if !first {
                    crate::season::nudge(17.);
                }
            }
            n.clone()
        });
        let t = spring::to("name", 1., 0.4, 1.);
        let words = |s: String, a: f32, up: f32| div().absolute().left_0().top(px(up)).opacity(a).whitespace_nowrap().text_size(px(23.)).line_height(px(32.)).font_weight(FontWeight::BOLD).child(s);

        // ---- the capsule
        let (prev, right) = ON.with(|o| o.get());
        let right = if prev != tab { prev == usize::MAX || tab > prev } else { right };
        ON.with(|o| o.set((tab, right)));
        let at = AT.with(|a| a.borrow()[tab]);
        let thumb = (at.1 > 0.).then(|| {
            // its edges move one after the other: it stretches on its way
            let l = spring::px_to("tab~l", at.0, if right { 0.44 } else { 0.27 }, 0.86);
            let r = spring::px_to("tab~r", at.0 + at.1, if right { 0.27 } else { 0.44 }, 0.86);
            div()
                .absolute()
                .top(px(3.))
                .left(px(l))
                .w(px((r - l).max(40.)))
                .h(px(40.))
                .rounded_full()
                .bg(gpui::white().opacity(0.15))
                .shadow(vec![gpui::BoxShadow { color: gpui::white().opacity(0.12), offset: gpui::point(px(0.), px(1.)), blur_radius: px(0.), spread_radius: px(0.), inset: true }])
        });
        let small = vw < 1040.;
        let capsule = bits::solid(div())
            .relative()
            .h(px(48.))
            .px(px(3.))
            .rounded_full()
            .flex()
            .items_center()
            .occlude()
            .child(gpui::canvas(|b, _, _| CAPSULE.with(|c| c.set(f32::from(b.origin.x))), |_, _, _, _| {}).absolute().left_0().top_0().size_full())
            .child(tour::spot("tabs"))
            .children(thumb)
            .children(TABS.iter().enumerate().map(|(i, (label, ic))| {
                let id = SharedString::from(format!("tab-{i}"));
                let on = i == tab;
                let (up, down) = spring::feel(&id);
                let a = spring::to(&format!("tab~{i}~on"), if on { 1. } else { 0. }, 0.3, 1.);
                let a = (0.62 + 0.38 * a + 0.2 * spring::cl(up)).min(1.);
                let y = spring::rise(0., down, 0.);
                let d = div()
                    .id(id.clone())
                    .relative()
                    .h(px(40.))
                    // (Home's and Clips' drawings stop short of their box: less room before them, so the word and its
                    // picture sit in the middle of the highlight)
                    .pl(px(match (small, i) {
                        (true, _) => 15.,
                        (_, 0 | 1) => 16.5,
                        _ => 19.,
                    }))
                    .pr(px(if small { 15. } else { 19. }))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .cursor_pointer()
                    .whitespace_nowrap()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(gpui::white().opacity(a))
                    .child(
                        gpui::canvas(
                            move |b, _, _| {
                                let x = f32::from(b.origin.x) - CAPSULE.with(|c| c.get());
                                AT.with(|t| t.borrow_mut()[i] = (x, f32::from(b.size.width)));
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .left_0()
                        .top_0()
                        .size_full(),
                    )
                    .when(label == &"My couch", |d| d.child(tour::spot("couch")))
                    .when(label == &"Me", |d| d.child(tour::spot("me")))
                    .on_click(move |_, _, cx| Nav::tab(i, cx))
                    .child(match i {
                        2 => div().relative().top(px(y)).w(px(25.)).h(px(20.)).flex().items_center().justify_center().child(icon(if on { "couch-on" } else { "couch-line" }, 25.).h(px(16.)).text_color(gpui::white().opacity(a))).into_any_element(),
                        3 => bits::avatar(self.me["avatar"].as_str(), self.me["name"].as_str().or(self.me["username"].as_str()).unwrap_or("You"), 22.).into_any_element(),
                        _ => div().relative().top(px(y)).size(px(20.)).flex().items_center().justify_center().child(icon(ic, 20.).text_color(gpui::white().opacity(a))).into_any_element(),
                    })
                    .when(!small || on, |d| d.child(*label));
                spring::hot(d, &id)
            }));

        // ---- search: its button opens out into the field, over the tabs
        let finding = route == Route::Search;
        let find = spring::to("find", if finding { 1. } else { 0. }, 0.4, 0.84);
        let clear = 1. - spring::cl(find * 2.4);
        let field = (find > 0.02).then(|| self.search.clone()).flatten().map(|s| {
            let input = s.read(cx).input.clone();
            let typed = !input.read(cx).content.is_empty();
            let w = (vw - 520.).clamp(300., 940.);
            let x0 = vw - if mac { theme::GUTTER - 8. } else { 150. } - 88.;
            let inside = spring::cl(find * 2. - 1.);
            let size = spring::lerp(40., 48., find);
            bits::solid(div())
                .absolute()
                .left(px(spring::lerp(x0, (vw - w) / 2., find)))
                .top(px(spring::lerp(16., 12., find)))
                .w(px(spring::lerp(40., w, find).max(40.)))
                .h(px(size))
                .rounded_full()
                .overflow_hidden()
                .opacity(spring::cl(find * 14.))
                .occlude()
                .flex()
                .items_center()
                .gap(px(12.))
                .pl(px(spring::lerp(9., 17., find)))
                .pr(px(6.))
                .text_size(px(16.5))
                .font_weight(FontWeight::MEDIUM)
                .child(icon("i-search", 20.).flex_none())
                .child(div().flex_1().min_w_0().opacity(inside).child(input.clone()))
                .when(inside > 0.01, |d| {
                    d.child(div().flex_none().opacity(inside).child(bits::round("find-x", "i-x", 34., None).on_click(move |_, _, cx| {
                        // (words in it: clear them; empty: close)
                        if typed { input.update(cx, |i, cx| i.set_text("", cx)) } else { Nav::back(cx) }
                    })))
                })
        });

        // ---- search, and what's waiting
        let bell = self.bell.read(cx);
        let waiting = bell.asks.len() + bell.parties.len();
        let bell_open = bell.open;
        let right_side = div()
            .absolute()
            .top(px(16.))
            .right(px(if mac { theme::GUTTER - 8. } else { 150. }))
            .flex()
            .gap(px(8.))
            .occlude()
            .child(div().opacity(if find > 0.03 { 0. } else { 1. }).child(bits::round("bar-search", "i-search", 40., None).on_click(|_, _, cx| Nav::find(cx))))
            .child(
                bits::round("bar-bell", "i-bell", 40., bell_open.then_some(bits::Look::Glass))
                    .on_click(cx.listener(|r, _, _, cx| {
                        r.bell.update(cx, |b, cx| {
                            b.open = !b.open;
                            cx.notify();
                        });
                        cx.notify();
                    }))
                    .when(waiting > 0, |d| {
                        d.child(div().absolute().right(px(4.)).top(px(4.)).min_w(px(16.)).h(px(16.)).px(px(4.)).rounded_full().bg(gpui::rgb(0xff453a)).flex().items_center().justify_center().text_size(px(10.)).font_weight(FontWeight::BOLD).child(waiting.to_string()))
                    }),
            );

        // ---- the chips under it
        let shown = chips > 0.01;
        let chip_row = shown.then(|| {
            let toggle = |r: Route, on: bool| move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut gpui::App| Nav::swap(if on { Route::Home } else { r.clone() }, cx);
            let (s, m) = (route == Route::Shows, route == Route::Movies);
            div()
                .absolute()
                .left(px(theme::GUTTER))
                .top(px(76. - (1. - chips) * 34.))
                .opacity(spring::cl(chips))
                .flex()
                .gap(px(8.))
                .child(tour::spot("chips"))
                .child(bits::chip("chip-series", "Series", s, false).on_click(toggle(Route::Shows, s)))
                .child(bits::chip("chip-movies", "Movies", m, false).on_click(toggle(Route::Movies, m)))
                .children(crate::shelves::sets().into_iter().map(|c| {
                    let k = c.key.clone();
                    bits::chip(SharedString::from(format!("chip-{}", c.key)), c.chip.clone(), false, false).on_click(move |_, _, cx| Nav::go(Route::Set(k.clone()), cx))
                }))
                .child(bits::chip("chip-hot", "New & Hot", false, false).on_click(|_, _, cx| Nav::go(Route::Set(views::sets::HOT.into()), cx)))
                .child(bits::chip("chip-live", "Live TV", false, false).on_click(|_, _, cx| Nav::go(Route::Live, cx)))
                .child(div().relative().child(bits::chip("chip-cats", "Categories", self.cats, true).on_click(cx.listener(|r, _, _, cx| {
                    r.cats = !r.cats;
                    cx.notify();
                }))).children(self.categories(cx)))
        });
        if !shown {
            self.cats = false;
        }

        div()
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(px(72.))
            // the page goes dark under the bar once it's moved
            .when(shade > 0.001, |d| {
                let h = 112. + 66. * spring::cl(chips);
                d.child(div().absolute().top_0().left_0().w_full().h(px(h * 0.62)).bg(theme::black(0.96 * shade)))
                    .child(div().absolute().top(px(h * 0.62)).left_0().w_full().h(px(h * 0.38)).bg(linear_gradient(180., linear_color_stop(theme::black(0.96 * shade), 0.), linear_color_stop(theme::black(0.), 1.))))
            })
            .child(div().absolute().top_0().left_0().size_full().window_control_area(WindowControlArea::Drag))
            .child(
                div()
                    .id("who")
                    .absolute()
                    .left(px(edge))
                    .top(px(20.))
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .occlude()
                    .on_hover(cx.listener(|r, on: &bool, window, cx| {
                        r.mark_hover = on.then(std::time::Instant::now);
                        if *on {
                            crate::season::touched(window);
                        }
                        cx.notify();
                    }))
                    .on_click(|_, window, cx| {
                        crate::season::touched(window);
                        Nav::tab(0, cx)
                    })
                    .when(crate::season::christmas(), |d| d.child(div().flex_none().mr(px(13.)).child(self.dangle(20., matches!(route, Route::Home) && crate::ui::card().is_none(), window, cx))))
                    .when(!crate::season::christmas(), |d| d.child({
                        // the couch mark (281×160 canvas; the couch itself starts 39px in)
                        let k = 0.215;
                        let jig = self.mark_hover.and_then(|t| crate::couch_jiggle_frame(t.elapsed().as_secs_f32()));
                        if jig.is_some() {
                            spring::more();
                        }
                        div().flex_none().ml(px(-39. * k)).mr(px(-28. * k + 11.)).w(px(281. * k)).h(px(160. * k)).relative().child(match jig {
                            Some(f) => img(gpui::ImageSource::Render(f)).size_full().object_fit(gpui::ObjectFit::Contain).into_any_element(),
                            None => img("brand/nav-mark-small.png").size_full().object_fit(gpui::ObjectFit::Contain).into_any_element(),
                        })
                    }))
                    .child(
                        div()
                            .relative()
                            .w(px(180.))
                            .h(px(32.))
                            .when(vw > 1080. && t < 0.999, |d| d.child(words(before, spring::cl(1. - t * 1.6), -9. * t)))
                            .when(vw > 1080., |d| d.child(words(now, spring::cl(t * 1.6 - 0.6), 9. * (1. - t)))),
                    ),
            )
            .when(clear > 0.01, |d| d.child(div().absolute().top(px(12.)).left_0().w_full().flex().justify_center().opacity(clear).child(capsule)))
            .child(right_side)
            .children(field)
            .children(chip_row)
            .children(self.bell_sheet(cx))
            .when(!mac, |d| d.child(window_controls()))
            .into_any_element()
    }

    /// The bauble in place of the mark, and the next time it wants to be drawn.
    fn dangle(&mut self, top: f32, air: bool, window: &mut Window, cx: &mut Context<Self>) -> gpui::Div {
        let (d, next) = crate::season::dangling(top, air);
        let wait = match next {
            _ if !window.is_window_active() => None,
            crate::season::Next::Now => {
                spring::more();
                None
            }
            crate::season::Next::Soon => Some(std::time::Duration::from_millis(33)),
            crate::season::Next::Later(d) => Some(d),
        };
        let due = wait.map(|w| std::time::Instant::now() + w);
        // (one alarm at a time: the soonest)
        if let Some(due) = due.filter(|d| self.dangles.map_or(true, |was| was <= std::time::Instant::now() || *d + std::time::Duration::from_millis(5) < was)) {
            self.dangles = Some(due);
            cx.spawn(async move |this, cx| {
                crate::timer::at(due).await;
                let _ = this.update(cx, |r, cx| {
                    if r.dangles == Some(due) {
                        r.dangles = None;
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        d
    }

    /// The genres, under their chip.
    fn categories(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let k = spring::to("cats", if self.cats { 1. } else { 0. }, 0.28, 0.8);
        if k <= 0.01 {
            return None;
        }
        let specs = self.home.read(cx).genre_specs();
        Some(
            gpui::deferred(
                bits::solid(div())
                    .id("cats-sheet")
                    .occlude()
                    .absolute()
                    .left_0()
                    .top(px(46. - (1. - k) * 12.))
                    .opacity(spring::cl(k * 1.6))
                    .w(px(430.))
                    .p(px(8.))
                    .rounded(px(18.))
                    .on_mouse_down_out(cx.listener(|r, _, _, cx| {
                        if r.cats {
                            // (the chip's own click would only open it again)
                            if !spring::is_over("chip-cats") {
                                r.cats = false;
                            }
                            cx.notify();
                        }
                    }))
                    .flex()
                    .flex_wrap()
                    .when(specs.is_empty(), |d| d.child(div().p(px(12.)).text_size(px(14.)).text_color(theme::label2()).child("Nothing here yet")))
                    .children(specs.into_iter().map(|s| {
                        let label = s.genre.clone().unwrap_or_else(|| s.title.clone());
                        div()
                            .id(SharedString::from(format!("cat-{label}")))
                            .w(px(136.))
                            .h(px(38.))
                            .px(px(12.))
                            .flex()
                            .items_center()
                            .rounded(px(10.))
                            .cursor_pointer()
                            .text_size(px(14.5))
                            .font_weight(FontWeight::MEDIUM)
                            .hover(|s| s.bg(gpui::white().opacity(0.13)))
                            .on_click(cx.listener(move |r, _, _, cx| {
                                r.cats = false;
                                Nav::go(Route::Catalog(s.clone()), cx);
                            }))
                            .child(label)
                    })),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }

    /// What the bell opens.
    fn bell_sheet(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let bell: Entity<Bell> = self.bell.clone();
        let (open, asks, parties) = {
            let b = bell.read(cx);
            (b.open, b.asks.clone(), b.parties.clone())
        };
        let k = spring::to("bell", if open { 1. } else { 0. }, 0.28, 0.8);
        if k <= 0.01 {
            return None;
        }
        let new = self.home.read(cx).new_episodes();
        let head = |t: &'static str| div().px(px(12.)).pt(px(12.)).pb(px(6.)).text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(theme::label2()).child(t);
        let mut list = div().id("bell-list").max_h(px(520.)).overflow_y_scroll().flex().flex_col();
        if asks.is_empty() && parties.is_empty() && new.is_empty() {
            list = list.child(
                div()
                    .py(px(38.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.))
                    .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child("You're all caught up"))
                    .child(div().max_w(px(250.)).text_center().text_size(px(13.5)).line_height(px(19.)).text_color(theme::label2()).child("Friend requests, watch parties and new episodes show up here.")),
            );
        }
        if !asks.is_empty() {
            list = list.child(head("Friend requests")).children(asks.iter().map(|p| {
                let id = p["id"].as_str().unwrap_or("").to_string();
                let name = p["name"].as_str().unwrap_or("Someone").to_string();
                let (a, b) = (id.clone(), id.clone());
                div()
                    .px(px(12.))
                    .py(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(bits::avatar(p["avatar"].as_str(), &name, 40.))
                    .child(div().flex_1().min_w_0().child(div().truncate().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(name)).children(p["handle"].as_str().map(|h| div().text_size(px(13.)).text_color(theme::label2()).child(format!("@{h}")))))
                    .child(bits::pill(SharedString::from(format!("bell-no-{id}")), None, "No", bits::Look::Glass, 32.).on_click({
                        let bell = bell.clone();
                        move |_, _, cx| bell.update(cx, |x, cx| x.answer("/v1/me/friends/remove".into(), json!({ "id": a }), "Turned down", cx))
                    }))
                    .child(bits::pill(SharedString::from(format!("bell-yes-{id}")), None, "Accept", bits::Look::White, 32.).on_click({
                        let bell = bell.clone();
                        move |_, _, cx| bell.update(cx, |x, cx| x.answer("/v1/me/friends/accept".into(), json!({ "id": b }), "You're friends", cx))
                    }))
            }));
        }
        if !parties.is_empty() {
            list = list.child(head("Watch parties")).children(parties.iter().map(|p| {
                let id = p["id"].as_str().unwrap_or("").to_string();
                let t = &p["title"];
                let (yes, no) = (format!("/v1/party/{id}/rsvp"), format!("/v1/party/{id}/rsvp"));
                div()
                    .px(px(12.))
                    .py(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .children(t["poster"].as_str().map(|u| img(crate::net::fit(&api::sized(u, "w342"), 44.)).w(px(44.)).h(px(66.)).rounded(px(5.)).object_fit(gpui::ObjectFit::Cover)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(t["name"].as_str().unwrap_or("").to_string()))
                            .child(div().truncate().text_size(px(13.)).text_color(theme::label2()).child(format!("with {}", p["hostName"].as_str().unwrap_or("a friend")))),
                    )
                    .child(bits::pill(SharedString::from(format!("bell-out-{id}")), None, "Can't", bits::Look::Glass, 32.).on_click({
                        let bell = bell.clone();
                        move |_, _, cx| bell.update(cx, |x, cx| x.answer(no.clone(), json!({ "yes": false }), "Maybe next time", cx))
                    }))
                    .child(bits::pill(SharedString::from(format!("bell-in-{id}")), None, "I'm in", bits::Look::White, 32.).on_click({
                        let bell = bell.clone();
                        move |_, _, cx| bell.update(cx, |x, cx| x.answer(yes.clone(), json!({ "yes": true }), "You're going", cx))
                    }))
            }));
        }
        if !new.is_empty() {
            list = list.child(head("New episodes")).children(new.into_iter().map(|(m, ep)| {
                let mm = m.clone();
                div()
                    .id(SharedString::from(format!("bell-new-{}", m.id)))
                    .px(px(12.))
                    .py(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .rounded(px(12.))
                    .cursor_pointer()
                    .hover(|s| s.bg(gpui::white().opacity(0.1)))
                    .on_click(cx.listener(move |r, _, _, cx| {
                        r.bell.update(cx, |b, _| b.open = false);
                        Nav::detail(&mm, cx);
                    }))
                    .children(crate::ui::poster::poster_url(&m).map(|u| img(crate::net::fit(&api::sized(&u, "w342"), 44.)).w(px(44.)).h(px(66.)).rounded(px(5.)).object_fit(gpui::ObjectFit::Cover)))
                    .child(div().min_w_0().child(div().truncate().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(m.name.clone())).child(div().text_size(px(13.)).text_color(theme::label2()).child(ep)))
            }));
        }
        Some(
            gpui::deferred(
                bits::solid(div())
                    .id("bell-sheet")
                    .occlude()
                    .absolute()
                    .right(px(if cfg!(target_os = "macos") { theme::GUTTER - 8. } else { 150. }))
                    .top(px(64. - (1. - k) * 14.))
                    .opacity(spring::cl(k * 1.6))
                    .w(px(400.))
                    .p(px(6.))
                    .rounded(px(20.))
                    .on_mouse_down_out(cx.listener(|r, _, _, cx| {
                        if !spring::is_over("bar-bell") {
                            r.bell.update(cx, |b, _| b.open = false);
                            cx.notify();
                        }
                    }))
                    .child(list),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }
}
