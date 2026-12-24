//! Pictures of single things for the fitting card: cinema-pics PACK LIST.json OUTDIR SIZE
//! list: [{"name":"tee","wear":{..},"empty":true,"rest":true,"yaw":0.2,"cam":[x,y,z,tx,ty,tz,fov]}]  writes name.k and name.w (floats, on black and on white)
use cinema::{doll::Wear, gpu, pack::Pack, sack::Sack, scene::*};
use glam::{Mat4, Vec3, vec3};
use serde_json::Value;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let size: i32 = a[4].parse().unwrap();
    let list: Value = serde_json::from_slice(&std::fs::read(&a[2]).unwrap()).unwrap();
    let mut g = gpu::Gpu::new().unwrap();
    g.cache = std::env::var("CACHE").ok().map(Into::into);
    let pack = Pack::open(a[1].as_ref()).unwrap();
    let mut sc = Scene::load(&g, &pack, &mut |_| {}).unwrap();
    let f = |v: &Value| v.as_f64().unwrap_or(0.) as f32;
    let out = gpu::Canvas::new(&g, 64, 64, glow::RGBA8, 0, false);
    let mut was = (0, 0);
    for p in list.as_array().unwrap() {
        let wide = p["wide"].as_f64().unwrap_or(1.) as f32;
        let s = ((size as f32 * wide) as i32, size);
        if s != was {
            sc.resize(&g, s.0, s.1, 2);
            was = s;
        }
        let people = sc.people.as_ref().unwrap();
        let mut w = Wear::read(&p["wear"]);
        w.empty = p["empty"].as_bool() == Some(true);
        if p["wear"]["decal"].as_bool() == Some(true) {
            w.decal = Some((people.logo, [0., 0.715, 0.165, 0.165 * people.logo.h as f32 / people.logo.w as f32]));
        }
        let mut d = Sack::new(&people.joints, Vec3::ZERO, f(&p["yaw"]), std::sync::Arc::new(w), 5);
        let c: Vec<f32> = p["cam"].as_array().unwrap().iter().map(f).collect();
        let eye = vec3(c[0], c[1], c[2]);
        d.look = Some(eye);
        d.step(1. / 30., 0.);
        for _ in 0..45 {
            d.step(1. / 30., 0.);
        }
        let mut who = d.guest(0.);
        if p["rest"].as_bool() == Some(true) {
            who.bones = [Mat4::from_rotation_y(f(&p["yaw"])); 16];
            who.sway = [Vec3::ZERO; 2];
        }
        if let Some(m) = p["mouth"].as_array() {
            who.mouth = [f(&m[0]), f(&m[1]), f(&m[2]), 0.];
        }
        let dir = (vec3(c[3], c[4], c[5]) - eye).normalize();
        for (n, v) in [("k", 0.), ("w", 1.)] {
            let look = Look { booth: Some(Vec3::splat(v)), eye, yaw: (-dir.x).atan2(-dir.z), pitch: dir.y.asin(), fov: c[6], guests: vec![who.clone()], ..Default::default() };
            sc.draw(&g, &look, None, Some(&out), false);
            let px = sc.plain(&g);
            std::fs::write(format!("{}/{}.{n}", a[3], p["name"].as_str().unwrap()), px.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap();
        }
    }
}
