//! The test copy of couch on a computer (`--features trial`), for trying things before they go out.
//!
//! It keeps to its own folder and never updates. The first time it starts it copies the installed
//! couch's settings and lists; after that it only looks up who's signed in there. It never writes to
//! the installed couch's folder, and never renews its sign-in (that would sign the real one out).
use crate::core::Core;
use rusqlite::{params, Connection, OpenFlags};
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

/// who's signed in (never the renewal token: using it here would end it over there)
const WHO: &[&str] = &["secret:couch_account", "couch_user", "secret:access_code", "secret:discord_access", "discord_expires", "discord_user", "secret:crew_session", "crew_session_exp"];

/// Before the engine starts: `from` is the installed couch's folder, `to` the test copy's.
pub fn borrow(from: &Path, to: &Path) {
    if let Err(e) = take(from, to) {
        log::warn!("test copy: starting on its own ({e})");
    }
}

fn take(from: &Path, to: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(to)?;
    let (a, b) = (from.join("couch.db"), to.join("couch.db"));
    let real = Connection::open_with_flags(&a, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    real.busy_timeout(Duration::from_secs(5))?;
    if !b.exists() {
        real.execute("VACUUM INTO ?1", [b.to_string_lossy()])?;
        let c = Connection::open(&b)?;
        c.execute("DELETE FROM kv WHERE key IN ('secret:discord_refresh', 'device_id')", [])?;
        c.execute("DELETE FROM http_cache", [])?;
    }
    let c = Connection::open(&b)?;
    for k in WHO {
        let v: Option<String> = real.query_row("SELECT value FROM kv WHERE key = ?1", [k], |r| r.get(0)).ok();
        match v {
            Some(v) => c.execute("INSERT INTO kv(key, value) VALUES(?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![k, v])?,
            None => c.execute("DELETE FROM kv WHERE key = ?1", [k])?,
        };
    }
    // (an older couch knows you by the sign-in it had then)
    c.execute("INSERT INTO kv(key, value) SELECT 'couch_user', value FROM kv WHERE key = 'discord_user' ON CONFLICT(key) DO NOTHING", [])?;
    Ok(())
}

/// nobody to go by: the open films (Big Buck Bunny, Sintel), so there's always something to watch
pub const OPEN: &str = "https://midnite.club/demo/manifest.json";

/// Let in, going by the installed couch's sign-in? "member" or "unknown": the test copy never shows
/// the sign-in page (the server can't sign a computer in yet).
pub async fn membership(core: &Core) -> &'static str {
    if crate::crew::server(core).is_some() {
        return "member";
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let good = core.db.get::<Value>("discord_expires").and_then(|v| v.as_u64()).unwrap_or(0) > now;
    let Some(tok) = core.db.secret("discord_access").filter(|_| good) else {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| log::warn!("test copy: nobody's signed in to couch on this computer (open couch once, then this)"));
        return "unknown";
    };
    let ask = core.http.client().post(format!("{}/v1/auth", crate::crew::CREW_URL.trim_end_matches('/'))).json(&json!({ "token": tok })).timeout(Duration::from_secs(12));
    let Ok(r) = ask.send().await else { return "unknown" };
    let st = r.status().as_u16();
    let v: Value = r.json().await.unwrap_or(Value::Null);
    let access = v["access"].as_str().unwrap_or("none");
    log::info!("test copy: couch's server says {st}, access {access}");
    let Some(session) = v["session"].as_str() else { return "unknown" };
    let _ = core.db.set_secret("crew_session", Some(session));
    let _ = core.db.set("crew_session_exp", &json!(v["exp"].as_u64().unwrap_or(0)));
    let _ = core.db.set("couch_user", &json!({ "id": v["id"], "name": v["name"], "avatar": v["avatar"], "access": access, "pro": v["pro"], "owner": false }));
    if access == "ok" { "member" } else { "unknown" }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn borrows_and_leaves_the_real_one_alone() {
        let d = std::env::temp_dir().join(format!("couch-trial-{}", std::process::id()));
        let (a, b) = (d.join("a"), d.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        let real = crate::db::Db::open(&a.join("couch.db")).unwrap();
        real.set("nav_side", &true).unwrap();
        real.set_secret("discord_access", Some("one")).unwrap();
        real.set_secret("discord_refresh", Some("keep")).unwrap();
        // (with the real couch still open)
        borrow(&a, &b);
        let t = crate::db::Db::open(&b.join("couch.db")).unwrap();
        assert_eq!(t.get::<bool>("nav_side"), Some(true));
        assert_eq!(t.secret("discord_access").as_deref(), Some("one"));
        assert_eq!(t.secret("discord_refresh"), None);
        // its own things stay its own; a newer sign-in comes across
        t.set("cinema_wear", &"mine".to_string()).unwrap();
        real.set_secret("discord_access", Some("two")).unwrap();
        real.set("nav_side", &false).unwrap();
        drop(t);
        borrow(&a, &b);
        let t = crate::db::Db::open(&b.join("couch.db")).unwrap();
        assert_eq!(t.get::<String>("cinema_wear").as_deref(), Some("mine"));
        assert_eq!(t.get::<bool>("nav_side"), Some(true));
        assert_eq!(t.secret("discord_access").as_deref(), Some("two"));
        assert_eq!(real.secret("discord_refresh").as_deref(), Some("keep"));
        assert_eq!(real.get::<String>("cinema_wear"), None);
        // and with no couch installed it still starts
        borrow(&d.join("none"), &d.join("c"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
