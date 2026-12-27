//! The cinema running: its own thread, its own window (under couch's), and a way to talk to it.
use crate::film::{Projector, Spill};
use crate::gpu::{self, Canvas, Gpu, Kind, Tex};
use crate::pack::Pack;
use crate::scene::{Reel, Scene, clamp};
use crate::show::{Panel, Programme, Showing, Studio};
use crate::sound::{Mixer, Speaker};
use crate::visit::{Film, Hands, House, LANE, Say, Visit};
use parking_lot::Mutex;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

/// Where it's all drawn
pub enum Window {
    /// a window of couch's own (Windows)
    Hwnd(isize),
}

pub struct Setup {
    pub window: Window,
    /// folder with cinema.pack and what plays before the film
    pub files: PathBuf,
    /// compiled shaders are kept here between visits
    pub cache: PathBuf,
    pub programme: Programme,
    /// couch's own player (its mpv handle)
    pub player: usize,
    pub volume: f64,
    pub quality: u8,
    pub ads: bool,
    /// it's Christmas: the tree's up
    pub xmas: bool,
    pub likes: crate::visit::Likes,
    pub bests: Vec<crate::arcade::Best>,
    pub stubs: Vec<crate::stubs::Stub>,
    /// a ticket still good from before: the film, the seat, and whether it's under way
    pub ticket: Option<(usize, (usize, usize), bool)>,
    /// what theirs wears, as it was kept (None: never been dressed, so that comes first)
    pub wear: Option<String>,
    /// their own picture for the shirt: how wide, and its colours (square, top row first)
    pub photo: Option<(u32, Vec<u8>)>,
}

/// To the cinema
pub enum Tell {
    /// the film's poster came in
    Poster(usize, u32, u32, Vec<u8>),
    Programme(Programme),
    Film(Film),
    /// couch's own menu is open: hold still
    Hold(bool),
    Quality(u8),
    Volume(f64),
    /// best scores on the machine by the doors: yours and your friends'
    Bests(Vec<crate::arcade::Best>),
    /// the stubs for the board, newest first
    Stubs(Vec<crate::stubs::Stub>),
    /// how they like it: the mouse, how much they see, how loud the building is
    Likes(crate::visit::Likes),
    /// to the craft table
    Dress,
    /// a picture for the shirt (square, top row first)
    Photo(u32, Vec<u8>),
    /// news of a friend who's in the building
    Pal(crate::pals::Word),
    /// the showing you're at, as everyone at it has it, and the seats friends have got
    House(House, Vec<(usize, usize)>),
    /// somebody had your seat: you're in this one
    Seat(usize, usize),
    /// they're typing something to say: the keys aren't for walking
    Type(bool),
    Close,
}

/// From the cinema
#[derive(Clone, Debug)]
pub enum News {
    Loading(f32),
    Open,
    Failed(String),
    /// what pressing E would do, if anything
    Hint(Option<String>),
    Line(String, f32),
    /// (the ads can be skipped now)
    Skip(bool),
    /// where the pointer is needed (the ticket machine) or should be hidden
    Pointer(bool),
    /// couch's player can draw here now: set `vo=libmpv`
    Screen,
    Ticket(usize),
    /// it's in your pocket now: which row, which seat
    Seat(usize, usize),
    Roll,
    Stop,
    /// at the machine by the doors or the board (Esc is a step back), or not
    Busy(bool),
    /// that's how many they got
    Score(u32),
    /// what they were looking at (how wide, how high, its colours, top row first)
    Snap(u32, u32, Arc<Vec<u8>>),
    Seated(bool),
    /// in your seat, or up on your feet
    Sat(bool),
    /// a controller is being used
    Pad(bool),
    /// Start on it: couch's menu
    Menu,
    /// at the craft table (typing goes on the shirt), or done there
    Dressing(bool),
    /// what theirs is wearing now: keep it
    Dressed(String),
    /// they'd like a picture of their own on the shirt: ask for one
    Photo,
    /// where you are and what you're up to (friends would like to know)
    Me(Vec<f32>),
    /// the lights are going down, or went down this many seconds ago
    Lights(f32),
    /// ready for the film to start
    Want,
    Closed,
}

pub struct Cinema {
    tell: Sender<Tell>,
    news: Mutex<Receiver<News>>,
    pub hands: Arc<Mutex<Hands>>,
    alive: Arc<AtomicBool>,
}

impl Cinema {
    pub fn open(s: Setup, wake: impl Fn() + Send + 'static) -> Self {
        let (tell, orders) = channel();
        let (out, news) = channel();
        let hands = Arc::new(Mutex::new(Hands::default()));
        let alive = Arc::new(AtomicBool::new(true));
        let (h, a) = (hands.clone(), alive.clone());
        let _ = std::thread::Builder::new().name("cinema".into()).stack_size(8 << 20).spawn(move || {
            let say = |n: News| {
                let _ = out.send(n);
                wake();
            };
            let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(s, orders, &say, &h))).unwrap_or_else(|_| Err("it fell over".into()));
            if let Err(e) = ran {
                log::warn!("cinema: {e}");
                say(News::Failed(e));
            }
            a.store(false, Ordering::Release);
            say(News::Closed);
        });
        Self { tell, news: Mutex::new(news), hands, alive }
    }
    pub fn tell(&self, t: Tell) {
        let _ = self.tell.send(t);
    }
    pub fn news(&self) -> Vec<News> {
        self.news.lock().try_iter().collect()
    }
    pub fn alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }
}

