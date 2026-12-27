//! Me: who you are here, what you've watched, and the way to everything of yours.
use crate::api::{self, Meta};
use crate::theme;
use crate::ui::{bits, poster, spring};
use crate::{Nav, Route};
use gpui::{div, prelude::*, px, AnyElement, App, Context, FontWeight, ScrollHandle, Window};
use serde_json::{json, Value};

pub struct Me {
    who: Value,
    account: Value,
    friends: usize,
    /// friends who are in The Theatre now
    inside: Vec<String>,
    plan: Vec<Meta>,
    /// the next thing that comes out: (its title, when and which one)
    next: Option<(Meta, String)>,
    going: Vec<Meta>,
    done: Vec<Meta>,
    /// watched this year: how many titles, and about how many hours
    year: (usize, i64),
    /// what you watched last, on any device: (the title, when in ms)
    lately: Vec<(Meta, i64)>,
    clips: Vec<Value>,
    pic_busy: bool,
    lib_seen: u64,
    scroll: ScrollHandle,
}

impl Me {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let me = Self { who: Value::Null, account: Value::Null, friends: 0, inside: vec![], plan: vec![], next: None, going: vec![], done: vec![], year: (0, 0), lately: vec![], clips: vec![], pic_busy: false, lib_seen: u64::MAX, scroll: ScrollHandle::new() };
        Self::load(cx);
        me
    }

    pub fn load(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let (plan, going, done) = super::library::three().await;
            let _ = this.update(cx, |m, cx| {
                m.plan = plan;
                m.going = going;
                m.done = done;
                cx.notify();
            });
            let (rows, clips) = (super::month::year(chrono::Datelike::year(&chrono::Local::now())).await, couch::extras::clips(&couch::state::get().core));
            let _ = this.update(cx, |m, cx| {
                m.year = (rows.len(), super::month::minutes(&rows) / 60);
                m.lately = lately(&rows);
                m.clips = clips;
                cx.notify();
            });
            let coming = api::call::<Vec<Value>>("calendar_get", json!({ "hits": false })).await.unwrap_or_default();
            let _ = this.update(cx, |m, cx| {
                m.next = super::calendar::first(&coming);
                cx.notify();
            });
            if super::cinema::here() {
                let v = api::call::<Value>("theatre_who", json!({})).await.unwrap_or_default();
                let _ = this.update(cx, |m, cx| {
                    m.inside = v["people"].as_array().into_iter().flatten().filter_map(|p| p["name"].as_str().map(String::from)).collect();
                    cx.notify();
                });
            }
            let get = |p: &'static str| api::call::<Value>("crew_social", json!({ "method": "GET", "path": p, "body": Value::Null }));
            let (who, account, friends, people) = futures::join!(api::call::<Value>("discord_me", json!({})), get("/v1/me/account"), get("/v1/me/friends"), get("/v1/people"));
            crate::ui::rank::learn(&people.unwrap_or_default());
            let _ = this.update(cx, |m, cx| {
                m.who = who.unwrap_or_default();
                m.account = account.unwrap_or_default();
                m.friends = friends.unwrap_or_default()["friends"].as_array().map_or(0, |a| a.len());
                cx.notify();
            });
        })
        .detach();
    }
}

/// What The Theatre's card says: who's in there, if anyone is
fn inside(who: &[String]) -> String {
    match who {
        [] => "Walk in, get some popcorn, sit down".into(),
        [a] => format!("{a} is in there now"),
        [a, b] => format!("{a} and {b} are in there now"),
        [a, ..] => format!("{a} and {} more are in there now", who.len() - 1),
    }
}

/// The last things watched, newest first.
fn lately(rows: &[Value]) -> Vec<(Meta, i64)> {
    let mut v: Vec<(Meta, i64)> = rows.iter().filter_map(|r| Some((super::couch::meta_of(r), couch::library::parse_iso(r["at"].as_str()?)))).filter(|x| !x.0.id.is_empty()).collect();
    v.sort_by_key(|x| -x.1);
    v.truncate(24);
    v
}
fn when(ms: i64) -> String {
    let d = (chrono::Utc::now().timestamp_millis() - ms) / 86_400_000;
    match d {
        i64::MIN..=0 => "Today".into(),
        1 => "Yesterday".into(),
        2..=13 => format!("{d} days ago"),
        14..=59 => format!("{} weeks ago", d / 7),
        _ => format!("{} months ago", d / 30),
    }
}

