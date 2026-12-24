//! Rows and collections couch keeps itself: the ones with a point of view ("The Plan Was Perfect"),
//! Holidays and Anime. The same lists as the iPhone app, with the titles' ids already in them.
use crate::api::Meta;
use serde_json::Value;

pub struct Mood {
    pub title: String,
    pub icon: String,
    pub tint: u32,
    pub items: Vec<Meta>,
}
pub struct Set {
    pub key: String,
    pub name: String,
    pub chip: String,
    pub words: String,
    pub rows: Vec<(String, Vec<Meta>)>,
}

static ALL: std::sync::LazyLock<(Vec<Mood>, Vec<Set>)> = std::sync::LazyLock::new(|| {
    let v: Value = serde_json::from_str(include_str!("../assets/shelves.json")).unwrap_or_default();
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    let items = |v: &Value| -> Vec<Meta> {
        v.as_array()
            .into_iter()
            .flatten()
            .map(|i| {
                let id = s(&i[0]);
                let hub = |w: &str| Some(format!("https://images.metahub.space/{w}/{id}/img"));
                Meta { poster: hub("poster/medium"), background: hub("background/medium"), logo: hub("logo/medium"), kind: s(&i[1]), name: s(&i[2]), release_info: Some(i[3].clone()), id, ..Default::default() }
            })
            .collect()
    };
    let moods = v["mood"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|m| Mood { title: s(&m["title"]), icon: s(&m["icon"]), tint: u32::from_str_radix(m["tint"].as_str().unwrap_or("ffffff"), 16).unwrap_or(0xffffff), items: items(&m["items"]) })
        .collect();
    let sets = v["sets"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| Set {
            key: s(&c["key"]),
            name: s(&c["name"]),
            chip: s(&c["chip"]),
            words: s(&c["words"]),
            rows: c["rows"].as_array().into_iter().flatten().map(|r| (s(&r["title"]), items(&r["items"]))).collect(),
        })
        .collect();
    (moods, sets)
});

/// Three a day (a different three tomorrow): the same three as on the phone.
pub fn today() -> Vec<&'static Mood> {
    let all = &ALL.0;
    if all.is_empty() {
        return vec![];
    }
    let day = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() as usize / 86400;
    (0..3).map(|i| &all[(day + i * 2) % all.len()]).collect()
}

/// The collections to offer right now (Holidays only from November to January).
pub fn sets() -> Vec<&'static Set> {
    let month: u32 = couch::integrations::tmdb::today_str().get(5..7).and_then(|m| m.parse().ok()).unwrap_or(1);
    ALL.1.iter().filter(|s| s.key != "holiday" || matches!(month, 11 | 12 | 1)).collect()
}
pub fn set(key: &str) -> Option<&'static Set> {
    ALL.1.iter().find(|s| s.key == key)
}
