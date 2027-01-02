//! The locked line, against OpenSSL playing the bridge (same lock: PSK-AES128-GCM-SHA256 over DTLS 1.2).
#![cfg(feature = "hue")]
use couch_lights::{
    hue::{stream, Bridge, Lamp},
    picture::{Picture, Seen, H, W},
    show::{Mood, Options, Spot},
    Lights,
};
use std::time::Duration;
use tokio::io::AsyncReadExt;

#[tokio::test(flavor = "multi_thread")]
async fn a_bridge() {
    let key = "0123456789abcdef0123456789abcdef";
    let port = 21000 + (std::process::id() % 2000) as u16;
    let Ok(mut c) = tokio::process::Command::new("openssl")
        .args(["s_server", "-dtls1_2", "-quiet", "-nocert", "-psk", key, "-psk_hint", "", "-cipher", "PSK-AES128-GCM-SHA256", "-accept", &port.to_string()])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .stdin(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
    else {
        eprintln!("no openssl here: not tried");
        return;
    };
    tokio::time::sleep(Duration::from_millis(600)).await;
    let film = || (Mood::Film, Seen::Picture(Picture { px: (0..W * H).map(|i| if i % W < W / 2 { [0.7, 0.02, 0.02] } else { [0.02, 0.03, 0.7] }).collect() }));
    let lights = Lights::start(film, Options::default(), &[], None);
    let watch = lights.watch();
    let area = "1a8d99cc-967b-44f2-9202-43f976c0fa6b";
    let b = Bridge { ip: "127.0.0.1".into(), port, user: "Client_identity".into(), key: key.into(), area: area.into() };
    let lamps = [Lamp { channel: 0, spot: Spot::room(-1., 1., 0.) }, Lamp { channel: 1, spot: Spot::room(1., 1., 0.) }, Lamp { channel: 2, spot: Spot::room(0., -1., 1.) }];
    let t = tokio::spawn(async move { stream(&b, &lamps, &watch).await });
    tokio::time::sleep(Duration::from_secs(3)).await;
    lights.stop();
    let done = tokio::time::timeout(Duration::from_secs(3), t).await.expect("it ends with the film").unwrap();
    assert!(done.is_ok(), "{done:?}");
    let mut got = vec![0u8; 1 << 20];
    let n = tokio::time::timeout(Duration::from_secs(1), c.stdout.as_mut().unwrap().read(&mut got)).await.expect("something came").unwrap();
    got.truncate(n);
    let size = 52 + 3 * 7;
    let all: Vec<&[u8]> = got.chunks(size).filter(|m| m.len() == size).collect();
    println!("{} messages in three seconds", all.len());
    assert!(all.len() > 60);
    let m = all.last().unwrap();
    assert!(m.starts_with(b"HueStream") && &m[16..52] == area.as_bytes());
    let v = |lamp: usize, k: usize| u16::from_be_bytes([m[53 + lamp * 7 + k * 2], m[54 + lamp * 7 + k * 2]]) as f32 / 65535.;
    assert!(v(0, 0) > 0.6, "the left one's red: {}", v(0, 0));
    assert!(v(1, 1) < 0.12, "the right one's blue: {}", v(1, 1));
    assert!(v(0, 2) > 0.3 && v(2, 2) < v(0, 2), "behind you's softer");
}
