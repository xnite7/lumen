// The real server (bundled, on Cloudflare's own runtime), talked to as the apps do.
import assert from "node:assert/strict";
import { createHash, createHmac, createSign, generateKeyPairSync } from "node:crypto";
import { after, before, test } from "node:test";
import { mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Script } from "node:vm";
import { Miniflare, Response } from "miniflare";

const CODE = "test-secret";
const dir = mkdtempSync(join(tmpdir(), "couch-"));
let mf;
const REAL = "https://real.test/stremio/real-secret";

/** the internet, as the server sees it here: only the source answers */
const outside = (q) => {
  const u = q.url;
  if (u === `${REAL}/manifest.json`) return Response.json({ name: "midnite", logo: `${REAL}/logo.png`, conf: `https://x.test/?u=${encodeURIComponent(REAL)}` });
  if (u === `${REAL}/go`) return new Response(null, { status: 302, headers: { location: "https://files.test/film.mkv" } });
  if (u === `${REAL}/film`) return new Response("film", { status: 206, headers: { "content-type": "video/mp4", "content-range": `bytes 0-3/10`, "x-asked": q.headers.get("range") ?? "" } });
  if (u.startsWith("https://www.googleapis.com/oauth2/")) return Response.json({ keys: [{ ...google.publicKey.export({ format: "jwk" }), kid: "k1", alg: "RS256", use: "sig" }] });
  if (u.startsWith("https://api.clip.cafe/")) return asked.push(u), clipcafe(new URL(u).searchParams);
  if (u.startsWith("https://clip.cafe/videos/")) return new Response(new Uint8Array(4000).fill(u.includes("southerly") ? 7 : 1), { headers: { "content-type": "video/mp4" } });
  if (u.startsWith("https://v3-cinemeta.strem.io/meta/movie/")) { const id = u.match(/tt\d+/)[0]; return Response.json({ meta: { name: `Film ${id}`, releaseInfo: "1999" } }); }
  if (/\/lumen\/main\/worker\/src\/(books|light-novels)\.txt$/.test(u)) return new Response(readFileSync(`src/${u.split("/").pop()}`));
  if (u.startsWith("https://openlibrary.org/")) return library.push(u), openLibrary(new URL(u));
  if (u.startsWith("https://v3-cinemeta.strem.io/catalog/")) return stacks.push(u), Response.json({ metas: Array.from({ length: 30 }, (_, i) => { const n = 9000000 + i + (u.includes("imdbRating") ? 20 : 0); return { id: `tt${n}`, type: "movie", name: `Film ${n}`, poster: `https://images.test/${n}.jpg`, imdbRating: i === 3 ? "4.1" : "8.0", releaseInfo: "1999" }; }) });
  return new Response("no", { status: 404 });
};
/** the lists Pick Together asked for */
const stacks = [];
/** Open Library, with Dune in it (and a box of all three, which isn't a book of its own) */
const library = [];
const openLibrary = (u) => {
  const d = (n, title, o = {}) => ({ key: `/works/OL${n}W`, title, author_name: ["Frank Herbert"], first_publish_year: 1970 + n, cover_i: n, edition_count: 100 - n, series_name: ["Dune"], series_position: [String(n)], ...o });
  const all = [d(1, "Dune", { number_of_pages_median: 604 }), d(2, "Dune messiah"), d(9, "Dune (1-3)", { series_position: ["1-3"], edition_count: 500 }), d(5, "Heretics of Dune")];
  if (u.pathname === "/search.json") {
    const [t, q] = [u.searchParams.get("title"), u.searchParams.get("q")];
    return Response.json({ docs: q ? (q.includes('"Dune"') ? all : []) : all.filter((x) => x.title.toLowerCase().includes(t.toLowerCase())) });
  }
  return Response.json({ description: { value: "Set on the desert planet Arrakis, Dune is the story of the boy Paul Atreides.\r\n\r\n----------\r\nAlso contained in: [a box](x)" } });
};
/** Google's sign-in, as its button hands it to the page */
const google = generateKeyPairSync("rsa", { modulusLength: 2048 });
const googleSays = (sub, o = {}) => {
  const now = Math.floor(Date.now() / 1000);
  const part = [{ alg: "RS256", kid: "k1", typ: "JWT" }, { iss: "https://accounts.google.com", aud: "web-client", sub, name: "Sam", email: "s@x.test", email_verified: true, iat: now, exp: now + 3600, ...o }].map((x) => Buffer.from(JSON.stringify(x)).toString("base64url")).join(".");
  return `${part}.${createSign("RSA-SHA256").update(part).sign(google.privateKey, "base64url")}`;
};
/** ClipCafe's API: what it was asked, and its answer (out of requests, unless a test says otherwise) */
const asked = [];
const spent = () => Response.json({ error: "Monthly request limit exceeded for your user tier." }, { status: 429 });
let clipcafe = spent;

const options = () => ({
  modules: true,
  modulesRules: [
    { type: "Data", include: ["**/*.png", "**/*.jpg", "**/*.webp", "**/*.woff2", "**/*.gif", "**/*.zip"], fallthrough: true },
    { type: "Text", include: ["**/*.html"], fallthrough: true },
  ],
  scriptPath: ".test/index.js",
  modulesRoot: ".test",
  compatibilityDate: "2025-06-01",
  durableObjects: { CREW: { className: "Crew", useSQLite: true } },
  durableObjectsPersist: join(dir, "do"),
  r2Buckets: ["CLIPS"],
  outboundService: outside,
  bindings: { CREW_CODE: CODE, OWNER_IDS: "go-owner", REVIEW_CODE: "let-apple-in", CLIPS_PAUSED: "", CLIPCAFE_KEY: "k", GOOGLE_WEB_CLIENT_ID: "web-client", APPLE_SERVICES_ID: "" },
});

