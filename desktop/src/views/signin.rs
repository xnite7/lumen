//! Signed out: sign in with Apple or Google (in the browser). couch is
//! invite-only: after this, the ask-to-come-in screen until you're let in.
use crate::host;
use crate::theme;
use crate::ui::{bits, icon, spring};
use crate::{Nav, Route};
use futures::StreamExt;
use gpui::{div, prelude::*, px, Context, FontWeight, Window};
use serde_json::json;

pub struct SignIn {
    stage: String,
    error: String,
    /// the four characters the browser page shows too, so you know it's yours
    code: String,
    /// first time in: one more screen (Simkl, optional), then the couch
    welcome: bool,
    simkl: bool,
    simkl_waiting: bool,
    /// which sign-ins are ready for computers: (Google, Apple)
    ways: Option<(bool, bool)>,
}

impl SignIn {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut done = host::listen("couch-auth");
        cx.spawn(async move |this, cx| {
            while let Some(v) = done.next().await {
                let ok = v["ok"].as_bool() == Some(true);
                let _ = this.update(cx, |s, cx| {
                    if ok {
                        let db = &couch::state::get().core.db;
                        if db.get::<bool>("gpui_welcomed").unwrap_or(false) {
                            cx.defer(|cx| Nav::go(Route::Home, cx));
                        } else {
                            s.stage.clear();
                            s.welcome = true;
                            s.simkl = db.secret("simkl_v2_access").is_some() || db.secret("simkl_token").is_some();
                        }
                    } else {
                        s.stage.clear();
                        s.error = v["error"].as_str().unwrap_or("That didn't work. Try again.").to_string();
                    }
                    cx.notify();
                });
            }
        })
        .detach();
        let mut code = host::listen("couch-auth-code");
        cx.spawn(async move |this, cx| {
            while let Some(v) = code.next().await {
                let _ = this.update(cx, |s, cx| {
                    s.code = v.as_str().unwrap_or("").to_string();
                    cx.notify();
                });
            }
        })
        .detach();
        let mut simkl = host::listen("simkl-auth");
        cx.spawn(async move |this, cx| {
            while let Some(v) = simkl.next().await {
                let ok = v["ok"].as_bool() == Some(true);
                let _ = this.update(cx, |s, cx| {
                    s.simkl_waiting = false;
                    s.simkl = s.simkl || ok;
                    cx.notify();
                });
                if ok {
                    let _ = crate::api::call::<serde_json::Value>("simkl_sync", json!({})).await;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let ways = couch::rt::spawn(async { couch::integrations::couch_auth::ways(&couch::state::get().core).await }).await.ok().flatten();
            let _ = this.update(cx, |s, cx| {
                s.ways = ways;
                cx.notify();
            });
        })
        .detach();
        Self { stage: String::new(), error: String::new(), code: String::new(), welcome: false, simkl: false, simkl_waiting: false, ways: None }
    }
}

impl Render for SignIn {
    fn render(&mut self, _w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = !self.stage.is_empty();
        if self.welcome {
            let me: serde_json::Value = couch::state::get().core.db.get("couch_user").unwrap_or_default();
            let name = me["name"].as_str().unwrap_or("").to_string();
            let (on, waiting) = (self.simkl, self.simkl_waiting);
            return div()
                .size_full()
                .bg(theme::bg())
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(14.))
                .child(div().text_size(px(48.)).font_weight(FontWeight::BOLD).child(if name.is_empty() { "You're in".to_string() } else { format!("You're in, {name}") }))
                .child(div().text_size(px(17.)).text_color(theme::label2()).child("One thing before the couch. You can skip it."))
                .child(
                    div()
                        .mt(px(14.))
                        .w(px(520.))
                        .p(px(22.))
                        .rounded(px(20.))
                        .bg(theme::white(0.05))
                        .border_1()
                        .border_color(theme::white(0.08))
                        .flex()
                        .items_center()
                        .gap(px(16.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .child(div().text_size(px(19.)).font_weight(FontWeight::BOLD).child(if on { "Simkl connected" } else { "Connect Simkl" }))
                                .child(div().text_size(px(14.)).line_height(px(20.)).text_color(theme::label2()).child(if on {
                                    "What you watch is saved to your account from now on."
                                } else if waiting {
                                    "Say yes in your browser, then come back."
                                } else {
                                    "A free account that remembers everything you've watched, your watchlist and your ratings, even on a new PC."
                                })),
                        )
                        .children((!on).then(|| {
                            div()
                                .id("wl-simkl")
                                .flex_none()
                                .px(px(18.))
                                .h(px(40.))
                                .flex()
                                .items_center()
                                .rounded_full()
                                .bg(theme::white(0.12))
                                .font_weight(FontWeight::SEMIBOLD)
                                .cursor_pointer()
                                .hover(|s| s.bg(theme::white(0.2)))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.simkl_waiting = true;
                                    cx.notify();
                                    couch::rt::spawn(async {
                                        let _ = couch::dispatch::invoke("simkl_oauth_start", json!({})).await;
                                    });
                                }))
                                .child(if waiting { "Open Again" } else { "Connect" })
                        }))
                        .children(on.then(|| icon("checkCircle", 26.))),
                )
                .child(
                    div()
                        .id("wl-go")
                        .mt(px(14.))
                        .h(px(54.))
                        .px(px(30.))
                        .flex()
                        .items_center()
                        .rounded_full()
                        .bg(theme::text())
                        .text_color(gpui::rgb(0x000000))
                        .text_size(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .hover(|s| s.opacity(0.9))
                        .on_click(cx.listener(|s, _, _, cx| {
                            let _ = couch::state::get().core.db.set("gpui_welcomed", &true);
                            s.welcome = false;
                            cx.defer(|cx| Nav::go(Route::Home, cx));
                        }))
                        .child(if on { "Get on the couch" } else { "Skip, get on the couch" }),
                )
                .into_any_element();
        }
        let (go, words) = match self.ways {
            Some((true, false)) => (Some("Sign in with Google"), "The same Google account as on your iPhone."),
            Some((false, true)) => (Some("Sign in with Apple"), "The same Apple account as on your iPhone."),
            Some((false, false)) => (None, "Signing in on computers isn't switched on yet. couch on your iPhone works as always."),
            _ => (Some("Sign in with Google or Apple"), "The same one as on your iPhone."),
        };
        let k = spring::enter("signin", 0.7);
        div()
            .size_full()
            .bg(theme::bg())
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .child(
                div()
                    .relative()
                    .top(px(18. * (1. - k)))
                    .opacity(spring::cl(k))
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(crate::ui::img("brand/nav-mark.png").w(px(132.)).h(px(75.)).object_fit(gpui::ObjectFit::Contain))
                    .child(div().mt(px(22.)).text_size(px(44.)).line_height(px(52.)).font_weight(FontWeight::BOLD).child("midnite™ couch"))
                    .child(div().mt(px(8.)).max_w(px(460.)).text_center().text_size(px(16.5)).line_height(px(24.)).text_color(theme::label2()).child(words))
                    .children(go.map(|t| {
                        div().mt(px(30.)).child(bits::pill("signin-go", None, if busy { "Finish in Your Browser…" } else { t }, bits::Look::White, 52.).on_click(cx.listener(|s, _, _, cx| {
                            s.error.clear();
                            s.stage = "browser".into();
                            cx.notify();
                            couch::rt::spawn(async {
                                let _ = couch::dispatch::invoke("couch_sign_in", json!({})).await;
                            });
                        })))
                    }))
                    .child(div().mt(px(16.)).h(px(22.)).text_size(px(15.)).text_color(theme::label2()).when(busy && !self.code.is_empty(), |d| d.child(format!("The page should show {}", self.code))).when(!self.error.is_empty(), |d| d.text_color(gpui::rgb(0xff8a8a)).child(crate::ui::cap(&self.error)))),
            )
            .into_any_element()
    }
}
