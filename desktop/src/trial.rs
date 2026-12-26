//! The test copy (`--features trial`): couch with something new in it, tried on a computer that
//! already has couch. It has its own folder and window, never updates, makes no shortcuts and takes
//! no couch: links. The engine's half is src-tauri/src/trial.rs.

pub const ON: bool = cfg!(feature = "trial");
pub const ID: &str = if ON { "com.midnite.couch.test" } else { "com.midnite.couch" };

/// Its settings, lists and sign-in, from the couch that's installed here.
pub fn borrow(_to: &std::path::Path) {
    #[cfg(feature = "trial")]
    {
        let mut at = vec![dirs::data_dir().unwrap_or_default().join("com.midnite.couch")];
        // (an installed app's files can be kept with its package)
        if let Some(l) = dirs::data_local_dir() {
            let all = std::fs::read_dir(l.join("Packages")).into_iter().flatten().flatten();
            at.extend(all.filter(|e| e.file_name().to_string_lossy().starts_with("MidniteCouch_")).map(|e| e.path().join("LocalCache/Roaming/com.midnite.couch")));
        }
        let touched = |d: &std::path::PathBuf| ["couch.db", "couch.db-wal"].iter().filter_map(|f| d.join(f).metadata().ok()?.modified().ok()).max();
        if let Some(from) = at.into_iter().filter(|d| d.join("couch.db").exists()).max_by_key(touched) {
            couch::trial::borrow(&from, _to);
        } else {
            log::warn!("test copy: no couch on this computer to borrow from");
        }
    }
}

/// What happened, in "test log.txt" beside it (web addresses cut short: they can hold private keys).
pub fn log() {
    #[cfg(feature = "trial")]
    {
        use std::io::Write;
        let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) else { return };
        let Ok(f) = std::fs::File::create(dir.join("test log.txt")) else { return };
        let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,librqbit=warn,tracing=warn,naga=warn,blade_graphics=warn,cosmic_text=warn"))
            .format(|b, r| writeln!(b, "{} {} {} {}", b.timestamp_millis(), r.level(), r.target(), short(&r.args().to_string())))
            .target(env_logger::Target::Pipe(Box::new(f)))
            .try_init();
    }
}

#[cfg(any(feature = "trial", test))]
fn short(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("://") {
        let (a, b) = rest.split_at(i + 3);
        out.push_str(a);
        let host = b.find(|c: char| !(c.is_ascii_alphanumeric() || ".-:[]".contains(c))).unwrap_or(b.len());
        let end = b.find(|c: char| c.is_whitespace() || "\"'<>)".contains(c)).unwrap_or(b.len());
        // (a name and password in front of the host go too)
        if b[..end].contains('@') { out.push('…') } else { out.push_str(&b[..host]) }
        if end > host {
            out.push_str("/…");
        }
        rest = &b[end..];
    }
    out + rest
}

#[cfg(test)]
#[test]
fn addresses_are_cut_short() {
    assert_eq!(short("got https://midnite.club/s/abc123/stream/x.json ok"), "got https://midnite.club/… ok");
    assert_eq!(short("\"https://a.b/c?k=1\" and http://u:p@h/x"), "\"https://a.b/…\" and http://…/…");
    assert_eq!(short("plain"), "plain");
}

/// "@+7h", "@-20h" in the made-up data: that long from now, in ms
#[cfg(feature = "trial")]
fn times(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::String(s) => {
            if let Some(h) = s.strip_prefix('@').and_then(|s| s.strip_suffix('h')).and_then(|s| s.parse::<f64>().ok()) {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as f64;
                *v = serde_json::json!((now + h * 3_600_000.) as i64);
            }
        }
        serde_json::Value::Array(a) => a.iter_mut().for_each(times),
        serde_json::Value::Object(o) => o.values_mut().for_each(times),
        _ => {}
    }
}

