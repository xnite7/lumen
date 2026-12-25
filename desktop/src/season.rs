//! Christmas in couch: the gift that opens as it starts (a bauble's pulled out of it), a little snow at the top of Home, and the icon in its
//! Santa hat. It comes and goes by the computer's own calendar (the iPhone's side is `Services/Season.swift`:
//! keep the days the same).
use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Instant;

use gpui::{canvas, div, img, point, prelude::*, px, size, AnyElement, Bounds, ObjectFit, Pixels, RenderImage, Window};

use crate::theme;

/// 15 December to 2 January.
pub fn christmas() -> bool {
    use chrono::Datelike;
    if crate::trial::ON {
        match std::env::var("COUCH_SEASON").as_deref() {
            Ok("christmas") => return true,
            Ok("none") => return false,
            _ => {}
        }
    }
    let d = chrono::Local::now();
    during(d.month(), d.day())
}
fn during(month: u32, day: u32) -> bool {
    (month == 12 && day >= 15) || (month == 1 && day <= 2)
}

#[cfg(test)]
#[test]
fn christmas_comes_and_goes() {
    assert!(!during(12, 14) && during(12, 15) && during(12, 25) && during(12, 31) && during(1, 1) && during(1, 2) && !during(1, 3) && !during(7, 25));
}

// ------------------------------------------------------------------ the icon

/// The icon for the day, on the window and the taskbar (Windows) or in the Dock (a Mac), from the moment couch is
/// opened. What's on the desktop and in the Start menu can't change by itself: a build made at Christmas has the
/// Christmas one (`scripts/dress.sh`), and the next build after it hasn't.
#[cfg(target_os = "windows")]
pub fn dress(hwnd: isize) {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, LoadImageW, PostMessageW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, SM_CXICON, SM_CXSMICON, WM_SETICON};
    let which = if christmas() { 2usize } else { 3 };
    unsafe {
        let Ok(me) = GetModuleHandleW(None) else { return };
        for (slot, wide) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
            let s = GetSystemMetrics(wide);
            if let Ok(i) = LoadImageW(Some(me.into()), windows::core::PCWSTR(which as *const u16), IMAGE_ICON, s, s, LR_DEFAULTCOLOR) {
                let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_SETICON, WPARAM(slot as usize), LPARAM(i.0 as isize));
            }
        }
    }
}
#[cfg(target_os = "macos")]
pub fn dress(_: isize) {
    let b = crate::assets::bytes(if christmas() { "brand/dock-christmas.png" } else { "brand/dock.png" });
    couch::macsys::dock_icon(b.unwrap_or_default());
}

// ------------------------------------------------------------------ the gift

thread_local! {
    /// where couch's mark sits in the bar, for the bauble to land on
    static MARK: Cell<Option<Bounds<Pixels>>> = const { Cell::new(None) };
    static FLYING: Cell<bool> = const { Cell::new(false) };
}
pub fn mark_is_at(b: Bounds<Pixels>) {
    MARK.with(|m| m.set(Some(b)));
}
/// the bar's own mark waits while the other one is on its way
pub fn flying() -> bool {
    FLYING.with(|f| f.get())
}

/// The film (drawn by scripts/gift): in it the bauble is out of the box and hangs still from `UP`, and it's gone from the
/// film at `LET_GO`, where the app's own takes over at the same spot. By `DARK` the box has faded away.
const UP: f32 = 142. / 60.;
const LET_GO: f32 = 145. / 60.;
const DARK: f32 = 172. / 60.;
const FLIGHT: f32 = 0.84;
/// where the bauble is in the film's last frame with it, and where couch is printed on it: shares of the picture
/// (left, top, width, height)
type Spot = (f32, f32, f32, f32);
const AT: (Spot, Spot) = include!("../assets/brand/gift-at.txt");
/// and where its lines are in the bar's mark
const IN_MARK: (f32, f32, f32, f32) = (39. / 281., 11. / 160., 216. / 281., 142. / 160.);

struct Shot {
    until: f32,
    pic: Arc<RenderImage>,
}

/// the bauble by itself, as big as it starts and twice smaller, and the bar's own mark: unpacked before the film begins, so
/// it's there the very moment the film lets go of it
struct Bauble {
    sizes: [Arc<RenderImage>; 3],
    mark: Arc<RenderImage>,
}
impl Bauble {
    fn unpacked() -> Option<Self> {
        let one = |f: &str| {
            let mut i = image::load_from_memory(&crate::assets::bytes(f)?).ok()?.to_rgba8();
            for p in i.chunks_exact_mut(4) {
                p.swap(0, 2);
            }
            Some(Arc::new(RenderImage::new(vec![image::Frame::new(i)])))
        };
        Some(Self { sizes: [one("brand/gift-bauble.png")?, one("brand/gift-bauble-2.png")?, one("brand/gift-bauble-3.png")?], mark: one("brand/nav-mark.png")? })
    }
}

