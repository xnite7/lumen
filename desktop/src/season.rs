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
    /// how much of the hanging one shows (0 while the other's on its way to it)
    static HERE: Cell<f32> = const { Cell::new(1.) };
}

/// The film (drawn by scripts/gift): in it the bauble is out of the box and hangs still from `UP`, and it's gone from the
/// film at `LET_GO`, where the app's own takes over at the same spot. By `DARK` the box has faded away.
const UP: f32 = 142. / 60.;
const LET_GO: f32 = 145. / 60.;
const DARK: f32 = 172. / 60.;
const FLIGHT: f32 = 0.84;
/// where the bauble is in the film's last frame with it: shares of the picture (left, top, width, height)
const AT: (f32, f32, f32, f32) = include!("../assets/brand/gift-at.txt");

struct Shot {
    until: f32,
    pic: Arc<RenderImage>,
}

/// the bauble by itself, as big as it starts and twice smaller: unpacked before the film begins, so
/// it's there the very moment the film lets go of it
struct Bauble {
    sizes: [Arc<RenderImage>; 3],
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
        Some(Self { sizes: [one("brand/gift-bauble.png")?, one("brand/gift-bauble-2.png")?, one("brand/gift-bauble-3.png")?] })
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
    landed: bool,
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
        HERE.with(|k| k.set(0.));
        Self { bauble, rx, next: Default::default(), on: None, all: false, asked: Instant::now(), at: None, landed: false }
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
                HERE.with(|k| k.set(1.));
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
        // (it came in from the right: that's what sets it swinging)
        if t > LET_GO + FLIGHT && !self.landed {
            self.landed = true;
            nudge(-52.);
        }
        if t > (LET_GO + FLIGHT).max(DARK + 0.42) + 0.12 {
            let c = self.bauble.get();
            for p in self.on.take().into_iter().chain(self.next.drain(..)).map(|s| s.pic).chain(c.into_iter().flat_map(|c| c.sizes.iter()).cloned()) {
                let _ = window.drop_image(p);
            }
            HERE.with(|k| k.set(1.));
            return None;
        }
        let v = window.viewport_size();
        let (w, h) = (f32::from(v.width), f32::from(v.height));
        let s = (w * 0.9).min(h * 0.88).clamp(340., 900.);
        let (x, y) = ((w - s) / 2., (h - s) / 2.);
        let film = self.on.as_ref().filter(|_| t < DARK - 0.02).map(|f| img(gpui::ImageSource::Render(f.pic.clone())).absolute().left(px(x)).top(px(y)).size(px(s)).object_fit(ObjectFit::Fill));
        // the bauble, from the air over the box to the corner: up first, then across, to hang there
        let bauble = self.bauble.get().filter(|_| t >= UP).map(|c| {
            let u = ((t - LET_GO) / FLIGHT).clamp(0., 1.);
            // (its ball, then the picture round it with the ring on top, at the same scale)
            let from = (x + (AT.0 + AT.2 / 2.) * s, y + (AT.1 + AT.3 - AT.2 / 2.) * s, AT.2 * s);
            let to = MARK.with(|m| m.get()).map(|b| (f32::from(b.origin.x) + BALL / 2., f32::from(b.origin.y), BALL));
            let ease = |u: f32| u * u * u * (u * (u * 6. - 15.) + 10.);
            let (ex, ey) = (ease(u.powf(1.18)), ease(u.powf(0.98)));
            let to_ = to.unwrap_or((from.0, from.1 - 10., from.2));
            let l = |a: f32, b: f32, e: f32| a + (b - a) * e;
            let (cx, cy, d) = (l(from.0, to_.0, ex), l(from.1, to_.1, ey), l(from.2, to_.2, ex));
            let h = AT.3 / AT.2 * d;
            // (the one that hangs there comes up under it as it arrives)
            HERE.with(|k| k.set(if to.is_some() { sm(0.80, 0.93, u) } else { 0. }));
            let seen = if to.is_some() { 1. - sm(0.90, 1., u) } else { 1. - sm(0.35, 0.95, u) };
            let real = d * window.scale_factor();
            let pic = &c.sizes[if real > 260. { 0 } else if real > 120. { 1 } else { 2 }];
            div().absolute().left(px(cx - d / 2.)).top(px(cy + d / 2. - h)).w(px(d)).h(px(h)).opacity(seen).child(img(gpui::ImageSource::Render(pic.clone())).size_full().object_fit(ObjectFit::Fill))
        });
        Some(div().absolute().inset_0().bg(theme::black(1. - away)).children(film).children(bauble).into_any_element())
    }
}

fn sm(a: f32, b: f32, x: f32) -> f32 {
    let u = ((x - a) / (b - a)).clamp(0., 1.);
    u * u * (3. - 2. * u)
}

// ------------------------------------------------------------------ the logo

/// The bauble hanging in the corner in place of couch's mark: how wide the ball is, how far its middle is from the
/// window's top edge (where its thread is tied), and the size of its pictures (scripts/gift/hang.py)
const BALL: f32 = 46.;
const DOWN: f32 = 41.;
const PIC: (f32, f32) = (84., 72.);
/// its pictures: one for every half degree, this far to each side
const FAR: f32 = 13.;
const EACH: f32 = 0.5;

