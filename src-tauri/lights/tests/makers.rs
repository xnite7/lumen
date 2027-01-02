//! The whole way, with pretend makers: a film that's red on the left and blue on the right, and what reaches the gear.
use couch_lights::{
    gear::Maker,
    picture::{Picture, Seen, H, W},
    show::{Mood, Options},
    Lights,
};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Heard = Arc<Mutex<Vec<(String, String, Value)>>>;

/// A little server that writes down what it's asked
fn pretend(answer: impl Fn(&str, &str, &Value) -> (u16, Value) + Send + Sync + 'static) -> (String, Heard) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = l.local_addr().unwrap().to_string();
    let heard: Heard = Default::default();
    let (h, answer) = (heard.clone(), Arc::new(answer));
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (h, answer) = (h.clone(), answer.clone());
            std::thread::spawn(move || {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut w = s;
                loop {
                    let mut first = String::new();
                    if r.read_line(&mut first).unwrap_or(0) == 0 {
                        return;
                    }
                    let mut len = 0;
                    loop {
                        let mut l = String::new();
                        r.read_line(&mut l).unwrap();
                        if l.trim().is_empty() {
                            break;
                        }
                        if let Some(n) = l.to_lowercase().strip_prefix("content-length:") {
                            len = n.trim().parse().unwrap();
                        }
                    }
                    let mut b = vec![0; len];
                    r.read_exact(&mut b).unwrap();
                    let mut p = first.split_whitespace();
                    let (m, path) = (p.next().unwrap().to_string(), p.next().unwrap().to_string());
                    let body: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
                    let (code, say) = answer(&m, &path, &body);
                    h.lock().unwrap().push((m, path, body));
                    let say = say.to_string();
                    let _ = write!(w, "HTTP/1.1 {code} x\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{say}", say.len());
                }
            });
        }
    });
    (at, heard)
}

fn film() -> impl FnMut() -> (Mood, Seen) + Send {
    || (Mood::Film, Seen::Picture(Picture { px: (0..W * H).map(|i| if i % W < W / 2 { [0.7, 0.02, 0.02] } else { [0.02, 0.03, 0.7] }).collect() }))
}
fn wait(secs: f32) {
    std::thread::sleep(Duration::from_secs_f32(secs));
}

