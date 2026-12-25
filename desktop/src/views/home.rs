//! Home: the billboard, then your rows (Continue watching, your lists,
//! couch's picks woven in), the same order the webview built.
use crate::api::{self, Meta};
use crate::theme;
use crate::ui::{bits, card, hero, poster, spring};
use crate::Nav;
use crate::views::catalog as views_catalog;
use gpui::{div, prelude::*, px, Context, FontWeight, ScrollHandle, SharedString, Window};
use serde_json::{json, Value};

pub struct Row {
    pub key: String,
    pub title: String,
    pub items: Vec<Meta>,
    /// Continue watching: (progress, "S2 E4 · title") per item
    pub extra: Vec<(Option<f32>, Option<String>)>,
    /// where its header goes: the whole list as a page
    pub spec: Option<views_catalog::Spec>,
}

pub struct Home {
    scope: &'static str,
    /// the billboard's clip: (owner, url)
    pub clip: Option<(String, String)>,
    /// scrolled away from the billboard: its clip waits (Some = when we came back to the top)
    away: Option<Option<std::time::Instant>>,
    /// the next flake of snow is on its way (one wait at a time)
    snowing: bool,
    /// the clip picked up again here: fade it back in from this moment
    resumed: Option<std::time::Instant>,
    hero: Option<Meta>,
    rows: Vec<Row>,
    /// streaming services: (TMDB provider id, name, logo)
    services: Vec<(i64, String, Option<String>)>,
    /// catalogs to browse, and the genres of one of them
    browse: Vec<Value>,
    genres: (Option<Value>, Vec<String>),
    /// the crew: who's watching now, and what they've been up to
    live: Vec<Value>,
    feed: Vec<Value>,
    /// nights in a row (theirs, and the ones you watched together)
    streaks: Vec<crate::views::crewx::Streak>,
    scroll: ScrollHandle,
    /// the Arabic collections (Egyptian, Khaleeji…): a row of their posters
    arabic: Vec<Value>,
    /// the server's rows: what's trending, the Top 10s, what's on each service
    server: Vec<Shelf>,
    /// My List, and the series on it you haven't started (each with its first episode)
    mine: Vec<Meta>,
    fresh: Vec<Fresh>,
    /// like the last things you finished
    love: Vec<Meta>,
    /// films with a scene to sample
    scenes: Vec<Meta>,
    /// who you watch with most (their picture, their name), and what the two of you would both like
    duo: Option<(Option<String>, String, Vec<Meta>)>,
    /// the streaming service picked
    svc: String,
    lib_seen: u64,
}

pub struct Shelf {
    pub key: String,
    pub title: String,
    pub kind: String,
    pub service: String,
    pub items: Vec<Meta>,
}

struct Fresh {
    m: Meta,
    video: String,
    title: String,
    pic: Option<String>,
}

/// a service's everyday name ("" for the ones that are only a shop, or the same service again)
fn service_name(n: &str) -> String {
    match n {
        "Amazon Prime Video" => "Prime Video".into(),
        "Paramount Plus Premium" | "Paramount Plus" => "Paramount+".into(),
        "Peacock Premium" => "Peacock".into(),
        n if n.starts_with("JustWatch") || n.ends_with("Essential") || n.ends_with("with Ads") => String::new(),
        n => n.into(),
    }
}

/// The server's rows (built a bit at a time there: asked again while it's still filling).
pub async fn shelves() -> (Vec<Shelf>, bool) {
    let v = api::call::<Value>("crew_social", json!({ "method": "GET", "path": "/rows", "body": Value::Null })).await.unwrap_or_default();
    let rows = v["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| Shelf {
            key: r["key"].as_str().unwrap_or("").into(),
            title: r["title"].as_str().unwrap_or("").into(),
            kind: r["kind"].as_str().unwrap_or("row").into(),
            service: service_name(r["service"].as_str().unwrap_or("")),
            items: r["items"].as_array().into_iter().flatten().filter_map(|x| serde_json::from_value::<Meta>(x.clone()).ok()).filter(|m| !m.id.is_empty()).collect(),
        })
        .filter(|r| !r.items.is_empty() && !(r.kind == "service" && r.service.is_empty()))
        .collect();
    (rows, v["filling"].as_bool() == Some(true))
}