const b64u = (s) => Buffer.from(s).toString("base64url");
/** a session as the server signs them */
const session = (id, o = {}) => {
  const body = b64u(JSON.stringify({ id, name: id.replace("go-", ""), pro: true, crew: true, ...o, exp: Math.floor(Date.now() / 1000) + 100 }));
  return `${body}.${createHmac("sha256", CODE).update(body).digest("base64url")}`;
};
const call = async (id, method, path, body, o) => {
  const r = await mf.dispatchFetch(`https://midnite.club${path}`, {
    method,
    redirect: "manual",
    headers: { ...(id ? { authorization: `Bearer ${session(id, o)}` } : {}), "content-type": "application/json" },
    body: body ? JSON.stringify(body) : undefined,
  });
  const text = await r.text();
  let v = text;
  try { v = JSON.parse(text); } catch {}
  return { status: r.status, v, headers: r.headers };
};
const watch = (id, metaId, title = metaId) => call(id, "PUT", "/v1/presence", { watching: metaId ? { metaId, title, type: "movie" } : null, pos: 60, duration: 6000 });
const seen = async (me, them) => (await call(me, "GET", "/v1/presence")).v.members?.find((m) => m.id === them);
/** an account with a handle, as the apps make one */
const account = (id) => call(id, "PUT", "/v1/me/account", { handle: id.replace("go-", "") + "x", name: id.replace("go-", "") });
const befriend = async (a, b) => {
  const r = await call(a, "POST", "/v1/me/friends/add", { id: b, handle: b.replace("go-", "") + "x" });
  const q = await call(b, "POST", "/v1/me/friends/add", { id: a, handle: a.replace("go-", "") + "x" });
  return [r, q];
};
/** `from` presses Join on `to`'s card; `host` lets them in */
const join2 = async (from, to, host = to) => {
  const a = await call(from, "POST", "/v1/ask", { to });
  if (a.status !== 200) return a;
  const inbox = (await call(host, "GET", `/v1/inbox/${host}`)).v.asks;
  assert.ok(inbox.some((x) => x.id === a.v.id), `${host} should be the one asked`);
  return call(host, "POST", `/v1/ask/${a.v.id}`, { accept: true });
};
const report = (id, metaId, pos = 60) => call(id, "PUT", "/v1/room", { metaId, videoId: metaId, type: "movie", title: metaId, pos, paused: false });
/** a live line, as the apps open one */
const line = async (id, room) => {
  const r = await mf.dispatchFetch(`https://midnite.club/v1/room/${room}/ws?t=${encodeURIComponent(`${session(id)}`)}`, { headers: { upgrade: "websocket" } });
  if (!r.webSocket) return { status: r.status };
  const got = [];
  r.webSocket.accept();
  r.webSocket.addEventListener("message", (e) => got.push(JSON.parse(e.data)));
  return { status: r.status, ws: r.webSocket, got, send: (x) => r.webSocket.send(JSON.stringify(x)) };
};
const until = async (f, ms = 3000) => {
  const t = Date.now();
  while (Date.now() - t < ms) {
    const v = await f();
    if (v) return v;
    await new Promise((r) => setTimeout(r, 25));
  }
  return null;
};

before(async () => {
  mf = new Miniflare(options());
  await mf.ready;
});
after(async () => { await mf?.dispose(); });

test("no session, no answers", async () => {
  assert.equal((await call(null, "GET", "/v1/presence")).status, 401);
});

test("not let in: nothing but asking to come in", async () => {
  const out = { crew: false, pro: false };
  assert.equal((await call("go-new", "GET", "/v1/presence", null, out)).status, 403);
  assert.equal((await call("go-new", "GET", "/v1/me/source", null, out)).status, 403);
  assert.equal((await call("go-new", "GET", "/v1/admin/people", null, out)).status, 403);
  assert.equal((await call("go-new", "POST", "/v1/me/access", { note: "hi <b>" }, out)).v.status, "pending");
  const p = (await call("go-owner", "GET", "/v1/admin/people")).v.people.find((x) => x.id === "go-new");
  assert.equal(p.status, "pending");
  assert.ok(!JSON.stringify(p).includes("<"));
});

test("let in, your own source key; taken away, it's dead; let back in, a new one", async () => {
  assert.equal((await call("go-owner", "POST", "/v1/admin/source", { link: "http://plain.test/x" })).status, 400);
  assert.equal((await call("go-owner", "POST", "/v1/admin/source", { link: `${REAL}/manifest.json` })).status, 200);
  await call("go-owner", "POST", "/v1/admin/decide", { id: "go-new", status: "ok" });
  const one = (await call("go-new", "GET", "/v1/me/source")).v.url;
  assert.match(one, /^https:\/\/midnite\.club\/s\/[0-9a-f]{32}\/manifest\.json$/);
  // through couch: the real link shows nowhere, files and jumps pass through
  const m = await call(null, "GET", new URL(one).pathname);
  assert.equal(m.v.name, "midnite");
  assert.ok(!JSON.stringify(m.v).includes("real-secret"), JSON.stringify(m.v));
  const at = new URL(one).pathname.replace("/manifest.json", "");
  assert.equal((await call(null, "GET", `${at}/go`)).headers.get("location"), "https://files.test/film.mkv");
  assert.equal((await call(null, "GET", `${at}/film`)).status, 206);
  const people = JSON.stringify((await call("go-owner", "GET", "/v1/admin/people")).v);
  assert.ok(!people.includes(one.split("/")[4]), "the dashboard never shows anyone's key");
  await call("go-owner", "POST", "/v1/admin/decide", { id: "go-new", status: "revoked" });
  assert.equal((await call("go-new", "GET", "/v1/me/source")).status, 403);
  assert.equal((await call(null, "GET", new URL(one).pathname)).status, 403);
  await call("go-owner", "POST", "/v1/admin/decide", { id: "go-new", status: "ok" });
  assert.notEqual((await call("go-new", "GET", "/v1/me/source")).v.url, one);
});

test("the review code: the demo only, and it can't be guessed at", async () => {
  const out = { crew: false, pro: false };
  assert.equal((await call("ap-rev", "POST", "/v1/me/access", { code: "nope" }, out)).status, 403);
  assert.equal((await call("ap-rev", "POST", "/v1/me/access", { code: "let-apple-in" }, out)).v.status, "ok");
  assert.match((await call("ap-rev", "GET", "/v1/me/source")).v.url, /\/demo\/manifest\.json$/);
  let last;
  for (let i = 0; i < 10; i++) last = await call("ap-bad", "POST", "/v1/me/access", { code: `x${i}` }, out);
  assert.equal(last.status, 429);
});

test("friends: only the people you've added show", async () => {
  for (const id of ["go-alia", "go-sultan", "go-mom", "go-mari"]) {
    const r = await call(id, "PUT", "/v1/me/account", { handle: id.replace("go-", "") + "x", name: id });
    assert.equal(r.status, 200, JSON.stringify(r.v));
  }
  await watch("go-alia", "tt1");
  assert.equal(await seen("go-mom", "go-alia"), undefined);
  for (const [a, b] of [["go-sultan", "go-alia"], ["go-sultan", "go-mom"], ["go-sultan", "go-mari"], ["go-alia", "go-mari"]]) {
    const r = await befriend(a, b);
    assert.ok(r.every((x) => x.status === 200), JSON.stringify(r.map((x) => [x.status, x.v])));
  }
  assert.equal((await seen("go-sultan", "go-alia")).watching.metaId, "tt1");
});