struct Swing {
    th: f32,
    v: f32,
    at: Instant,
    /// the next little breeze
    breeze: Instant,
}
thread_local! {
    static SWING: std::cell::RefCell<Swing> = std::cell::RefCell::new(Swing { th: 0., v: 0., at: Instant::now(), breeze: Instant::now() });
    static T0: Instant = Instant::now();
}

/// A push, in degrees a second (to the right is more than 0).
pub fn nudge(v: f32) {
    SWING.with(|s| {
        let mut s = s.borrow_mut();
        s.v = (s.v + v).clamp(-70., 70.);
    });
}

/// The pointer brushed it, or pushed it: away from the side it came from.
pub fn touched(window: &Window) {
    let at = window.mouse_position();
    let side = MARK.with(|m| m.get()).map_or(0., |b| f32::from(at.x) - f32::from(b.origin.x) - BALL / 2.);
    nudge(if side > 0. { -46. } else { 46. });
}

/// The window was dragged: it stays behind a little.
pub fn moved(from: f32, to: f32) {
    if christmas() {
        nudge(((from - to) * 0.5).clamp(-9., 9.));
    }
}

fn hanging() -> &'static std::sync::OnceLock<Vec<Arc<RenderImage>>> {
    static ALL: std::sync::OnceLock<Vec<Arc<RenderImage>>> = std::sync::OnceLock::new();
    static ASKED: std::sync::Once = std::sync::Once::new();
    ASKED.call_once(|| {
        std::thread::spawn(|| {
            let Some(sheet) = crate::assets::bytes("brand/hang.webp").and_then(|b| image::load_from_memory(&b).ok()).map(|i| i.to_rgba8()) else { return };
            let n = (2. * FAR / EACH) as u32 + 1;
            let (w, h) = (sheet.width() / 8, sheet.height() / n.div_ceil(8));
            let all = (0..n)
                .map(|i| {
                    let mut p = image::imageops::crop_imm(&sheet, i % 8 * w, i / 8 * h, w, h).to_image();
                    for c in p.chunks_exact_mut(4) {
                        c.swap(0, 2);
                    }
                    Arc::new(RenderImage::new(vec![image::Frame::new(p)]))
                })
                .collect();
            let _ = ALL.set(all);
        });
    });
    &ALL
}

/// What the bauble wants next, so it keeps moving without the whole window being drawn for nothing.
pub enum Next {
    /// it's swinging: the next frame
    Now,
    /// only just moving in the air: thirty a second is plenty
    Soon,
    /// hanging still: this long until the next breeze
    Later(std::time::Duration),
}

/// Couch's logo at Christmas, hanging from the window's top edge. Goes where the mark goes, in a box `BALL` wide whose top is
/// `top` points under the window's edge. `air`: there's snow falling on this page, so the air never quite stops.
pub fn dangling(top: f32, air: bool) -> (gpui::Div, Next) {
    let (th, next) = SWING.with(|s| {
        let mut s = s.borrow_mut();
        let now = Instant::now();
        let dt = now.duration_since(s.at).as_secs_f32().min(0.05);
        s.at = now;
        let t = T0.with(|t| t.elapsed().as_secs_f32());
        // a pendulum, a little friction, and the air
        let w = std::f32::consts::TAU / 1.3;
        let lean = if air { 1.5 * (t * 0.83).sin() + 0.9 * (t * 1.37 + 1.).sin() } else { 0. };
        let n = (dt / 0.004).ceil().max(1.);
        for _ in 0..n as usize {
            let a = -w * w * (s.th - lean) - 2. * 0.075 * w * s.v;
            s.v += a * dt / n;
            s.th += s.v * dt / n;
        }
        if s.th.abs() > FAR {
            s.th = s.th.clamp(-FAR, FAR);
            s.v *= -0.3;
        }
        let going = (s.th - lean).abs().max(s.v.abs() / w);
        let next = if going > 2.2 {
            Next::Now
        } else if air || going > 0.25 {
            Next::Soon
        } else {
            (s.th, s.v) = (0., 0.);
            if s.breeze <= now {
                s.breeze = now + std::time::Duration::from_secs(20);
                s.v = if (t as u32) % 2 == 0 { 15. } else { -13. };
                Next::Soon
            } else {
                Next::Later(s.breeze - now)
            }
        };
        (s.th, next)
    });
    let here = HERE.with(|k| k.get());
    let pics = hanging().get();
    let x = (th + FAR) / EACH;
    let (i, f) = (x as usize, x.fract());
    let pane = |i: usize, a: f32| pics.and_then(|p| p.get(i)).map(|p| img(gpui::ImageSource::Render(p.clone())).absolute().top_0().left_0().size_full().object_fit(ObjectFit::Fill).opacity(a));
    let d = div().relative().flex_none().w(px(BALL)).h(px(32.)).child(canvas(
        // (the middle of the ball: where the one out of the box flies to)
        move |b, _, _| MARK.with(|m| m.set(Some(Bounds::new(point(b.origin.x, b.origin.y + px(DOWN - top)), size(px(BALL), px(0.)))))),
        |_, _, _, _| (),
    ).absolute().size_full());
    // (two neighbours, one over the other, so it never steps)
    let d = d.child(div().absolute().left(px((BALL - PIC.0) / 2.)).top(px(-top)).w(px(PIC.0)).h(px(PIC.1)).opacity(here).children(pane(i, 1.)).children((f > 0.02).then(|| pane(i + 1, f)).flatten()));
    (d, next)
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
