//! Someone's page: what they're on right now, how alike your taste is, what they're in the middle of, what
//! they finished (with their stars), what they said, and what's next on their list. As the iPhone app has it.
use super::couch::{list_card, live, meta_of, quiet};
use crate::api::{self, sized, Meta};
use crate::theme;
use crate::ui::{bits, icon, poster, spring};
use crate::{Nav, Route};
use gpui::{div, linear_color_stop, linear_gradient, prelude::*, px, AnyElement, Context, FontWeight, ObjectFit, ScrollHandle, SharedString, Window};
use crate::ui::img;
use serde_json::{json, Value};

pub struct Member {
    pub id: String,
    data: Option<Value>,
    /// my own taste, to match against theirs
    mine: Option<Value>,
    me: String,
    /// what they're watching this minute (from the couch's list)
    now: Option<Value>,
    lists: Vec<Value>,
    /// what the two of you would both like (when you've watched together)
    duo: Vec<Meta>,
    scroll: ScrollHandle,
}

/// How alike two people's taste is: watching the same things counts,
/// agreeing on scores counts more. (pct, both watched, both loved, they loved + you haven't seen)
fn taste_match(me: &Value, them: &Value) -> Option<(i64, usize, Vec<Value>, Vec<Value>)> {
    let ids = |t: &Value| -> std::collections::HashSet<String> { t["ids"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect() };
    let (a, b) = (ids(me), ids(them));
    if a.is_empty() || b.is_empty() {
        return None;
    }
    let both = a.intersection(&b).count();
    let union = a.len() + b.len() - both;
    let overlap = ((both as f64 / union.max(1) as f64).sqrt() * 1.7).min(1.);
    let (mut diff, mut rated) = (0., 0);
    if let Some(mr) = me["ratings"].as_object() {
        for (id, r) in mr {
            if let (Some(r), Some(o)) = (r.as_f64(), them["ratings"][id].as_f64()) {
                diff += (r - o).abs();
                rated += 1;
            }
        }
    }
    let agree = if rated > 0 { 1. - diff / rated as f64 / 9. } else { 0. };
    let score = if rated >= 3 { 0.55 * agree + 0.45 * overlap } else { overlap };
    let pct = ((score * 100.).round() as i64).clamp(1, 99);
    let mine_loved: std::collections::HashSet<String> = me["ratings"].as_object().into_iter().flatten().filter(|(_, r)| r.as_f64().unwrap_or(0.) >= 8.).map(|(k, _)| k.clone()).collect();
    let loved: Vec<Value> = them["loved"].as_array().cloned().unwrap_or_default();
    let both_loved = loved.iter().filter(|i| i["id"].as_str().map_or(false, |id| mine_loved.contains(id))).take(20).cloned().collect();
    let for_you = loved.iter().filter(|i| i["id"].as_str().map_or(false, |id| !a.contains(id))).take(20).cloned().collect();
    Some((pct, both, both_loved, for_you))
}

fn match_word(p: i64) -> &'static str {
    match p {
        85.. => "Taste twins",
        70.. => "Same couch energy",
        50.. => "Pretty in sync",
        30.. => "Some overlap",
        _ => "Opposites attract",
    }
}

fn metas(v: &Value) -> Vec<(Meta, Value)> {
    v.as_array().into_iter().flatten().map(|x| (meta_of(x), x.clone())).filter(|(m, _)| !m.id.is_empty() && !m.name.is_empty()).collect()
}

/// A ring that fills to how alike you are.
fn ring(pct: i64, size: f32) -> AnyElement {
    let k = spring::enter("match", 1.1) * pct as f32 / 100.;
    let track = move |upto: f32, a: f32, b: &gpui::Bounds<gpui::Pixels>, window: &mut Window| {
        if upto <= 0.002 {
            return;
        }
        let (cx, cy, r) = (f32::from(b.origin.x) + size / 2., f32::from(b.origin.y) + size / 2., size / 2. - 4.);
        let at = |t: f32| {
            let w = t * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
            gpui::point(px(cx + r * w.cos()), px(cy + r * w.sin()))
        };
        let mut p = gpui::PathBuilder::stroke(px(7.));
        p.move_to(at(0.));
        let n = (90. * upto).ceil().max(2.) as usize;
        for i in 1..=n {
            p.line_to(at(upto * i as f32 / n as f32));
        }
        if let Ok(p) = p.build() {
            window.paint_path(p, gpui::white().opacity(a));
        }
    };
    div()
        .relative()
        .flex_none()
        .size(px(size))
        .flex()
        .items_center()
        .justify_center()
        .child(gpui::canvas(|_, _, _| (), move |b, _, window, _| { track(1., 0.12, &b, window); track(k.clamp(0., 1.), 1., &b, window); }).absolute().size_full())
        .child(div().text_size(px(size * 0.27)).font_weight(FontWeight::BOLD).child(format!("{pct}%")))
        .into_any_element()
}

