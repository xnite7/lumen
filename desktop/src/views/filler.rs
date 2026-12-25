//! Filler: which episodes of a long anime aren't from the manga, said on their cards, and a switch
//! that steps over them (Continue and the next episode go to the next one that matters).
//! From couch's server (`/fillers`), from the open list by SkipTheFiller.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use crate::api;

#[derive(Default, Clone)]
struct List {
    filler: HashSet<(i64, i64)>,
    part: HashSet<(i64, i64)>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Is {
    Filler,
    Part,
}

thread_local! {
    static KNOWN: RefCell<HashMap<String, List>> = Default::default();
    static SKIP: RefCell<Option<HashSet<String>>> = const { RefCell::new(None) };
}
const KEY: &str = "gpui_skip_filler";

/// "1:29,66 3:14,18-23" → (1,29) (1,66) (3,14) (3,18)…
fn read(s: &str) -> HashSet<(i64, i64)> {
    let mut out = HashSet::new();
    for part in s.split_whitespace() {
        let Some((season, eps)) = part.split_once(':') else { continue };
        let Ok(season) = season.parse::<i64>() else { continue };
        for r in eps.split(',') {
            let (a, b) = r.split_once('-').unwrap_or((r, r));
            if let (Ok(a), Ok(b)) = (a.parse::<i64>(), b.parse::<i64>()) {
                out.extend((a..=b.min(a + 2000)).map(|e| (season, e)));
            }
        }
    }
    out
}

/// Ask once per show; `done` when there's something to show.
pub fn ask(id: &str, cx: &mut gpui::App, done: impl FnOnce(&mut gpui::App) + 'static) {
    if !id.starts_with("tt") || KNOWN.with(|k| k.borrow().contains_key(id)) {
        return;
    }
    let id = id.to_string();
    cx.spawn(async move |cx| {
        let r = api::call::<Value>("crew_social", json!({ "method": "GET", "path": format!("/fillers?id={id}"), "body": Value::Null })).await;
        let Ok(r) = r else { return };
        let l = List { filler: read(r["filler"].as_str().unwrap_or("")), part: read(r["part"].as_str().unwrap_or("")) };
        let any = !l.filler.is_empty() || !l.part.is_empty();
        KNOWN.with(|k| k.borrow_mut().insert(id, l));
        if any {
            cx.update(done);
        }
    })
    .detach();
}

/// Has this show got any to skip?
pub fn any(id: &str) -> bool {
    KNOWN.with(|k| k.borrow().get(id).is_some_and(|l| !l.filler.is_empty()))
}
/// how many there are in one season
pub fn count(id: &str, season: i64) -> usize {
    KNOWN.with(|k| k.borrow().get(id).map_or(0, |l| l.filler.iter().filter(|e| e.0 == season).count()))
}

pub fn of(id: &str, v: &Value) -> Option<Is> {
    let e = (v["season"].as_i64()?, v["episode"].as_i64().or(v["number"].as_i64())?);
    KNOWN.with(|k| {
        let k = k.borrow();
        let l = k.get(id)?;
        if l.filler.contains(&e) { Some(Is::Filler) } else { l.part.contains(&e).then_some(Is::Part) }
    })
}

fn skips<R>(f: impl FnOnce(&mut HashSet<String>) -> R) -> R {
    SKIP.with(|s| f(s.borrow_mut().get_or_insert_with(|| couch::state::get().core.db.get::<HashSet<String>>(KEY).unwrap_or_default())))
}
/// stepping over them in this show?
pub fn skipping(id: &str) -> bool {
    any(id) && skips(|s| s.contains(id))
}
pub fn set_skip(id: &str, on: bool) {
    skips(|s| {
        if on { s.insert(id.into()) } else { s.remove(id) };
        let _ = couch::state::get().core.db.set(KEY, s);
    })
}
/// this one's passed over
pub fn passed(id: &str, v: &Value) -> bool {
    of(id, v) == Some(Is::Filler) && skipping(id)
}

#[cfg(test)]
mod tests {
    #[test]
    fn ranges_read() {
        let s = super::read("1:29,66 3:14,18-20 x 4:");
        assert_eq!(s.len(), 6);
        assert!(s.contains(&(1, 29)) && s.contains(&(3, 19)) && !s.contains(&(3, 21)));
        assert!(super::read("").is_empty());
    }
}