impl Home {
    /// scope: "all" (Home), "series" (Shows) or "movie" (Movies)
    pub fn new(scope: &'static str, cx: &mut Context<Self>) -> Self {
        cx.observe(&crate::ui::video::get(cx), |_, _, cx| cx.notify()).detach();
        let me = Self { duo: None, server: vec![], mine: vec![], fresh: vec![], love: vec![], scenes: vec![], svc: String::new(), lib_seen: crate::views::detail::lib_gen(), arabic: vec![], scope, away: None, snowing: false, resumed: None, clip: None, hero: None, rows: vec![], services: vec![], browse: vec![], genres: (None, vec![]), live: vec![], feed: vec![], streaks: vec![], scroll: ScrollHandle::new() };
        if scope == "all" {
            cx.spawn(async move |this, cx| {
                let mut n = 0u32;
                loop {
                let crew = api::call::<Value>("crew_list", json!({})).await.unwrap_or_default();
                let feed = api::call::<Value>("crew_social", json!({ "method": "GET", "path": "/v1/activity", "body": Value::Null })).await.unwrap_or_default();
                let all: Vec<Value> = feed["feed"].as_array().cloned().unwrap_or_default();
                let ok = this.update(cx, |v, cx| {
                    v.live = crew["members"].as_array().into_iter().flatten().filter(|m| m["watching"]["title"].is_string()).cloned().collect();
                    v.feed = poster::news(all.clone()).into_iter().take(24).collect();
                    cx.notify();
                });
                if ok.is_err() {
                    break;
                }
                // streaks and the crew's picks: now, then every 10 minutes
                if n % 10 == 0 {
                    let x = crate::views::crewx::load(&all).await;
                    let _ = this.update(cx, |v, cx| {
                        v.streaks = x.streaks;
                        v.rows.retain(|r| r.key != "crewpicks");
                        if !x.picks.is_empty() {
                            let at = v.rows.iter().take_while(|r| r.key == "cw" || r.key == "follow").count();
                            let spec = views_catalog::Spec { title: x.picks_title.clone(), fixed: Some(x.picks.clone()), ..Default::default() };
                            v.rows.insert(at, Row { key: "crewpicks".into(), title: x.picks_title, items: x.picks, extra: vec![], spec: Some(spec) });
                        }
                        cx.notify();
                    });
                }
                n += 1;
                crate::timer::after(std::time::Duration::from_secs(60)).await;
                }
            })
            .detach();
        }
        cx.spawn(async move |this, cx| {
            // the billboard: one title per visit, the next one each time
            if let Ok(list) = api::call::<Vec<Meta>>("hero_items", json!({})).await {
                let list: Vec<Meta> = list.into_iter().filter(|m| m.background.is_some() && (scope == "all" || m.kind == scope)).collect();
                if !list.is_empty() {
                    let st = couch::state::get();
                    let turn = st.core.db.get::<usize>("gpui_hero_turn").unwrap_or(0);
                    if scope == "all" {
                        let _ = st.core.db.set("gpui_hero_turn", &(turn + 1));
                    }
                    let pick = list[turn % list.len()].clone();
                    let _ = this.update(cx, |v, cx| {
                        v.hero = Some(pick.clone());
                        if v.scope == "all" {
                            // its logo's colours (settings' bar samples use them)
                            if let Some(src) = pick.logo.clone() {
                                cx.spawn(async move |_, _| {
                                    let t = couch::rt::spawn(async move {
                                        let core = couch::state::get().core.clone();
                                        let (b, _) = couch::images::load(&core, &crate::api::sized(&src, "w500")).await.ok()?;
                                        crate::views::player::tint_of(&b)
                                    })
                                    .await
                                    .ok()
                                    .flatten();
                                    if let Some(t) = t {
                                        crate::views::player::set_last_tint(t);
                                    }
                                })
                                .detach();
                            }
                        }
                        crate::views::detail::prefetch(&pick, cx);
                        cx.notify();
                    });
                    // a couple of seconds in, the billboard plays the title's
                    // trailer, once (a clip only when there's no trailer); not
                    // when billboard clips are off in settings
                    crate::timer::after(std::time::Duration::from_millis(2000)).await;
                    if !couch::state::get().core.settings().general.hero_trailers {
                        return;
                    }
                    let year = pick.year();
                    let trailer = api::call::<Option<String>>("trailer_get", json!({ "kind": pick.kind, "id": pick.id })).await.ok().flatten().filter(|k| !k.is_empty()).map(|k| format!("https://www.youtube.com/watch?v={k}"));
                    let url = match (std::env::var("COUCH_TEST_CLIP"), trailer) {
                        (Ok(f), _) => Some(f),
                        (_, Some(t)) => Some(t),
                        _ => api::call::<Option<String>>("clip_url", json!({ "id": pick.id, "title": pick.name, "year": year })).await.ok().flatten(),
                    };
                    if let Some(url) = url {
                        let owner = format!("hero:{scope}:{}", pick.id);
                        let _ = this.update(cx, |v, cx| {
                            v.clip = Some((owner.clone(), url.clone()));
                            let vid = crate::ui::video::get(cx);
                            vid.update(cx, |x, cx| x.play_once(&owner, &url, cx));
                        });
                    }
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            for _ in 0..8 {
                let (rows, filling) = shelves().await;
                let some = !rows.is_empty();
                let ok = this.update(cx, |h, cx| {
                    if rows.len() >= h.server.len() {
                        h.server = rows;
                        cx.notify();
                    }
                });
                if ok.is_err() || (!filling && some) {
                    break;
                }
                crate::timer::after(std::time::Duration::from_secs(if some { 6 } else { 20 })).await;
            }
        })
        .detach();
        Self::load_mine(cx);
        if scope == "all" {
            // films whose scene is known to be their own: rest on one and it plays
            cx.spawn(async move |this, cx| {
                let v = api::call::<Value>("crew_social", json!({ "method": "GET", "path": "/v1/game/feed", "body": Value::Null })).await.unwrap_or_default();
                let ids: Vec<String> = v["ids"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).take(12).collect();
                let got = futures::future::join_all(ids.into_iter().map(|id| async move { api::call::<Meta>("meta_get", json!({ "kind": "movie", "id": id, "hint": Value::Null })).await.ok() })).await;
                let _ = this.update(cx, |h, cx| {
                    h.scenes = got.into_iter().flatten().filter(|m| !m.id.is_empty()).collect();
                    cx.notify();
                });
            })
            .detach();
        }
        if scope == "all" {
            cx.spawn(async move |this, cx| {
                // (built on the server a bit at a time: ask again a few times while it's filling)
                for _ in 0..6 {
                    let v = api::call::<Value>("crew_social", json!({ "method": "GET", "path": "/arabic", "body": Value::Null })).await.unwrap_or_default();
                    let list = v["collections"].as_array().cloned().unwrap_or_default();
                    let filling = v["filling"].as_bool() == Some(true);
                    let ok = this.update(cx, |h, cx| {
                        if list.len() >= h.arabic.len() {
                            h.arabic = list;
                            cx.notify();
                        }
                    });
                    if ok.is_err() || !filling {
                        break;
                    }
                    crate::timer::after(std::time::Duration::from_secs(5)).await;
                }
            })
            .detach();
        }
        cx.spawn(async move |this, cx| {
            // continue watching first (Home only)
            if scope == "all" {
                if let Some((metas, extra)) = cw_row().await {
                    let _ = this.update(cx, |v, cx| v.set_cw(metas, extra, cx));
                }
            }
            // new from the actors, directors and studios you follow
            if scope == "all" {
                if let Ok(list) = api::call::<Vec<Meta>>("follow_feed", json!({})).await {
                    if !list.is_empty() {
                        let _ = this.update(cx, |v, cx| {
                            let at = v.rows.iter().position(|r| r.key == "cw").map_or(0, |i| i + 1);
                            v.rows.insert(at, Row { key: "follow".into(), title: "New From People You Follow".into(), spec: Some(views_catalog::Spec { title: "New From People You Follow".into(), fixed: Some(list.clone()), ..Default::default() }), items: list, extra: vec![] });
                            cx.notify();
                        });
                    }
                }
            }
            // your own lists, then couch's picks, woven together
            let catalogs = api::call::<Vec<Value>>("catalogs_list", json!({})).await.unwrap_or_default();
            if scope == "all" {
                let browse: Vec<Value> = catalogs
                    .iter()
                    .filter(|c| !c["extra"].as_array().into_iter().flatten().any(|e| e["isRequired"].as_bool() == Some(true) && e["options"].as_array().map_or(true, |o| o.is_empty())))
                    .filter(|c| c["adult"].as_bool() != Some(true) && c["builtin"].as_bool() != Some(true))
                    .take(12)
                    .cloned()
                    .collect();
                let gsrc = catalogs.iter().find(|c| c["type"] == "movie" && c["extra"].as_array().into_iter().flatten().any(|e| e["name"] == "genre" && e["options"].as_array().map_or(false, |o| !o.is_empty()))).cloned();
                let genres: Vec<String> = gsrc
                    .as_ref()
                    .and_then(|c| c["extra"].as_array()?.iter().find(|e| e["name"] == "genre")?["options"].as_array().cloned())
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|g| g.as_str().map(String::from))
                    .take(18)
                    .collect();
                let services: Vec<(i64, String, Option<String>)> = api::call::<Vec<Value>>("streaming_services", json!({}))
                    .await
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|s| Some((s["id"].as_i64()?, s["name"].as_str().unwrap_or("").to_string(), crate::ui::badges::service(s["id"].as_i64()?).or(s["logo"].as_str().map(String::from)))))
                    .collect();
                let _ = this.update(cx, |v, cx| {
                    v.browse = browse;
                    v.genres = (gsrc, genres);
                    v.services = services;
                    cx.notify();
                });
            }
            let personal: Vec<Value> = catalogs
                .into_iter()
                .filter(|c| {
                    let id = c["id"].as_str().unwrap_or("");
                    let personal = c["builtin"].as_bool() == Some(true) && matches!(id, "simkl-new" | "simkl-plantowatch" | "motn-top" | "simkl-upnext" | "simkl-watching");
                    let browsable = !c["extra"].as_array().into_iter().flatten().any(|e| e["isRequired"].as_bool() == Some(true) && (e["name"] == "search" || e["options"].as_array().map_or(true, |o| o.is_empty())));
                    if scope == "all" {
                        personal && !matches!(id, "simkl-upnext" | "simkl-watching")
                    } else {
                        browsable && !personal && c["type"].as_str() == Some(scope)
                    }
                })
                .collect();
            let curated = api::call::<Vec<Value>>("home_rows", json!({ "scope": scope })).await.unwrap_or_default();
            let mut specs: Vec<(Value, Vec<(String, String)>)> = vec![];
            let (mut a, mut b) = (personal.into_iter(), curated.into_iter());
            loop {
                let (x, y) = (a.next(), b.next());
                if x.is_none() && y.is_none() {
                    break;
                }
                if let Some(c) = x {
                    specs.push((c, vec![]));
                }
                if let Some(r) = y {
                    let extra: Vec<(String, String)> = serde_json::from_value(r["extra"].clone()).unwrap_or_default();
                    let cat = json!({
                        "key": format!("couch/{}/{}/{}", r["type"].as_str().unwrap_or(""), r["id"].as_str().unwrap_or(""), extra.first().map(|e| e.1.clone()).unwrap_or_default()),
                        "addonId": "com.midnite.couch.builtin",
                        "addonName": "couch",
                        "transportUrl": "couch://builtin/manifest.json",
                        "type": r["type"],
                        "id": r["id"],
                        "name": r["name"],
                        "extra": [{ "name": "skip" }],
                        "adult": false,
                        "builtin": true,
                    });
                    specs.push((cat, extra));
                }
            }
            // fetch them all at once; each lands where it belongs
            let tasks: Vec<_> = specs
                .into_iter()
                .map(|(cat, extra)| async move {
                    let key = cat["key"].as_str().unwrap_or("").to_string();
                    let title = cat["name"].as_str().unwrap_or("").to_string();
                    let items = api::call::<Vec<Meta>>("catalog_fetch", json!({ "catalog": cat, "extra": extra })).await.unwrap_or_default();
                    let spec = views_catalog::Spec { title: title.clone(), catalog: cat, extra, ..Default::default() };
                    Row { key, title, items, extra: vec![], spec: Some(spec) }
                })
                .collect();
            let rows = futures::future::join_all(tasks).await;
            let _ = this.update(cx, |v, cx| {
                v.rows.extend(rows.into_iter().filter(|r| !r.items.is_empty()));
                cx.notify();
            });
            // because you watched …: your last two finishes, and what's like them
            if scope == "all" {
                let byw = because_you_watched().await;
                let _ = this.update(cx, |v, cx| {
                    // these replace the engine's "more like …" rows (the same picks, twice otherwise)
                    if !byw.is_empty() {
                        v.rows.retain(|r| !r.key.contains("/couch-morelike/"));
                    }
                    // the best of them together ("We Think You'll Love These"), and what's left of each further down
                    let mut love: Vec<Meta> = vec![];
                    for i in 0..18 {
                        for r in &byw {
                            if let Some(m) = r.items.get(i).filter(|m| love.len() < 14 && !love.iter().any(|x| x.id == m.id)) {
                                love.push(m.clone());
                            }
                        }
                    }
                    let lead = v.rows.iter().take_while(|r| matches!(r.key.as_str(), "cw" | "follow" | "crewpicks")).count();
                    for (k, mut r) in byw.into_iter().enumerate() {
                        r.items.retain(|m| !love.iter().any(|x| x.id == m.id));
                        if r.items.len() >= 6 {
                            let at = (lead + 2 + k * 3).min(v.rows.len());
                            v.rows.insert(at, r);
                        }
                    }
                    v.love = love;
                    cx.notify();
                });
                let duo = for_two(None).await;
                let _ = this.update(cx, |v, cx| {
                    v.duo = duo;
                    cx.notify();
                });
            }
        })
        .detach();
        me
    }
}

