//! A whole visit with nobody there: follows a list of moves, writes the pictures and the sound to files.
//! cinema-visit FILES OUT.rgb OUT.wav W H FPS FILM STEPS.json POSTERS
use cinema::{film::Projector, gpu, pack::Pack, pals::Word, run::Hall, scene::Reel, show::*, sound::Mixer, visit::*};
use libmpv2_sys as sys;
use parking_lot::Mutex;
use std::ffi::CString;
use std::io::Write;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (w, h, fps): (i32, i32, f32) = (a[4].parse().unwrap(), a[5].parse().unwrap(), a[6].parse().unwrap());
    let mut g = gpu::Gpu::new().unwrap();
    g.cache = std::env::var("CACHE").ok().map(Into::into);
    let pack = Pack::open(&std::path::Path::new(&a[1]).join("cinema.pack")).unwrap();
    let names = [("just out", "no camera copies", [("The Odyssey", 172), ("Spider-Man: Brand New Day", 141), ("Backrooms", 105)]), ("2010s classics", "every night", [("Whiplash", 107), ("Mad Max: Fury Road", 120), ("Inception", 148)]), ("hidden gems", "staff picks", [("Coherence", 89), ("The Fall", 117), ("Sing Street", 106)]), ("xmas nights", "all december", [("Klaus", 96), ("Home Alone", 103), ("Die Hard", 132)])];
    let p = Programme {
        screens: names.iter().map(|(n, t, f)| Screen { name: n.to_string(), note: t.to_string(), films: f.iter().map(|(t, l)| Showing { title: t.to_string(), length: *l, ..Default::default() }).collect() }).collect(),
        foot: "horror night fridays  ·  after midnight sat  ·  anime sunday  ·  90s rental shelf wed".into(),
        day: "wed 23 dec".into(),
        now: 0,
    }.timed(20 * 60 + 41);
    let mut ads: Vec<_> = std::fs::read_dir(&a[1]).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "mp4")).collect();
    ads.sort();
    let mix = Mutex::new(Mixer::new(&pack).unwrap());
    let mut hall = Hall::new(g, &pack, p, ads, &mut |_| {}).unwrap();
    // WEAR: what their own one has on (its json, or "" for never dressed)
    if let Ok(v) = std::env::var("WEAR") {
        hall.wear = serde_json::from_str(&v).ok();
        hall.yours(&pack);
        if std::env::var("STUBS").is_ok() {
            let s = |t: &str, d: &str, p: &str, w: &str| cinema::stubs::Stub { title: t.into(), day: d.into(), place: p.into(), with: w.into() };
            hall.stubs(vec![
                s("Klaus", "Sat 26 Dec 2026", "Screen 4, C3", "alia and mari"), s("The Odyssey", "Fri 25 Dec 2026", "Screen 1, B2", ""), s("Home Alone", "Thu 24 Dec 2026", "Screen 4, D4", "alia"), s("Spider-Man: Brand New Day", "Sun 20 Dec 2026", "Screen 1, C1", "mari"),
                s("Whiplash", "Sat 19 Dec 2026", "Screen 2, C3", ""), s("The Fall", "Sat 12 Dec 2026", "Screen 3, A5", "alia, mari and lx0"),
            ]);
            hall.bests(vec![("alia".into(), 1840, false), ("mari".into(), 1210, false), ("you".into(), 960, true)]);
        }
        hall.weather = std::env::var("SKY").ok().and_then(|v| v.parse().ok());
        if std::env::var("EMPTY").is_ok() {
            hall.crowd = None;
        }
        if std::env::var("XMAS").is_ok() {
            hall.christmas(&pack);
        }
        if hall.wear.is_none() {
            hall.table(&std::path::Path::new(&a[1]).join("cinema.pack"), true).unwrap();
        }
    }
    // stands in for couch's own player: starts out drawing elsewhere, is moved over
    let m = unsafe {
        let m = sys::mpv_create();
        for (k, v) in [("vo", "null"), ("ao", "null"), ("idle", "yes"), ("keep-open", "yes"), ("pause", "yes"), ("terminal", if std::env::var("LOUD").is_ok() { "yes" } else { "no" }), ("msg-level", "all=v")] {
            sys::mpv_set_option_string(m, CString::new(k).unwrap().as_ptr(), CString::new(v).unwrap().as_ptr());
        }
        sys::mpv_initialize(m);
        m
    };
    let run = |c: &[&str]| unsafe {
        let c: Vec<CString> = c.iter().map(|s| CString::new(*s).unwrap()).collect();
        let mut p: Vec<_> = c.iter().map(|s| s.as_ptr()).collect();
        p.push(std::ptr::null());
        sys::mpv_command_async(m, 0, p.as_mut_ptr())
    };
    hall.main = Some(Projector::attach(&hall.g, m, false).unwrap());
    println!("vo to libmpv: {}", unsafe { sys::mpv_set_property_string(m, c"vo".as_ptr(), c"libmpv".as_ptr()) });
    hall.ads = Projector::reel(&hall.g, 0.).ok();
    hall.resize(w, h, std::env::var("Q").ok().and_then(|q| q.parse().ok()).unwrap_or(1));
    for (i, f) in std::fs::read_dir(&a[9]).map(|d| { let mut v: Vec<_> = d.flatten().map(|e| e.path()).collect(); v.sort(); v }).unwrap_or_default().iter().enumerate().take(12) {
        let im = image::open(f).unwrap().into_rgba8();
        hall.poster(i, im.width(), im.height(), im.as_raw());
    }
    hall.settle();
    // STILL: a picture that stands in for the film
    if let Ok(f) = std::env::var("STILL") {
        let m = image::open(f).unwrap().flipv().into_rgba8();
        hall.still = Some(gpu::picture(&hall.g, m.as_raw(), m.width(), m.height(), gpu::Kind::Data, false, true));
    }
    if let Some(n) = std::env::var("SOAK").ok().and_then(|n| n.parse::<f32>().ok()) {
        return soak(&mut hall, &std::path::Path::new(&a[1]).join("cinema.pack"), n * 60., std::env::var("SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(1));
    }
    let out = gpu::Canvas::new(&hall.g, w, h, glow::RGBA8, 0, false);
    let steps: serde_json::Value = serde_json::from_slice(&std::fs::read(&a[8]).unwrap()).unwrap();
    let mut pics = std::io::BufWriter::new(std::fs::File::create(&a[2]).unwrap());
    let mut wav: Vec<f32> = vec![];
    let (dt, per) = (1. / fps, (44100. / fps) as usize);
    let (mut clock, mut rolled) = (0f32, false);
    let slow = std::env::var("REAL").is_ok();
    let mut base = 0f32;
    let mut friends: std::collections::HashMap<String, Vec<f32>> = Default::default();
    let lock = std::env::var("LOCK").is_ok();
    let (mut piece, mut wall, mut last) = ((-1, 0f64), 0.5f64, std::time::Instant::now());
    for s in steps.as_array().unwrap() {
        let f = |k: &str, d: f64| s[k].as_f64().unwrap_or(d) as f32;
        if let Some(v) = s["at"].as_array() {
            let v: Vec<f32> = v.iter().map(|x| x.as_f64().unwrap() as f32).collect();
            if let Some(t) = s["ticket"].as_u64() {
                hall.visit.give(t as usize, (2, 2));
                // (at the machine, buying it is what sends for the film)
                run(&["loadfile", &a[7], "replace"]);
            }
            hall.visit.place(v[0] > 0., glam::vec3(v[1], v[2], v[3]), v[4], v[5]);
        }
        if let Some(c) = s["clock"].as_f64() {
            base = c as f32 - clock;
        }
        if let Some(n) = s["snack"].as_u64() {
            let a = Snack::ALL[n as usize];
            hall.visit.snack = Some((a.0, a.3));
        }
        if let (Some(i), Some(p), Some(c)) = (s["guest"].as_u64(), &hall.scene.people, &mut hall.crowd) {
            c.put(i as usize, &p.joints, &hall.scene.info);
        }
        let n = (f("t", 1.) * fps) as usize;
        // friends: who's here, and where they get to by the end of this step
        let mut going: Vec<(String, Vec<f32>, Vec<f32>)> = vec![];
        for p in s["pals"].as_array().into_iter().flatten() {
            let id = p["id"].as_str().unwrap().to_string();
            if !friends.contains_key(&id) || p["wear"].is_object() {
                hall.pal(Word::In { id: id.clone(), name: p["name"].as_str().unwrap_or(&id).into(), wear: p["wear"].as_object().map(|w| serde_json::to_string(w).unwrap()), photo: None });
            }
            if let Some(t) = p["say"].as_str() {
                hall.pal(Word::Say(id.clone(), t.into()));
            }
            if let Some(to) = p["to"].as_array() {
                let to: Vec<f32> = to.iter().map(|x| x.as_f64().unwrap() as f32).collect();
                let from = friends.get(&id).cloned().unwrap_or(to.clone());
                friends.insert(id.clone(), to.clone());
                going.push((id, from, to));
            }
        }
        // friends at one of tonight's films: which one, who, and where they sit
        if let Some(w) = s["with"].as_array() {
            let (n, mut p) = (w[0].as_u64().unwrap() as usize, hall.show.clone());
            p.screens[n / 3].films[n % 3].with = w[1..].iter().map(|x| (x[0].as_str().unwrap().to_string(), (x[1].as_u64().unwrap() as usize, x[2].as_u64().unwrap() as usize))).collect();
            hall.programme(p);
        }
        if let Some(h) = s["house"].as_array() {
            let v: Vec<f64> = h.iter().map(|x| x.as_f64().unwrap()).collect();
            hall.house(House { on: true, st: [Told::Idle, Told::Show, Told::Film][v[0] as usize], since: v[1] as f32, turn: 0, with: friends.len() }, vec![]);
        }
        let every = f("skip", 1.).max(1.) as usize;
        for i in 0..n {
            let first = i == 0;
            let mut hand = Hands { fwd: f("fwd", 0.), side: f("side", 0.), run: s["run"].as_bool() == Some(true), turn: (f("yaw", 0.) / n as f32, f("pitch", 0.) / n as f32), ..Default::default() };
            if s["play"].as_bool() == Some(true) {
                hand.side = hall.arcade.game.knack();
            }
            hand.act = first && s["do"] == "act";
            hand.eat = first && s["do"] == "eat";
            hand.tap = first && s["do"] == "tap";
            hand.back = first && s["do"] == "back";
            hand.skip = first && s["do"] == "skip";
            if first && s["do"] == "dress" {
                hall.table(&std::path::Path::new(&a[1]).join("cinema.pack"), false).unwrap();
            }
            if let Some(p) = s["point"].as_array() {
                // (a place on the ticket machine's screen, turned into a place in the window)
                let (x, y) = (p[0].as_f64().unwrap() as f32, p[1].as_f64().unwrap() as f32);
                let (c, _, u, v) = SCREEN;
                let q = c + glam::Vec3::Z * -1.62 + u * (x / 900. - 0.5) + v * (0.5 - y / 1400.);
                let l = &hall.visit.look;
                let r = glam::Quat::from_euler(glam::EulerRot::YXZ, l.yaw, l.pitch, 0.).inverse() * (q - l.eye);
                let t = (l.fov.to_radians() / 2.).tan();
                hand.point = Some((r.x / -r.z / t / (w as f32 / h as f32), r.y / -r.z / t));
                hand.click = s["do"] == "click" && i == n / 2;
            }
            hand.jump = first && s["do"] == "jump";
            hand.wave = first && s["do"] == "wave";
            hand.dance = first && s["do"] == "dance";
            hand.clap = first && s["do"] == "clap";
            hand.toss = first && s["do"] == "toss";
            hand.close = s["close"].as_bool() == Some(true);
            cinema::sack::CLOCK.store(((clock + base) * 1000.) as u64, std::sync::atomic::Ordering::Relaxed);
            if i % (fps / 8.).max(1.) as usize == 0 {
                for (id, a, b) in &going {
                    let k = (i + 1) as f32 / n as f32;
                    // (where they are and which way they look slide; the rest just is)
                    let v = b.iter().enumerate().map(|(j, y)| if (1..6).contains(&j) { a[j] + (y - a[j]) * k } else { *y }).collect();
                    hall.pal(Word::At(id.clone(), v));
                }
            }
            // (what won't be looked at isn't drawn)
            hall.blind = i % every != 0 && i + 1 != n;
            let said = hall.frame(dt, &hand, Some(&mix), Some(&out), false);
            for t in said {
                println!("{clock:6.2} {t:?}");
                match t {
                    Say::Ticket(_) => { run(&["loadfile", &a[7], "replace"]); }
                    Say::Roll => { rolled = true; run(&["seek", "0", "absolute"]); run(&["set", "pause", "no"]); }
                    Say::Stop => { run(&["stop"]); }
                    _ => {}
                }
            }
            // LOCK: what's before the film plays slowly enough to keep step with the drawing
            if lock && hall.visit.look.reel == Reel::Ads {
                if let Some(a) = &hall.ads {
                    let (n, at) = (a.get("playlist-pos").unwrap_or(0.) as i32, a.get("time-pos").unwrap_or(0.));
                    if n != piece.0 {
                        piece = (n, 0.);
                    }
                    piece.1 += dt as f64;
                    wall = wall * 0.8 + last.elapsed().as_secs_f64().min(3.) * 0.2;
                    a.speed(((piece.1 + dt as f64 - at) / wall).clamp(0.015, 1.5));
                    if i % 24 == 0 { println!("{clock:6.2} piece {n} at {at:.2}, should be {:.2}", piece.1); }
                }
            }
            last = std::time::Instant::now();
            hall.film.ready = hall.main.as_ref().and_then(|m| m.get("duration")).unwrap_or(0.) > 0.;
            hall.film.shape = hall.main.as_ref().and_then(|m| m.get("video-params/aspect")).unwrap_or(0.) as f32;
            hall.film.ended = rolled && hall.main.as_ref().is_some_and(|m| m.over());
            let mut b = vec![0f32; per * 2];
            mix.lock().render(&mut b);
            // (what's skipped right over isn't in the film of it)
            if every < 999 {
                wav.extend(b);
            }
            clock += dt;
            if i % every == 0 && every < 999 {
                let px = out.read(&hall.g.gl);
                for r in px.chunks_exact(w as usize * 4).rev() {
                    let l: Vec<u8> = r.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
                    pics.write_all(&l).unwrap();
                }
            }
            if slow {
                std::thread::sleep(std::time::Duration::from_secs_f32(dt * 0.2));
            }
        }
        println!("{clock:6.2} mode {:?} stage {:?} hint {:?} at {:?}", hall.visit.mode, hall.visit.stage, hall.visit.hint.as_ref().map(|h| &h.1), hall.visit.look.eye);
        if let Some(n) = s["shot"].as_str() {
            let mut im = image::RgbaImage::from_raw(w as u32, h as u32, out.read(&hall.g.gl)).unwrap();
            image::imageops::flip_vertical_in_place(&mut im);
            image::DynamicImage::from(im).to_rgb8().save(n).unwrap();
        }
    }
    // the film goes back where it came from before the cinema shuts
    println!("vo back: {}", unsafe { sys::mpv_set_property_string(m, c"vo".as_ptr(), c"null".as_ptr()) });
    hall.main = None;
    println!("gl error {:x}", unsafe { glow::HasContext::get_error(&*hall.g.gl) });
    let mut o = vec![];
    for (k, v) in [(b"RIFF".as_slice(), (36 + wav.len() * 2) as u32), (b"WAVEfmt ", 16)] { o.extend(k); o.extend(v.to_le_bytes()); }
    o.extend([1u8, 0, 2, 0]); o.extend(44100u32.to_le_bytes()); o.extend((44100u32 * 4).to_le_bytes()); o.extend([4u8, 0, 16, 0]); o.extend(b"data"); o.extend((wav.len() as u32 * 2).to_le_bytes());
    for s in wav { o.extend(((s * 32767.) as i16).to_le_bytes()); }
    std::fs::write(&a[3], o).unwrap();
    unsafe { sys::mpv_terminate_destroy(m) };
}

/// Somebody who presses everything, with friends who do too: minutes of it, nothing drawn, to see what falls over
fn soak(hall: &mut Hall, pack: &std::path::Path, long: f32, seed: u64) {
    let mut r = fastrand::Rng::with_seed(seed);
    let (mut t, mut hand, mut left) = (0f32, Hands::default(), 0f32);
    let mut pals: Vec<(String, Vec<f32>, Vec<f32>)> = vec![];
    let mut house = 0;
    let (mut busy, mut most, mut pace) = (0f32, 0f32, (0.0166f32, 0f32));
    let mut did: std::collections::BTreeMap<String, u32> = Default::default();
    hall.blind = true;
    while t < long {
        // (a quick computer, an ordinary one, a slow one, for a while each; and a hitch now and then)
        pace.1 -= 0.016;
        if pace.1 < 0. {
            pace = ([0.004, 0.0166, 0.0166, 0.033, 0.05, 0.12][r.usize(0..6)], 1. + r.f32() * 12.);
        }
        let dt = match r.u8(0..20) { 0 => 0.05, 1 => 0.001, 2 => 0.12, _ => pace.0 * (0.8 + 0.4 * r.f32()) };
        (hand.act, hand.tap, hand.eat, hand.back, hand.skip, hand.click, hand.jump, hand.wave) = (false, false, false, false, false, false, false, false);
        (hand.dance, hand.clap, hand.toss, hand.press, hand.dpad, hand.rub, hand.snap) = (false, false, false, false, (0, 0), false, false);
        left -= dt;
        if left < 0. {
            left = r.f32() * r.f32() * 5.;
            (hand.fwd, hand.side, hand.run) = (r.i8(-1..=1) as f32, r.i8(-1..=1) as f32, r.bool());
            if r.u8(0..3) > 0 { (hand.fwd, hand.side) = (1., 0.); }
            hand.turn = ((r.f32() - 0.5) * 0.12, (r.f32() - 0.5) * 0.02);
            if r.u8(0..4) == 0 { hand.turn = (0., 0.); }
            (hand.close, hand.down) = (r.u8(0..6) == 0, r.bool());
        }
        hand.typed = if r.u8(0..90) == 0 { ["a", "\u{8}", "WWWWWWWWWW", "ش", "!"][r.usize(0..5)].into() } else { String::new() };
        hand.stick = (r.f32() * 2. - 1., r.f32() * 2. - 1.);
        // (it's good at the machine, half the time)
        if hall.visit.mode == Mode::Arcade && left > 1. {
            hand.side = hall.arcade.game.knack();
        }
        hand.point = (!hall.visit.looking() || hall.dress.is_some()).then(|| (r.f32() * 2. - 1., r.f32() * 2. - 1.));
        match r.u16(0..900) {
            0..=24 => hand.act = true, 25..=34 => hand.tap = true, 35..=40 => hand.eat = true, 41..=43 => hand.back = true, 44 => hand.skip = true,
            45..=80 => hand.click = true, 81..=84 => hand.jump = true, 85..=88 => hand.wave = true, 89..=91 => hand.dance = true, 92..=94 => hand.clap = true,
            95..=104 => hand.toss = true, 105..=108 => hand.press = true, 109..=114 => hand.dpad = (r.i32(-1..=1), r.i32(-1..=1)),
            // friends come and go, and are all over the place
            115 if pals.len() < 6 => {
                let id = format!("p{}", r.u8(0..12));
                if !pals.iter().any(|p| p.0 == id) {
                    hall.pal(Word::In { id: id.clone(), name: ["alia", "", "a name that goes on and on and on", "م"][r.usize(0..4)].into(), wear: None, photo: None });
                    pals.push((id, vec![0.; 16], vec![0.; 16]));
                }
            }
            116 if !pals.is_empty() && r.bool() => { let p = pals.remove(r.usize(0..pals.len())); hall.pal(if r.bool() { Word::Off(p.0) } else { Word::Gone(p.0) }); }
            117 if !pals.is_empty() => hall.pal(Word::Say(pals[r.usize(0..pals.len())].0.clone(), "x".repeat(r.usize(0..160)))),
            118 => { house = r.usize(0..4); }
            119 if r.u8(0..6) == 0 => { hall.visit.give(r.usize(0..12), (r.usize(0..4), r.usize(0..5))); }
            120 if r.u8(0..8) == 0 => { hall.film.ended = !hall.film.ended; }
            121 => { hall.film.ready = r.u8(0..5) > 0; hall.film.paused = r.u8(0..5) == 0; }
            122 if r.u8(0..10) == 0 => { let l = &mut hall.visit.likes; (l.mouse, l.flip, l.wide, l.bob) = (r.u8(1..10), r.bool(), r.u8(0..3), r.bool()); }
            123 if r.u8(0..12) == 0 && hall.dress.is_none() => hall.table(pack, true).unwrap(),
            124 if r.u8(0..40) == 0 => hall.resize(r.i32(8..900), r.i32(8..700), r.u8(0..3)),
            _ => {}
        }
        for (id, from, to) in &mut pals {
            if r.u8(0..70) == 0 {
                *from = to.clone();
                let you = hall.visit.look.eye;
                *to = vec![r.bool() as u8 as f32, you.x + r.f32() * 6. - 3., [0., 0., 0.4, 1.2][r.usize(0..4)], you.z + r.f32() * 6. - 3., r.f32() * 6.3 - 3.1, r.f32() - 0.5, (r.u8(0..5) == 0) as u8 as f32,
                    r.u8(0..8) as f32, r.u8(0..8) as f32, r.i8(-1..12) as f32, r.f32(), r.f32(), r.i8(-1..12) as f32, r.u8(0..7) as f32, r.u8(0..8) as f32, r.u8(0..8) as f32];
                // (and once in a while something that makes no sense at all)
                if r.u8(0..30) == 0 { let i = r.usize(0..16); to[i] = [1e30, -1e30, -5., 1e9, 300.][r.usize(0..5)]; }
                if r.u8(0..60) == 0 { to.truncate(r.usize(0..16)); }
            }
            if r.u8(0..8) == 0 {
                hall.pal(Word::At(id.clone(), to.clone()));
            }
        }
        if house > 0 && r.u8(0..60) == 0 {
            hall.house(House { on: true, st: [Told::Idle, Told::Show, Told::Film][house - 1], since: r.f32() * 90., turn: r.usize(0..5), with: pals.len() }, vec![(r.usize(0..4), r.usize(0..5))]);
        }
        cinema::sack::CLOCK.store((t * 1000.) as u64 + 1_798_265_511_000, std::sync::atomic::Ordering::Relaxed);
        for s in hall.frame(dt, &hand, None, None, false) {
            let k = format!("{s:?}");
            *did.entry(k.split(['(', ' ']).next().unwrap().to_string()).or_default() += 1;
            if matches!(s, Say::Street) { hall.visit.place(false, glam::vec3(0., 0., -2.), 0., 0.); }
        }
        *did.entry(if hall.dress.is_some() { "~table".into() } else { format!("~{:?}", hall.visit.mode) }).or_default() += 1;
        // (being taken somewhere always ends)
        busy = if matches!(hall.visit.mode, Mode::Moving | Mode::Doorway) && hall.dress.is_none() { busy + dt } else { 0. };
        most = most.max(busy);
        assert!(busy < 40., "stuck going somewhere at {:?}, {}, hint {:?}", hall.visit.look.eye, hall.visit.look.in_room, hall.visit.hint);
        let e = hall.visit.look.eye;
        assert!(e.is_finite() && e.length() < 80. && hall.visit.look.yaw.is_finite(), "lost at {e:?}, {:?}, after {t}", hall.visit.mode);
        t += dt;
    }
    println!("seed {seed}: {:.0} minutes, taken somewhere for {most:.1} s at most. {did:?}", t / 60.);
}
