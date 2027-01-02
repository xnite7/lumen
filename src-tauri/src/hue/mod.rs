//! Philips Hue: finding the bridge, its rooms and areas, and its two ways of joining in with a film (`crate::lights`
//! says when):
//! - **Follow**: every lamp wears its part of the picture, through the Entertainment API (fast)
//! - **Dim**: the room goes down to one warm lamp when a film starts, up a little when you pause
//! Either way the room's put back exactly as it was. And while browsing, the room can take on a title's colours.

#[cfg(desktop)]
pub(crate) mod sampler;

use crate::core::CoreRef;
use crate::error::{AppError, AppResult};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub struct Hue {
    core: CoreRef,
    /// Self-signed bridge certificate: a separate client that accepts it,
    /// used for the bridge on the LAN and nothing else.
    lan: reqwest::Client,
    saved_state: Mutex<Option<Vec<(String, Value)>>>,
    playing: AtomicBool,
}

impl Hue {
    pub fn new(core: CoreRef) -> Arc<Self> {
        let lan = reqwest::Client::builder()
            .danger_accept_invalid_certs(true)
            .timeout(Duration::from_secs(6))
            .build()
            .expect("lan client");
        Arc::new(Self { core, lan, saved_state: Mutex::new(None), playing: AtomicBool::new(false) })
    }

    fn ip(&self) -> AppResult<String> {
        let ip = self.core.settings.read().hue.bridge_ip.clone();
        if ip.is_empty() {
            return Err(AppError::msg("No bridge selected"));
        }
        Ok(ip)
    }

    fn key(&self) -> AppResult<String> {
        self.core.db.secret("hue_username").ok_or_else(|| AppError::msg("Bridge not paired"))
    }

    pub fn enabled(&self) -> bool {
        let st = self.core.settings.read();
        let h = &st.hue;
        (st.lights.enabled || (cfg!(feature = "trial") && std::env::var_os("COUCH_TEST_LIGHTS").is_some())) && h.enabled && !h.bridge_ip.is_empty() && self.core.db.secret("hue_username").is_some()
    }

    // ------------------------------------------------------------- setup

    pub async fn discover(&self) -> AppResult<Value> {
        let v: Value = self
            .core
            .http
            .get_json("https://discovery.meethue.com/", Duration::from_secs(8))
            .await
            .unwrap_or(json!([]));
        let mut out = Vec::new();
        for b in v.as_array().into_iter().flatten() {
            let ip = b.get("internalipaddress").and_then(|i| i.as_str()).unwrap_or("").to_string();
            if ip.is_empty() {
                continue;
            }
            let cfg: Value = match self.lan.get(format!("https://{ip}/api/0/config")).send().await {
                Ok(r) => r.json().await.unwrap_or(Value::Null),
                Err(_) => Value::Null,
            };
            out.push(json!({ "id": b.get("id"), "ip": ip, "name": cfg.get("name"), "model": cfg.get("modelid"), "swversion": cfg.get("swversion") }));
        }
        Ok(json!(out))
    }

    /// Press the bridge's link button, then call this within 30 s.
    pub async fn pair(&self, ip: &str) -> AppResult<Value> {
        let res: Value = self
            .lan
            .post(format!("https://{ip}/api"))
            .json(&json!({ "devicetype": "couch#pc", "generateclientkey": true }))
            .send()
            .await?
            .json()
            .await?;
        let first = res.get(0).cloned().unwrap_or(Value::Null);
        if let Some(err) = first.get("error") {
            let t = err.get("type").and_then(|t| t.as_i64()).unwrap_or(0);
            return Err(AppError::msg(if t == 101 { "Press the round button on the bridge, then try again".to_string() } else { err.get("description").and_then(|d| d.as_str()).unwrap_or("Pairing failed").to_string() }));
        }
        let user = first.pointer("/success/username").and_then(|u| u.as_str()).ok_or_else(|| AppError::msg("Pairing failed"))?;
        let client_key = first.pointer("/success/clientkey").and_then(|u| u.as_str()).unwrap_or("");
        self.core.db.set_secret("hue_username", Some(user))?;
        self.core.db.set_secret("hue_clientkey", Some(client_key))?;
        {
            let mut s = self.core.settings.write();
            s.hue.bridge_ip = ip.to_string();
            s.hue.enabled = true;
        }
        let s = self.core.settings();
        self.core.db.set("settings", &s)?;
        Ok(json!({ "paired": true }))
    }