/// One row: its name (with somewhere to go, a › comes in beside it), and its cards.
fn shelf(key: &str, title: &str, mark: Option<&str>, spec: Option<views_catalog::Spec>, cards: Vec<gpui::AnyElement>) -> gpui::Div {
    shelf_led(key, title, mark.map(|i| crate::ui::icon(i, 17.).into_any_element()), spec, cards)
}

/// a row with anything in front of its name
fn shelf_led(key: &str, title: &str, lead: Option<gpui::AnyElement>, spec: Option<views_catalog::Spec>, cards: Vec<gpui::AnyElement>) -> gpui::Div {
    let id = SharedString::from(format!("head-{key}"));
    let (up, _) = if spec.is_some() { spring::feel(&id) } else { (0., 0.) };
    let head = div()
        .id(id.clone())
        .flex()
        .items_center()
        .gap(px(8.))
        .children(lead)
        .child(bits::heading(title.to_string()))
        .when(spec.is_some(), |d| {
            d.child(div().relative().left(px(-6. + 4. * up)).opacity(spring::cl(up)).child(crate::ui::icon("i-right", 15.).text_color(theme::label2())))
        });
    let head = match spec {
        Some(spec) => {
            let following = key.ends_with("follow");
            spring::hot(head, &id).cursor_pointer().on_click(move |_, _, cx| Nav::go(if following { crate::Route::Following } else { crate::Route::Catalog(spec.clone()) }, cx))
        }
        None => head,
    };
    let rid = SharedString::from(format!("row-{key}"));
    let a = spring::enter(&format!("in~{key}"), 0.6);
    div()
        .flex()
        .flex_col()
        .gap(px(11.))
        .opacity(spring::cl(a))
        .top(px((1. - a) * 24.))
        .child(div().px(px(theme::GUTTER)).flex().child(head))
        .child(crate::ui::rows::scroller(rid.clone(), div().id(rid).overflow_x_scroll().flex().gap(px(9.)).px(px(theme::GUTTER)).children(cards)))
}

/// the titles of a row, as posters
fn posters(key: &str, items: &[Meta], w: f32) -> Vec<gpui::AnyElement> {
    items.iter().enumerate().map(|(i, m)| poster::poster(format!("{key}/{i}/{}", m.id), m, w)).collect()
}

fn fixed(title: &str, items: &[Meta]) -> Option<views_catalog::Spec> {
    Some(views_catalog::Spec { title: title.to_string(), fixed: Some(items.to_vec()), ..Default::default() })
}

fn year_and_genres(m: &Meta) -> Option<String> {
    let mut p: Vec<String> = m.genres.iter().flatten().take(2).cloned().collect();
    if p.is_empty() {
        p.extend(m.year());
    }
    (!p.is_empty()).then(|| p.join(" · "))
}

/// A sign between two rows, for Clips and for the scenes game.
fn promo(id: &'static str, pic: &'static str, title: [&'static str; 2], words: &'static str, button: &'static str, go: crate::Route) -> gpui::AnyElement {
    // (there's a button on it: it stays put, and lights up a little)
    let (up, down) = spring::feel(id);
    let lit = spring::cl(up - down);
    let go2 = go.clone();
    let d = div()
        .id(id)
        .relative()
        .flex_1()
        .h(px(300.))
        .cursor_pointer()
        .on_click(move |_, _, cx| Nav::go(go.clone(), cx))
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .h_full()
                .rounded(px(18.))
                .overflow_hidden()
                .bg(theme::surface2())
                .child(crate::ui::img(pic).absolute().size_full().rounded(px(18.)).object_fit(gpui::ObjectFit::Cover))
                .child(div().absolute().size_full().rounded(px(18.)).bg(gpui::linear_gradient(90., gpui::linear_color_stop(theme::black(0.93), 0.16), gpui::linear_color_stop(theme::black(0.05), 0.68))))
                .child(div().absolute().top_0().left_0().size_full().rounded(px(18.)).bg(theme::white(0.05 * lit))),
        )
        .child(
            div()
                .absolute()
                .left(px(32.))
                .bottom(px(30.))
                .flex()
                .flex_col()
                .items_start()
                .child(div().text_size(px(32.)).line_height(px(36.)).font_weight(FontWeight::EXTRA_BOLD).text_color(gpui::rgb(0xf3dfe6)).children(title.map(|t| div().child(t))))
                .child(div().mt(px(10.)).mb(px(18.)).max_w(px(240.)).text_size(px(15.)).line_height(px(21.)).text_color(theme::white(0.85)).child(words))
                .child(bits::pill(SharedString::from(format!("{id}-go")), None, button, bits::Look::White, 40.).on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    Nav::go(go2.clone(), cx)
                })),
        );
    spring::hot(d, id).into_any_element()
}

/// What a friend said or did, as its card.
fn said_card(scope: &str, i: usize, a: &Value) -> Option<gpui::AnyElement> {
    let t = &a["title"];
    let m = Meta {
        id: t["id"].as_str().unwrap_or("").into(),
        kind: t["type"].as_str().unwrap_or("").into(),
        name: t["name"].as_str().unwrap_or("").into(),
        poster: t["poster"].as_str().map(|s| s.into()),
        background: t["background"].as_str().map(|s| s.into()),
        logo: t["logo"].as_str().map(|s| s.into()),
        ..Default::default()
    };
    let did = format!("{} {}", if a["kind"].as_str() == Some("finished") { "finished" } else { "watched" }, m.name);
    poster::told(format!("{scope}/said/{i}/{}", m.id), a, &m, did)
}

impl Home {
    /// the genres, for the Categories chip
    pub fn genre_specs(&self) -> Vec<views_catalog::Spec> {
        let title = self.genres.0.as_ref().and_then(|c| c["name"].as_str()).unwrap_or("Movies").to_string();
        self.genres.1.iter().map(|g| views_catalog::Spec { title: title.clone(), catalog: self.genres.0.clone().unwrap_or_default(), genre: Some(g.clone()), ..Default::default() }).collect()
    }

