//! Philips Hue's fast way in (the Entertainment API): a locked line to the bridge (DTLS, UDP 2100), one small message
//! for all the lamps, fifty times a second. The ordinary way is good for about ten lamps a second, far too slow for a film.
use crate::{show::Lit, show::Spot, Watch};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::UdpSocket;
use webrtc_dtls::{cipher_suite::CipherSuiteId, config::Config, conn::DTLSConn};
use webrtc_util::Conn;

/// One lamp, or one piece of a strip: its number on the bridge and what it looks at
#[derive(Clone)]
pub struct Lamp {
    pub channel: u8,
    pub spot: Spot,
}

pub struct Bridge {
    pub ip: String,
    /// where its line is (tests)
    pub port: u16,
    pub user: String,
    /// its key, as it gave it (hex)
    pub key: String,
    pub area: String,
}

/// light (its strongest part at 1) to the two numbers Hue calls a colour
pub fn xy(c: [f32; 3]) -> (f32, f32) {
    let [r, g, b] = c;
    let x = r * 0.664_511 + g * 0.154_324 + b * 0.162_028;
    let y = r * 0.283_881 + g * 0.668_433 + b * 0.047_685;
    let z = r * 0.000_088 + g * 0.072_310 + b * 0.986_039;
    let s = x + y + z;
    if s <= 1e-6 {
        (0.45, 0.41)
    } else {
        (x / s, y / s)
    }
}

pub fn message(seq: u8, area: &str, lamps: &[(u8, Lit)]) -> Vec<u8> {
    let mut p = Vec::with_capacity(52 + lamps.len() * 7);
    p.extend_from_slice(b"HueStream");
    // version 2.0, number, two spare, colours as x y and brightness, one spare
    p.extend_from_slice(&[2, 0, seq, 0, 0, 1, 0]);
    let mut id = area.as_bytes().to_vec();
    id.resize(36, b'0');
    p.extend_from_slice(&id);
    for (ch, l) in lamps.iter().take(20) {
        let (x, y) = xy(l.rgb);
        p.push(*ch);
        for v in [x, y, l.level] {
            p.extend_from_slice(&((v.clamp(0., 1.) * 65535.) as u16).to_be_bytes());
        }
    }
    p
}

/// Follows the room until the film's over (Ok) or the line breaks (Err).
pub async fn stream(b: &Bridge, lamps: &[Lamp], watch: &Watch) -> Result<(), String> {
    let key = unhex(b.key.trim()).ok_or("the bridge's key is broken, pair it again")?;
    // (see Cargo.toml: says no if it's been said, and that's fine)
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let sock = UdpSocket::bind("0.0.0.0:0").await.map_err(|e| e.to_string())?;
    sock.connect((b.ip.as_str(), b.port)).await.map_err(|e| e.to_string())?;
    let config = Config {
        psk: Some(Arc::new(move |_: &[u8]| Ok(key.clone()))),
        psk_identity_hint: Some(b.user.clone().into_bytes()),
        cipher_suites: vec![CipherSuiteId::Tls_Psk_With_Aes_128_Gcm_Sha256],
        // (there's no certificate in this: both sides know the key)
        insecure_skip_verify: true,
        server_name: "hue".into(),
        ..Default::default()
    };
    let conn = tokio::time::timeout(Duration::from_secs(6), DTLSConn::new(Arc::new(sock), config, true, None))
        .await
        .map_err(|_| "the bridge didn't answer".to_string())?
        .map_err(|e| format!("the bridge said no: {e}"))?;
    let mut seq = 0u8;
    let mut tick = tokio::time::interval(Duration::from_millis(20));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let out = loop {
        tick.tick().await;
        let Some(look) = watch.look() else { break Ok(()) };
        let now: Vec<(u8, Lit)> = lamps.iter().map(|l| (l.channel, look.at(&l.spot))).collect();
        if let Err(e) = conn.send(&message(seq, &b.area, &now)).await {
            break Err(e.to_string());
        }
        seq = seq.wrapping_add(1);
    };
    let _ = tokio::time::timeout(Duration::from_secs(1), conn.close()).await;
    out
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    (s.len() % 2 == 0 && !s.is_empty() && s.is_ascii()).then(|| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect::<Option<Vec<u8>>>())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_message() {
        let m = message(7, "1a8d99cc-967b-44f2-9202-43f976c0fa6b", &[(0, Lit { rgb: [1., 0., 0.], level: 1. }), (3, Lit::OFF)]);
        assert_eq!(&m[..16], b"HueStream\x02\x00\x07\x00\x00\x01\x00");
        assert_eq!(&m[16..52], b"1a8d99cc-967b-44f2-9202-43f976c0fa6b");
        assert_eq!(m.len(), 52 + 14);
        assert_eq!(m[52], 0);
        let n = |i: usize| u16::from_be_bytes([m[i], m[i + 1]]) as f32 / 65535.;
        // a real red, inside what Hue can show
        assert!((n(53) - 0.70).abs() < 0.01 && (n(55) - 0.299).abs() < 0.01 && n(57) == 1.);
        assert!(m[59] == 3 && n(64) == 0.);
    }
    #[test]
    fn keys() {
        assert_eq!(unhex("00ffA1"), Some(vec![0, 255, 161]));
        assert!(unhex("0").is_none() && unhex("zz").is_none() && unhex("").is_none());
    }
}
