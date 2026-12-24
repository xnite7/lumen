//! Signing in to couch on a computer: Apple or Google, in the browser.
//!
//! couch opens midnite.club/login?n=<code> and waits; the page signs in with
//! Apple or Google and leaves the couch account for that code, which couch
//! picks up (once). The account's own token stays in the keychain; sessions
//! come from it. couch is invite-only: after signing in you ask to come in,
//! and the owner lets you in from midnite.club/admin.
//!
//! An older Discord sign-in on this computer moves into the account the first
//! time (friends, lists, Pro), then it's forgotten.

use crate::core::Core;
use crate::crew::CREW_URL;
use crate::error::{AppError, AppResult};
use serde_json::{json, Value};
use std::time::Duration;

fn base() -> String {
    CREW_URL.trim_end_matches('/').to_string()
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn code() -> String {
    use rand::Rng;
    let mut r = rand::rng();
    (0..32).map(|_| format!("{:x}", r.random_range(0..16u8))).collect()
}

/// You on couch: { id, name, avatar, handle, access, pro, owner } (None: signed out).
pub fn user(core: &Core) -> Option<Value> {
    if !cfg!(feature = "trial") {
        core.db.secret("couch_account")?;
    }
    core.db.get::<Value>("couch_user")
}

/// Open the sign-in page and wait (up to 10 minutes) for it to finish.
pub async fn web_login(core: &Core) -> AppResult<()> {
    let n = code();
    // (shown in couch and on the page: they have to match)
    core.emit("couch-auth-code", n[..4].to_uppercase());
    core.host.open_url(&format!("{}/login?n={n}", base())).map_err(AppError::msg)?;
    let deadline = now() + 600;
    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        if now() > deadline {
            return Err(AppError::msg("the sign-in timed out. try again"));
        }
        let Ok(r) = core.http.client().get(format!("{}/v1/weblogin/poll?n={n}", base())).timeout(Duration::from_secs(10)).send().await else { continue };
        let Ok(v) = r.json::<Value>().await else { continue };
        if let Some(acct) = v.get("account").and_then(|a| a.as_str()) {
            core.db.set_secret("couch_account", Some(acct))?;
            let _ = core.db.set_secret("crew_session", None);
            move_discord(core, acct).await;
            refresh(core).await?;
            return Ok(());
        }
    }
}

/// The old Discord sign-in joins this account (asked as the Discord person), then goes.
async fn move_discord(core: &Core, acct: &str) {
    if core.db.get::<Value>("discord_user").is_none() {
        return;
    }
    if let Some(tok) = crate::integrations::discord_auth::access_token(core).await {
        let s = core.http.client().post(format!("{}/v1/auth", base())).json(&json!({ "token": tok })).timeout(Duration::from_secs(12)).send().await;
        if let Ok(s) = s {
            if let Some(session) = s.json::<Value>().await.ok().and_then(|v| v.get("session").and_then(|x| x.as_str()).map(String::from)) {
                let _ = core
                    .http
                    .client()
                    .post(format!("{}/v1/me/account/link", base()))
                    .bearer_auth(session)
                    .json(&json!({ "account": acct }))
                    .timeout(Duration::from_secs(12))
                    .send()
                    .await;
            }
        }
    }
    let _ = crate::integrations::discord_auth::logout(core);
}