test("the Pro star: only on the people you've added who have Pro", async () => {
  for (const [id, pro] of [["go-alia", true], ["go-mom", false]]) {
    await call(id, "POST", "/v1/me/access", { note: "" }, { crew: false, pro: false });
    assert.equal((await call("go-owner", "POST", "/v1/admin/decide", { id, status: "ok", pro })).status, 200);
  }
  const pro = (await call("go-sultan", "GET", "/v1/people")).v.pro;
  assert.ok(pro.includes("go-alia") && !pro.includes("go-mom"), JSON.stringify(pro));
  assert.ok(!(await call("go-mom", "GET", "/v1/people")).v.pro.includes("go-alia"), "mom hasn't added alia");
  assert.equal((await call("go-sultan", "GET", "/v1/profile/go-alia")).v.pro, true);
  assert.equal((await call("go-sultan", "GET", "/v1/profile/go-mom")).v.pro, false);
});

test("on a couch with someone mom hasn't added: she doesn't see it and can't join, whoever hosts", async () => {
  await watch("go-sultan", "tt1");
  assert.equal((await seen("go-mom", "go-sultan")).watching.metaId, "tt1");
  assert.equal((await join2("go-sultan", "go-alia")).status, 200);
  await report("go-alia", "tt1");
  assert.equal((await seen("go-mom", "go-sultan")).watching, undefined);
  assert.equal((await call("go-mom", "POST", "/v1/ask", { to: "go-sultan" })).status, 403);
  // mari knows them both
  assert.equal((await seen("go-mari", "go-sultan")).watching.metaId, "tt1");
});

test("nobody off the couch can look it up", async () => {
  assert.equal((await call("go-mom", "GET", "/v1/room/go-alia")).v.room, null);
  const r = (await call("go-sultan", "GET", "/v1/room/go-alia")).v.room;
  assert.equal(r.videoId, "tt1");
  for (const k of ["subs", "web", "seen", "via"]) assert.ok(!(k in r), k);
  assert.equal((await line("go-mom", "go-alia")).status, 403);
});

test("joining a guest asks the host, and lands on the host's couch", async () => {
  assert.equal((await join2("go-mari", "go-sultan", "go-alia")).status, 200);
  assert.equal((await call("go-mari", "GET", "/v1/room/go-sultan")).v.room.host, "go-alia");
  const l = await line("go-mari", "go-sultan");
  assert.equal(l.status, 101);
  await report("go-alia", "tt1", 777);
  assert.ok(await until(() => l.got.some((d) => d.k === "s" && d.p >= 777)));
  l.ws.close();
});

test("a deploy in the middle of a film: the couch is still there", async () => {
  await new Promise((r) => setTimeout(r, 300));
  await mf.dispose();
  mf = new Miniflare(options());
  await mf.ready;
  const r = (await call("go-sultan", "GET", "/v1/room/go-alia")).v.room;
  assert.ok(r, "the couch survived");
  assert.deepEqual(r.guests.sort(), ["go-mari", "go-sultan"]);
  assert.equal((await line("go-sultan", "go-alia")).status, 101);
});

test("a guest leaves, the host ends it", async () => {
  const g = await line("go-sultan", "go-alia");
  await call("go-mari", "DELETE", "/v1/room/go-sultan/go-mari");
  assert.deepEqual((await call("go-sultan", "GET", "/v1/room/go-alia")).v.room.guests, ["go-sultan"]);
  // (a guest can't end it for everyone)
  await call("go-sultan", "DELETE", "/v1/room/go-alia");
  assert.ok((await call("go-sultan", "GET", "/v1/room/go-alia")).v.room);
  const h = await line("go-alia", "go-alia");
  h.send({ k: "bye" });
  assert.ok(await until(() => g.got.some((d) => d.k === "hostleft")));
  assert.equal((await call("go-sultan", "GET", "/v1/room/go-alia")).v.room, null);
  assert.equal((await seen("go-mom", "go-sultan"))?.watching, undefined, "(presence starts over after a restart)");
});

const clip = async (id, range = "bytes=0-9") => {
  const r = await mf.dispatchFetch(`https://midnite.club/clip/${id}?t=${encodeURIComponent(session("go-sultan"))}`, { headers: { range, authorization: `Bearer ${session("go-sultan")}` } });
  return { status: r.status, bytes: new Uint8Array(await r.arrayBuffer()) };
};

test("clips: one pick is one search, and it's remembered", async () => {
  clipcafe = (q) => Response.json({ hits: { hits: q.get("duration") === "20-" ? [{ _source: { slug: "a-scene", duration: 30, views: 11, download: "" } }] : [] } });
  assert.equal((await call("go-sultan", "GET", "/v1/clip/tt0133093?title=The%20Matrix&year=1999")).v.clip, true);
  assert.equal(asked.length, 1, asked.join("\n"));
  const kept = await (await mf.getR2Bucket("CLIPS")).get("pick/tt0133093.json");
  assert.equal((await kept.json()).pick.slug, "a-scene");
  clipcafe = spent;
});

test("The Odyssey plays its hand-picked scene: out of requests, and never the wrong one kept before", async () => {
  await (await mf.getR2Bucket("CLIPS")).put("tt33764258.mp4", new Uint8Array(4000).fill(9));
  asked.length = 0;
  assert.equal((await call("go-sultan", "GET", "/v1/clip/tt33764258")).v.clip, true);
  const r = await clip("tt33764258");
  assert.equal(r.status, 206);
  assert.deepEqual([...new Set(r.bytes)], [7]);
  assert.equal(asked.length, 0, "no ClipCafe request spent");
});

test("/pdfdll: the page, and a zip that matches the hash it shows", async () => {
  const page = await mf.dispatchFetch("https://couch.test/pdfdll");
  assert.equal(page.status, 200);
  const zip = await mf.dispatchFetch("https://couch.test/pdfdll/SimplePdfPreview.zip");
  assert.equal(zip.headers.get("content-type"), "application/zip");
  const hash = createHash("sha256").update(Buffer.from(await zip.arrayBuffer())).digest("hex");
  assert.ok((await page.text()).includes(hash));
});

