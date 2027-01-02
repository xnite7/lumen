//! What a room would do with a film, for looking at without the lights.
//! in: raw bgra frames (w h fps, and when it's paused / the credits start, in seconds: 0 for never) on stdin.
//! out: for every frame, what each light is, as bytes: 132 keys, 7 on the mouse, 12 round the mat, then the lamps (x,y,z each).
use couch_lights::{
    picture::{Part, Picture},
    show::{Feel, Mood, Options, Show, Spot},
};
use std::io::{Read, Write};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a[i].parse::<f32>().unwrap();
    let (w, h, fps, pause, credits) = (n(0) as usize, n(1) as usize, n(2), n(3), n(4));
    let feel = match a[5].as_str() {
        "calm" => Feel::Calm,
        "vivid" => Feel::Vivid,
        _ => Feel::Film,
    };
    let key = |x: f32, y: f32| Spot::new(0.03 + x * 0.94, 0.4 + y * 0.52, 0.075);
    let mut spots: Vec<Spot> = (0..132).map(|i| key((i % 22) as f32 / 21., (i / 22) as f32 / 5.)).collect();
    spots.extend((0..7).map(|i| Spot::new(0.88, 0.55 + i as f32 / 6. * 0.35, 0.12)));
    spots.extend((0..12).map(|i| {
        let t = i as f32 / 11. * 3.;
        let (x, y) = if t < 1. { (1., t) } else if t < 2. { (2. - t, 1.) } else { (0., 3. - t) };
        Spot::new(0.08 + x * 0.84, 0.3 + y * 0.62, 0.11)
    }));
    for l in &a[6..] {
        let p: Vec<f32> = l.split(',').map(|v| v.parse().unwrap()).collect();
        spots.push(Spot::room(p[0], p[1], p[2]));
    }
    let mut show = Show::new(Options { feel, ..Default::default() });
    let mut f = vec![0u8; w * h * 4];
    let (mut i, mut cuts) = (0u32, 0);
    let (mut inp, mut out) = (std::io::stdin().lock(), std::io::BufWriter::new(std::io::stdout().lock()));
    while inp.read_exact(&mut f).is_ok() {
        let t = i as f32 / fps;
        let m = if pause > 0. && t >= pause && t < pause + 4. {
            Mood::Paused
        } else if credits > 0. && t >= credits {
            Mood::Credits
        } else {
            Mood::Film
        };
        let p = (m != Mood::Paused).then(|| Picture::bgra(&f, w, h, w * 4, Part::ALL)).flatten();
        show.step(1. / fps, p, m);
        cuts += show.cut() as u32;
        for s in &spots {
            // (as light, 16 bits: they're drawn as light)
            let l = show.look().at(s);
            for c in l.rgb {
                out.write_all(&(((c * l.level.powf(2.2)).clamp(0., 1.) * 65535.).round() as u16).to_le_bytes()).unwrap();
            }
        }
        i += 1;
    }
    eprintln!("{i} frames, {cuts} cuts, held {:.2}", show.calm);
}