    /// shows of yours with an episode that's just come out: (the show, "S2 E4")
    pub fn new_episodes(&self) -> Vec<(Meta, String)> {
        let Some(r) = self.rows.iter().find(|r| r.key == "cw") else { return vec![] };
        r.items.iter().zip(&r.extra).filter_map(|(m, e)| e.1.as_ref().and_then(|s| s.split_once('\t')).filter(|x| x.1 == "New episode").map(|x| (m.clone(), x.0.to_string()))).collect()
    }

    fn matches(&self, m: &Meta) -> bool {
        self.scope == "all" || m.kind == self.scope
    }

    /// My List, and the series on it you never started.
    fn load_mine(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let (plan, watching, _) = crate::views::library::three().await;
            let going: std::collections::HashSet<String> = watching.iter().map(|m| m.id.clone()).collect();
            let waiting: Vec<Meta> = plan.iter().filter(|m| m.kind == "series" && m.id.starts_with("tt") && !going.contains(&m.id)).take(8).cloned().collect();
            let ok = this.update(cx, |h, cx| {
                h.mine = plan;
                cx.notify();
            });
            if ok.is_err() {
                return;
            }
            let today = couch::integrations::tmdb::today_str();
            let got = futures::future::join_all(waiting.into_iter().map(|m| {
                let today = today.clone();
                async move {
                    let full = api::call::<Value>("meta_get", json!({ "kind": "series", "id": m.id, "hint": Value::Null })).await.ok()?;
                    let e = crate::playback::ordered(&full).into_iter().find(|v| v["season"].as_i64().unwrap_or(0) > 0)?;
                    if e["released"].as_str().map_or(false, |r| r.get(..10).unwrap_or(r) > today.as_str()) {
                        return None;
                    }
                    let name = e["name"].as_str().or(e["title"].as_str()).unwrap_or("");
                    let n = e["episode"].as_i64().or(e["number"].as_i64()).unwrap_or(1);
                    let at = format!("S{} E{n}", e["season"].as_i64().unwrap_or(1));
                    Some(Fresh {
                        video: e["id"].as_str()?.to_string(),
                        title: if name.is_empty() || name.eq_ignore_ascii_case(&format!("episode {n}")) { at } else { format!("{at} · {name}") },
                        pic: e["thumbnail"].as_str().map(String::from),
                        m: Meta { genres: full["genres"].as_array().map(|g| g.iter().filter_map(|x| x.as_str().map(String::from)).collect()), ..m },
                    })
                }
            }))
            .await;
            let _ = this.update(cx, |h, cx| {
                h.fresh = got.into_iter().flatten().collect();
                cx.notify();
            });
        })
        .detach();
    }

    /// the billboard's clip: playing, waiting while you're further down, back a beat after you return
    fn hero_clip(&mut self, vh: f32, window: &mut Window, cx: &mut Context<Self>) -> Option<(crate::ui::video::Pic, f32)> {
        let vid = crate::ui::video::get(cx);
        let gone = -f32::from(self.scroll.offset().y) > vh * 0.45;
        if gone {
            self.away = Some(None);
        } else if let Some(back) = self.away {
            match back {
                None => self.away = Some(Some(std::time::Instant::now())),
                Some(t) if t.elapsed().as_secs_f32() >= 1. => {
                    self.away = None;
                    self.resumed = Some(std::time::Instant::now());
                }
                Some(_) => {}
            }
            if self.away.is_some() {
                // check again in a moment
                cx.spawn(async move |this, cx| {
                    crate::timer::after(std::time::Duration::from_millis(250)).await;
                    let _ = this.update(cx, |_, cx| cx.notify());
                })
                .detach();
            }
        }
        let waiting = self.away.is_some();
        let resumed = self.resumed;
        // the trailer got to its end: once is enough, back to the picture
        if let Some((owner, _)) = &self.clip {
            if vid.read(cx).ended == *owner {
                self.clip = None;
            }
        }
        // something's playing (full size or in the corner), or a title is open over the page: it stays a picture
        if crate::playback::get(cx).read(cx).open || crate::ui::card().is_some() {
            return None;
        }
        let (owner, url) = self.clip.clone()?;
        if vid.read(cx).owner.is_empty() {
            // (coming back to the page: carry on, still just once)
            let (o, u) = (owner.clone(), url);
            vid.update(cx, |x, cx| x.play_once(&o, &u, cx));
        }
        let clip = vid.update(cx, |x, _| {
            x.set_paused(&owner, waiting);
            let f = x.frame(&owner, window)?;
            if waiting {
                return None;
            }
            let a = x.since.map_or(0., |t| (t.elapsed().as_secs_f32() / 0.8).min(1.));
            let b = resumed.map_or(1., |t| (t.elapsed().as_secs_f32() / 0.8).min(1.));
            Some((f, a.min(b)))
        });
        if clip.as_ref().map_or(false, |c| c.1 < 1.) {
            window.request_animation_frame();
        }
        clip
    }

    /// who's watching right now: what's on, their face on it, and Join
    fn live_cards(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        // one card per title; everyone watching it, as faces on the picture
        let mut groups: Vec<(String, Vec<&Value>)> = vec![];
        for mb in &self.live {
            let id = mb["watching"]["metaId"].as_str().unwrap_or("").to_string();
            match groups.iter_mut().find(|g| g.0 == id) {
                Some(g) => g.1.push(mb),
                None => groups.push((id, vec![mb])),
            }
        }
        groups
            .into_iter()
            .map(|(id, who)| {
                let mb = who[0];
                let w = &mb["watching"];
                let m = Meta {
                    id: id.clone(),
                    kind: w["type"].as_str().unwrap_or("").into(),
                    name: w["title"].as_str().unwrap_or("").into(),
                    poster: w["poster"].as_str().map(String::from),
                    background: w["background"].as_str().map(String::from),
                    logo: w["logo"].as_str().map(String::from),
                    ..Default::default()
                };
                let progress = match (mb["pos"].as_f64(), mb["duration"].as_f64()) {
                    (Some(p), Some(d)) if d > 0. => Some((p / d).clamp(0., 1.) as f32),
                    _ => None,
                };
                let (se, _) = crate::ui::split_episode(w["episode"].as_str().unwrap_or(""));
                let names: Vec<String> = who.iter().map(|p| p["name"].as_str().unwrap_or("someone").to_string()).collect();
                let people: Vec<(Option<String>, String)> = who.iter().map(|p| (p["avatar"].as_str().map(String::from), p["name"].as_str().unwrap_or("someone").to_string())).collect();
                let paused = mb["paused"].as_bool() == Some(true);
                let (host, host_name) = (mb["id"].as_str().unwrap_or("").to_string(), names[0].clone());
                // I've asked to join this one: the button says so until they answer
                let asked = crate::together::get(cx).read(cx).asking.as_ref().map_or(false, |a| a.1 == host);
                let key = format!("{}/live/{id}", self.scope);
                let line = [Some(m.name.clone()), se.map(|s| s.replace(':', " ")), paused.then(|| "paused".to_string())].into_iter().flatten().collect::<Vec<_>>().join(" · ");
                poster::wide(
                    key.clone(),
                    &m,
                    poster::Wide {
                        progress,
                        top: Some(names.join(", ")),
                        sub: Some(line),
                        corner: Some(
                            bits::pill(SharedString::from(format!("{key}-join")), None, if asked { "Asked" } else { "Join" }, if asked { bits::Look::Glass } else { bits::Look::White }, 34.)
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    let (h, n) = (host.clone(), host_name.clone());
                                    crate::together::get(cx).update(cx, |t, cx| if asked { t.cancel_ask(cx) } else { t.ask_to_join(h, n, cx) });
                                })
                                .into_any_element(),
                        ),
                        faces: Some(bits::faces(&people, 30.).into_any_element()),
                        ..Default::default()
                    },
                )
            })
            .collect()
    }
}