test("every page's own script can be read by a browser", async () => {
  let n = 0;
  for (const path of ["/", "/download", "/privacy", "/terms", "/add", "/login?n=" + "a".repeat(32), "/admin"]) {
    const { status, v } = await call(null, "GET", path);
    assert.equal(status, 200, path);
    for (const [, attrs, code] of String(v).matchAll(/<script([^>]*)>([\s\S]*?)<\/script>/g)) {
      if (/src=|json|module/.test(attrs)) continue;
      // (one wrong quote and nothing on the page works: the Google button never showed up)
      assert.doesNotThrow(() => new Script(code), `a script on ${path}`);
      n++;
    }
  }
  assert.ok(n >= 6, `only ${n} scripts found`);
});

test("filler episodes: every list can be read, none is both, and an unknown show has none", async () => {
  const eps = (t) => t.split(" ").filter(Boolean).flatMap((p) => {
    const m = p.match(/^(\d+):([\d,-]+)$/);
    assert.ok(m, p);
    return m[2].split(",").flatMap((r) => { const [a, b = a] = r.split("-").map(Number); assert.ok(b >= a && b < 1000, p); return Array.from({ length: b - a + 1 }, (_, i) => `${m[1]}:${a + i}`); });
  });
  const op = (await call(null, "GET", "/fillers?id=tt0388629")).v;
  const f = eps(op.filler), m = eps(op.part);
  assert.ok(f.length > 80 && m.length > 30);
  assert.equal(f.filter((x) => m.includes(x)).length, 0);
  assert.ok(f.includes("11:53") && !f.includes("1:1"));
  assert.deepEqual((await call(null, "GET", "/fillers?id=tt0903747")).v, { filler: "", part: "" });
});

test("the novel a title comes from: its book, the series in order, and asked for only once", async () => {
  const { book } = (await call(null, "GET", "/book?id=tt15239678")).v; // Dune: Part Two
  assert.equal(book.series, "Dune");
  assert.equal(book.at, 0);
  // (no boxes, and nothing after a gap: book 5 without 3 and 4 is no order)
  assert.deepEqual(book.books.map((b) => [b.n, b.title]), [[1, "Dune"], [2, "Dune messiah"]]);
  assert.equal(book.books[0].year, 1965, "the year it came out, not some edition's");
  assert.equal(book.books[0].about, "Set on the desert planet Arrakis, Dune is the story of the boy Paul Atreides.");
  const n = library.length;
  await call(null, "GET", "/book?id=tt15239678");
  assert.equal(library.length, n);
  const ln = (await call(null, "GET", "/book?id=tt5607616")).v.book; // (AniList says no here, as it does live)
  assert.deepEqual([ln.kind, ln.books[0].title, ln.books[0].author], ["light novel", "Re:ZERO -Starting Life in Another World-", "Tappei Nagatsuki"]);
  assert.match(ln.books[0].cover, /^https:\/\/s4\.anilist\.co\/.+\.jpg$/);
  assert.equal((await call(null, "GET", "/book?id=tt2582802")).v.book, null, "Whiplash isn't from one");
  assert.equal((await call(null, "GET", "/book?id=../x")).status, 400);
});

test("Guess the Scene starts even while ClipCafe is out of requests, without asking about every film", async () => {
  clipcafe = spent;
  asked.length = 0;
  // one film's scene is kept on our side (its file is in the bucket): that's the one that comes up, and it plays
  await (await mf.getR2Bucket("CLIPS")).put("tt0110357.mp4", new Uint8Array(4000).fill(7));
  const kept = await call("go-gamer", "POST", "/v1/game/start", { mode: "endless" });
  assert.equal(kept.status, 200, "a saved scene is enough to play");
  assert.ok(kept.v.options.some((o) => o.title === "Film tt0110357"));
  assert.ok(asked.length <= 4, `${asked.length} requests`);
  asked.length = 0;
  const five = await call("go-gamer", "POST", "/v1/game/start", { mode: "daily" });
  assert.equal(five.status, 200, "today's five start with it too");
  assert.equal(asked.length, 0, "and ClipCafe isn't asked again");
  // three more films have a scene
  const good = ["tt0111161", "tt0068646", "tt0468569", "tt0110357"];
  const scene = (q) => Response.json({ hits: { hits: good.includes(q.get("imdb")) ? [{ _source: { slug: `s-${q.get("imdb")}`, duration: 30, views: 1, imdb: q.get("imdb") } }] : [] } });
  const play = async (id, reveal) => {
    clipcafe = scene;
    let r = (await call(id, "POST", "/v1/game/start", { mode: "endless" })).v;
    for (let i = 0; i < 9 && r; i++) {
      if (reveal && i === 0) await call(id, "POST", "/v1/game/reveal", { game: r.game });
      const a = (await call(id, "POST", "/v1/game/answer", { game: r.game, pick: r.options.findIndex((o) => good.some((g) => o.title === `Film ${g}`)) })).v;
      if (a.done) return a.done;
      r = a.next;
    }
  };
  await befriend("go-gamer", "go-rival");
  await call("go-gamer", "PUT", "/v1/me/account", { handle: "gamerx", name: "Gamer" });
  const games = async (who) => (await call(who, "GET", "/v1/activity")).v.feed.filter((a) => a.kind === "game");
  const one = await play("go-gamer", true);
  assert.ok(one.score > 0, "scored");
  assert.deepEqual((await games("go-gamer")).map((g) => [g.who, g.score, g.crown]), [["go-gamer", one.score, "took"]]);
  // out of requests again: a known film, straight away
  clipcafe = spent;
  asked.length = 0;
  assert.equal((await call("go-gamer", "POST", "/v1/game/start", { mode: "endless" })).status, 200);
  assert.ok(asked.length <= 4, `${asked.length} requests`);
  const two = await play("go-rival", false);
  if (two.score > one.score) assert.equal((await games("go-rival"))[0].crown, "stole");
  assert.equal((await games("go-rival")).length <= 1, true, "only the latest game is told");
  clipcafe = spent;
});

