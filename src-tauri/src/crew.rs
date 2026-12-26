//! The midnite crew: "on the couch" presence shared with friends through a
//! tiny Cloudflare Worker (see /worker).
//!
//! Always on: what you're playing (Simkl's title and poster when it knows
//! it, otherwise the title's own metadata -- never a file name), under your
//! Discord name and avatar. The server forgets you two minutes after the last
//! heartbeat, so closing the app is enough to disappear.

use crate::core::Core;
use crate::discord::Known;
use crate::error::{AppError, AppResult};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const HEARTBEAT: Duration = Duration::from_secs(45);

struct Sent {
    at: Instant,
    key: String,
}
static LAST: Mutex<Option<Sent>> = Mutex::new(None);

/// The crew server (built in; COUCH_CREW_URL at build time overrides it).
pub const CREW_URL: &str = match option_env!("COUCH_CREW_URL") {
    Some(u) => u,
    None => "https://midnite.club",
};

/// You on the couch: your couch account's id (the server vouches for it).
pub fn member_id(core: &Core) -> String {
    ["couch_user", "discord_user"]
        .iter()
        .find_map(|k| core.db.get::<Value>(k).and_then(|u| u.get("id").and_then(|v| v.as_str()).map(|s| s.to_string())))
        .unwrap_or_default()
}

/// (url, "Bearer <session>") once the server has checked who you are.
pub fn server(core: &Core) -> Option<(String, String)> {
    let session = core.db.secret("crew_session")?;
    let exp = core.db.get::<Value>("crew_session_exp").and_then(|v| v.as_u64()).unwrap_or(0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    (exp > now + 25).then(|| (CREW_URL.trim_end_matches('/').to_string(), format!("Bearer {session}")))
}

/// Trade this computer's sign-in for a couch session.
pub async fn login(core: &Core) -> AppResult<()> {
    if server(core).is_some() {
        return Ok(());
    }
    if core.db.secret("couch_account").is_some() {
        return crate::integrations::couch_auth::refresh(core).await.map(|_| ());
    }
    if let Some(code) = core.db.secret("access_code") {
        return code_login(core, &code).await.map(|_| ());
    }
    #[cfg(feature = "trial")]
    if true {
        return if crate::trial::membership(core).await == "member" { Ok(()) } else { Err(AppError::msg("sign in first")) };
    }
    // (signed in from before Apple and Google: that goes on working)
    #[allow(unreachable_code)]
    crate::integrations::couch_auth::refresh(core).await.map(|_| ())
}

/// Trade an access code for a couch session (App Review's demo login).
pub async fn code_login(core: &Core, code: &str) -> AppResult<Value> {
    let r = core
        .http
        .client()
        .post(format!("{}/v1/auth", CREW_URL.trim_end_matches('/')))
        .json(&json!({ "code": code }))
        .timeout(Duration::from_secs(12))
        .send()
        .await
        .map_err(quiet)?;
    let ok = r.status().is_success();
    let v: Value = r.json().await.unwrap_or(Value::Null);
    if !ok {
        return Err(AppError::msg(v.get("error").and_then(|e| e.as_str()).unwrap_or("that code didn't work").to_string()));
    }
    let session = v.get("session").and_then(|s| s.as_str()).ok_or_else(|| AppError::msg("that code didn't work"))?;
    core.db.set_secret("crew_session", Some(session))?;
    core.db.set("crew_session_exp", &json!(v.get("exp").and_then(|e| e.as_u64()).unwrap_or(0)))?;
    Ok(v)
}

/// Does the crew server let this Discord sign-in in (right role)? None = couldn't tell.
pub async fn access(core: &Core, tok: &str) -> Option<bool> {
    let r = core
        .http
        .client()
        .post(format!("{}/v1/auth", CREW_URL.trim_end_matches('/')))
        .json(&json!({ "token": tok }))
        .timeout(Duration::from_secs(12))
        .send()
        .await
        .ok()?;
    match r.status().as_u16() {
        200 => {
            if let Ok(v) = r.json::<Value>().await {
                if let Some(s) = v.get("session").and_then(|s| s.as_str()) {
                    let _ = core.db.set_secret("crew_session", Some(s));
                    let _ = core.db.set("crew_session_exp", &json!(v.get("exp").and_then(|e| e.as_u64()).unwrap_or(0)));
                }
            }
            Some(true)
        }
        403 => Some(false),
        _ => None,
    }
}

/// Your couch name and picture (kept from before, if you came over from Discord).
fn who(core: &Core) -> (String, Option<String>) {
    let d = core.db.get::<Value>("couch_user").or_else(|| core.db.get::<Value>("discord_user"));
    let name = d
        .as_ref()
        .and_then(|u| u.get("name").and_then(|v| v.as_str()).map(|s| s.to_string()))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "someone".into());
    let avatar = d.as_ref().and_then(|u| u.get("avatar").and_then(|v| v.as_str()).map(|s| s.to_string()));
    (name, avatar)
}