/// Everything but the window: tests run this too.
pub struct Hall {
    pub g: Gpu,
    pub scene: Scene,
    pub visit: Visit,
    pub studio: Studio,
    pub show: Programme,
    pub spill: Spill,
    pub ads: Option<Projector>,
    pub main: Option<Projector>,
    pub film: Film,
    pub size: (i32, i32),
    ads_files: Vec<PathBuf>,
    pub crowd: Option<crate::crowd::Crowd>,
    done: Receiver<Art>,
    art: Sender<Art>,
    /// the craft table, while they're at it
    pub dress: Option<crate::dress::Dress>,
    pub wear: Option<serde_json::Value>,
    pub photo: Option<(u32, Vec<u8>)>,
    /// where the pack is, to get the table out of it
    pack: PathBuf,
    /// up from dark
    up: f32,
    going: Option<crate::dress::Box_>,
    quality: u8,
    was_in: bool,
    /// you're not in the room with the film
    /// the weather in the street, and what it's been told to be (for looking at it)
    sky: u8,
    pub weather: Option<u8>,
    /// how far the cloth round the picture's open
    mask: (f32, f32),
    outside: bool,
    /// everything happens, nothing's drawn (tests, in a hurry)
    pub blind: bool,
    /// the screens are being painted
    busy: Arc<std::sync::atomic::AtomicBool>,
    wides: Vec<Option<Tex>>,
    adverts: Vec<Tex>,
    /// when you came in, and what the clock said
    opened: (Instant, u32),
    /// a poster's come in: paint them again in this long
    fresh: f32,
    /// how hot the fire is all over, since it last moved, and how long it's been going
    flame: (Vec<f32>, f32, f32),
    /// one picture instead of the film (tests)
    pub still: Option<Tex>,
    /// the machine by the doors; the board, bare
    pub arcade: crate::arcade::Arcade,
    cork: Option<Arc<(tiny_skia::Pixmap, Vec<u8>)>>,
}

/// pictures are drawn off to the side, then handed over
enum Art {
    /// something for one of the screens on the walls (its name in the building)
    Screen(String, u32, u32, Vec<u8>),
    /// one of tonight's films, for the wide screens to take turns with
    Wide(usize, u32, u32, Vec<u8>),
    Machine(Vec<u8>, Vec<([f32; 4], crate::show::Touch)>, Panel),
    Table(Box<crate::dress::Box_>),
}

/// which of tonight's films is in which frame
/// how many of them the wide screens take turns with
const WIDES: usize = 5;
const WALLS: [usize; 14] = [0, 3, 9, 6, 10, 1, 4, 7, 11, 2, 5, 8, 0, 6];

impl Hall {
    pub fn new(g: Gpu, p: &Pack, show: Programme, ads: Vec<PathBuf>, step: &mut dyn FnMut(f32)) -> Result<Self, String> {
        let scene = Scene::load(&g, p, step)?;
        let studio = Studio::new(p)?;
        let spill = Spill::new(&g)?;
        let (art, done) = channel();
        let crowd = scene.people.as_ref().map(|p| {
            let mut c = crate::crowd::Crowd::new(&p.joints, &scene.info, None);
            c.cat = p.cat.as_deref().map(crate::cat::Cat::new);
            c
        });
        let arcade = crate::arcade::Arcade::new(&g, &studio.fonts);
        let mut h = Self { crowd, g, scene, visit: Visit::new(16. / 9.), studio, show, spill, ads: None, main: None, film: Film::default(), size: (0, 0), ads_files: ads, done, art, dress: None, wear: None, photo: None, pack: PathBuf::new(), up: 1., going: None, was_in: false, outside: false, sky: 0, weather: None, mask: (0.5, 0.5), blind: false, still: None, quality: 2, busy: Default::default(), wides: vec![], adverts: vec![], opened: (Instant::now(), 0), fresh: 0., flame: (vec![], 1., 0.), arcade, cork: crate::stubs::bare(p).map(Arc::new) };
        let t = h.arcade.tex;
        h.scene.screens.insert("arcade".into(), t);
        h.stubs(vec![]);
        h.opened.1 = h.show.now;
        for n in ["x_ad_deep", "x_ad_mid", "x_ad_lamp"] {
            if let Some(m) = p.has(n).then(|| p.get(n).ok()).flatten().and_then(|b| image::load_from_memory(&b).ok()) {
                let m = m.flipv().into_rgba8();
                h.adverts.push(gpu::picture(&h.g, m.as_raw(), m.width(), m.height(), gpu::Kind::Color, true, true));
            }
        }
        if h.ads_files.is_empty() {
            h.visit.no_ads();
        }
        h.hang();
        h.machine();
        Ok(h)
    }