impl Render for Home {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // My List changed somewhere: read it again
        let lg = crate::views::detail::lib_gen();
        if lg != self.lib_seen {
            self.lib_seen = lg;
            Self::load_mine(cx);
        }
        // taken off "continue watching" from the right-click menu: gone right away
        let gone = super::menu::dismissed();
        if !gone.is_empty() {
            if let Some(r) = self.rows.iter_mut().find(|r| r.key == "cw") {
                let keep: Vec<bool> = r.items.iter().map(|m| !gone.contains(&m.id)).collect();
                if keep.iter().any(|k| !k) {
                    let mut k = keep.iter();
                    r.items.retain(|_| *k.next().unwrap_or(&true));
                    let mut k = keep.iter();
                    r.extra.retain(|_| *k.next().unwrap_or(&true));
                    if let Some(spec) = r.spec.as_mut() {
                        spec.fixed = Some(r.items.clone());
                    }
                }
            }
            self.rows.retain(|r| r.key != "cw" || !r.items.is_empty());
        }
        let scope = self.scope;
        let vh = window.viewport_size().height;
        let hero_h = px((f32::from(vh) * 0.82).min(800.));
        let y = -f32::from(self.scroll.offset().y);
        let mut page = div().id(SharedString::from(format!("home-{scope}"))).size_full().overflow_y_scroll().track_scroll(&self.scroll).child(crate::ui::smooth::wheel(&self.scroll, scope));
        match self.hero.clone() {
            Some(m) => {
                let clip = self.hero_clip(f32::from(vh), window, cx);
                let (a, b, c) = (m.clone(), m.clone(), m.clone());
                let resume = self.rows.iter().find(|r| r.key == "cw").map_or(false, |r| r.items.iter().zip(&r.extra).any(|(x, e)| x.id == m.id && e.0.map_or(false, |p| p > 0.02)));
                page = page.child(hero::billboard(hero::Billboard {
                    m: &m,
                    height: hero_h,
                    y,
                    clip,
                    foot: 52.,
                    saved: crate::seen::status(&m.id).1,
                    resume,
                    on_play: Box::new(move |_, _, cx| Nav::play(&a, cx)),
                    on_save: Box::new(move |_, _, cx| {
                        bits::popped("hero-add");
                        crate::views::addto::toggle(&c, cx)
                    }),
                    on_info: Box::new(move |_, _, cx| Nav::detail(&b, cx)),
                }));
            }
            None => page = page.child(div().w_full().h(hero_h)),
        }

        // the rows, top to bottom; only the ones on (or near) the screen are drawn
        let mut below = div().relative().mt(px(-8.)).flex().flex_col().gap(px(30.)).pb(px(90.));
        let scroll = self.scroll.clone();
        let put = |below: gpui::Div, key: String, build: &mut dyn FnMut() -> gpui::Div| below.child(crate::ui::lazy::section(format!("{scope}:{key}"), &scroll, vh, || build()));