/// Called from the player tracker on every tick: sends when something
/// changed, otherwise a heartbeat every 45 s.
pub fn playing(core: &Core, known: &Known, meta: &Value, video_id: &str, pos: f64, duration: f64, paused: bool) {
    host_tick(core, known, meta, video_id, pos, paused);
    // "show what I'm watching" off: not on the couch row at all
    if !core.settings.read().integrations.crew_share {
        if LAST.lock().take().is_some() {
            stopped(core);
        }
        return;
    }
    // the session lapses every couple of minutes: earn a new one quietly
    // (this used to come after an early return, so it never ran and you
    // quietly dropped off the couch until something else signed in)
    if server(core).is_none() {
        static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !BUSY.swap(true, std::sync::atomic::Ordering::Relaxed) {
            crate::rt::spawn(async move {
                let c = crate::state::get().core.clone();
                let _ = login(&c).await;
                BUSY.store(false, std::sync::atomic::Ordering::Relaxed);
            });
        }
        return;
    }
    let Some((url, code)) = server(core) else { return };
    // gatekeeper mode: you're on the couch, but what you're watching is yours
    let gate = core.settings.read().integrations.crew_gatekeeper;
    let key = format!("{}|{}|{}|{gate}", known.title, known.episode.clone().unwrap_or_default(), paused);
    {
        let mut last = LAST.lock();
        if let Some(l) = last.as_ref() {
            if l.key == key && l.at.elapsed() < HEARTBEAT {
                return;
            }
        }
        *last = Some(Sent { at: Instant::now(), key });
    }
    let (name, avatar) = who(core);
    let body = json!({
        "id": member_id(core),
        "name": name,
        "avatar": avatar,
        "watching": if gate { Value::Null } else { json!({
            "title": known.title,
            "year": known.year,
            "poster": known.poster,
            "episode": known.episode,
            "link": known.link,
            "metaId": meta.get("id"),
            "type": meta.get("type"),
            "background": meta.get("background"),
        }) },
        "paused": paused,
        "pos": pos,
        "duration": duration,
    });
    let client = core.http.client();
    let (u2, c2) = (url.clone(), code.clone());
    crate::rt::spawn(async move {
        let _ = client.put(format!("{url}/v1/presence")).header("authorization", code).json(&body).timeout(Duration::from_secs(8)).send().await;
    });
    if !gate && !paused {
        send_frame(core, u2, c2);
    }
}

static LAST_FRAME: Mutex<Option<Instant>> = Mutex::new(None);

/// About once a minute while playing: a small still of the current frame,
/// so the couch row shows the scene instead of the poster.
fn send_frame(core: &Core, url: String, code: String) {
    {
        let mut last = LAST_FRAME.lock();
        if last.map_or(false, |t| t.elapsed() < Duration::from_secs(60)) {
            return;
        }
        *last = Some(Instant::now());
    }
    let client = core.http.client();
    crate::rt::spawn(async move {
        let path = std::env::temp_dir().join("couch-frame.jpg");
        let _ = std::fs::remove_file(&path);
        let player = crate::state::player();
        if player.command("snap", &json!({ "path": path.to_string_lossy() })).is_err() {
            return;
        }
        let img = crate::rt::spawn_blocking(move || -> Option<String> {
            // mpv writes the file a moment after the command returns
            for _ in 0..20 {
                if path.metadata().map_or(false, |m| m.len() > 0) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(150));
            }
            std::thread::sleep(Duration::from_millis(150));
            let im = image::open(&path).ok()?.thumbnail(560, 315).to_rgb8();
            let mut out = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 70).encode_image(&im).ok()?;
            let _ = std::fs::remove_file(&path);
            use base64::Engine;
            Some(format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(out)))
        })
        .await
        .ok()
        .flatten();
        if let Some(img) = img {
            let _ = client.put(format!("{url}/v1/frame")).header("authorization", code).json(&json!({ "img": img })).timeout(Duration::from_secs(10)).send().await;
        }
    });
}

/// Playback ended: leave the couch row.
pub fn stopped(core: &Core) {
    *LAST.lock() = None;
    // the next episode is a stop too: the room only ends if nothing plays again
    // soon (guests ride along to the next one instead of being dropped)
    // (the computer app ends the room itself, when its player really closes)
    if HOSTING.load(std::sync::atomic::Ordering::Relaxed) && !ENDS_ITSELF.load(std::sync::atomic::Ordering::Relaxed) {
        let g = PLAY_GEN.load(std::sync::atomic::Ordering::Relaxed);
        crate::rt::spawn(async move {
            tokio::time::sleep(Duration::from_secs(25)).await;
            if PLAY_GEN.load(std::sync::atomic::Ordering::Relaxed) != g || !HOSTING.swap(false, std::sync::atomic::Ordering::Relaxed) {
                return;
            }
            SHARED.store(false, std::sync::atomic::Ordering::Relaxed);
            let core = crate::state::get().core.clone();
            let id = member_id(&core);
            let _ = send(&core, reqwest::Method::DELETE, &format!("/v1/room/{id}"), None);
        });
    }
    let Some((url, code)) = server(core) else { return };
    let id = member_id(core);
    let client = core.http.client();
    crate::rt::spawn(async move {
        let _ = client.delete(format!("{url}/v1/presence/{id}")).header("authorization", code).timeout(Duration::from_secs(8)).send().await;
    });
}