    /// Tonight's films go up on every screen in the building. (Again every minute: they all say how long you've got.)
    pub fn hang(&mut self) {
        if self.busy.swap(true, std::sync::atomic::Ordering::AcqRel) {
            return;
        }
        let (s, p, tx, busy, first) = (self.studio.clone(), self.show.clone(), self.art.clone(), self.busy.clone(), self.wides.is_empty());
        std::thread::spawn(move || {
            let put = |n: String, (w, h, b): (u32, u32, Vec<u8>)| {
                let _ = tx.send(Art::Screen(n, w, h, b));
            };
            put("board".into(), s.board(&p));
            for n in 0..4 {
                put(format!("door{}", n + 1), s.door(&p, n));
            }
            for (i, n) in WALLS.iter().enumerate() {
                if let Some((f, k)) = p.film(*n) {
                    put(format!("poster{i}"), s.poster(i, f, &p, k));
                }
            }
            for (k, n) in p.order().into_iter().take(WIDES).enumerate() {
                if let Some((w, h, b)) = s.wide(&p, n) {
                    let _ = tx.send(Art::Wide(k, w, h, b));
                }
            }
            let _ = first;
            busy.store(false, std::sync::atomic::Ordering::Release);
        });
    }
    /// the wide screens take turns: an advert, a film, an advert, a film
    fn turns(&mut self) {
        let t = self.visit.look.t;
        for k in 0..4usize {
            let n = (t / 9. + k as f32 * 0.37) as usize + k * 3;
            let tex = if n % 2 == 0 && !self.adverts.is_empty() { self.adverts.get(n / 2 % self.adverts.len()).copied() } else { None };
            let tex = tex.or_else(|| if self.wides.is_empty() { None } else { self.wides[(n / 2 + k) % self.wides.len()] });
            if let Some(t) = tex {
                self.scene.screens.insert(format!("ad{k}"), t);
            }
        }
    }
    /// The fire: heat comes off the logs in tongues, goes up, sways, and cools
    fn burn(&mut self, dt: f32) {
        const W: usize = 72;
        const H: usize = 56;
        self.flame.1 += dt;
        if self.visit.look.in_room || self.flame.1 < 1. / 24. {
            return;
        }
        self.flame.1 = 0.;
        self.flame.2 += 1. / 24.;
        let t = self.flame.2;
        let wob = |p: f32, t: f32| 0.5 + 0.25 * (p + t * 2.1).sin() + 0.15 * (p * 2.3 - t * 3.3 + 1.).sin() + 0.10 * (p * 4.7 + t * 5.9 + 2.).sin();
        let h = &mut self.flame.0;
        h.resize(W * H, 0.);
        let mid = |x: usize| (x as f32 + 0.5) / W as f32 * 2. - 1.;
        for x in 0..W {
            let hot = (1. - mid(x).abs().powf(3.2)) * (wob(x as f32 * 0.22, t) * 1.25 + 0.12).clamp(0., 1.1);
            h[x] += (hot - h[x]) * 0.6;
        }
        for y in (1..H).rev() {
            let wind = 0.24 * (y as f32 * 0.21 - t * 5.2).sin() + 0.18 * (y as f32 * 0.47 - t * 8.1 + 1.).sin();
            let row = &h[(y - 1) * W..y * W];
            let at = |x: f32| { let x = x.clamp(0., W as f32 - 1.001); let i = x as usize; row[i] + (row[i + 1] - row[i]) * x.fract() };
            let new: Vec<f32> = (0..W).map(|x| {
                let p = x as f32 + wind;
                let v = at(p) * 0.74 + (at(p - 1.) + at(p + 1.)) * 0.13;
                let k = mid(x);
                (v - (0.0125 + 0.018 * wob(x as f32 * 0.5 + y as f32 * 0.33, t * 3.)) * (1. + 1.5 * k * k)).max(0.)
            }).collect();
            h[y * W..(y + 1) * W].copy_from_slice(&new);
        }
        // (the bottom row's first: that's how the graphics card likes it)
        let b: Vec<u8> = h.iter().flat_map(|&v| { let c = |a: f32, b: f32, m: f32| ((v * a - b).clamp(0., 1.) * m * 255.) as u8; [c(2.5, 0.10, 1.), c(1.9, 0.42, 0.80), c(2.6, 1.95, 0.5), 255] }).collect();
        let mut t = self.scene.screens.get("fire").copied();
        put(&self.g, &mut t, W as u32, H as u32, &b);
        if let Some(t) = t {
            self.scene.screens.insert("fire".into(), t);
        }
    }
    /// the clock on the wall
    fn tick(&mut self) {
        let now = (self.opened.1 + (self.opened.0.elapsed().as_secs() / 60) as u32) % 1440;
        if now != self.show.now {
            self.show.now = now;
            self.hang();
            self.machine();
        }
    }

    /// his things, out on the table. `now`: it's the first thing they see
    pub fn table(&mut self, pack: &std::path::Path, now: bool) -> Result<(), String> {
        if self.dress.is_some() || self.going.is_some() || self.scene.people.is_none() {
            return Ok(());
        }
        self.pack = pack.into();
        if now {
            let b = crate::dress::Box_::open(&Pack::open(pack)?)?;
            return self.lay(b);
        }
        let (p, tx) = (self.pack.clone(), self.art.clone());
        std::thread::spawn(move || match Pack::open(&p).and_then(|p| crate::dress::Box_::open(&p)) {
            Ok(b) => {
                let _ = tx.send(Art::Table(Box::new(b)));
            }
            Err(e) => log::warn!("craft table: {e}"),
        });
        Ok(())
    }
    /// he comes along in what he was last dressed in
    pub fn yours(&mut self, pack: &Pack) {
        let (Some(v), Some(c)) = (&self.wear, &mut self.crowd) else { return };
        let mut w = crate::doll::Wear::read(v);
        w.decal = crate::dress::decal(&self.g, pack, &self.studio.fonts, &w, self.photo.as_ref());
        c.yours(Arc::new(w));
    }
    fn lay(&mut self, b: crate::dress::Box_) -> Result<(), String> {
        let Some(p) = &self.scene.people else { return Ok(()) };
        let mut d = crate::dress::Dress::new(&self.g, b, &self.studio.fonts, p, self.wear.as_ref())?;
        if let Some((n, b)) = &self.photo {
            d.picture(&self.g, *n, b, false);
        }
        d.resize(&self.g, self.size.0, self.size.1, self.quality);
        self.dress = Some(d);
        Ok(())
    }

    fn machine(&mut self) {
        let (mut m, f, p, tx) = (self.visit.machine.clone(), self.studio.fonts.clone(), self.show.clone(), self.art.clone());
        std::thread::spawn(move || {
            let g = m.draw(&f, &p);
            let _ = tx.send(Art::Machine(g.pixels(), m.hits, m.panel));
        });
    }