async fn get(path: String) -> Option<Value> {
    api::call::<Value>("crew_social", json!({ "method": "GET", "path": path, "body": Value::Null })).await.ok()
}

impl Member {
    pub fn new(id: String, cx: &mut Context<Self>) -> Self {
        let i = id.clone();
        crate::ui::smooth::reset("member");
        spring::set("match", 0.);
        cx.spawn(async move |this, cx| {
            let me = api::call::<Value>("discord_me", json!({})).await.ok().and_then(|v| v["id"].as_str().map(String::from)).unwrap_or_default();
            let (page, crew, lists) = futures::join!(get(format!("/v1/profile/{i}")), api::call::<Value>("crew_list", json!({})), get(format!("/v1/me/lists/of/{i}")));
            let _ = this.update(cx, |m, cx| {
                m.data = Some(page.unwrap_or(Value::Null));
                m.me = me.clone();
                m.now = crew.ok().and_then(|c| c["members"].as_array()?.iter().find(|x| x["id"].as_str() == Some(i.as_str()) && x["watching"]["title"].is_string()).cloned());
                m.lists = lists.and_then(|v| v["lists"].as_array().cloned()).unwrap_or_default();
                cx.notify();
            });
            if !me.is_empty() && me != i {
                let mine = get(format!("/v1/profile/{me}")).await;
                let _ = this.update(cx, |m, cx| {
                    m.mine = mine.map(|v| v["profile"]["taste"].clone());
                    cx.notify();
                });
                if let Some(d) = super::home::for_two(Some(&i)).await {
                    let _ = this.update(cx, |m, cx| {
                        m.duo = d.2;
                        cx.notify();
                    });
                }
            }
        })
        .detach();
        Self { id, data: None, mine: None, me: String::new(), now: None, lists: vec![], duo: vec![], scroll: ScrollHandle::new() }
    }
}

impl Render for Member {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let g = theme::GUTTER;
        let full = f32::from(window.viewport_size().width) - g * 2.;
        let d = self.data.clone().unwrap_or_default();
        let p = &d["profile"];
        let name = d["name"].as_str().unwrap_or("").to_string();
        let first = name.split(' ').next().unwrap_or("").to_string();
        let mine = !self.me.is_empty() && self.me == self.id;
        let n = |v: &Value| v.as_i64().unwrap_or(0);