/// Made-up lists, clips and history ("kept" in the same file), for the pages that read them from here.
pub fn keep() {
    #[cfg(feature = "trial")]
    if let Some(serde_json::Value::Object(all)) = pretend("kept", &serde_json::Value::Null) {
        let db = &couch::state::get().core.db;
        // (times come as ms: the records count seconds from 2001)
        let secs = |v: &mut serde_json::Value, k: &str| if let Some(ms) = v[k].as_i64() { v[k] = serde_json::json!(ms as f64 / 1000. - 978_307_200.) };
        for (k, mut v) in all {
            v.as_array_mut().into_iter().flatten().for_each(|c| secs(c, "made"));
            v.as_object_mut().into_iter().flat_map(|o| o.values_mut()).for_each(|w| secs(w, "at"));
            let _ = db.set(&k, &v);
        }
    }
}

/// Made-up answers for looking at the pages (`COUCH_TEST_DATA`: a file of { "call or path": answer }).
#[cfg(feature = "trial")]
pub fn pretend(cmd: &str, args: &serde_json::Value) -> Option<serde_json::Value> {
    static ALL: std::sync::OnceLock<Option<serde_json::Value>> = std::sync::OnceLock::new();
    let all = ALL.get_or_init(|| {
        let mut v = serde_json::from_slice(&std::fs::read(std::env::var("COUCH_TEST_DATA").ok()?).ok()?).ok()?;
        times(&mut v);
        Some(v)
    }).as_ref()?;
    let key = if cmd == "crew_social" { args["path"].as_str()? } else { cmd };
    // (one title of the list, by its id)
    if cmd == "library_item" {
        return all["library_list"].as_array()?.iter().find(|i| i["_id"] == args["id"]).cloned();
    }
    // ("later": what's different once it's been open for so many seconds)
    static OPEN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let open = OPEN.get_or_init(std::time::Instant::now).elapsed().as_secs_f64();
    let late = all.get("later").filter(|l| open > l["after"].as_f64().unwrap_or(0.)).and_then(|l| l.get(key));
    let v = late.or_else(|| all.get(key)).cloned()?;
    // (a scene for Clips: the same stand-in video as the billboard's)
    if v == "TESTCLIP" { std::env::var("COUCH_TEST_CLIP").ok().map(serde_json::Value::String) } else { Some(v) }
}

/// the player's only pretend: what the real one says is ignored
pub static PRETEND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A pretend player, for looking at it where no video plays: the film in "player" of the made-up data, its clock running.
pub fn player(cx: &mut gpui::App) {
    #[cfg(feature = "trial")]
    {
        let Some(p) = pretend("player", &serde_json::Value::Null) else { return };
        PRETEND.store(true, std::sync::atomic::Ordering::Relaxed);
        cx.spawn(async move |cx| {
            crate::timer::after(std::time::Duration::from_millis(900)).await;
            let pb = cx.update(|cx| crate::playback::get(cx));
            cx.update(|cx| {
                pb.update(cx, |b, cx| {
                    b.meta = serde_json::from_value(p["meta"].clone()).ok();
                    b.full = Some(std::sync::Arc::new(p["meta"].clone()));
                    b.video_id = p["video"].as_str().unwrap_or("").into();
                    b.segments = p["segments"].clone();
                    b.tracks = p["tracks"].as_array().cloned().unwrap_or_default();
                    b.sub = crate::playback::rtl_visual(p["sub"].as_str().unwrap_or(""));
                    b.sub2 = crate::playback::rtl_visual(p["sub2"].as_str().unwrap_or(""));
                    (b.open, b.loading) = (true, false);
                    b.state = crate::playback::State { pos: p["pos"].as_f64().unwrap_or(0.), duration: p["duration"].as_f64().unwrap_or(6000.), volume: 100., speed: 1., cache_ahead: 60., ..Default::default() };
                    cx.notify();
                });
                crate::Nav::go(crate::Route::Player, cx);
            });
            loop {
                crate::timer::after(std::time::Duration::from_millis(250)).await;
                cx.update(|cx| pb.update(cx, |b, cx| { b.state.pos += 0.25; cx.notify(); }));
            }
        })
        .detach();
    }
    #[cfg(not(feature = "trial"))]
    let _ = cx;
}
