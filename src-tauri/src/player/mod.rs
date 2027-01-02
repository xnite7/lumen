//! Playback.
//!
//! On desktop, video is decoded and presented by libmpv straight into the
//! main window, *underneath* a transparent webview. The UI (controls,
//! subtitles, skip buttons, up-next) is ordinary HTML floating on top of the
//! real video surface -- no <video> element, no re-encoding, every codec and
//! container mpv supports, HDR passthrough, and the GPU scaler.
//!
//! On iOS there is no libmpv, so `open` hands the resolved URL back and the
//! UI plays it in a native-backed <video> instead.

#[cfg(desktop)]
pub mod depth3d;
#[cfg(desktop)]
mod mpv;
#[cfg(target_os = "macos")]
pub mod macvideo;
#[cfg(desktop)]
pub mod subsync;
#[cfg(desktop)]
pub mod subads;
#[cfg(desktop)]
pub mod headphones;
#[cfg(desktop)]
pub mod atmos;
#[cfg(desktop)]
pub mod ear;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod surface;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod clip;
mod session;

use crate::core::CoreRef;
use crate::error::{AppError, AppResult};
use crate::torrent::Torrents;
use serde::{Deserialize, Serialize};
use serde_json::Value;
#[allow(unused_imports)]
use serde_json::json;
use std::sync::Arc;
pub use session::Session;
#[cfg(desktop)]
pub use mpv::refit as refit_video;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayRequest {
    pub stream: Value,
    /// Meta preview of the title (id, type, name, poster, background, logo).
    pub meta: Value,
    /// `tt123` for films, `tt123:1:4` for episodes.
    pub video_id: String,
    #[serde(default)]
    pub start_at: Option<f64>,
    #[serde(default)]
    pub episode_title: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenResult {
    /// "native" (mpv is playing) | "web" (UI should play `url`) |
    /// "youtube" | "external"
    pub mode: &'static str,
    pub url: Option<String>,
    pub yt_id: Option<String>,
    /// Web mode: where the UI's player should start (resume point).
    pub start_at: Option<f64>,
    /// Resume as a fraction (0..1) when only Simkl knows the position.
    pub start_pct: Option<f64>,
    /// Web mode: request headers the stream needs (proxyHeaders).
    pub headers: Option<serde_json::Map<String, Value>>,
}

/// Is this subtitle (`l`: "en", "eng", "en-US") in the language that's wanted ("eng")?
#[cfg(desktop)]
fn same_lang(l: &str, want: &str) -> bool {
    let l = l.to_lowercase();
    l == want || (want.len() == 3 && l.len() == 2 && want.starts_with(&l)) || l.starts_with(want.get(..2).unwrap_or(want))
}

pub struct Player {
    core: CoreRef,
    pub torrents: Arc<Torrents>,
    #[cfg(desktop)]
    backend: mpv::Mpv,
    session: parking_lot::Mutex<Option<Session>>,
    relay: tokio::sync::OnceCell<Arc<crate::relay::Relay>>,
}

impl Player {
    pub fn new(core: CoreRef, torrents: Arc<Torrents>) -> Arc<Self> {
        Arc::new(Self {
            #[cfg(desktop)]
            backend: mpv::Mpv::new(core.clone()),
            core,
            torrents,
            session: parking_lot::Mutex::new(None),
            relay: tokio::sync::OnceCell::new(),
        })
    }

    /// Remote http(s) streams go through the local relay so the player
    /// resolves nothing itself (DNS-blocked hosts still play). Returns the
    /// address to open and whether request headers were absorbed.
    async fn route(&self, url: &str, headers: &[(String, String)]) -> (String, bool) {
        let remote = url.starts_with("http") && !url.starts_with("http://127.0.0.1") && !url.starts_with("http://localhost");
        if !remote {
            return (url.to_string(), false);
        }
        let core = self.core.clone();
        match self.relay.get_or_try_init(|| crate::relay::Relay::start(move || core.http.client())).await {
            Ok(r) => {
                // (the computer app: pieces are shared, so a film is fetched once)
                #[cfg(desktop)]
                r.use_cache(&self.core.cache_dir.join("streams"));
                (r.register(url, headers), true)
            }
            Err(e) => {
                log::warn!("relay unavailable: {e}");
                (url.to_string(), false)
            }
        }
    }

    pub fn native(&self) -> bool {
        cfg!(desktop)
    }

    pub fn session(&self) -> Option<Session> {
        self.session.lock().clone()
    }

    pub async fn resolve_url(&self, stream: &Value) -> AppResult<Option<String>> {
        if let Some(u) = stream.get("url").and_then(|u| u.as_str()) {
            return Ok(Some(u.to_string()));
        }
        if let Some(h) = stream.get("infoHash").and_then(|h| h.as_str()) {
            let idx = stream.get("fileIdx").and_then(|i| i.as_u64()).map(|i| i as usize);
            let sources: Vec<String> = stream
                .get("sources")
                .and_then(|s| s.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();
            return Ok(Some(self.torrents.stream(h, idx, &sources).await?));
        }
        Ok(None)
    }

    /// What the addons found, onto the list: each one's fetched and read first, since some have nothing in them but the
    /// addon's own name. Your languages come first, and the one to put on is picked as soon as they're in.
    #[cfg(desktop)]
    pub async fn add_subtitles(self: &Arc<Self>, mut subs: Vec<Value>, session: u64) {
        use futures::StreamExt;
        let want = self.core.settings().subtitles.languages;
        let rank = |s: &Value| {
            let l = s["lang"].as_str().unwrap_or("");
            want.iter().position(|w| same_lang(l, w)).unwrap_or(want.len())
        };
        subs.retain(|s| s["url"].as_str().is_some_and(|u| !u.is_empty()));
        subs.sort_by_key(|s| rank(s));
        // (the last film's)
        let dir = self.core.cache_dir.join("addon-subtitles");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let client = self.core.http.client();
        let mut all = futures::stream::iter(subs.into_iter().enumerate().map(|(i, s)| {
            let (client, dir) = (client.clone(), dir.clone());
            async move {
                let url = s["url"].as_str().unwrap_or("").to_string();
                let from = subads::look(&client, &url, &dir, i).await;
                (s, from)
            }
        }))
        .buffered(6);
        let (mut at, mut empty, mut kept) = (0, 0, vec![]);
        while let Some((s, from)) = all.next().await {
            // (another film's on by now)
            if self.session.lock().as_ref().map(|s| s.id) != Some(session) {
                return;
            }
            if rank(&s) > at {
                at = rank(&s);
                self.backend.pick_subtitle();
            }
            let Some(from) = from else {
                empty += 1;
                continue;
            };
            let (this, one) = (self.clone(), s.clone());
            let _ = crate::rt::spawn_blocking(move || this.backend.add_subtitle(&one, &from)).await;
            kept.push(s);
        }
        self.backend.pick_subtitle();
        if empty > 0 {
            log::info!("subtitles: {} on the list, {empty} left out (nothing in them)", kept.len());
        }
        self.core.emit("player://subtitles", kept);
    }

    pub async fn open(self: &Arc<Self>, req: PlayRequest) -> AppResult<OpenResult> {
        // a YouTube stream: on the desktop couch's own player opens the page
        // itself (mpv hands it to yt-dlp); elsewhere the page's player does
        let yt = req.stream.get("ytId").and_then(|y| y.as_str()).filter(|y| y.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')).map(|y| format!("https://www.youtube.com/watch?v={y}"));
        #[cfg(not(desktop))]
        if let Some(yt) = req.stream.get("ytId").and_then(|y| y.as_str()) {
            return Ok(OpenResult { mode: "youtube", url: None, yt_id: Some(yt.to_string()), start_at: None, start_pct: None, headers: None });
        }
        if yt.is_none() && req.stream.get("url").is_none() && req.stream.get("infoHash").is_none() {
            if let Some(ext) = req.stream.get("externalUrl").and_then(|u| u.as_str()) {
                return Ok(OpenResult { mode: "external", url: Some(ext.to_string()), yt_id: None, start_at: None, start_pct: None, headers: None });
            }
        }
        let is_yt = yt.is_some();
        let url = match yt {
            Some(u) => u,
            None => self.resolve_url(&req.stream).await?.ok_or_else(|| AppError::msg("This stream has nothing playable"))?,
        };

        // A new title ends the previous session properly (progress + scrobble).
        self.finish_session().await;
        let session = Session::new(req.clone(), url.clone());
        *self.session.lock() = Some(session.clone());

        let start = req.start_at.or_else(|| self.resume_point(&req));
        // Paused in another Simkl app? Resume there (as a fraction: Simkl
        // stores percent, and the length isn't known until the file opens).
        let start_pct = if start.is_none() { self.simkl_resume(&req) } else { None };

        #[cfg(desktop)]
        {
            let headers = req
                .stream
                .pointer("/behaviorHints/proxyHeaders/request")
                .and_then(|h| h.as_object())
                .map(|h| h.iter().filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string()))).collect::<Vec<_>>())
                .unwrap_or_default();
            // (a YouTube page goes to the player as it is: yt-dlp needs the real address)
            let (play_url, absorbed) = if is_yt { (url.clone(), false) } else { self.route(&url, &headers).await };
            let headers = if absorbed { vec![] } else { headers };
            self.backend.load(&play_url, start, start_pct, &headers)?;
            // Subtitles from addons arrive a beat later and are added as
            // external tracks; mpv picks them up without a reload.
            let this = self.clone();
            let mine = session.id;
            let kind = req.meta.get("type").and_then(|t| t.as_str()).unwrap_or("movie").to_string();
            let vid = req.video_id.clone();
            let filename = req.stream.pointer("/behaviorHints/filename").and_then(|f| f.as_str()).map(|s| s.to_string());
            let size = req.stream.pointer("/behaviorHints/videoSize").and_then(|s| s.as_u64());
            crate::rt::spawn(async move {
                let mut extra = vec![];
                if let Some(f) = filename {
                    extra.push(("filename".to_string(), f));
                }
                if let Some(s) = size {
                    extra.push(("videoSize".to_string(), s.to_string()));
                }
                let addons = crate::state::addons();
                let subs = addons.subtitles(&kind, &vid, &extra).await;
                this.add_subtitles(subs, mine).await;
            });
            session::spawn_tracker(self.clone());
            // the seek-bar still-maker opens the film too, a few seconds in
            // (after the picture's going), so the first point at the bar is quick
            {
                let this = self.clone();
                let at = start.unwrap_or(0.0);
                crate::rt::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                    let _ = crate::rt::spawn_blocking(move || this.backend.thumbs_warm(at)).await;
                });
            }
            Ok(OpenResult { mode: "native", url: Some(play_url), yt_id: None, start_at: start, start_pct, headers: None })
        }
        #[cfg(not(desktop))]
        {
            let headers = req.stream.pointer("/behaviorHints/proxyHeaders/request").and_then(|h| h.as_object()).cloned();
            let pairs: Vec<(String, String)> = headers.iter().flatten().filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string()))).collect();
            let (play_url, absorbed) = self.route(&url, &pairs).await;
            session::spawn_tracker(self.clone());
            Ok(OpenResult { mode: "web", url: Some(play_url), yt_id: None, start_at: start, start_pct, headers: if absorbed { None } else { headers } })
        }
    }

    fn resume_point(&self, req: &PlayRequest) -> Option<f64> {
        let id = req.meta.get("id").and_then(|i| i.as_str())?;
        let item = crate::library::get(&self.core, id)?;
        let st = &item["state"];
        if st["video_id"].as_str() != Some(req.video_id.as_str()) {
            return None;
        }
        let t = st["timeOffset"].as_f64()? / 1000.0;
        let d = st["duration"].as_f64().unwrap_or(0.0) / 1000.0;
        // Don't resume into the credits or from the first few seconds.
        if t < 15.0 || crate::library::over(t * 1000.0, d * 1000.0) {
            None
        } else {
            Some(t)
        }
    }

    fn simkl_resume(&self, req: &PlayRequest) -> Option<f64> {
        let parts: Vec<&str> = req.video_id.split(':').collect();
        let imdb = parts.first().copied().filter(|p| p.starts_with("tt"))?;
        let (s, e) = if parts.len() >= 3 { (parts[parts.len() - 2].parse().ok(), parts[parts.len() - 1].parse().ok()) } else { (None, None) };
        crate::integrations::simkl_sync::resume_fraction(&self.core, imdb, s, e)
    }

    /// Persist the last position and tell Simkl we stopped.
    pub async fn finish_session(&self) {
        let s = self.session.lock().take();
        if let Some(s) = s {
            s.finish(&self.core).await;
        }
        self.torrents.stop_current().await;
    }

    pub async fn stop(&self) -> AppResult<()> {
        #[cfg(desktop)]
        self.backend.stop();
        self.finish_session().await;
        Ok(())
    }

    /// A seek-bar still at `t` seconds (desktop mpv only).
    pub fn thumb(&self, t: f64) -> Option<Vec<u8>> {
        #[cfg(desktop)]
        {
            return self.backend.thumb(t);
        }
        #[cfg(not(desktop))]
        {
            let _ = t;
            None
        }
    }

    /// The intro ("intro") or credits ("credits") of the episode playing, by
    /// ear (for shows TheIntroDB doesn't know). Null when not found.
    pub async fn ear(&self, kind: &str) -> AppResult<Value> {
        #[cfg(desktop)]
        {
            use serde_json::json;
            let vid = self.session().map(|s| s.req.video_id.clone()).unwrap_or_default();
            let parts: Vec<&str> = vid.split(':').collect();
            if parts.len() != 3 {
                return Ok(Value::Null);
            }
            let db = &self.core.db;
            let seg_key = format!("ear_seg:{vid}:{kind}");
            if let Some(v) = db.get::<Value>(&seg_key) {
                return Ok(v);
            }
            let (src, dur, rate) = self.backend.film_source()?;
            // a film too heavy to read ahead twice (a 4K remux): not now
            if dur < 600.0 || rate > 3.5e6 {
                return Ok(Value::Null);
            }
            let show_key = format!("ear:{}:{}", parts[0], parts[1]);
            let (start, len, min) = if kind == "intro" { (0.0, (dur * 0.35).min(420.0), 150) } else { ((dur - 360.0).max(0.0), 360.0f64.min(dur), 200) };
            let fp = tokio::task::spawn_blocking(move || ear::listen(&src, start, len)).await.map_err(|e| AppError::msg(e.to_string()))??;
            let mut show: Value = db.get(&show_key).unwrap_or_else(|| json!({}));
            let sig_name = format!("{kind}Sig");
            let mut found: Option<(usize, usize)> = None;
            if let Some(sig) = show[&sig_name].as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|v| v as u16)).collect::<Vec<u16>>()) {
                if let Some(p) = ear::find(&fp, &sig) {
                    found = Some((p, sig.len()));
                }
            }
            if found.is_none() {
                // compare with earlier episodes' (the first match becomes the show's signature)
                let list_name = format!("{kind}s");
                let others: Vec<(String, Vec<u16>)> = show[&list_name]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|e| e["vid"].as_str() != Some(vid.as_str()))
                    .map(|e| (e["vid"].as_str().unwrap_or("").to_string(), e["fp"].as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|v| v as u16)).collect()).unwrap_or_default()))
                    .collect();
                let fp2 = fp.clone();
                let hit = tokio::task::spawn_blocking(move || others.iter().find_map(|(_, o)| ear::common(&fp2, o, min).filter(|c| c.2 <= 1800))).await.ok().flatten();
                if let Some((a, _, l)) = hit {
                    show[&sig_name] = json!(fp[a..a + l]);
                    found = Some((a, l));
                }
                // this episode's, for the next one to compare with (the last two kept)
                let mut list: Vec<Value> = show[&list_name].as_array().cloned().unwrap_or_default();
                list.retain(|e| e["vid"].as_str() != Some(vid.as_str()));
                list.push(json!({ "vid": vid, "fp": fp }));
                if list.len() > 2 {
                    list.remove(0);
                }
                show[&list_name] = json!(list);
                let _ = db.set(&show_key, &show);
            }
            let out = match found {
                Some((p, l)) => {
                    let a = start + p as f64 * ear::STEP;
                    let mut b = a + l as f64 * ear::STEP;
                    // credits that run (nearly) to the end: to the end
                    if kind != "intro" && dur - b < 30.0 {
                        b = dur;
                    }
                    json!({ "start": a, "end": b })
                }
                None => Value::Null,
            };
            if !out.is_null() {
                let _ = db.set(&seg_key, &out);
            }
            return Ok(out);
        }
        #[cfg(not(desktop))]
        {
            let _ = kind;
            Ok(Value::Null)
        }
    }

    /// Line the chosen subtitle file up with the film's talking (ffmpeg listens).
    pub async fn subs_autosync(&self) -> AppResult<Value> {
        #[cfg(desktop)]
        {
            let src = self.backend.sync_source()?;
            if let Some(stream) = src.embedded {
                let d = tokio::task::spawn_blocking(move || subsync::run_embedded(&src, stream)).await.map_err(|e| AppError::msg(e.to_string()))??;
                self.backend.set_sub_delay(d)?;
                return Ok(serde_json::json!({ "offset": d, "ratio": 1.0, "builtIn": true, "confidence": 0.8 }));
            }
            let raw: Vec<u8> = if src.sub.starts_with("http") {
                let r = self.core.http.client().get(&src.sub).timeout(std::time::Duration::from_secs(15)).send().await.map_err(|e| AppError::msg(format!("couldn't fetch the subtitles: {e}")))?;
                r.bytes().await.map_err(|e| AppError::msg(e.to_string()))?.to_vec()
            } else {
                std::fs::read(src.sub.trim_start_matches("file://")).map_err(|e| AppError::msg(format!("couldn't read the subtitles: {e}")))?
            };
            let cache = self.core.cache_dir.clone();
            let found = tokio::task::spawn_blocking(move || subsync::run(&src, &raw, &cache)).await.map_err(|e| AppError::msg(e.to_string()))??;
            self.backend.add_synced(&found.file)?;
            let confidence = (found.z / 10.).clamp(0., 1.);
            return Ok(serde_json::json!({ "offset": found.offset, "ratio": found.ratio, "z": found.z, "confidence": confidence }));
        }
        #[cfg(not(desktop))]
        {
            Err(AppError::msg("auto-sync is on the computer app"))
        }
    }

    /// Generic control surface: the UI sends small typed commands.
    pub fn command(&self, cmd: &str, args: &Value) -> AppResult<Value> {
        #[cfg(desktop)]
        {
            return self.backend.command(cmd, args);
        }
        #[cfg(not(desktop))]
        {
            let _ = (cmd, args);
            Ok(Value::Null)
        }
    }

    /// The cinema shows the film itself (see mpv.rs): couch's own mpv, and whether it's drawing there.
    #[cfg(desktop)]
    pub fn cinema_player(&self) -> AppResult<usize> {
        self.backend.raw()
    }
    #[cfg(desktop)]
    pub fn cinema(&self, on: bool) -> AppResult<()> {
        self.backend.cinema(on)
    }

    /// Web-mode players report their own position so progress/scrobble work
    /// the same on iOS.
    pub fn report(&self, pos: f64, duration: f64, paused: bool) {
        if let Some(s) = self.session.lock().as_mut() {
            s.update(pos, duration, paused);
        }
    }

    /// paused by someone (waiting for the next bit of the film isn't)
    #[cfg(desktop)]
    pub fn paused(&self) -> bool {
        self.backend.paused()
    }
    /// The film's own part of the window: no black bars around it. None: nothing's on.
    #[cfg(desktop)]
    pub fn part(&self) -> Option<couch_lights::picture::Part> {
        self.session.lock().as_ref()?;
        self.backend.part()
    }

    pub fn state(&self) -> Value {
        #[cfg(desktop)]
        {
            return self.backend.state();
        }
        #[cfg(not(desktop))]
        json!(null)
    }

    pub fn tracks(&self) -> Value {
        #[cfg(desktop)]
        {
            return self.backend.tracks();
        }
        #[cfg(not(desktop))]
        json!([])
    }
}
