//! Films the dolls: cinema-reel PACK SCRIPT.json OUT.rgb W H FPS [first last]
//! script: {"room":0,"len":12,"cam":[[t, x,y,z, tx,ty,tz, fov]...],"dolls":[{"at":[x,z],"yaw":0,"do":[[t,"wave"],[t,"go",x,z],...]}]}
use cinema::{doll::{Cloth, Wear, hex}, gpu, pack::Pack, sack::{Act, Sack}, scene::*};
use glam::{Vec3, vec3};
use serde_json::Value;
use std::io::Write;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize, d: f32| a.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (w, h, fps) = (n(4, 1280.) as i32, n(5, 720.) as i32, n(6, 30.));
    let s: Value = serde_json::from_slice(&std::fs::read(&a[2]).unwrap()).unwrap();
    let mut g = gpu::Gpu::new().unwrap();
    g.cache = std::env::var("CACHE").ok().map(Into::into);
    let pack = Pack::open(a[1].as_ref()).unwrap();
    let mut sc = Scene::load(&g, &pack, &mut |_| {}).unwrap();
    sc.resize(&g, w, h, n(9, 2.) as u8);
    let out = gpu::Canvas::new(&g, w, h, glow::RGBA8, 0, false);
    let f = |v: &Value| v.as_f64().unwrap_or(0.) as f32;
    let room = f(&s["room"]) > 0.;
    let len = f(&s["len"]);
    if std::env::var("SEATS").is_ok() {
        for (i, p) in sc.info.spots.iter().enumerate() {
            println!("{i} {p:?}");
        }
    }
    let (first, last) = (n(7, 0.) as usize, n(8, len * fps) as usize);
    let people = sc.people.as_ref().unwrap();
    let mut wear = Wear::default();
    wear.decal = Some((people.logo, [0., 0.715, 0.165, 0.165 * people.logo.h as f32 / people.logo.w as f32]));
    // a friend, dressed differently
    let mut other = Wear { decal: None, ..wear.clone() };
    for (n, c, h) in [("skin", Cloth::Knit, "d9bf98"), ("yarn", Cloth::Wool, "a4481c"), ("shirt", Cloth::Cotton, "27374f"), ("trim", Cloth::Rib, "d8a13c"), ("trousers", Cloth::Cord, "6b4a2c"), ("patch", Cloth::Denim, "4a6a94"), ("shoe", Cloth::Felt, "2b2622"), ("button", Cloth::Shiny, "7a1f1a"), ("button2", Cloth::Shiny, "15110f"), ("mouth", Cloth::Wool, "3a1a14")] {
        other.of.insert(n.into(), (c, hex(h)));
    }
    let wear = [std::sync::Arc::new(wear), std::sync::Arc::new(other)];
    let mut dolls: Vec<(Sack, Vec<Value>, f32)> = s["dolls"].as_array().unwrap().iter().enumerate().map(|(i, d)| (Sack::new(&people.joints, vec3(f(&d["at"][0]), 0., f(&d["at"][1])), f(&d["yaw"]), if d["wear"].is_object() { let mut w = Wear::read(&d["wear"]); if d["wear"]["decal"].as_bool() == Some(true) { w.decal = wear[0].decal; } std::sync::Arc::new(w) } else { wear[d["wear"].as_u64().unwrap_or(0) as usize].clone() }, 7 + i as u64), d["do"].as_array().cloned().unwrap_or_default(), f(&d["floor"]))).collect();
    let cam: Vec<Vec<f32>> = s["cam"].as_array().unwrap().iter().map(|c| c.as_array().unwrap().iter().map(f).collect()).collect();
    let mut file = std::io::BufWriter::new(std::fs::File::create(&a[3]).unwrap());
    let t0 = std::time::Instant::now();
    let mix = std::cell::RefCell::new(cinema::sound::Mixer::new(&pack).unwrap());
    let mut wav: Vec<f32> = vec![];
    let mut heard = vec![];
    let every = std::env::var("EVERY").ok().and_then(|v| v.parse().ok()).unwrap_or(1usize);
    for i in 0..last {
        let t = i as f32 / fps;
        let mut guests = vec![];
        let k = cam.windows(2).find(|c| t < c[1][0]).map(|c| { let u = ((t - c[0][0]) / (c[1][0] - c[0][0])).clamp(0., 1.); let u = u * u * (3. - 2. * u); c[0].iter().zip(&c[1]).map(|(a, b)| a + (b - a) * u).collect::<Vec<_>>() }).unwrap_or_else(|| if t < cam[0][0] { cam[0].clone() } else { cam[cam.len() - 1].clone() });
        let eye = vec3(k[1], k[2], k[3]);
        for (d, todo, floor) in &mut dolls {
            while let Some(x) = todo.first().filter(|x| f(&x[0]) <= t).cloned() {
                todo.remove(0);
                let v = |j: usize| f(&x[j]);
                match x[1].as_str().unwrap() {
                    "go" => { d.act = Act::Stand; d.go = Some(vec3(v(2), 0., v(3))) }
                    "pace" => d.pace = v(2),
                    "look" => d.look = Some(vec3(v(2), v(3), v(4))),
                    "lens" => d.look = Some(eye),
                    "away" => d.look = None,
                    "stand" => d.do_(Act::Stand),
                    "wave" => d.do_(Act::Wave),
                    "hop" => d.do_(Act::Hop(v(2) as u8)),
                    "hide" => d.do_(Act::Hide),
                    "shy" => d.do_(Act::Shy),
                    "up" => d.do_(Act::Up),
                    "sit" => d.do_(Act::Sit(v(2))),
                    "munch" => d.do_(Act::Munch(v(2))),
                    "doze" => d.do_(Act::Doze(v(2))),
                    o => panic!("{o}"),
                }
            }
            d.step(1. / fps, *floor);
            for (fx, v) in d.noise.drain(..) {
                let dir = (vec3(k[4], k[5], k[6]) - eye).normalize();
                let l = Look { eye, yaw: (-dir.x).atan2(-dir.z), ..Default::default() };
                let (v, pan) = cinema::crowd::heard(&l, v, d.at + Vec3::Y * *floor);
                heard.push(format!("{t:.2} {fx:?} {v:.3}"));
                mix.borrow_mut().play(fx, v, pan);
            }
            guests.push(d.guest(*floor));
        }
        let mut b = vec![0f32; (44100. / fps) as usize * 2];
        mix.borrow_mut().place(room, if room { 0.35 } else { 0. });
        mix.borrow_mut().render(&mut b);
        wav.extend(b);
        if i < first || i % every != 0 {
            continue;
        }
        let d = (vec3(k[4], k[5], k[6]) - eye).normalize();
        let look = Look { in_room: room, eye, yaw: (-d.x).atan2(-d.z), pitch: d.y.asin(), fov: k[7], t, guests, booth: s["booth"].as_f64().map(|v| Vec3::splat(v as f32)), taken: s["taken"].as_array().map_or(vec![], |v| v.iter().map(|i| i.as_u64().unwrap() as usize).collect()), bucket: s["bucket"].as_u64().map(|i| (dolls[i as usize].0.lap(), 0.9)), house: s["house"].as_f64().unwrap_or(1.) as f32, foot: s["house"].as_f64().unwrap_or(1.) as f32, spill: s["spill"].as_array().map_or([Vec3::ZERO; 3], |v| [0, 1, 2].map(|i| { let q = 1. + 0.25 * (t * 1.7 + i as f32).sin() + 0.12 * (t * 5.3).sin(); vec3(f(&v[0]), f(&v[1]), f(&v[2])) * q })), exposure: if room { 1.3 } else { 1.06 }, ..Default::default() };
        sc.draw(&g, &look, None, Some(&out), false);
        let px = out.read(&g.gl);
        let row = w as usize * 4;
        for y in (0..h as usize).rev() {
            let line: Vec<u8> = px[y * row..(y + 1) * row].chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
            file.write_all(&line).unwrap();
        }
        if i % 30 == 0 {
            eprintln!("{i}/{last} {:?} {:?} err {:x}", t0.elapsed(), sc.drawn, unsafe { glow::HasContext::get_error(&*g.gl) });
        }
    }
    std::fs::write(format!("{}.heard", a[3]), heard.join("\n")).unwrap();
    std::fs::write(format!("{}.f32", a[3]), wav.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap();
}