/// A fresh session from the account token: who you are, and whether you're in.
pub async fn refresh(core: &Core) -> AppResult<Value> {
    let acct = core.db.secret("couch_account").ok_or_else(|| AppError::msg("sign in first"))?;
    let r = core
        .http
        .client()
        .post(format!("{}/v1/auth", base()))
        .json(&json!({ "account": acct }))
        .timeout(Duration::from_secs(12))
        .send()
        .await
        .map_err(|e| AppError::msg(format!("couch's server didn't answer: {e}")))?;
    let st = r.status().as_u16();
    let v: Value = r.json().await.unwrap_or(Value::Null);
    if st == 401 {
        // signed out elsewhere, or the account was deleted
        logout(core)?;
        return Err(AppError::msg("sign in again"));
    }
    let session = v.get("session").and_then(|s| s.as_str()).ok_or_else(|| AppError::msg(v.get("error").and_then(|e| e.as_str()).unwrap_or("couch's server said no").to_string()))?;
    core.db.set_secret("crew_session", Some(session))?;
    core.db.set("crew_session_exp", &json!(v.get("exp").and_then(|e| e.as_u64()).unwrap_or(0)))?;
    let me = json!({
        "id": v.get("id").cloned().unwrap_or(Value::Null),
        "name": v.get("name").cloned().unwrap_or(json!("you")),
        "avatar": v.get("avatar").cloned().unwrap_or(Value::Null),
        "handle": v.get("handle").cloned().unwrap_or(Value::Null),
        "access": v.get("access").cloned().unwrap_or(json!("none")),
        "pro": v.get("pro").cloned().unwrap_or(json!(false)),
        "owner": v.get("owner").cloned().unwrap_or(json!(false)),
    });
    core.db.set("couch_user", &me)?;
    Ok(me)
}

/// "member" (let in) | "outsider" (not yet, or not any more) | "signin" | "unknown" (offline).
pub async fn membership(core: &Core) -> &'static str {
    if core.db.secret("access_code").is_some() {
        return "member";
    }
    #[cfg(feature = "trial")]
    if core.db.secret("couch_account").is_none() {
        return crate::trial::membership(core).await;
    }
    if core.db.secret("couch_account").is_none() {
        return "signin";
    }
    match refresh(core).await {
        Ok(me) => {
            if me["access"].as_str() == Some("ok") {
                "member"
            } else {
                "outsider"
            }
        }
        Err(e) if e.to_string() == "sign in again" => "signin",
        // offline: the last answer
        Err(_) => match core.db.get::<Value>("couch_user").and_then(|u| u["access"].as_str().map(String::from)).as_deref() {
            Some("ok") => "member",
            Some(_) => "outsider",
            None => "unknown",
        },
    }
}

/// Ask to come in (a note for the owner). The new state: "pending", "ok", …
pub async fn ask(core: &Core, note: &str) -> AppResult<String> {
    refresh(core).await?;
    let (url, auth) = crate::crew::server(core).ok_or_else(|| AppError::msg("sign in first"))?;
    let r = core
        .http
        .client()
        .post(format!("{url}/v1/me/access"))
        .header("authorization", auth)
        .json(&json!({ "note": note.chars().take(300).collect::<String>() }))
        .timeout(Duration::from_secs(12))
        .send()
        .await
        .map_err(|e| AppError::msg(format!("couch's server didn't answer: {e}")))?;
    let ok = r.status().is_success();
    let v: Value = r.json().await.unwrap_or(Value::Null);
    if !ok {
        return Err(AppError::msg(v.get("error").and_then(|e| e.as_str()).unwrap_or("that didn't work").to_string()));
    }
    let st = v.get("status").and_then(|s| s.as_str()).unwrap_or("pending").to_string();
    if let Some(mut me) = core.db.get::<Value>("couch_user") {
        me["access"] = json!(st);
        let _ = core.db.set("couch_user", &me);
    }
    Ok(st)
}

/// couch's source, with your own key (only once you're in).
pub async fn source(core: &Core) -> Option<String> {
    let (url, auth) = crate::crew::server(core)?;
    let r = core.http.client().get(format!("{url}/v1/me/source")).header("authorization", auth).timeout(Duration::from_secs(12)).send().await.ok()?;
    if !r.status().is_success() {
        return None;
    }
    r.json::<Value>().await.ok()?.get("url")?.as_str().map(String::from)
}

pub fn logout(core: &Core) -> AppResult<()> {
    let _ = core.db.set_secret("couch_account", None);
    let _ = core.db.set_secret("crew_session", None);
    let _ = core.db.set_secret("access_code", None);
    let _ = core.db.del("couch_user");
    let _ = crate::integrations::discord_auth::logout(core);
    Ok(())
}