/// The gift, while it opens. Its pictures are unpacked a few ahead and let go once shown.
pub struct Gift {
    bauble: Arc<std::sync::OnceLock<Bauble>>,
    rx: Receiver<Shot>,
    next: VecDeque<Shot>,
    on: Option<Shot>,
    all: bool,
    asked: Instant,
    /// how far into it we are, and when that was (None: not begun)
    at: Option<(f32, Instant)>,
}

impl Gift {
    pub fn wrapped() -> Self {
        let (tx, rx) = sync_channel(14);
        let bauble: Arc<std::sync::OnceLock<Bauble>> = Default::default();
        let out = bauble.clone();
        std::thread::spawn(move || {
            let Some(c) = Bauble::unpacked() else { return };
            let _ = out.set(c);
            use image::AnimationDecoder;
            let Some(b) = crate::assets::bytes("brand/gift.webp") else { return };
            let Ok(d) = image::codecs::webp::WebPDecoder::new(std::io::Cursor::new(b)) else { return };
            let mut until = 0.;
            for mut f in d.into_frames().flatten() {
                let (n, by) = f.delay().numer_denom_ms();
                until += n as f32 / by.max(1) as f32 / 1000.;
                for p in f.buffer_mut().chunks_exact_mut(4) {
                    p.swap(0, 2);
                }
                if tx.send(Shot { until, pic: Arc::new(RenderImage::new(vec![f])) }).is_err() {
                    return;
                }
            }
        });
        FLYING.with(|f| f.set(true));
        Self { bauble, rx, next: Default::default(), on: None, all: false, asked: Instant::now(), at: None }
    }

    /// Home may be drawn under it now (its first draw is heavy: not while the lid's coming off).
    pub fn lets_through(&self) -> bool {
        self.at.is_some_and(|a| a.0 > LET_GO)
    }

    /// This moment of it (None: it's over).
    pub fn view(&mut self, window: &mut Window, sound: impl FnOnce()) -> Option<AnyElement> {
        while self.next.len() < 14 && !self.all {
            match self.rx.try_recv() {
                Ok(s) => self.next.push_back(s),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.all = true,
            }
        }
        if self.at.is_none() {
            if self.next.len() >= 10 {
                self.at = Some((0., Instant::now()));
                sound();
            } else if self.all || self.asked.elapsed().as_secs() > 5 {
                FLYING.with(|f| f.set(false));
                return None;
            }
        }
        window.request_animation_frame();
        // (a computer that can't unpack it in time gets it slower, never the bauble over a box that's still shut)
        let ready = if self.all { f32::MAX } else { self.next.back().or(self.on.as_ref()).map_or(0., |s| s.until) };
        let t = match &mut self.at {
            Some((t, was)) => {
                *t = (*t + was.elapsed().as_secs_f32().min(0.1)).min(ready.max(*t));
                *was = Instant::now();
                *t
            }
            None => 0.,
        };
        while self.on.as_ref().map_or(true, |s| s.until <= t) {
            // (behind: the newest that's due, never a queue of late ones)
            let Some(s) = self.next.pop_front() else { break };
            if let Some(old) = self.on.replace(s) {
                let _ = window.drop_image(old.pic);
            }
        }
        let away = sm(DARK - 0.06, DARK + 0.42, t);
        // (landed: the bar's own is back a moment before this one goes, or there'd be neither for a blink)
        if t > LET_GO + FLIGHT {
            FLYING.with(|f| f.set(false));
        }
        if t > (LET_GO + FLIGHT).max(DARK + 0.42) + 0.12 {
            let c = self.bauble.get();
            for p in self.on.take().into_iter().chain(self.next.drain(..)).map(|s| s.pic).chain(c.into_iter().flat_map(|c| c.sizes.iter().chain([&c.mark])).cloned()) {
                let _ = window.drop_image(p);
            }
            FLYING.with(|f| f.set(false));
            return None;
        }
        let v = window.viewport_size();
        let (w, h) = (f32::from(v.width), f32::from(v.height));
        let s = (w * 0.9).min(h * 0.88).clamp(340., 900.);
        let (x, y) = ((w - s) / 2., (h - s) / 2.);
        let film = self.on.as_ref().filter(|_| t < DARK - 0.02).map(|f| img(gpui::ImageSource::Render(f.pic.clone())).absolute().left(px(x)).top(px(y)).size(px(s)).object_fit(ObjectFit::Fill));
        // the bauble, from the air over the box to the corner: up first, then across. Where couch is printed on it goes
        // exactly onto the bar's mark, and the glass clears away from round it as it gets there
        let bauble = self.bauble.get().filter(|_| t >= UP).map(|c| {
            let u = ((t - LET_GO) / FLIGHT).clamp(0., 1.);
            let (whole, print) = AT;
            let from = (x + print.0 * s, y + print.1 * s, print.2 * s, print.3 * s);
            let to = MARK.with(|m| m.get()).map(|b| {
                let (bx, by, bw, bh) = (f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height));
                (bx + IN_MARK.0 * bw, by + IN_MARK.1 * bh, IN_MARK.2 * bw, IN_MARK.3 * bh)
            });
            let ease = |u: f32| u * u * u * (u * (u * 6. - 15.) + 10.);
            let (ex, ey) = (ease(u.powf(1.18)), ease(u.powf(0.98)));
            let to_ = to.unwrap_or((from.0, from.1 - 10., from.2, from.3));
            let l = |a: f32, b: f32, e: f32| a + (b - a) * e;
            // (the print's box, then the whole bauble's round it, at the same scale)
            let (pw, ph) = (l(from.2, to_.2, ex), l(from.3, to_.3, ex));
            let (cx, cy) = (l(from.0 + from.2 / 2., to_.0 + to_.2 / 2., ex), l(from.1 + from.3 / 2., to_.1 + to_.3 / 2., ey));
            let k = pw / print.2;
            let (gw, gh) = (whole.2 * k, whole.3 * k);
            let (gx, gy) = (cx + (whole.0 - print.0 - print.2 / 2.) * k, cy + (whole.1 - print.1 - print.3 / 2.) * k);
            let (own, glass) = if to.is_some() { (sm(0.55, 0.88, u), 1. - sm(0.66, 0.98, u)) } else { (0., 1. - sm(0.35, 0.95, u)) };
            let real = gw * window.scale_factor();
            let pic = &c.sizes[if real > 260. { 0 } else if real > 120. { 1 } else { 2 }];
            let show = |p: &Arc<RenderImage>| img(gpui::ImageSource::Render(p.clone()));
            div().absolute().inset_0().child(show(pic).absolute().left(px(gx)).top(px(gy)).w(px(gw)).h(px(gh)).object_fit(ObjectFit::Fill).opacity(glass)).children(to.map(|_| {
                let (mw, mh) = (pw / IN_MARK.2, ph / IN_MARK.3);
                show(&c.mark).absolute().left(px(cx - pw / 2. - IN_MARK.0 * mw)).top(px(cy - ph / 2. - IN_MARK.1 * mh)).w(px(mw)).h(px(mh)).object_fit(ObjectFit::Fill).opacity(own)
            }))
        });
        Some(div().absolute().inset_0().bg(theme::black(1. - away)).children(film).children(bauble).into_any_element())
    }
}