        if let Some(r) = self.rows.iter().find(|r| r.key == "cw") {
            below = put(below, "cw".into(), &mut || {
                let cards = r
                    .items
                    .iter()
                    .enumerate()
                    .map(|(i, m)| {
                        let (p, sub) = r.extra.get(i).cloned().unwrap_or((None, None));
                        let sub = sub.map(|s| s.split('\t').filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "));
                        let mm = m.clone();
                        poster::wide(format!("{scope}/cw/{}", m.id), m, poster::Wide { progress: Some(p.unwrap_or(0.)), sub: Some(sub.unwrap_or_default()), play: Some(Box::new(move |cx| Nav::play(&mm, cx))), ..Default::default() })
                    })
                    .collect();
                shelf(&format!("{scope}-cw"), "Continue Watching", None, r.spec.clone(), cards)
            });
        }
        if !self.live.is_empty() {
            let mut cards = Some(self.live_cards(cx));
            below = below.child(shelf(&format!("{scope}-live"), "Watching Now", None, None, cards.take().unwrap_or_default()));
        }
        let feed: Vec<&Value> = self.feed.iter().filter(|a| scope == "all" || a["title"]["type"].as_str() == Some(scope)).collect();
        if !feed.is_empty() {
            below = put(below, "said".into(), &mut || {
                let cards = feed.iter().take(20).enumerate().filter_map(|(i, a)| said_card(scope, i, a)).collect();
                shelf(&format!("{scope}-said"), "Activities", None, None, cards)
            });
        }
        for r in self.rows.iter().filter(|r| r.key == "crewpicks" || r.key == "follow") {
            below = put(below, r.key.clone(), &mut || shelf(&format!("{scope}-{}", r.key), &r.title, None, r.spec.clone(), posters(&format!("{scope}/{}", r.key), &r.items, poster::W)));
        }
        // for the two of you: what you and the person you watch with most would both like
        if let Some((pic, name, items)) = self.duo.as_ref().filter(|_| scope == "all") {
            below = put(below, "duo".into(), &mut || {
                let title = format!("For You and {name}");
                let me: Value = couch::state::get().core.db.get("couch_user").unwrap_or_default();
                let own = couch::state::get().core.db.get::<String>("own_pic").filter(|u| !u.is_empty()).or(me["avatar"].as_str().map(String::from));
                let us = [(own, me["name"].as_str().unwrap_or("You").to_string()), (pic.clone(), name.clone())];
                shelf_led(&format!("{scope}-duo"), &title, Some(bits::faces(&us, 26.).into_any_element()), fixed(&title, items), posters(&format!("{scope}/duo"), items, poster::W))
            });
        }
        let mine: Vec<Meta> = self.mine.iter().filter(|m| self.matches(m)).cloned().collect();
        if !mine.is_empty() {
            below = put(below, "mine".into(), &mut || shelf(&format!("{scope}-mine"), "My List", None, fixed("My List", &mine), posters(&format!("{scope}/mine"), &mine[..mine.len().min(30)], poster::W)));
        }
        if scope != "movie" && !self.fresh.is_empty() {
            below = put(below, "fresh".into(), &mut || {
                let cards = self
                    .fresh
                    .iter()
                    .map(|f| {
                        let (m, v) = (f.m.clone(), f.video.clone());
                        poster::wide(
                            format!("{scope}/fresh/{}", f.m.id),
                            &f.m,
                            poster::Wide { top: Some(f.title.clone()), sub: year_and_genres(&f.m), pic: f.pic.clone(), play: Some(Box::new(move |cx| Nav::play_episode(&m, v.clone(), cx))), ..Default::default() },
                        )
                    })
                    .collect();
                shelf(&format!("{scope}-fresh"), "Start Watching", None, None, cards)
            });
        }
        // the server's rows: trending first, the signs after it, picks for you after the second
        let plain: Vec<&Shelf> = self.server.iter().filter(|r| r.kind != "service").collect();
        let love: Vec<Meta> = self.love.iter().filter(|m| self.matches(m)).cloned().collect();
        let mut loved = love.len() < 4;
        let love_row = |below: gpui::Div| {
            put(below, "love".into(), &mut || {
                let cards = love.iter().map(|m| poster::wide(format!("{scope}/love/{}", m.id), m, poster::Wide { top: Some(m.name.clone()), sub: year_and_genres(m), ..Default::default() })).collect();
                shelf(&format!("{scope}-love"), "We Think You'll Love These", Some("i-thumb"), fixed("We Think You'll Love These", &love), cards)
            })
        };
        for (n, r) in plain.iter().enumerate() {
            let items: Vec<Meta> = r.items.iter().filter(|m| self.matches(m)).cloned().collect();
            let key = format!("srv-{}", r.key);
            if r.kind == "top10" {
                if items.len() >= 6 {
                    below = put(below, key.clone(), &mut || {
                        let cards = items.iter().take(10).enumerate().map(|(i, m)| poster::rank(format!("{scope}/{key}/{}", m.id), i, m)).collect();
                        shelf(&format!("{scope}-{key}"), &r.title, None, None, cards)
                    });
                }
            } else if items.len() >= 4 {
                below = put(below, key.clone(), &mut || shelf(&format!("{scope}-{key}"), &r.title, None, fixed(&r.title, &items), posters(&format!("{scope}/{key}"), &items, poster::W)));
            }
            if n == 0 && scope == "all" {
                below = below.child(
                    div()
                        .px(px(theme::GUTTER))
                        .py(px(6.))
                        .flex()
                        .gap(px(14.))
                        .child(promo("promo-clips", "brand/promo-clips.jpg", ["Can't pick?", "Flick."], "Famous scenes, one after another.", "Watch Clips", crate::Route::Clips))
                        .when(crate::views::scenes::on(), |d| d.child(promo("promo-game", "brand/promo-game.jpg", ["Five scenes.", "Five guesses."], "A new five every day. Beat your friends.", "Play", crate::Route::Scenes))),
                );
            }
            if n == 1.min(plain.len() - 1) && !loved {
                loved = true;
                below = love_row(below);
            }
        }
        if !loved {
            below = love_row(below);
        }
        // what's on each service: pick one, its titles are the row under it
        let services: Vec<(&Shelf, Vec<Meta>)> = self
            .server
            .iter()
            .filter(|r| r.kind == "service")
            .map(|r| (r, r.items.iter().filter(|m| self.matches(m)).cloned().collect::<Vec<_>>()))
            .filter(|r| r.1.len() >= 4)
            .collect();
        if !services.is_empty() {
            let on = services.iter().position(|r| r.0.key == self.svc).unwrap_or(0);
            let picks: Vec<gpui::AnyElement> = services
                .iter()
                .enumerate()
                .map(|(i, (r, _))| {
                    let k = r.key.clone();
                    bits::pill(SharedString::from(format!("{scope}-svc-{}", r.key)), None, r.service.clone(), if i == on { bits::Look::White } else { bits::Look::Card }, 40.)
                        .on_click(cx.listener(move |h, _, _, cx| {
                            if !crate::ui::rows::dragged() {
                                h.svc = k.clone();
                                spring::set(&format!("svc~{}", h.scope), 0.);
                                cx.notify();
                            }
                        }))
                        .into_any_element()
                })
                .collect();
            let mut picks = Some(picks);
            let (r, items) = &services[on];
            let a = spring::to(&format!("svc~{scope}"), 1., 0.4, 1.);
            below = below.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(13.))
                    .child(div().px(px(theme::GUTTER)).child(bits::heading("Streaming on")))
                    .child(crate::ui::rows::scroller(format!("{scope}-svcs"), div().id("svcs").overflow_x_scroll().flex().gap(px(9.)).px(px(theme::GUTTER)).py(px(3.)).children(picks.take().unwrap_or_default())))
                    .child(div().relative().opacity(spring::cl(a)).top(px((1. - a) * 14.)).child({
                        let id = SharedString::from(format!("{scope}-svc-row-{}", r.key));
                        crate::ui::rows::scroller(id.clone(), div().id(id).overflow_x_scroll().flex().gap(px(9.)).px(px(theme::GUTTER)).children(posters(&format!("{scope}/{}", r.key), items, poster::W)))
                    })),
            );
        }
        // scenes to sample: rest on one and it plays
        if scope == "all" && self.scenes.len() >= 4 {
            let vid = crate::ui::video::get(cx);
            let owner = vid.read(cx).owner.clone();
            let clip = owner.starts_with("card:").then(|| {
                let o = owner.clone();
                vid.update(cx, |x, _| {
                    let f = x.frame(&o, window)?;
                    let t = x.since.map_or(0., |t| t.elapsed().as_secs_f32());
                    Some((f, (t / 0.5).min(1.), t))
                })
            });
            let clip = clip.flatten();
            if clip.as_ref().map_or(false, |c| c.2 < 3.) {
                window.request_animation_frame();
            }
            let on = owner.trim_start_matches("card:").to_string();
            below = put(below, "scenes".into(), &mut || {
                let cards = self
                    .scenes
                    .iter()
                    .map(|m| {
                        let mm = m.clone();
                        card::card_preview(SharedString::from(format!("{scope}/scene/{}", m.id)), m, if m.id == on { clip.clone() } else { None }, move |_, _, cx| Nav::detail(&mm, cx))
                    })
                    .collect();
                shelf(&format!("{scope}-scenes"), "Watch a Scene", None, None, cards)
            });
        }
        // couch's catalogues; between them, rows with a point of view
        let moods: Vec<(&crate::shelves::Mood, Vec<Meta>)> = crate::shelves::today().into_iter().map(|m| (m, m.items.iter().filter(|x| self.matches(x)).cloned().collect::<Vec<_>>())).filter(|m| m.1.len() >= 4).collect();
        let mood_row = |below: gpui::Div, n: usize| match moods.get(n) {
            Some((m, items)) => put(below, format!("mood-{n}"), &mut || {
                shelf(&format!("{scope}-mood-{n}"), &m.title, Some(m.icon.as_str()), fixed(&m.title, items), posters(&format!("{scope}/mood-{n}"), items, 184.))
            }),
            None => below,
        };
        let rest: Vec<&Row> = self.rows.iter().filter(|r| !matches!(r.key.as_str(), "cw" | "follow" | "crewpicks")).collect();
        let has_top = self.server.iter().any(|r| r.kind == "top10");
        let mut n = 0;
        for r in rest {
            let top10 = r.key.contains("motn-top") || r.title.to_lowercase().starts_with("top 10");
            // (its own Top 10 only when the server has none for where you are)
            if top10 && has_top {
                continue;
            }
            if n == 3 && !self.arabic.is_empty() {
                below = put(below, "arabic".into(), &mut || arabic_row(scope, &self.arabic));
            }
            below = put(below, r.key.clone(), &mut || {
                let key = format!("{scope}/{}", r.key);
                let cards = if top10 { r.items.iter().take(10).enumerate().map(|(i, m)| poster::rank(format!("{key}/{}", m.id), i, m)).collect() } else { posters(&key, &r.items, poster::W) };
                shelf(&format!("{scope}-{}", r.key), &r.title, None, if top10 { None } else { r.spec.clone() }, cards)
            });
            if n < 3 {
                below = mood_row(below, n);
            }
            n += 1;
        }
        for k in n..3 {
            below = mood_row(below, k);
        }
        if n <= 3 && !self.arabic.is_empty() {
            below = put(below, "arabic".into(), &mut || arabic_row(scope, &self.arabic));
        }
        // everything else: what your sources have, and the genres
        if !self.browse.is_empty() || !self.genres.1.is_empty() {
            let genres = self.genre_specs().into_iter().map(|spec| {
                let g = spec.genre.clone().unwrap_or_default();
                bits::pill(SharedString::from(format!("{scope}-genre-{g}")), None, g, bits::Look::Card, 40.).on_click(move |_, _, cx| Nav::go(crate::Route::Catalog(spec.clone()), cx))
            });
            let catalogs = self.browse.iter().enumerate().map(|(i, c)| {
                let kind = match c["type"].as_str().unwrap_or("") {
                    "movie" => "Movies",
                    "series" => "Series",
                    _ => "",
                };
                let name = c["name"].as_str().unwrap_or("").to_string();
                let label = if kind.is_empty() || name.to_lowercase().contains(&kind.to_lowercase()) { name.clone() } else { format!("{name} {kind}") };
                let spec = views_catalog::Spec { title: label.clone(), catalog: c.clone(), ..Default::default() };
                bits::pill(SharedString::from(format!("{scope}-browse-{i}")), None, label, bits::Look::Card, 40.).on_click(move |_, _, cx| Nav::go(crate::Route::Catalog(spec.clone()), cx))
            });
            below = below.child(
                div()
                    .px(px(theme::GUTTER))
                    .flex()
                    .flex_col()
                    .gap(px(13.))
                    .child(bits::heading("Categories"))
                    .child(div().flex().flex_wrap().gap(px(9.)).children(genres).children(catalogs)),
            );
        }
        let page = page.child(below);
        // at Christmas, a little snow at the very top (nothing's drawn again for it once you've gone further down, or elsewhere)
        let seen = 1. - (y / 130.).clamp(0., 1.);
        if self.scope != "all" || seen < 0.02 || !crate::season::christmas() {
            return page;
        }
        if !self.snowing && window.is_window_active() {
            self.snowing = true;
            cx.spawn(async move |this, cx| {
                crate::timer::after(std::time::Duration::from_millis(30)).await;
                let _ = this.update(cx, |h, cx| {
                    h.snowing = false;
                    cx.notify();
                });
            })
            .detach();
        }
        page.child(crate::season::snow(seen))
    }
}