        // ---- the top of the page: the picture of something they love, faint, and them
        const TOP: f32 = 330.;
        let y = -f32::from(self.scroll.offset().y);
        let art = metas(&p["taste"]["loved"]).into_iter().chain(metas(&d["favs"])).chain(metas(&p["recent"])).find_map(|(m, _)| poster::art_url(&m)).map(|u| crate::net::fit(&sized(&u, "original"), crate::ui::view_w()));
        let stats: Vec<AnyElement> = [("movies", "movies"), ("shows", "series"), ("episodes", "episodes")]
            .into_iter()
            .filter(|(k, _)| n(&p["stats"][*k]) > 0)
            .map(|(k, l)| div().child(format!("{} {l}", n(&p["stats"][k]))).into_any_element())
            .collect();
        // what they've earned (the words the server gives, with couch's own icons)
        let badges: Vec<AnyElement> = d["badges"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|b| {
                let (ic, c) = match b["key"].as_str()? {
                    "crown" | "most" => ("i-star", theme::gold()),
                    "streak" => ("i-bolt", gpui::rgb(0xff9f0a)),
                    "films" => ("i-film", gpui::rgb(0xffffff)),
                    "binge" => ("tv-fill", gpui::rgb(0xffffff)),
                    "fan" => ("i-heart-on", gpui::rgb(0xff6482)),
                    _ => ("i-check", gpui::rgb(0xffffff)),
                };
                let ic = if b["key"] == "crown" { crate::ui::rank::crown(17.).into_any_element() } else { icon(ic, 16.).text_color(c).into_any_element() };
                Some(div().flex().items_center().gap(px(7.)).child(ic).child(div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(crate::ui::cap(b["label"].as_str()?))).into_any_element())
            })
            .collect();
        let streak = if mine { 0 } else { crate::views::crewx::together_streak(&self.id) };
        let pro = d["pro"].as_bool().unwrap_or_else(|| crate::ui::rank::pro(&self.id));
        let champ = d["badges"].as_array().is_some_and(|b| b.iter().any(|b| b["key"] == "crown"));
        let head = div()
            .relative()
            .flex_none()
            .w_full()
            .h(px(TOP))
            .overflow_hidden()
            .children(art.map(|u| img(u).absolute().left_0().top(px(spring::snap(y * 0.36))).w_full().h(px(TOP * 1.5)).object_fit(ObjectFit::Cover).opacity(0.6)))
            .child(div().absolute().size_full().bg(linear_gradient(180., linear_color_stop(theme::black(0.25), 0.), linear_color_stop(theme::black(1.), 1.))))
            .child(
                div()
                    .absolute()
                    .left(px(g))
                    .right(px(g))
                    .bottom(px(10.))
                    .flex()
                    .items_end()
                    .gap(px(24.))
                    .child(bits::avatar(d["avatar"].as_str(), &name, 124.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .pb(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.))
                                    .child(div().min_w_0().truncate().text_size(px(38.)).line_height(px(46.)).font_weight(FontWeight::BOLD).child(crate::ui::emoji::text(&name, 38.)))
                                    // Pro, and the endless champion
                                    .when(pro, |e| e.child(crate::ui::rank::star(26.)))
                                    .when(champ, |e| e.child(crate::ui::rank::crown(26.))),
                            )
                            .when(!stats.is_empty(), |e| e.child(div().mt(px(2.)).text_size(px(15.)).text_color(theme::label2()).child(bits::dots(stats))))
                            .when(!badges.is_empty() || streak >= 2, |e| {
                                e.child(div().mt(px(11.)).flex().flex_wrap().gap_x(px(20.)).gap_y(px(6.)).children(badges).when(streak >= 2, |e| {
                                    e.child(div().flex().items_center().gap(px(5.)).text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(crate::ui::emoji::text("🔥", 14.)).child(format!("{streak} nights together")))
                                }))
                            }),
                    )
                    .when(!mine && self.data.is_some(), |e| {
                        let id = self.id.clone();
                        e.child(bits::pill("m-pick", Some("i-heart-on"), "Pick Something Together", bits::Look::Glass, 44.).on_click(move |_, _, cx| crate::views::pick::with(id.clone(), cx)))
                    })
                    // their bell: hear when they sit down to something
                    .when(!mine && self.data.is_some(), |e| {
                        let on = crate::bar::rings(&self.id);
                        let (id, who) = (self.id.clone(), first.clone());
                        e.child(
                            div()
                                .id("m-bell-tip")
                                .tooltip(crate::ui::tip(if on { "You hear when they start watching" } else { "Hear when they start watching" }))
                                .child(bits::round("m-bell", if on { "bell-fill" } else { "bell" }, 44., Some(if on { bits::Look::White } else { bits::Look::Glass })).on_click(move |_, _, cx| {
                                    bits::popped("m-bell");
                                    crate::bar::ring(id.clone(), who.clone(), !on, cx)
                                })),
                        )
                    })
                    .when(mine, |e| e.child(bits::pill("m-settings", Some("settings-fill"), "Settings", bits::Look::Glass, 40.).on_click(|_, _, cx| Nav::go(Route::Settings, cx)))),
            );

        // ---- the rows
        let id = self.id.clone();
        let run = |t: &str, key: &str, gap: f32, cards: Vec<AnyElement>| {
            let k = SharedString::from(format!("m-{id}-{key}"));
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(11.))
                .child(div().px(px(g)).child(bits::heading(t.to_string())))
                .child(crate::ui::rows::scroller(k.clone(), div().id(k).overflow_x_scroll().flex().gap(px(gap)).px(px(g)).children(cards)))
        };
        let posters = |key: &str, l: &[(Meta, Value)]| -> Vec<AnyElement> { l.iter().map(|(m, _)| poster::poster(format!("m-{id}/{key}/{}", m.id), m, poster::W)).collect() };
        let mut page = div()
            .id("member")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(crate::ui::smooth::wheel(&self.scroll, "member"))
            .pb(px(90.))
            .flex()
            .flex_col()
            .gap(px(32.))
            .child(head);
        if self.data.is_none() {
            return page.child(div().px(px(g)).flex().gap(px(9.)).children((0..8).map(|_| div().flex_none().w(px(poster::W)).h(px(poster::W * 1.5)).rounded(px(poster::R)).bg(gpui::rgb(0x141414)))));
        }

        // on now: a way to join them; and how alike you are; and their game
        let half = ((full - 14.) / 2.).floor();
        // (two of them beside the picture of what they're watching: as tall as it is)
        let h = (half * 0.4).clamp(200., 270.).round();
        let beside = self.now.is_some() && !mine;
        let ch = if beside { ((h - 14.) / 2.).max(100.) } else { 118. };
        let mut cards: Vec<AnyElement> = vec![];
        let matched = if mine { None } else { self.mine.as_ref().and_then(|me| taste_match(me, &p["taste"])) };
        if let Some((pct, both, _, _)) = &matched {
            cards.push(
                div()
                    .h(px(ch))
                    .px(px(20.))
                    .rounded(px(18.))
                    .bg(gpui::rgb(0x1c1c1c))
                    .flex()
                    .items_center()
                    .gap(px(20.))
                    .child(ring(*pct, 82.))
                    .child(
                        div()
                            .child(div().text_size(px(21.)).line_height(px(27.)).font_weight(FontWeight::BOLD).child(match_word(*pct)))
                            .child(div().text_size(px(14.)).line_height(px(20.)).text_color(theme::label2()).child(format!("You've both watched {both} of the same things"))),
                    )
                    .into_any_element(),
            );
        }
        let (best, today) = (n(&d["game"]["bestRun"]), d["game"]["today"].as_i64());
        if super::scenes::on() && (best > 0 || today.is_some()) {
            let (a, b) = match today {
                Some(t) => (format!("Scored {} on today's five", thousands(t)), if mine { "See how everyone else did" } else { "Think you can score higher?" }),
                None => (format!("Best endless run: {}", thousands(best)), if mine { "Can you go further?" } else { "Can you outlast them?" }),
            };
            cards.push(
                div()
                    .h(px(ch))
                    .px(px(20.))
                    .rounded(px(18.))
                    .bg(gpui::rgb(0x1c1c1c))
                    .flex()
                    .items_center()
                    .gap(px(18.))
                    .child(div().flex_none().size(px(58.)).rounded(px(15.)).bg(linear_gradient(180., linear_color_stop(gpui::rgb(0xecc66f), 0.), linear_color_stop(gpui::rgb(0xc9963a), 1.))).flex().items_center().justify_center().child(icon("film-fill", 27.).text_color(gpui::rgb(0x2a1c00))))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().text_size(px(17.)).line_height(px(23.)).font_weight(FontWeight::SEMIBOLD).child(a))
                            .child(div().truncate().text_size(px(14.)).line_height(px(20.)).text_color(theme::label2()).child(b)),
                    )
                    .child(bits::pill("m-play", None, "Play", bits::Look::White, 38.).on_click(|_, _, cx| Nav::go(Route::Scenes, cx)))
                    .into_any_element(),
            );
        }
        if let Some(now) = self.now.as_ref().filter(|_| !mine) {
            let asked = crate::together::get(cx).read(cx).asking.as_ref().is_some_and(|a| a.1 == self.id);
            let side = div().flex_1().min_w_0().flex().flex_col().gap(px(14.)).children(std::mem::take(&mut cards));
            page = page.child(div().flex_none().px(px(g)).flex().gap(px(14.)).child(live(now, half, h, asked)).child(side));
        }
        if !cards.is_empty() {
            page = page.child(div().flex_none().px(px(g)).flex().flex_wrap().gap(px(14.)).children(cards.into_iter().map(|c| div().flex_none().w(px(half)).child(c))));
        }

        if let Some((_, _, both_loved, for_you)) = matched {
            let bl = metas(&Value::Array(both_loved));
            if !bl.is_empty() {
                page = page.child(run("You Both Loved", "both", 9., posters("both", &bl)));
            }
            let fy = metas(&Value::Array(for_you));
            if !fy.is_empty() {
                page = page.child(run(&format!("{first} Loved, You Haven't Seen"), "foryou", 9., posters("foryou", &fy)));
            }
        }
        let watching = metas(&p["watching"]);
        if !watching.is_empty() {
            let cards = watching
                .iter()
                .map(|(m, raw)| {
                    let eps = raw["eps"].as_array().and_then(|e| Some((e.first()?.as_i64()?, e.get(1)?.as_i64()?))).filter(|e| e.1 > 0);
                    let pct = raw["pct"].as_i64().filter(|p| *p > 0);
                    let sub = [raw["spot"].as_str().filter(|s| !s.is_empty()).map(String::from), eps.map(|(a, b)| format!("{} of {b} episodes", a.min(b))), pct.filter(|_| eps.is_none()).map(|p| format!("{p}% in"))]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" · ");
                    let progress = eps.map(|(a, b)| a as f32 / b as f32).or(pct.map(|p| p as f32 / 100.));
                    poster::wide(format!("m-{id}/on/{}", m.id), m, poster::Wide { progress, sub: Some(sub), ..Default::default() })
                })
                .collect();
            page = page.child(run("Currently Watching", "on", 9., cards));
        }
        if !self.duo.is_empty() {
            let duo: Vec<(Meta, Value)> = self.duo.iter().map(|m| (m.clone(), Value::Null)).collect();
            page = page.child(run(&if first.is_empty() { "For the Two of You".to_string() } else { format!("For You and {first}") }, "duo", 9., posters("duo", &duo)));
        }
        let recent = metas(&p["recent"]);
        if !recent.is_empty() {
            let cards = recent
                .iter()
                .map(|(m, raw)| {
                    div()
                        .flex_none()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(9.))
                        .child(poster::poster(format!("m-{id}/recent/{}", m.id), m, poster::W))
                        .children(raw["rating"].as_i64().filter(|r| *r > 0).map(|r| poster::stars(r, 13.)))
                        .into_any_element()
                })
                .collect();
            page = page.child(run("Recently Finished", "recent", 9., cards));
        }
        let favs = metas(&d["favs"]);
        if !favs.is_empty() {
            page = page.child(run("Favourites", "favs", 9., posters("favs", &favs)));
        }
        let said: Vec<AnyElement> = d["activity"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|a| a["title"]["id"].as_str().is_some_and(|i| i.starts_with("tt")) && (a["text"].as_str().is_some_and(|t| !t.is_empty()) || n(&a["rating"]) > 0))
            .take(20)
            .enumerate()
            .map(|(i, a)| {
                let m = meta_of(&a["title"]);
                poster::said(
                    &m,
                    poster::Said {
                        key: format!("m-{id}-said-{i}"),
                        who: String::new(),
                        name: name.clone(),
                        // (it's their page: the title's name says more than theirs)
                        title: Some(m.name.clone()),
                        pic: d["avatar"].as_str().map(String::from),
                        rating: a["rating"].as_i64().filter(|r| *r > 0),
                        words: a["text"].as_str().filter(|t| !t.is_empty()).map(|t| crate::playback::own_words(t, 32)),
                        did: String::new(),
                    },
                )
            })
            .collect();
        if !said.is_empty() {
            page = page.child(run("Activities", "said", 14., said));
        }
        let plan = metas(&p["plan"]);
        if !plan.is_empty() {
            page = page.child(run("Up Next", "plan", 9., posters("plan", &plan)));
        }
        let list = metas(&p["list"]);
        if !list.is_empty() {
            page = page.child(run(&format!("{first}'s List"), "list", 9., posters("list", &list)));
        }
        if !self.lists.is_empty() {
            page = page.child(run("Lists", "lists", 14., self.lists.iter().map(list_card).collect()));
        }
        if p.is_null() && self.now.is_none() {
            page = page.child(div().px(px(g)).child(quiet("Nothing to show yet", if mine { "It fills in from what you watch.".to_string() } else { format!("It fills in from what {} watches.", if first.is_empty() { "this person" } else { &first }) })));
        }
        page
    }
}

/// 4210 → "4,210"
fn thousands(n: i64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}