test("signing in on a computer with Google: the waiting app picks the account up, once", async () => {
  const page = await call(null, "GET", "/login?n=" + "a".repeat(32));
  assert.match(page.v, /G="web-client",A=""/);
  // (Google's button refuses a page that doesn't say which site it is; the code in the address stays here)
  assert.equal(page.headers.get("referrer-policy"), "strict-origin-when-cross-origin");
  assert.deepEqual((await call(null, "GET", "/config")).v.signin, { google: true, apple: false });

  const n = "b".repeat(32);
  assert.equal((await call(null, "GET", `/v1/weblogin/poll?n=${n}`)).v.waiting, true);
  assert.equal((await call(null, "POST", "/v1/weblogin", { google: googleSays("1077000077", { aud: "someone-else" }), n })).status, 401);
  assert.equal((await call(null, "POST", "/v1/weblogin", { google: googleSays("1077000077", { exp: 1 }), n })).status, 401);
  assert.equal((await call(null, "GET", `/v1/weblogin/poll?n=${n}`)).v.waiting, true, "a sign-in that didn't work leaves nothing");
  const r = await call(null, "POST", "/v1/weblogin", { google: googleSays("1077000077"), n });
  assert.equal(r.status, 200);
  assert.ok(!r.v.account, "the account goes to the app, not the page");
  const { account } = (await call(null, "GET", `/v1/weblogin/poll?n=${n}`)).v;
  assert.match(account, /^[0-9a-f]{64}$/);
  assert.equal((await call(null, "GET", `/v1/weblogin/poll?n=${n}`)).v.waiting, true, "once");
  const me = (await call(null, "POST", "/v1/auth", { account })).v;
  assert.equal(me.name, "Sam");
  assert.equal(me.access, "none", "signed in isn't let in");
  // the same Google person again: the same account
  await call(null, "POST", "/v1/weblogin", { google: googleSays("1077000077"), n });
  const again = (await call(null, "GET", `/v1/weblogin/poll?n=${n}`)).v.account;
  assert.equal((await call(null, "POST", "/v1/auth", { account: again })).v.id, me.id);

  // someone who was here before joins it: friends come along, and either way in is the same person
  assert.equal((await call("204", "PUT", "/v1/me/account", { handle: "samx", name: "Sam" })).status, 200);
  await call("204", "POST", "/v1/me/friends/add", { id: "go-mari", handle: "marix" });
  await call("go-mari", "POST", "/v1/me/friends/add", { id: "204", handle: "samx" });
  assert.equal((await call("204", "POST", "/v1/me/account/link", { account: again })).status, 200);
  const now = (await call(null, "POST", "/v1/auth", { account: again })).v;
  assert.equal(now.id, "204");
  assert.ok((await call("204", "GET", "/v1/me/friends")).v.friends.some((f) => f.id === "go-mari"));
});

test("someone who signed in with Apple or Google has a page, for friends only, and can be invited", async () => {
  await call("go-alia", "PUT", "/v1/profile", { watching: [{ id: "tt1", type: "movie", name: "One" }], recent: [], plan: [], stats: { movies: 3 }, source: "couch" });
  assert.equal((await call("go-sultan", "GET", "/v1/profile/go-alia")).v.profile.stats.movies, 3);
  assert.equal((await call("go-mom", "GET", "/v1/profile/go-alia")).status, 404);
  const p = await call("go-sultan", "POST", "/v1/party", { title: { id: "tt1", type: "movie", name: "One" }, at: Date.now() + 3600_000, invite: ["go-alia"] });
  assert.equal(p.status, 200, JSON.stringify(p.v));
  assert.ok((await call("go-alia", "GET", "/v1/parties")).v.parties.some((x) => x.host === "go-sultan"), "she's asked");
  assert.ok(!(await call("go-mom", "GET", "/v1/parties")).v.parties.some((x) => x.host === "go-sultan"), "nobody else is");
});

test("a long list of yours follows you; a title's record stays small", async () => {
  const items = Array.from({ length: 180 }, (_, i) => ({ id: `tt${1000000 + i}`, type: "movie", name: `A film with quite a long name, number ${i}`, poster: `https://images.metahub.space/poster/medium/tt${1000000 + i}/img` }));
  const lib = (id, body) => call(id, "POST", "/v1/me/lib", body);
  await lib("go-lena", { since: 0, items: [{ id: "list:L1", m: 5, d: { kind: "list", list: { id: "L1", name: "long", items } } }, { id: "tt1", m: 5, d: { _id: "tt1", pad: "x".repeat(20_000) } }] });
  const got = (await lib("go-lena", { since: 0, items: [] })).v.items;
  assert.deepEqual(got.map((x) => x.id), ["list:L1"]);
  assert.equal(got[0].d.list.items.length, 180);
});

test("Moments: friends get them at their second, nobody else does", async () => {
  for (const id of ["go-mo", "go-moa"]) await account(id);
  await befriend("go-mo", "go-moa");
  const left = await call("go-mo", "POST", "/v1/moments/tt5000001", { at: 61.24, emoji: "😭" });
  assert.equal(left.status, 200);
  await call("go-mo", "POST", "/v1/moments/tt5000001", { at: 61.9, emoji: "😭" });
  await call("go-mo", "POST", "/v1/moments/tt5000001", { at: 10, text: "  watch   his  hands " });
  const hers = (await call("go-moa", "GET", "/v1/moments/tt5000001")).v.moments;
  assert.deepEqual(hers.map((x) => [x.at, x.emoji ?? x.text, x.name, x.mine]), [[10, "watch his hands", "mo", undefined], [61.2, "😭", "mo", undefined]]);
  assert.deepEqual((await call("go-stranger", "GET", "/v1/moments/tt5000001")).v.moments, []);
  assert.equal((await call("go-mo", "POST", "/v1/moments/tt5000001", { at: 5, emoji: "<b>" })).status, 400);
  assert.equal((await call("go-mo", "POST", "/v1/moments/tt5000001", { at: -5, emoji: "😭" })).status, 400);
  // an episode's: counted on the show's page, and tt500000 isn't tt5000001
  await call("go-mo", "POST", `/v1/moments/${encodeURIComponent("tt5000002:1:2")}`, { at: 5, emoji: "🔥" });
  assert.deepEqual((await call("go-moa", "GET", "/v1/moments/of/tt5000002")).v, { people: [{ id: "go-mo", name: "mo", n: 1, videos: { "tt5000002:1:2": 1 } }], total: 1 });
  assert.equal((await call("go-moa", "GET", "/v1/moments/of/tt500000")).v.total, 0);
  assert.equal((await call("go-stranger", "GET", "/v1/moments/of/tt5000002")).v.total, 0);
  // only your own come off
  assert.equal((await call("go-moa", "DELETE", `/v1/moments/tt5000001/${left.v.moment.n}`)).status, 404);
  assert.equal((await call("go-mo", "DELETE", `/v1/moments/tt5000001/${left.v.moment.n}`)).status, 200);
  assert.equal((await call("go-moa", "GET", "/v1/moments/tt5000001")).v.moments.length, 1);
});