/// "Arabic": its collections, each a poster that opens all of it.
fn arabic_row(scope: &str, list: &[Value]) -> gpui::Div {
    let cards = list
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let name = c["name"].as_str().unwrap_or("").to_string();
            let items: Vec<Meta> = c["rows"]
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|r| r["items"].as_array().cloned().unwrap_or_default())
                .filter_map(|x| serde_json::from_value::<Meta>(x).ok())
                .collect();
            let spec = views_catalog::Spec { title: name.clone(), fixed: Some(items), ..Default::default() };
            let m = Meta { id: format!("arabic:{i}"), name: name.clone(), poster: c["poster"].as_str().map(String::from), ..Default::default() };
            poster::collection(format!("{scope}/arabic/{i}"), &m, move |_, _, cx| Nav::go(crate::Route::Catalog(spec.clone()), cx))
        })
        .collect();
    shelf(&format!("{scope}-arabic"), "Arabic", None, None, cards)
}

/// "because you watched X": recommendations for your two latest finishes,
/// without anything you've already seen or started
async fn because_you_watched() -> Vec<Row> {
    let simkl = api::call::<Value>("my_lists", json!({})).await.unwrap_or_default();
    let (done, mut seen): (Vec<Meta>, std::collections::HashSet<String>) = if simkl["simkl"].as_bool() == Some(true) {
        let list = |k: &str| -> Vec<Meta> { simkl[k].as_array().into_iter().flatten().filter_map(|m| serde_json::from_value::<Meta>(m.clone()).ok()).filter(|m| !m.id.is_empty()).collect() };
        let done = list("completed");
        let seen = done.iter().chain(list("watching").iter()).map(|m| m.id.clone()).collect();
        (done, seen)
    } else {
        let mut items = api::call::<Vec<Value>>("library_list", json!({})).await.unwrap_or_default();
        items.sort_by(|a, b| b["state"]["lastWatched"].as_str().unwrap_or("").cmp(a["state"]["lastWatched"].as_str().unwrap_or("")));
        let seen = items.iter().filter_map(|i| i["_id"].as_str().map(String::from)).collect();
        let done = items
            .iter()
            .filter(|i| i["state"]["timesWatched"].as_i64().unwrap_or(0) > 0 || crate::api::flag(&i["state"]["flaggedWatched"]))
            .map(|i| Meta { id: i["_id"].as_str().unwrap_or("").into(), kind: i["type"].as_str().unwrap_or("").into(), name: i["name"].as_str().unwrap_or("").into(), ..Default::default() })
            .filter(|m| !m.id.is_empty())
            .collect();
        (done, seen)
    };
    // what you loved (a 10, or a favourite) and liked (7 to 9), newest first
    let lib = api::call::<Vec<Value>>("library_list", json!({})).await.unwrap_or_default();
    let known: std::collections::HashMap<String, Meta> = lib
        .iter()
        .filter_map(|i| {
            let id = i["_id"].as_str()?.to_string();
            Some((id.clone(), Meta { id, kind: i["type"].as_str().unwrap_or("").into(), name: i["name"].as_str().unwrap_or("").into(), ..Default::default() }))
        })
        .collect();
    let ratings = couch::commands::local_ratings(couch::state::get());
    let mut rated: Vec<(String, i64, u64)> = ratings
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(k, v)| Some((k.clone(), v["rating"].as_i64()?, v["at"].as_u64().unwrap_or(0))))
        .collect();
    rated.sort_by(|a, b| b.2.cmp(&a.2));
    let favs: Vec<Meta> = api::call::<Value>("crew_social", json!({ "method": "GET", "path": "/v1/favs", "body": Value::Null }))
        .await
        .ok()
        .and_then(|v| v["favs"].as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|f| serde_json::from_value::<Meta>(f).ok())
        .filter(|m| !m.id.is_empty() && !m.name.is_empty())
        .collect();
    let loved: Vec<Meta> = rated.iter().filter(|r| r.1 >= 10).filter_map(|r| known.get(&r.0).cloned()).chain(favs).collect();
    let liked: Vec<Meta> = rated.iter().filter(|r| (7..=9).contains(&r.1)).filter_map(|r| known.get(&r.0).cloned()).collect();

    let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut picks: Vec<(Meta, &'static str)> = vec![];
    for (list, why, n) in [(loved, "Because You Loved", 1), (liked, "Because You Liked", 1), (done, "Because You Watched", 2)] {
        let mut took = 0;
        for m in list {
            if took >= n || m.name.is_empty() || !used.insert(m.id.clone()) {
                continue;
            }
            picks.push((m, why));
            took += 1;
        }
    }
    let mut rows = vec![];
    for (m, why) in picks {
        let items: Vec<Meta> = like(&m).await.into_iter().filter(|r| !seen.contains(&r.id)).collect();
        for r in &items {
            seen.insert(r.id.clone());
        }
        if items.len() >= 4 {
            let title = format!("{why} {}", m.name);
            let spec = views_catalog::Spec { title: title.clone(), fixed: Some(items.clone()), ..Default::default() };
            rows.push(Row { key: format!("byw-{}", m.id), title, items, extra: vec![], spec: Some(spec) });
        }
    }
    rows
}


/// Titles like this one (TMDB's picks, with their real ids, so they open, show logos, and can be checked
/// against what you've seen).
async fn like(m: &Meta) -> Vec<Meta> {
    let ex = api::call::<Value>("meta_enrich", json!({ "kind": m.kind, "id": m.id })).await.unwrap_or_default();
    let recs: Vec<Meta> = ex["recommendations"].as_array().into_iter().flatten().filter_map(|r| serde_json::from_value::<Meta>(r.clone()).ok()).take(18).collect();
    let jobs = recs.into_iter().map(|r| async move {
        if !r.id.starts_with("tmdb:") {
            return Some(r);
        }
        let v = api::call::<Value>("tmdb_resolve", json!({ "kind": r.kind, "id": r.id })).await.ok()?;
        let mut r = r;
        r.id = v["id"].as_str()?.to_string();
        r.kind = v["type"].as_str().unwrap_or(&r.kind).to_string();
        Some(r)
    });
    futures::future::join_all(jobs).await.into_iter().flatten().collect()
}

/// What you and someone (the person you watch with most, if nobody's named) would both like: more like what you watched together, what
/// they love and what you've saved, less anything either of you has seen. (As the iPhone app picks them.)
pub(super) async fn for_two(who: Option<&str>) -> Option<(Option<String>, String, Vec<Meta>)> {
    let v = api::call::<Value>("crew_social", json!({ "method": "GET", "path": "/v1/together", "body": Value::Null })).await.ok()?;
    let b = v["with"].as_array()?.iter().find(|p| who.is_none() || p["id"].as_str() == who)?.clone();
    let list = |v: &Value| -> Vec<Meta> { v.as_array().into_iter().flatten().filter_map(|t| serde_json::from_value::<Meta>(t.clone()).ok()).filter(|m| !m.id.is_empty()).collect() };
    let (together, loved) = (list(&b["titles"]), list(&b["loved"]));
    if together.is_empty() {
        return None;
    }
    let (plan, going, done) = super::library::three().await;
    let base = |id: &str| id.split(':').next().unwrap_or(id).to_string();
    let mut seen: std::collections::HashSet<String> = b["seen"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(base)).collect();
    seen.extend(plan.iter().chain(&going).chain(&done).chain(&together).map(|m| m.id.clone()));
    // the seeds, turn about: together first (it's the taste you share), then theirs, then yours
    let mine: Vec<Meta> = plan.into_iter().chain(going).take(2).collect();
    let mut seeds: Vec<Meta> = vec![];
    for i in 0..3 {
        for lane in [&together[..together.len().min(3)], &loved[..loved.len().min(2)], &mine[..]] {
            if let Some(m) = lane.get(i).filter(|m| !seeds.iter().any(|s| s.id == m.id)) {
                seeds.push(m.clone());
            }
        }
    }
    let rows = futures::future::join_all(seeds.iter().take(6).map(like)).await;
    let mut out: Vec<Meta> = vec![];
    for i in 0..18 {
        for r in rows.iter().filter_map(|r| r.get(i)) {
            if out.len() < 16 && r.poster.is_some() && seen.insert(r.id.clone()) {
                out.push(r.clone());
            }
        }
    }
    (out.len() >= 5).then(|| (b["avatar"].as_str().map(String::from), b["name"].as_str().unwrap_or("a friend").to_string(), out))
}