#[test]
fn steelseries() {
    // one that knows only the kinds in its papers, and doesn't want them all at once
    let bound: Arc<Mutex<Vec<String>>> = Default::default();
    let b = bound.clone();
    let (at, heard) = pretend(move |_, path, v| {
        if path == "/bind_game_event" {
            let kinds: Vec<&str> = v["handlers"].as_array().unwrap().iter().map(|h| h["device-type"].as_str().unwrap()).collect();
            let known = ["rgb-per-key-zones", "rgb-1-zone", "rgb-2-zone", "rgb-3-zone", "rgb-5-zone", "rgb-8-zone", "rgb-12-zone"];
            if v["event"] == "FILM" || !kinds.iter().all(|k| known.contains(k)) {
                return (400, json!({ "error": "no" }));
            }
            b.lock().unwrap().push(v["event"].as_str().unwrap().to_string());
        }
        (200, json!({}))
    });
    std::env::set_var("COUCH_GAMESENSE", &at);
    let l = Lights::start(film(), Options::default(), &[Maker::SteelSeries], None);
    wait(3.);
    assert!(l.found()[0].on);
    l.stop();
    assert_eq!(*bound.lock().unwrap(), ["KEYS", "ZONES1", "ZONES2", "ZONES3", "ZONES5", "ZONES8", "ZONES12"]);
    let h = heard.lock().unwrap();
    let keys = h.iter().rev().find(|x| x.1 == "/game_event" && x.2["event"] == "KEYS").unwrap();
    let m = keys.2["data"]["frame"]["bitmap"].as_array().unwrap();
    assert_eq!(m.len(), 132);
    let rgb = |v: &Value| -> Vec<i64> { v.as_array().unwrap().iter().map(|x| x.as_i64().unwrap()).collect() };
    let (left, right) = (rgb(&m[22]), rgb(&m[43]));
    assert!(left[0] > 60 && left[2] < 15, "left of the keyboard: {left:?}");
    assert!(right[2] > 60 && right[0] < 15, "right of the keyboard: {right:?}");
    let z = &h.iter().rev().find(|x| x.2["event"] == "ZONES2").unwrap().2["data"]["frame"];
    assert!(z["z2-1"]["red"].as_i64() > z["z2-1"]["blue"].as_i64() && z["z2-2"]["blue"].as_i64() > z["z2-2"]["red"].as_i64(), "{z}");
    // it isn't told the same thing over and over, and gets its own lights back
    let told = h.iter().filter(|x| x.2["event"] == "KEYS" && x.1 == "/game_event").count();
    assert!((5..75).contains(&told), "{told}");
    assert_eq!(h.last().unwrap().1, "/stop_game");

    // a newer one that takes it all: one message a frame
    drop(h);
    let (at, heard) = pretend(|_, _, _| (200, json!({})));
    std::env::set_var("COUCH_GAMESENSE", &at);
    let l = Lights::start(film(), Options::default(), &[Maker::SteelSeries], None);
    wait(1.5);
    l.stop();
    let h = heard.lock().unwrap();
    let f = &h.iter().rev().find(|x| x.2["event"] == "FILM" && x.1 == "/game_event").unwrap().2["data"]["frame"];
    assert!(f["bitmap"].as_array().unwrap().len() == 132 && f["z12-12"]["red"].is_i64() && f["z1-1"]["blue"].is_i64());
    drop(h);

    // one that's busy for a moment in the middle: it's waited for, not dropped
    let n = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let (at, heard) = pretend(move |_, path, _| {
        if path == "/game_event" && (20..23).contains(&n.fetch_add(1, std::sync::atomic::Ordering::SeqCst)) {
            wait(0.9);
        }
        (200, json!({}))
    });
    std::env::set_var("COUCH_GAMESENSE", &at);
    let t = std::time::Instant::now();
    let moving = move || (Mood::Film, Seen::Picture(Picture { px: vec![[0.3 + 0.3 * (t.elapsed().as_secs_f32() * 2.).sin(), 0.1, 0.1]; W * H] }));
    let l = Lights::start(moving, Options::default(), &[Maker::SteelSeries], None);
    wait(5.);
    assert!(l.found()[0].on);
    l.stop();
    let h = heard.lock().unwrap();
    assert_eq!(h.iter().filter(|x| x.1 == "/game_metadata").count(), 1, "it was dropped and found again");
    assert!(h.iter().filter(|x| x.1 == "/game_event").count() > 45);
}