    fn collect(&mut self) {
        while let Ok(a) = self.done.try_recv() {
            match a {
                Art::Screen(n, w, h, b) => {
                    let mut t = self.scene.screens.get(&n).copied();
                    put(&self.g, &mut t, w, h, &b);
                    if let Some(t) = t {
                        self.scene.screens.insert(n, t);
                    }
                }
                Art::Wide(i, w, h, b) => {
                    if self.wides.len() <= i {
                        self.wides.resize(i + 1, None);
                    }
                    put(&self.g, &mut self.wides[i], w, h, &b);
                }
                Art::Table(b) => self.going = Some(*b),
                Art::Machine(b, hits, panel) => {
                    gpu::repaint(&self.g, self.scene.kiosk, &b, true);
                    if panel == self.visit.machine.panel {
                        self.visit.machine.hits = hits;
                    }
                }
            }
        }
    }
    /// wait for anything still being drawn (tests)
    pub fn settle(&mut self) {
        std::thread::sleep(Duration::from_millis(900));
        self.collect();
    }

    pub fn resize(&mut self, w: i32, h: i32, quality: u8) {
        if w > 0 && h > 0 {
            self.size = (w, h);
            self.quality = quality;
            self.scene.resize(&self.g, w, h, quality);
            if let Some(d) = &mut self.dress {
                d.resize(&self.g, w, h, quality);
            }
            self.visit.aspect(w as f32 / h as f32);
        }
    }

    /// One frame: move, listen, draw. What couch should hear about comes back.
    pub fn frame(&mut self, dt: f32, hands: &Hands, mix: Option<&Mutex<Mixer>>, onto: Option<&Canvas>, upside_down: bool) -> Vec<Say> {
        self.collect();
        self.tick();
        if self.fresh > 0. {
            self.fresh -= dt;
            if self.fresh <= 0. && self.busy.load(std::sync::atomic::Ordering::Acquire) {
                self.fresh = 0.3;
            } else if self.fresh <= 0. {
                self.hang();
            }
        }
        self.turns();
        self.burn(dt);
        // to the craft table and back: through the dark
        self.up = clamp(self.up + dt * if self.going.is_some() { -4.5 } else { 2.6 }, 0., 1.);
        if self.up <= 0. {
            if let Some(b) = self.going.take() {
                if let Err(e) = self.lay(b) {
                    log::warn!("craft table: {e}");
                }
            }
        }
        if let (Some(d), Some(p)) = (&mut self.dress, &self.scene.people) {
            let mut tell = vec![];
            let mut over = false;
            for s in d.step(&self.g, p, dt, hands) {
                match s {
                    Say::Sound(f, v, p) => {
                        if let Some(m) = mix {
                            m.lock().play(f, v, p);
                        }
                    }
                    Say::Dressed(w) => {
                        self.wear = serde_json::from_str(&w).ok();
                        over = true;
                        tell.push(Say::Dressed(w));
                    }
                    s => tell.push(s),
                }
            }
            if !self.blind {
                d.draw(&self.g, p, onto, upside_down);
            }
            if over {
                if let Some(d) = self.dress.take() {
                    let w = d.free(&self.g.gl);
                    if let Some(c) = &mut self.crowd {
                        c.yours(Arc::new(w));
                    }
                }
                self.up = 0.;
            }
            return tell;
        }
        let on = self.visit.look.reel;
        // the picture on the screen, and the light it throws
        let s = &self.scene.info.screen;
        let aspect = s[0] / s[1];
        let wide = (self.size.0 as f32 * 0.8) as i32;
        let p = match on {
            Reel::Ads => self.ads.as_mut(),
            Reel::Film => self.main.as_mut(),
            Reel::None => None,
        };
        let mut picture = None;
        if let Some(p) = p {
            let new = p.turn(&self.g, wide, aspect);
            if let Some(c) = p.picture().filter(|_| p.drawn) {
                picture = Some(c.tex);
                if new {
                    self.spill.read(&self.g, c);
                }
            }
        }
        if let Some(t) = self.still.filter(|_| on != Reel::None) {
            picture = Some(t);
            if self.spill.light[1] == glam::Vec3::ZERO {
                self.spill.light = [glam::vec3(0.10, 0.13, 0.15); 3];
            }
        }
        // (a player that isn't being looked at still has to be kept moving)
        if on != Reel::Film {
            if let Some(m) = &mut self.main {
                m.turn(&self.g, wide, aspect);
            }
        }
        if on == Reel::Ads && self.ads.as_ref().is_none_or(|a| a.over()) {
            self.visit.ads_over();
        }
        self.scene.low = self.spill.low();
        let said = self.visit.step(dt, hands, &self.scene.info, &self.show, &self.film, picture.map(|_| self.spill.light));
        let mut tell = vec![];
        for s in said {
            match s {
                Say::Sound(f, v, p) => {
                    if let Some(m) = mix {
                        m.lock().play(f, v, p);
                    }
                }
                Say::Machine => self.machine(),
                Say::Paper => {
                    if let Some((f, n)) = self.show.film(self.visit.machine.film) {
                        let b = self.studio.ticket(f, n, self.visit.machine.seat.unwrap_or((2, 2)), &self.show.day);
                        gpu::repaint(&self.g, self.scene.paper, &b, true);
                    }
                }
                Say::Ads(go) => {
                    if let Some(a) = &mut self.ads {
                        if go { a.play(&turn(&self.ads_files, self.visit.house.on.then_some(self.visit.house.turn)), self.visit.ads_from as f64) } else { a.stop() }
                    }
                }
                s => tell.push(s),
            }
        }
        if let Some(n) = self.machines(dt, mix) {
            tell.push(Say::Score(n));
        }
        if let Some(m) = mix {
            let k = &self.visit.look;
            let mut m = m.lock();
            m.place(k.in_room, k.screen_on * 0.85);
            // out in the hall every door's got a film behind it (yours comes through on its own)
            let mine = self.visit.ticket.map(|t| t.0 / 3);
            let film = crate::visit::DOORS.iter().enumerate().filter(|(i, _)| Some(*i) != mine).map(|(_, d)| (1. - k.eye.distance(glam::vec3(d.0, 1.2, d.1)) / 4.2).max(0.)).fold(0f32, f32::max);
            let street = (1. - k.eye.distance(glam::vec3(0., 1.2, 0.)) / 4.5).max(0.);
            // (snow at Christmas; otherwise about one night in three it rains, the same night for everyone)
            self.sky = self.weather.unwrap_or_else(|| if self.crowd.as_ref().is_some_and(|c| c.tree.is_some()) { 1 } else { wet(crate::sack::CLOCK.load(std::sync::atomic::Ordering::Relaxed)) });
            m.rain(if k.in_room || self.sky != 2 { 0. } else { 0.22 + 0.78 * street * street });
            m.near(if k.in_room { 0. } else { film * film }, if k.in_room { 0. } else { street * street });
        }
        // through the wall it's a rumble (and the picture's nobody's to see)
        let mut look = self.visit.look.clone();
        look.fade *= self.up;
        // the cloth round the picture slides in to fit it, the way it does when the big film's coming on
        let fit = if self.film.shape > 0.2 && on == Reel::Film { self.film.shape / aspect } else { 1. };
        let to = if on == Reel::None && look.curtain < 0.02 { (0.5, 0.5) } else { (0.5 * (fit * 0.998).min(1.), 0.5 * (0.998 / fit).min(1.)) };
        let go = |v: f32, to: f32| if (to - v).abs() < 0.0004 || look.curtain < 0.02 { to } else { v + (to - v) * (1. - (-dt * 2.6).exp()) };
        if on != Reel::None || look.curtain < 0.02 {
            self.mask = (go(self.mask.0, to.0), go(self.mask.1, to.1));
        }
        look.mask = self.mask;
        if !look.in_room {
            (look.screen_on, look.beam, look.focus, look.house, look.spill, look.reel) = (0., 0., 0., 1., Default::default(), Reel::None);
        }
        if self.outside != !look.in_room {
            self.outside = !look.in_room;
            if let Some(m) = &self.main {
                m.muffle(self.outside);
            }
        }
        if let Some(c) = &mut self.crowd {
            let mine = self.visit.my_seat(&self.scene.info).map(|s| s.0);
            c.make_room(mine);
            if !look.in_room && self.was_in {
                c.again(&self.scene.info, mine);
            }
            self.was_in = look.in_room;
            look.snack = c.step(dt, &look, &self.scene.info, &mut |f, v, at| {
                if let Some(m) = mix {
                    let (v, pan) = crate::crowd::heard(&look, v, at);
                    m.lock().play(f, v, pan);
                }
            });
            look.guests = c.guests(&look);
            look.held = c.held(&look);
            let tags = c.tags(&look);
            if !self.blind {
                self.scene.tags.ready(&self.g, &self.studio.fonts, &tags);
            }
            look.tags = Arc::new(tags);
            look.pinch = c.pinch;
            look.loose = c.toss.shown();
            look.sky = if look.in_room { 0 } else { self.sky };
            look.sparks = c.tree.as_ref().filter(|_| !look.in_room).map_or(vec![], |t| t.sparks(look.t, look.eye));
            if let Some(e) = c.fived.take() {
                self.visit.fived(e);
            }
            if c.ouch {
                self.visit.flinch();
            }
            if let Some(n) = c.robbed.take() {
                self.visit.robbed(&n);
            }
            self.visit.around = c.around(&look);
            self.visit.beside = c.beside(&look);
            self.visit.cat = c.cat.as_ref().filter(|_| !look.in_room).and_then(|c| c.still());
            if c.paper.is_some() {
                look.ticket = c.paper;
            }
            look.taken = c.down();
            self.visit.sat_in = c.sat();
        }
        if !self.blind {
            self.scene.draw(&self.g, &look, picture, onto, upside_down);
        }
        tell
    }