/// Who's on the couch right now (for the Home row and the Couch tab).
pub async fn list(core: &Core) -> AppResult<Value> {
    if login(core).await.is_err() {
        return Ok(json!({ "setup": false, "members": [] }));
    }
    let Some((url, code)) = server(core) else { return Ok(json!({ "setup": false, "members": [] })) };
    let me = member_id(core);
    let r = core
        .http
        .client()
        .get(format!("{url}/v1/presence"))
        .header("authorization", code)
        .timeout(Duration::from_secs(8))
        .send()
        .await
        .map_err(quiet)?;
    if r.status().as_u16() == 401 {
        let _ = core.db.set_secret("crew_session", None);
        return Err(AppError::msg("your couch session ran out, trying again shortly"));
    }
    let v: Value = r.json().await.map_err(|e| AppError::msg(e.to_string()))?;
    let members: Vec<Value> = v.get("members").and_then(|m| m.as_array()).cloned().unwrap_or_default().into_iter().filter(|m| m.get("id").and_then(|i| i.as_str()) != Some(me.as_str())).collect();
    Ok(json!({ "setup": true, "members": members }))
}

// ------------------------------------------------------------ watch together

static HOSTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// the host lets everyone in the room pause / play / seek
pub static SHARED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static LAST_ROOM: Mutex<Option<Instant>> = Mutex::new(None);
/// bumped on every playing tick: a stop followed by more playing isn't an end
static PLAY_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The crew server's permanent invite (public: for people not in it yet).
pub async fn server_invite(core: &Core) -> Option<String> {
    static CACHE: Mutex<Option<String>> = Mutex::new(None);
    if let Some(u) = CACHE.lock().clone() {
        return Some(u);
    }
    let r = core.http.client().get(format!("{}/v1/invite", CREW_URL.trim_end_matches('/'))).timeout(Duration::from_secs(8)).send().await.ok()?;
    let v: Value = r.json().await.ok()?;
    let u = v.get("url").and_then(|u| u.as_str()).filter(|u| u.starts_with("https://discord.gg/"))?.to_string();
    *CACHE.lock() = Some(u.clone());
    Some(u)
}