/// Continue watching, with "up next" added: for each show whose last episode
/// you finished (recently), the next one that's out and unwatched, placed by
/// when you watched. (Shows a half-watched episode is already in the row for.)
async fn with_next_up(items: Vec<Value>) -> Vec<Value> {
    let have: std::collections::HashSet<String> = items.iter().filter_map(|i| i["_id"].as_str().or(i["id"].as_str()).map(|x| x.split(':').next().unwrap_or(x).to_string())).collect();
    let lib = api::call::<Vec<Value>>("library_list", json!({})).await.unwrap_or_default();
    let th = couch::state::get().core.settings().playback.watched_threshold as f64 / 100.;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    let cands: Vec<Value> = lib
        .into_iter()
        .filter(|i| i["type"] == "series" && i["removed"].as_bool() != Some(true) && i["state"]["dismissed"].as_bool() != Some(true))
        .filter(|i| i["_id"].as_str().map_or(false, |id| !have.contains(id)))
        .filter(|i| i["state"]["video_id"].as_str().map_or(false, |v| v.split(':').count() == 3))
        .filter(|i| {
            // finished the episode it was on (back at 0, or past the watched mark)
            let (d, t) = (i["state"]["duration"].as_f64().unwrap_or(0.), i["state"]["timeOffset"].as_f64().unwrap_or(0.));
            t <= 0. || (d > 0. && t >= d * th)
        })
        // watched in the last two months
        .filter(|i| now - couch::library::parse_iso(i["state"]["lastWatched"].as_str().unwrap_or("")) < 60 * 86_400_000)
        .collect();
    let today = couch::integrations::tmdb::today_str();
    let found = futures::future::join_all(cands.into_iter().take(12).map(|i| {
        let today = today.clone();
        async move {
            let id = i["_id"].as_str()?.to_string();
            let full = api::call::<Value>("meta_get", json!({ "kind": "series", "id": id, "hint": Value::Null })).await.ok()?;
            let eps = crate::playback::ordered(&full);
            let cur = i["state"]["video_id"].as_str()?;
            let at = eps.iter().position(|v| v["id"].as_str() == Some(cur))?;
            let seen: Vec<String> = i["state"]["watchedIds"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            let next = eps[at + 1..].iter().find(|v| {
                v["season"].as_i64().unwrap_or(0) > 0
                    && v["id"].as_str().map_or(false, |x| !seen.iter().any(|s| s == x))
                    && v["released"].as_str().filter(|r| !r.is_empty()).map_or(false, |r| &r[..r.len().min(10)] <= today.as_str())
            })?;
            let mut e = i.clone();
            // out in the last ten days: a new episode, first in the row
            let rel = next["released"].as_str().unwrap_or("");
            if !rel.is_empty() && &rel[..rel.len().min(10)] >= couch::integrations::tmdb::day_str(-10).as_str() {
                e["_new"] = json!(true);
            }
            e["state"]["video_id"] = next["id"].clone();
            e["state"]["timeOffset"] = json!(0);
            e["state"]["duration"] = json!(0);
            e["_next"] = json!(true);
            Some(e)
        }
    }))
    .await;
    let mut all: Vec<Value> = items.into_iter().chain(found.into_iter().flatten()).collect();
    // new episodes first, then what you watched last
    all.sort_by_key(|i| (i["_new"].as_bool() != Some(true), -couch::library::parse_iso(i["state"]["lastWatched"].as_str().unwrap_or(""))));
    all
}

/// The continue-watching row: what you're in the middle of, plus up-next episodes.
async fn cw_row() -> Option<(Vec<Meta>, Vec<(Option<f32>, Option<String>)>)> {
    let items = api::call::<Vec<Value>>("continue_watching", json!({})).await.ok()?;
                // plus the next episode of shows you finished an episode of, in
                // the order you watched them
                let items = with_next_up(items).await;
                let mut metas: Vec<Meta> = vec![];
                let mut extra = vec![];
                for v in items {
                    let m = Meta {
                        id: v["_id"].as_str().or(v["id"].as_str()).unwrap_or("").into(),
                        kind: v["type"].as_str().unwrap_or("").into(),
                        name: v["name"].as_str().unwrap_or("").into(),
                        poster: v["poster"].as_str().map(|s| s.into()),
                        background: v["background"].as_str().map(|s| s.into()),
                        logo: v["logo"].as_str().map(|s| s.into()),
                        ..Default::default()
                    };
                    if m.id.is_empty() {
                        continue;
                    }
                    let st = &v["state"];
                    let d = st["duration"].as_f64().unwrap_or(0.);
                    let p = (d > 0.).then(|| (st["timeOffset"].as_f64().unwrap_or(0.) / d) as f32);
                    let vid = st["video_id"].as_str().unwrap_or("");
                    let parts: Vec<&str> = vid.split(':').collect();
                    let ep = if parts.len() == 3 { format!("S{} E{}", parts[1], parts[2]) } else { String::new() };
                    // what's left, like "2h 43m left"
                    let left = (d > 0.).then(|| ((d - st["timeOffset"].as_f64().unwrap_or(0.)).max(0.) / 60000.).round() as i64).map(|m| match m {
                        0 => "Almost done".to_string(),
                        m if m >= 60 => format!("{}h {}m left", m / 60, m % 60),
                        m => format!("{m}m left"),
                    });
                    let left = if v["_new"].as_bool() == Some(true) {
                        Some("New episode".to_string())
                    } else if v["_next"].as_bool() == Some(true) {
                        Some("Up next".to_string())
                    } else {
                        left
                    };
                    let sub = (!ep.is_empty() || left.is_some()).then(|| format!("{ep}\t{}", left.unwrap_or_default()));
                    metas.push(m);
                    extra.push((p, sub));
                }
    Some((metas, extra))
}

impl Home {
    /// for TV mode: the billboard's title and the rows, as they are now
    pub fn tv(&self) -> (Option<Meta>, &Vec<Row>) {
        (self.hero.clone(), &self.rows)
    }
    fn set_cw(&mut self, metas: Vec<Meta>, extra: Vec<(Option<f32>, Option<String>)>, cx: &mut Context<Self>) {
        self.rows.retain(|r| r.key != "cw");
        if !metas.is_empty() {
            let spec = views_catalog::Spec { title: "Continue Watching".into(), fixed: Some(metas.clone()), ..Default::default() };
            self.rows.insert(0, Row { key: "cw".into(), title: "Continue Watching".into(), items: metas, extra, spec: Some(spec) });
        }
        cx.notify();
    }
    /// Back on Home (after watching something): the row shows where you stopped.
    /// Once now, and again shortly (closing the player saves a moment later).
    pub fn reload_cw(&mut self, cx: &mut Context<Self>) {
        if self.scope != "all" {
            return;
        }
        cx.spawn(async move |this, cx| {
            for wait in [0u64, 1500, 4000] {
                crate::timer::after(std::time::Duration::from_millis(wait)).await;
                if let Some((metas, extra)) = cw_row().await {
                    if this.update(cx, |v, cx| v.set_cw(metas, extra, cx)).is_err() {
                        break;
                    }
                }
            }
        })
        .detach();
    }
}