test("Pick Together: nothing either has seen, a match when both want it, and a no is never told", async () => {
  for (const id of ["go-pa", "go-pb"]) await account(id);
  await befriend("go-pa", "go-pb");
  await call("go-pb", "PUT", "/v1/profile", { watching: [], recent: [], plan: [], taste: { ids: ["tt9000001"], ratings: {}, loved: [] } });
  assert.equal((await call("go-pa", "POST", "/v1/match", { with: ["go-stranger"], kind: "movie" })).status, 400);
  const made = (await call("go-pa", "POST", "/v1/match", { with: ["go-pb"], kind: "movie", genre: "Comedy" })).v.match;
  assert.ok(stacks.every((u) => u.includes("genre=Comedy")));
  const ids = made.left.map((c) => c.id);
  assert.ok(ids.length >= 20 && !ids.includes("tt9000001") && !ids.includes("tt9000003"), "seen ones and bad ones stay out");
  assert.equal((await call("go-stranger", "GET", `/v1/match/${made.id}`)).status, 404);
  const [yes, no] = [ids[20], ids[1]];
  await call("go-pa", "POST", `/v1/match/${made.id}`, { answers: { [yes]: true, [no]: false } });
  const his = (await call("go-pb", "GET", "/v1/match")).v.matches[0];
  assert.equal(his.waiting, ids.length);
  const all = (await call("go-pb", "GET", `/v1/match/${made.id}`)).v.match;
  assert.ok(!JSON.stringify(all).includes('"said"') && all.hits.length === 0);
  assert.equal(all.people.find((p) => p.id === "go-pa").done, 2);
  const r = await call("go-pb", "POST", `/v1/match/${made.id}`, { answers: { [yes]: true, [no]: true } });
  assert.deepEqual(r.v.hit.map((c) => c.id), [yes]);
  assert.deepEqual((await call("go-pa", "GET", `/v1/match/${made.id}`)).v.match.hits.map((c) => c.id), [yes]);
  await call("go-pb", "DELETE", `/v1/match/${made.id}`);
  assert.deepEqual((await call("go-pa", "GET", "/v1/match")).v.matches, []);
});

test("a stranger is nowhere: every page the server answers, asked by someone they haven't added", async () => {
  const them = "go-hidden";
  const t = { id: "tt7000001", type: "movie", name: "Secret film" };
  for (const id of [them, "go-nosy", "go-close"]) await account(id);
  await befriend(them, "go-close");
  await watch(them, t.id, t.name);
  await report(them, t.id);
  await call(them, "PUT", "/v1/profile", { watching: [t], recent: [t], plan: [t], taste: { ids: [t.id], ratings: {}, loved: [t] } });
  await call(them, "POST", "/v1/activity", { kind: "review", title: t, rating: 9, text: "so good" });
  await call(them, "POST", `/v1/me/reviews/${t.id}`, { rating: 9, text: "so very good", title: t });
  await call(them, "POST", `/v1/moments/${t.id}`, { at: 5, text: "hidden words" });
  await call(them, "POST", "/v1/party", { title: t, at: Date.now() + 3600_000, invite: "all" });
  const asks = ["/v1/presence", `/v1/frame/${them}`, "/v1/people", `/v1/profile/${them}`, "/v1/activity", `/v1/reviews/${t.id}`, `/v1/me/reviews/${t.id}`, "/v1/parties", "/v1/parties/past", "/v1/together", `/v1/room/${them}`, `/v1/room/${them}/subs`, `/v1/react/${them}`, "/v1/looks", `/v1/looks?ids=${them}`, "/v1/live", `/v1/moments/${t.id}`, `/v1/moments/of/${t.id}`, "/v1/match", "/v1/game", "/v1/game/board", "/v1/game/feed", "/v1/me", "/v1/me/friends", "/v1/me/bell", "/v1/favs", `/v1/me/lists/of/${them}`, "/v1/admin/people", `/v1/inbox/${them}`];
  // (a friend does get it, so there's something to hide)
  for (const p of ["/v1/presence", `/v1/profile/${them}`, "/v1/activity", `/v1/reviews/${t.id}`, `/v1/moments/${t.id}`, "/v1/parties"]) {
    const said = JSON.stringify((await call("go-close", "GET", p)).v);
    assert.ok(/Secret film|hidden words|so good/.test(said), `${p} has nothing for a friend: ${said.slice(0, 200)}`);
  }
  for (const p of asks) {
    const r = await call("go-nosy", "GET", p);
    const said = JSON.stringify(r.v);
    assert.ok(!said.includes(them) && !/"name":"hidden"/.test(said), `${p} told a stranger about them: ${said.slice(0, 200)}`);
    if (p !== `/v1/me/reviews/${t.id}`) assert.ok(!said.includes("Secret film") && !said.includes("hidden words"), `${p} told a stranger what they watch: ${said.slice(0, 200)}`);
  }
});

test("deleting an account leaves nothing of it for anybody", async () => {
  const [me, pal] = ["go-leaver", "go-pal"];
  for (const id of [me, pal]) await account(id);
  await befriend(me, pal);
  const t = { id: "tt7000002", type: "movie", name: "Leaving film" };
  await watch(me, t.id, t.name);
  await call(me, "PUT", "/v1/profile", { watching: [t], recent: [t], plan: [t], taste: { ids: [t.id], ratings: {}, loved: [] } });
  await call(me, "POST", "/v1/activity", { kind: "review", title: t, rating: 9, text: "bye" });
  await call(me, "POST", `/v1/me/reviews/${t.id}`, { rating: 9, text: "bye", title: t });
  await call(me, "POST", `/v1/moments/${t.id}`, { at: 5, text: "bye" });
  await call(me, "POST", "/v1/match", { with: [pal], kind: "movie" });
  assert.equal((await call(pal, "GET", `/v1/moments/${t.id}`)).v.moments.length, 1);
  assert.equal((await call(me, "DELETE", "/v1/me/account")).status, 200);
  for (const p of ["/v1/presence", "/v1/people", `/v1/profile/${me}`, "/v1/activity", `/v1/reviews/${t.id}`, `/v1/me/reviews/${t.id}`, `/v1/moments/${t.id}`, "/v1/match", "/v1/me/friends"]) {
    const said = JSON.stringify((await call(pal, "GET", p)).v);
    assert.ok(!said.includes(me) && !said.includes("bye"), `${p} still has them: ${said.slice(0, 200)}`);
  }
});

// ── The Theatre, with friends in it

