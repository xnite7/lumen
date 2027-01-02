//! "Try it": a few made-up scenes, so you can see what your lights do without a film.
use crate::picture::{Picture, Seen, H, W};
use crate::show::Mood;
use std::time::Instant;

/// how long it goes on for, in seconds
pub const LONG: f32 = 15.;

/// A sunset over the sea, the deep, a fire, a city at night, and a lamp at the end
pub fn eye() -> impl FnMut() -> (Mood, Seen) + Send {
    let t0 = Instant::now();
    move || {
        let t = t0.elapsed().as_secs_f32();
        if t > LONG - 3. {
            return (Mood::Paused, Seen::Same);
        }
        (Mood::Film, Seen::Picture(scene(t)))
    }
}

pub fn scene(t: f32) -> Picture {
    let mix = |a: [f32; 3], b: [f32; 3], k: f32| -> [f32; 3] { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k.clamp(0., 1.)) };
    let px = (0..W * H)
        .map(|i| {
            let (x, y) = ((i % W) as f32 / W as f32, (i / W) as f32 / H as f32);
            let wave = |f: f32, s: f32| ((x * f + t * s).sin() * 0.5 + 0.5) * ((y * 5. - t * s * 0.7).cos() * 0.5 + 0.5);
            match (t / 3.) as u32 {
                0 => {
                    let sun = (-((x - 0.3 - t * 0.05).powi(2) * 9. + (y - 0.45).powi(2) * 14.)).exp();
                    mix(mix([0.35, 0.05, 0.16], [0.03, 0.03, 0.14], y * 1.3), [1., 0.42, 0.06], sun)
                }
                1 => mix([0.0, 0.03, 0.16], [0.02, 0.42, 0.5], wave(7., 1.3)),
                2 => mix([0.14, 0.01, 0.], [1., 0.33, 0.03], (wave(13., 5.) * 0.7 + 0.45 * (t * 11.).sin().abs() * 0.5) * y * 1.5),
                _ => mix([0.01, 0.005, 0.03], if x < 0.5 { [0.75, 0.02, 0.42] } else { [0.03, 0.12, 0.85] }, wave(9., 1.7) * 1.2),
            }
        })
        .collect();
    Picture { px }
}
