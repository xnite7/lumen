//! "Stay for the credits": whether a film has a scene during or after them (TMDB's keywords say so).
//! On its page, and once in the player as the credits start.
use serde_json::Value;

/// What to say about a title's credits, from its keywords.
pub fn stay(ex: &Value) -> Option<&'static str> {
    let has = |w: &str| ex["keywords"].as_array().into_iter().flatten().any(|k| k.as_str().or(k["name"].as_str()).is_some_and(|k| k.eq_ignore_ascii_case(w)));
    match (has("duringcreditsstinger"), has("aftercreditsstinger")) {
        (true, true) => Some("There's a scene during the credits, and one after them"),
        (false, true) => Some("There's a scene after the credits"),
        (true, false) => Some("There's a scene during the credits"),
        _ => None,
    }
}

/// a keyword that's a tag for this, not something to show
pub fn tag(k: &str) -> bool {
    k.to_lowercase().ends_with("creditsstinger")
}

#[test]
fn says_when_to_stay() {
    let k = |l: &[&str]| serde_json::json!({ "keywords": l });
    assert_eq!(stay(&k(&["superhero", "aftercreditsstinger"])), Some("There's a scene after the credits"));
    assert!(stay(&k(&["superhero", "aftercreditsstinger", "duringcreditsstinger"])).unwrap().contains("one after"));
    assert_eq!(stay(&k(&["superhero"])), None);
    assert_eq!(stay(&Value::Null), None);
    assert!(tag("duringcreditsstinger") && !tag("credits"));
}