/// the app ends rooms itself (crew_end_room): a stop never ends one by itself
pub static ENDS_ITSELF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Something is playing (called every tick, whatever's on): a stop followed
/// by this isn't the end of the room. (It used to be counted only for titles
/// Simkl knew, so the next episode of an unknown one ended the room 25 s in.)
pub fn alive() {
    PLAY_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// Host closed the player for real: end the room now (guests are told).
pub fn end_room(core: &Core) {
    if HOSTING.swap(false, std::sync::atomic::Ordering::Relaxed) {
        SHARED.store(false, std::sync::atomic::Ordering::Relaxed);
        let id = member_id(core);
        let _ = send(core, reqwest::Method::DELETE, &format!("/v1/room/{id}"), None);
    }
}

/// Fire-and-forget request to the crew server.
fn send(core: &Core, method: reqwest::Method, path: &str, body: Option<Value>) -> Option<()> {
    let (url, code) = server(core)?;
    let client = core.http.client();
    let path = path.to_string();
    crate::rt::spawn(async move {
        let mut r = client.request(method, format!("{url}{path}")).header("authorization", code).timeout(Duration::from_secs(8));
        if let Some(b) = body {
            r = r.json(&b);
        }
        let _ = r.send().await;
    });
    Some(())
}

/// nothing came back: said the way you'd say it (the technical half goes in the log)
fn quiet(e: reqwest::Error) -> AppError {
    eprintln!("couch's server: {}", e.without_url());
    AppError::msg("couch didn't answer. Check your internet, then try again")
}

async fn call(core: &Core, method: reqwest::Method, path: &str, body: Option<Value>) -> AppResult<Value> {
    let (url, code) = server(core).ok_or_else(|| AppError::msg("the crew isn't set up"))?;
    // (a round of Guess the Scene has to find a scene first: that can take a while)
    let wait = Duration::from_secs(if path.starts_with("/v1/game/") { 30 } else { 10 });
    let mut r = core.http.client().request(method, format!("{url}{path}")).header("authorization", code).timeout(wait);
    if let Some(b) = body {
        r = r.json(&b);
    }
    let res = r.send().await.map_err(quiet)?;
    let st = res.status();
    let v: Value = res.json().await.unwrap_or(Value::Null);
    if !st.is_success() {
        return Err(AppError::msg(v.get("error").and_then(|e| e.as_str()).unwrap_or("the crew server said no").to_string()));
    }
    Ok(v)
}

/// The host side: while someone is watching along, report playback ~1/s.
fn host_tick(core: &Core, known: &Known, meta: &Value, video_id: &str, pos: f64, paused: bool) {
    if !HOSTING.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    {
        let mut last = LAST_ROOM.lock();
        if last.map_or(false, |t| t.elapsed() < Duration::from_millis(900)) {
            return;
        }
        *last = Some(Instant::now());
    }
    let Some((url, code)) = server(core) else { return };
    let body = json!({
        "host": member_id(core),
        "metaId": meta.get("id"),
        "type": meta.get("type"),
        "videoId": video_id,
        "title": known.title,
        "pos": pos,
        "paused": paused,
        "shared": SHARED.load(std::sync::atomic::Ordering::Relaxed),
    });
    let client = core.http.client();
    let host = core.host.clone();
    crate::rt::spawn(async move {
        if let Ok(r) = client.put(format!("{url}/v1/room")).header("authorization", code).json(&body).timeout(Duration::from_secs(5)).send().await {
            if r.status().as_u16() == 404 {
                HOSTING.store(false, std::sync::atomic::Ordering::Relaxed); // everyone left
                return;
            }
            // guests steering (shared control): the player does what they asked
            if let Ok(v) = r.json::<Value>().await {
                for c in v.get("cmds").and_then(|c| c.as_array()).into_iter().flatten() {
                    host.emit("together-cmd", c.clone());
                }
            }
        }
    });
}

pub async fn ask(core: &Core, to: &str) -> AppResult<Value> {
    call(core, reqwest::Method::POST, "/v1/ask", Some(json!({ "from": member_id(core), "to": to }))).await
}

pub async fn ask_status(core: &Core, id: &str) -> AppResult<Value> {
    call(core, reqwest::Method::GET, &format!("/v1/ask/{id}"), None).await
}

pub async fn room_cmd(core: &Core, host: &str, action: &str, pos: Option<f64>) -> AppResult<Value> {
    call(core, reqwest::Method::POST, &format!("/v1/room/{host}/cmd"), Some(json!({ "action": action, "pos": pos }))).await
}

pub async fn cancel_ask(core: &Core, id: &str) -> AppResult<Value> {
    call(core, reqwest::Method::DELETE, &format!("/v1/ask/{id}"), None).await
}

pub async fn inbox(core: &Core) -> AppResult<Value> {
    if login(core).await.is_err() || server(core).is_none() {
        return Ok(json!({ "asks": [] }));
    }
    let me = member_id(core);
    call(core, reqwest::Method::GET, &format!("/v1/inbox/{me}"), None).await
}

pub async fn answer(core: &Core, id: &str, accept: bool) -> AppResult<Value> {
    let v = call(core, reqwest::Method::POST, &format!("/v1/ask/{id}"), Some(json!({ "me": member_id(core), "accept": accept }))).await?;
    if accept {
        HOSTING.store(true, std::sync::atomic::Ordering::Relaxed);
        *LAST_ROOM.lock() = None;
    }
    Ok(v)
}

/// A ClipCafe scene for this title (billboard / previews), as a playable URL.
pub async fn clip_url(core: &Core, id: &str, title: Option<&str>, year: Option<&str>) -> Option<String> {
    let imdb = id.split(':').next().filter(|s| s.starts_with("tt"))?;
    login(core).await.ok()?;
    // title + year: ClipCafe sometimes files a film under another IMDb id
    let mut q = String::new();
    if let Some(t) = title.filter(|t| !t.is_empty()) {
        q.push_str(&format!("title={}", urlencoding::encode(t)));
        if let Some(y) = year.filter(|y| y.len() == 4) {
            q.push_str(&format!("&year={y}"));
        }
    }
    let ask = if q.is_empty() { format!("/v1/clip/{imdb}") } else { format!("/v1/clip/{imdb}?{q}") };
    let v = call(core, reqwest::Method::GET, &ask, None).await.ok()?;
    if v.get("clip").and_then(|c| c.as_bool()) != Some(true) {
        return None;
    }
    let (url, auth) = server(core)?;
    let session = auth.trim_start_matches("Bearer ").to_string();
    Some(format!("{url}/clip/{imdb}?t={}{}{}", urlencoding::encode(&session), if q.is_empty() { "" } else { "&" }, q))
}

pub async fn social(core: &Core, method: &str, path: &str, body: Option<Value>) -> AppResult<Value> {
    let ok = ["/v1/favs", "/v1/activity", "/v1/people", "/v1/profile", "/v1/parties", "/v1/party", "/v1/live", "/v1/room/web"].contains(&path)
        || path.starts_with("/v1/party/")
        || path.starts_with("/v1/game/")
        // (your own devices: what this one plays, and what the others ask of it)
        || path.starts_with("/v1/me/device")
        || path.starts_with("/v1/me/account")
        || path == "/v1/me/avatar"
        || path.starts_with("/v1/me/friends")
        || path == "/v1/parties/past"
        || path.starts_with("/v1/me/lists")
        // (whose bell is on, and which kinds of news you want)
        || path == "/v1/me/push"
        || path == "/v1/me/bell"
        || path.starts_with("/v1/me/report")
        || path.starts_with("/v1/me/reviews/")
        || path.starts_with("/v1/reviews/")
        || path.starts_with("/v1/react/")
        || path.starts_with("/v1/moments/")
        // (asking a friend along to The Theatre, and saying whether you'll come)
        || path == "/v1/theatre/ask"
        || path == "/v1/theatre/answer"
        || path == "/v1/match"
        || path.starts_with("/v1/match/")
        || path.starts_with("/v1/frame/")
        || path.starts_with("/v1/profile/")
        // (the Arabic collections: the same for everyone)
        || path == "/arabic";
    // the rows everyone gets (what's trending, the Top 10s, what's on each service) and a title's tagline:
    // no sign-in needed
    if path == "/rows" || path.starts_with("/extras?") || path.starts_with("/book?") || path.starts_with("/fillers?") {
        let base = server(core).map(|s| s.0).unwrap_or_else(|| "https://midnite.club".into());
        let res = core.http.client().get(format!("{base}{path}")).timeout(Duration::from_secs(if path.starts_with("/book?") { 40 } else { 12 })).send().await.map_err(quiet)?;
        return res.json().await.map_err(|e| AppError::msg(e.to_string()));
    }
    if !ok || path.contains("..") {
        return Err(AppError::msg("not a social path"));
    }
    // Live TV: from couch's server, or straight from the source when that fails
    if path == "/v1/live" {
        if login(core).await.is_ok() {
            if let Ok(v) = call(core, reqwest::Method::GET, path, None).await {
                if v["channels"].as_array().map_or(false, |a| !a.is_empty()) {
                    return Ok(v);
                }
            }
        }
        return live_direct().await;
    }
    login(core).await?;
    let m = match method {
        "POST" => reqwest::Method::POST,
        "PUT" => reqwest::Method::PUT,
        "DELETE" => reqwest::Method::DELETE,
        _ => reqwest::Method::GET,
    };
    let v = call(core, m, path, body).await?;
    // (the devices' check-in also says how far the library has moved on: behind? fetch now)
    if path == "/v1/me/device" {
        if let Some(seq) = v["lib"].as_i64() {
            if seq != core.db.get::<i64>("couch_lib_cursor").unwrap_or(0) {
                LIB_NUDGE.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
    }
    Ok(v)
}

// ---- the library, the same on every device ----
//
// My List, where you stopped and what you've watched live on the couch
// server too (one record per title, the newest edit wins), so the phone and
// this app show the same thing within seconds. This side sends the records
// that changed since it last sent them and takes the ones changed elsewhere.

static LIB_NUDGE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
static LIB_LAST: Mutex<Option<Instant>> = Mutex::new(None);

/// Called every few seconds: syncs when something changed here, when the
/// server says something changed elsewhere, or every few minutes regardless.
pub async fn sync_library_tick(core: &Core) {
    use std::sync::atomic::Ordering::Relaxed;
    let since = LIB_LAST.lock().map(|t| t.elapsed());
    let nudged = LIB_NUDGE.swap(false, Relaxed);
    let touched = crate::db::LIB_TOUCHED.load(Relaxed);
    // (a film playing writes its spot every few seconds: send that every ten, not every time)
    let due = nudged || since.map_or(true, |d| d > Duration::from_secs(300)) || (touched && since.map_or(true, |d| d > Duration::from_secs(10)));
    if !due {
        return;
    }
    *LIB_LAST.lock() = Some(Instant::now());
    match sync_library(core).await {
        Ok(pulled) if pulled > 0 => core.emit("library-changed", ()),
        Ok(_) => {}
        // (not signed in, or the server's away: try again at the next change or in a few minutes)
        Err(_) => {}
    }
}

pub async fn sync_library(core: &Core) -> AppResult<usize> {
    use crate::library::parse_iso;
    use std::sync::atomic::Ordering::Relaxed;
    login(core).await?;
    // (kept per account: signing in as someone else starts from nothing sent)
    let me = member_id(core);
    let (k_sent, k_cursor) = (format!("couch_lib_sent:{me}"), "couch_lib_cursor");
    if core.db.get::<String>("couch_lib_for").as_deref() != Some(me.as_str()) {
        core.db.set("couch_lib_for", &me)?;
        core.db.set(k_cursor, &0i64)?;
    }
    // (lists, clips and history went by unread before this app knew them: from the start, once)
    if core.db.get::<bool>("couch_lib_extras") != Some(true) {
        core.db.set(k_cursor, &0i64)?;
        core.db.set("couch_lib_extras", &true)?;
    }
    let mut sent: std::collections::HashMap<String, i64> = core.db.get(&k_sent).unwrap_or_default();
    let mut cursor: i64 = core.db.get(k_cursor).unwrap_or(0);
    let mut pulled = 0;
    for _ in 0..40 {
        crate::db::LIB_TOUCHED.store(false, Relaxed);
        let mut changed: Vec<(String, i64, Value)> = core
            .db
            .library_all()?
            .into_iter()
            .filter_map(|i| {
                let id = i["_id"].as_str()?.to_string();
                let m = parse_iso(i["_mtime"].as_str().unwrap_or(""));
                (m > 0 && sent.get(&id) != Some(&m)).then_some((id, m, i))
            })
            .collect();
        changed.sort_by_key(|x| x.1);
        changed.truncate(200);
        let left = changed.len() == 200;
        let more = if left { vec![] } else { crate::extras::outgoing(&core.db, &me, 40.min(200 - changed.len())) };
        let items: Vec<Value> = changed.iter().chain(&more).map(|(id, m, d)| json!({ "id": id, "m": m, "d": d })).collect();
        let v = call(core, reqwest::Method::POST, "/v1/me/lib", Some(json!({ "since": cursor, "items": items }))).await?;
        crate::extras::sent(&core.db, &more);
        for (id, m, _) in &changed {
            sent.insert(id.clone(), *m);
        }
        let mut theirs = vec![];
        for it in v["items"].as_array().into_iter().flatten() {
            let (Some(id), Some(rm)) = (it["id"].as_str(), it["m"].as_i64()) else { continue };
            // your lists, clips and history, or a title's record (and nothing else)
            if crate::extras::handles(id) {
                theirs.push((id.to_string(), rm, it["d"].clone()));
                continue;
            }
            if it["d"]["_id"].as_str() != Some(id) {
                continue;
            }
            let local = core.db.library_get(id).map(|l| parse_iso(l["_mtime"].as_str().unwrap_or(""))).unwrap_or(0);
            if rm > local {
                core.db.library_put(id, &it["d"], rm, true)?;
                pulled += 1;
            }
            // (what the server has is what was sent, as far as this record goes)
            let now = core.db.library_get(id).map(|l| parse_iso(l["_mtime"].as_str().unwrap_or(""))).unwrap_or(rm);
            if now <= rm {
                sent.insert(id.to_string(), now);
            }
        }
        pulled += crate::extras::take(&core.db, &me, &theirs);
        cursor = v["now"].as_i64().unwrap_or(cursor);
        core.db.set(&k_sent, &sent)?;
        core.db.set(k_cursor, &cursor)?;
        if !left && more.len() < 40 && !v["more"].as_bool().unwrap_or(false) {
            break;
        }
    }
    Ok(pulled)
}

/// What the couch server has switched on ({ scenes, clips }); public.
pub async fn config(core: &Core) -> AppResult<Value> {
    let r = core.http.client().get(format!("{}/config", CREW_URL.trim_end_matches('/'))).timeout(Duration::from_secs(8)).send().await.map_err(|e| AppError::msg(e.to_string()))?;
    r.json().await.map_err(|e| AppError::msg(e.to_string()))
}

/// A scenes-game round's video (https://…/game/clip/<game>/<n>?t=session).
pub async fn game_clip(core: &Core, path: &str) -> AppResult<String> {
    if !path.starts_with("/game/clip/") || path.contains("..") || path.contains('?') {
        return Err(AppError::msg("not a game clip"));
    }
    login(core).await?;
    let (url, auth) = server(core).ok_or_else(|| AppError::msg("the crew isn't set up"))?;
    Ok(format!("{url}{path}?t={}", urlencoding::encode(auth.trim_start_matches("Bearer "))))
}

/// The live watch-together line for a room (wss://…?t=session).
pub async fn line_url(core: &Core, host: &str) -> AppResult<String> {
    login(core).await?;
    let (url, auth) = server(core).ok_or_else(|| AppError::msg("the crew isn't set up"))?;
    let ws = url.replacen("https://", "wss://", 1).replacen("http://", "ws://", 1);
    Ok(format!("{ws}/v1/room/{host}/ws?t={}", urlencoding::encode(auth.trim_start_matches("Bearer "))))
}

/// The live line into The Theatre (wss://…?t=session). None if you'd rather be in there alone: not showing what
/// you watch, or showing that you're here but not what's on, means nobody sees you in the cinema either.
pub async fn theatre_url(core: &Core) -> AppResult<Option<String>> {
    // (the test copy on GitHub's Windows computer: a server of its own, with a pretend friend in there)
    #[cfg(feature = "trial")]
    if let Ok(u) = std::env::var("COUCH_THEATRE_URL") {
        return Ok(Some(u).filter(|u| !u.is_empty()));
    }
    {
        let i = &core.settings.read().integrations;
        if !i.crew_share || i.crew_gatekeeper {
            return Ok(None);
        }
    }
    login(core).await?;
    let (url, auth) = server(core).ok_or_else(|| AppError::msg("the crew isn't set up"))?;
    let ws = url.replacen("https://", "wss://", 1).replacen("http://", "ws://", 1);
    Ok(Some(format!("{ws}/v1/theatre/ws?t={}", urlencoding::encode(auth.trim_start_matches("Bearer ")))))
}

/// Which of your friends are in The Theatre now
pub async fn theatre_who(core: &Core) -> AppResult<Value> {
    login(core).await?;
    call(core, reqwest::Method::GET, "/v1/theatre", None).await
}

/// The host's player reported from the page's live line: the 1/s report
/// from Rust stands back so the two don't fight.
pub fn host_live(on: bool) {
    HOST_LIVE.store(on, std::sync::atomic::Ordering::Relaxed);
}
static HOST_LIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Hosting: your own subtitle file goes to the couch (each guest is asked if they want it).
pub async fn room_subs_put(core: &Core, name: &str, text: &str) -> AppResult<Value> {
    call(core, reqwest::Method::PUT, "/v1/room/subs", Some(json!({ "name": name, "text": text }))).await
}

/// The host's own subtitle file, on their couch.
pub async fn room_subs_get(core: &Core, host: &str) -> AppResult<Value> {
    call(core, reqwest::Method::GET, &format!("/v1/room/{host}/subs"), None).await
}

pub async fn room(core: &Core, host: &str) -> AppResult<Value> {
    call(core, reqwest::Method::GET, &format!("/v1/room/{host}"), None).await
}

pub async fn leave(core: &Core, host: &str) -> AppResult<Value> {
    let me = member_id(core);
    call(core, reqwest::Method::DELETE, &format!("/v1/room/{host}/{me}"), None).await
}


// ------------------------------------------------------------ profiles
static LAST_PROFILE: parking_lot::Mutex<Option<(u64, std::time::Instant)>> = parking_lot::Mutex::new(None);

fn slim(m: &Value, at_key: &str) -> Value {
    let at = m.get(at_key).and_then(|v| v.as_str()).map(crate::library::parse_iso).filter(|t| *t > 0);
    json!({
        "id": m.get("id"), "type": m.get("type"), "name": m.get("name"),
        "poster": m.get("poster"), "background": m.get("background"), "logo": m.get("logo"),
        "rating": m.get("userRating"), "at": at, "eps": m.get("episodes"),
    })
}

/// What my page on the couch shows: from Simkl when connected, otherwise
/// from what I've watched in couch.
fn profile_snapshot(core: &Core) -> Value {
    let l = crate::commands::lists_value(core);
    let newest = |key: &str, at: &str| -> Vec<Value> {
        let mut v: Vec<Value> = l.get(key).and_then(|a| a.as_array()).cloned().unwrap_or_default();
        v.sort_by_key(|m| -m.get(at).and_then(|x| x.as_str()).map(crate::library::parse_iso).unwrap_or(0));
        v.iter().take(30).map(|m| slim(m, at)).collect()
    };
    if l.get("simkl").and_then(|b| b.as_bool()) == Some(true) {
        let count = |key: &str, kind: &str| l.get(key).and_then(|a| a.as_array()).map_or(0, |a| a.iter().filter(|m| m["type"] == kind).count());
        let episodes: i64 = ["watching", "completed"]
            .iter()
            .filter_map(|k| l.get(*k).and_then(|a| a.as_array()))
            .flatten()
            .filter_map(|m| m.pointer("/episodes/0").and_then(|v| v.as_i64()))
            .sum();
        // taste: everything watched (ids), your scores, and what you loved,
        // so the crew can see how alike you are
        let mut ids: Vec<Value> = vec![];
        let mut ratings = serde_json::Map::new();
        let mut loved: Vec<Value> = vec![];
        for key in ["completed", "watching"] {
            for m in l.get(key).and_then(|a| a.as_array()).into_iter().flatten() {
                let Some(id) = m.get("id").and_then(|v| v.as_str()) else { continue };
                if ids.len() < 1000 {
                    ids.push(json!(id));
                }
                if let Some(r) = m.get("userRating").and_then(|v| v.as_u64()).filter(|r| (1..=10).contains(r)) {
                    ratings.insert(id.to_string(), json!(r));
                    if r >= 8 && loved.len() < 60 {
                        loved.push(slim(m, "watchedAt"));
                    }
                }
            }
        }
        return json!({
            "taste": { "ids": ids, "ratings": ratings, "loved": loved },
            "follows": core.db.get::<Value>("follows").unwrap_or(json!([])),
            "source": "simkl",
            "watching": newest("watching", "watchedAt"),
            "recent": newest("completed", "watchedAt"),
            "plan": newest("plan", "addedAt"),
            "stats": {
                "movies": count("completed", "movie"),
                "shows": count("completed", "series"),
                "episodes": episodes,
                "watching": l.get("watching").and_then(|a| a.as_array()).map_or(0, |a| a.len()),
                "plan": l.get("plan").and_then(|a| a.as_array()).map_or(0, |a| a.len()),
            },
        });
    }
    // no Simkl: sort the couch library the same way My Lists does
    let items = crate::library::all(core).unwrap_or_default();
    let (mut watching, mut recent, mut plan) = (vec![], vec![], vec![]);
    for i in &items {
        let st = &i["state"];
        let removed = i["removed"].as_bool().unwrap_or(false);
        let done = st["flaggedWatched"].as_i64().unwrap_or(0) > 0 || st["timesWatched"].as_i64().unwrap_or(0) > 0;
        if removed && !done {
            continue;
        }
        let going = !done && (st["timeOffset"].as_i64().unwrap_or(0) > 0 || st["watchedIds"].as_array().map_or(false, |a| !a.is_empty()));
        if i["temp"].as_bool().unwrap_or(false) && !done && !going {
            continue;
        }
        let at = crate::library::parse_iso(st["lastWatched"].as_str().or(i["_mtime"].as_str()).unwrap_or(""));
        let eps = st["watchedIds"].as_array().map(|a| a.len());
        // where they are: the episode they're on, or how much of the film is watched
        let series = i["type"] == "series";
        let (se, ep) = (st["season"].as_i64().unwrap_or(0), st["episode"].as_i64().unwrap_or(0));
        let spot = (series && se > 0 && ep > 0 && !st["video_id"].is_null()).then(|| format!("S{se} · E{ep}"));
        let (pos, dur) = (st["timeOffset"].as_i64().unwrap_or(0), st["duration"].as_i64().unwrap_or(0));
        let pct = (!series && pos > 0 && dur > 0).then(|| (pos * 100 / dur).clamp(1, 100));
        let row = json!({ "id": i["_id"], "type": i["type"], "name": i["name"], "poster": i["poster"], "background": i["background"], "logo": i["logo"], "at": at, "eps": eps.map(|n| json!([n, 0])), "spot": spot, "pct": pct });
        if done { recent.push(row) } else if going { watching.push(row) } else { plan.push(row) }
    }
    for v in [&mut watching, &mut recent, &mut plan] {
        v.sort_by_key(|m| -m["at"].as_i64().unwrap_or(0));
    }
    let movies = recent.iter().filter(|m| m["type"] == "movie").count();
    let shows = recent.len() - movies;
    let stats = json!({ "movies": movies, "shows": shows, "episodes": 0, "watching": watching.len(), "plan": plan.len() });
    watching.truncate(30);
    recent.truncate(30);
    plan.truncate(30);
    json!({ "follows": core.db.get::<Value>("follows").unwrap_or(json!([])), "source": "couch", "watching": watching, "recent": recent, "plan": plan, "stats": stats })
}

/// Send my profile to the crew when it changed (or `force`), at most every
/// few minutes otherwise.
pub async fn publish_profile(core: &Core, force: bool) {
    if server(core).is_none() && login(core).await.is_err() {
        return;
    }
    let snap = profile_snapshot(core);
    let hash = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        snap.to_string().hash(&mut h);
        h.finish()
    };
    if !force {
        if let Some((last, when)) = *LAST_PROFILE.lock() {
            if last == hash && when.elapsed() < Duration::from_secs(6 * 3600) {
                return;
            }
        }
    }
    if social(core, "PUT", "/v1/profile", Some(snap)).await.is_ok() {
        *LAST_PROFILE.lock() = Some((hash, std::time::Instant::now()));
    }
}

/// The free channels fetched here (the same shape couch's server gives).
async fn live_direct() -> AppResult<Value> {
    let src: Value = reqwest::Client::new()
        .get("https://i.mjh.nz/SamsungTVPlus/.channels.json")
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| AppError::msg(e.to_string()))?
        .json()
        .await
        .map_err(|e| AppError::msg(e.to_string()))?;
    let from = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) - 3600;
    let slug = src["slug"].as_str().unwrap_or("stvp-{id}").to_string();
    let mut out: Vec<Value> = vec![];
    if let Some(chs) = src["regions"]["us"]["channels"].as_object() {
        for (id, c) in chs {
            if !c["license_url"].is_null() {
                continue;
            }
            let progs: Vec<(i64, String)> = c["programs"].as_array().into_iter().flatten().filter_map(|p| Some((p[0].as_i64()?, p[1].as_str().unwrap_or("").to_string()))).collect();
            let start = progs.iter().position(|p| p.0 > from).map(|i| i.saturating_sub(1)).unwrap_or(progs.len().saturating_sub(1));
            let p: Vec<Value> = progs.iter().skip(start).take(24).map(|(t, n)| json!([t, n])).collect();
            out.push(json!({
                "id": id, "n": c["chno"].as_i64().unwrap_or(0), "name": c["name"].as_str().unwrap_or(id),
                "logo": c["logo"], "group": c["group"].as_str().unwrap_or("Other"), "about": c["description"].as_str().unwrap_or(""),
                "url": format!("https://jmp2.uk/{}", slug.replace("{id}", id)), "p": p,
            }));
        }
    }
    out.sort_by_key(|c| c["n"].as_i64().unwrap_or(0));
    Ok(json!({ "channels": out }))
}
