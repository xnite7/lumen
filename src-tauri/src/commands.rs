//! Everything the UI can ask for. Thin: each command is a call into the
//! subsystem that owns the behaviour.

use crate::addons::{health, AddonDescriptor, CatalogRef};
use crate::error::{AppError, AppResult};
use crate::integrations::{ai, motn, simkl, stremio, tidb, tmdb};
use crate::player::PlayRequest;
use crate::settings::Settings;
use crate::state::AppState;
use crate::{images, library, streams};
use serde_json::{json, Value};
#[cfg(feature = "tauri-app")]
pub type S<'a> = tauri::State<'a, AppState>;
#[cfg(not(feature = "tauri-app"))]
pub type S<'a> = &'a AppState;

// ------------------------------------------------------------------ app

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn app_info(s: S<'_>) -> Value {
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "native": s.player.native(),
        "platform": std::env::consts::OS,
        "dataDir": s.core.data_dir,
    })
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn settings_get(s: S<'_>) -> Settings {
    s.core.settings()
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn settings_set(s: S<'_>, mut settings: Settings) -> AppResult<()> {
    settings.pin();
    let prev = s.core.settings();
    s.core.db.set("settings", &settings)?;
    if prev.network.doh != settings.network.doh || prev.network.doh_provider != settings.network.doh_provider {
        s.core.http.reconfigure(settings.network.doh.then_some(settings.network.doh_provider.as_str()));
    }
    *s.core.settings.write() = settings.clone();
    #[cfg(desktop)]
    {
        let on = settings.tobii.enabled && settings.general.experimental;
        let was = prev.tobii.enabled && prev.general.experimental;
        if on && !was {
            let _ = s.tobii.start();
        } else if !on && was {
            s.tobii.stop();
        }
        let (room, was) = (s.lights.clone(), prev.clone());
        crate::rt::spawn(async move { room.changed(&was).await });
    }
    Ok(())
}

const SECRETS: &[&str] = &["torbox", "tmdb", "simkl_client_id", "simkl_token", "anthropic", "tidb", "motn", "art_worker", "stremio_auth", "hue_username"];

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn secret_set(s: S<'_>, name: String, value: Option<String>) -> AppResult<()> {
    if !SECRETS.contains(&name.as_str()) {
        return Err(AppError::msg("unknown secret"));
    }
    s.core.db.set_secret(&name, value.as_deref().map(|v| v.trim()))
}

/// Which secrets are set -- never their values.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn secrets_status(s: S<'_>) -> Value {
    let mut m = serde_json::Map::new();
    for k in SECRETS {
        m.insert(k.to_string(), json!(s.core.db.secret(k).is_some()));
    }
    // "connected" means either sign-in generation; V1 needs its own client id
    let v2 = s.core.db.secret("simkl_v2_access").is_some();
    m.insert("simkl_token".into(), json!(v2 || s.core.db.secret("simkl_token").is_some()));
    m.insert("simkl_v2".into(), json!(v2));
    m.insert("simkl_client_id".into(), json!(true));
    m.insert("simklUser".into(), s.core.db.get::<Value>("simkl_user").unwrap_or(Value::Null));
    m.insert("stremioUser".into(), s.core.db.get::<Value>("stremio_user").unwrap_or(Value::Null));
    m.insert("couchUser".into(), crate::integrations::couch_auth::user(&s.core).unwrap_or(Value::Null));
    m.insert("smartBar".into(), json!(crate::integrations::ai::available(&s.core)));
    Value::Object(m)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn open_external(url: String) -> AppResult<()> {
    crate::state::get().core.host.open_url(&url).map_err(AppError::msg)
}

// --------------------------------------------------------------- addons

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn addons_list(s: S<'_>) -> Vec<AddonDescriptor> {
    s.addons.effective()
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn addon_preview(s: S<'_>, url: String) -> AppResult<AddonDescriptor> {
    s.addons.fetch_descriptor(&url).await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn addons_install(s: S<'_>, url: String) -> AppResult<AddonDescriptor> {
    let d = s.addons.install(&url).await?;
    push_addons_quietly(&s).await;
    Ok(d)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn addons_uninstall(s: S<'_>, transport_url: String) -> AppResult<()> {
    s.addons.uninstall(&transport_url);
    push_addons_quietly(&s).await;
    Ok(())
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn addons_reorder(s: S<'_>, order: Vec<String>) -> AppResult<()> {
    s.addons.reorder(&order);
    push_addons_quietly(&s).await;
    Ok(())
}

async fn push_addons_quietly(s: &S<'_>) {
    if s.core.settings.read().integrations.stremio_sync && s.core.db.secret("stremio_auth").is_some() {
        let _ = stremio::push_addons(&s.core, &s.addons).await;
    }
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn addons_refresh(s: S<'_>) -> AppResult<()> {
    s.addons.refresh_manifests().await;
    Ok(())
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn addons_health(s: S<'_>) -> AppResult<Vec<health::Health>> {
    Ok(health::check_all(s.addons.clone()).await)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn addons_export(s: S<'_>) -> Value {
    json!({ "couch": 1, "addons": s.addons.list().iter().map(|a| a.transport_url.clone()).collect::<Vec<_>>() })
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn addons_import(s: S<'_>, urls: Vec<String>) -> AppResult<usize> {
    let mut n = 0;
    for u in urls {
        if s.addons.install(&u).await.is_ok() {
            n += 1;
        }
    }
    Ok(n)
}

// ------------------------------------------------------------- browsing

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn catalogs_list(s: S<'_>) -> Vec<CatalogRef> {
    s.addons.catalogs()
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn catalog_fetch(s: S<'_>, catalog: CatalogRef, extra: Vec<(String, String)>) -> AppResult<Vec<Value>> {
    s.addons.catalog(&catalog, &extra).await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn meta_get(s: S<'_>, kind: String, id: String, hint: Option<String>) -> AppResult<Value> {
    // tmdb:* ids (from recommendation tiles) are resolved to IMDb first.
    let (kind, id) = resolve_tmdb_id(&s, &kind, &id).await?;
    s.addons.meta(&kind, &id, hint.as_deref()).await
}

async fn resolve_tmdb_id(s: &S<'_>, kind: &str, id: &str) -> AppResult<(String, String)> {
    if let Some(rest) = id.strip_prefix("tmdb:") {
        let mut parts = rest.split(':');
        let tk = parts.next().unwrap_or("movie");
        let tid: u64 = parts.next().and_then(|x| x.parse().ok()).ok_or_else(|| AppError::msg("bad tmdb id"))?;
        let imdb = tmdb::imdb_for_tmdb(&s.core, tk, tid).await?.ok_or_else(|| AppError::msg("No IMDb id for this title, so no addon can play it"))?;
        return Ok((if tk == "tv" { "series".into() } else { "movie".into() }, imdb));
    }
    Ok((kind.to_string(), id.to_string()))
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn tmdb_resolve(s: S<'_>, kind: String, id: String) -> AppResult<Value> {
    let (k, i) = resolve_tmdb_id(&s, &kind, &id).await?;
    Ok(json!({ "type": k, "id": i }))
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn meta_enrich(s: S<'_>, kind: String, id: String) -> AppResult<Value> {
    tmdb::enrich(&s.core, &kind, &id).await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn trailer_get(s: S<'_>, kind: String, id: String) -> AppResult<Option<String>> {
    tmdb::trailer(&s.core, &kind, &id).await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn person_get(s: S<'_>, name: String, tmdb_id: Option<u64>, adult: bool) -> AppResult<Value> {
    // Adult performers aren't on TMDB; addons that know them expose a
    // /performer/{name}.json route (your PDB Debrid addon does).
    let from_addons = || async {
        for a in s.addons.effective().iter().filter(|a| a.is_adult()) {
            let u = format!("{}/performer/{}.json", a.base_url(), urlencoding::encode(&name));
            if let Ok(v) = s.core.http.get_json::<Value>(&u, std::time::Duration::from_secs(8)).await {
                if v.get("name").is_some() || v.get("metas").is_some() {
                    return Some(json!({
                        "source": "addon",
                        "name": v.get("name").cloned().unwrap_or(json!(name)),
                        "bio": v.pointer("/profile/bio"),
                        "profile": v.pointer("/profile/image"),
                        "gallery": v.pointer("/profile/posters"),
                        "facts": v.pointer("/profile/facts"),
                        "aliases": v.pointer("/profile/aliases"),
                        "credits": v.get("metas").cloned().unwrap_or(json!([])),
                        "addon": a.transport_url,
                    }));
                }
            }
        }
        None
    };
    if adult {
        if let Some(v) = from_addons().await {
            return Ok(v);
        }
    }
    match tmdb::person(&s.core, &name, tmdb_id).await {
        Ok(v) => Ok(v),
        Err(e) => {
            if !adult {
                if let Some(v) = from_addons().await {
                    return Ok(v);
                }
            }
            Err(e)
        }
    }
}

/// Is there a newer couch? { current, available, notes }
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn update_check(s: S<'_>) -> AppResult<Value> {
    crate::updates::check(&s.core).await
}

/// Download and install the newer couch, then restart.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn update_install(s: S<'_>) -> AppResult<()> {
    crate::updates::install(&s.core).await
}

/// Download the update now, install it when couch closes.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn update_on_exit(s: S<'_>) -> AppResult<()> {
    crate::updates::install_on_exit(&s.core).await
}

/// Simkl's trending for one genre (genre pages' billboard).
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn genre_trending(s: S<'_>, kind: String, genre: String) -> AppResult<Vec<Value>> {
    crate::integrations::simkl::genre_trending(&s.core, &kind, &genre).await
}

/// Curated Home rows ("all"), or the Shows / Movies tabs' ("series" / "movie").
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn home_rows(s: S<'_>, scope: String) -> Vec<Value> {
    crate::addons::curated::rows(&s.core, &scope)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn hero_items(s: S<'_>) -> AppResult<Vec<Value>> {
    // Simkl's trending data file needs no account, so this works signed out
    {
        if let Ok(v) = simkl::trending(&s.core).await {
            if !v.is_empty() {
                return Ok(v);
            }
        }
    }
    // No Simkl: TMDB trending is a fine hero too.
    let def = &tmdb::CATALOGS[0];
    let (m, t) = tokio::join!(tmdb::catalog(&s.core, def, "movie", None, 0), tmdb::catalog(&s.core, def, "series", None, 0));
    let mut out = Vec::new();
    let (m, t) = (m.unwrap_or_default(), t.unwrap_or_default());
    for i in 0..10 {
        if let Some(x) = m.get(i) {
            out.push(x.clone());
        }
        if let Some(x) = t.get(i) {
            out.push(x.clone());
        }
    }
    Ok(out)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn art_get(s: S<'_>, imdb: String) -> AppResult<Value> {
    motn::art(&s.core, &imdb).await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn palette_get(s: S<'_>, url: String) -> AppResult<images::Palette> {
    images::palette(&s.core, &url).await
}

// --------------------------------------------------------------- search

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn search_start(s: S<'_>, query: String, req_id: String) {
    let q = query.trim().to_string();
    if q.len() >= 2 {
        s.core.db.recent_add(&q);
    }
    crate::rt::spawn(s.addons.clone().search(q, req_id));
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn search_suggest(s: S<'_>, query: String) -> AppResult<Vec<Value>> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Ok(vec![]);
    }
    let first = q.chars().next().unwrap_or('a');
    let u = format!("https://v3.sg.media-imdb.com/suggestion/{first}/{}.json", urlencoding::encode(&q));
    let v: Value = s.core.http.get_json_cached(&u, std::time::Duration::from_secs(3600), std::time::Duration::from_secs(4)).await?;
    // titles (in IMDb's own order: it knows what people usually mean) and people
    let all: Vec<&Value> = v.get("d").and_then(|d| d.as_array()).into_iter().flatten().collect();
    let mut out: Vec<Value> = all
        .iter()
        .filter(|x| x.get("id").and_then(|i| i.as_str()).map_or(false, |i| i.starts_with("tt")))
        .filter(|x| {
            // (not video games, podcasts, music videos)
            let q = x.get("qid").and_then(|q| q.as_str()).unwrap_or("");
            !matches!(q, "videoGame" | "podcastSeries" | "podcastEpisode" | "musicVideo")
        })
        .take(8)
        .map(|x| {
            let q = x.get("qid").and_then(|q| q.as_str()).unwrap_or("");
            json!({
                "id": x["id"],
                "name": x["l"],
                "year": x["y"],
                "type": if q.contains("tv") { "series" } else { "movie" },
                "poster": x.pointer("/i/imageUrl"),
                "cast": x["s"],
            })
        })
        .collect();
    out.extend(all.iter().filter(|x| x.get("id").and_then(|i| i.as_str()).map_or(false, |i| i.starts_with("nm"))).take(3).map(|x| {
        json!({ "id": x["id"], "name": x["l"], "type": "person", "poster": x.pointer("/i/imageUrl"), "known": x["s"] })
    }));
    Ok(out)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn recents_get(s: S<'_>) -> Vec<String> {
    s.core.db.recents(12)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn recents_clear(s: S<'_>) {
    s.core.db.recents_clear()
}

// -------------------------------------------------------------- streams

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn streams_fetch(s: S<'_>, kind: String, id: String, req_id: String) {
    crate::rt::spawn(s.addons.clone().streams(kind, id, req_id));
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn subtitles_fetch(s: S<'_>, kind: String, id: String) -> AppResult<Vec<Value>> {
    Ok(s.addons.subtitles(&kind, &id, &[]).await)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn skip_segments(s: S<'_>, video_id: String, duration_ms: Option<u64>) -> AppResult<Value> {
    tidb::segments(&s.core, &video_id, duration_ms).await
}

// --------------------------------------------------------------- player

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn player_open(s: S<'_>, req: PlayRequest) -> AppResult<crate::player::OpenResult> {
    s.player.open(req).await
}

/// Save this stream to the computer (Videos\couch), to watch offline.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn download_start(s: S<'_>, stream: Value, meta: Value, video_id: String, label: String) -> AppResult<()> {
    let url = s.player.resolve_url(&stream).await?.ok_or_else(|| AppError::msg("that stream can't be saved"))?;
    let headers: Vec<(String, String)> = stream
        .pointer("/behaviorHints/proxyHeaders/request")
        .and_then(|h| h.as_object())
        .map(|h| h.iter().filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string()))).collect())
        .unwrap_or_default();
    let hint = stream.pointer("/behaviorHints/filename").and_then(|f| f.as_str()).map(String::from);
    crate::downloads::start(s.core.clone(), url, headers, meta, video_id, label, hint)
}
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn downloads_list(s: S<'_>) -> Value {
    crate::downloads::list(&s.core)
}
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn download_local(s: S<'_>, video_id: String) -> Option<String> {
    crate::downloads::local(&s.core, &video_id)
}
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn download_remove(s: S<'_>, video_id: String) {
    crate::downloads::remove(&s.core, &video_id)
}
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn download_pause(video_id: String) {
    crate::downloads::pause(&video_id)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn ear_find(s: S<'_>, kind: String) -> AppResult<Value> {
    s.player.ear(&kind).await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn subs_autosync(s: S<'_>) -> AppResult<Value> {
    s.player.subs_autosync().await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn player_cmd(s: S<'_>, cmd: String, args: Option<Value>) -> AppResult<Value> {
    s.player.command(&cmd, &args.unwrap_or(Value::Null))
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn player_stop(s: S<'_>) -> AppResult<()> {
    s.player.stop().await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn player_state(s: S<'_>) -> Value {
    s.player.state()
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn player_tracks(s: S<'_>) -> Value {
    s.player.tracks()
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn player_report(s: S<'_>, pos: f64, duration: f64, paused: bool) {
    s.player.report(pos, duration, paused)
}

/// Next episode, same source: no picker, no wait.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn player_next(s: S<'_>, meta: Value, video_id: String, previous: Value, episode_title: Option<String>) -> AppResult<Value> {
    let kind = meta.get("type").and_then(|t| t.as_str()).unwrap_or("series").to_string();
    // the next episode's streams are usually fetched already (player_prefetch)
    let held = NEXT_STREAMS.lock().as_ref().filter(|(id, at, _)| id == &video_id && at.elapsed() < std::time::Duration::from_secs(40 * 60)).map(|(_, _, c)| c.clone());
    let candidates = match held {
        Some(c) if !c.is_empty() => c,
        _ => s.addons.streams_collect(&kind, &video_id).await,
    };
    let same = s.core.settings.read().playback.binge_same_source;
    let pick = if same { streams::pick_same_source(&candidates, &previous) } else { streams::best(&candidates) };
    let Some(stream) = pick.cloned() else { return Err(AppError::msg("No streams for the next episode")) };
    let r = s.player.open(PlayRequest { stream: stream.clone(), meta, video_id, start_at: None, episode_title }).await?;
    Ok(json!({ "open": r, "stream": stream }))
}

/// The next episode's streams, held ready so "next episode" starts at once.
static NEXT_STREAMS: parking_lot::Mutex<Option<(String, std::time::Instant, Vec<Value>)>> = parking_lot::Mutex::new(None);

/// Fetch the streams for an episode ahead of time (the one after what's on).
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn player_prefetch(s: S<'_>, kind: String, video_id: String) -> AppResult<usize> {
    if NEXT_STREAMS.lock().as_ref().map_or(false, |(id, at, c)| id == &video_id && !c.is_empty() && at.elapsed() < std::time::Duration::from_secs(30 * 60)) {
        return Ok(0);
    }
    let c = s.addons.streams_collect(&kind, &video_id).await;
    let n = c.len();
    *NEXT_STREAMS.lock() = Some((video_id, std::time::Instant::now(), c));
    Ok(n)
}

/// Ask for the first bytes of a stream before Play is pressed: a debrid /
/// AIOStreams link gets resolved (and its file readied) now, not after the click.
/// Gives back where it ended up (after redirects).
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn stream_prime(url: String) -> AppResult<Option<String>> {
    if !url.starts_with("http") {
        return Ok(None);
    }
    let r = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(25))
        .build()
        .map_err(|e| AppError::msg(e.to_string()))?
        .get(&url)
        .header("range", "bytes=0-65535")
        .send()
        .await;
    Ok(r.ok().filter(|r| r.status().is_success()).map(|r| r.url().to_string()))
}

/// A browser-ready stream (TorBox's streaming, Pro) of the file that's playing,
/// for friends watching in a browser. Finds it in your TorBox (by the torrent's
/// hash, or the file's name among your torrents, Usenet and web downloads).
/// Your TorBox key stays on this computer; only the stream's address leaves.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn torbox_web_stream(s: S<'_>, hash: Option<String>, filename: Option<String>) -> AppResult<Value> {
    let key = s.core.db.secret("torbox").ok_or_else(|| AppError::msg("add your TorBox API key in settings first"))?;
    let c = reqwest::Client::builder().timeout(std::time::Duration::from_secs(30)).build().map_err(|e| AppError::msg(e.to_string()))?;
    let get = |path: String| {
        let c = c.clone();
        let key = key.clone();
        async move {
            c.get(format!("https://api.torbox.app/v1/api/{path}"))
                .bearer_auth(key)
                .send()
                .await
                .map_err(|e| AppError::msg(e.to_string()))?
                .json::<Value>()
                .await
                .map_err(|e| AppError::msg(e.to_string()))
        }
    };
    let want_hash = hash.map(|h| h.to_lowercase()).filter(|h| !h.is_empty());
    let want_file = filename.map(|f| f.to_lowercase()).filter(|f| !f.is_empty());
    let video = |n: &str| [".mkv", ".mp4", ".avi", ".mov", ".m4v", ".webm", ".ts"].iter().any(|e| n.to_lowercase().ends_with(e));
    let mut found: Option<(i64, i64, &'static str, String)> = None;
    for (kind, path) in [("torrent", "torrents/mylist?bypass_cache=true"), ("usenet", "usenet/mylist?bypass_cache=true"), ("webdownload", "webdl/mylist?bypass_cache=true")] {
        let list = get(path.to_string()).await.unwrap_or(Value::Null);
        for d in list["data"].as_array().into_iter().flatten() {
            let files: Vec<&Value> = d["files"].as_array().into_iter().flatten().collect();
            let by_hash = want_hash.as_ref().map_or(false, |h| d["hash"].as_str().map(|x| x.to_lowercase()) == Some(h.clone()));
            let file = files.iter().find(|f| {
                let n = f["short_name"].as_str().or(f["name"].as_str()).unwrap_or("").to_lowercase();
                want_file.as_ref().map_or(false, |w| n == *w || n.ends_with(&format!("/{w}")))
            });
            if !(by_hash || file.is_some()) {
                continue;
            }
            // that file, or the biggest video in it
            let pick = file.copied().or_else(|| files.iter().filter(|f| video(f["name"].as_str().unwrap_or(""))).max_by_key(|f| f["size"].as_i64().unwrap_or(0)).copied());
            if let (Some(id), Some(f)) = (d["id"].as_i64(), pick) {
                found = Some((id, f["id"].as_i64().unwrap_or(0), kind, d["name"].as_str().unwrap_or("").to_string()));
                break;
            }
        }
        if found.is_some() {
            break;
        }
    }
    let (id, file_id, kind, name) = found.ok_or_else(|| AppError::msg("couldn't find this file in your TorBox (browser links work with streams played through TorBox)"))?;
    let v = get(format!("stream/createstream?id={id}&file_id={file_id}&type={kind}&chosen_audio_index=0")).await?;
    let hls = v["data"]["hls_url"].as_str().ok_or_else(|| AppError::msg(v["detail"].as_str().unwrap_or("TorBox couldn't make a browser stream (it's a Pro feature)").to_string()))?;
    Ok(json!({ "hls": hls, "name": name }))
}

/// A seek-bar thumbnail at `t` seconds, as a data: URL (null when there's none).
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn player_thumb(t: f64) -> AppResult<Option<String>> {
    use base64::Engine;
    let p = crate::state::player();
    let bytes = crate::rt::spawn_blocking(move || p.thumb(t)).await.ok().flatten();
    Ok(bytes.map(|b| format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(b))))
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn torrent_stats(s: S<'_>) -> Value {
    s.player.torrents.stats()
}

// -------------------------------------------------------------- library

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn library_list(s: S<'_>) -> AppResult<Vec<Value>> {
    library::all(&s.core)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn library_item(s: S<'_>, id: String) -> Option<Value> {
    library::get(&s.core, &id)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn library_add(s: S<'_>, meta: Value) -> AppResult<Value> {
    let item = library::add(&s.core, &meta)?;
    let kind = meta["type"].as_str().unwrap_or("movie").to_string();
    let id = meta["id"].as_str().unwrap_or("").to_string();
    let core = s.core.clone();
    crate::rt::spawn(async move {
        let _ = simkl::watchlist(&core, &kind, &id, true).await;
    });
    Ok(item)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn library_remove(s: S<'_>, id: String, kind: String) -> AppResult<()> {
    library::remove(&s.core, &id)?;
    let core = s.core.clone();
    crate::rt::spawn(async move {
        let _ = simkl::watchlist(&core, &kind, &id, false).await;
    });
    Ok(())
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn library_set_watched(s: S<'_>, meta: Value, video_id: Option<String>, watched: bool, all_videos: Option<Vec<String>>) -> AppResult<Value> {
    let item = match (&video_id, &all_videos) {
        (None, Some(all)) if !all.is_empty() => library::set_all_watched(&s.core, &meta, all, watched)?,
        _ => library::set_watched(&s.core, &meta, video_id.as_deref(), watched)?,
    };
    if simkl::connected(&s.core) {
        let kind = meta["type"].as_str().unwrap_or("movie").to_string();
        let id = video_id.unwrap_or_else(|| meta["id"].as_str().unwrap_or("").to_string());
        let core = s.core.clone();
        crate::rt::spawn(async move {
            let _ = simkl::set_watched(&core, &kind, &id, watched).await;
        });
    }
    Ok(item)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn continue_watching(s: S<'_>) -> AppResult<Vec<Value>> {
    let mut v = library::continue_watching(&s.core)?;
    // Pauses from any other Simkl app (phone, TV, Plex...) join the row.
    if simkl::connected(&s.core) {
        let have: std::collections::HashSet<String> = v.iter().filter_map(|i| i["_id"].as_str().map(|x| x.to_string())).collect();
        v.extend(crate::integrations::simkl_sync::continue_items(&s.core, &have));
        v.sort_by_key(|i| -crate::library::parse_iso(i["state"]["lastWatched"].as_str().unwrap_or("")));
    }
    Ok(v)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn cw_dismiss(s: S<'_>, id: String) -> AppResult<()> {
    library::dismiss(&s.core, &id)?;
    if simkl::connected(&s.core) {
        let _ = crate::integrations::simkl_sync::delete_playback(&s.core, &id).await;
    }
    Ok(())
}

/// Check Simkl for changes now (cheap when nothing moved).
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn simkl_sync(s: S<'_>) -> AppResult<bool> {
    let changed = crate::integrations::simkl_sync::sync(&s.core).await?;
    if changed {
        s.core.emit("library-changed", ());
    }
    Ok(changed)
}

// ------------------------------------------------------------- accounts

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn stremio_login(s: S<'_>, email: String, password: String) -> AppResult<Value> {
    let u = stremio::login(&s.core, &email, &password).await?;
    let _ = stremio::pull_addons(&s.core, &s.addons).await;
    let _ = stremio::sync_library(&s.core).await;
    Ok(u)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn stremio_link_start(s: S<'_>) -> AppResult<Value> {
    stremio::link_start(&s.core).await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn stremio_link_poll(s: S<'_>, code: String) -> AppResult<bool> {
    if !stremio::link_poll(&s.core, &code).await? {
        return Ok(false);
    }
    let _ = stremio::pull_addons(&s.core, &s.addons).await;
    let _ = stremio::sync_library(&s.core).await;
    Ok(true)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn stremio_logout(s: S<'_>) -> AppResult<()> {
    stremio::logout(&s.core)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn stremio_sync(s: S<'_>, pull_addons: bool) -> AppResult<Value> {
    if pull_addons {
        stremio::pull_addons(&s.core, &s.addons).await?;
    }
    let (pulled, pushed) = stremio::sync_library(&s.core).await?;
    Ok(json!({ "pulled": pulled, "pushed": pushed }))
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn simkl_pin_start(s: S<'_>) -> AppResult<Value> {
    simkl::pin_start(&s.core).await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn simkl_pin_poll(s: S<'_>, code: String) -> AppResult<bool> {
    simkl::pin_poll(&s.core, &code).await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn simkl_logout(s: S<'_>) -> AppResult<()> {
    simkl::logout(&s.core).await
}

/// One-tap Simkl sign-in (AUTH V2). On a computer the browser comes back to
/// a tiny server on this machine; on iPhone it comes back through
/// `lumen://auth/simkl`, which the page passes to `simkl_oauth_finish`.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn simkl_oauth_start(s: S<'_>) -> AppResult<()> {
    #[cfg(desktop)]
    {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
        let port = listener.local_addr()?.port();
        let url = simkl::oauth_start(&s.core, &format!("http://127.0.0.1:{port}/auth/simkl"));
        let core = s.core.clone();
        let h = core.clone();
        crate::rt::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let accept = tokio::time::timeout(std::time::Duration::from_secs(600), listener.accept()).await;
            let Ok(Ok((mut sock, _))) = accept else { return };
            let mut buf = vec![0u8; 8192];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let head = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = head.split_whitespace().nth(1).unwrap_or("/").to_string();
            let result = simkl::oauth_finish(&core, &path).await;
            let (title, line) = match &result {
                Ok(_) => ("Connected", "Simkl is connected to couch. You can close this tab."),
                Err(_) => ("Didn't work", "Simkl sign-in didn't finish. Go back to couch and try again."),
            };
            let page = format!(
                "<!doctype html><meta charset=utf-8><meta name=viewport content='width=device-width'><title>couch</title><body style=\"margin:0;height:100vh;display:grid;place-items:center;background:#07080c;color:#fff;font:17px -apple-system,Segoe UI,system-ui\"><div style=text-align:center><div style=\"width:64px;height:64px;margin:0 auto 18px;border-radius:50%;background:radial-gradient(circle at 50% 38%,#fff4cc,#ffc22e 55%,#e4736a)\"></div><h1 style=\"font-size:28px;margin:0 0 8px\">{title}</h1><p style=\"opacity:.7;margin:0\">{line}</p></div><script>setTimeout(()=>window.close(),1500)</script>"
            );
            let _ = sock.write_all(format!("HTTP/1.1 200 OK\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{page}", page.len()).as_bytes()).await;
            let _ = h.emit("simkl-auth", json!({ "ok": result.is_ok(), "error": result.err().map(|e| e.to_string()) }));
        });
        crate::state::get().core.host.open_url(&url).map_err(AppError::msg)?;
    }
    #[cfg(mobile)]
    {
        let url = simkl::oauth_start(&s.core, "lumen://auth/simkl");
        crate::state::get().core.host.open_url(&url).map_err(AppError::msg)?;
    }
    Ok(())
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn simkl_oauth_finish(s: S<'_>, url: String) -> AppResult<()> {
    simkl::oauth_finish(&s.core, &url).await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn simkl_device_start(s: S<'_>) -> AppResult<Value> {
    simkl::device_start(&s.core).await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn simkl_device_poll(s: S<'_>) -> AppResult<bool> {
    simkl::device_poll(&s.core).await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn simkl_rate(s: S<'_>, kind: String, id: String, rating: Option<u8>) -> AppResult<()> {
    // kept here too, so ratings work (and show in My Lists) without Simkl
    let key = id.split(':').next().unwrap_or(&id).to_string();
    let mut all = s.core.db.get::<serde_json::Map<String, Value>>("local_ratings").unwrap_or_default();
    match rating {
        Some(r) => all.insert(key, json!({ "rating": r, "at": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) })),
        None => all.remove(&key),
    };
    let _ = s.core.db.set("local_ratings", &all);
    if simkl::connected(&s.core) {
        simkl::rate(&s.core, &kind, &id, rating).await?;
    }
    Ok(())
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn local_ratings(s: S<'_>) -> Value {
    s.core.db.get::<Value>("local_ratings").unwrap_or_else(|| json!({}))
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn simkl_item_status(s: S<'_>, kind: String, id: String) -> AppResult<Value> {
    let v = simkl::status_of(&s.core, &kind, &id).await?;
    if v.is_null() {
        let key = id.split(':').next().unwrap_or(&id);
        let r = s.core.db.get::<Value>("local_ratings").and_then(|m| m.pointer(&format!("/{key}/rating")).cloned());
        return Ok(json!({ "watched": null, "rating": r }));
    }
    Ok(v)
}

/// My Lists from Simkl (Plan to Watch / Watching / Completed, both kinds),
/// with your rating and dates on each. `simkl: false` = build it locally.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn my_lists(s: S<'_>) -> Value {
    lists_value(&s.core)
}

pub fn lists_value(core: &crate::core::Core) -> Value {
    if !simkl::connected(core) || !crate::integrations::simkl_sync::has_data(core) {
        return json!({ "simkl": false });
    }
    let rows = |statuses: &[&str]| -> Vec<Value> {
        let mut out = vec![];
        for st in statuses {
            for kind in ["movie", "series"] {
                for e in crate::integrations::simkl_sync::list(core, st, kind) {
                    if let Some(mut m) = simkl::to_meta(&e, None) {
                        m["watchedAt"] = e.get("last_watched_at").cloned().unwrap_or(Value::Null);
                        m["addedAt"] = e.get("added_to_watchlist_at").cloned().unwrap_or(Value::Null);
                        m["ratedAt"] = e.get("user_rated_at").cloned().unwrap_or(Value::Null);
                        m["episodes"] = json!([e.get("watched_episodes_count"), e.get("total_episodes_count")]);
                        out.push(m);
                    }
                }
            }
        }
        out
    };
    // newest first: plan by when it was added, the others by when watched
    let newest = |mut v: Vec<Value>, key: &str| -> Vec<Value> {
        v.sort_by(|a, b| b[key].as_str().unwrap_or("").cmp(a[key].as_str().unwrap_or("")));
        v
    };
    json!({
        "simkl": true,
        "paid": simkl::paid(core),
        "plan": newest(rows(&["plantowatch"]), "addedAt"),
        "watching": newest(rows(&["watching", "hold"]), "watchedAt"),
        "completed": newest(rows(&["completed"]), "watchedAt"),
    })
}

/// Your custom lists on Simkl (PRO / VIP; read-only in Simkl's API).
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn simkl_custom_lists(s: S<'_>) -> AppResult<Value> {
    let core = &s.core;
    if !simkl::paid(core) {
        return Ok(json!({ "lists": [], "paid": false }));
    }
    let uid = core
        .db
        .get::<Value>("simkl_user")
        .and_then(|u| u.pointer("/account/id").map(|v| v.to_string().trim_matches('"').to_string()))
        .ok_or_else(|| crate::error::AppError::msg("Simkl account not loaded yet"))?;
    let v = simkl::get(core, &format!("/lists/user/{uid}?limit=100&sort=updated")).await?;
    if v.get("error").is_some() {
        return Ok(json!({ "lists": [], "paid": false }));
    }
    Ok(json!({ "lists": v.get("lists").cloned().unwrap_or(json!([])), "paid": true }))
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn simkl_list_items(s: S<'_>, id: u64) -> AppResult<Vec<Value>> {
    let v = simkl::get(&s.core, &format!("/lists/{id}?limit=300")).await?;
    Ok(v.get("items").and_then(|i| i.as_array()).into_iter().flatten().filter_map(|e| simkl::to_meta(e, None)).collect())
}

/// Favourites, reviews, the crew's activity and watch-together reactions
/// live on the crew server (Simkl's API has none of them).
/// What's "mine" for the calendar: shows I'm watching and films on my list.
pub fn calendar_mine(core: &crate::core::Core) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    if simkl::connected(core) && crate::integrations::simkl_sync::has_data(core) {
        for (st, kind) in [("watching", "series"), ("plantowatch", "series"), ("plantowatch", "movie")] {
            for e in crate::integrations::simkl_sync::list(core, st, kind) {
                if let Some(m) = simkl::to_meta(&e, None) {
                    if let Some(id) = m["id"].as_str() {
                        out.push((id.to_string(), kind.to_string()));
                    }
                }
            }
        }
    } else {
        for i in crate::library::all(core).unwrap_or_default() {
            if i["removed"].as_bool().unwrap_or(false) {
                continue;
            }
            let id = i["_id"].as_str().unwrap_or("");
            let kind = i["type"].as_str().unwrap_or("movie");
            let done = i["state"]["flaggedWatched"].as_i64().unwrap_or(0) > 0 || i["state"]["timesWatched"].as_i64().unwrap_or(0) > 0;
            if id.starts_with("tt") && (kind == "series" || !done) {
                out.push((id.to_string(), kind.to_string()));
            }
        }
    }
    out
}

/// The release calendar: your shows' next episodes, your list's films, who
/// you follow, and (with `hits`) the big releases.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn calendar_get(s: S<'_>, hits: bool) -> AppResult<Vec<Value>> {
    let mine = calendar_mine(&s.core);
    let follows: Vec<Value> = s.core.db.get::<Vec<Value>>("follows").unwrap_or_default();
    Ok(crate::integrations::tmdb::calendar(&s.core, mine, follows, hits).await)
}

/// Everything watched in one year, for Wrapped: one row per title with when,
/// your rating, runtime, genres, episodes. The slides are worked out from it.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn wrapped_data(s: S<'_>, year: i32) -> Vec<Value> {
    let core = &s.core;
    let ys = format!("{year:04}-");
    let mut out = vec![];
    if simkl::connected(core) && crate::integrations::simkl_sync::has_data(core) {
        for st in ["completed", "watching", "hold", "dropped"] {
            for kind in ["movie", "series"] {
                for e in crate::integrations::simkl_sync::list(core, st, kind) {
                    let at = e.get("last_watched_at").and_then(|t| t.as_str()).unwrap_or("");
                    if !at.starts_with(&ys) {
                        continue;
                    }
                    if let Some(mut m) = simkl::to_meta(&e, None) {
                        m["at"] = json!(at);
                        m["status"] = json!(st);
                        m["eps"] = e.get("watched_episodes_count").cloned().unwrap_or(Value::Null);
                        m["minutes"] = json!(m["runtime"].as_str().and_then(|r| r.trim_end_matches(" min").parse::<u64>().ok()));
                        out.push(m);
                    }
                }
            }
        }
        return out;
    }
    // no Simkl: what couch itself saw you watch
    for i in crate::library::all(core).unwrap_or_default() {
        let st = &i["state"];
        let at = st["lastWatched"].as_str().unwrap_or("");
        if !at.starts_with(&ys) || st["overallTimeWatched"].as_i64().unwrap_or(0) < 5 * 60_000 {
            continue;
        }
        let done = st["flaggedWatched"].as_i64().unwrap_or(0) > 0 || st["timesWatched"].as_i64().unwrap_or(0) > 0;
        out.push(json!({
            "id": i["_id"], "type": i["type"], "name": i["name"], "poster": i["poster"], "background": i["background"], "logo": i["logo"],
            "genres": i.get("genres"), "at": at, "status": if done { "completed" } else { "watching" },
            "eps": st["watchedIds"].as_array().map(|a| a.len()),
            "watchedMinutes": st["overallTimeWatched"].as_i64().unwrap_or(0) / 60_000,
        }));
    }
    // and what your other devices saw
    for (id, w) in crate::extras::watched(core) {
        let at = crate::library::iso(crate::extras::watched_at(&w));
        if !at.starts_with(&ys) || out.iter().any(|r| r["id"] == id.as_str()) {
            continue;
        }
        let i = crate::library::get(core, &id).unwrap_or(Value::Null);
        let st = &i["state"];
        let done = st["flaggedWatched"].as_i64().unwrap_or(0) > 0 || st["timesWatched"].as_i64().unwrap_or(0) > 0;
        out.push(json!({
            "id": id, "type": w["type"], "name": w["name"],
            "poster": i["poster"].as_str().map(String::from).unwrap_or_else(|| format!("https://images.metahub.space/poster/medium/{id}/img")),
            "background": i["background"], "logo": i["logo"], "genres": i.get("genres"), "at": at, "status": if done { "completed" } else { "watching" },
            "eps": w["episodes"].as_u64().or(st["watchedIds"].as_array().map(|a| a.len() as u64).filter(|n| *n > 0)),
            "minutes": w["minutes"],
        }));
    }
    out
}

/// A studio's page (TMDB company): logo, films, shows.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn company_get(s: S<'_>, id: u64) -> AppResult<Value> {
    crate::integrations::tmdb::company(&s.core, id).await
}

/// couch's own custom lists: [{ id, name, items: [meta], at }]
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn couch_lists_get(s: S<'_>) -> Value {
    s.core.db.get::<Value>("couch_lists").unwrap_or(json!([]))
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn couch_lists_set(s: S<'_>, lists: Value) -> AppResult<()> {
    if !lists.is_array() {
        return Err(AppError::msg("lists must be a list"));
    }
    crate::extras::put_lists(&s.core.db, lists.as_array().map_or(&[], |a| a))
}

/// People and studios you follow: [{ kind: "person"|"studio", id, name, img }]
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn follows_list(s: S<'_>) -> Value {
    s.core.db.get::<Value>("follows").unwrap_or(json!([]))
}

/// Follow or unfollow; returns the new list. Your couch page shows it too.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn follow_toggle(s: S<'_>, kind: String, id: u64, name: String, img: Option<String>) -> AppResult<Value> {
    let mut list: Vec<Value> = s.core.db.get::<Vec<Value>>("follows").unwrap_or_default();
    let had = list.iter().any(|f| f["kind"] == kind.as_str() && f["id"].as_u64() == Some(id));
    if had {
        list.retain(|f| !(f["kind"] == kind.as_str() && f["id"].as_u64() == Some(id)));
    } else if kind == "person" || kind == "studio" {
        list.insert(0, json!({ "kind": kind, "id": id, "name": name, "img": img }));
    }
    s.core.db.set("follows", &list)?;
    let core = s.core.clone();
    crate::rt::spawn(async move { crate::crew::publish_profile(&core, true).await });
    Ok(json!(list))
}

/// "new from who you follow": recent and upcoming releases.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn follow_feed(s: S<'_>) -> AppResult<Vec<Value>> {
    let list: Vec<Value> = s.core.db.get::<Vec<Value>>("follows").unwrap_or_default();
    if list.is_empty() {
        return Ok(vec![]);
    }
    Ok(crate::integrations::tmdb::follow_feed(&s.core, &list).await)
}

/// Push my profile (watching / recent / plan / stats) to the crew now.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn crew_profile_publish(s: S<'_>) -> AppResult<()> {
    crate::crew::publish_profile(&s.core, true).await;
    Ok(())
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn crew_social(s: S<'_>, method: String, path: String, body: Option<Value>) -> AppResult<Value> {
    crate::crew::social(&s.core, &method, &path, body).await
}

/// Episode runtimes and finale markers from Simkl (empty without it).
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn simkl_episode_info(s: S<'_>, id: String) -> AppResult<Value> {
    let imdb = id.split(':').next().unwrap_or(&id);
    if !imdb.starts_with("tt") || simkl::client_id(&s.core).is_none() {
        return Ok(json!({}));
    }
    Ok(simkl::episode_info(&s.core, imdb).await)
}

/// The picture's overall colour right now (Windows: read from the window
/// like the Hue ambilight does), as "#rrggbb"; None where it can't be read.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn scene_color(s: S<'_>) -> Option<String> {
    #[cfg(not(desktop))]
    {
        let _ = s;
        return None;
    }
    #[cfg(desktop)]
    static SAMPLER: std::sync::OnceLock<parking_lot::Mutex<crate::hue::sampler::Sampler>> = std::sync::OnceLock::new();
    #[cfg(desktop)]
    {
        let m = SAMPLER.get_or_init(|| parking_lot::Mutex::new(crate::hue::sampler::Sampler::new(s.core.clone())));
        let f = m.lock().grab()?;
        let [r, g, b] = f.average();
        let h = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        Some(format!("#{:02x}{:02x}{:02x}", h(r), h(g), h(b)))
    }
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn did_you_mean(s: S<'_>, query: String) -> AppResult<Option<String>> {
    Ok(ai::did_you_mean(&s.core, &query).await)
}

/// Netflix, Max, Disney+… with their logos, for the services row.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn streaming_services(s: S<'_>) -> AppResult<Vec<Value>> {
    Ok(tmdb::services(&s.core).await)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn crew_config(s: S<'_>) -> AppResult<Value> {
    crate::crew::config(&s.core).await
}

/// The address of a scenes-game round's video.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn game_clip(s: S<'_>, path: String) -> AppResult<String> {
    crate::crew::game_clip(&s.core, &path).await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn clip_url(s: S<'_>, id: String, title: Option<String>, year: Option<String>) -> AppResult<Option<String>> {
    Ok(crate::crew::clip_url(&s.core, &id, title.as_deref(), year.as_deref()).await)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn discord_rpc_status() -> String {
    crate::discord::status()
}

/// Who you are on the couch (your couch name and picture).
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn discord_me(s: S<'_>) -> Value {
    s.core.db.get::<Value>("couch_user").unwrap_or(Value::Null)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn share_link(kind: String, id: String, name: String) -> String {
    format!(
        "{}/t/{}/{}?n={}",
        crate::crew::CREW_URL.trim_end_matches('/'),
        if kind == "series" { "series" } else { "movie" },
        urlencoding::encode(&id),
        urlencoding::encode(&name)
    )
}

// ------------------------------------------------------------------- AI

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn ai_vibe(s: S<'_>, query: String) -> AppResult<Value> {
    ai::vibe(&s.core, &query).await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn ai_prompts(s: S<'_>) -> AppResult<Value> {
    ai::prompts(&s.core).await
}

// ------------------------------------------------------------------ Hue

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn hue_discover(s: S<'_>) -> AppResult<Value> {
    s.hue.discover().await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn hue_pair(s: S<'_>, ip: String) -> AppResult<Value> {
    s.hue.pair(&ip).await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn hue_overview(s: S<'_>) -> AppResult<Value> {
    s.hue.overview().await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn hue_identify(s: S<'_>) -> AppResult<()> {
    s.hue.identify().await
}

/// A short show on everything that's here. false: a film has them.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn lights_try(s: S<'_>) -> AppResult<bool> {
    #[cfg(desktop)]
    return Ok(s.lights.try_it().await);
    #[cfg(not(desktop))]
    {
        let _ = s;
        Ok(false)
    }
}

/// Whose lights are here
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn lights_status(s: S<'_>) -> AppResult<Value> {
    #[cfg(desktop)]
    return Ok(s.lights.status().await);
    #[cfg(not(desktop))]
    {
        let _ = s;
        Ok(Value::Null)
    }
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn hue_mood(s: S<'_>, url: String) -> AppResult<()> {
    if !s.hue.enabled() {
        return Ok(());
    }
    let p = images::palette(&s.core, &url).await?;
    s.hue.mood(p.colors).await
}

// ---------------------------------------------------------------- Tobii

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn tobii_status(s: S<'_>) -> Value {
    #[cfg(desktop)]
    {
        return json!({ "status": s.tobii.status(), "dll": s.tobii.find_dll() });
    }
    #[cfg(not(desktop))]
    {
        let _ = s;
        json!({ "status": "unsupported" })
    }
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn tobii_start(s: S<'_>) -> AppResult<()> {
    #[cfg(desktop)]
    {
        return s.tobii.start();
    }
    #[cfg(not(desktop))]
    {
        let _ = s;
        Err(AppError::msg("Eye tracking needs the desktop app"))
    }
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn tobii_stop(s: S<'_>) {
    #[cfg(desktop)]
    s.tobii.stop();
    #[cfg(not(desktop))]
    let _ = s;
}

// --------------------------------------------------------------- window

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn window_action(action: String) -> AppResult<()> {
    crate::state::get().core.host.window(&action, Value::Null).map_err(AppError::msg)
}

/// Picture-in-picture for a native player is just a small, always-on-top,
/// borderless window in the corner -- mpv keeps rendering into it.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn window_pip(on: bool) -> AppResult<()> {
    crate::state::get().core.host.window("pip", json!(on)).map_err(AppError::msg)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn cache_info(s: S<'_>) -> AppResult<Value> {
    Ok(json!({ "images": images::cache_size(&s.core).await }))
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn cache_clear(s: S<'_>) -> AppResult<()> {
    images::clear(&s.core).await?;
    s.core.db.cache_clear()
}

// ------------------------------------------------------------ migration

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn import_stremio_enhanced(s: S<'_>) -> AppResult<Value> {
    crate::migrate::import(&s.core)
}

// ------------------------------------------------------------------ crew

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn crew_list(s: S<'_>) -> AppResult<Value> {
    crate::crew::list(&s.core).await
}

/// Watch together: ask to join someone's couch, and the rest of the dance.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn crew_ask(s: S<'_>, to: String) -> AppResult<Value> {
    crate::crew::ask(&s.core, &to).await
}
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn crew_ask_status(s: S<'_>, id: String) -> AppResult<Value> {
    crate::crew::ask_status(&s.core, &id).await
}
/// Host: let everyone in the room control playback (or take the remote back).
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn crew_share_control(on: bool) {
    crate::crew::SHARED.store(on, std::sync::atomic::Ordering::Relaxed);
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn crew_room_cmd(s: S<'_>, host: String, action: String, pos: Option<f64>) -> AppResult<Value> {
    crate::crew::room_cmd(&s.core, &host, &action, pos).await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn crew_cancel_ask(s: S<'_>, id: String) -> AppResult<Value> {
    crate::crew::cancel_ask(&s.core, &id).await
}
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn crew_inbox(s: S<'_>) -> AppResult<Value> {
    crate::crew::inbox(&s.core).await
}
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn crew_answer(s: S<'_>, id: String, accept: bool) -> AppResult<Value> {
    crate::crew::answer(&s.core, &id, accept).await
}
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn crew_room_subs_put(s: S<'_>, name: String, text: String) -> AppResult<Value> {
    crate::crew::room_subs_put(&s.core, &name, &text).await
}
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn crew_room_subs_get(s: S<'_>, host: String) -> AppResult<Value> {
    crate::crew::room_subs_get(&s.core, &host).await
}
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn crew_room(s: S<'_>, host: String) -> AppResult<Value> {
    crate::crew::room(&s.core, &host).await
}

/// Watch together's live line (a WebSocket URL for this room).
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn crew_line(s: S<'_>, host: String) -> AppResult<String> {
    crate::crew::line_url(&s.core, &host).await
}
/// Host closed the player for real: guests are told right away.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn crew_end_room(s: S<'_>) {
    crate::crew::end_room(&s.core)
}
/// The Discord server's invite, for people who aren't in it yet.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn crew_server_invite(s: S<'_>) -> Result<Option<String>, String> {
    Ok(crate::crew::server_invite(&s.core).await)
}
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn crew_leave(s: S<'_>, host: String) -> AppResult<Value> {
    crate::crew::leave(&s.core, &host).await
}

/// Join with a crew server URL and code (parsed from an invite link).
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn crew_join(s: S<'_>, url: String, code: String) -> AppResult<Value> {
    let url = url.trim().trim_end_matches('/').to_string();
    if !url.starts_with("https://") {
        return Err(AppError::msg("that crew link doesn't look right"));
    }
    s.core.db.set_secret("crew_code", Some(code.trim()))?;
    {
        let mut st = s.core.settings.write();
        st.integrations.crew_url = url;
        s.core.db.set("settings", &*st)?;
    }
    crate::crew::list(&s.core).await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn crew_invite(s: S<'_>) -> Option<String> {
    let url = s.core.settings.read().integrations.crew_url.clone();
    let code = s.core.db.secret("crew_code")?;
    // an https link, because Discord only makes those clickable; the page
    // hands it to couch:// and couch joins
    (!url.is_empty()).then(|| format!("{}/join?c={}", url.trim_end_matches('/'), urlencoding::encode(&code)))
}


// --------------------------------------------------------------- discord

/// Sign in with Discord. Computer: the browser returns to a tiny server on
/// port 53682 here. iPhone: it returns through couch://auth/discord, which
/// the page hands to `discord_finish`.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn discord_start(s: S<'_>) -> AppResult<()> {
    // Computer: the Discord app's own prompt first; the browser if that
    // can't happen (Discord closed, not a tester yet, ...).
    #[cfg(desktop)]
    {
        let core = s.core.clone();
        let h = core.clone();
        crate::rt::spawn(async move {
            let _ = h.emit("discord-auth-stage", "app");
            match crate::integrations::discord_auth::desktop_app(&core).await {
                Ok(_) => {
                    let _ = h.emit("discord-auth", json!({ "ok": true }));
                }
                Err(e) => {
                    log::info!("discord app sign-in unavailable ({e}); using the browser");
                    let _ = h.emit("discord-auth-stage", "browser");
                    if let Err(e) = discord_browser(core).await {
                        let _ = h.emit("discord-auth", json!({ "ok": false, "error": e.to_string() }));
                    }
                }
            }
        });
        return Ok(());
    }
    #[cfg(mobile)]
    {
        return discord_browser(s.core.clone()).await;
    }
}

async fn discord_browser(core: crate::core::CoreRef) -> AppResult<()> {
    use crate::integrations::discord_auth as d;
    #[cfg(desktop)]
    {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", d::DESKTOP_PORT))
            .await
            .map_err(|e| AppError::msg(format!("port {} is busy ({e}); close other sign-ins and try again", d::DESKTOP_PORT)))?;
        let url = d::start(d::DESKTOP_REDIRECT);
        let h = core.clone();
        crate::rt::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            // skip stray requests (favicon) until the real callback arrives
            for _ in 0..4 {
                let accept = tokio::time::timeout(std::time::Duration::from_secs(600), listener.accept()).await;
                let Ok(Ok((mut sock, _))) = accept else { return };
                let mut buf = vec![0u8; 8192];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = head.split_whitespace().nth(1).unwrap_or("/").to_string();
                if !path.starts_with("/discord") {
                    let _ = sock.write_all(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n").await;
                    continue;
                }
                let result = d::finish(&core, &path).await;
                let (title, line) = match &result {
                    Ok(_) => ("you're on the couch.", "you can close this tab."),
                    Err(_) => ("the tv got scared.", "go back to couch and try again."),
                };
                let page = format!(
                    "<!doctype html><meta charset=utf-8><meta name=viewport content='width=device-width'><title>midnite\u{2122} couch</title><body style=\"margin:0;height:100vh;display:grid;place-items:center;background:#0C070B;color:#F4EAF0;font:16px ui-monospace,Consolas,monospace;text-align:center\"><div><h1 style=\"font:800 28px system-ui,sans-serif;letter-spacing:-.03em;margin:0 0 10px\">{title}</h1><p style=\"color:#9C8A96;margin:0\">{line}</p></div><script>setTimeout(()=>window.close(),1500)</script>"
                );
                let _ = sock.write_all(format!("HTTP/1.1 200 OK\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{page}", page.len()).as_bytes()).await;
                let _ = h.emit("discord-auth", json!({ "ok": result.is_ok(), "error": result.err().map(|e| e.to_string()) }));
                return;
            }
        });
        crate::state::get().core.host.open_url(&url).map_err(AppError::msg)?;
    }
    #[cfg(mobile)]
    {
        let _ = &core;
        let url = d::start(d::MOBILE_REDIRECT);
        crate::state::get().core.host.open_url(&url).map_err(AppError::msg)?;
    }
    Ok(())
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn discord_finish(s: S<'_>, url: String) -> AppResult<Value> {
    crate::integrations::discord_auth::finish(&s.core, &url).await
}

/// "member" | "outsider" | "signin" | "unknown": is this person in the
/// midnite Discord server? couch is only for the server.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn discord_membership(s: S<'_>) -> AppResult<String> {
    Ok(crate::integrations::discord_auth::membership(&s.core).await.to_string())
}

/// Sign in with Apple or Google in the browser; "couch-auth" says how it went.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn couch_sign_in(s: S<'_>) -> AppResult<()> {
    let core = s.core.clone();
    let addons = s.addons.clone();
    crate::rt::spawn(async move {
        let r = crate::integrations::couch_auth::web_login(&core).await;
        if r.is_ok() {
            addons.ensure_defaults().await;
        }
        let _ = core.emit("couch-auth", json!({ "ok": r.is_ok(), "error": r.err().map(|e| e.to_string()) }));
    });
    Ok(())
}

/// "member" | "outsider" | "signin" | "unknown": let in yet? (couch is invite-only).
/// Just let in: couch's source arrives.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn access_state(s: S<'_>) -> AppResult<String> {
    let m = crate::integrations::couch_auth::membership(&s.core).await;
    let ours = s.addons.list().iter().any(|a| a.transport_url.contains("midnite.club/s/"));
    if (m == "member") != ours && m != "unknown" {
        s.addons.ensure_defaults().await;
    }
    Ok(m.to_string())
}

/// Ask to come in, with a note for the owner. The new state ("pending", …).
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn access_ask(s: S<'_>, note: String) -> AppResult<String> {
    crate::integrations::couch_auth::ask(&s.core, &note).await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn sign_out(s: S<'_>) -> AppResult<()> {
    crate::integrations::couch_auth::logout(&s.core)?;
    s.addons.ensure_defaults().await;
    Ok(())
}

/// Get in with an access code instead of Discord (App Review's demo login).
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn access_code(s: S<'_>, code: String) -> AppResult<()> {
    crate::integrations::discord_auth::use_code(&s.core, &code).await
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn discord_logout(s: S<'_>) -> AppResult<()> {
    crate::integrations::discord_auth::logout(&s.core)
}

// ------------------------------------------------------------ speed test

static SPEED: parking_lot::Mutex<Option<(std::time::Instant, f64)>> = parking_lot::Mutex::new(None);

/// How fast this connection is right now, in megabits per second: a few
/// seconds of download from Cloudflare's speed test (cached for 10 min).
/// Used to pick a stream your Wi-Fi can actually keep up with.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn net_speed(s: S<'_>, fresh: Option<bool>) -> AppResult<f64> {
    if !fresh.unwrap_or(false) {
        if let Some((at, mbps)) = *SPEED.lock() {
            if at.elapsed() < std::time::Duration::from_secs(600) {
                return Ok(mbps);
            }
        }
    }
    use futures::StreamExt;
    let client = s.core.http.client();
    let t0 = std::time::Instant::now();
    let r = client
        .get("https://speed.cloudflare.com/__down?bytes=25000000")
        .timeout(std::time::Duration::from_secs(8))
        .send()
        .await
        .map_err(|e| AppError::msg(format!("speed test: {e}")))?;
    let mut body = r.bytes_stream();
    let mut got: u64 = 0;
    let mut first: Option<std::time::Instant> = None;
    while let Ok(Some(chunk)) = tokio::time::timeout(std::time::Duration::from_secs(4), body.next()).await {
        let Ok(c) = chunk else { break };
        first.get_or_insert_with(std::time::Instant::now);
        got += c.len() as u64;
        if t0.elapsed() > std::time::Duration::from_millis(3500) {
            break;
        }
    }
    let secs = first.map(|f| f.elapsed().as_secs_f64()).unwrap_or(0.0).max(0.05);
    let mbps = (got as f64 * 8.0 / 1_000_000.0) / secs;
    *SPEED.lock() = Some((std::time::Instant::now(), mbps));
    Ok(mbps)
}

// ------------------------------------------------------------ the new app

/// { version } of the newest build of the new couch (GPUI), if any.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn beta_latest(s: S<'_>) -> AppResult<Value> {
    crate::beta::latest(&s.core).await
}

/// Install the new couch next to this one and open it.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub async fn beta_install(s: S<'_>) -> AppResult<()> {
    crate::beta::install_and_open(&s.core).await
}