    async fn v2_get(&self, path: &str) -> AppResult<Value> {
        let (ip, key) = (self.ip()?, self.key()?);
        let v: Value = self.lan.get(format!("https://{ip}/clip/v2/resource/{path}")).header("hue-application-key", key).send().await?.json().await?;
        Ok(v.get("data").cloned().unwrap_or(json!([])))
    }

    async fn v2_put(&self, path: &str, body: Value) -> AppResult<()> {
        let (ip, key) = (self.ip()?, self.key()?);
        let r = self.lan.put(format!("https://{ip}/clip/v2/resource/{path}")).header("hue-application-key", key).json(&body).send().await?;
        if r.status().is_success() {
            return Ok(());
        }
        let v: Value = r.json().await.unwrap_or_default();
        Err(AppError::msg(v.pointer("/errors/0/description").and_then(|d| d.as_str()).unwrap_or("the bridge said no").to_string()))
    }

    /// Rooms/zones (for dimming + moods) and entertainment areas (for sync).
    pub async fn overview(&self) -> AppResult<Value> {
        let (rooms, zones, areas, lights) =
            tokio::join!(self.v2_get("room"), self.v2_get("zone"), self.v2_get("entertainment_configuration"), self.v2_get("light"));
        let name = |v: &Value| v.pointer("/metadata/name").cloned().unwrap_or(Value::Null);
        let groups = |list: Value, kind: &str| -> Vec<Value> {
            list.as_array()
                .into_iter()
                .flatten()
                .filter_map(|r| {
                    let gl = r.get("services")?.as_array()?.iter().find(|s| s["rtype"] == "grouped_light")?["rid"].clone();
                    Some(json!({ "id": r["id"], "name": name(r), "kind": kind, "groupedLight": gl }))
                })
                .collect()
        };
        let mut g = groups(rooms.unwrap_or_default(), "room");
        g.extend(groups(zones.unwrap_or_default(), "zone"));
        let areas: Vec<Value> = areas
            .unwrap_or_default()
            .as_array()
            .into_iter()
            .flatten()
            .map(|a| json!({ "id": a["id"], "name": name(a), "status": a["status"], "channels": a["channels"].as_array().map(|c| c.len()) }))
            .collect();
        let lights: Vec<Value> = lights
            .unwrap_or_default()
            .as_array()
            .into_iter()
            .flatten()
            .map(|l| json!({ "id": l["id"], "name": name(l), "on": l.pointer("/on/on"), "gradient": l.get("gradient").is_some() }))
            .collect();
        Ok(json!({ "groups": g, "areas": areas, "lights": lights }))
    }

    fn room_grouped_light(&self, overview: &Value) -> Option<String> {
        let room = self.core.settings.read().hue.room_id.clone();
        overview["groups"].as_array()?.iter().find(|g| g["id"] == room.as_str())?["groupedLight"].as_str().map(|s| s.to_string())
    }

    /// Lights that belong to the chosen room, with their current state so it
    /// can be put back exactly.
    async fn room_lights(&self) -> AppResult<Vec<(String, Value)>> {
        let room_id = self.core.settings.read().hue.room_id.clone();
        let rooms = [self.v2_get("room").await.unwrap_or_default(), self.v2_get("zone").await.unwrap_or_default()];
        let room = rooms.iter().flat_map(|r| r.as_array().cloned().unwrap_or_default()).find(|r| r["id"] == room_id.as_str());
        let Some(room) = room else { return Ok(vec![]) };
        let devices: Vec<String> = room["children"].as_array().into_iter().flatten().filter_map(|c| c["rid"].as_str().map(|s| s.to_string())).collect();
        let lights = self.v2_get("light").await?;
        Ok(lights
            .as_array()
            .into_iter()
            .flatten()
            .filter(|l| {
                let owner = l.pointer("/owner/rid").and_then(|o| o.as_str()).unwrap_or("");
                let id = l["id"].as_str().unwrap_or("");
                devices.iter().any(|d| d == owner || d == id)
            })
            .map(state_of)
            .collect())
    }

