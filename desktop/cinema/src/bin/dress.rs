//! The craft table, filmed: cinema-dress PACK SCRIPT.json OUT.rgb W H FPS [first last]
//! script: {"len":6,"page":3,"wear":{..},"do":[[0.5,"point",x,y],[0.6,"click"],[1.0,"down"],[2.0,"up"],[2.5,"type","hey"],[3,"on","Ball(4)"],[4,"pad",1,0],[4.1,"press"],[5,"back"]]}
//! ("on" goes to a thing by name and clicks it)
use cinema::{dress::{Box_, Dress}, gpu, pack::Pack, paint::Fonts, sound::Fx, visit::{Hands, Say}};
use serde_json::Value;
use std::io::Write;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize, d: i32| a.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (w, h, fps) = (n(4, 960), n(5, 540), n(6, 30));
    let s: Value = serde_json::from_slice(&std::fs::read(&a[2]).unwrap()).unwrap();
    let every: i32 = std::env::var("EVERY").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    let mut g = gpu::Gpu::new().unwrap();
    g.cache = std::env::var("CACHE").ok().map(Into::into);
    let pack = Pack::open(a[1].as_ref()).unwrap();
    let t0 = std::time::Instant::now();
    let people = cinema::doll::Wardrobe::load(&g, &pack).unwrap();
    let b = Box_::open(&pack).unwrap();
    eprintln!("unpacked {:?}", t0.elapsed());
    let mut d = Dress::new(&g, b, &Fonts::new(&pack).unwrap(), &people, s.get("wear")).unwrap();
    eprintln!("ready {:?}", t0.elapsed());
    d.open(s["page"].as_u64().unwrap_or(3) as usize);
    if let Some(p) = s["photo"].as_str() {
        let m = image::open(p).unwrap().resize_to_fill(512, 512, image::imageops::FilterType::Triangle).into_rgba8();
        d.picture(&g, 512, m.as_raw(), false);
    }
    d.resize(&g, w, h, 2);
    let out = gpu::Canvas::new(&g, w, h, glow::RGBA8, 0, false);
    let len = (s["len"].as_f64().unwrap_or(4.) * fps as f64) as i32;
    let (first, last) = (n(7, 0), n(8, len).min(len));
    let mut f = std::fs::File::create(&a[3]).unwrap();
    let mut hands = Hands { point: Some((0.45, 0.1)), ..Default::default() };
    let (mut done, mut heard) = (0, vec![]);
    let list = s["do"].as_array().cloned().unwrap_or_default();
    let num = |v: &Value| v.as_f64().unwrap_or(0.) as f32;
    let mixer = cinema::sound::Mixer::new(&pack).map(parking_lot::Mutex::new).unwrap();
    let mut wav: Vec<f32> = vec![];
    // GLIDE: the pointer's seen, and moves the way a hand does
    let glide = std::env::var("GLIDE").is_ok();
    let mut way: Option<((f32, f32), (f32, f32), f32, bool)> = None;
    for i in 0..last {
        let t = i as f32 / fps as f32;
        (hands.click, hands.press, hands.back, hands.rub, hands.dpad) = (false, false, false, false, (0, 0));
        hands.typed.clear();
        while done < list.len() && num(&list[done][0]) <= t {
            let e = &list[done];
            done += 1;
            match e[1].as_str().unwrap_or("") {
                "point" => hands.point = Some((num(&e[2]), num(&e[3]))),
                "click" => { hands.click = true; hands.down = true }
                "down" => { hands.click = true; hands.down = true }
                "up" => hands.down = false,
                "type" => hands.typed = e[2].as_str().unwrap_or("").into(),
                "rub" => hands.rub = true,
                "pad" => hands.dpad = (num(&e[2]) as i32, num(&e[3]) as i32),
                "press" => hands.press = true,
                "back" => hands.back = true,
                k @ ("on" | "over") => {
                    let name = e[2].as_str().unwrap_or("");
                    let Some((_, r)) = d.spots().into_iter().find(|s| format!("{:?}", s.0) == name) else { eprintln!("no {name} here"); continue };
                    let v = if w as f32 / h as f32 >= 16. / 9. { (4.36 * 9. / 16. * w as f32 / h as f32, 4.36 * 9. / 16.) } else { (4.36, 4.36 * h as f32 / w as f32) };
                    let to = ((r[0] + r[2]) / v.0, (r[1] + r[3]) / v.1);
                    if glide {
                        way = Some((hands.point.unwrap_or((0., 0.)), to, 0., k == "on"));
                        continue;
                    }
                    hands.point = Some(to);
                    hands.click = k == "on";
                    hands.down = false;
                }
                k => eprintln!("? {k}"),
            }
        }
        if hands.click && glide {
            hands.down = true;
        } else if glide && list.get(done.max(1) - 1).is_none_or(|e| e[1] != "down" && e[1] != "point") {
            hands.down = false;
        }
        if let Some((a, b, k, click)) = &mut way {
            *k = (*k + 1. / fps as f32 / 0.42).min(1.);
            let e = *k * *k * (3. - 2. * *k);
            let arc = (e * std::f32::consts::PI).sin() * 0.05;
            hands.point = Some((a.0 + (b.0 - a.0) * e + arc * (b.1 - a.1), a.1 + (b.1 - a.1) * e + arc * (a.0 - b.0)));
            if *k >= 1. {
                hands.click = *click;
                way = None;
            }
        }
        for s in d.step(&g, &people, 1. / fps as f32, &hands) {
            match s {
                Say::Sound(x, v, p) => { let _: Fx = x; heard.push(format!("{t:.2} {x:?} {v:.2} {p:.2}")); mixer.lock().play(x, v, p) }
                s => eprintln!("{t:.2} {s:?}"),
            }
        }
        let mut b = vec![0f32; 44100 / fps as usize * 2];
        mixer.lock().render(&mut b);
        wav.extend(b);
        if i < first || (i - first) % every != 0 {
            continue;
        }
        d.draw(&g, &people, Some(&out), false);
        let px = out.read(&g.gl);
        let mut o = Vec::with_capacity((w * h * 3) as usize);
        for r in px.chunks_exact(w as usize * 4).rev() {
            for q in r.chunks_exact(4) {
                o.extend_from_slice(&q[..3]);
            }
        }
        if let Some((x, y)) = hands.point.filter(|_| glide) {
            // an arrow
            let (px, py, s) = ((x + 1.) / 2. * w as f32, (1. - y) / 2. * h as f32, h as f32 / 720.);
            let shape = [(0., 0.), (0., 17.), (4.2, 13.2), (7.0, 19.6), (9.6, 18.4), (6.8, 12.2), (12.4, 12.0)];
            let within = |x: f32, y: f32| { let mut c = false; let n = shape.len(); for i in 0..n { let (a, b) = (shape[i], shape[(i + n - 1) % n]); if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 { c = !c } } c };
            for j in -2..(24. * s) as i32 {
                for i in -2..(16. * s) as i32 {
                    let (qx, qy) = (px as i32 + i, py as i32 + j);
                    if qx < 0 || qy < 0 || qx >= w || qy >= h { continue }
                    let near = |r: f32| { let mut n = 0; for a in 0..3 { for b in 0..3 { n += within((i as f32 + a as f32 / 3.) / s * (1. + r), (j as f32 + b as f32 / 3.) / s * (1. + r)) as i32 } } n as f32 / 9. };
                    let (u, v) = (i as f32 / s, j as f32 / s);
                    let edge = [(1.3, 0.), (-1.3, 0.), (0., 1.3), (0., -1.3), (1., 1.), (-1., -1.), (1., -1.), (-1., 1.)].iter().any(|(a, b)| within(u + a, v + b));
                    let k = near(0.);
                    let at = ((qy * w + qx) * 3) as usize;
                    for c in 0..3 {
                        let base = if edge { 20. } else { o[at + c] as f32 };
                        o[at + c] = (base + (245. - base) * k) as u8;
                    }
                }
            }
        }
        f.write_all(&o).unwrap();
        if i % 30 == 0 {
            eprintln!("{i}/{last} {:?} err {}", t0.elapsed(), unsafe { glow::HasContext::get_error(&*g.gl) });
        }
    }
    std::fs::write(format!("{}.heard", a[3]), heard.join("\n")).unwrap();
    std::fs::write(format!("{}.f32", a[3]), wav.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap();
}
