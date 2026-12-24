//! Me: who you are here, what you've watched, and the way to everything of yours.
use crate::api::{self, Meta};
use crate::theme;
use crate::ui::{bits, poster};
use crate::{Nav, Route};
use gpui::{div, prelude::*, px, AnyElement, App, Context, FontWeight, ScrollHandle, Window};
use serde_json::{json, Value};

pub struct Me {
    who: Value,
    account: Value,
    friends: usize,
    plan: usize,
    going: usize,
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
        let me = Self { who: Value::Null, account: Value::Null, friends: 0, plan: 0, going: 0, done: vec![], year: (0, 0), lately: vec![], clips: vec![], pic_busy: false, lib_seen: u64::MAX, scroll: ScrollHandle::new() };
        Self::load(cx);
        me
    }

    pub fn load(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let (plan, going, done) = super::library::three().await;
            let _ = this.update(cx, |m, cx| {
                m.plan = plan.len();
                m.going = going.len();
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
        let cols = if vw > 1500. { 4 } else if vw > 1050. { 3 } else { 2 };
        let kept: Value = couch::state::get().core.db.get("couch_user").unwrap_or_default();
        let s = |k: &str| self.who[k].as_str().or(kept[k].as_str()).filter(|x| !x.is_empty()).map(String::from);
        let name = s("name").or(s("username")).unwrap_or_else(|| "You".into());
        let handle = self.account["handle"].as_str().or(self.account["me"]["handle"].as_str()).map(|h| format!("@{h}"));
        let pro = kept["pro"] == true || self.account["pro"].as_bool() == Some(true) || self.account["me"]["pro"].as_bool() == Some(true);
        let id = s("id");
        let tile = |n: String, l: &'static str| {
            div().px(px(18.)).py(px(11.)).min_w(px(116.)).rounded(px(14.)).bg(gpui::rgb(0x1c1c1c)).child(div().text_size(px(21.)).line_height(px(26.)).font_weight(FontWeight::BOLD).child(n)).child(div().text_size(px(12.5)).line_height(px(17.)).text_color(theme::label2()).child(l))
        };
        let go = |r: Route| -> bits::Go { Box::new(move |cx: &mut App| Nav::go(r.clone(), cx)) };
        let mut places: Vec<AnyElement> = vec![
            bits::place("me-lists", "bookmark-fill", None, "My Lists", if self.plan > 0 { format!("{} saved to watch", self.plan) } else { "what you save, and lists of your own".to_string() }, go(Route::Lists)),
            bits::place("me-next", "calendar-fill", None, "Up Next", "when new episodes come out", go(Route::Calendar)),
        ];
        if super::scenes::on() {
            places.push(bits::place("me-game", "film-fill", None, "Guess the Scene", "today's five, and the scores", go(Route::Scenes)));
        }
        places.extend([
            bits::place("me-live", "tv-fill", None, "Live TV", "channels, and what's on them", go(Route::Live)),
            bits::place("me-follow", "person-fill", None, "Following", "new from people and studios", go(Route::Following)),
            bits::place("me-smart", "sparkles-fill", None, "Smart Bar", "say what you're in the mood for", go(Route::Vibe)),
            bits::place("me-month", "star-fill", None, "Your Month", "what you watched, as a card", Box::new(|cx| Nav::month(cx))),
        ]);
        // (the end of the year, once there's a year to tell)
        if let Some(y) = super::wrapped::season_year().filter(|_| self.year.0.max(self.done.len()) >= 5) {
            places.push(bits::place("me-wrapped", "sparkles-fill", Some((0x8f7bff, 0x5b3fd6, 0xffffff)), format!("Your {y}"), "the whole year, as a story", Box::new(|cx| Nav::wrapped(cx))));
        }
        places.extend([
            bits::place("me-tv", "fullscreen", None, "TV Mode", "big, for across the room", Box::new(|cx| Nav::tv_on(cx))),
        ]);
        for (label, r) in crate::trial::TAB {
            places.push(bits::place("me-cinema", "couch-fill", None, *label, "the cinema, to walk around in", go(r())));
        }
        places.push(bits::place("me-settings", "settings-fill", None, "Settings", "sources, playback, how it looks", go(Route::Settings)));
        let w = (vw - g * 2. - (cols as f32 - 1.) * 14.) / cols as f32;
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
        let row = |id: &'static str, t: &'static str, cards: Vec<AnyElement>| {
            div()
                .mt(px(34.))
                .flex()
                .flex_col()
                .gap(px(11.))
                .child(div().px(px(g)).child(bits::heading(t)))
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
                    .gap(px(24.))
                    .child({
                        // you: click it for a new picture
                        let up = crate::ui::spring::cl(crate::ui::spring::feel("me-pic").0);
                        let pic = div()
                            .id("me-pic")
                            .relative()
                            .flex_none()
                            .cursor_pointer()
                            .on_click(cx.listener(|m, _, _, cx| m.new_picture(cx)))
                            .child(bits::avatar(self.who["avatar"].as_str().or(kept["avatar"].as_str()), &name, 128.))
                            .child(
                                div().absolute().top_0().left_0().size(px(128.)).rounded_full().bg(theme::black(0.55)).opacity(if self.pic_busy { 1. } else { up }).flex().items_center().justify_center().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child(if self.pic_busy { "Uploading…" } else { "Change" }),
                            );
                        crate::ui::spring::hot(pic, "me-pic")
                    })
                    .child(
                        div()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .text_size(px(30.))
                                    .line_height(px(36.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(crate::ui::emoji::text(&name, 30.))
                                    .when(pro, |d| d.child(div().flex().items_center().gap(px(6.)).child(crate::ui::rank::star(20.)).child(div().text_size(px(16.)).font_weight(FontWeight::BOLD).text_color(theme::gold()).child("Pro"))))
                                    // the endless champion
                                    .when(id.as_deref().is_some_and(crate::ui::rank::champ), |d| d.child(crate::ui::rank::crown(22.))),
                            )
                            .children(handle.map(|h| div().text_size(px(15.)).text_color(theme::label2()).child(h)))
                            .child(
                                div()
                                    .mt(px(14.))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(tile(self.year.0.to_string(), "watched this year"))
                                    .when(self.year.1 > 0, |d| d.child(tile(format!("~{}", self.year.1), "hours")))
                                    .child(tile(self.going.to_string(), "in progress"))
                                    .child(tile(self.friends.to_string(), "friends"))
                                    .children(id.map(|i| div().ml(px(10.)).child(bits::pill("me-page", None, "See Your Page", bits::Look::Card, 40.).on_click(move |_, _, cx| Nav::go(Route::Member(i.clone()), cx))))),
                            ),
                    ),
            )
            .child(div().mt(px(32.)).px(px(g)).flex().flex_wrap().gap(px(14.)).children(places.into_iter().map(|p| div().w(px(w)).child(p))))
            .when(!recent.is_empty(), |d| d.child(row("me-recent", "Recently Watched", recent)))
            .when(!clips.is_empty(), |d| d.child(row("me-clips", "Your Clips", clips)))
    }
}
