// A pretend friend for trying The Theatre with somebody in it: couch's real server, running on this computer, with
// two people who've added each other. One's the app (it's given the address), the other is Alia, who does what
// friends do: comes over, waves, talks, buys a ticket for the film you're at, sits next to you, pauses it once.
//
//   node scripts/theatre-friend.mjs FILE_FOR_THE_ADDRESS   (after `npm ci && node build-test.mjs` in worker/)
//   …then start the test copy with COUCH_THEATRE_URL set to what's in that file.
import { createHmac } from "node:crypto";
import { createRequire } from "node:module";
import { writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const worker = join(dirname(fileURLToPath(import.meta.url)), "..", "worker");
const { Miniflare } = createRequire(join(worker, "package.json"))("miniflare");
const CODE = "pretend";
const b64 = (s) => Buffer.from(s).toString("base64url");
const session = (id, name) => {
  const body = b64(JSON.stringify({ id, name, pro: true, crew: true, exp: Math.floor(Date.now() / 1000) + 4 * 3600 }));
  return `${body}.${createHmac("sha256", CODE).update(body).digest("base64url")}`;
};
// an addon's subtitles for the film: three that only hold its name (whole film long, over and over, with a note), and two real ones
const cue = (n, a, b, s) => `${n}\r\n${a},000 --> ${b},000\r\n${s}\r\n\r\n`;
const NAME = ">>OpenSubtitles v3+ v0.0.4";
const mm = (i) => `00:${String(i).padStart(2, "0")}:00`;
const SUBS = {
  "/fake-1.srt": cue(1, "00:00:00", "03:00:00", NAME),
  "/fake-2.srt": Array.from({ length: 50 }, (_, i) => cue(i + 1, mm(i), mm(i + 1), NAME)).join(""),
  "/fake-3.srt": cue(1, "00:00:00", "00:30:00", NAME) + cue(2, "00:00:05", "00:00:20", "Try again later"),
  "/arabic.srt": cue(1, "00:00:01", "00:09:00", "مرحبا"),
  "/real.srt": cue(1, "00:00:00", "00:09:00", NAME) + cue(2, "00:00:00", "00:09:00", "This line stays.") + cue(3, "00:09:00", "00:09:05", "So does this.") + cue(4, "00:09:06", "00:09:09", "And this."),
};
createServer((req, res) => {
  const s = SUBS[req.url];
  res.writeHead(s ? 200 : 404, { "content-type": "application/x-subrip" }).end(s ?? "");
}).listen(18999, "127.0.0.1");
const port = 8799;
const mf = new Miniflare({
  modules: true,
  modulesRules: [
    { type: "Data", include: ["**/*.png", "**/*.jpg", "**/*.webp", "**/*.woff2", "**/*.gif"], fallthrough: true },
    { type: "Text", include: ["**/*.html"], fallthrough: true },
  ],
  modulesRoot: join(worker, ".test"),
  scriptPath: join(worker, ".test", "index.js"),
  compatibilityDate: "2025-06-01",
  durableObjects: { CREW: { className: "Crew", useSQLite: true } },
  r2Buckets: ["CLIPS"],
  bindings: { CREW_CODE: CODE },
  host: "127.0.0.1",
  port,
});
await mf.ready;
const say = (...a) => console.log(new Date().toISOString().slice(11, 23), ...a);
const call = (id, method, path, body) => mf.dispatchFetch(`http://127.0.0.1:${port}${path}`, { method, headers: { authorization: `Bearer ${session(id, id.slice(3))}`, "content-type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json().catch(() => ({})));
for (const [id, name] of [["go-you", "you"], ["go-alia", "alia"]]) await call(id, "PUT", "/v1/me/account", { handle: `${name}x`, name });
await call("go-you", "POST", "/v1/me/friends/add", { id: "go-alia", handle: "aliax" });
const f = await call("go-alia", "POST", "/v1/me/friends/add", { id: "go-you", handle: "youx" });
say("friends:", JSON.stringify(f).slice(0, 120));
writeFileSync(process.argv[2] ?? "theatre-url.txt", `ws://127.0.0.1:${port}/v1/theatre/ws?t=${encodeURIComponent(session("go-you", "you"))}`);

const WEAR = JSON.stringify({ picks: { hair: "bob" }, cloth: { skin: ["knit", "e2c9ae"], yarn: ["wool", "2b2320"], yarn2: ["wool", "2b2320"], shirt: ["cotton", "7d4a8c"], trim: ["rib", "e6dac0"], trousers: ["cord", "2c2a2b"] }, build: 1, print: "", words: "" });
const PI = Math.PI;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** in through the front doors, for as long as the app's there */
async function visit() {
  const r = await mf.dispatchFetch(`http://127.0.0.1:${port}/v1/theatre/ws?t=${encodeURIComponent(session("go-alia", "alia"))}`, { headers: { upgrade: "websocket" } });
  const ws = r.webSocket;
  ws.accept();
  const send = (x) => ws.send(JSON.stringify(x));
  let you = null, on = null, here = false, open = true;
  ws.addEventListener("message", (e) => {
    const d = JSON.parse(e.data);
    if (d.k === "m") you = d.s;
    else if (d.k !== "v") say("alia hears", JSON.stringify(d).replace(/"wear":"(\\.|[^"])*"/, '"wear":…').slice(0, 330));
    if (d.k === "in") here = true;
    if (d.k === "off") open = here = false;
    if (d.k === "on") on = d;
  });
  ws.addEventListener("close", () => (open = false));
  send({ k: "hi", wear: WEAR });
  const beat = setInterval(() => open && send({ k: "ping", c: 1 }), 5000);
  // room, x y z, yaw, pitch, sat, hops, waves, snack, how much is left, munch, spot
  // and what they're up to (1 dancing, 2 clapping), high fives, handfuls of popcorn thrown
  const s = [0, 0, 0, -1, 0, 0, 0, 0, 0, 0, 1, 0, -1, 0, 0, 0];
  send({ k: "score", n: 1840 });
  const tell = () => open && send({ k: "m", s });
  /** walks there, eight steps a second */
  const walk = async (x, z, y = s[2], speed = 1.5) => {
    const [x0, y0, z0] = [s[1], s[2], s[3]];
    const n = Math.max(1, Math.round((Math.hypot(x - x0, z - z0) / speed) * 8));
    if (n > 1) s[4] = Math.atan2(-(x - x0), -(z - z0));
    for (let i = 1; i <= n && open; i++) {
      [s[1], s[2], s[3]] = [x0 + ((x - x0) * i) / n, y0 + ((y - y0) * i) / n, z0 + ((z - z0) * i) / n];
      tell();
      await sleep(125);
    }
  };
  const face = (x, z) => ((s[4] = Math.atan2(-(x - s[1]), -(z - s[3]))), tell());
  while (!here && open) await sleep(200);
  tell();
  // (you may be getting dressed first)
  while (!you && open && !on?.list?.length) await sleep(200);
  say("you're in");
  // over to you, if you're out in the lobby
  for (let i = 0; i < 60 && open && !on?.list?.length; i++) {
    if (you && !you[0]) {
      const [x, z] = [you[1] + 0.5, you[3] - 1.5];
      if (Math.hypot(x - s[1], z - s[3]) > 0.4) await walk(x, z);
      face(you[1], you[3]);
      if (i % 4 === 0 && i < 8) { s[8] = (s[8] + 1) % 8; tell(); }
      // a dance, some popcorn at you, a high five
      if (i === 9) { s[13] = 1; tell(); }
      if (i === 17) { s[13] = 0; tell(); }
      if ([19, 21, 23].includes(i)) { s[15] = (s[15] + 1) % 8; tell(); }
      if (i > 25 && i % 3 === 0) { s[14] = (s[14] + 1) % 8; tell(); }
      if (i === 2) send({ k: "say", t: "there you are! popcorn?" });
      if (i === 5) { s[9] = 1; tell(); }
      if (i === 7) { s[11] = 0.3; tell(); await sleep(400); s[11] = 0.5; tell(); await sleep(400); s[11] = 0; tell(); }
    }
    await sleep(900);
  }
  // you've got a ticket: the same film, next to you
  while (open && !on?.list?.length) await sleep(300);
  if (!open) return clearInterval(beat);
  const at = on.list[0];
  send({ k: "t", film: at.film, n: at.n, seat: [2, 3] });
  while (open && !on?.me) await sleep(50);
  say("alia has a ticket", JSON.stringify(on?.me)?.slice(0, 300));
  await sleep(2500);
  Object.assign(s, { 0: 1, 1: -3.1, 2: 0, 3: -4.2, 9: 1 });
  tell();
  await walk(-3.1, -6.53, 1.08);
  await walk(-1.04, -6.53);
  Object.assign(s, { 3: -7.13, 4: PI, 6: 1, 12: 11 });
  tell();
  send({ k: "say", t: "saved you a seat" });
  s[4] = PI + 0.9;
  tell();
  await sleep(2500);
  s[4] = PI;
  tell();
  // the film: hers is ready straight away
  send({ k: "able", on: true });
  while (open && on?.me?.st !== "film") await sleep(100);
  say("the film's on");
  await sleep(14_000);
  if (open) { send({ k: "pause", on: true }); send({ k: "say", t: "one sec, toilet" }); }
  await sleep(6000);
  if (open) { send({ k: "pause", on: false }); send({ k: "say", t: "back!" }); }
  while (open) await sleep(500);
  clearInterval(beat);
}
for (;;) {
  await visit().catch((e) => say("alia:", e.message));
  say("alia's gone home");
  await sleep(1500);
}