/// A moment you kept: its title's picture, where it starts and how long it runs. Right-click for more.
fn clip_card(c: &Value) -> AnyElement {
    let m = super::couch::meta_of(&c["meta"]);
    let (a, b) = (c["start"].as_f64().unwrap_or(0.), c["end"].as_f64().unwrap_or(0.));
    let t = a as i64;
    let clock = if t >= 3600 { format!("{}:{:02}:{:02}", t / 3600, t % 3600 / 60, t % 60) } else { format!("{}:{:02}", t / 60, t % 60) };
    let words = [c["code"].as_str().map(String::from), Some(clock), Some(format!("{} s", ((b - a).round() as i64).max(1)))].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let (m2, vid) = (m.clone(), c["videoId"].as_str().unwrap_or("").to_string());
    let (id, link) = (c["id"].as_str().unwrap_or("").to_string(), couch::extras::clip_link(c));
    let key = format!("me/clip/{id}");
    let tools = div()
        .flex()
        .gap(px(6.))
        .children(link.map(|l| {
            bits::round(format!("{key}-link"), "i-share", 32., Some(bits::Look::Glass)).on_click(move |_, _, cx| {
                cx.stop_propagation();
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(l.clone()));
                Nav::toast("Link copied. It opens at that moment".into(), cx);
            })
        }))
        .child(bits::round(format!("{key}-del"), "trash", 32., Some(bits::Look::Glass)).on_click(move |_, _, cx| {
            cx.stop_propagation();
            couch::extras::drop_clip(&couch::state::get().core, &id);
            crate::views::detail::library_changed();
            cx.refresh_windows();
        }));
    poster::wide(
        key,
        &m,
        poster::Wide {
            top: Some(m.name.clone()),
            sub: Some(words),
            play: Some(Box::new(move |cx: &mut App| {
                if super::player::may("title", None, cx) {
                    crate::playback::quick_play(m2.clone(), vid.contains(':').then(|| vid.clone()), Some(a), cx);
                    crate::playback::until(&m2.id, b, cx);
                }
            })),
            faces: Some(tools.into_any_element()),
            ..Default::default()
        },
    )
}

/// what's on a door
enum Look {
    /// a few posters, one behind the other
    Fan(Vec<String>),
    Art(Option<String>),
    Guess(Option<String>),
    Lobby,
}

/// A way in to somewhere, with a picture of it: its name and a few words at the foot. `wide`: how wide it'll be
fn door(wide: f32, id: &'static str, name: &'static str, words: String, look: Look, go: bits::Go) -> AnyElement {
    const H: f32 = 168.;
    let (up, _) = spring::feel(id);
    let l = spring::cl(up);
    let cover = |u: String| crate::ui::img(crate::net::fit(&u, 760.)).absolute().size_full().rounded(px(18.)).object_fit(gpui::ObjectFit::Cover);
    let shade = |a: f32| div().absolute().size_full().rounded(px(18.)).bg(gpui::linear_gradient(0., gpui::linear_color_stop(theme::black(0.86), 0.02), gpui::linear_color_stop(theme::black(a), 0.72)));
    let inside = match look {
        Look::Fan(p) => {
            // the first one's in front, at the right; the others look out from behind it, a little more as you come near
            div().absolute().size_full().children(p.into_iter().enumerate().rev().map(move |(i, u)| {
                let w = 84. - 5. * i as f32;
                // (as far apart as the card has room for beside its name; all of them end above the words under it)
                let x = 18. + i as f32 * (((wide - 194.) / 4.).clamp(26., 47.) + 2. * l);
                div()
                    .absolute()
                    .right(px(x))
                    .top(px(75. - w * 0.75))
                    .w(px(w))
                    .h(px(w * 1.5))
                    .rounded(px(7.))
                    .shadow(vec![bits::drop(5., 14., 0.5)])
                    .child(crate::ui::img(crate::net::fit(&u, w * 2.)).size_full().rounded(px(7.)).object_fit(gpui::ObjectFit::Cover))
                    .child(div().absolute().top_0().left_0().size_full().rounded(px(7.)).bg(theme::black(0.11 * i as f32)))
            }))
        }
        Look::Art(u) => div().absolute().size_full().children(u.map(cover)).child(shade(0.05)),
        Look::Guess(u) => div().absolute().size_full().children(u.map(cover)).child(shade(0.45)).child(div().absolute().right(px(24.)).top(px(2.)).text_size(px(104.)).line_height(px(124.)).font_weight(FontWeight::BOLD).text_color(theme::white(0.92)).child("?")),
        Look::Lobby => div().absolute().size_full().child(crate::ui::img(gpui::ImageSource::Resource(gpui::Resource::Embedded("cinema/lobby.jpg".into()))).absolute().size_full().rounded(px(18.)).object_fit(gpui::ObjectFit::Cover)).child(shade(0.0)),
    };
    let d = div().id(id).relative().h(px(H)).cursor_pointer().on_click(move |_, _, cx| go(cx)).child(
        div().absolute().top(px(bits::card_y(id))).left_0().size_full().rounded(px(18.)).child(
            bits::filled(18.)
                .bg(gpui::rgb(0x1c1c1c))
                .child(inside)
                .child(
                    div()
                        .absolute()
                        .left(px(18.))
                        .right(px(18.))
                        .bottom(px(14.))
                        .child(div().truncate().text_size(px(19.)).line_height(px(25.)).font_weight(FontWeight::SEMIBOLD).child(name))
                        .child(div().truncate().text_size(px(13.5)).line_height(px(19.)).text_color(theme::label2()).child(words)),
                ),
        ),
    );
    spring::hot(d, id).into_any_element()
}

