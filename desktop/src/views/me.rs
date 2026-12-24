//! Me: who you are here, what you've watched, and the way to everything of yours.
use crate::api::{self, Meta};
use crate::theme;
use crate::ui::{bits, icon, poster, spring};
use crate::{Nav, Route};
use gpui::{div, prelude::*, px, AnyElement, App, Context, FontWeight, ScrollHandle, SharedString, Window};
use serde_json::{json, Value};

pub struct Me {
    who: Value,
    account: Value,
    friends: usize,
    plan: usize,
    going: usize,
    done: Vec<Meta>,
    lib_seen: u64,
    scroll: ScrollHandle,
}

impl Me {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let me = Self { who: Value::Null, account: Value::Null, friends: 0, plan: 0, going: 0, done: vec![], lib_seen: u64::MAX, scroll: ScrollHandle::new() };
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
            let get = |p: &'static str| api::call::<Value>("crew_social", json!({ "method": "GET", "path": p, "body": Value::Null }));
            let (who, account, friends) = futures::join!(api::call::<Value>("discord_me", json!({})), get("/v1/me/account"), get("/v1/me/friends"));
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

type Go = Box<dyn Fn(&mut App)>;

fn place(id: &'static str, ic: &str, name: &'static str, words: String, go: Go) -> AnyElement {
    let (up, down) = spring::feel(id);
    let g = 2. * up - 3. * down;
    let d = div()
        .id(id)
        .relative()
        .h(px(84.))
        .cursor_pointer()
        .on_click(move |_, _, cx| go(cx))
        .child(div().absolute().top(px(-g)).bottom(px(-g)).left(px(-g)).right(px(-g)).rounded(px(18.)).bg(gpui::rgb(0x1c1c1c)).child(div().absolute().size_full().rounded(px(18.)).bg(gpui::white().opacity(0.05 * spring::cl(up)))))
        .child(
            div()
                .relative()
                .size_full()
                .px(px(16.))
                .flex()
                .items_center()
                .gap(px(15.))
                .child(div().flex_none().size(px(52.)).rounded(px(14.)).bg(gpui::rgb(0x2e2e30)).flex().items_center().justify_center().child(icon(ic, 24.)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().text_size(px(16.)).line_height(px(21.)).font_weight(FontWeight::SEMIBOLD).child(name))
                        .child(div().truncate().text_size(px(13.)).line_height(px(18.)).text_color(theme::label2()).child(words)),
                )
                .child(div().relative().left(px(3. * up)).child(icon("i-right", 15.).text_color(theme::label3()))),
        );
    spring::hot(d, id).into_any_element()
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
        let pro = self.account["pro"].as_bool() == Some(true) || self.account["me"]["pro"].as_bool() == Some(true);
        let id = s("id");
        let tile = |n: String, l: &'static str| {
            div().px(px(18.)).py(px(11.)).min_w(px(116.)).rounded(px(14.)).bg(gpui::rgb(0x1c1c1c)).child(div().text_size(px(21.)).line_height(px(26.)).font_weight(FontWeight::BOLD).child(n)).child(div().text_size(px(12.5)).line_height(px(17.)).text_color(theme::label2()).child(l))
        };
        let go = |r: Route| -> Go { Box::new(move |cx: &mut App| Nav::go(r.clone(), cx)) };
        let mut places: Vec<AnyElement> = vec![
            place("me-lists", "bookmark-fill", "My Lists", if self.plan > 0 { format!("{} saved to watch", self.plan) } else { "what you save, and lists of your own".into() }, go(Route::Lists)),
            place("me-next", "calendar-fill", "Up Next", "when new episodes come out".into(), go(Route::Calendar)),
        ];
        if super::scenes::on() {
            places.push(place("me-game", "film-fill", "Guess the Scene", "today's five, and the scores".into(), go(Route::Scenes)));
        }
        places.extend([
            place("me-live", "tv-fill", "Live TV", "channels, and what's on them".into(), go(Route::Live)),
            place("me-follow", "person-fill", "Following", "new from people and studios".into(), go(Route::Following)),
            place("me-smart", "sparkles-fill", "Smart Bar", "say what you're in the mood for".into(), go(Route::Vibe)),
            place("me-month", "star-fill", "Your Month", "what you watched, as a card".into(), Box::new(|cx| Nav::month(cx))),
            place("me-tv", "fullscreen", "TV Mode", "big, for across the room".into(), Box::new(|cx| Nav::tv_on(cx))),
        ]);
        for (label, r) in crate::trial::TAB {
            places.push(place("me-cinema", "couch-fill", label, "the cinema, to walk around in".into(), go(r())));
        }
        places.push(place("me-settings", "settings-fill", "Settings", "sources, playback, how it looks".into(), go(Route::Settings)));
        let w = (vw - g * 2. - (cols as f32 - 1.) * 14.) / cols as f32;
        let recent: Vec<AnyElement> = self.done.iter().take(20).map(|m| poster::poster(format!("me/done/{}", m.id), m, poster::W)).collect();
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
                    .child(bits::avatar(self.who["avatar"].as_str().or(kept["avatar"].as_str()), &name, 128.))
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
                                    .when(pro, |d| d.child(div().text_size(px(16.)).font_weight(FontWeight::BOLD).text_color(gpui::rgb(0xc5a6ff)).child("\u{2726} Pro"))),
                            )
                            .children(handle.map(|h| div().text_size(px(15.)).text_color(theme::label2()).child(h)))
                            .child(
                                div()
                                    .mt(px(14.))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(tile(self.done.len().to_string(), "watched"))
                                    .child(tile(self.going.to_string(), "in the middle of"))
                                    .child(tile(self.friends.to_string(), "friends"))
                                    .children(id.map(|i| div().ml(px(10.)).child(bits::pill("me-page", None, "See Your Page", bits::Look::Card, 40.).on_click(move |_, _, cx| Nav::go(Route::Member(i.clone()), cx))))),
                            ),
                    ),
            )
            .child(div().mt(px(32.)).px(px(g)).flex().flex_wrap().gap(px(14.)).children(places.into_iter().map(|p| div().w(px(w)).child(p))))
            .when(!recent.is_empty(), |d| {
                let rid = SharedString::from("me-recent");
                d.child(
                    div()
                        .mt(px(34.))
                        .flex()
                        .flex_col()
                        .gap(px(11.))
                        .child(div().px(px(g)).child(bits::heading("Recently Watched")))
                        .child(crate::ui::rows::scroller(rid.clone(), div().id(rid).overflow_x_scroll().flex().gap(px(9.)).px(px(g)).children(recent))),
                )
            })
    }
}