    async fn save_room(&self) {
        if self.saved_state.lock().is_some() {
            return;
        }
        if let Ok(s) = self.room_lights().await {
            *self.saved_state.lock() = Some(s);
        }
    }

    async fn restore_room(&self) {
        let saved = self.saved_state.lock().take();
        if let Some(lights) = saved {
            for (id, mut st) in lights {
                if let Some(o) = st.as_object_mut() {
                    o.retain(|_, v| !v.is_null());
                    o.insert("dynamics".into(), json!({ "duration": 1200 }));
                }
                let _ = self.v2_put(&format!("light/{id}"), st).await;
            }
        }
    }

    // ---------------------------------------------------------- behaviour

    /// The room goes down to a dim, warm lamp; paused, it comes up enough to find your drink.
    pub async fn dim(&self, paused: bool) {
        self.playing.store(true, Ordering::SeqCst);
        self.save_room().await;
        let d = self.core.settings.read().hue.dim_brightness;
        let b = if paused { (d * 2.5 + 12.0).min(60.0) } else { d };
        self.lamp(b, if paused { 1500 } else { 3000 }).await;
    }

    /// As it was before the film
    pub async fn back(&self) {
        self.playing.store(false, Ordering::SeqCst);
        if self.core.settings.read().hue.restore_after {
            self.restore_room().await;
        } else {
            *self.saved_state.lock() = None;
        }
    }

    /// The whole room as one warm lamp (2200 K) at `brightness` %.
    async fn lamp(&self, brightness: f32, ms: u32) {
        if let Ok(ov) = self.overview().await {
            if let Some(gl) = self.room_grouped_light(&ov) {
                let _ = self
                    .v2_put(
                        &format!("grouped_light/{gl}"),
                        json!({ "on": { "on": true }, "dimming": { "brightness": brightness.max(1.0) }, "color_temperature": { "mirek": 454 }, "dynamics": { "duration": ms } }),
                    )
                    .await;
            }
        }
    }

    /// Every lamp of the entertainment area wears its part of the picture, until the film's over.
    #[cfg(desktop)]
    pub async fn follow(&self, watch: couch_lights::Watch) -> AppResult<()> {
        use couch_lights::hue::{stream, Bridge, Lamp};
        use couch_lights::show::Spot;
        let areas = self.v2_get("entertainment_configuration").await.map_err(|_| AppError::msg("the bridge isn't answering"))?;
        let areas = areas.as_array().cloned().unwrap_or_default();
        let want = self.core.settings.read().hue.area_id.clone();
        // the one that was picked, or the first
        let area = areas.iter().find(|a| a["id"] == want.as_str()).or(areas.first()).cloned().ok_or_else(|| AppError::msg("make an entertainment area in the Hue app first, so couch knows where your lamps are"))?;
        let id = area["id"].as_str().unwrap_or("").to_string();
        let lamps: Vec<Lamp> = area["channels"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| {
                let n = |k: &str| c.pointer(&format!("/position/{k}")).and_then(|v| v.as_f64()).unwrap_or(0.) as f32;
                Lamp { channel: c["channel_id"].as_u64().unwrap_or(0) as u8, spot: Spot::room(n("x"), n("y"), n("z")) }
            })
            .collect();
        let key = self.core.db.secret("hue_clientkey").filter(|k| !k.is_empty()).ok_or_else(|| AppError::msg("pair the bridge again to follow the picture"))?;
        let b = Bridge { ip: self.ip()?, port: 2100, user: self.key()?, key, area: id.clone() };
        self.playing.store(true, Ordering::SeqCst);
        self.save_area(&area).await;
        let (mut out, mut tries) = (Ok(()), 0);
        while watch.look().is_some() {
            let asked = self.v2_put(&format!("entertainment_configuration/{id}"), json!({ "action": "start" })).await;
            let r = match asked {
                Ok(()) => stream(&b, &lamps, &watch).await,
                Err(e) => Err(e.to_string()),
            };
            match r {
                Ok(()) => break,
                // (the bridge restarted, the Wi-Fi blinked, another app has the lamps: again in a moment)
                Err(e) => {
                    log::warn!("lights: hue: {e}");
                    tries += 1;
                    if tries > 6 {
                        out = Err(AppError::msg(e));
                        break;
                    }
                    for _ in 0..8 {
                        if watch.look().is_some() {
                            tokio::time::sleep(Duration::from_millis(500)).await;
                        }
                    }
                }
            }
        }
        let _ = self.v2_put(&format!("entertainment_configuration/{id}"), json!({ "action": "stop" })).await;
        self.back().await;
        out
    }