/// Somewhere you go now and then: just its name
fn word(id: &'static str, icon: &'static str, name: impl Into<gpui::SharedString>, go: bits::Go) -> AnyElement {
    let l = spring::cl(spring::feel(id).0);
    let ink = theme::white(0.60 + 0.40 * l);
    let d = div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(9.))
        .py(px(4.))
        .cursor_pointer()
        .text_size(px(15.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .on_click(move |_, _, cx| go(cx))
        .child(crate::ui::icon(icon, 17.).text_color(ink))
        .child(name.into());
    spring::hot(d, id).into_any_element()
}

impl Me {
    fn new_picture(&mut self, cx: &mut Context<Self>) {
        if self.pic_busy {
            return;
        }
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Choose a picture".into()) });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let _ = this.update(cx, |m, cx| {
                m.pic_busy = true;
                cx.notify();
            });
            let r = super::settings::new_picture(path, cx).await;
            let _ = this.update(cx, |m, cx| {
                m.pic_busy = false;
                if let Ok(u) = &r {
                    m.who["avatar"] = json!(u);
                }
                cx.notify();
                Nav::toast(match r { Ok(_) => "Picture changed".into(), Err(e) => e }, cx);
            });
        })
        .detach();
    }
}

impl Render for Me {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lg = crate::views::detail::lib_gen();
        if self.lib_seen != lg {
            if self.lib_seen != u64::MAX {
                Self::load(cx);
            }
            self.lib_seen = lg;
        }
        let g = theme::GUTTER;
        let vw = f32::from(window.viewport_size().width);
        let kept: Value = couch::state::get().core.db.get("couch_user").unwrap_or_default();
        let s = |k: &str| self.who[k].as_str().or(kept[k].as_str()).filter(|x| !x.is_empty()).map(String::from);
        let name = s("name").or(s("username")).unwrap_or_else(|| "You".into());
        let handle = self.account["handle"].as_str().or(self.account["me"]["handle"].as_str()).map(|h| format!("@{h}"));
        let pro = kept["pro"] == true || self.account["pro"].as_bool() == Some(true) || self.account["me"]["pro"].as_bool() == Some(true);
        let id = s("id");
        let go = |r: Route| -> bits::Go { Box::new(move |cx: &mut App| Nav::go(r.clone(), cx)) };
        // you in one line
        let mut facts = vec![];
        if let Some(h) = &handle {
            facts.push(h.clone());
        }
        if self.year.0 > 0 {
            facts.push(format!("{} watched this year{}", self.year.0, if self.year.1 > 0 { format!(", about {} hours", crate::ui::commas(self.year.1)) } else { String::new() }));
        }
        if self.friends > 0 {
            facts.push(format!("{} friend{}", self.friends, if self.friends == 1 { "" } else { "s" }));
        }
        let small = |m: &Meta| poster::art_url(m);
        // the few places worth a picture, side by side
        let cols = (2 + super::scenes::on() as usize + super::cinema::here() as usize).min(if vw > 1050. { 4 } else { 2 });
        let w = (vw - g * 2. - (cols as f32 - 1.) * 14.) / cols as f32;
        let mut doors: Vec<AnyElement> = vec![
            door(w, "me-lists", "My Lists", if self.plan.is_empty() { "Save something to watch later".into() } else { format!("{} saved to watch", self.plan.len()) }, Look::Fan(self.plan.iter().filter_map(|m| m.poster.clone()).take(5).collect()), go(Route::Lists)),
            door(w, "me-next", "Up Next", self.next.as_ref().map_or("When new episodes come out".into(), |n| n.1.clone()), Look::Art(self.next.as_ref().map(|n| &n.0).into_iter().chain(&self.going).find_map(small)), go(Route::Calendar)),
        ];
        if super::scenes::on() {
            // (something you've seen, so you ought to know it)
            let known = self.lately.iter().map(|l| &l.0).chain(&self.done).skip(1).find_map(small);
            doors.push(door(w, "me-game", "Guess the Scene", "Today's five, and the scores".into(), Look::Guess(known), go(Route::Scenes)));
        }
        // (Windows, with its files there)
        if super::cinema::here() {
            doors.push(door(w, "me-cinema", "The Theatre", inside(&self.inside), Look::Lobby, go(Route::Cinema)));
        }
        // the rest, quietly
        let quiet: Vec<AnyElement> = vec![
            word("me-follow", "person-fill", "Following", go(Route::Following)),
            word("me-smart", "sparkles-fill", "Smart Bar", go(Route::Vibe)),
            word("me-tv", "fullscreen", "TV Mode", Box::new(|cx| Nav::tv_on(cx))),
        ];
        let mut looks: Vec<AnyElement> = vec![word("me-month", "calendar-fill", "Your Month", Box::new(|cx| Nav::month(cx)))];
        // (the end of the year, once there's a year to tell)
        if let Some(y) = super::wrapped::season_year().filter(|_| self.year.0.max(self.done.len()) >= 5) {
            looks.push(word("me-wrapped", "sparkles-fill", format!("Your {y}"), Box::new(|cx| Nav::wrapped(cx))));
        }
        // what you watched last (with when), or what you've finished, when nobody kept when
        let recent: Vec<AnyElement> = if self.lately.is_empty() {
            self.done.iter().take(20).map(|m| poster::poster(format!("me/done/{}", m.id), m, poster::W)).collect()
        } else {
            self.lately
                .iter()
                .map(|(m, at)| div().flex_none().child(poster::poster(format!("me/done/{}", m.id), m, poster::W)).child(div().mt(px(8.)).text_size(px(13.)).text_color(theme::label3()).child(when(*at))).into_any_element())
                .collect()
        };
        let clips: Vec<AnyElement> = self.clips.iter().take(40).map(clip_card).collect();
        let row = |id: &'static str, t: &'static str, side: Vec<AnyElement>, cards: Vec<AnyElement>| {
            div()
                .mt(px(34.))
                .flex()
                .flex_col()
                .gap(px(11.))
                .child(div().px(px(g)).flex().items_center().gap(px(26.)).child(bits::heading(t)).child(div().flex_1()).children(side))
                .child(crate::ui::rows::scroller(id, div().id(id).overflow_x_scroll().flex().gap(px(9.)).px(px(g)).children(cards)))
        };
        div()
            .id("me")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(crate::ui::smooth::wheel(&self.scroll, "me"))
            .pt(px(112.))
            .pb(px(90.))
            .flex()
            .flex_col()
            .child(
                div()
                    .px(px(g))
                    .flex()
                    .items_center()
                    .gap(px(22.))
                    .child({
                        // you: click it for a new picture
                        let up = crate::ui::spring::cl(crate::ui::spring::feel("me-pic").0);
                        let pic = div()
                            .id("me-pic")
                            .relative()
                            .flex_none()
                            .cursor_pointer()
                            .on_click(cx.listener(|m, _, _, cx| m.new_picture(cx)))
                            .child(bits::avatar(self.who["avatar"].as_str().or(kept["avatar"].as_str()), &name, 108.))
                            .child(
                                div().absolute().top_0().left_0().size(px(108.)).rounded_full().bg(theme::black(0.55)).opacity(if self.pic_busy { 1. } else { up }).flex().items_center().justify_center().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child(if self.pic_busy { "Uploading…" } else { "Change" }),
                            );
                        crate::ui::spring::hot(pic, "me-pic")
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .text_size(px(32.))
                                    .line_height(px(40.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(crate::ui::emoji::text(&name, 30.))
                                    .when(pro, |d| d.child(div().flex().items_center().gap(px(6.)).child(crate::ui::rank::star(20.)).child(div().text_size(px(16.)).font_weight(FontWeight::BOLD).text_color(theme::gold()).child("Pro"))))
                                    // the endless champion
                                    .when(id.as_deref().is_some_and(crate::ui::rank::champ), |d| d.child(crate::ui::rank::crown(22.))),
                            )
                            .child(div().mt(px(3.)).text_size(px(15.)).line_height(px(21.)).text_color(theme::label2()).truncate().child(facts.join("  ·  "))),
                    )
                    .children(id.map(|i| bits::pill("me-page", None, "Your Page", bits::Look::Card, 40.).on_click(move |_, _, cx| Nav::go(Route::Member(i.clone()), cx))))
                    .child(bits::round("me-settings", "settings-fill", 40., Some(bits::Look::Card)).ml(px(-10.)).tooltip(crate::ui::tip("Settings")).on_click(|_, _, cx| Nav::go(Route::Settings, cx))),
            )
            .child(div().mt(px(30.)).px(px(g)).flex().flex_wrap().gap(px(14.)).children(doors.into_iter().map(|p| div().w(px(w - 0.5)).child(p))))
            .when(!recent.is_empty(), |d| d.child(row("me-recent", "Recently Watched", looks, recent)))
            .when(!clips.is_empty(), |d| d.child(row("me-clips", "Your Clips", vec![], clips)))
            .child(div().mt(px(44.)).px(px(g)).flex().flex_wrap().gap_x(px(34.)).gap_y(px(14.)).children(quiet))
    }
}