/** in through the front doors */
const theatre = async (id, wear = "") => {
  const r = await mf.dispatchFetch(`https://midnite.club/v1/theatre/ws?t=${encodeURIComponent(session(id))}`, { headers: { upgrade: "websocket" } });
  if (!r.webSocket) return { status: r.status };
  const got = [];
  r.webSocket.accept();
  r.webSocket.addEventListener("message", (e) => got.push(JSON.parse(e.data)));
  const send = (x) => r.webSocket.send(JSON.stringify(x));
  send({ k: "hi", wear });
  const of = (k, f) => got.filter((x) => x.k === k && (!f || x.f === f || x.p?.id === f));
  const last = (k, f) => of(k, f).at(-1);
  await until(() => last("on"));
  return { id, ws: r.webSocket, got, send, of, last, on: () => last("on"), close: () => r.webSocket.close() };
};
const pals = async (a, b) => {
  for (const id of [a, b]) await account(id);
  await befriend(a, b);
};
const quietly = () => new Promise((r) => setTimeout(r, 250));
const FILM = { id: "tt4729430", name: "Klaus", poster: "https://x.test/klaus.jpg", runtime: "96 min" };

test("The Theatre: friends see each other come in, walk about and leave; nobody else does", async () => {
  await pals("go-th1", "go-th2");
  const [a, b, x] = [await theatre("go-th1", '{"hat":1}'), await theatre("go-th2"), await theatre("go-th3")];
  assert.ok(await until(() => b.last("in", "go-th1")), "b should hear a's here");
  assert.equal(b.last("in", "go-th1").p.wear, '{"hat":1}');
  a.send({ k: "m", s: [0, 1.5, 0, -4.25, 0.1] });
  assert.ok(await until(() => b.last("m", "go-th1")));
  assert.deepEqual(b.last("m", "go-th1").s, [0, 1.5, 0, -4.25, 0.1]);
  b.send({ k: "say", t: "  over   here  " });
  assert.equal((await until(() => a.last("say", "go-th2"))).t, "over here");
  b.send({ k: "v", d: "AAAA", q: 1 });
  assert.ok(await until(() => a.last("v", "go-th2")));
  assert.deepEqual((await call("go-th1", "GET", "/v1/theatre")).v.people.map((p) => p.id), ["go-th2"]);
  assert.deepEqual((await call("go-th3", "GET", "/v1/theatre")).v.people, []);
  await quietly();
  assert.deepEqual(x.got.filter((m) => m.k !== "on"), [], "a stranger heard something");
  assert.deepEqual(x.on().list, []);
  a.close();
  assert.ok(await until(() => b.last("off", "go-th1")), "b should hear a's gone home");
  b.close(), x.close();
});

test("The Theatre: best scores on the machine are for you and people you've both added", async () => {
  await pals("go-kp1", "go-kp2");
  const [a, x] = [await theatre("go-kp1"), await theatre("go-kp3")];
  a.send({ k: "score", n: 900 });
  assert.deepEqual((await until(() => a.last("bests"))).l.map((l) => [l.id, l.n, l.me]), [["go-kp1", 900, true]]);
  // (somebody who comes in later sees it too, and beats it while they're both there)
  const b = await theatre("go-kp2");
  assert.deepEqual((await until(() => b.last("bests"))).l.map((l) => [l.id, l.n, l.me]), [["go-kp1", 900, false]]);
  b.send({ k: "score", n: 1200.7 });
  assert.ok(await until(() => a.last("bests").l.length === 2));
  assert.deepEqual(a.last("bests").l.map((l) => [l.id, l.n]), [["go-kp2", 1200], ["go-kp1", 900]]);
  // straight after another one, a million, or nothing at all: no
  b.send({ k: "score", n: 5000 });
  a.send({ k: "score", n: -4 });
  x.send({ k: "score", n: "lots" });
  await quietly();
  assert.equal(a.last("bests").l[0].n, 1200);
  assert.deepEqual(x.of("bests"), [], "a stranger saw a score");
  a.close(), b.close(), x.close();
});

test("The Theatre: a friend's ticket for the same film is the same showing, on one clock", async () => {
  await pals("go-tk1", "go-tk2");
  const [a, b] = [await theatre("go-tk1"), await theatre("go-tk2")];
  a.send({ k: "t", film: FILM, n: 9, seat: [2, 2], turn: 4 });
  const seen = await until(() => b.on().list[0]);
  assert.equal(seen.film.name, "Klaus");
  assert.deepEqual(seen.seats.map((s) => [s.f, s.s]), [["go-tk1", [2, 2]]]);
  // the same seat isn't given twice
  b.send({ k: "t", film: FILM, n: 1, seat: [2, 2] });
  const mine = await until(() => b.on().me);
  assert.equal(mine.id, a.on().me.id);
  assert.equal(mine.n, 9);
  assert.equal(mine.turn, 4);
  assert.notDeepEqual(mine.seats.find((s) => s.me).s, [2, 2]);
  // a goes in: b (still in the lobby) sees them go through the door, and nothing of the room
  a.send({ k: "m", s: [0, 18, 0, -8] }), b.send({ k: "m", s: [0, 0, 0, -3] });
  await until(() => b.last("m", "go-tk1"));
  a.send({ k: "m", s: [1, 4, 0, -8] });
  assert.ok(await until(() => b.last("gone", "go-tk1")));
  const n = b.of("m", "go-tk1").length;
  a.send({ k: "m", s: [1, 4, 0, -7] });
  await quietly();
  assert.equal(b.of("m", "go-tk1").length, n, "b saw through the wall");
  // the lights go down, b comes in and sits: they're told when it was
  a.send({ k: "go", to: "show", pos: 0 });
  assert.equal((await until(() => b.on().me.st === "show" && b.on())).me.st, "show");
  b.send({ k: "m", s: [1, 4, 0, -8] });
  assert.ok(await until(() => b.of("m", "go-tk1").length > n), "b should see a in the room");
  // a's film is ready first: it waits for b's
  a.send({ k: "go", to: "film", pos: 0 });
  await quietly();
  assert.equal(a.on().me.st, "show");
  b.send({ k: "able", on: true });
  const go = await until(() => a.on().me.st === "film" && a.on());
  assert.ok(Math.abs(go.ts - go.me.at) < 200, "it should start from its first second");
  assert.equal((await until(() => b.on().me.st === "film" && b.on())).me.at, go.me.at);
  // paused for everyone, and on again from the same moment
  b.send({ k: "pause", on: true });
  const held = await until(() => a.on().me.pa && a.on().me);
  await quietly();
  a.send({ k: "pause", on: false });
  const on = await until(() => !b.on().me.pa && b.on());
  assert.ok(Math.abs((on.ts - on.me.at) / 1000 - held.pos) < 0.2);
  // with two of them there nobody's own player moves the clock
  a.send({ k: "at", pos: 900 });
  b.send({ k: "go", to: "film" });
  await quietly();
  assert.equal(b.on().me.at, on.me.at);
  a.close(), b.close();
});