    /// The area's own lamps as they are now, so they can be put back (they needn't be in the picked room)
    #[cfg(desktop)]
    async fn save_area(&self, area: &Value) {
        if self.saved_state.lock().is_some() {
            return;
        }
        let ids: Vec<String> = area["light_services"].as_array().into_iter().flatten().filter_map(|l| l["rid"].as_str().map(|s| s.to_string())).collect();
        let Ok(all) = self.v2_get("light").await else { return };
        let was: Vec<(String, Value)> = all.as_array().into_iter().flatten().filter(|l| ids.iter().any(|i| l["id"] == i.as_str())).map(state_of).collect();
        *self.saved_state.lock() = Some(was);
    }

    /// Slow, soft room tint from the artwork palette (browsing only).
    pub async fn mood(&self, colors: Vec<[u8; 3]>) -> AppResult<()> {
        let h = self.core.settings.read().hue.clone();
        if !self.enabled() || !h.artwork_mood || self.playing.load(Ordering::SeqCst) || colors.is_empty() {
            return Ok(());
        }
        let lights = self.room_lights().await?;
        for (i, (id, _)) in lights.iter().enumerate() {
            let c = colors[i % colors.len()];
            let (x, y) = rgb_to_xy(c);
            let _ = self
                .v2_put(&format!("light/{id}"), json!({ "on": { "on": true }, "dimming": { "brightness": h.mood_brightness }, "color": { "xy": { "x": x, "y": y } }, "dynamics": { "duration": 2500 } }))
                .await;
        }
        Ok(())
    }

    pub async fn identify(&self) -> AppResult<()> {
        let lights = self.room_lights().await?;
        for (id, _) in lights {
            let _ = self.v2_put(&format!("light/{id}"), json!({ "identify": { "action": "identify" } })).await;
        }
        Ok(())
    }
}

/// A lamp as it is, as what you'd tell the bridge to make it so again. White light goes back as white light: its
/// colour's only said when it has no temperature, and a strip keeps its run of colours.
fn state_of(l: &Value) -> (String, Value) {
    let mut st = json!({ "on": l["on"] });
    if let Some(b) = l.pointer("/dimming/brightness") {
        st["dimming"] = json!({ "brightness": b });
    }
    let warm = l.pointer("/color_temperature/mirek").filter(|m| !m.is_null());
    let run = l.pointer("/gradient/points").filter(|p| p.as_array().is_some_and(|p| p.len() > 1));
    if let Some(m) = warm {
        st["color_temperature"] = json!({ "mirek": m });
    } else if let Some(p) = run {
        st["gradient"] = json!({ "points": p });
    } else if let Some(xy) = l.pointer("/color/xy") {
        st["color"] = json!({ "xy": xy });
    }
    (l["id"].as_str().unwrap_or("").to_string(), st)
}

/// sRGB -> CIE xy (Hue's colour space), gamma-corrected.
pub fn rgb_to_xy(c: [u8; 3]) -> (f32, f32) {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v > 0.04045 {
            ((v + 0.055) / 1.055).powf(2.4)
        } else {
            v / 12.92
        }
    };
    let (r, g, b) = (lin(c[0]), lin(c[1]), lin(c[2]));
    let x = r * 0.664_511 + g * 0.154_324 + b * 0.162_028;
    let y = r * 0.283_881 + g * 0.668_433 + b * 0.047_685;
    let z = r * 0.000_088 + g * 0.072_310 + b * 0.986_039;
    let s = x + y + z;
    if s <= 0.0 {
        (0.3127, 0.3290)
    } else {
        (x / s, y / s)
    }
}
