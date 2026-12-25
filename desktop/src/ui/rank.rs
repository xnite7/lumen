//! Who has couch Pro (a gold star) and who holds the endless crown (a purple one), by a name or on a picture:
//! the same two marks as on the iPhone. The server says who, for the people you've added.
use gpui::{div, prelude::*, px, Div};
use crate::ui::img;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashSet;

thread_local! {
    static PRO: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static CHAMP: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// What `/v1/people` said (nothing, when it couldn't be asked: what's known stays).
pub fn learn(v: &Value) {
    if !v["people"].is_array() {
        return;
    }
    if let Some(p) = v["pro"].as_array() {
        PRO.with(|c| *c.borrow_mut() = p.iter().filter_map(|x| x.as_str().map(String::from)).collect());
    }
    CHAMP.with(|c| *c.borrow_mut() = v["champion"].as_str().map(String::from));
}

pub fn pro(id: &str) -> bool {
    PRO.with(|c| c.borrow().contains(id))
}

pub fn champ(id: &str) -> bool {
    CHAMP.with(|c| c.borrow().as_deref() == Some(id))
}

/// The marks, `size` across (their glow reaches past that, and takes no room of its own).
fn mark(which: &'static str, size: f32) -> Div {
    let all = size * 40. / 25.;
    let over = (all - size) / 2.;
    div().relative().flex_none().size(px(size)).child(img(which).absolute().left(px(-over)).top(px(-over)).size(px(all)))
}
pub fn star(size: f32) -> Div {
    mark("stars/pro.svg", size)
}
pub fn crown(size: f32) -> Div {
    mark("stars/champ.svg", size)
}
