//! Every picture couch shows, and how long it's kept. GPUI keeps each one it has ever drawn, whole and
//! unpacked, until the app closes: an evening of browsing took gigabytes. Here only so much stays; what
//! hasn't been on screen for longest goes first, and comes straight back from the disk if it's needed.
use gpui::{prelude::*, App, Entity, Global, ImageCache, ImageCacheError, ImageCacheItem, ImageSource, Img, RenderImage, Resource, Window};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// how much of them stays, unpacked (a 4K backdrop is 33 MB, a poster half of one). The graphics card
/// keeps as much again
const ROOM: usize = 240 << 20;
/// one that didn't come is asked for again after this
const AGAIN: Duration = Duration::from_secs(25);

struct Kept {
    item: ImageCacheItem,
    /// the frame it was last on
    seen: u64,
    /// unpacked size, once it's here
    size: usize,
    asked: Instant,
    /// couch's own drawings (paper, tickets): they stay
    own: bool,
}

pub struct Pictures {
    all: HashMap<Resource, Kept>,
    frame: u64,
}
struct Handle(Entity<Pictures>);
impl Global for Handle {}
thread_local! {
    static HERE: RefCell<Option<Entity<Pictures>>> = const { RefCell::new(None) };
}

pub fn init(cx: &mut App) {
    let e = cx.new(|_| Pictures { all: HashMap::new(), frame: 0 });
    HERE.with(|h| *h.borrow_mut() = Some(e.clone()));
    cx.set_global(Handle(e));
}

/// `gpui::img`, with couch's keeping of it.
pub fn img(source: impl Into<ImageSource>) -> Img {
    let i = gpui::img(source);
    HERE.with(|h| match &*h.borrow() {
        Some(e) => i.image_cache(e),
        None => i,
    })
}

/// Is this picture here, ready to draw? (None: on its way, and the page is drawn again when it comes.
/// false: it isn't coming.)
pub fn ready(r: &Resource, window: &mut Window, cx: &mut App) -> Option<bool> {
    let e = cx.global::<Handle>().0.clone();
    e.update(cx, |p, cx| p.load(r, window, cx)).map(|r| r.is_ok())
}

impl ImageCache for Pictures {
    fn load(&mut self, r: &Resource, window: &mut Window, cx: &mut App) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        let frame = self.frame;
        let k = match self.all.get_mut(r) {
            Some(k) => k,
            None => self.all.entry(r.clone()).or_insert_with(|| Kept { item: ImageCacheItem::new(r, cx), seen: frame, size: 0, asked: Instant::now(), own: matches!(r, Resource::Embedded(_)) }),
        };
        k.seen = frame;
        k.item.use_image(window)
    }
}

/// what goes, longest unseen first, so that what's left fits (never one that was on the last two frames)
fn going<K: Clone>(all: impl Iterator<Item = (K, u64, usize)>, frame: u64, room: usize) -> Vec<K> {
    let mut l: Vec<_> = all.collect();
    let mut have: usize = l.iter().map(|x| x.2).sum();
    if have <= room {
        return vec![];
    }
    l.sort_by_key(|x| x.1);
    let mut out = vec![];
    for (k, seen, size) in l {
        // (down to nine tenths, so it isn't one at a time on every frame)
        if have <= room / 10 * 9 || seen + 2 > frame {
            break;
        }
        if size > 0 {
            have -= size;
            out.push(k);
        }
    }
    out
}

/// At the start of each frame, before anything's asked for.
pub fn frame(window: &mut Window, cx: &mut App) {
    let Some(e) = HERE.with(|h| h.borrow().clone()) else { return };
    let gone = e.update(cx, |p, _| {
        p.frame += 1;
        if p.frame % 8 != 0 {
            return vec![];
        }
        let mut lost = vec![];
        for (r, k) in p.all.iter_mut() {
            if k.size == 0 {
                match k.item.get() {
                    Some(Ok(im)) => k.size = (0..im.frame_count()).filter_map(|f| im.as_bytes(f)).map(|b| b.len()).sum::<usize>().max(1),
                    Some(Err(_)) if k.asked.elapsed() > AGAIN => lost.push(r.clone()),
                    _ => {}
                }
            }
        }
        for r in lost {
            p.all.remove(&r);
        }
        // (the test copy can be told otherwise, to see what it saves)
        let room = if crate::trial::ON { std::env::var("COUCH_PICTURES_MB").ok().and_then(|v| v.parse::<usize>().ok()).map_or(ROOM, |m| m << 20) } else { ROOM };
        let out = going(p.all.iter().filter(|(_, k)| !k.own).map(|(r, k)| (r.clone(), k.seen, k.size)), p.frame, room);
        let n = out.len();
        let gone: Vec<_> = out.into_iter().filter_map(|r| p.all.remove(&r)?.item.get()?.ok()).collect();
        if n > 0 {
            log::debug!("pictures: {n} put away, {} kept", p.all.len());
        }
        gone
    });
    for im in gone {
        cx.drop_image(im, Some(window));
    }
}

/// (how many, how many MB): for the looking-at runs
pub fn count(cx: &App) -> (usize, usize) {
    let p = cx.global::<Handle>().0.read(cx);
    (p.all.len(), p.all.values().map(|k| k.size).sum::<usize>() >> 20)
}

#[cfg(test)]
mod tests {
    use super::going;
    #[test]
    fn the_longest_unseen_go_first_and_never_whats_on_screen() {
        // (name, last frame it was on, size)
        let l = [("a", 5, 40), ("b", 1, 40), ("c", 99, 40), ("d", 3, 40), ("e", 100, 40)];
        assert!(going(l.iter().copied(), 100, 200).is_empty());
        assert_eq!(going(l.iter().copied(), 100, 150), ["b", "d"]);
        // more on screen than there's room for: it all stays
        assert_eq!(going(l.iter().copied(), 100, 10), ["b", "d", "a"]);
        assert!(going([("x", 100, 900)].into_iter(), 100, 10).is_empty());
    }
}