#[test]
fn razer() {
    let at: Arc<Mutex<String>> = Default::default();
    let a = at.clone();
    let (me, heard) = pretend(move |m, path, _| if m == "POST" && path == "/razer/chromasdk" { (200, json!({ "sessionid": 1, "uri": format!("http://{}/chromasdk", a.lock().unwrap()) })) } else { (200, json!({ "result": 0 })) });
    *at.lock().unwrap() = me.clone();
    std::env::set_var("COUCH_CHROMA", format!("http://{me}/razer/chromasdk"));
    let l = Lights::start(film(), Options::default(), &[Maker::Razer], None);
    wait(7.);
    assert!(l.found()[0].on);
    l.stop();
    let h = heard.lock().unwrap();
    let last = |p: &str| h.iter().rev().find(|x| x.1 == format!("/chromasdk/{p}")).unwrap_or_else(|| panic!("no {p}")).2.clone();
    let k = last("keyboard");
    assert_eq!(k["effect"], "CHROMA_CUSTOM");
    let rows = k["param"].as_array().unwrap();
    assert!(rows.len() == 6 && rows.iter().all(|r| r.as_array().unwrap().len() == 22));
    // blue, green, red
    let (left, right) = (rows[2][0].as_u64().unwrap(), rows[2][21].as_u64().unwrap());
    assert!(left & 0xFF > 60 && left >> 16 < 15, "{left:06x}");
    assert!(right >> 16 > 60 && right & 0xFF < 15, "{right:06x}");
    let m = last("mouse");
    assert!(m["effect"] == "CHROMA_CUSTOM2" && m["param"].as_array().unwrap().len() == 9 && m["param"][0].as_array().unwrap().len() == 7);
    assert_eq!(last("mousepad")["param"].as_array().unwrap().len(), 15);
    assert_eq!(last("headset")["param"].as_array().unwrap().len(), 5);
    assert_eq!(last("chromalink")["param"].as_array().unwrap().len(), 5);
    assert_eq!((last("keypad")["param"].as_array().unwrap().len(), last("keypad")["param"][0].as_array().unwrap().len()), (4, 5));
    assert!(h.iter().any(|x| x.1 == "/chromasdk/heartbeat"));
    assert!(h.last().unwrap().0 == "DELETE" && h.last().unwrap().1 == "/chromasdk");
}

#[test]
fn corsair() {
    let d = std::env::temp_dir().join(format!("icue-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let (so, out) = (d.join("libicue.so"), d.join("said.txt"));
    let c = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/icue.c");
    if !std::process::Command::new("cc").args(["-shared", "-fPIC", "-o"]).arg(&so).arg(c).status().is_ok_and(|s| s.success()) {
        eprintln!("no compiler here: not tried");
        return;
    }
    std::env::set_var("ICUE_OUT", &out);
    let l = Lights::start(film(), Options::default(), &[Maker::Corsair], Some(so.clone()));
    wait(2.);
    let f = l.found();
    assert!(f[0].on && f[0].what == ["K70 RGB PRO", "M65 RGB ULTRA", "iCUE LINK QX120"], "{f:?}");
    // (Settings asks who's here in the middle of it: the film keeps its line)
    assert_eq!(Maker::Corsair.here(Some(&so)), Some(vec![]));
    wait(0.3);
    assert!(l.found()[0].on);
    l.stop();
    assert_eq!(Maker::Corsair.here(Some(&so)).map(|w| w.len()), Some(3));
    let said = std::fs::read_to_string(&out).unwrap();
    let keys: Vec<(u32, Vec<i32>)> = said.lines().rev().find(|l| l.starts_with("id-0")).unwrap().split(' ').skip(1).map(|p| {
        let (id, c) = p.split_once(':').unwrap();
        (id.parse().unwrap(), c.split(',').map(|v| v.parse().unwrap()).collect())
    }).collect();
    assert_eq!(keys.len(), 20);
    assert!(keys[0].1[0] > 60 && keys[0].1[2] < 15 && keys[0].1[3] == 255, "{:?}", keys[0]);
    assert!(keys[9].1[2] > 60 && keys[9].1[0] < 15, "{:?}", keys[9]);
    assert!(said.lines().last().unwrap().starts_with("bye ") && said.trim_end().ends_with("200"));
    // iCUE says no: it's just not there
    std::env::set_var("ICUE_NO", "1");
    assert!(Maker::Corsair.connect(Some(&so)).is_none());
}

#[test]
fn nobody_home() {
    // no maker's program at all: nothing breaks, and stopping's quick
    std::env::remove_var("PROGRAMDATA");
    let l = Lights::start(film(), Options::default(), &[Maker::Corsair], Some("/nowhere.dll".into()));
    wait(0.5);
    assert!(!l.found()[0].on);
    let w = l.watch();
    assert!(w.look().is_some());
    let t = std::time::Instant::now();
    l.stop();
    assert!(t.elapsed().as_secs_f32() < 0.6 && w.look().is_none());
}