    pub fn christmas(&mut self, p: &Pack) {
        if let (Some(c), Some(t)) = (&mut self.crowd, crate::xmas::Tree::new(p)) {
            c.tree = Some(t);
            self.visit.tree = true;
        }
    }
    /// something went wrong: put away whatever's only there for fun
    fn shake_off(&mut self) {
        if let Some(c) = &mut self.crowd {
            c.toss = Default::default();
        }
    }
    pub fn bests(&mut self, b: Vec<crate::arcade::Best>) {
        self.arcade.game.bests = b;
        self.arcade.game.rank();
    }
    /// what you've seen here, on the board (off to the side: it's a lot of paper)
    pub fn stubs(&self, all: Vec<crate::stubs::Stub>) {
        let (Some(c), f, tx) = (self.cork.clone(), self.studio.fonts.clone(), self.art.clone()) else { return };
        std::thread::spawn(move || {
            let _ = tx.send(Art::Screen("stubs".into(), c.0.width(), c.0.height(), crate::stubs::board(&f, &c.0, &c.1, &all)));
        });
    }
    /// the machine by the doors: somebody's at it, or it's showing off to whoever comes by
    fn machines(&mut self, dt: f32, mix: Option<&Mutex<Mixer>>) -> Option<u32> {
        use crate::arcade::State;
        let at = glam::vec3(3.36, 1.2, -0.45);
        let eye = self.visit.look.eye;
        let d = eye.distance(at);
        let play = self.visit.play.take();
        if self.visit.look.in_room || d > 10. {
            self.arcade.game.leave();
            return None;
        }
        if self.visit.mode != crate::visit::Mode::Arcade {
            self.arcade.game.leave();
        }
        // (heard from where it is; nobody at it, it keeps its mouth shut)
        let (near, turned) = (if play.is_some() { 1. } else { 1. / (1. + d * d * 0.5) }, self.visit.look.yaw);
        let pan = if play.is_some() { 0. } else { clamp((turned.cos() * (at.x - eye.x) - turned.sin() * (at.z - eye.z)) / (d + 0.6), -0.8, 0.8) };
        let quiet = self.arcade.game.state == State::Idle && play.is_none();
        let done = self.arcade.game.step(dt, play, &mut |f, v, p| {
            if let Some(m) = mix.filter(|_| !quiet) {
                m.lock().play_at(f, v * near, pan, p);
            }
        });
        self.visit.playing = matches!(self.arcade.game.state, State::Ready | State::On);
        if !self.blind {
            self.arcade.show(&self.g, dt, d < 3.5);
        }
        done
    }