fn sm(a: f32, b: f32, x: f32) -> f32 {
    let u = ((x - a) / (b - a)).clamp(0., 1.);
    u * u * (3. - 2. * u)
}

// ------------------------------------------------------------------ the snow

/// how far down it falls before it's gone
const FALL: f32 = 150.;

/// A few flakes at the very top, small, soft and slow, gone before they reach anything. `seen`: 0 to 1.
pub fn snow(seen: f32) -> impl IntoElement {
    thread_local! {
        static T0: Instant = Instant::now();
    }
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let t = T0.with(|t| t.elapsed().as_secs_f32());
            let w = f32::from(b.size.width);
            let n = (w / 40.).clamp(14., 64.) as usize;
            for i in 0..n {
                let r = |k: f32| ((i as f32 * 12.9898 + k * 78.233).sin() * 43758.547).fract().abs();
                // near ones are bigger, softer and quicker; most are far
                let near = r(1.).powi(3);
                let speed = 9. + 7. * r(2.) + 11. * near;
                let life = (FALL + 12.) / speed;
                let at = t / life + r(3.);
                let (turn, u) = (at.floor(), at.fract());
                // (another place across the top each time round)
                let x0 = ((i as f32 * 0.618034 + turn * 0.381966 + r(4.) * 0.07).fract()) * (w + 40.) - 20.;
                let sway = (t * (0.35 + 0.4 * r(5.)) + r(6.) * 6.3).sin() * (4. + 7. * r(7.)) + (t * 0.13).sin() * 14. * (0.4 + near);
                let y = -8. + u * (FALL + 12.);
                let gone = sm(0., 0.12, u) * (1. - sm(0.35, 1., u));
                let a = (1.0 - 0.45 * near) * (0.6 + 0.4 * r(8.)) * gone * seen;
                if a < 0.01 {
                    continue;
                }
                let d = 1.9 + 1.1 * r(9.) + 2.4 * near;
                let blur = 1.0 + 0.7 * r(10.) + 3.0 * near;
                let o = point(b.origin.x + px(x0 + sway), b.origin.y + px(y));
                let one = gpui::BoxShadow { color: gpui::white().opacity(a), offset: point(px(0.), px(0.)), blur_radius: px(blur), spread_radius: px(0.), inset: false };
                window.paint_drop_shadows(Bounds::new(o, size(px(d), px(d))), gpui::Corners::all(px(d / 2.)), &[one]);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .w_full()
    .h(px(FALL))
}