test("The Theatre: asking a friend along", async () => {
  await pals("go-ak1", "go-ak2");
  await pals("go-ak1", "go-ak4");
  const ask = (from, to) => call(from, "POST", "/v1/theatre/ask", { to });
  const asked = async (id) => (await call(id, "GET", `/v1/inbox/${id}`)).v.theatre;
  // you have to be in there yourself, and they have to be a friend
  assert.equal((await ask("go-ak1", "go-ak2")).status, 409);
  const a = await theatre("go-ak1");
  assert.equal((await ask("go-ak1", "go-ak3")).status, 409, "a stranger can't be asked");
  assert.equal((await ask("go-ak1", "go-ak2")).status, 200);
  assert.equal((await ask("go-ak1", "go-ak2")).status, 409, "once is enough");
  const [c] = await asked("go-ak2");
  assert.equal(c.from, "go-ak1");
  assert.equal(c.film, undefined);
  assert.deepEqual(await asked("go-ak3"), []);
  assert.deepEqual(await asked("go-ak4"), [], "it's for who was asked");
  // the film's on the ticket, unless somebody they haven't added is at it
  a.send({ k: "t", film: FILM, n: 0, seat: [1, 1] });
  await until(() => a.on().me);
  assert.equal((await asked("go-ak2"))[0].film.name, "Klaus");
  const d = await theatre("go-ak4");
  d.send({ k: "t", film: FILM, n: 0, seat: [1, 2] });
  assert.ok(await until(() => a.on().me.seats.length === 2));
  assert.equal((await asked("go-ak2"))[0].film, undefined, "told of a film with a stranger at it");
  assert.equal((await ask("go-ak1", "go-ak4")).status, 409, "they're in here already");
  // what they say comes back, once, and only from them
  assert.equal((await call("go-ak4", "POST", "/v1/theatre/answer", { id: c.id, yes: true })).v.ok, false);
  assert.equal((await call("go-ak2", "POST", "/v1/theatre/answer", { id: c.id, yes: true })).v.ok, true);
  assert.equal((await call("go-ak2", "POST", "/v1/theatre/answer", { id: c.id, yes: true })).v.ok, false);
  assert.deepEqual((({ f, yes }) => ({ f, yes }))(await until(() => a.last("answer", "go-ak2"))), { f: "go-ak2", yes: true });
  assert.deepEqual(await asked("go-ak2"), []);
  // gone home: nobody's asking any more
  await pals("go-ak1", "go-ak5");
  a.close();
  await quietly();
  const again = await theatre("go-ak1");
  assert.equal((await ask("go-ak1", "go-ak5")).status, 200);
  assert.equal((await asked("go-ak5")).length, 1);
  again.close();
  assert.ok(await until(async () => (await asked("go-ak5")).length === 0));
  d.close();
});

test("The Theatre: a film somebody's at with a person you haven't added isn't told to you", async () => {
  await pals("go-tm", "go-tl");
  await pals("go-tm", "go-tr");
  const [m, l, r] = [await theatre("go-tm"), await theatre("go-tl"), await theatre("go-tr")];
  m.send({ k: "t", film: FILM, n: 0, seat: [1, 1] });
  assert.ok(await until(() => l.on().list.length === 1 && r.on().list.length === 1));
  l.send({ k: "t", film: FILM, n: 0, seat: [1, 2] });
  assert.ok(await until(() => r.on().list.length === 0), "r still sees a film with a stranger at it");
  assert.equal((await call("go-tr", "GET", "/v1/theatre")).v.people.find((p) => p.id === "go-tm").film, undefined);
  assert.equal((await call("go-tl", "GET", "/v1/theatre")).v.people.find((p) => p.id === "go-tm").film, "Klaus");
  // …and a ticket for the same film is a showing of their own
  r.send({ k: "t", film: FILM, n: 0, seat: [1, 1] });
  const own = await until(() => r.on().me);
  assert.notEqual(own.id, m.on().me.id);
  assert.equal(own.seats.length, 1);
  const said = JSON.stringify(r.got);
  assert.ok(!said.includes("go-tl") && !said.includes("tl\""), "r heard of l");
  // the same on the couch's own list: what they're watching isn't shown while a stranger's there
  await watch("go-tm", FILM.id, "Klaus");
  assert.equal((await seen("go-tr", "go-tm"))?.watching, undefined);
  assert.equal((await seen("go-tl", "go-tm"))?.watching?.title, "Klaus");
  m.close(), l.close(), r.close();
});

test("The Theatre: only for people who are in, one line each, and nothing silly gets through", async () => {
  assert.equal((await mf.dispatchFetch("https://midnite.club/v1/theatre/ws?t=nope", { headers: { upgrade: "websocket" } })).status, 401);
  assert.equal((await mf.dispatchFetch(`https://midnite.club/v1/theatre/ws?t=${encodeURIComponent(session("go-wait", { crew: false }))}`, { headers: { upgrade: "websocket" } })).status, 403);
  await pals("go-ts1", "go-ts2");
  const a = await theatre("go-ts1");
  const b = await theatre("go-ts2");
  let shut = false;
  a.ws.addEventListener("close", () => (shut = true));
  const again = await theatre("go-ts1");
  assert.ok(await until(() => shut), "the first line should close when they come in on another computer");
  b.send({ k: "m", s: ["x", null, 1e99, {}] });
  b.send({ k: "m", s: "far" });
  b.send({ k: "t", film: { id: "tt1" } });
  b.send({ k: "go", to: "film" });
  b.send({ k: "say", t: "\u0000 " });
  b.send(null);
  b.send({ k: "v", d: "<script>", q: 1 });
  const m = await until(() => again.last("m", "go-ts2"));
  assert.ok(m.s.every((n) => typeof n === "number" && Math.abs(n) <= 1000));
  await quietly();
  assert.equal(again.last("say"), undefined);
  assert.equal(again.last("v")?.d, "");
  assert.equal(b.on().me, null);
  again.close(), b.close();
});