    /// a friend came in, moved, said something, left
    pub fn pal(&mut self, w: crate::pals::Word) {
        let (Some(c), g, fonts, pack) = (&mut self.crowd, &self.g, &self.studio.fonts, &self.pack) else { return };
        c.hear(w, |wear, photo| {
            let v = wear.and_then(|w| serde_json::from_str(&w).ok()).unwrap_or(serde_json::Value::Null);
            if v.is_null() {
                return crate::crowd::outfit(2, None);
            }
            let mut w = crate::doll::Wear::read(&v);
            // (their own picture, if they've sent it)
            if let Ok(p) = Pack::open(pack) {
                w.decal = crate::dress::decal(g, &p, fonts, &w, photo.as_ref());
            }
            Arc::new(w)
        });
    }
    /// the showing you've a ticket for, on everybody's clock
    pub fn house(&mut self, h: House, seats: Vec<(usize, usize)>) {
        self.visit.house = h;
        if let Some(c) = &mut self.crowd {
            use crate::show::ACROSS;
            c.keep(seats.into_iter().map(|s| s.0 * ACROSS + ACROSS - 1 - s.1.min(ACROSS - 1)).collect());
        }
    }
    /// tonight's changed: a friend's at something that wasn't on
    pub fn programme(&mut self, mut p: Programme) {
        // (what's already been drawn stays drawn)
        let old: Vec<Showing> = self.show.screens.iter().flat_map(|s| s.films.clone()).collect();
        for f in p.screens.iter_mut().flat_map(|s| &mut s.films) {
            if f.poster.is_none() {
                f.poster = old.iter().find(|o| o.id == f.id).and_then(|o| o.poster.clone());
            }
        }
        p.now = self.show.now;
        self.show = p;
        self.machine();
        self.fresh = 0.3;
    }

    pub fn poster(&mut self, n: usize, w: u32, h: u32, rgba: &[u8]) {
        let Some(p) = crate::paint::pixmap(w, h, rgba) else { return };
        if let Some(f) = self.show.screens.get_mut(n / 3).and_then(|s| s.films.get_mut(n % 3)) {
            let f: &mut Showing = f;
            f.poster = Some(Arc::new(p));
            self.machine();
            // and up on every screen that film's on (a moment later: they come in a few at a time)
            self.fresh = 0.6;
        }
    }
}

