//! Draws one view of the cinema to a picture (for checking it on a machine with no screen).
//! cinema-shot PACK OUT W H room x y z yaw pitch fov t
use cinema::{gpu, pack::Pack, scene::*};
fn main() {
    env_log();
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize, d: f32| a.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (w, h) = (n(3, 1280.) as i32, n(4, 720.) as i32);
    let t0 = std::time::Instant::now();
    let mut g = gpu::Gpu::new().unwrap();
    g.cache = std::env::var("CACHE").ok().map(Into::into);
    println!("{} aniso {} samples {}", g.renderer, g.aniso, g.samples);
    let p = Pack::open(a[1].as_ref()).unwrap();
    let mut s = Scene::load(&g, &p, &mut |_| {}).unwrap();
    println!("loaded in {:?}", t0.elapsed());
    s.resize(&g, w, h, 2);
    let out = gpu::Canvas::new(&g, w, h, glow::RGBA8, 0, false);
    let k = Look { in_room: n(5, 0.) > 0., eye: glam::vec3(n(6, 0.), n(7, 1.63), n(8, -1.)), yaw: n(9, 0.), pitch: n(10, 0.), fov: n(11, 62.), t: n(12, 1.), ..Default::default() };
    let t1 = std::time::Instant::now();
    s.draw(&g, &k, None, Some(&out), false);
    let px = out.read(&g.gl);
    println!("drawn in {:?}, {:?} calls/triangles, error {:x}", t1.elapsed(), s.drawn, unsafe { glow::HasContext::get_error(&*g.gl) });
    let mut im = image::RgbaImage::from_raw(w as u32, h as u32, px).unwrap();
    image::imageops::flip_vertical_in_place(&mut im);
    image::DynamicImage::from(im).to_rgb8().save(&a[2]).unwrap();
}
fn env_log() {}
