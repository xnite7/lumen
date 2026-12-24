//! What follows you between devices besides titles: the lists you made, the moments you clipped, and
//! what you watched when. Each is a small record on the couch server under your account ("list:…",
//! "clip:…", "hist:…"), the same ones the iPhone keeps (ios/Couch/Services/SyncExtras.swift). The newer
//! edit wins, and deleting one leaves a note so it's deleted everywhere instead of coming back.
//!
//! A list can also be public (a copy on the server that anyone with its link sees) or edited together
//! (the server's copy is the list, and each device says what it added or took).
use crate::core::Core;
use crate::db::{now_ms, Db};
use crate::error::{AppError, AppResult};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// from before syncing existed: so a newer copy elsewhere wins
const OLD: i64 = 1_577_836_800_000;
/// the iPhone counts seconds from 2001
const APPLE: f64 = 978_307_200.;
const MOST_LISTS: usize = 50;

#[derive(Default, Serialize, Deserialize)]
struct Book {
    who: String,
    stamps: BTreeMap<String, i64>,
    unsent: BTreeSet<String>,
    gone: BTreeSet<String>,
}

/// one at a time: the pages edit while the sync reads
static HELD: Mutex<()> = Mutex::new(());

fn book(db: &Db) -> Book {
    db.get("couch_extras").unwrap_or_default()
}
fn keep(db: &Db, b: &Book) {
    let _ = db.set("couch_extras", b);
}
fn mark(b: &mut Book, id: String, gone: bool) {
    // (two edits in the same millisecond are still two edits)
    let at = now_ms().max(b.stamps.get(&id).copied().unwrap_or(0) + 1);
    b.stamps.insert(id.clone(), at);
    if gone {
        b.gone.insert(id.clone());
    } else {
        b.gone.remove(&id);
    }
    b.unsent.insert(id);
}
fn wake() {
    crate::db::LIB_TOUCHED.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub fn handles(id: &str) -> bool {
    ["list:", "clip:", "hist:"].iter().any(|p| id.starts_with(p))
}

// ------------------------------------------------------------------ your lists

fn all(db: &Db) -> Vec<Value> {
    db.get("couch_lists").unwrap_or_default()
}
pub fn lists(core: &Core) -> Vec<Value> {
    all(&core.db)
}
pub fn list(core: &Core, id: &str) -> Option<Value> {
    lists(core).into_iter().find(|l| l["id"] == id)
}
fn titles(l: &Value) -> Vec<Value> {
    l["items"].as_array().cloned().unwrap_or_default()
}
pub fn has(l: &Value, id: &str) -> bool {
    l["items"].as_array().map_or(false, |a| a.iter().any(|x| x["id"] == id))
}
/// anyone with its link can see it
pub fn shared(l: &Value) -> bool {
    l["isPublic"] == true
}
/// the server's copy is the list, and others change it too
pub fn together(l: &Value) -> bool {
    l["co"] == true || l["by"].is_string()
}

/// a title, as a list keeps it here
pub fn slim(m: &Value) -> Value {
    json!({ "id": m["id"], "type": m["type"], "name": m["name"], "poster": m["poster"], "background": m["background"], "logo": m["logo"], "releaseInfo": m["releaseInfo"] })
}

/// The lists as they should be now: what's different is noted, and goes to your other devices.
pub fn put_lists(db: &Db, new: &[Value]) -> AppResult<()> {
    let _one = HELD.lock();
    let old = all(db);
    let mut b = book(db);
    let same = |a: &Value, z: &Value| ["name", "items", "isPublic", "co", "by"].iter().all(|k| a[*k] == z[*k]);
    for l in new {
        let Some(id) = l["id"].as_str() else { continue };
        if !old.iter().any(|o| o["id"] == id && same(o, l)) {
            mark(&mut b, format!("list:{id}"), false);
        }
    }
    for o in &old {
        let Some(id) = o["id"].as_str() else { continue };
        if !new.iter().any(|l| l["id"] == id) {
            mark(&mut b, format!("list:{id}"), true);
        }
    }
    db.set("couch_lists", &new)?;
    keep(db, &b);
    wake();
    Ok(())
}

fn change(core: &Core, id: &str, f: impl FnOnce(&mut Value)) -> Option<Value> {
    let mut all = lists(core);
    let l = all.iter_mut().find(|l| l["id"] == id)?;
    f(l);
    let now = l.clone();
    put_lists(&core.db, &all).ok()?;
    Some(now)
}

pub fn name_of(s: &str) -> Option<String> {
    let n: String = s.trim().chars().take(40).collect();
    (!n.is_empty()).then_some(n)
}

pub fn new_list(core: &Core, name: &str, first: Option<&Value>) -> Option<Value> {
    let name = name_of(name)?;
    let mut all = lists(core);
    if all.len() >= MOST_LISTS {
        return None;
    }
    let id: String = (0..12).map(|_| char::from(b"abcdefghijklmnopqrstuvwxyz0123456789"[rand::random::<u8>() as usize % 36])).collect();
    let l = json!({ "id": id, "name": name, "items": first.map(|m| vec![slim(m)]).unwrap_or_default(), "at": now_ms() });
    all.insert(0, l.clone());
    put_lists(&core.db, &all).ok()?;
    Some(l)
}

/// A title on or off one list. Gives back whether it's on it now.
pub fn toggle(core: &Core, id: &str, m: &Value) -> Option<bool> {
    let title = m["id"].as_str()?.to_string();
    let mut on = false;
    let now = change(core, id, |l| {
        let mut items = titles(l);
        on = !items.iter().any(|x| x["id"] == title.as_str());
        items.retain(|x| x["id"] != title.as_str());
        if on {
            items.insert(0, slim(m));
        }
        l["items"] = json!(items);
        l["at"] = json!(now_ms());
    })?;
    tell(&now, on.then(|| vec![m.clone()]).unwrap_or_default(), if on { vec![] } else { vec![title] });
    Some(on)
}

/// Off My List means off every list of yours.
pub fn off_all(core: &Core, title: &str) {
    let mut all = lists(core);
    let mut hit = vec![];
    for l in all.iter_mut().filter(|l| has(l, title)) {
        let mut items = titles(l);
        items.retain(|x| x["id"] != title);
        l["items"] = json!(items);
        l["at"] = json!(now_ms());
        hit.push(l.clone());
    }
    if hit.is_empty() || put_lists(&core.db, &all).is_err() {
        return;
    }
    for l in &hit {
        tell(l, vec![], vec![title.to_string()]);
    }
}

pub fn rename(core: &Core, id: &str, name: &str) -> bool {
    let Some(n) = name_of(name) else { return false };
    let Some(l) = change(core, id, |l| l["name"] = json!(n)) else { return false };
    if shared(&l) && !l["by"].is_string() {
        crate::rt::spawn(async move {
            let core = crate::state::get().core.clone();
            let _ = publish(&core, &l).await;
        });
    }
    true
}

/// Delete a list of yours, or leave someone else's.
pub fn delete(core: &Core, id: &str) {
    let mut all = lists(core);
    let Some(i) = all.iter().position(|l| l["id"] == id) else { return };
    let l = all.remove(i);
    if put_lists(&core.db, &all).is_err() || !shared(&l) {
        return;
    }
    let (id, theirs) = (id.to_string(), l["by"].is_string());
    crate::rt::spawn(async move {
        let core = crate::state::get().core.clone();
        let _ = if theirs { ask(&core, "POST", &format!("/{id}/leave"), Some(json!({}))).await } else { ask(&core, "DELETE", &format!("/{id}"), None).await };
    });
}

// ------------------------------------------------------------------ public, and together

async fn ask(core: &Core, method: &str, path: &str, body: Option<Value>) -> AppResult<Value> {
    crate::crew::social(core, method, &format!("/v1/me/lists{path}"), body).await
}

/// what the server keeps of a title
fn bare(m: &Value) -> Value {
    json!({ "id": m["id"], "type": m["type"], "name": m["name"], "poster": m["poster"].as_str().unwrap_or("") })
}

async fn publish(core: &Core, l: &Value) -> AppResult<()> {
    let id = l["id"].as_str().unwrap_or_default();
    let items: Vec<Value> = titles(l).iter().map(bare).collect();
    ask(core, "PUT", &format!("/{id}"), Some(json!({ "name": l["name"], "items": items }))).await.map(|_| ())
}

/// A list others can see changed here: the server's copy follows.
fn tell(l: &Value, add: Vec<Value>, remove: Vec<String>) {
    if !shared(l) {
        return;
    }
    let l = l.clone();
    crate::rt::spawn(async move {
        let core = crate::state::get().core.clone();
        if together(&l) {
            // edited together: say what changed (not the whole list), and take back what the list is now
            let id = l["id"].as_str().unwrap_or_default().to_string();
            let body = json!({ "add": add.iter().map(bare).collect::<Vec<_>>(), "remove": remove });
            if let Ok(v) = ask(&core, "POST", &format!("/{id}/edit"), Some(body)).await {
                if from_server(&core, &v["list"], None) {
                    core.emit("library-changed", ());
                }
            }
        } else {
            let _ = publish(&core, &l).await;
        }
    });
}

/// Public (a link, and on your page) or only yours.
pub async fn set_public(core: &Core, id: &str, on: bool) -> AppResult<()> {
    let l = list(core, id).ok_or_else(|| AppError::msg("that list is gone"))?;
    if on {
        publish(core, &l).await?;
    } else {
        ask(core, "DELETE", &format!("/{id}"), None).await?;
    }
    change(core, id, |l| {
        l["isPublic"] = json!(on);
        if !on {
            // (nobody's on a list that isn't there)
            l["co"] = Value::Null;
        }
    });
    Ok(())
}

/// The link that lets someone onto one of your lists (it becomes public, and edited together).
pub async fn invite(core: &Core, id: &str) -> AppResult<String> {
    let l = list(core, id).ok_or_else(|| AppError::msg("that list is gone"))?;
    if l["by"].is_string() {
        return Err(AppError::msg("Only its owner can invite people."));
    }
    if !shared(&l) {
        set_public(core, id, true).await?;
    }
    let v = ask(core, "POST", &format!("/{id}/invite"), Some(json!({}))).await?;
    let code = v["code"].as_str().ok_or_else(|| AppError::msg("couldn't make the invitation"))?.to_string();
    change(core, id, |l| l["co"] = json!(true));
    Ok(format!("{}?join={code}", link(id)))
}
pub fn link(id: &str) -> String {
    format!("{}/list/{id}", crate::crew::CREW_URL.trim_end_matches('/'))
}

/// An invitation, opened: you're on the list now, and it's among your lists. Gives back its name.
pub async fn join(core: &Core, id: &str, code: &str) -> AppResult<String> {
    let v = ask(core, "POST", &format!("/{id}/join"), Some(json!({ "code": code }))).await?;
    // (your own list, opened from your own invitation: nothing to do)
    if v["mine"] != true {
        from_server(core, &v["list"], v["list"]["ownerName"].as_str());
    }
    Ok(v["list"]["name"].as_str().unwrap_or("the list").to_string())
}

/// A list edited together, as the server has it now. Says whether anything changed.
fn from_server(core: &Core, s: &Value, owner: Option<&str>) -> bool {
    let Some(id) = s["id"].as_str() else { return false };
    let mut all = lists(core);
    let theirs = titles(s);
    if let Some(l) = all.iter_mut().find(|l| l["id"] == id) {
        let ids = |a: &[Value]| a.iter().map(|x| x["id"].clone()).collect::<Vec<_>>();
        let mine = titles(l);
        if ids(&mine) == ids(&theirs) && (l["name"] == s["name"] || !l["by"].is_string()) {
            return false;
        }
        l["items"] = json!(dressed(theirs, &mine));
        if l["by"].is_string() {
            l["name"] = s["name"].clone();
        }
    } else {
        if all.len() >= MOST_LISTS {
            return false;
        }
        all.insert(0, json!({ "id": id, "name": s["name"], "items": theirs, "isPublic": true, "co": true, "by": owner.or(s["ownerName"].as_str()).unwrap_or("someone"), "at": now_ms() }));
    }
    put_lists(&core.db, &all).is_ok()
}

/// The lists edited together, brought up to date (and any you were invited into on another device).
pub async fn refresh_together(core: &Core) -> bool {
    let mut moved = false;
    for l in lists(core).iter().filter(|l| together(l)) {
        let id = l["id"].as_str().unwrap_or_default();
        if let Ok(v) = ask(core, "GET", &format!("/{id}"), None).await {
            moved |= from_server(core, &v["list"], None);
        }
    }
    if let Ok(v) = ask(core, "GET", "/co", None).await {
        for s in v["lists"].as_array().into_iter().flatten() {
            if s["id"].as_str().map_or(false, |id| list(core, id).is_none()) {
                moved |= from_server(core, s, None);
            }
        }
    }
    moved
}

/// titles that came bare, with the art this computer already had for them
fn dressed(new: Vec<Value>, had: &[Value]) -> Vec<Value> {
    new.into_iter()
        .map(|mut x| {
            if let Some(o) = had.iter().find(|o| o["id"] == x["id"]) {
                for k in ["poster", "background", "logo", "releaseInfo"] {
                    if x[k].as_str().unwrap_or("").is_empty() {
                        x[k] = o[k].clone();
                    }
                }
            }
            x
        })
        .collect()
}

// ------------------------------------------------------------------ clips

/// The moments you clipped, newest first.
pub fn clips(core: &Core) -> Vec<Value> {
    core.db.get("couch_clips").unwrap_or_default()
}
fn put_clips(db: &Db, mut all: Vec<Value>) {
    all.sort_by(|a, b| b["made"].as_f64().unwrap_or(0.).total_cmp(&a["made"].as_f64().unwrap_or(0.)));
    all.truncate(200);
    let _ = db.set("couch_clips", &all);
}
/// Keep a moment: `start` to `end`, in seconds. `code` is "S2 · E5" (none for a film).
pub fn keep_clip(core: &Core, meta: &Value, video_id: &str, code: Option<String>, episode: Option<String>, start: f64, end: f64) -> Value {
    let id = uuid();
    let mut c = json!({ "id": id, "meta": sent_title(meta), "videoId": video_id, "start": start, "end": end, "made": now_ms() as f64 / 1000. - APPLE });
    for (k, v) in [("code", code), ("episodeTitle", episode)] {
        if let Some(v) = v.filter(|v| !v.is_empty()) {
            c[k] = json!(v);
        }
    }
    let _one = HELD.lock();
    let mut all = clips(core);
    all.insert(0, c.clone());
    put_clips(&core.db, all);
    let mut b = book(&core.db);
    mark(&mut b, format!("clip:{id}"), false);
    keep(&core.db, &b);
    wake();
    c
}
pub fn drop_clip(core: &Core, id: &str) {
    let _one = HELD.lock();
    let mut all = clips(core);
    all.retain(|c| c["id"] != id);
    put_clips(&core.db, all);
    let mut b = book(&core.db);
    mark(&mut b, format!("clip:{id}"), true);
    keep(&core.db, &b);
    wake();
}
/// the page that plays it for whoever you send it to
pub fn clip_link(c: &Value) -> Option<String> {
    let (kind, vid) = (c["meta"]["type"].as_str()?, c["videoId"].as_str()?);
    let name = urlencoding::encode(c["meta"]["name"].as_str().unwrap_or("")).into_owned();
    Some(format!("{}/t/{kind}/{vid}?n={name}&at={}", crate::crew::CREW_URL.trim_end_matches('/'), c["start"].as_f64()?.floor() as i64))
}
fn uuid() -> String {
    let r: u128 = rand::random();
    let h = format!("{r:032X}");
    format!("{}-{}-4{}-A{}-{}", &h[..8], &h[8..12], &h[13..16], &h[17..20], &h[20..])
}

// ------------------------------------------------------------------ what you watched, and when

/// { title: { id, type, name, at, episodes?, minutes? } }, from here and your other devices
pub fn watched(core: &Core) -> BTreeMap<String, Value> {
    core.db.get("couch_hist").unwrap_or_default()
}
/// when that was, in ms
pub fn watched_at(w: &Value) -> i64 {
    ((w["at"].as_f64().unwrap_or(0.) + APPLE) * 1000.) as i64
}
/// Something played here (called as the player saves its spot).
pub fn note(core: &Core, meta: &Value, pos_ms: i64, duration_ms: i64) {
    if pos_ms < 120_000 {
        return;
    }
    let (Some(id), Some(name), Some(kind)) = (meta["id"].as_str(), meta["name"].as_str(), meta["type"].as_str().filter(|k| ["movie", "series"].contains(k))) else { return };
    let _one = HELD.lock();
    let mut all = watched(core);
    // (the player says this every few seconds: once a minute is plenty)
    if all.get(id).map_or(false, |w| (now_ms() - watched_at(w)).abs() < 60_000) {
        return;
    }
    let mut w = json!({ "id": id, "type": kind, "name": name, "at": now_ms() as f64 / 1000. - APPLE });
    if duration_ms > 0 {
        w["minutes"] = json!(duration_ms / 60_000);
    }
    all.insert(id.to_string(), w);
    let _ = core.db.set("couch_hist", &all);
    let mut b = book(&core.db);
    mark(&mut b, format!("hist:{id}"), false);
    keep(&core.db, &b);
}

// ------------------------------------------------------------------ to and from the server

/// a title, cut down to what a list needs (the server keeps no more than 16,000 characters a record)
fn sent_title(m: &Value) -> Value {
    let mut out = Map::new();
    for k in ["id", "type", "name", "poster", "releaseInfo"] {
        // (metahub has a poster for every IMDb id: both apps know where)
        if let Some(s) = m[k].as_str().filter(|s| !s.is_empty() && !s.contains("images.metahub.space")) {
            out.insert(k.into(), json!(s));
        }
    }
    Value::Object(out)
}
const ROOM: usize = 15_000;

fn record(db: &Db, id: &str) -> Option<Value> {
    let key = &id[5..];
    match &id[..5] {
        "list:" => {
            let l = all(db).into_iter().find(|l| l["id"] == key)?;
            let mut items: Vec<Value> = titles(&l).iter().filter(|m| ["movie", "series"].contains(&m["type"].as_str().unwrap_or(""))).map(sent_title).filter(|m| m["id"].is_string() && m["name"].is_string()).collect();
            let mut d = json!({ "kind": "list", "list": { "id": key, "name": l["name"], "items": [] } });
            for k in ["isPublic", "co", "by"] {
                if !l[k].is_null() {
                    d["list"][k] = l[k].clone();
                }
            }
            let len = |v: &[Value]| serde_json::to_string(v).map_or(0, |s| s.len());
            for k in ["releaseInfo", "poster"] {
                if len(&items) > ROOM {
                    items.iter_mut().filter_map(|m| m.as_object_mut()).for_each(|m| {
                        m.remove(k);
                    });
                }
            }
            while len(&items) > ROOM {
                items.pop();
            }
            d["list"]["items"] = json!(items);
            Some(d)
        }
        "clip:" => db.get::<Vec<Value>>("couch_clips").unwrap_or_default().into_iter().find(|c| c["id"] == key).map(|c| json!({ "kind": "clip", "clip": c })),
        "hist:" => db.get::<BTreeMap<String, Value>>("couch_hist").unwrap_or_default().remove(key).map(|w| json!({ "kind": "hist", "w": w })),
        _ => None,
    }
}

/// Signed in as someone else, or for the first time: everything here is new to them.
fn seed(db: &Db, b: &mut Book, who: &str) {
    if b.who == who {
        return;
    }
    b.who = who.to_string();
    b.unsent = b.stamps.keys().cloned().collect();
    for l in all(db).iter().filter_map(|l| l["id"].as_str()) {
        b.unsent.insert(format!("list:{l}"));
    }
}

/// What to send: (id, when it changed, the record).
pub fn outgoing(db: &Db, who: &str, most: usize) -> Vec<(String, i64, Value)> {
    let _one = HELD.lock();
    let mut b = book(db);
    seed(db, &mut b, who);
    let mut out = vec![];
    for id in b.unsent.clone() {
        if out.len() >= most {
            break;
        }
        let rec = if b.gone.contains(&id) { Some(json!({ "kind": &id[..4], "gone": true })) } else { record(db, &id) };
        let Some(rec) = rec else {
            b.unsent.remove(&id);
            continue;
        };
        let at = *b.stamps.entry(id.clone()).or_insert(OLD);
        out.push((id, at, rec));
    }
    keep(db, &b);
    out
}

pub fn sent(db: &Db, items: &[(String, i64, Value)]) {
    let _one = HELD.lock();
    let mut b = book(db);
    for (id, m, _) in items {
        // (changed again while it was on its way: it goes again)
        if b.stamps.get(id) == Some(m) {
            b.unsent.remove(id);
        }
    }
    keep(db, &b);
}

/// Records changed on your other devices. Gives back how many were news here.
pub fn take(db: &Db, who: &str, items: &[(String, i64, Value)]) -> usize {
    if items.is_empty() {
        return 0;
    }
    let _one = HELD.lock();
    let mut b = book(db);
    seed(db, &mut b, who);
    let (mut lists, mut clips) = (all(db), db.get::<Vec<Value>>("couch_clips").unwrap_or_default());
    let mut hist: BTreeMap<String, Value> = db.get("couch_hist").unwrap_or_default();
    let mut n = 0;
    for (id, m, d) in items {
        if id.len() < 6 || b.stamps.get(id).map_or(false, |mine| mine >= m) {
            continue;
        }
        let (key, gone) = (&id[5..], d["gone"] == true);
        match &id[..5] {
            "list:" if gone => lists.retain(|l| l["id"] != key),
            "list:" => {
                let l = &d["list"];
                if l["id"] != key || !l["name"].is_string() {
                    continue;
                }
                let had = lists.iter().find(|x| x["id"] == key).map(titles).unwrap_or_default();
                let mut items = dressed(titles(l), &had);
                // (a long list travels cut short: what was past the cut here stays)
                if items.len() >= 100 && had.len() > items.len() {
                    let extra: Vec<Value> = had[items.len()..].iter().filter(|x| !items.iter().any(|y| y["id"] == x["id"])).cloned().collect();
                    items.extend(extra);
                }
                let new = json!({ "id": key, "name": l["name"], "items": items, "isPublic": l["isPublic"], "co": l["co"], "by": l["by"], "at": m });
                match lists.iter().position(|x| x["id"] == key) {
                    Some(i) => lists[i] = new,
                    None if lists.len() < MOST_LISTS => lists.push(new),
                    None => continue,
                }
            }
            "clip:" => {
                clips.retain(|c| c["id"] != key);
                if !gone {
                    if d["clip"]["id"] != key || !d["clip"]["meta"]["id"].is_string() {
                        continue;
                    }
                    clips.push(d["clip"].clone());
                }
            }
            "hist:" => {
                let w = &d["w"];
                if w["id"] != key || hist.get(key).map_or(false, |x| watched_at(x) >= watched_at(w)) {
                    continue;
                }
                hist.insert(key.to_string(), w.clone());
            }
            _ => continue,
        }
        b.stamps.insert(id.clone(), *m);
        b.unsent.remove(id);
        if gone {
            b.gone.insert(id.clone());
        } else {
            b.gone.remove(id);
        }
        n += 1;
    }
    if n > 0 {
        let _ = db.set("couch_lists", &lists);
        put_clips(db, clips);
        let _ = db.set("couch_hist", &hist);
    }
    keep(db, &b);
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db(name: &str) -> Db {
        let d = std::env::temp_dir().join(format!("couch-extras-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Db::open(&d.join("couch.db")).unwrap()
    }
    fn film(id: &str) -> Value {
        json!({ "id": id, "type": "movie", "name": format!("Film {id}"), "poster": "https://image.tmdb.org/t/p/w500/x.jpg", "background": "https://b", "logo": Value::Null })
    }
    /// everything `a` has to say, said to `b`
    fn carry(a: &Db, b: &Db) -> usize {
        let out = outgoing(a, "me", 100);
        sent(a, &out);
        take(b, "me", &out)
    }

    #[test]
    fn a_list_goes_across_and_comes_back() {
        let (pc, phone) = (db("a"), db("b"));
        // (made before any of this existed)
        pc.set("couch_lists", &json!([{ "id": "abcdefgh", "name": "Rainy", "items": [film("tt1"), film("tt2")], "at": 1 }])).unwrap();
        assert_eq!(carry(&pc, &phone), 1);
        assert_eq!(all(&phone)[0]["name"], "Rainy");
        assert_eq!(titles(&all(&phone)[0]).len(), 2);
        assert_eq!(carry(&pc, &phone), 0, "said once");
        // changed there: here too, with the art this computer had
        let mut l = all(&phone);
        l[0]["name"] = json!("Rainy days");
        l[0]["items"].as_array_mut().unwrap().remove(1);
        put_lists(&phone, &l).unwrap();
        assert_eq!(carry(&phone, &pc), 1);
        assert_eq!(all(&pc)[0]["name"], "Rainy days");
        assert_eq!(titles(&all(&pc)[0]).len(), 1);
        assert_eq!(all(&pc)[0]["items"][0]["background"], "https://b");
        assert_eq!(carry(&pc, &phone), 0, "it doesn't bounce back");
        // deleted here: gone there, and it stays gone
        put_lists(&pc, &[]).unwrap();
        assert_eq!(carry(&pc, &phone), 1);
        assert!(all(&phone).is_empty());
        assert_eq!(carry(&phone, &pc), 0);
    }

    #[test]
    fn the_newer_edit_wins() {
        let (a, b) = (db("c"), db("d"));
        put_lists(&a, &[json!({ "id": "abcdefgh", "name": "one", "items": [] })]).unwrap();
        carry(&a, &b);
        let late = outgoing(&a, "me", 10);
        assert!(late.is_empty());
        put_lists(&a, &[json!({ "id": "abcdefgh", "name": "older", "items": [] })]).unwrap();
        let older = outgoing(&a, "me", 10);
        std::thread::sleep(std::time::Duration::from_millis(3));
        put_lists(&b, &[json!({ "id": "abcdefgh", "name": "newer", "items": [] })]).unwrap();
        assert_eq!(take(&b, "me", &older), 0);
        assert_eq!(all(&b)[0]["name"], "newer");
    }

    #[test]
    fn a_long_list_fits_and_keeps_its_tail() {
        let (a, b) = (db("e"), db("f"));
        let items: Vec<Value> = (0..260).map(|i| film(&format!("tt{i:07}"))).collect();
        put_lists(&a, &[json!({ "id": "abcdefgh", "name": "long", "items": items })]).unwrap();
        let out = outgoing(&a, "me", 10);
        assert!(serde_json::to_string(&out[0].2).unwrap().len() < 16_000);
        let n = out[0].2["list"]["items"].as_array().unwrap().len();
        assert!(n > 150, "{n}");
        sent(&a, &out);
        take(&b, "me", &out);
        let mut l = all(&b);
        l[0]["name"] = json!("longer");
        put_lists(&b, &l).unwrap();
        carry(&b, &a);
        assert_eq!(all(&a)[0]["name"], "longer");
        assert_eq!(titles(&all(&a)[0]).len(), 260);
    }

    #[test]
    fn someone_else_signing_in_starts_over() {
        let a = db("g");
        put_lists(&a, &[json!({ "id": "abcdefgh", "name": "one", "items": [] })]).unwrap();
        sent(&a, &outgoing(&a, "me", 10));
        assert!(outgoing(&a, "me", 10).is_empty());
        assert_eq!(outgoing(&a, "her", 10).len(), 1);
    }

    /// what the iPhone's JSON looks like, and what it must be able to read
    #[test]
    fn speaks_the_iphones_shape() {
        let a = db("h");
        let got = vec![
            ("list:0F8C1D3A-1111-4222-8333-444455556666".to_string(), 5, json!({ "kind": "list", "list": { "id": "0F8C1D3A-1111-4222-8333-444455556666", "name": "With Alia", "items": [{ "id": "tt0245429", "type": "movie", "name": "Spirited Away" }], "isPublic": true, "co": true } })),
            ("clip:C1".to_string(), 6, json!({ "kind": "clip", "clip": { "id": "C1", "meta": { "id": "tt1", "type": "series", "name": "Dark" }, "videoId": "tt1:1:2", "code": "S1 · E2", "start": 61.5, "end": 80.0, "made": 788_000_000.5 } })),
            ("hist:tt2".to_string(), 7, json!({ "kind": "hist", "w": { "id": "tt2", "type": "movie", "name": "Drive", "at": 788_000_000.0, "minutes": 100 } })),
        ];
        assert_eq!(take(&a, "me", &got), 3);
        assert!(together(&all(&a)[0]) && shared(&all(&a)[0]));
        let h: BTreeMap<String, Value> = a.get("couch_hist").unwrap();
        assert_eq!(watched_at(&h["tt2"]) / 1000, 788_000_000 + 978_307_200);
        let d = record(&a, "list:0F8C1D3A-1111-4222-8333-444455556666").unwrap();
        // (no nulls: every field the iPhone reads is there or absent)
        assert_eq!(d["list"]["items"][0], json!({ "id": "tt0245429", "type": "movie", "name": "Spirited Away" }));
        assert!(d["list"].get("by").is_none());
        let c = a.get::<Vec<Value>>("couch_clips").unwrap();
        assert!(clip_link(&c[0]).unwrap().ends_with("/t/series/tt1:1:2?n=Dark&at=61"));
        let u = uuid();
        assert_eq!((u.len(), u.matches('-').count()), (36, 4));
    }
}