/// What's on before the film, in order. Of the ones that share a number (reel-3-this, reel-3-that) there's one a showing,
/// and they take turns
/// is it raining tonight? (`ms`: the time. A night runs from noon to noon)
fn wet(ms: u64) -> u8 {
    let night = (ms / 1000 + 43_200) / 86_400;
    if (night.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) % 10 < 3 { 2 } else { 0 }
}
fn turn(all: &[PathBuf], which: Option<usize>) -> Vec<PathBuf> {
    // (which one's first is down to luck)
    static FIRST: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    // (with friends it's the same one for everybody)
    let n = which.unwrap_or_else(|| *FIRST.get_or_init(|| fastrand::usize(..1000)) + N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let key = |p: &PathBuf| p.file_stem().map(|s| s.to_string_lossy().split('-').take(2).collect::<Vec<_>>().join("-")).unwrap_or_default();
    let mut o: Vec<PathBuf> = vec![];
    let mut i = 0;
    while i < all.len() {
        let same = all[i..].iter().take_while(|p| key(p) == key(&all[i])).count();
        o.push(all[i + n % same].clone());
        i += same;
    }
    o
}

fn put(g: &Gpu, t: &mut Option<Tex>, w: u32, h: u32, b: &[u8]) {
    match t {
        Some(t) if (t.w, t.h) == (w as i32, h as i32) => gpu::repaint(g, *t, b, true),
        t => {
            if let Some(o) = t.take() {
                unsafe { glow::HasContext::delete_texture(&*g.gl, o.id) };
            }
            *t = Some(gpu::picture(g, b, w, h, Kind::Color, false, true));
        }
    }
}

fn run(s: Setup, orders: Receiver<Tell>, say: &dyn Fn(News), hands: &Mutex<Hands>) -> Result<(), String> {
    say(News::Loading(0.));
    let pack = Pack::open(&s.files.join("cinema.pack"))?;
    let mut g = Gpu::new()?;
    g.cache = Some(s.cache.clone());
    let Window::Hwnd(hwnd) = s.window;
    let mut glass = crate::glass::Glass::new(&g, hwnd)?;
    // ads: every reel-*.mp4 beside the pack, in order
    let mut ads: Vec<PathBuf> = std::fs::read_dir(&s.files).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "mp4")).collect();
    ads.sort();
    if !s.ads {
        ads.clear();
    }
    let mixer = Mixer::new(&pack)?;
    let mut h = Hall::new(g, &pack, s.programme, ads, &mut |k| say(News::Loading(k)))?;
    let packed = s.files.join("cinema.pack");
    h.wear = s.wear.as_deref().and_then(|w| serde_json::from_str(w).ok());
    h.photo = s.photo;
    h.yours(&pack);
    if s.xmas {
        h.christmas(&pack);
    }
    drop(pack);
    // (looked at on a computer with no graphics card: small and rough, but nearly at walking pace.
    // "seat": straight to the screening room with a ticket for the open film)
    let crawl = std::env::var("COUCH_CINEMA_CRAWL").ok();
    if crawl.as_deref() == Some("seat") && s.ticket.is_none() {
        let n = h.show.screens.iter().flat_map(|s| &s.films).position(|f| f.title.contains("Bunny")).unwrap_or(0);
        h.visit.give(n, (2, 2));
        // (at the end of your row, looking at the screen)
        let at = h.visit.my_seat(&h.scene.info).map_or(glam::vec3(3.1, 1.0, -7.), |(_, s, _)| glam::vec3(3.1, s.y, -(s.z - LANE)));
        h.visit.place(true, at, std::f32::consts::PI - 0.35, 0.);
        say(News::Ticket(n));
        say(News::Seat(2, 2));
    } else if let Some(p) = crawl.as_deref().and_then(|c| c.strip_prefix("at:")).map(|c| c.split(',').filter_map(|v| v.parse::<f32>().ok()).collect::<Vec<_>>()).filter(|p| p.len() == 3) {
        // ("at:x,z,which way": out in the lobby, standing there)
        h.visit.place(false, glam::vec3(p[0], 0., p[1]), p[2], -0.05);
    } else if let Some((n, seat, on)) = s.ticket {
        h.visit.resume(n, seat, on);
    } else if h.wear.is_none() {
        // nobody's dressed him yet: that first
        if let Err(e) = h.table(&packed, true) {
            log::warn!("craft table: {e}");
        }
    }
    if s.player != 0 {
        h.main = Some(Projector::attach(&h.g, s.player as *mut _, false)?);
        say(News::Screen);
    }
    h.ads = Projector::reel(&h.g, s.volume).map_err(|e| log::warn!("ads: {e}")).ok();
    let sound = Speaker::new(mixer);
    let mut loud = s.volume;
    h.visit.likes = s.likes;
    h.bests(s.bests);
    h.stubs(s.stubs);
    let level = |v: f64, l: &crate::visit::Likes| (v / 100.).clamp(0., 1.) as f32 * (l.sounds as f32 / 10.).powf(1.4);
    sound.mix.lock().volume = level(loud, &s.likes);

    let (mut quality, mut size) = (if crawl.is_some() { 0 } else { s.quality }, (0, 0));
    let (mut hint, mut skip, mut pointer, mut seated, mut sat) = (None, false, None, None, None);
    let (mut last, mut hold, mut open) = (Instant::now(), false, false);
    let (mut slow, mut counted) = (0u32, 0u32);
    // (a bit smaller and stretched, before anything's left out of the picture)
    let mut shrink = 1f32;
    let (mut timed, mut frames, mut worst) = (Instant::now(), 0u32, Duration::ZERO);
    let (mut eyes, mut pad, mut dressing) = (crate::eyes::Eyes::default(), false, false);
    let (mut typing, mut stepped) = (false, false);
    let (mut since, mut told) = (0f32, Vec::<f32>::new());
    let mut falls = 0;
    'on: loop {
        for t in orders.try_iter().collect::<Vec<_>>() {
            match t {
                Tell::Poster(n, w, hh, b) => h.poster(n, w, hh, &b),
                Tell::Programme(p) => h.programme(p),
                Tell::Pal(w) => h.pal(w),
                Tell::House(a, s) => h.house(a, s),
                Tell::Seat(r, s) => {
                    if let Some((f, _)) = h.visit.ticket.filter(|_| !h.visit.in_seat()) {
                        h.visit.give(f, (r, s));
                    }
                }
                Tell::Type(on) => typing = on,
                Tell::Film(f) => h.film = f,
                Tell::Hold(on) => {
                    hold = on;
                    if let Some(a) = &h.ads {
                        a.pause(on);
                    }
                }
                Tell::Quality(q) => {
                    (quality, shrink) = (q.min(2), 1.);
                    size = (0, 0);
                }
                Tell::Volume(v) => {
                    loud = v;
                    sound.mix.lock().volume = level(loud, &h.visit.likes);
                    if let Some(a) = &h.ads {
                        a.volume(v);
                    }
                }
                Tell::Likes(l) => {
                    h.visit.likes = l;
                    sound.mix.lock().volume = level(loud, &l);
                }
                Tell::Bests(b) => h.bests(b),
                Tell::Stubs(s) => h.stubs(s),
                Tell::Dress => {
                    if let Err(e) = h.table(&packed, false) {
                        log::warn!("craft table: {e}");
                    }
                }
                Tell::Photo(n, b) => {
                    if let Some(d) = &mut h.dress {
                        d.picture(&h.g, n, &b, true);
                    }
                    h.photo = Some((n, b));
                }
                Tell::Close => break 'on,
            }
        }
        // the window may have changed; very big ones are drawn a little smaller and stretched
        let (w, hh) = glass.window();
        if w < 8 || hh < 8 {
            std::thread::sleep(Duration::from_millis(60));
            last = Instant::now();
            continue;
        }
        let k = (if crawl.is_some() { 560. } else { [1500., 2000., 2800.][quality as usize] } / w as f32).min(1.) * shrink;
        let want = ((w as f32 * k) as i32, (hh as f32 * k) as i32);
        if want != size {
            size = want;
            glass.resize(&h.g, w, hh, want.0, want.1)?;
            h.resize(want.0, want.1, quality);
        }
        let now = Instant::now();
        let took = now - last;
        last = now;
        let dt = took.as_secs_f32().min(if crawl.is_some() { 0.12 } else { 0.05 });
        let mut hand = {
            let mut l = hands.lock();
            let c = l.clone();
            // one press is one press
            (l.turn, l.act, l.tap, l.eat, l.back, l.skip, l.click, l.rub, l.jump, l.wave) = ((0., 0.), false, false, false, false, false, false, false, false, false);
            (l.dance, l.clap, l.toss, l.snap) = (false, false, false, false);
            l.typed.clear();
            c
        };
        let looking = h.visit.looking() && h.dress.is_none();
        eyes.poll(hwnd, !hold && !typing && looking, dt, &h.visit.likes, h.visit.look.fov, &mut hand);
        if eyes.pad != pad {
            pad = eyes.pad;
            say(News::Pad(pad));
        }
        if eyes.menu {
            say(News::Menu);
        }
        if hold {
            hand = Hands::default();
        }
        crate::sack::CLOCK.store(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64), std::sync::atomic::Ordering::Relaxed);
        glass.begin(&h.g)?;
        // (one thing going wrong shouldn't stop the film: that frame's skipped, and it's in crash.log)
        let said = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| h.frame(if hold { dt * 0.0001 } else { dt }, &hand, Some(&sound.mix), None, true))) {
            Ok(s) => s,
            Err(_) => {
                falls += 1;
                h.shake_off();
                if falls > 12 {
                    return Err("it keeps falling over".into());
                }
                vec![]
            }
        };
        if frames == 0 {
            falls = 0;
        }
        if hand.snap && h.dress.is_none() {
            use glow::HasContext;
            let mut b = vec![0u8; (size.0 * size.1 * 4) as usize];
            unsafe {
                h.g.gl.pixel_store_i32(glow::PACK_ALIGNMENT, 4);
                h.g.gl.read_pixels(0, 0, size.0, size.1, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut b)));
            }
            b.chunks_exact_mut(4).for_each(|p| p[3] = 255);
            // (drawn upside down for Windows, so its first row's the top one)
            say(News::Snap(size.0 as u32, size.1 as u32, Arc::new(b)));
            h.visit.snapped();
        }
        glass.show(&h.g)?;
        if !open {
            open = true;
            say(News::Open);
        }
        for t in said {
            match t {
                Say::Line(s, d) => say(News::Line(s, d)),
                Say::Ticket(n) => say(News::Ticket(n)),
                Say::Seat(r, s) => say(News::Seat(r, s)),
                Say::Roll => say(News::Roll),
                Say::Stop => say(News::Stop),
                Say::Dressed(w) => say(News::Dressed(w)),
                Say::Photo => say(News::Photo),
                Say::Lights(t) => say(News::Lights(t)),
                Say::Want => say(News::Want),
                Say::Score(n) => say(News::Score(n)),
                Say::Street => break 'on,
                _ => {}
            }
        }
        // where you are, eight times a second while there's anything to tell
        since += took.as_secs_f32();
        if since > 0.12 && h.dress.is_none() {
            let me = h.visit.now(&h.scene.info).write();
            let still = me.len() == told.len() && me.iter().zip(&told).all(|(a, b): (&f32, &f32)| (a - b).abs() < 0.004);
            if !still || since > 4. {
                since = 0.;
                told = me.clone();
                say(News::Me(me));
            }
        }
        let at_table = h.dress.is_some();
        if dressing != at_table {
            dressing = at_table;
            say(News::Dressing(at_table));
        }
        let hn = h.visit.hint.as_ref().filter(|_| !at_table).map(|h| h.1.clone());
        if hn != hint {
            hint = hn.clone();
            say(News::Hint(hn));
        }
        for (now, was, n) in [(h.visit.ads_running(), &mut skip, 0)] {
            if now != *was {
                *was = now;
                if n == 0 {
                    say(News::Skip(now));
                }
            }
        }
        let p = !(h.visit.looking() && h.dress.is_none());
        if pointer != Some(p) {
            pointer = Some(p);
            say(News::Pointer(p));
        }
        let b = matches!(h.visit.mode, crate::visit::Mode::Arcade | crate::visit::Mode::Board);
        if b != stepped {
            stepped = b;
            say(News::Busy(b));
        }
        let st = h.visit.in_seat();
        if sat != Some(st) {
            sat = Some(st);
            say(News::Sat(st));
        }
        let st = h.visit.settled();
        if seated != Some(st) {
            seated = Some(st);
            say(News::Seated(st));
        }
        // how it's going, now and then
        (frames, worst) = (frames + 1, worst.max(took));
        if timed.elapsed() > Duration::from_secs(20) {
            log::info!("cinema: {:.0} a second, slowest {} ms, {}x{}, quality {quality}{}", frames as f32 / timed.elapsed().as_secs_f32(), worst.as_millis(), size.0, size.1, if h.dress.is_some() { ", at the table" } else { "" });
            (timed, frames, worst) = (Instant::now(), 0, Duration::ZERO);
        }
        // can't keep up: draw a little less, by itself
        counted += 1;
        slow += (took > Duration::from_millis(19)) as u32;
        if counted > 150 {
            if slow > 95 && crawl.is_none() && (quality > 0 || shrink > 0.65) {
                if shrink > 0.8 {
                    shrink *= 0.84;
                } else if quality > 0 {
                    (quality, shrink) = (quality - 1, 0.84);
                } else {
                    shrink = 0.6;
                }
                size = (0, 0);
                log::info!("cinema: quality down to {quality}, {:.0}% as sharp", shrink * 100.);
            }
            (counted, slow) = (0, 0);
        }
    }
    sound.mix.lock().quiet();
    if let Some(m) = &h.main {
        m.muffle(false);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trailers_take_turns() {
        let all: Vec<PathBuf> = ["reel-1.mp4", "reel-2.mp4", "reel-3-deep.mp4", "reel-3-lamp.mp4", "reel-4.mp4"].map(PathBuf::from).to_vec();
        let (a, b, c) = (turn(&all, None), turn(&all, None), turn(&all, None));
        for x in [&a, &b] {
            assert_eq!(x.len(), 4, "{x:?}");
            assert_eq!((x[0].as_path(), x[1].as_path(), x[3].as_path()), (all[0].as_path(), all[1].as_path(), all[4].as_path()));
        }
        assert_ne!(a[2], b[2]);
        assert_eq!(a, c);
        assert_eq!(turn(&all[..1], None), all[..1]);
        assert!(turn(&[], None).is_empty());
    }
}
