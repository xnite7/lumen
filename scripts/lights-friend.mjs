// Pretend lights, for trying couch's without any: SteelSeries GG, Razer Synapse and a Philips Hue bridge, all on this
// computer. They answer like the real ones and write down what they're told, once a second.
//
//   node scripts/lights-friend.mjs WHERE.txt
//   …then the test copy with COUCH_GAMESENSE=127.0.0.1:18998 COUCH_CHROMA=http://127.0.0.1:18997/razer/chromasdk
//   COUCH_TEST_LIGHTS=1 (the switch in Settings counts as on), and 127.0.0.1 as the bridge's address.
import { createServer } from "node:http";
import { createServer as secure } from "node:https";
import { appendFileSync, writeFileSync, readFileSync, mkdtempSync } from "node:fs";
import { execFileSync, spawn } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";

const out = process.argv[2] ?? "lights.txt";
writeFileSync(out, "");
const t0 = Date.now();
const say = (s) => appendFileSync(out, `${((Date.now() - t0) / 1000).toFixed(1).padStart(6)}  ${s}\n`);
const body = (req) => new Promise((ok) => { let b = ""; req.on("data", (d) => (b += d)).on("end", () => { try { ok(JSON.parse(b)); } catch { ok(null); } }); });
const hex = (c) => c.map((v) => v.toString(16).padStart(2, "0")).join("");
const count = {};
let last = {};
// how many a second, and how the left, the middle and the right look
setInterval(() => {
  for (const [k, n] of Object.entries(count)) if (n) { say(`${k.padEnd(12)} ${String(n).padStart(3)}/s  ${last[k]}`); count[k] = 0; }
}, 1000);
const told = (k, what) => { count[k] = (count[k] ?? 0) + 1; last[k] = what; };

// SteelSeries: takes only the kinds in its papers, and not all at once (as an older GG might)
const KINDS = ["rgb-per-key-zones", ...[1, 2, 3, 5, 8, 12].map((n) => `rgb-${n}-zone`)];
createServer(async (req, res) => {
  const v = await body(req);
  let ok = true;
  if (req.url === "/bind_game_event") ok = v.event !== "FILM" && v.handlers.every((h) => KINDS.includes(h["device-type"]));
  if (req.url === "/game_event" && v.event === "KEYS") {
    const b = v.data.frame.bitmap;
    if (b.length !== 132) say(`steelseries: WRONG, ${b.length} keys`);
    told("steelseries", [44, 54, 65].map((i) => hex(b[i])).join(" "));
  }
  if (["/game_metadata", "/stop_game"].includes(req.url)) say(`steelseries: ${req.url} ${v.game}`);
  res.writeHead(ok ? 200 : 400, { "content-type": "application/json" }).end("{}");
}).listen(18998, "127.0.0.1");

createServer(async (req, res) => {
  const v = await body(req);
  let a = { result: 0 };
  if (req.method === "POST") { say(`razer: hello from ${v.title}`); a = { sessionid: 7, uri: "http://127.0.0.1:18997/chromasdk" }; }
  if (req.method === "DELETE") say("razer: goodbye");
  if (req.url.endsWith("/keyboard")) {
    const bgr = (c) => hex([c & 255, (c >> 8) & 255, c >> 16]);
    told("razer", [0, 10, 21].map((i) => bgr(v.param[2][i])).join(" "));
  }
  res.writeHead(200, { "content-type": "application/json" }).end(JSON.stringify(a));
}).listen(18997, "127.0.0.1");

// (on Windows OpenSSL's server doesn't answer, so there only the ordinary way in works: see tests/hue.rs for the fast one)
// Philips Hue: the ordinary way in (https, its own certificate), and the fast one (openssl has the same lock)
const KEY = "00112233445566778899aabbccddeeff", AREA = "1a8d99cc-967b-44f2-9202-43f976c0fa6b";
const lamps = [[-0.9, 1, 0], [0.9, 1, 0], [0, 0.5, 1], [0, -1, 0]];
const light = (i) => ({ id: `light-${i}`, owner: { rid: `dev-${i}` }, metadata: { name: `Lamp ${i}` }, on: { on: i !== 3 }, dimming: { brightness: 40 + i }, color: { xy: { x: 0.45, y: 0.41 } }, color_temperature: { mirek: i === 2 ? null : 366 }, ...(i === 2 ? { gradient: { points: [{ color: { xy: { x: 0.2, y: 0.3 } } }, { color: { xy: { x: 0.5, y: 0.4 } } }] } } : {}) });
const HUE = {
  room: [{ id: "room-1", metadata: { name: "Bedroom" }, services: [{ rtype: "grouped_light", rid: "g-1" }], children: lamps.map((_, i) => ({ rid: `dev-${i}` })) }],
  zone: [],
  light: lamps.map((_, i) => light(i)),
  entertainment_configuration: [{ id: AREA, metadata: { name: "Desk" }, status: "inactive", light_services: lamps.map((_, i) => ({ rid: `light-${i}` })), channels: lamps.map(([x, y, z], i) => ({ channel_id: i, position: { x, y, z } })) }],
};
try {
  const d = mkdtempSync(join(tmpdir(), "hue-"));
  execFileSync("openssl", ["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", "k.pem", "-out", "c.pem", "-days", "2", "-subj", "/CN=ecb5fafffe000000"], { cwd: d, stdio: "ignore" });
  let line = null;
  const open = () => {
    line = spawn("openssl", ["s_server", "-dtls1_2", "-quiet", "-nocert", "-psk", KEY, "-psk_hint", "", "-cipher", "PSK-AES128-GCM-SHA256", "-accept", "127.0.0.1:2100"], { stdio: ["pipe", "pipe", "pipe"] });
    line.on("error", (e) => say(`hue: openssl: ${e.message}`));
    line.stderr.on("data", (b) => say(`hue: openssl: ${b.toString().trim().split("\n")[0]}`));
    line.stdout.on("data", (b) => {
      for (let i = 0; i + 80 <= b.length; i += 80) {
        const n = (k) => b.readUInt16BE(i + 53 + k) / 65535;
        if (b.toString("latin1", i, i + 9) !== "HueStream") { say("hue: WRONG message"); continue; }
        told("hue", lamps.map((_, l) => `${n(l * 7).toFixed(2)},${n(l * 7 + 2).toFixed(2)}@${Math.round(n(l * 7 + 4) * 100)}%`).join("  "));
      }
    });
  };
  secure({ key: readFileSync(join(d, "k.pem")), cert: readFileSync(join(d, "c.pem")) }, async (req, res) => {
    const v = await body(req);
    const at = req.url.replace("/clip/v2/resource/", "").split("/");
    let a = {};
    if (req.url === "/api") { a = [{ success: { username: "pretend-user", clientkey: KEY.toUpperCase() } }]; say(`hue: paired with ${v.devicetype}`); }
    else if (req.method === "GET") a = { errors: [], data: HUE[at[0]] ?? [] };
    else if (at[0] === "entertainment_configuration") { say(`hue: area ${v.action}`); if (v.action === "start") { line?.kill(); open(); await new Promise((r) => setTimeout(r, 300)); } else line?.kill(); }
    else say(`hue: ${at.join("/")} ${JSON.stringify(v)}`);
    res.writeHead(200, { "content-type": "application/json" }).end(JSON.stringify(a));
  }).on("error", (e) => say(`hue: no bridge today (${e.code})`)).listen(443, "127.0.0.1", () => say("hue: the bridge is up"));
} catch (e) { say(`hue: no bridge today (${e.message.split("\n")[0]})`); }
process.on("SIGTERM", () => process.exit(0));
