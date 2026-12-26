// midnite™ couch crew server: presence + watch together (ask / answer / room).
//
// One Durable Object holds who's on the couch right now, in memory only
// (anyone who stops sending heartbeats is forgotten after two minutes).
// The lasting part, kept in its storage: favourites, the crew's reviews and
// ratings, and the activity feed (Simkl's API has none of these).
//
// Share links: /t/<type>/<id> opens the title in the app (couch://title/...).
//
// Who may use it: members of the midnite Discord server. The app sends its
// Discord access token to /v1/auth once; this checks the server list with
// Discord itself and hands back a signed session (HMAC with CREW_CODE). Every
// other call carries that session, and your id IS your Discord id, so nobody
// can act as someone else.
//
//   PUT    /v1/presence        { id, name, watching, paused, pos, duration }
//   DELETE /v1/presence/:id
//   GET    /v1/presence     -> { members: [...] }
//   GET    /logo.png           the midnite mark (Discord's small image)

import { FILLERS } from "./fillers";
import { inviteToTestFlight, shareNewestBuild, testflightReady } from "./testflight";
import { person } from "./person";
const LIVE_CARD = false;
import { WATCH_PAGE } from "./watch";
import logo from "./logo.png";
import { TERMS_HTML } from "./terms";
import { Moments } from "./moments";
import { Matches } from "./match";
import { Theatre } from "./theatre";
import { PRIVACY_HTML } from "./privacy";
import { appStorePro } from "./appstore";
import { Social, appleSubject, googleSubject, cleanName } from "./social";
import { Access } from "./access";
import { couchOf, isOver, party, roomFor, roomNow } from "./rooms";
import { LOGIN_PAGE, ADMIN_PAGE } from "./admin";
import { appleExchange, appleRevoke } from "./applesiwa";
import { Rows } from "./rows";
import { book } from "./book";
import { extras } from "./extras";
import { livePush, alertPush, appleDate, pushReady } from "./apns";
import { Game, POINTS, POOL_IDS } from "./game";
import { youtubeSource } from "./youtube";
import { DOWNLOAD_HTML } from "./download";
import { INSTALL_HTML } from "./install";
import { LANDING_HTML, INSTALL_PAGE, LANDING_FILES, MIDNITE_PAGE, LAMP_PAGE, PDFDLL_PAGE, PDFDLL_ZIP } from "./landing/landing";

export interface Env {
  CREW: DurableObjectNamespace;
  /** Sign in with Apple, for revoking on account deletion (see applesiwa.ts) */
  APPLE_TEAM_ID?: string;
  /** Sign in with Google: the iOS app's OAuth client id(s), comma-separated (public, not a secret) */
  GOOGLE_IOS_CLIENT_ID?: string;
  APPLE_SIWA_KEY_ID?: string;
  APPLE_SIWA_P8?: string;
  /** a key with Apple Push Notifications on: keeps the "playing on your PC" Live Activity current */
  APNS_KEY_ID?: string;
  /** App Store Connect API key (the one the iOS build uploads with): install-page emails go straight to TestFlight */
  ASC_KEY_ID?: string;
  ASC_ISSUER_ID?: string;
  ASC_KEY_P8?: string;
  APNS_KEY_P8?: string;
  /** TMDB: Home's rows (trending, Top 10 where you are, streaming services) */
  TMDB_KEY?: string;
  /** signing key for sessions */
  CREW_CODE: string;
  /** the Discord server couch is for */
  GUILD_ID?: string;
  /** who gets in: role ids (server-subscription roles + any you pick),
   *  comma-separated. Unset = everyone in the server. */
  ALLOWED_ROLES?: string;
  /** couch's bot, sitting in the server: reads members' roles, so nobody has
   *  to give couch an extra permission or sign in again */
  DISCORD_BOT_TOKEN?: string;
  /** ClipCafe PRO key: scene clips for billboard / preview (instead of trailers) */
  CLIPCAFE_KEY?: string;
  /** "1": clips only for the scenes game's films */
  CLIPS_POOL_ONLY?: string;
  /** "1": no clip source right now (previews off, the scenes game paused) */
  CLIPS_PAUSED?: string;
  /** optional R2 bucket: clips kept for good, so each is downloaded from
   *  ClipCafe once ever (Cloudflare's cache alone is per region and can forget) */
  CLIPS?: R2Bucket;
  /** access code for App Review's demo login (no Discord needed). Unset = off */
  REVIEW_CODE?: string;
  /** read-only GitHub token for the app's releases (updates) */
  GH_TOKEN?: string;
  /** owner/repo holding the releases */
  GH_REPO?: string;
  /** Discord client secret: only for sign-ins through the Discord app */
  DISCORD_SECRET?: string;
  /** couch's owner (the dashboard): account ids, comma-separated (else the one remembered from before) */
  OWNER_IDS?: string;
  /** Google's web client id: the sign-in page for the PC and Mac apps and the dashboard */
  GOOGLE_WEB_CLIENT_ID?: string;
  /** Sign in with Apple on the web: the Services ID */
  APPLE_SERVICES_ID?: string;
}

const DISCORD_APP = "1568062298721886290";

/** Sign-in through the Discord desktop app: its code needs the client
 *  secret to become a token, and the secret lives here, not in the app. */
async function discordToken(req: Request, env: Env, kind: "exchange" | "refresh"): Promise<Response> {
  if (!env.DISCORD_SECRET) return json({ error: "desktop sign-in isn't set up" }, 501);
  let b: any;
  try {
    b = await req.json();
  } catch {
    return json({ error: "bad json" }, 400);
  }
  const form = new URLSearchParams({ client_id: DISCORD_APP, client_secret: env.DISCORD_SECRET });
  if (kind === "exchange") {
    form.set("grant_type", "authorization_code");
    form.set("code", String(b?.code ?? ""));
    form.set("redirect_uri", String(b?.redirect_uri ?? ""));
  } else {
    form.set("grant_type", "refresh_token");
    form.set("refresh_token", String(b?.refresh_token ?? ""));
  }
  const r = await fetch("https://discord.com/api/oauth2/token", { method: "POST", body: form, headers: { "content-type": "application/x-www-form-urlencoded" } });
  return new Response(r.body, { status: r.status, headers: { "content-type": "application/json", "cache-control": "no-store" } });
}

// ------------------------------------------------------------- demo source
const DEMO: Record<string, { name: string; url: string; size: number; year: string; about: string }> = {
  tt1254207: { name: "Big Buck Bunny", year: "2008", about: "A giant rabbit takes on three bullying rodents. An open movie from the Blender Foundation.", url: "https://archive.org/download/BigBuckBunny_124/Content/big_buck_bunny_720p_surround.mp4", size: 61878609 },
  tt1727587: { name: "Sintel", year: "2010", about: "A girl searches for the baby dragon she raised. An open movie from the Blender Foundation.", url: "https://archive.org/download/Sintel/sintel-2048-surround.mp4", size: 310674005 },
};

function demoSource(url: URL): Response {
  const cors = { "access-control-allow-origin": "*", "cache-control": "public, max-age=3600" };
  const path = url.pathname.replace(/^\/demo/, "");
  if (path === "" || path === "/" || path === "/manifest.json") {
    return json(
      {
        id: "app.midnite.couch.demo",
        version: "1.0.0",
        name: "couch demo",
        description: "Open movies from the Blender Foundation (Creative Commons): Big Buck Bunny and Sintel.",
        logo: `${url.origin}/couch.png`,
        types: ["movie"],
        idPrefixes: ["tt"],
        resources: ["catalog", "stream"],
        catalogs: [{ type: "movie", id: "demo", name: "couch demo" }],
        // couch reads this: the source plays only what its catalog lists
        behaviorHints: { catalogOnly: true },
      },
      200,
      cors,
    );
  }
  if (path === "/catalog/movie/demo.json") {
    return json(
      {
        metas: Object.entries(DEMO).map(([id, d]) => ({
          id,
          type: "movie",
          name: d.name,
          poster: `https://images.metahub.space/poster/medium/${id}/img`,
          background: `https://images.metahub.space/background/medium/${id}/img`,
          logo: `https://images.metahub.space/logo/medium/${id}/img`,
          releaseInfo: d.year,
          description: d.about,
          genres: ["Animation", "Short"],
        })),
      },
      200,
      cors,
    );
  }
  const m = path.match(/^\/stream\/movie\/(tt\d+)\.json$/);
  if (m) {
    const d = DEMO[m[1]];
    return json({ streams: d ? [{ name: "couch demo\n720p", title: `${d.name} (Blender Foundation, CC BY)`, url: d.url, behaviorHints: { videoSize: d.size, filename: d.url.split("/").pop() } }] : [] }, 200, cors);
  }
  return json({ streams: [] }, 200, cors);
}

// ------------------------------------------------------------- updates
// The app asks /v1/update/<target>/<arch>/<current>; this reads the newest
// GitHub release's latest.json and answers with it when it's newer (204
// otherwise). Installers stream through /v1/update/file/<name>, so the repo
// stays private and only server members get builds.

const newer = (a: string, b: string) => {
  const pa = a.split(".").map(Number), pb = b.split(".").map(Number);
  for (let i = 0; i < 3; i++) if ((pa[i] ?? 0) !== (pb[i] ?? 0)) return (pa[i] ?? 0) > (pb[i] ?? 0);
  return false;
};

async function gh(env: Env, path: string, accept = "application/vnd.github+json") {
  return fetch(`https://api.github.com/repos/${env.GH_REPO || "xnite7/lumen"}${path}`, {
    headers: { authorization: `Bearer ${env.GH_TOKEN}`, accept, "user-agent": "midnite-couch" },
    redirect: "manual",
  });
}

/** an asset's bytes: GitHub answers with a redirect to signed storage */
async function asset(env: Env, id: number) {
  const r = await gh(env, `/releases/assets/${id}`, "application/octet-stream");
  const to = r.headers.get("location");
  return to ? fetch(to) : r;
}

async function updates(url: URL, env: Env): Promise<Response> {
  if (!env.GH_TOKEN) return new Response(null, { status: 204 });
  const rel = await gh(env, "/releases/latest");
  if (!rel.ok) return new Response(null, { status: 204 });
  const r: any = await rel.json();
  const assets: any[] = r.assets ?? [];
  const file = url.pathname.match(/^\/v1\/update\/file\/([^/]+)$/);
  if (file) {
    const a = assets.find((x) => x.name === decodeURIComponent(file[1]));
    if (!a) return json({ error: "not here" }, 404);
    const bin = await asset(env, a.id);
    return new Response(bin.body, { headers: { "content-type": "application/octet-stream", "content-length": String(a.size) } });
  }
  const m = url.pathname.match(/^\/v1\/update\/([^/]+)\/([^/]+)\/([^/]+)$/);
  if (!m) return json({ error: "not here" }, 404);
  const manifest = assets.find((x) => x.name === "latest.json");
  if (!manifest) return new Response(null, { status: 204 });
  const latest: any = await (await asset(env, manifest.id)).json();
  if (!newer(String(latest.version ?? "0"), m[3])) return new Response(null, { status: 204 });
  return json(latest);
}

// ----------------------------------------------------- the new app (beta)
// The GPUI build: prereleases tagged gpui-<n>, each with couch-gpui.zip.
// /v1/gpui/latest -> { version, size } ; /v1/gpui/file -> the zip.
async function gpui(url: URL, env: Env): Promise<Response> {
  if (!env.GH_TOKEN) return json({ error: "no builds yet" }, 404);
  const rels = await gh(env, "/releases?per_page=100");
  if (!rels.ok) return json({ error: "no builds yet" }, 404);
  const list: any[] = await rels.json();
  // GitHub lists tags as text (gpui-0.9.99 before gpui-0.9.106) and drafts
  // first: pick the highest published version that has its zip
  const ver = (t: string) => t.slice(5).split(".").map((n) => parseInt(n, 10) || 0);
  const newer = (a: number[], b: number[]) => {
    for (let i = 0; i < Math.max(a.length, b.length); i++) {
      if ((a[i] ?? 0) !== (b[i] ?? 0)) return (a[i] ?? 0) > (b[i] ?? 0);
    }
    return false;
  };
  let rel: any = null;
  for (const r of list) {
    const tag = String(r.tag_name);
    if (r.draft || !tag.startsWith("gpui-") || !r.assets?.some((a: any) => a.name === "couch-gpui.zip")) continue;
    if (!rel || newer(ver(tag), ver(String(rel.tag_name)))) rel = r;
  }
  const zip = rel?.assets?.find((a: any) => a.name === "couch-gpui.zip");
  if (!rel || !zip) return json({ error: "no builds yet" }, 404);
  if (url.pathname === "/v1/gpui/file") {
    const bin = await asset(env, zip.id);
    return new Response(bin.body, { headers: { "content-type": "application/zip", "content-length": String(zip.size) } });
  }
  return json({ version: String(rel.tag_name).slice(5), size: zip.size, notes: rel.body ?? "" });
}

/** pro: clip previews etc. crew: the midnite social side. Missing = true
 *  (sessions from the old gate: everyone there had the role). */
type LibIndex = { seq: number; ids: Record<string, number> };
type NoteKind = "friends" | "parties" | "watching" | "game" | "access";
const NOTE_KINDS: NoteKind[] = ["friends", "parties", "watching", "game"];
type Pushes = { tokens: string[]; off?: NoteKind[]; crew?: boolean };
type Who = { id: string; name: string; avatar?: string; pro?: boolean; crew?: boolean };
// short on purpose: a session is re-earned from Discord every couple of
// minutes, so someone kicked from the server is out right away
const SESSION_TTL = 120;
const enc = new TextEncoder();
const b64u = (b: ArrayBuffer | Uint8Array) => btoa(String.fromCharCode(...new Uint8Array(b))).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
// the token is UTF-8 JSON: decode its bytes as UTF-8, not as Latin-1, or "✿" turns into "â¿"
const unb64u = (s: string) => new TextDecoder().decode(Uint8Array.from(atob(s.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0)));

/** The free channels, slimmed: number, name, logo, group, what it is, how to play it,
 *  and its schedule ([start, title], from an hour ago on). Kept 20 minutes. */
async function liveChannels(ctx: ExecutionContext): Promise<Response> {
  const key = new Request("https://couch.live/v1");
  const hit = await caches.default.match(key);
  if (hit) return hit;
  let src: any;
  try {
    const r = await fetch("https://i.mjh.nz/SamsungTVPlus/.channels.json", { cf: { cacheTtl: 900 } } as RequestInit);
    if (!r.ok) return json({ channels: [] }, 502);
    src = await r.json();
  } catch {
    return json({ channels: [] }, 502);
  }
  const from = Math.floor(Date.now() / 1000) - 3600;
  const slug: string = src?.slug ?? "stvp-{id}";
  const chans: any[] = [];
  for (const [id, c] of Object.entries<any>(src?.regions?.us?.channels ?? {})) {
    if (c?.license_url) continue;
    const progs: [number, string][] = (Array.isArray(c?.programs) ? c.programs : []).filter((p: any) => Array.isArray(p) && typeof p[0] === "number");
    // keep the one on now (the last that started before an hour ago) and everything after
    const firstLater = progs.findIndex((p) => p[0] > from);
    const keep = firstLater < 0 ? progs.slice(-1) : progs.slice(Math.max(0, firstLater - 1));
    chans.push({
      id,
      n: c.chno ?? 0,
      name: String(c.name ?? id),
      logo: c.logo ?? null,
      group: c.group ?? "Other",
      about: c.description ?? "",
      url: `https://jmp2.uk/${slug.replace("{id}", id)}`,
      p: keep.slice(0, 24).map((p) => [p[0], String(p[1] ?? "")]),
    });
  }
  chans.sort((a, b) => a.n - b.n);
  const res = new Response(JSON.stringify({ at: Date.now(), channels: chans }), { headers: { "content-type": "application/json", "cache-control": "public, max-age=1200" } });
  ctx.waitUntil(caches.default.put(key, res.clone()));
  return res;
}

async function hmac(key: string, data: string) {
  const k = await crypto.subtle.importKey("raw", enc.encode(key), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  return b64u(await crypto.subtle.sign("HMAC", k, enc.encode(data)));
}

async function sign(env: Env, who: Who) {
  const body = b64u(enc.encode(JSON.stringify({ ...who, exp: Math.floor(Date.now() / 1000) + SESSION_TTL })));
  return `${body}.${await hmac(env.CREW_CODE, body)}`;
}

async function verify(env: Env, header: string | null): Promise<Who | null> {
  const t = header?.replace(/^Bearer\s+/i, "") ?? "";
  const [body, mac] = t.split(".");
  if (!body || !mac || !safeEqual(mac, await hmac(env.CREW_CODE, body))) return null;
  try {
    const v = JSON.parse(unb64u(body));
    if (typeof v.exp !== "number" || v.exp < Date.now() / 1000) return null;
    return { id: String(v.id), name: String(v.name ?? "someone"), avatar: v.avatar || undefined, pro: v.pro, crew: v.crew };
  } catch {
    return null;
  }
}

/** couch's source through couch: the key says whose, the server holds the real
 *  link, so a copied address dies the moment its key is revoked. */
const srcKeys = new Map<string, { base: string | null; at: number }>();
async function sourceProxy(env: Env, key: string, rest: string, search: string, method: string, range?: string | null): Promise<Response> {
  const cors = { "access-control-allow-origin": "*", "access-control-allow-headers": "*" };
  if (method === "OPTIONS") return new Response(null, { headers: cors });
  if (method !== "GET" && method !== "HEAD") return json({ error: "not here" }, 405, cors);
  if (rest.length > 4000 || rest.includes("..")) return json({ error: "not here" }, 404, cors);
  let k = srcKeys.get(key);
  // (asked every time, so a key taken away is dead at once; only the pieces of one
  // file, many a minute, lean on the last answer for a few seconds)
  if (!k || !range || Date.now() - k.at > 10_000) {
    const r = await env.CREW.get(env.CREW.idFromName("midnite")).fetch(new Request(`https://couch.internal/internal/source?k=${key}`));
    k = { base: r.ok ? (((await r.json()) as any).base as string) : null, at: Date.now() };
    srcKeys.set(key, k);
    if (srcKeys.size > 2000) srcKeys.delete(srcKeys.keys().next().value!);
  }
  if (!k.base) return json({ error: "no access" }, 403, cors);
  const h: Record<string, string> = { "user-agent": "couch" };
  if (range) h.range = range;
  // (a playback link usually sends the player on to the file: passed along, with couch's address in place of the real one)
  const up = await fetch(`${k.base}${rest}${search}`, { method, headers: h, redirect: "manual" }).catch(() => null);
  if (!up) return json({ error: "the source didn't answer" }, 502, cors);
  const loc = up.headers.get("location");
  if (up.status >= 300 && up.status < 400 && loc) return new Response(null, { status: up.status, headers: { ...cors, location: loc.split(k.base).join(`https://midnite.club/s/${key}`), "cache-control": "no-store" } });
  const type = up.headers.get("content-type") ?? "application/json";
  // (JSON answers: the real address never shows in them)
  if (type.includes("json")) {
    const ours = `https://midnite.club/s/${key}`;
    let t = await up.text();
    // (plain, percent-encoded inside another link, or with JSON's escaped slashes)
    for (const [a, b] of [[k.base, ours], [encodeURIComponent(k.base), encodeURIComponent(ours)], [k.base.replace(/\//g, "\\/"), ours.replace(/\//g, "\\/")]]) t = t.split(a).join(b);
    return new Response(t, { status: up.status, headers: { ...cors, "content-type": type, "cache-control": "no-store" } });
  }
  const out = new Headers({ ...cors, "content-type": type, "cache-control": "no-store" });
  for (const x of ["content-length", "content-range", "accept-ranges", "content-disposition"]) {
    const v = up.headers.get(x);
    if (v) out.set(x, v);
  }
  return new Response(up.body, { status: up.status, headers: out });
}

/** Discord says who you are and which servers you're in. */
async function auth(req: Request, env: Env): Promise<Response> {
  let b: any;
  try {
    b = await req.json();
  } catch {
    return json({ error: "bad json" }, 400);
  }
  // a couch account: Sign in with Apple the first time (Apple's identity
  // token), couch's own token after that. Pro comes from a purchase sent along.
  if (typeof b?.apple === "string" || typeof b?.google === "string" || typeof b?.account === "string") {
    const stub = env.CREW.get(env.CREW.idFromName("midnite"));
    let body: any;
    if (typeof b.apple === "string") {
      const sub = await appleSubject(b.apple, ["com.midnite.couch", ...(env.APPLE_SERVICES_ID ? [env.APPLE_SERVICES_ID] : [])]);
      if (!sub) return json({ error: "Apple didn't recognise that sign-in" }, 401);
      // (kept so the sign-in can be revoked if the account is deleted)
      // (Apple's one-time code; older builds send it as "code")
      const once = typeof b.apple_code === "string" ? b.apple_code : typeof b.code === "string" ? b.code : "";
      const refresh = once && once.length < 2000 ? await appleExchange(env, once) : null;
      body = { op: "apple", sub, name: cleanName(b.name), refresh };
    } else if (typeof b.google === "string") {
      const ids = [env.GOOGLE_IOS_CLIENT_ID ?? "", env.GOOGLE_WEB_CLIENT_ID ?? ""].join(",").split(",").map((s) => s.trim()).filter(Boolean);
      const g = await googleSubject(b.google, ids);
      if (!g) return json({ error: "Google didn't recognise that sign-in" }, 401);
      body = { op: "google", sub: g.sub, name: cleanName(g.name) };
    } else {
      body = { op: "token", token: b.account };
    }
    const r = await stub.fetch(new Request("https://couch.internal/internal/account", { method: "POST", body: JSON.stringify(body) }));
    if (!r.ok) return json({ error: "sign in again", gone: true }, 401);
    const a: any = await r.json();
    // (in or not is the owner's say on the dashboard; Pro is theirs to give, or bought)
    const access: string = a.access ?? "none";
    const inn = access === "ok";
    const pro = inn && (a.pro === true || (typeof b.appstore === "string" ? !!(await appStorePro(b.appstore)) : false));
    const who: Who = { id: a.id, name: a.name, avatar: a.avatar, pro, crew: inn };
    return json({ session: await sign(env, who), exp: Math.floor(Date.now() / 1000) + SESSION_TTL, id: who.id, name: who.name, handle: a.handle, avatar: a.avatar, pro, crew: inn, access, owner: a.owner === true, account: a.token });
  }
  // App Review's demo login: an access code instead of Discord
  if (typeof b?.code === "string") {
    const want = env.REVIEW_CODE ?? "";
    const got = b.code.trim();
    const enc = new TextEncoder();
    const [x, y] = await Promise.all([crypto.subtle.digest("SHA-256", enc.encode(got)), crypto.subtle.digest("SHA-256", enc.encode(want))]);
    const same = new Uint8Array(x).every((v, i) => v === new Uint8Array(y)[i]);
    if (!want || !same) return json({ error: "that code didn't work" }, 403);
    const who: Who = { id: "app-review", name: "App Review", pro: true, crew: true };
    return json({ access: "ok", pro: true, crew: true, session: await sign(env, who), exp: Math.floor(Date.now() / 1000) + SESSION_TTL, id: who.id, name: who.name });
  }
  // no account: a guest session for this device (plays the scenes game;
  // not on the leaderboards, no Pro, no crew)
  if (typeof b?.guest === "string" && /^[A-Za-z0-9]{12,40}$/.test(b.guest)) {
    const who: Who = { id: `g-${b.guest}`, name: "guest", pro: false, crew: false };
    return json({ session: await sign(env, who), exp: Math.floor(Date.now() / 1000) + SESSION_TTL, id: who.id, pro: false, crew: false });
  }
  // couch Pro bought in the App Store: Apple's signed transaction
  if (typeof b?.appstore === "string") {
    const t = await appStorePro(b.appstore);
    if (!t) return json({ error: "couldn't check that purchase" }, 403);
    const who: Who = { id: `as-${t}`, name: "couch pro", pro: true, crew: false };
    return json({ session: await sign(env, who), exp: Math.floor(Date.now() / 1000) + SESSION_TTL, id: who.id, pro: true, crew: false });
  }
  const token = typeof b?.token === "string" ? b.token : "";
  if (!token) return json({ error: "no token" }, 400);
  // the App Store app: anyone can sign in; the server role decides the tier
  // instead of locking the door
  const open = b?.open === true;
  const h = { authorization: `Bearer ${token}` };
  const me = await fetch("https://discord.com/api/users/@me", { headers: h });
  if (me.status === 429 || me.status >= 500) return json({ error: "discord is busy, try again" }, 503);
  if (!me.ok) return json({ error: "discord didn't recognise that sign-in" }, 401);
  const u: any = await me.json();
  // (no server or role checks any more: who's in is the dashboard's say)
  return welcome(true);

  // signed in, with or without the role (open mode only for the latter)
  async function welcome(_role: boolean) {
    const who: Who = {
      id: String(u.id),
      name: String(u.global_name || u.username || "someone").slice(0, 40),
      avatar: u.avatar ? `https://cdn.discordapp.com/avatars/${u.id}/${u.avatar}.png?size=128` : undefined,
    };
    // (older apps still sign in with Discord: who's in is the dashboard's say, as for everyone)
    const ar = await env.CREW.get(env.CREW.idFromName("midnite")).fetch(new Request("https://couch.internal/internal/access", { method: "POST", body: JSON.stringify({ id: who.id, name: who.name, avatar: who.avatar }) }));
    const g: any = ar.ok ? await ar.json() : { status: "none", pro: false };
    const inn = g.status === "ok";
    who.pro = inn && g.pro === true;
    who.crew = inn;
    return json({ session: await sign(env, who), exp: Math.floor(Date.now() / 1000) + SESSION_TTL, id: who.id, name: who.name, avatar: who.avatar, pro: who.pro, crew: inn, coucher: inn, access: g.status });
  }
}

/** someone's id: a number (from Discord), or "ap-…" / "go-…" (Apple, Google) */
const PERSON = /^[A-Za-z0-9-]{3,40}$/;
const STALE_MS = 120_000;
const MAX_MEMBERS = 64;

type Member = {
  id: string;
  name: string;
  avatar?: string;
  watching: Record<string, unknown> | null;
  paused: boolean;
  pos: number;
  duration: number;
  at: number;
};

/** "can I join your couch?" */
type Ask = { id: string; from: string; fromName: string; fromAvatar?: string; /** the host who's asked */ to: string; /** whose card they pressed Join on, when that's a guest on this host's couch */ via?: string; at: number; status: "pending" | "accepted" | "declined" | "ended"; metaId?: string; title?: string };
/** a host's playback, followed by the guests they let in */
type Room = { host: string; metaId: string; type: string; videoId: string; title?: string; sk?: string; pos: number; paused: boolean; at: number; guests: string[]; reacts?: React[]; shared?: boolean; cmds?: Cmd[]; stalled?: boolean; wsAt?: number; remote?: string[]; buf?: Record<string, number>; /** each guest's own report of how far off the host they are (ms, + = behind) */ drift?: Record<string, { ms: number; at: number }>; du?: number; /** the host's own subtitle file, for this episode */ subs?: { n: number; v: string; name: string; text: string }; /** when each guest was last heard from */ seen?: Record<string, number>; /** a guest who came through another guest: whose id their app knows this couch by */ via?: Record<string, string>; /** friends watching in a browser: the link's code and the stream they play */ web?: { code: string; hls: string; v: string; title?: string; poster?: string; bg?: string } };
/** a guest steering the host's player (only when the host shares control) */
type Cmd = { from: string; name: string; action: "pause" | "play" | "seek"; pos?: number; at: number };
type React = { n: number; who: string; name: string; avatar?: string; emoji: string; text?: string; at: number };
/** one line of the crew's activity: a review, a rating, or "finished X" */
type Act = { id: string; who: string; name: string; avatar?: string; kind: "review" | "rating" | "finished" | "game"; /** a game: what they scored, at what, and whether the crown came with it */ score?: number; mode?: string; crown?: "stole" | "took" | "kept"; title: { id: string; type: string; name: string; poster?: string; background?: string; logo?: string }; rating?: number; text?: string; at: number };
/** a game worth telling the couch about: a new best in Endless, or a perfect Daily 5 */
const gameNews = (a: Act) => a.kind === "game" && (a.mode === "endless" || (a.score ?? 0) >= 5 * POINTS[0]);
type Fav = { id: string; type: string; name: string; poster?: string; at: number };
/** one title on someone's profile */
type PItem = { id: string; type: string; name: string; poster?: string; background?: string; logo?: string; rating?: number; at?: number; eps?: [number, number]; /** where they are: "S2 · E5" */ spot?: string; /** how much of a film is watched, 0-100 */ pct?: number };
/** what someone's couch publishes about them (from their Simkl, or their couch library) */
type Follow = { kind: "person" | "studio"; id: number; name: string; img?: string };
type Taste = { ids: string[]; ratings: Record<string, number>; loved: PItem[] };
type Profile = { watching: PItem[]; recent: PItem[]; plan: PItem[]; /** My List (shown to others only when they switched that on) */ list?: PItem[]; /** the genre they watch most */ fan?: string; follows?: Follow[]; taste?: Taste; stats: Record<string, number>; source: "simkl" | "couch"; at: number };
/** the bits of their page they pick themselves */
/** a get-together that happened: what was watched, and who was there */
type Past = { id: string; at: number; host: string; title: { id: string; type: string; name: string; poster?: string; background?: string; logo?: string }; people: { id: string; name: string; avatar?: string }[] };
type Style = { accent?: string; glow?: boolean; /** My List on their page for others to see */ list?: boolean; /** what tops their page: their Discord banner, or the art of their top-rated title */ banner?: "discord" | "top" };
/** a watch party: a title, a time, who's invited and who's coming */
type Party = {
  id: string;
  host: string;
  hostName: string;
  hostAvatar?: string;
  title: { id: string; type: string; name: string; poster?: string; background?: string; logo?: string; year?: string; runtime?: string };
  videoId?: string;
  at: number;
  note?: string;
  invited: string[] | "all";
  rsvp: Record<string, { yes: boolean; name: string; avatar?: string }>;
  created: number;
};
type Person = { id: string; name: string; avatar?: string; accent?: string; at: number };
const FEED_MAX = 150;
const REACTIONS = ["😂", "😭", "😱", "🔥", "❤️", "👀", "💀", "🍿", "👏", "🤯"];
/** one emoji (people pick their own): a short run of emoji characters, nothing else */
const isEmoji = (e: unknown): e is string =>
  typeof e === "string" && e.length > 0 && e.length <= 16 && /^(?:\p{Extended_Pictographic}|\p{Emoji_Component}|\u200D|\uFE0F|\p{Regional_Indicator})+$/u.test(e) && /\p{Extended_Pictographic}|\p{Regional_Indicator}/u.test(e);
const ASK_TTL = 120_000;

const json = (v: unknown, status = 200, headers: Record<string, string> = {}) =>
  new Response(JSON.stringify(v), { status, headers: { "content-type": "application/json", "cache-control": "no-store", ...headers } });

function safeEqual(a: string, b: string) {
  if (!a || !b || a.length !== b.length) return false;
  let d = 0;
  for (let i = 0; i < a.length; i++) d |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return d === 0;
}

const str = (v: unknown, max: number) => (typeof v === "string" ? v.slice(0, max) : undefined);
const num = (v: unknown) => (typeof v === "number" && isFinite(v) ? v : 0);

let INVITE: { url: string; at: number } | null = null;
/** A permanent invite to the crew's server, made once by the bot and reused. */
async function serverInvite(env: Env): Promise<Response> {
  if (INVITE && Date.now() - INVITE.at < 6 * 3600_000) return json({ url: INVITE.url });
  if (!env.GUILD_ID || !env.DISCORD_BOT_TOKEN) return json({ url: null });
  const h = { authorization: `Bot ${env.DISCORD_BOT_TOKEN}`, "content-type": "application/json" };
  try {
    const g: any = await (await fetch(`https://discord.com/api/guilds/${env.GUILD_ID}`, { headers: h })).json();
    let ch: string | undefined = g?.rules_channel_id || g?.system_channel_id;
    if (!ch) {
      const list: any = await (await fetch(`https://discord.com/api/guilds/${env.GUILD_ID}/channels`, { headers: h })).json();
      ch = (Array.isArray(list) ? list : []).filter((c: any) => c?.type === 0).sort((a: any, b: any) => (a.position ?? 0) - (b.position ?? 0))[0]?.id;
    }
    if (!ch) return json({ url: null });
    // unique:false hands back the same permanent invite every time
    const r = await fetch(`https://discord.com/api/channels/${ch}/invites`, { method: "POST", headers: h, body: JSON.stringify({ max_age: 0, max_uses: 0, unique: false }) });
    const inv: any = await r.json();
    if (!r.ok || !inv?.code) return json({ url: null, error: inv?.message ?? "the bot can't make invites" });
    INVITE = { url: `https://discord.gg/${inv.code}`, at: Date.now() };
    return json({ url: INVITE.url });
  } catch {
    return json({ url: null });
  }
}

export default {
  // hourly: the newest TestFlight build goes out to the testers' group
  async scheduled(_ev: ScheduledEvent, env: Env, ctx: ExecutionContext) {
    if (testflightReady(env)) ctx.waitUntil(shareNewestBuild(env));
    ctx.waitUntil(warmGameClips(env, ctx).catch(() => {}));
  },
  async fetch(req: Request, env: Env, ctx: ExecutionContext): Promise<Response> {
    const url = new URL(req.url);
    // the couch mark: the favicon and every logo on the site. /logo.png is the old name
    // (and Discord's small image); /couch.png is the one the pages use, so browsers
    // that cached an older mark under /logo.png still get the right one.
    if (url.pathname === "/couch.png" || url.pathname === "/logo.png" || url.pathname === "/favicon.ico" || url.pathname === "/apple-touch-icon.png") {
      return new Response(logo, { headers: { "content-type": "image/png", "cache-control": "public, max-age=3600" } });
    }
    if (url.pathname === "/" || url.pathname === "/club") {
      return new Response(MIDNITE_PAGE, { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "public, max-age=600" } });
    }
    // lamp, the music app: not out yet
    if (url.pathname === "/lamp") {
      return new Response(LAMP_PAGE, { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "public, max-age=600" } });
    }
    // the PDF previewer, for review: unlisted, and never a stale copy (the page shows the zip's hash)
    if (url.pathname === "/pdfdll" || url.pathname === "/pdfdll/") {
      return new Response(PDFDLL_PAGE, { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "no-cache", "x-robots-tag": "noindex" } });
    }
    if (url.pathname === "/pdfdll/SimplePdfPreview.zip") {
      return new Response(PDFDLL_ZIP, { headers: { "content-type": "application/zip", "content-disposition": 'attachment; filename="SimplePdfPreview.zip"', "cache-control": "no-cache", "x-content-type-options": "nosniff", "x-robots-tag": "noindex" } });
    }
    if (url.pathname === "/download" || url.pathname === "/couch") {
      return new Response(LANDING_HTML, { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "public, max-age=600" } });
    }
    const lf = url.pathname.match(/^\/l\/([\w.-]+)$/);
    if (lf && LANDING_FILES[lf[1]]) {
      const [data, type] = LANDING_FILES[lf[1]];
      return new Response(data, { headers: { "content-type": type, "cache-control": "public, max-age=604800, immutable" } });
    }
    if (url.pathname === "/old") {
      return new Response(DOWNLOAD_HTML, { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "public, max-age=600" } });
    }
    if (url.pathname === "/install" || url.pathname === "/help" || url.pathname === "/ios") {
      return new Response(INSTALL_PAGE, { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "public, max-age=600" } });
    }
    if (url.pathname === "/join") return joinPage(url);
    if (/^\/w\/[A-Za-z0-9-]{3,40}$/.test(url.pathname)) return togetherPage(url);
    if (/^\/watch\/(movie|series)\/tt\d{3,12}(\/\d{1,4}\/\d{1,5})?$/.test(url.pathname)) return watchPage(url);
    // a demo source for the App Store app: open movies anyone may stream
    // (Blender Foundation, Creative Commons). Shows how "Add a source" works.
    // full episodes / films that are on YouTube, as a source for couch
    if (url.pathname === "/yt" || url.pathname.startsWith("/yt/")) return youtubeSource(url, ctx);
    if (url.pathname.startsWith("/demo")) return demoSource(url);
    // a tappable way to hand someone a source (chat apps don't link couch://).
    // The source's address rides after the # so it never reaches this server.
    if (url.pathname === "/add") return new Response(ADD_PAGE, { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "public, max-age=3600", "referrer-policy": "no-referrer" } });
    if (url.pathname === "/privacy") {
      return new Response(PRIVACY_HTML, { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "public, max-age=600" } });
    }
    if (url.pathname === "/terms" || url.pathname === "/tos") {
      return new Response(TERMS_HTML, { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "public, max-age=600" } });
    }
    // a short link to a source someone posted (the Discord button): on to the "add a source" page, the source in the part of the address that stays in the browser
    const sl = url.pathname.match(/^\/add\/([a-z0-9]{6,16})$/);
    if (sl) {
      const r = await env.CREW.get(env.CREW.idFromName("midnite")).fetch(new Request(`https://couch.internal/internal/src?id=${sl[1]}`));
      const v: any = r.ok ? await r.json() : null;
      if (!v?.link) return new Response("that link isn't there any more", { status: 404 });
      return new Response(null, { status: 302, headers: { location: `/add#${encodeURIComponent(v.link)}`, "cache-control": "no-store", "referrer-policy": "no-referrer" } });
    }
    // a public list's page (and its data, for the app)
    const pl = url.pathname.match(/^\/list\/([A-Za-z0-9-]{8,40})(\.json)?$/);
    if (pl) {
      const r = await env.CREW.get(env.CREW.idFromName("midnite")).fetch(new Request(`https://couch.internal/internal/list?id=${pl[1]}`));
      const l: any = r.ok ? await r.json() : null;
      if (l) { delete l.join; delete l.editors; }
      if (pl[2]) return l ? json({ list: l }, 200, { "cache-control": "public, max-age=60" }) : json({ error: "that list isn't public (any more)" }, 404);
      return listPage(pl[1], l ? { name: l.name, ownerName: l.ownerName, items: l.items } : null, url.searchParams.get("join"));
    }
    const share = url.pathname.match(/^\/t\/(movie|series)\/([A-Za-z0-9:._-]{1,100})$/);
    if (share) return titlePage(share[1], share[2], url.searchParams.get("n") ?? "", Number(url.searchParams.get("at")) || 0);
    // which Google sign-in the iPhone app uses (public: the app asks before it opens Google)
    // the sign-in page for the PC and Mac apps (and the dashboard's)
    if (url.pathname === "/login" || url.pathname === "/admin") {
      const page = (url.pathname === "/admin" ? ADMIN_PAGE : LOGIN_PAGE).replace("%GOOGLE%", env.GOOGLE_WEB_CLIENT_ID ?? "").replace("%APPLE%", env.APPLE_SERVICES_ID ?? "");
      return new Response(page, { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "no-store",
        // (Google checks which site its button is on, from the referrer: with none it refuses. Only "midnite.club" is sent, never the code in the address)
        "referrer-policy": "strict-origin-when-cross-origin", "x-frame-options": "DENY" } });
    }
    // Apple's web sign-in posts its answer back here (form_post): handed to the page, which finishes the sign-in
    if (url.pathname === "/login/apple" && req.method === "POST") {
      const f = await req.formData().catch(() => null);
      const tok = String(f?.get("id_token") ?? "");
      const st = String(f?.get("state") ?? "");
      const name = (() => { try { const u = JSON.parse(String(f?.get("user") ?? "{}")); return [u?.name?.firstName, u?.name?.lastName].filter(Boolean).join(" "); } catch { return ""; } })();
      const back = st.startsWith("admin") ? "/admin" : "/login";
      const q = new URLSearchParams({ n: st.replace(/^admin:?/, "") });
      return new Response(null, { status: 303, headers: { location: `${back}?${q}#apple=${encodeURIComponent(tok)}&name=${encodeURIComponent(name)}`, "cache-control": "no-store" } });
    }
    // couch's source, through couch: each person's own key; a revoked key gets nothing
    const sp = url.pathname.match(/^\/s\/([0-9a-f]{32})(\/.*)$/);
    if (sp) return sourceProxy(env, sp[1], sp[2], url.search, req.method, req.headers.get("range"));
    if (url.pathname === "/v1/google-client") return json({ id: (env.GOOGLE_IOS_CLIENT_ID ?? "").split(",")[0].trim() || null });
    // (these two live outside /v1/, so they come before the /v1/ gate)
    // a scene clip as video (the <video> can't send headers: session in the URL)
    const clipFile = url.pathname.match(/^\/clip\/(tt\d{5,10})$/);
    if (clipFile) {
      const w = await verify(env, `Bearer ${url.searchParams.get("t") ?? ""}`);
      if (!w) return new Response("sign in again", { status: 401 });
      if (w.pro === false) return new Response("couch pro", { status: 402 });
      return clipStream(env, clipFile[1], req, ctx, url.searchParams.get("title"), url.searchParams.get("year"));
    }
    // a game round's scene: asked for by game and round, so the address
    // doesn't say which film it is
    const gameClip = url.pathname.match(/^\/game\/clip\/([a-f0-9]{20})\/(\d{1,3})$/);
    if (gameClip) {
      const w = await verify(env, `Bearer ${url.searchParams.get("t") ?? ""}`);
      if (!w) return new Response("sign in again", { status: 401 });
      const stub = env.CREW.get(env.CREW.idFromName("midnite"));
      const r = await stub.fetch(new Request(`https://couch.internal/internal/game-clip?g=${gameClip[1]}&n=${gameClip[2]}&u=${encodeURIComponent(w.id)}`));
      if (!r.ok) return new Response("that game is over", { status: 404 });
      const { id, v } = (await r.json()) as { id: string; v?: number };
      const out = await clipStream(env, id, req, ctx, null, null, v ?? 0);
      const h = new Headers(out.headers);
      h.set("cache-control", "private, no-store"); // the address is per game
      return new Response(out.body, { status: out.status, headers: h });
    }
    const clipCheck = url.pathname.match(/^\/clip-status\/(tt\d{5,10})$/);
    // (open to anyone and it costs a request: one answer an hour per title)
    if (clipCheck) {
      const k = new Request(`https://couch.clips/status/${clipCheck[1]}`);
      const had = await caches.default.match(k);
      if (had) return had;
      const st = await clipStatus(env, clipCheck[1], false, req);
      const keep = new Response(await st.text(), { headers: { "content-type": "application/json", "cache-control": "public, max-age=3600" } });
      ctx.waitUntil(caches.default.put(k, keep.clone()));
      return keep;
    }
    // Discord pictures: a title's animated "on the big screen" card, made by
    // couch and kept here so Discord can show it (public, like the logo)
    const artFile = url.pathname.match(/^\/art\/([A-Za-z0-9_.-]{1,80})\.gif$/);
    if (artFile) {
      // kept in the Durable Object (the Cache API does nothing on workers.dev)
      const fwd = new Request(req);
      fwd.headers.delete("x-who");
      return env.CREW.get(env.CREW.idFromName("midnite")).fetch(fwd);
    }
    // which country the app is in (for "Top 10 in UAE"); just the 2-letter code
    // the server invite (permanent, made by couch's bot): for people who
    // aren't in the server yet, so it's public
    if (url.pathname === "/v1/invite") return serverInvite(env);
    // the install page: an iPhone's Apple ID email, kept so they can be added to TestFlight (public: no account yet)
    if (url.pathname === "/v1/ios-access" && req.method === "POST") {
      const b: any = await req.json().catch(() => ({}));
      const email = typeof b.email === "string" ? b.email.trim().toLowerCase() : "";
      if (email.length > 254 || !/^[^\s@]{1,64}@[^\s@]{1,190}\.[^\s@]{2,}$/.test(email)) return json({ error: "that email doesn't look right" }, 400);
      const r = await env.CREW.get(env.CREW.idFromName("midnite")).fetch(new Request("https://couch.internal/internal/ios-access", { method: "POST", body: JSON.stringify({ email, ip: req.headers.get("cf-connecting-ip") ?? "" }) }));
      return json(await r.json().catch(() => ({})), r.status);
    }
    // what's switched on (the apps hide what isn't)
    if (url.pathname === "/config") return json({ scenes: !env.CLIPS_PAUSED, clips: !env.CLIPS_PAUSED, signin: { google: !!env.GOOGLE_WEB_CLIENT_ID, apple: !!env.APPLE_SERVICES_ID } }, 200, { "cache-control": "public, max-age=300" });
    // Home's rows for where the asker is (public, the same for everyone in a country)
    if (url.pathname === "/rows") {
      const cc = url.searchParams.get("country") || String((req as any).cf?.country ?? "US");
      const r = await env.CREW.get(env.CREW.idFromName("midnite")).fetch(new Request(`https://couch.internal/internal/rows?cc=${encodeURIComponent(cc)}`));
      const v: any = await r.json().catch(() => ({ rows: [] }));
      // (kept by the edge only once it's whole)
      return json(v, 200, { "cache-control": v.filling ? "no-store" : "public, max-age=1800" });
    }
    // Arabic collections (public, the same for everyone)
    if (url.pathname === "/arabic") {
      const r = await env.CREW.get(env.CREW.idFromName("midnite")).fetch(new Request("https://couch.internal/internal/arabic"));
      const v: any = await r.json().catch(() => ({ collections: [] }));
      return json(v, 200, { "cache-control": v.filling ? "no-store" : "public, max-age=3600" });
    }
    // an actor's or creator's page: who they are and what they're in (public)
    if (url.pathname === "/person") return person(env.TMDB_KEY, url.searchParams.get("name") ?? "", ctx);
    // a title's one-liner and mood, for its page (public)
    // the novel a title comes from, if it does (public)
    if (url.pathname === "/book") {
      const id = url.searchParams.get("id") ?? "";
      if (!/^tt\d{5,10}$/.test(id)) return json({ book: null }, 400);
      const r = await env.CREW.get(env.CREW.idFromName("midnite")).fetch(new Request(`https://couch.internal/internal/book?id=${id}`));
      const v: any = await r.json().catch(() => ({ book: null }));
      return json({ book: v?.book ?? null }, 200, { "cache-control": `public, max-age=${v?.book ? 86400 : 1800}` });
    }
    if (url.pathname === "/extras") {
      const id = url.searchParams.get("id") ?? "";
      if (!/^tt\d{5,10}$/.test(id)) return json({ mood: [] });
      const r = await env.CREW.get(env.CREW.idFromName("midnite")).fetch(new Request(`https://couch.internal/internal/extras?id=${id}&type=${url.searchParams.get("type") === "series" ? "series" : "movie"}`));
      const v: any = await r.json().catch(() => ({ mood: [] }));
      return json({ tagline: v.tagline, age: v.age, reasons: v.reasons, backdrop: v.backdrop, tall: v.tall, stay: v.stay, service: v.service, mood: v.mood ?? [], collection: v.collection }, 200, { "cache-control": v.at ? "public, max-age=86400" : "no-store" });
    }
    // which episodes of a long-running anime aren't from the manga (and which only partly are)
    if (url.pathname === "/fillers") {
      const f = FILLERS[url.searchParams.get("id") ?? ""];
      return json({ filler: f?.f ?? "", part: f?.m ?? "" }, 200, { "cache-control": "public, max-age=86400" });
    }
    if (url.pathname === "/geo") return json({ country: String((req as any).cf?.country ?? "").toLowerCase() });
    // a friend's browser link (outside /v1/, so before the gate)
    // profile pictures people chose themselves (public, like Discord's)
    const pfpM = url.pathname.match(/^\/p\/([A-Za-z0-9_-]{1,64})\/([a-z0-9]{4,16})$/);
    if (pfpM && req.method === "GET") {
      const o = await env.CLIPS?.get(`pfp/${pfpM[1]}/${pfpM[2]}`);
      if (!o) return new Response("not here", { status: 404 });
      return new Response(o.body, { headers: { "content-type": o.httpMetadata?.contentType ?? "image/jpeg", "cache-control": "public, max-age=31536000, immutable" } });
    }
    const wPage = url.pathname.match(/^\/w\/([a-z0-9]{6,16})$/);
    if (wPage) return new Response(WATCH_PAGE, { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "no-store" } });
    if (!url.pathname.startsWith("/v1/")) return json({ error: "not here" }, 404);
    if (req.method === "POST" && url.pathname === "/v1/auth") return auth(req, env);
    // the web sign-in (PC, Mac, the dashboard): Apple's or Google's answer → a couch account.
    // With "n" (the app's waiting code), the app picks the account up from /v1/weblogin/poll.
    if (req.method === "POST" && url.pathname === "/v1/weblogin") {
      const b: any = await req.json().catch(() => ({}));
      const n = typeof b.n === "string" && /^[0-9a-f]{32}$/.test(b.n) ? b.n : "";
      const r = await auth(new Request(req.url, { method: "POST", body: JSON.stringify({ apple: b.apple, google: b.google, name: b.name }) }), env);
      if (!r.ok) return r;
      const a: any = await r.json();
      if (n) await env.CREW.get(env.CREW.idFromName("midnite")).fetch(new Request("https://couch.internal/internal/weblogin", { method: "PUT", body: JSON.stringify({ n, account: a.account }) }));
      return json(n ? { ok: true, name: a.name } : a);
    }
    if (req.method === "GET" && url.pathname === "/v1/weblogin/poll") {
      const n = url.searchParams.get("n") ?? "";
      if (!/^[0-9a-f]{32}$/.test(n)) return json({ error: "bad code" }, 400);
      const r = await env.CREW.get(env.CREW.idFromName("midnite")).fetch(new Request(`https://couch.internal/internal/weblogin?n=${n}`));
      return json(await r.json().catch(() => ({})), r.status, { "cache-control": "no-store" });
    }
    if (req.method === "POST" && url.pathname === "/v1/discord/exchange") return discordToken(req, env, "exchange");
    if (req.method === "POST" && url.pathname === "/v1/discord/refresh") return discordToken(req, env, "refresh");
    // a friend's browser link: the page, what it plays, and its live line (no account needed)
    const wApi = url.pathname.match(/^\/v1\/w\/([a-z0-9]{6,16})(\/ws)?$/);
    // the stream, relayed (for browsers its own server won't serve): only from where the host's stream lives
    const wProxy = url.pathname.match(/^\/v1\/w\/([a-z0-9]{6,16})\/p$/);
    if (wProxy) {
      const info: any = await env.CREW.get(env.CREW.idFromName("midnite")).fetch(new Request(`https://couch.internal/internal/w/${wProxy[1]}`)).then((r) => (r.ok ? r.json() : null)).catch(() => null);
      const want = url.searchParams.get("u") ?? "";
      let up: URL;
      try {
        up = new URL(want);
      } catch {
        return new Response("bad", { status: 400 });
      }
      if (!info?.hls || new URL(info.hls).hostname !== up.hostname || up.protocol !== "https:") return new Response("not this stream", { status: 403 });
      const r = await fetch(up.toString(), { headers: req.headers.get("range") ? { range: req.headers.get("range")! } : {} });
      const h = new Headers(r.headers);
      h.set("access-control-allow-origin", "*");
      const ct = h.get("content-type") ?? "";
      if (ct.includes("mpegurl") || up.pathname.endsWith(".m3u8")) {
        // every address in the playlist goes through here too
        const text = await r.text();
        const out = text.split("\n").map((line) => {
          const t = line.trim();
          const fix = (u: string) => `/v1/w/${wProxy[1]}/p?u=${encodeURIComponent(new URL(u, up).toString())}`;
          if (t && !t.startsWith("#")) return fix(t);
          return line.replace(/URI="([^"]+)"/g, (_m, u) => `URI="${fix(u)}"`);
        }).join("\n");
        h.delete("content-length");
        return new Response(out, { status: r.status, headers: h });
      }
      return new Response(r.body, { status: r.status, headers: h });
    }
    if (wApi) {
      const inner = new Request(`https://couch.internal/internal/w/${wApi[1]}${wApi[2] ?? ""}${url.search}`, { headers: req.headers });
      inner.headers.delete("x-who");
      return env.CREW.get(env.CREW.idFromName("midnite")).fetch(inner);
    }
    // watch together's live line: a WebSocket can't send headers, so the
    // session rides in the URL (like the clip video)
    const isWs = /^\/v1\/(room\/[A-Za-z0-9_-]{1,40}|theatre)\/ws$/.test(url.pathname) && req.headers.get("upgrade") === "websocket";
    const who = await verify(env, isWs ? `Bearer ${url.searchParams.get("t") ?? ""}` : req.headers.get("authorization"));
    if (!who) return json({ error: "sign in again" }, 401);
    // Live TV: free ad-supported channels (Samsung TV Plus), with what's on
    if (req.method === "GET" && url.pathname === "/v1/live") return liveChannels(ctx);
    const clipAsk = url.pathname.match(/^\/v1\/clip\/(tt\d{5,10})$/);
    // the words spoken in a title's scene, with when each is said (for subtitles on a preview)
    const clipSubsAsk = url.pathname.match(/^\/v1\/clip-subs\/(tt\d{5,10})$/);
    if (clipSubsAsk) {
      if (who.pro === false) return json({ lines: [] }, 402);
      return clipSubs(env, clipSubsAsk[1]);
    }
    if (clipAsk) {
      if (who.pro === false) return json({ clip: false, pro: true }, 402);
      // already fetched once: it plays from the cache, no request needed
      if (CLIP_NOT.has(clipAsk[1])) return json({ clip: false });
      if (handPick(clipAsk[1])) return json({ clip: true });
      // kept already (the cache, or the bucket where every fetched clip stays): yes, straight away
      const kept = !!(await caches.default.match(new Request(`https://couch.clips/file3/${clipAsk[1]}.mp4`))) || !!(await env.CLIPS?.head(`${clipAsk[1]}.mp4`));
      if (kept) return json({ clip: true });
      // out of ClipCafe requests today: what's kept plays, nothing new (the app shows the artwork)
      if (await clipsOut()) return json({ clip: kept, out: true });
      const pick = await clipPick(env, clipAsk[1], url.searchParams.get("title"), url.searchParams.get("year"));
      // (null = this title has no fitting scene, whatever was kept before)
      return json({ clip: pick === undefined ? kept : !!pick });
    }
    if (url.pathname.startsWith("/v1/update/")) return updates(url, env);
    if (url.pathname === "/v1/gpui/latest" || url.pathname === "/v1/gpui/file") return gpui(url, env);
    // your own devices work for anyone signed in; the crew (presence, rooms,
    // reviews…) is for the server's couchers
    // (anyone signed in can fill in their own page for friends to see; reading others' stays the crew's)
    const ownPage = req.method === "PUT" && /^\/v1\/profile(\/(list|style))?$/.test(url.pathname);
    if (who.crew === false && !ownPage && !url.pathname.startsWith("/v1/me/") && !url.pathname.startsWith("/v1/game/") && !url.pathname.startsWith("/v1/admin/")) return json({ error: "waiting for access", crew: false, access: false }, 403);
    // the Durable Object trusts this header; set it here, never from the client
    const fwd = new Request(req);
    // (a header can only carry Latin-1: escaped, or "✿" arrives as "â¿")
    fwd.headers.set("x-who", encodeURIComponent(JSON.stringify(who)));
    const stub = env.CREW.get(env.CREW.idFromName("midnite"));
    return stub.fetch(fwd);
  },
};

// ------------------------------------------------------------ clips
// The most watched ClipCafe scene for a title that runs at least 20 s (else
// 15, else 10): what the billboard and previews play instead of a trailer.
// The pick and the video are kept in Cloudflare's cache, so each clip costs
// one ClipCafe download however many people watch it.

type Clip = { slug: string; download: string; duration: number; hand?: boolean } | null;
const CLIP_DAYS = 30;

// ClipCafe: needs the CLIPCAFE_KEY secret. Previews play the most-viewed
// clip, 20s+ then 15s+ then 10s+. A search hands out per-clip download keys
// that die after 5 minutes, so only the clip's slug is remembered and a
// fresh key is fetched right before the (one-time, then cached) download.
async function clipSearch(env: Env, q: string): Promise<{ status: number; error?: string; clips: any[] }> {
  // (it can be slow to answer: not worth keeping someone waiting for)
  const r = await fetch(`https://api.clip.cafe/?api_key=${encodeURIComponent(env.CLIPCAFE_KEY ?? "")}&${q}`, { signal: AbortSignal.timeout(6000) }).catch(() => new Response("", { status: 504 }));
  const d: any = await r.json().catch(() => null);
  const clips = (d?.hits?.hits ?? []).map((h: any) => h?._source).filter((c: any) => c?.slug);
  const error = d?.error ? String(d.error).slice(0, 200) : undefined;
  // out of requests for today (the free plan's 100): say so until midnight UTC,
  // so the apps go straight to a trailer instead of waiting on a clip
  if (r.status === 429 || r.status === 402 || r.status === 403 || /limit|quota|exceed/i.test(error ?? "")) {
    // (too many in one minute is only a minute's pause; the month's being used up is asked again tomorrow)
    await clipsOutToday(r.status === 429 && !/month|day|daily/i.test(error ?? "") ? 60 : undefined);
  }
  return { status: r.status, error, clips };
}

/** A scene's subtitles: [{s, e, t}] (seconds in, seconds out, the line). Asked of
 *  ClipCafe once per title (for the scene already picked) and kept as long as the clip is. */
async function clipSubs(env: Env, imdb: string): Promise<Response> {
  const cache = caches.default;
  if (CLIP_NOT.has(imdb)) return json({ lines: [] }, 200, { "cache-control": "no-store" });
  const hand = handPick(imdb);
  const key = new Request(`https://couch.clips/subs2/${imdb}${hand ? `_${hand.slug}` : ""}`);
  const hit = await cache.match(key);
  if (hit) return hit;
  const none = () => json({ lines: [] }, 200, { "cache-control": "no-store" });
  // (only for the scene that's already been picked: this never starts a search of its own)
  const picked = await cache.match(new Request(`https://couch.clips/pick7/${imdb}`));
  const pick = hand ?? (picked ? ((await picked.json()) as Clip) : null);
  if (!pick || !env.CLIPCAFE_KEY || env.CLIPS_PAUSED || (await clipsOut())) return none();
  const r = await clipSearch(env, `slug=${encodeURIComponent(pick.slug)}&size=1`);
  if (r.status !== 200) return none();
  const c = r.clips.find((x: any) => x.slug === pick.slug) ?? r.clips[0];
  let raw: any = c?.subtitles;
  if (typeof raw === "string") {
    try { raw = JSON.parse(raw); } catch { raw = null; }
  }
  // (some come filed by language: {"en": {"1": {…}}}; English, or whichever is there)
  if (raw && typeof raw === "object" && !Object.values(raw).some((l: any) => l && typeof l === "object" && "TimeStart" in l)) {
    raw = raw.en ?? Object.values(raw).find((v) => v && typeof v === "object") ?? null;
  }
  // (the words only: no <i> or {\an8} left in them)
  const plain = (x: unknown) => String(x ?? "").replace(/<[^>]*>/g, "").replace(/\{\\[^}]*\}/g, "").replace(/\s+/g, " ").trim().slice(0, 160);
  const lines = Object.values(raw && typeof raw === "object" ? raw : {})
    .map((l: any) => ({ s: Number(l?.TimeStart), e: Number(l?.TimeEnd), t: plain(l?.Text) }))
    .filter((l) => Number.isFinite(l.s) && Number.isFinite(l.e) && l.e > l.s && l.t)
    .sort((a, b) => a.s - b.s)
    .slice(0, 120);
  const res = json({ lines }, 200, { "cache-control": `public, max-age=${CLIP_DAYS * 86400}` });
  await cache.put(key, res.clone());
  return res;
}

const CLIPS_OUT = "https://couch.clips/out";
/** `secs`: how long to leave ClipCafe alone (default: until midnight UTC) */
async function clipsOutToday(pause?: number) {
  const now = new Date();
  const midnight = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate() + 1);
  const secs = pause ?? Math.max(60, Math.floor((midnight - now.getTime()) / 1000));
  await caches.default.put(new Request(CLIPS_OUT), new Response("1", { headers: { "cache-control": `public, max-age=${secs}` } }));
}
async function clipsOut(): Promise<boolean> {
  return !!(await caches.default.match(new Request(CLIPS_OUT)));
}

/** null = this film has no fitting clip; undefined = couldn't tell right now */
/** Titles ClipCafe has only other people's footage for, filed under the real id. */
const CLIP_NOT = new Set<string>([]);
/** Scenes picked by hand (looked at, really from the film), the main one first. For titles where the
 *  usual rule might pick wrong: The Odyssey (2026) had a fan-made film's scenes under its id. They come straight from ClipCafe's site, no search needed. */
const CLIP_HAND: Record<string, string[]> = {
  tt33764258: ["well-raise-the-sail-follow-the-southerly-winds", "no-one-else-ever-did-it", "a-trick-to-break-the-walls-of-troy"],
};
const handPick = (imdb: string, v = 0): Clip => (CLIP_HAND[imdb]?.[v] ? { slug: CLIP_HAND[imdb][v], download: "", duration: 0, hand: true } : null);
/** What a scene's file is kept as. (A hand-picked one has its own name, so a wrong one kept before is never played.) */
const clipName = (imdb: string, v = 0) => (handPick(imdb, v) ? `${imdb}_${CLIP_HAND[imdb][v]}.mp4` : v ? `${imdb}~${v}.mp4` : `${imdb}.mp4`);

async function clipPick(env: Env, imdb: string, title?: string | null, year?: string | null): Promise<Clip | undefined> {
  if (!env.CLIPCAFE_KEY || env.CLIPS_PAUSED) return undefined;
  // only the films the scenes game uses (what ClipCafe agreed to)
  if (env.CLIPS_POOL_ONLY && !POOL_IDS.has(imdb)) return null;
  // (titles whose only clips there aren't the film's own scenes: artwork for these)
  if (CLIP_NOT.has(imdb)) return null;
  if (handPick(imdb)) return handPick(imdb);
  // not out yet: whatever is filed under it can't be a scene from it
  if (year && /^\d{4}$/.test(year) && Number(year) > new Date().getUTCFullYear()) return null;
  const cache = caches.default;
  const key = new Request(`https://couch.clips/pick7/${imdb}`);
  const hit = await cache.match(key);
  if (hit) return (await hit.json()) as Clip;
  // (kept in the bucket too: Cloudflare's cache is per city and forgets, and every
  // forgotten pick was another request out of the month's. "No scene" is asked again after two weeks)
  const keptPick = (await (await env.CLIPS?.get(`pick/${imdb}.json`))?.json().catch(() => null)) as { pick: Clip; at: number } | null | undefined;
  if (keptPick && (keptPick.pick || Date.now() - keptPick.at < 14 * 86400_000)) {
    await cache.put(key, new Response(JSON.stringify(keptPick.pick), { headers: { "content-type": "application/json", "cache-control": "public, max-age=86400" } }));
    return keptPick.pick;
  }
  let pick: Clip = null;
  let failed = false;
  // ClipCafe sometimes files a film under a different IMDb id (Zootopia 2):
  // nothing for the id -> the same title (and year), checked word for word
  const norm = (x: unknown) => String(x ?? "").toLowerCase().replace(/[^a-z0-9]+/g, " ").trim();
  let by = `imdb=${imdb}`;
  const first = await clipSearch(env, `${by}&duration=20-&size=25`);
  if (title && first.status === 200 && !first.clips.length) {
    const probe = await clipSearch(env, `imdb=${imdb}&size=1`);
    if (probe.status === 200 && !probe.clips.length) {
      const y = year && /^\d{4}$/.test(year) ? `&movie_year=${year}` : "";
      // (no year, no guess: the same name is often another film)
      const t = y ? await clipSearch(env, `movie_title=${encodeURIComponent(title)}${y}&size=5`) : { status: 200, clips: [] as any[] };
      const hit = t.clips.find((c: any) => norm(c.movie_title) === norm(title) && String(c.movie_year ?? year) === year);
      if (hit?.imdb) by = `imdb=${encodeURIComponent(String(hit.imdb))}`;
      else if (hit) by = `movie_title=${encodeURIComponent(title)}${y}`;
    }
  }
  for (const min of [20, 15, 10]) {
    const r = min === 20 && by === `imdb=${imdb}` ? first : await clipSearch(env, `${by}&duration=${min}-&size=25`);
    if (r.status !== 200) {
      failed = true; // key/limit trouble: don't remember "no clip"
      break;
    }
    // a scene, not a whole sequence: big, long clips (the most-viewed ones for
    // The Matrix, Pulp Fiction, Money Heist) were too heavy to fetch and cache
    const fit = r.clips.filter((c: any) => (Number(c.duration) || 0) <= 75);
    fit.sort((a: any, b: any) => (Number(b.views) || 0) - (Number(a.views) || 0));
    // (the most-watched one first, but no minimum: a new film's real scenes have next to no views yet.
    // Something wrong filed under a film: CLIP_NOT, or its real scenes in CLIP_HAND)
    if (fit.length) {
      const c = fit[0];
      pick = { slug: String(c.slug), download: String(c.download ?? ""), duration: Number(c.duration) || 0 };
      break;
    }
  }
  if (failed) return undefined;
  await env.CLIPS?.put(`pick/${imdb}.json`, JSON.stringify({ pick, at: Date.now() })).catch(() => {});
  await cache.put(key, new Response(JSON.stringify(pick), { headers: { "content-type": "application/json", "cache-control": `public, max-age=${pick ? CLIP_DAYS * 86400 : 86400}` } }));
  return pick;
}

/** Where a clip's video is: the API's download (a key that's fresh right
 *  now), then the file on ClipCafe's site (they allowed couch, account
 *  xnite7, to fetch what it needs there). Each clip is kept on our side. */
async function clipDownloadUrls(env: Env, pick: NonNullable<Clip>): Promise<{ url: string; via: string }[]> {
  const out: { url: string; via: string }[] = [];
  if (pick.hand) return [{ url: `https://clip.cafe/videos/${pick.slug}.mp4`, via: "site" }];
  const r = await clipSearch(env, `slug=${encodeURIComponent(pick.slug)}&size=1`);
  const c = r.clips.find((x: any) => x.slug === pick.slug) ?? r.clips[0];
  const dl = String(c?.download ?? pick.download ?? "");
  const k = encodeURIComponent(env.CLIPCAFE_KEY ?? "");
  if (dl && /^https?:/.test(dl)) out.push({ url: dl.includes("api_key=") ? dl : `${dl}${dl.includes("?") ? "&" : "?"}api_key=${k}`, via: "api" });
  else if (dl) out.push({ url: `https://api.clip.cafe/?api_key=${k}&slug=${encodeURIComponent(pick.slug)}&key=${encodeURIComponent(dl)}`, via: "api" });
  if (/^[a-z0-9-]{1,200}$/i.test(pick.slug)) out.push({ url: `https://clip.cafe/videos/${pick.slug}.mp4`, via: "site" });
  return out;
}

/** The whole file or the part asked for (players on iPhone ask in ranges
 *  and need a proper 206 back, or they refuse to play). */
function ranged(buf: ArrayBuffer, req: Request, extra: Record<string, string> = {}): Response {
  const size = buf.byteLength;
  const h: Record<string, string> = { "content-type": "video/mp4", "accept-ranges": "bytes", "cache-control": `public, max-age=${CLIP_DAYS * 86400}`, ...extra };
  const m = /^bytes=(\d*)-(\d*)$/.exec(req.headers.get("range") ?? "");
  if (m && (m[1] || m[2])) {
    let start = m[1] ? Number(m[1]) : Math.max(0, size - Number(m[2]));
    let end = m[1] && m[2] ? Math.min(Number(m[2]), size - 1) : size - 1;
    if (start >= size || start > end) return new Response(null, { status: 416, headers: { "content-range": `bytes */${size}` } });
    return new Response(buf.slice(start, end + 1), { status: 206, headers: { ...h, "content-range": `bytes ${start}-${end}/${size}`, "content-length": String(end - start + 1) } });
  }
  return new Response(buf, { headers: { ...h, "content-length": String(size) } });
}

/** Just the bytes asked for, from the bucket (null = not there). */
async function bucketRange(env: Env, key: string, req: Request): Promise<Response | null> {
  if (!env.CLIPS) return null;
  const m = /^bytes=(\d*)-(\d*)$/.exec(req.headers.get("range") ?? "");
  const head = await env.CLIPS.head(key);
  if (!head) return null;
  const size = head.size;
  const h: Record<string, string> = { "content-type": "video/mp4", "accept-ranges": "bytes", "cache-control": `public, max-age=${CLIP_DAYS * 86400}`, "x-clip-via": "bucket" };
  if (m && (m[1] || m[2])) {
    const start = m[1] ? Number(m[1]) : Math.max(0, size - Number(m[2]));
    const end = m[1] && m[2] ? Math.min(Number(m[2]), size - 1) : size - 1;
    if (start >= size || start > end) return new Response(null, { status: 416, headers: { "content-range": `bytes */${size}` } });
    const o = await env.CLIPS.get(key, { range: { offset: start, length: end - start + 1 } });
    if (!o) return null;
    return new Response(o.body, { status: 206, headers: { ...h, "content-range": `bytes ${start}-${end}/${size}`, "content-length": String(end - start + 1) } });
  }
  const o = await env.CLIPS.get(key);
  if (!o) return null;
  return new Response(o.body, { headers: { ...h, "content-length": String(size) } });
}

const CLIP_MAX = 60 << 20;

/** A kept clip straight from Cloudflare's cache, just the bytes asked for (it answers ranges itself). */
async function cachedRange(fileKey: string, req: Request): Promise<Response | null> {
  const range = req.headers.get("range");
  const hit = await caches.default.match(new Request(fileKey, range ? { headers: { range } } : undefined));
  if (!hit) return null;
  // (the cache answered the whole file to a part request: cut it here, since a video player won't take a 200 to a Range)
  if (range && hit.status !== 206) return ranged(await hit.arrayBuffer(), req, { "x-clip-via": "cache" });
  const h = new Headers(hit.headers);
  h.set("accept-ranges", "bytes");
  h.set("x-clip-via", "cache");
  return new Response(hit.body, { status: hit.status, headers: h });
}

/** An MP4's length in seconds, from its movie header (null if it can't be read). */
function mp4Seconds(buf: ArrayBuffer): number | null {
  const v = new DataView(buf);
  const find = (from: number, to: number, type: string): number => {
    let i = from;
    while (i + 8 <= to) {
      let size = v.getUint32(i);
      const t = String.fromCharCode(v.getUint8(i + 4), v.getUint8(i + 5), v.getUint8(i + 6), v.getUint8(i + 7));
      if (size === 1 && i + 16 <= to) size = Number(v.getBigUint64(i + 8));
      if (size < 8) return -1;
      if (t === type) return i;
      i += size;
    }
    return -1;
  };
  try {
    const moov = find(0, buf.byteLength, "moov");
    if (moov < 0) return null;
    const mvhd = find(moov + 8, moov + v.getUint32(moov), "mvhd");
    if (mvhd < 0) return null;
    const ver = v.getUint8(mvhd + 8);
    const scale = ver === 1 ? v.getUint32(mvhd + 28) : v.getUint32(mvhd + 20);
    const dur = ver === 1 ? Number(v.getBigUint64(mvhd + 32)) : v.getUint32(mvhd + 24);
    return scale ? dur / scale : null;
  } catch {
    return null;
  }
}

/** Every hour: today's five and tomorrow's (each with the other scenes a round may use) fetched
 *  into the bucket ahead, so nobody waits on ClipCafe when they play. Already kept = nothing to do. */
async function warmGameClips(env: Env, ctx: ExecutionContext) {
  if (!env.CLIPS || env.CLIPS_PAUSED) return;
  const stub = env.CREW.get(env.CREW.idFromName("midnite"));
  const r = await stub.fetch(new Request("https://couch.internal/internal/game-upcoming"));
  if (!r.ok) return;
  const { ids } = (await r.json()) as { ids: string[] };
  for (const id of ids.slice(0, 10)) {
    for (const v of [0, 1, 2]) {
      const name = clipName(id, v);
      if (await env.CLIPS.head(name)) continue;
      const res = await clipStream(env, id, new Request(`https://couch.internal/clip/${id}`, { headers: { range: "bytes=0-1" } }), ctx, null, null, v).catch(() => null);
      await res?.body?.cancel().catch(() => {});
    }
  }
}

async function clipStream(env: Env, imdb: string, req: Request, ctx: ExecutionContext, title?: string | null, year?: string | null, v = 0): Promise<Response> {
  // another of the film's top scenes (the game, so it isn't always the same one); anything off and it's the usual scene
  if (v > 0) {
    const alt = await clipStreamAlt(env, imdb, req, ctx, v).catch(() => null);
    if (alt) return alt;
  }
  const cache = caches.default;
  const name = clipName(imdb);
  const fileKey = `https://couch.clips/file3/${name}`;
  // a title that turned out to have no fitting scene plays nothing, even if a file was kept
  if (CLIP_NOT.has(imdb)) return new Response("no clip", { status: 404 });
  // our own copy first (no asking ClipCafe at all): Cloudflare's cache, then the bucket (kept for good)
  const cached = await cachedRange(fileKey, req);
  if (cached) return cached;
  if (env.CLIPS) {
    // a range straight from the bucket (the player asks for the start first: it plays before the rest arrives)
    const part = await bucketRange(env, name, req);
    if (part) {
      ctx.waitUntil((async () => {
        const all = await env.CLIPS!.get(name);
        if (all) await cache.put(new Request(fileKey), new Response(all.body, { headers: { "content-type": "video/mp4", "content-length": String(all.size), "cache-control": `public, max-age=${CLIP_DAYS * 86400}` } }));
      })().catch(() => {}));
      return part;
    }
  }
  // (hand-picked: works even when couch is out of ClipCafe requests)
  const pick = handPick(imdb) ?? ((await clipsOut()) ? undefined : await clipPick(env, imdb, title, year));
  if (!pick) return new Response("no clip", { status: 404 });
  let r: Response | null = null;
  let type = "";
  let via = "";
  let why = "";
  for (const d of await clipDownloadUrls(env, pick)) {
    const x = await fetch(d.url, { headers: { "user-agent": "midnite-couch/1.0 (clip.cafe account xnite7; with permission)" } });
    const t = x.headers.get("content-type") ?? "";
    if (x.ok && x.body && !t.includes("json") && !t.includes("html")) {
      r = x;
      type = t;
      via = d.via;
      break;
    }
    // say what ClipCafe answered (never the address: it carries the key)
    why += ` [${d.via} ${x.status} ${t.split(";")[0]} ${(await x.text().catch(() => "")).replace(/[A-Za-z0-9]{24,}/g, "…").slice(0, 160)}]`;
  }
  if (!r || !r.body) {
    console.log(`clip ${imdb}: no download${why}`);
    return new Response(`clip unavailable${why}`, { status: 502 });
  }
  void type;
  // the whole clip (they're a few MB), kept on our side so ClipCafe is asked
  // once: waitUntil makes sure the copies are saved after the answer is sent
  if (Number(r.headers.get("content-length") ?? 0) > CLIP_MAX) return new Response("clip too big", { status: 502 });
  const buf = await r.arrayBuffer();
  if (buf.byteLength < 1000 || buf.byteLength > CLIP_MAX) return new Response("clip unavailable", { status: 502 });
  ctx.waitUntil(cache.put(new Request(fileKey), new Response(buf.slice(0), { headers: { "content-type": "video/mp4", "content-length": String(buf.byteLength), "cache-control": `public, max-age=${CLIP_DAYS * 86400}` } })));
  if (env.CLIPS) ctx.waitUntil(env.CLIPS.put(name, buf.slice(0), { httpMetadata: { contentType: "video/mp4" } }));
  return ranged(buf, req, { "x-clip-via": via, ...(why ? { "x-clip-why": why.replace(/[^\x20-\x7e]/g, " ").slice(0, 300) } : {}) });
}

/** The film's v-th most-watched scene (v = 1, 2), picked and kept like the main one. null = use the main scene. */
async function clipPickAlt(env: Env, imdb: string, v: number): Promise<Clip | undefined> {
  if (!env.CLIPCAFE_KEY || env.CLIPS_PAUSED || CLIP_NOT.has(imdb)) return null;
  if (CLIP_HAND[imdb]) return handPick(imdb, v);
  const cache = caches.default;
  const key = new Request(`https://couch.clips/pickalt/${imdb}/${v}`);
  const hit = await cache.match(key);
  if (hit) return (await hit.json()) as Clip;
  if (await clipsOut()) return undefined;
  const main = await clipPick(env, imdb);
  if (!main) return null;
  const r = await clipSearch(env, `imdb=${imdb}&duration=10-&size=25`);
  if (r.status !== 200) return undefined;
  const fit = r.clips.filter((c: any) => (Number(c.duration) || 0) <= 75 && String(c.slug) !== main.slug);
  fit.sort((a: any, b: any) => (Number(b.views) || 0) - (Number(a.views) || 0));
  const c = fit[v - 1];
  const pick: Clip = c ? { slug: String(c.slug), download: String(c.download ?? ""), duration: Number(c.duration) || 0 } : null;
  await cache.put(key, new Response(JSON.stringify(pick), { headers: { "content-type": "application/json", "cache-control": `public, max-age=${CLIP_DAYS * 86400}` } }));
  return pick;
}

/** That other scene's video, from our copy or fetched once. null = fall back to the main scene. */
async function clipStreamAlt(env: Env, imdb: string, req: Request, ctx: ExecutionContext, v: number): Promise<Response | null> {
  const cache = caches.default;
  const name = clipName(imdb, v);
  const fileKey = `https://couch.clips/file3/${name}`;
  const cached = await cachedRange(fileKey, req);
  if (cached) return cached;
  const part = await bucketRange(env, name, req);
  if (part) return part;
  const pick = await clipPickAlt(env, imdb, v);
  if (!pick) return null;
  for (const d of await clipDownloadUrls(env, pick)) {
    const x = await fetch(d.url, { headers: { "user-agent": "midnite-couch/1.0 (clip.cafe account xnite7; with permission)" } });
    const t = x.headers.get("content-type") ?? "";
    if (!x.ok || t.includes("json") || t.includes("html")) continue;
    const buf = await x.arrayBuffer();
    if (buf.byteLength < 1000 || buf.byteLength > CLIP_MAX) return null;
    // too short for the game (Show more would show nothing new): never this one again, the main scene instead
    const secs = mp4Seconds(buf);
    if (secs !== null && secs < 8) {
      await cache.put(new Request(`https://couch.clips/pickalt/${imdb}/${v}`), new Response("null", { headers: { "content-type": "application/json", "cache-control": `public, max-age=${CLIP_DAYS * 86400}` } }));
      return null;
    }
    ctx.waitUntil(cache.put(new Request(fileKey), new Response(buf.slice(0), { headers: { "content-type": "video/mp4", "content-length": String(buf.byteLength), "cache-control": `public, max-age=${CLIP_DAYS * 86400}` } })));
    if (env.CLIPS) ctx.waitUntil(env.CLIPS.put(name, buf.slice(0), { httpMetadata: { contentType: "video/mp4" } }));
    return ranged(buf, req, { "x-clip-via": d.via });
  }
  return null;
}

/** Is ClipCafe answering couch's key? Never shows the key or a download link. */
async function clipStatus(env: Env, imdb: string, tryDownload = false, req?: Request): Promise<Response> {
  if (!env.CLIPCAFE_KEY) return json({ key: "missing" });
  const title = req && new URL(req.url).searchParams.get("title");
  const r = await clipSearch(env, title ? `movie_title=${encodeURIComponent(title)}&size=3` : `imdb=${imdb}&size=3`);
  const c = r.clips[0];
  let download: any = undefined;
  if (tryDownload && c) {
    const u = (await clipDownloadUrls(env, { slug: String(c.slug), download: String(c.download ?? ""), duration: 0 }))[0]?.url;
    if (u) {
      const d = await fetch(u);
      download = { status: d.status, type: d.headers.get("content-type"), bytes: d.headers.get("content-length") };
      await d.body?.cancel();
    }
  }
  // does Cloudflare's cache keep things here? (a mark from an earlier visit)
  const probe = new Request("https://couch.clips/probe");
  const kept = await caches.default.match(probe);
  const cache = kept ? `kept (${await kept.text()})` : "empty";
  await caches.default.put(probe, new Response(new Date().toISOString(), { headers: { "cache-control": "public, max-age=86400" } }));
  return json({
    cache,
    colo: (req as any)?.cf?.colo,
    key: "set",
    keyLength: env.CLIPCAFE_KEY.length,
    status: r.status,
    error: r.error,
    clips: r.clips.length,
    fields: c ? Object.keys(c).sort() : [],
    // (what a clip's subtitles look like, so previews can show them)
    subsLooksLike: c ? { type: Array.isArray(c.subtitles) ? "array" : typeof c.subtitles, sample: JSON.stringify(c.subtitles ?? null).slice(0, 400), langs: c.sub_langs } : null,
    downloadLooksLike: c?.download ? (/^https?:/.test(String(c.download)) ? "url" : "key") : "none",
    sample: c ? { slug: c.slug, duration: c.duration, views: c.views, imdb: c.imdb, movie: c.movie_title, year: c.movie_year } : null,
    download,
  });
}

// A shared title: opens couch right on its page (or says how to get couch).
function titlePage(type: string, id: string, name: string, at = 0) {
  // (?at= : a moment someone shared from the player, in seconds)
  const deep = `couch://title/${type}/${encodeURIComponent(id)}` + (at > 0 && at < 86400 ? `?at=${Math.floor(at)}` : "");
  const esc = (s: string) => s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
  const imdb = id.match(/^tt\d+/)?.[0];
  const art = imdb ? `https://images.metahub.space/background/medium/${imdb}/img` : "";
  const logoArt = imdb ? `https://images.metahub.space/logo/medium/${imdb}/img` : "";
  const nm = name.slice(0, 120);
  const html = `<!doctype html><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1">
<title>${esc(nm || "midnite™ couch")}</title>
<meta property="og:title" content="${esc(nm ? nm + " · on the couch" : "midnite™ couch")}">
${art ? `<meta property="og:image" content="${esc(art)}"><meta name="twitter:card" content="summary_large_image">` : ""}
<meta name="theme-color" content="#E0309A">
<style>
body{margin:0;min-height:100vh;display:grid;place-items:center;background:#000 center/cover no-repeat;color:#F4EAF0;font:16px ui-monospace,SFMono-Regular,Consolas,monospace;text-align:center}
body::before{content:"";position:fixed;inset:0;background:linear-gradient(transparent,#000 75%)}
div{position:relative;padding:24px}
.l{max-width:min(420px,80vw);max-height:140px;object-fit:contain}
h1{font:800 34px system-ui,sans-serif;letter-spacing:-.03em;margin:0}
a{display:inline-block;margin-top:26px;padding:13px 30px;border-radius:999px;background:#F4EAF0;color:#000;text-decoration:none;font:700 15px system-ui,sans-serif}
p{color:#9C8A96;margin:18px 0 0}
a.q{all:unset;cursor:pointer;color:#F4EAF0;text-decoration:underline;text-underline-offset:3px}
</style>
<body style="${art ? `background-image:url('${esc(art)}')` : ""}">
<div>${logoArt ? `<img class=l src="${esc(logoArt)}" alt="${esc(nm)}" onerror="this.outerHTML='<h1>${esc(esc(nm))}</h1>'">` : `<h1>${esc(nm)}</h1>`}
<br><a href="${esc(deep)}">open in couch</a><p>no couch yet? <a class=q href="/install">get it here</a></p></div>
<script>setTimeout(function(){location.href=${JSON.stringify(deep)}},350)</script>`;
  return new Response(html, { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "public, max-age=300", "referrer-policy": "no-referrer" } });
}

/** A public list, for anyone with the link: the posters, and a way into the app. */
function listPage(id: string, l: { name: string; ownerName: string; items: { id: string; type: string; name: string; poster?: string }[] } | null, join?: string | null) {
  const esc = (s: string) => s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
  // (an invitation to edit it rides along into the app)
  const deep = `couch://list/${id}` + (join && /^[a-z0-9]{6,20}$/.test(join) ? `?join=${join}` : "");
  const poster = (x: { id: string; poster?: string }) => (x.poster && /^https:\/\//.test(x.poster) ? x.poster : `https://images.metahub.space/poster/medium/${x.id.split(":")[0]}/img`);
  const title = l ? `${l.name} · a list by ${l.ownerName}` : "this list isn't public (any more)";
  const html = `<!doctype html><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1">
<title>${esc(title)}</title>
<meta property="og:title" content="${esc(title)}">
${l?.items[0] ? `<meta property="og:image" content="${esc(poster(l.items[0]))}">` : ""}
<meta name="theme-color" content="#000000">
<style>
body{margin:0;background:#000;color:#f4eee6;font:16px system-ui,sans-serif}
main{max-width:900px;margin:0 auto;padding:36px 20px 80px}
h1{font:800 34px system-ui,sans-serif;letter-spacing:-.03em;margin:0}
p{color:#9a9088;margin:6px 0 22px}
.g{display:grid;grid-template-columns:repeat(auto-fill,minmax(110px,1fr));gap:10px}
.g img{width:100%;aspect-ratio:2/3;object-fit:cover;border-radius:8px;background:#1c1a18;display:block}
a.b{display:inline-block;margin:0 0 26px;padding:12px 26px;border-radius:999px;background:#f4eee6;color:#000;text-decoration:none;font-weight:700}
</style>
<main>${l ? `<h1>${esc(l.name)}</h1><p>a list by ${esc(l.ownerName)} · ${l.items.length} title${l.items.length === 1 ? "" : "s"}</p><a class=b href="${esc(deep)}">open in couch</a>
<div class=g>${l.items.map((x) => `<img loading=lazy src="${esc(poster(x))}" alt="${esc(x.name)}" title="${esc(x.name)}">`).join("")}</div>` : `<h1>this list isn't public</h1><p>its owner made it private, or took it down.</p>`}</main>`;
  return new Response(html, { status: l ? 200 : 404, headers: { "content-type": "text/html; charset=utf-8", "cache-control": "public, max-age=60", "referrer-policy": "no-referrer" } });
}

// The invite link friends tap in Discord: it hands the crew to the app.
/** "Play on couch" on someone's Discord status: opens couch on that title and plays it; without couch, to /couch. */
function watchPage(url: URL) {
  const [, , kind, id, se, ep] = url.pathname.split("/");
  const deep = se ? `couch://play:series:${id}:${se}:${ep}` : kind === "series" ? `couch://detail:series:${id}` : `couch://play:movie:${id}`;
  const html = `<!doctype html><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1">
<title>midnite™ couch</title>
<style>
body{margin:0;min-height:100vh;display:grid;place-items:center;background:#0C070B;color:#F4EAF0;font:16px system-ui,sans-serif;text-align:center}
img{width:96px;height:96px;border-radius:24px;box-shadow:0 0 60px -10px #E0309A}
p{color:#9C8A96;margin:18px 24px 0;font-size:14px}a{color:#F4EAF0}
</style>
<div><img src="/couch.png" alt=""><p id=m>opening couch…</p></div>
<script>
var left=false;
function gone(){left=true}
addEventListener("blur",gone);document.addEventListener("visibilitychange",function(){if(document.hidden)gone()});
location.href=${JSON.stringify(deep)};
setTimeout(function(){
  if(left){document.getElementById("m").innerHTML='enjoy the show. <a href="/couch">no couch?</a>';return}
  location.replace("/couch");
},1800);
</script>`;
  return new Response(html, { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "no-store", "referrer-policy": "no-referrer" } });
}

/** A friend's "Watch together" button on Discord: opens couch and asks to join them. */
function togetherPage(url: URL) {
  const id = url.pathname.split("/")[2];
  const name = (url.searchParams.get("n") ?? "a friend").replace(/[\u0000-\u001f]/g, "").slice(0, 40) || "a friend";
  const deep = `couch://together:${id}:${encodeURIComponent(name)}`;
  const esc = (s: string) => s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
  const html = `<!doctype html><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1">
<title>watch with ${esc(name)} · couch</title>
<meta property="og:title" content="watch with ${esc(name)} on couch">
<style>
body{margin:0;min-height:100vh;display:grid;place-items:center;background:#0C070B;color:#F4EAF0;font:16px system-ui,sans-serif;text-align:center}
img{width:112px;height:112px;border-radius:26px;box-shadow:0 0 60px -10px #E0309A}
h1{font:800 26px system-ui,sans-serif;letter-spacing:-.03em;margin:22px 24px 0}
a.go{display:inline-block;margin-top:22px;padding:12px 26px;border-radius:999px;background:#F4EAF0;color:#0C070B;text-decoration:none;font-weight:600}
p{color:#9C8A96;margin:18px 24px 0;font-size:14px}p a{color:#F4EAF0}
</style>
<div><img src="/couch.png" alt=""><h1>watch with ${esc(name)}</h1>
<a class=go href="${esc(deep)}">open couch</a>
<p>couch asks ${esc(name)} to let you in, then you're watching together, in sync.</p>
<p>no couch yet? <a href="/couch">get it here</a>.</p></div>
<script>setTimeout(function(){location.href=${JSON.stringify(deep)}},400)</script>`;
  return new Response(html, { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "no-store", "referrer-policy": "no-referrer" } });
}

function joinPage(url: URL) {
  const code = url.searchParams.get("c") ?? "";
  const deep = `couch://crew?u=${encodeURIComponent(url.origin)}&c=${encodeURIComponent(code)}`;
  const esc = (s: string) => s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
  const html = `<!doctype html><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1">
<title>midnite™ couch</title>
<style>
body{margin:0;min-height:100vh;display:grid;place-items:center;background:#0C070B;color:#F4EAF0;font:16px ui-monospace,SFMono-Regular,Consolas,monospace;text-align:center}
img{width:120px;height:120px;border-radius:28px;box-shadow:0 0 60px -10px #E0309A}
a{display:inline-block;margin-top:22px;padding:12px 26px;border-radius:999px;background:#F4EAF0;color:#0C070B;text-decoration:none;font:600 15px system-ui,sans-serif}
p{color:#9C8A96;margin:18px 24px 0}
</style>
<div><img src="/couch.png" alt=""><h1 style="font:800 26px system-ui,sans-serif;letter-spacing:-.03em;margin:22px 0 0">you're invited to the couch.</h1>
<a href="${esc(deep)}">open couch</a><p>no couch yet? ask in the server for the app.</p></div>
<script>setTimeout(function(){location.href=${JSON.stringify(deep)}},400)</script>`;
  return new Response(html, { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "no-store", "referrer-policy": "no-referrer" } });
}

/** one of your own devices (couch on a PC, a Mac, an iPhone), Spotify-style */
/** a phone's Live Activity push tokens: one to start a card, and one per card it has up (by the device the card is about) */
type Live = { start?: string; /** to start a watch party's countdown */ party?: string; from?: string; started?: number; /** the last card put up per device (video, when) */ began?: Record<string, { video: string; at: number }>; acts: Record<string, { token: string; video: string; at: number }> };
type Dev = {
  id: string;
  name: string;
  kind: string;
  playing: any;
  at: number;
  /** what another of your devices asked it to do, waiting for it to collect */
  cmds: { cmd: string; pos?: number; from?: string; at: number; name?: string; /** stopped to carry on elsewhere: a watch party moves, it doesn't end */ keep?: boolean }[];
};

export class Crew {
  members = new Map<string, Member>();
  /** each person's one place of watching: the device that started playing most recently (its own clock, ms) */
  leads = new Map<string, { id: string; since: number; name: string }>();
  /** each person's devices, by person then device id (in memory, like presence) */
  devices = new Map<string, Map<string, Dev>>();
  /** Live Activity push tokens per person (kept in storage as live:<id>) */
  live = new Map<string, Live>();
  async liveOf(who: string): Promise<Live> {
    let l = this.live.get(who);
    if (!l) {
      l = (await this.storage.get<Live>(`live:${who}`)) ?? { acts: {} };
      this.live.set(who, l);
    }
    return l;
  }
  // ---- your library, the same on every device: My List, where you stopped,
  // what you've watched. Each title is one record (the shape the PC app
  // keeps: Stremio's LibraryItem), newest edit wins per title. A device sends
  // what changed and gets back what changed elsewhere since it last asked;
  // "since" is the server's own count, so clocks that disagree can't lose an edit
  // between pulls (the edit times only settle who wins).
  // libx:<id> = { seq, ids: { title: seq when it last changed } }; lib:<id>:<title> = { m, d }

  libx = new Map<string, LibIndex>();
  async libIndex(who: string): Promise<LibIndex> {
    let x = this.libx.get(who);
    if (!x) {
      x = (await this.storage.get<LibIndex>(`libx:${who}`)) ?? { seq: 0, ids: {} };
      this.libx.set(who, x);
      if (this.libx.size > 3000) this.libx.delete(this.libx.keys().next().value!);
    }
    return x;
  }

  async libSync(who: string, b: any): Promise<Response> {
    const x = await this.libIndex(who);
    const since = Math.max(0, Math.floor(num(b?.since)));
    const sent: { id: string; m: number; d: unknown }[] = [];
    for (const it of Array.isArray(b?.items) ? b.items.slice(0, 200) : []) {
      const id = typeof it?.id === "string" && it.id.length <= 120 && /^[\w:.\-]+$/.test(it.id) ? it.id : null;
      const m = Math.floor(num(it?.m));
      if (!id || m <= 0 || !it.d || typeof it.d !== "object") continue;
      // (a list of yours can be a long one; a title's record is always small)
      if (JSON.stringify(it.d).length > (id.startsWith("list:") ? 100_000 : 16_000)) continue;
      // (an edit stamped in the future would win forever: no later than now)
      sent.push({ id, m: Math.min(m, Date.now() + 60_000), d: it.d });
    }
    const took = new Set<string>();
    if (sent.length) {
      const have = new Map<string, { m: number; d: unknown }>();
      for (let i = 0; i < sent.length; i += 100) {
        const got = await this.storage.get<{ m: number; d: unknown }>(sent.slice(i, i + 100).map((y) => `lib:${who}:${y.id}`));
        for (const [k, v] of got) have.set(k, v);
      }
      const puts: Record<string, unknown> = {};
      for (const it of sent) {
        const old = have.get(`lib:${who}:${it.id}`);
        if (old && old.m >= it.m) continue;
        if (!old && Object.keys(x.ids).length >= 5000) continue;
        x.seq += 1;
        x.ids[it.id] = x.seq;
        puts[`lib:${who}:${it.id}`] = { m: it.m, d: it.d };
        took.add(it.id);
      }
      if (took.size) {
        puts[`libx:${who}`] = x;
        const keys = Object.keys(puts);
        for (let i = 0; i < keys.length; i += 100) await this.storage.put(Object.fromEntries(keys.slice(i, i + 100).map((k) => [k, puts[k]])));
      }
    }
    // what changed elsewhere since this device last asked (oldest first, a page at a time)
    const due = Object.entries(x.ids).filter(([id, q]) => q > since && !took.has(id)).sort((a, b) => a[1] - b[1]);
    const page = due.slice(0, 300);
    const items: { id: string; m: number; d: unknown }[] = [];
    for (let i = 0; i < page.length; i += 100) {
      const got = await this.storage.get<{ m: number; d: unknown }>(page.slice(i, i + 100).map(([id]) => `lib:${who}:${id}`));
      for (const [id] of page.slice(i, i + 100)) {
        const v = got.get(`lib:${who}:${id}`);
        if (v) items.push({ id, m: v.m, d: v.d });
      }
    }
    const more = due.length > page.length;
    // (with more to come, the next ask starts after this page; else from the newest change)
    return json({ now: more ? page[page.length - 1][1] : x.seq, items, more });
  }

  // ---- notifications (banners on the phone): friend requests, watch parties,
  // and "X is watching Y" for the people whose bell you switched on.
  // push:<id> = { tokens, off: kinds switched off, crew }; bell:<id> = who wants to hear when <id> watches

  async notify(to: string, kind: NoteKind, title: string, body: string, url?: string, more?: Record<string, unknown>) {
    const p = await this.storage.get<Pushes>(`push:${to}`);
    if (!p?.tokens.length || p.off?.includes(kind)) return;
    let dead = false;
    for (const t of [...p.tokens]) {
      const st = await alertPush(this.env, t, { title, body, url, thread: kind, more });
      // (a phone that removed the app, or a build that talks to Apple's other door)
      if (st === 410 || st === 400) {
        p.tokens = p.tokens.filter((x) => x !== t);
        dead = true;
      }
    }
    if (dead) await this.storage.put(`push:${to}`, p);
  }

  /** who was last told that someone sat down to what (so a pause and play isn't news twice) */
  satTold = new Map<string, { what: string; at: number }>();
  async sat(id: string, name: string, w: Record<string, unknown>) {
    const what = str(w.metaId, 100) ?? str(w.title, 200) ?? "";
    const last = this.satTold.get(id);
    if (!what || (last && last.what === what && Date.now() - last.at < 4 * 3600_000)) return;
    this.satTold.set(id, { what, at: Date.now() });
    if (this.satTold.size > 5000) this.satTold.clear();
    const bells = (await this.storage.get<string[]>(`bell:${id}`)) ?? [];
    if (!bells.length) return;
    const title = str(w.title, 200) ?? "something";
    const ep = str(w.episode, 200);
    const metaId = str(w.metaId, 100);
    const url = metaId && /^tt\d+$/.test(metaId) ? `couch://title/${str(w.type, 20) === "series" ? "series" : "movie"}/${metaId}` : undefined;
    // (the banner shows the title's poster, and offers to join them or open the title)
    const poster = str(w.poster, 500) ?? (metaId && /^tt\d+$/.test(metaId) ? `https://images.metahub.space/poster/medium/${metaId}/img` : undefined);
    const more = { cat: "WATCHING", from: id, fromName: name, img: poster };
    // (the same rule as the list: watching with someone they haven't added, they hear nothing)
    const on = this.partyOf(id).filter((x) => x !== id);
    for (const to of bells.slice(0, 200)) {
      if (on.length) {
        const fr = new Set([to, ...(await this.accounts.friendIds(to))]);
        if (on.some((x) => !fr.has(x))) continue;
      }
      await this.notify(to, "watching", name, `is watching ${title}${ep ? ` (${ep})` : ""}`, url, more);
    }
  }

  /** A device's playing changed: tell that person's phone's Live Activity (start it, move it, or end it). */
  async livePlaying(who: string, id: string, name: string, kind: string, prev: Dev["playing"] | undefined | null, now: Dev["playing"] | undefined | null) {
    // the "playing on" Lock Screen card is off: it went up with no poster before anything played, and doubled up
    if (!LIVE_CARD) return;
    if (!pushReady(this.env)) return;
    const l = await this.liveOf(who);
    // (never about the phone's own playing: it runs that card itself)
    if (id === l.from || (!l.start && !Object.keys(l.acts).length)) return;
    const state = (p: NonNullable<Dev["playing"]>) => ({ paused: !!p.paused, position: p.pos ?? 0, duration: p.duration ?? 0, sampledAt: appleDate(Date.now()) });
    const stale = (p: NonNullable<Dev["playing"]>) => Math.floor(Date.now() / 1000) + (p.paused ? 600 : Math.max(30, Math.round((p.duration ?? 0) - (p.pos ?? 0)) + 30));
    const act = l.acts[id];
    let changed = false;
    if (!now) {
      if (prev && act) {
        await livePush(this.env, act.token, { event: "end", "dismissal-date": Math.floor(Date.now() / 1000), "content-state": state(prev) });
        delete l.acts[id];
        changed = true;
      }
    } else if (act && act.video === (now.videoId ?? now.metaId)) {
      // only when its own clock would be wrong: paused or resumed, or jumped
      const expected = prev ? (prev.pos ?? 0) + (prev.paused ? 0 : (Date.now() - act.at) / 1000) : -1;
      const moved = !prev || prev.paused !== now.paused || Math.abs((now.pos ?? 0) - expected) > 6 || Math.abs((now.duration ?? 0) - (prev.duration ?? 0)) > 2;
      act.at = Date.now();
      if (moved) {
        const st = await livePush(this.env, act.token, { event: "update", "content-state": state(now), "stale-date": stale(now) });
        if (st === 410 || st === 400) { delete l.acts[id]; changed = true; }
      }
    } else if (l.start && (!prev || (prev.videoId ?? prev.metaId) !== (now.videoId ?? now.metaId) || act)
      // (never twice for the same film on the same device: the server forgetting `prev` after a
      // restart, or a card whose token never came back, used to stack up copies on the lock screen)
      && !(l.began?.[id]?.video === (now.videoId ?? now.metaId ?? "") && Date.now() - (l.began?.[id]?.at ?? 0) < 12 * 3600_000)
      // (the phone's app is open: it puts the card up itself)
      && !(l.from && Date.now() - (this.devices.get(who)?.get(l.from)?.at ?? 0) < 15_000)) {
      // something new is playing there: a card for it (the old one, if any, ends)
      if (act) await livePush(this.env, act.token, { event: "end", "dismissal-date": Math.floor(Date.now() / 1000), "content-state": state(now) });
      delete l.acts[id];
      l.started = Date.now();
      l.began = { ...(l.began ?? {}), [id]: { video: now.videoId ?? now.metaId ?? "", at: Date.now() } };
      changed = true;
      const st = await livePush(this.env, l.start, {
        event: "start",
        "content-state": state(now),
        "stale-date": stale(now),
        "attributes-type": "CouchActivityAttributes",
        attributes: { title: now.title ?? "", subtitle: now.episode ?? "", tint: "FFFFFF", hasNext: false, device: name, deviceId: id, deviceKind: kind, video: now.videoId ?? now.metaId ?? "", metaId: now.metaId ?? "", type: now.type ?? "movie" },
        alert: { title: now.title ?? "couch", body: `Playing on ${name}` },
      });
      if (st === 410 || st === 400) l.start = undefined;
    }
    if (changed) await this.storage.put(`live:${who}`, l);
  }
  asks = new Map<string, Ask>();
  rooms = new Map<string, Room>();
  /** live lines per room: the host's socket and each guest's */
  socks = new Map<string, { host: WebSocket | null; guests: Map<WebSocket, string> }>();

  /** where the host is right now, by the server's clock */
  roomNow(r: Room) {
    return roomNow(r, Date.now());
  }
  /** tell every guest on this couch where the host is, at once */
  pushRoom(hostId: string, only?: WebSocket) {
    const r = this.rooms.get(hostId);
    const s = this.socks.get(hostId);
    if (!r || !s) return;
    // (ts: the server clock when this was worked out, so a late line still lands on the right moment)
    const ts = Date.now();
    const base = { k: "s", v: r.videoId, m: r.metaId, ty: r.type, ti: r.title, sk: r.sk, p: this.roomNow(r), pa: r.paused, st: !!r.stalled, du: r.du ?? 0, ts };
    for (const ws of only ? [only] : [...s.guests.keys()]) {
      const g = s.guests.get(ws) ?? "";
      // the remote: everyone (shared) or just the guests the host handed it to
      const msg = JSON.stringify({ ...base, sh: !!r.shared || !!r.remote?.includes(g) });
      try {
        ws.send(msg);
      } catch {
        s.guests.delete(ws);
      }
    }
  }
  /** one message to the host's player */
  toHost(hostId: string, d: unknown) {
    const s = this.socks.get(hostId);
    try {
      s?.host?.send(JSON.stringify(d));
    } catch {}
  }
  /** one message to every guest (or one guest, by id) */
  toGuests(hostId: string, d: unknown, only?: string) {
    const s = this.socks.get(hostId);
    if (!s) return;
    const msg = JSON.stringify(d);
    for (const [ws, g] of s.guests) {
      if (only && g !== only) continue;
      try {
        ws.send(msg);
      } catch {}
    }
  }
  /** the host's list of who's on the couch: connected, buffering, remote */
  roster(hostId: string) {
    const r = this.rooms.get(hostId);
    const s = this.socks.get(hostId);
    if (!r || !s?.host) return;
    const live = new Set(s.guests.values());
    const now = Date.now();
    const list = r.guests.map((id) => {
      const m = this.face(id);
      return { id, name: m?.name ?? "someone", avatar: m?.avatar, live: live.has(id), remote: !!r.shared || !!r.remote?.includes(id), buf: (r.buf?.[id] ?? 0) > now - 15_000, dr: (r.drift?.[id]?.at ?? 0) > now - 8_000 ? Math.round(r.drift![id].ms) : undefined };
    });
    this.toHost(hostId, { k: "guests", list });
  }
  rosterAt = new Map<string, number>();
  /** when each live line last said anything (guests ping every few seconds: a silent one has crashed or lost its connection) */
  heard = new Map<WebSocket, number>();
  /** browser links: code → host */
  webCodes = new Map<string, string>();
  /** a friend watching in a browser opens a line with just the link's code (no account): they only listen */
  openWebLine(code: string, name: string): Response {
    const hostId = this.webCodes.get(code);
    const r = hostId ? this.rooms.get(hostId) : undefined;
    if (!hostId || !r?.web || r.web.code !== code) return json({ error: "that link has ended" }, 404);
    if (r.guests.length >= 20) return json({ error: "that couch is full" }, 429);
    const pair = new WebSocketPair();
    const [client, server] = [pair[0], pair[1]];
    server.accept();
    const gid = `web-${crypto.randomUUID().slice(0, 8)}`;
    this.faces.set(gid, { name: `${name} (browser)` });
    r.guests.push(gid);
    this.sawGuest(r, gid);
    const s = this.socks.get(hostId) ?? { host: null, guests: new Map<WebSocket, string>() };
    this.socks.set(hostId, s);
    s.guests.set(server, gid);
    this.heard.set(server, Date.now());
    this.pushRoom(hostId, server);
    this.roster(hostId);
    server.addEventListener("message", (ev: MessageEvent) => {
      this.heard.set(server, Date.now());
      this.sawGuest(this.rooms.get(hostId), gid);
      let d: any;
      try {
        d = JSON.parse(typeof ev.data === "string" ? ev.data : "");
      } catch {
        return;
      }
      if (d?.k === "ping") {
        try {
          server.send(JSON.stringify({ k: "pong", c: num(d.c), t: Date.now() }));
        } catch {}
      }
    });
    const bye = () => {
      s.guests.delete(server);
      this.heard.delete(server);
      const room = this.rooms.get(hostId);
      if (room) room.guests = room.guests.filter((x) => x !== gid);
      this.roster(hostId);
    };
    server.addEventListener("close", bye);
    server.addEventListener("error", bye);
    return new Response(null, { status: 101, webSocket: client });
  }
  /** names and pictures of everyone who's opened a line (guests who aren't on the crew list included) */
  faces = new Map<string, { name: string; avatar?: string }>();
  face(id: string) {
    return this.members.get(id) ?? this.faces.get(id);
  }
  /** a guest is off the couch: the host hears it, their line closes */
  dropGuest(hostId: string, g: string, kicked: boolean) {
    const r = this.rooms.get(hostId);
    if (!r) return;
    const name = this.face(g)?.name ?? "someone";
    r.guests = r.guests.filter((x) => x !== g);
    r.remote = (r.remote ?? []).filter((x) => x !== g);
    if (r.buf) delete r.buf[g];
    if (r.seen) delete r.seen[g];
    if (r.via) delete r.via[g];
    this.saveRooms();
    if (kicked) this.toGuests(hostId, { k: "kicked" }, g);
    const s = this.socks.get(hostId);
    for (const [ws, id] of s?.guests ?? []) {
      if (id !== g) continue;
      s!.guests.delete(ws);
      try {
        ws.close(1000, kicked ? "kicked" : "left");
      } catch {}
    }
    if (!kicked) this.toHost(hostId, { k: "left", g, name });
    this.roster(hostId);
  }
  /** a person's waiting asks are over: the ones they sent, the ones sent to them, or both */
  endAsks(id: string, which: "to" | "from" | "both" = "both") {
    for (const a of this.asks.values()) {
      if (a.status !== "pending") continue;
      if ((which !== "from" && a.to === id) || (which !== "to" && a.from === id)) a.status = "ended";
    }
  }
  /** the host is done: guests hold where they are and choose */
  endRoom(hostId: string) {
    const name = this.face(hostId)?.name ?? "the host";
    this.toGuests(hostId, { k: "hostleft", name });
    const room = this.rooms.get(hostId);
    if (room && room.guests.length) {
      const face = (id: string) => { const m: any = this.members.get(id); return { id, name: String(m?.name ?? "someone"), avatar: m?.avatar as string | undefined }; };
      const now: any = (this.members.get(hostId) as any)?.watching ?? {};
      void this.pastAdd({ id: `room:${hostId}:${room.metaId}:${new Date().toISOString().slice(0, 10)}`, at: Date.now(), host: hostId,
        title: { id: room.metaId, type: room.type, name: String(room.title ?? now.name ?? ""), poster: now.poster, background: now.background, logo: now.logo },
        people: [face(hostId), ...room.guests.slice(0, 12).map(face)] });
    }
    if (room?.web) this.webCodes.delete(room.web.code);
    this.rooms.delete(hostId);
    this.saveRooms();
    for (const a of this.asks.values()) if (a.to === hostId && a.status === "pending") a.status = "ended";
  }
  /** a socket for watch together: host sends state, guests get it pushed */
  openLine(asked: string, who: Who): Response {
    const isHost = asked === who.id;
    // (a guest who came through another guest asks for that guest's couch: it's the host's)
    const r = isHost ? this.rooms.get(asked) : roomFor(this.rooms, asked, who.id);
    if (!isHost && !r) return json({ error: "not in this room" }, 403);
    const hostId = isHost ? asked : r!.host;
    this.sawGuest(r, who.id);
    const pair = new WebSocketPair();
    const [client, server] = [pair[0], pair[1]];
    server.accept();
    this.faces.set(who.id, { name: who.name, avatar: who.avatar });
    const s = this.socks.get(hostId) ?? { host: null, guests: new Map<WebSocket, string>() };
    this.socks.set(hostId, s);
    if (isHost) {
      try {
        s.host?.close(1000, "replaced");
      } catch {}
      s.host = server;
      this.roster(hostId);
    } else {
      s.guests.set(server, who.id);
      this.pushRoom(hostId, server);
      this.roster(hostId);
      // (joining after the host put their own subtitles on: offered them too)
      const r0 = this.rooms.get(hostId);
      if (r0?.subs && r0.subs.v === r0.videoId) {
        try {
          server.send(JSON.stringify({ k: "subs", n: r0.subs.n, v: r0.subs.v, name: r0.subs.name, from: this.face(hostId)?.name ?? "the host" }));
        } catch {}
      }
    }
    let voiceAt = 0, voiceN = 0;
    this.heard.set(server, Date.now());
    server.addEventListener("message", (ev: MessageEvent) => {
      this.heard.set(server, Date.now());
      if (!isHost) this.sawGuest(this.rooms.get(hostId), who.id);
      let d: any;
      try {
        d = JSON.parse(typeof ev.data === "string" ? ev.data : "");
      } catch {
        return;
      }
      // clock check: the guest times the round trip to aim at the right moment
      if (d?.k === "ping") {
        try {
          server.send(JSON.stringify({ k: "pong", c: num(d.c), t: Date.now() }));
        } catch {}
        return;
      }
      // the walkie-talkie: a short piece of someone's voice, passed straight on to everyone else on the couch
      // (nothing is kept; at most 30 pieces a second from one person)
      if (d?.k === "v") {
        if (!this.rooms.get(hostId)) return;
        const now = Date.now();
        if (now - voiceAt > 1000) { voiceAt = now; voiceN = 0; }
        if (++voiceN > 30) return;
        const data = typeof d.d === "string" && d.d.length <= 8000 && /^[A-Za-z0-9+/=]*$/.test(d.d) ? d.d : "";
        const msg = JSON.stringify({ k: "v", f: who.id, n: who.name, d: data, q: num(d.q), e: !!d.e });
        if (!isHost) {
          try {
            s.host?.send(msg);
          } catch {}
        }
        for (const ws of s.guests.keys()) {
          if (ws === server) continue;
          try {
            ws.send(msg);
          } catch {}
        }
        return;
      }
      if (isHost && d?.k === "s") {
        const room = this.rooms.get(hostId);
        if (!room) return;
        // a guest whose app crashed (or lost its connection) never says goodbye: quiet for 25 s, they're shown as gone
        let dropped = false;
        for (const [ws] of s.guests) {
          if (Date.now() - (this.heard.get(ws) ?? 0) > 25_000) {
            s.guests.delete(ws);
            this.heard.delete(ws);
            try {
              ws.close(4000, "quiet");
            } catch {}
            dropped = true;
          }
        }
        if (dropped) this.roster(hostId);
        Object.assign(room, {
          videoId: str(d.v, 200) ?? room.videoId,
          metaId: str(d.m, 100) ?? room.metaId,
          type: str(d.ty, 20) ?? room.type,
          title: str(d.ti, 200) ?? room.title,
          // which stream the host plays, so guests can play the same file
          sk: str(d.sk, 700) ?? room.sk,
          pos: num(d.p),
          paused: !!d.pa,
          stalled: !!d.st,
          shared: !!d.sh,
          // the length of the host's file: guests check theirs is the same film
          du: num(d.du) || room.du,
          // when the host sampled "pos", on the server's clock (the host learns the offset from pongs);
          // older apps send just their one-way delay
          at: (() => {
            const t = num(d.ts), now = Date.now();
            return t > 0 && t > now - 4000 ? Math.min(t, now) : now - Math.max(0, Math.min(1500, num(d.lag)));
          })(),
          wsAt: Date.now(),
        });
        this.saveRooms(false);
        this.pushRoom(hostId);
        return;
      }
      if (isHost && (d?.k === "kick" || d?.k === "remote")) {
        const room = this.rooms.get(hostId);
        const g = typeof d.g === "string" ? d.g : "";
        if (!room || !room.guests.includes(g)) return;
        if (d.k === "kick") this.dropGuest(hostId, g, true);
        else {
          room.remote = (room.remote ?? []).filter((x) => x !== g);
          if (d.on) room.remote.push(g);
          this.pushRoom(hostId);
          this.roster(hostId);
        }
        return;
      }
      // the host's couch panel asks who's here
      if (isHost && d?.k === "roster") {
        this.roster(hostId);
        return;
      }
      // the host closed the player: guests stop on this frame and choose
      if (isHost && d?.k === "bye") {
        this.endRoom(hostId);
        return;
      }
      // a guest says how far off the host they are (for the host's couch list)
      if (!isHost && d?.k === "dr") {
        const room = this.rooms.get(hostId);
        if (!room) return;
        room.drift = room.drift ?? {};
        room.drift[who.id] = { ms: Math.max(-60_000, Math.min(60_000, num(d.ms))), at: Date.now() };
        if (Date.now() - (this.rosterAt.get(hostId) ?? 0) > 1500) {
          this.rosterAt.set(hostId, Date.now());
          this.roster(hostId);
        }
        return;
      }
      // a guest's player is loading or buffering: the host waits for them
      if (!isHost && d?.k === "buf") {
        const room = this.rooms.get(hostId);
        if (!room) return;
        room.buf = room.buf ?? {};
        if (d.on) room.buf[who.id] = Date.now();
        else delete room.buf[who.id];
        this.roster(hostId);
        return;
      }
      // a guest with the remote: straight to the host's player
      if (!isHost && d?.k === "cmd") {
        const room = this.rooms.get(hostId);
        const action = d.a === "pause" || d.a === "play" || d.a === "seek" ? d.a : null;
        if (!room || !(room.shared || room.remote?.includes(who.id)) || !action) return;
        const c: Cmd = { from: who.id, name: who.name, action, pos: action === "seek" ? num(d.p) : undefined, at: Date.now() };
        if (s.host) {
          try {
            s.host.send(JSON.stringify({ k: "cmd", ...c }));
            return;
          } catch {}
        }
        room.cmds = [...(room.cmds ?? []).slice(-10), c];
      }
    });
    const gone = () => {
      this.heard.delete(server);
      if (isHost) {
        if (s.host === server) s.host = null;
      } else {
        s.guests.delete(server);
        this.roster(hostId);
      }
      if (!s.host && !s.guests.size) this.socks.delete(hostId);
    };
    server.addEventListener("close", gone);
    server.addEventListener("error", gone);
    return new Response(null, { status: 101, webSocket: client });
  }
  /** a still of what each person's watching right now (JPEG data URL) */
  frames = new Map<string, { img: string; at: number }>();
  storage: DurableObjectStorage;
  reactN = 0;
  lastSeenWrite = new Map<string, number>();
  env: Env;
  game: Game;
  accounts: Social;
  access: Access;
  moments: Moments;
  matches: Matches;
  theatre: Theatre;
  /** somebody's name and picture as they are now (null: no such account any more) */
  async faceOf(id: string): Promise<{ id: string; name: string; avatar?: string } | null> {
    const a = await this.storage.get<{ name?: string; avatar?: string }>(`acct:${id}`);
    const p = a ? undefined : ((await this.storage.get<Record<string, Person>>("people")) ?? {})[id];
    const n = a?.name ?? p?.name;
    return n ? { id, name: n, avatar: (await this.storage.get<string>(`pfp:${id}`)) ?? a?.avatar ?? p?.avatar } : null;
  }
  constructor(state: DurableObjectState, env: Env) {
    this.storage = state.storage;
    this.env = env;
    void state.blockConcurrencyWhile(() => this.loadRooms());
    this.accounts = new Social(
      state.storage,
      (id) => this.members.get(id),
      (id) => this.isOwner(id),
      (t) => appleRevoke(env, t),
      (to, kind, title, body, more) => void this.notify(to, kind, title, body, undefined, more).catch(() => {}),
      (id, name, w) => void this.sat(id, name, w).catch(() => {}),
      (from, into) => this.joinedInto(from, into),
    );
    // (who was a coucher before: in, with Pro)
    this.access = new Access(
      state.storage,
      async (id) => /^\d+$/.test(id) && !!((await this.storage.get<Record<string, Person>>("people")) ?? {})[id],
      (id) => this.isOwner(id),
    );
    this.game = new Game(state.storage, async (id, title, year) => {
      // (out of requests: no use asking for each film)
      if (!handPick(id) && (await clipsOut())) return null;
      const p = await clipPick(env, id, title, year);
      return p === undefined ? null : !!p;
    });
    this.game.saved = () => this.keptClips();
    this.game.friendsOf = (id) => this.accounts.friendIds(id);
    const friends = (id: string) => this.accounts.friendIds(id);
    this.moments = new Moments(state.storage, friends, (id) => this.faceOf(id), isEmoji);
    this.theatre = new Theatre(friends, state.storage, (id) => this.faceOf(id));
    this.matches = new Matches(
      state.storage,
      friends,
      (id) => this.faceOf(id),
      async (id) => (await this.storage.get<Profile>(`profile:${id}`))?.taste?.ids ?? [],
      (to, title, body, link, img) => void this.notify(to, "parties", title, body, link, { cat: "MATCH", img }).catch(() => {}),
    );
    this.game.onFinish = (r) => void this.gameDone(r);
  }

  /** titles whose scene is in the bucket (looked up again after an hour), in a new order each time */
  kept: { ids: string[]; at: number } | null = null;
  async keptClips(): Promise<string[]> {
    if (this.env.CLIPS && (!this.kept || Date.now() - this.kept.at > 3600_000)) {
      const ids: string[] = [];
      let cursor: string | undefined;
      for (let i = 0; i < 5; i++) {
        const l = await this.env.CLIPS.list({ prefix: "tt", cursor }).catch(() => null);
        if (!l) break;
        for (const o of l.objects) {
          const m = o.key.match(/^(tt\d{5,10})\.mp4$/);
          if (m && !CLIP_NOT.has(m[1])) ids.push(m[1]);
        }
        if (!l.truncated) break;
        cursor = l.cursor;
      }
      this.kept = { ids, at: Date.now() };
    }
    const a = [...(this.kept?.ids ?? [])];
    for (let i = a.length - 1; i > 0; i--) {
      const k = Math.floor(Math.random() * (i + 1));
      [a[i], a[k]] = [a[k], a[i]];
    }
    return a.slice(0, 600);
  }

  /** A game ended: it goes in the activity feed, and the people who'd care are dared to beat it. */
  async gameDone(r: { user: string; name: string; avatar?: string; mode: "daily" | "endless"; score: number; best: boolean; rank: number | null; crown?: "stole" | "took" | "kept" }) {
    if (r.score <= 0) return;
    // an endless run only makes news when it's their best yet
    if (r.mode === "endless" && !r.best) return;
    const feed = (await this.storage.get<Act[]>("feed")) ?? [];
    const day = new Date().toISOString().slice(0, 10);
    const id = `game:${r.user}:${r.mode}:${r.mode === "daily" ? day : "best"}`;
    const act: Act = { id, who: r.user, name: r.name, avatar: r.avatar, kind: "game", score: r.score, mode: r.mode, crown: r.crown, title: { id: "game", type: "game", name: r.mode === "daily" ? "Today's five" : "Endless" }, at: Date.now() };
    // (in the feed: a new best in Endless, or all five of the day at the first blink. The rest is only a nudge)
    if (gameNews(act)) await this.storage.put("feed", [act, ...feed.filter((x) => x.id !== id)].slice(0, FEED_MAX));
    // who hears: the people they've added, nobody else
    const to = new Set<string>(await this.accounts.friendIds(r.user));
    to.delete(r.user);
    const n = r.score.toLocaleString("en-US");
    const [title, body] = r.mode === "daily"
      ? [`${r.name} scored ${n} on today's five`, r.rank === 1 ? "Top of today's board. Think you can take it?" : "Think you can score higher?"]
      : [`${r.name} just set a new endless best: ${n}`, r.rank === 1 ? "The crown is theirs. Go take it back." : "Can you outlast them?"];
    for (const x of [...to].slice(0, 300)) void this.notify(x, "game", title, body, r.mode === "daily" ? "couch://play/daily" : "couch://play/endless", { from: r.user, fromName: r.name });
  }

  /** A get-together that happened is kept (the last 60), so people can look back on it. */
  async pastAdd(x: Past) {
    if (x.people.length < 2) return;
    const all = (await this.storage.get<Past[]>("parties:past")) ?? [];
    if (all.some((y) => y.id === x.id)) return;
    await this.storage.put("parties:past", [x, ...all].slice(0, 60));
  }
  /** the Discord server's owner runs the place (reads reports); asked of Discord, kept an hour */
  owner: { id: string; at: number } | null = null;
  /** couch's owner: OWNER_IDS if set, else the one remembered (learned once from the old server, then kept) */
  /** does this account have couch Pro? (what the star by a name says) */
  async hasPro(id: string): Promise<boolean> {
    const g = await this.access.get(id);
    return g?.status === "ok" && g.pro;
  }
  async isOwner(id: string): Promise<boolean> {
    const set = (this.env.OWNER_IDS ?? "").split(",").map((x) => x.trim()).filter(Boolean);
    if (set.length) return set.includes(id);
    if (!this.owner) {
      const kept = await this.storage.get<string>("owner:id");
      if (kept) this.owner = { id: kept, at: Date.now() };
    }
    if (!this.owner && this.env.GUILD_ID && this.env.DISCORD_BOT_TOKEN) {
      const r = await fetch(`https://discord.com/api/guilds/${this.env.GUILD_ID}`, { headers: { authorization: `Bot ${this.env.DISCORD_BOT_TOKEN}` } }).catch(() => null);
      const o = r?.ok ? String(((await r.json()) as any)?.owner_id ?? "") : "";
      if (o) {
        this.owner = { id: o, at: Date.now() };
        await this.storage.put("owner:id", o);
      }
    }
    return !!this.owner && this.owner.id === id;
  }

  /** one account joined into another: its access, and its library (the newer copy of each title wins) */
  async joinedInto(from: string, into: string) {
    await this.access.merge(from, into);
    await this.moments.gone(from, into);
    const a = await this.libIndex(from);
    const ids = Object.keys(a.ids);
    if (!ids.length) return;
    const x = await this.libIndex(into);
    for (let i = 0; i < ids.length; i += 100) {
      const chunk = ids.slice(i, i + 100);
      const [mine, theirs] = await Promise.all([
        this.storage.get<{ m: number; d: unknown }>(chunk.map((id) => `lib:${into}:${id}`)),
        this.storage.get<{ m: number; d: unknown }>(chunk.map((id) => `lib:${from}:${id}`)),
      ]);
      const puts: Record<string, unknown> = {};
      for (const id of chunk) {
        const t = theirs.get(`lib:${from}:${id}`);
        const m = mine.get(`lib:${into}:${id}`);
        if (!t || (m && m.m >= t.m)) continue;
        x.seq += 1;
        x.ids[id] = x.seq;
        puts[`lib:${into}:${id}`] = t;
      }
      if (Object.keys(puts).length) await this.storage.put(puts);
    }
    await this.storage.put(`libx:${into}`, x);
  }

  /** An account that's deleted: everything else that has them in it. (Its name, friends, reviews and lists
   *  went in social.ts, its library and phone just before this.) */
  async goneEverywhere(id: string) {
    this.theatre.drop(id, "gone");
    const st = this.storage;
    const g = await this.access.get(id);
    // (a no stays a no: deleting the account isn't a way round it. Only that is kept)
    if (g?.tok) await st.delete(`acctok:${g.tok}`);
    if (g && (g.status === "denied" || g.status === "revoked")) await this.access.forget(id, true);
    else await this.access.forget(id, false);
    // their bell on others, and others' on them
    for (const to of (await st.get<string[]>(`bell:${id}`)) ?? []) {
      const l = ((await st.get<string[]>(`bells:${to}`)) ?? []).filter((x) => x !== id);
      await st.put(`bells:${to}`, l);
    }
    await st.delete([`profile:${id}`, `favs:${id}`, `style:${id}`, `pfp:${id}`, `live:${id}`, `ple:${id}`, `bell:${id}`, `gu:${id}:daily`, `gu:${id}:endless`, `kp:${id}`]);
    const people = (await st.get<Record<string, Person>>("people")) ?? {};
    if (people[id]) {
      delete people[id];
      await st.put("people", people);
    }
    const feed = (await st.get<Act[]>("feed")) ?? [];
    if (feed.some((a) => a.who === id)) await st.put("feed", feed.filter((a) => a.who !== id));
    const parties = (await st.get<Party[]>("parties")) ?? [];
    if (parties.some((x) => x.host === id || x.rsvp[id])) {
      for (const x of parties) delete x.rsvp[id];
      await st.put("parties", parties.filter((x) => x.host !== id));
    }
    const past = (await st.get<Past[]>("parties:past")) ?? [];
    if (past.some((x) => x.people.some((y) => y.id === id))) await st.put("parties:past", past.map((x) => ({ ...x, people: x.people.filter((y) => y.id !== id) })).filter((x) => x.people.length > 1));
    await this.game.gone(id);
    await this.moments.gone(id);
    await this.matches.gone(id);
    this.members.delete(id);
    this.rooms.delete(id);
    this.frames.delete(id);
    this.devices.delete(id);
  }

  /** the real source (no /manifest.json): set on the dashboard; before that, the one the owner made midnite's */
  srcBase: { v: string | null; at: number } | null = null;
  async sourceBase(): Promise<string | null> {
    if (this.srcBase && Date.now() - this.srcBase.at < 60_000) return this.srcBase.v;
    let v = (await this.storage.get<string>("source:main")) ?? null;
    if (!v) {
      const id = await this.storage.get<string>("sources:crew");
      const l = id ? await this.storage.get<string>(`src:${id}`) : undefined;
      v = l ? l.replace(/\/manifest\.json$/, "") : null;
    }
    this.srcBase = { v, at: Date.now() };
    return v;
  }

  /** the owner hears someone asked to come in */
  async askedIn(id: string, name: string, note?: string) {
    const set = (this.env.OWNER_IDS ?? "").split(",").map((x) => x.trim()).filter(Boolean);
    const owners = set.length ? set : [this.owner?.id ?? (await this.storage.get<string>("owner:id")) ?? ""].filter(Boolean);
    for (const o of owners) await this.notify(o, "access", `${name} wants in`, note ? `\u201c${note.slice(0, 120)}\u201d` : "Open the dashboard to let them in", "https://midnite.club/admin").catch(() => {});
  }
  /** is this person in the Discord server? (asked of Discord, kept ten minutes) */
  members2 = new Map<string, { in: boolean; at: number }>();
  async inServer(id: string): Promise<boolean> {
    if (!/^\d+$/.test(id) || !this.env.GUILD_ID || !this.env.DISCORD_BOT_TOKEN) return false;
    const k = this.members2.get(id);
    if (k && Date.now() - k.at < 600_000) return k.in;
    const r = await fetch(`https://discord.com/api/guilds/${this.env.GUILD_ID}/members/${id}`, { headers: { authorization: `Bot ${this.env.DISCORD_BOT_TOKEN}` } });
    if (!r.ok && r.status !== 404) return k?.in ?? false;
    this.members2.set(id, { in: r.ok, at: Date.now() });
    if (this.members2.size > 5000) this.members2.clear();
    return r.ok;
  }
  /** Discord's own look for someone: banner and display-name style (an hour) */
  looks = new Map<string, { v: any; at: number }>();
  async discordLook(id: string): Promise<any> {
    const c = this.looks.get(id);
    if (c && Date.now() - c.at < 3600_000) return c.v;
    if (!this.env.DISCORD_BOT_TOKEN) return null;
    let v: any = null;
    try {
      const r = await fetch(`https://discord.com/api/users/${id}`, { headers: { authorization: `Bot ${this.env.DISCORD_BOT_TOKEN}` } });
      if (r.ok) {
        const u: any = await r.json();
        const st = u?.display_name_styles;
        v = {
          name: typeof (u?.global_name ?? u?.username) === "string" ? String(u.global_name ?? u.username).slice(0, 80) : undefined,
          banner: u?.banner ? `https://cdn.discordapp.com/banners/${id}/${u.banner}.png?size=1024` : undefined,
          bannerColor: typeof u?.accent_color === "number" ? "#" + u.accent_color.toString(16).padStart(6, "0") : undefined,
          nameStyle: st ? { font: num(st.font_id), effect: num(st.effect_id), colors: (Array.isArray(st.colors) ? st.colors : []).slice(0, 2).map((c: number) => "#" + num(c).toString(16).padStart(6, "0")) } : undefined,
        };
      }
    } catch {}
    this.looks.set(id, { v, at: Date.now() });
    return v;
  }

  /** a profile picture of their own (PUT { data: base64, type }), or back to the sign-in one (DELETE) */
  async setPicture(req: Request, who: Who, had: string | undefined, signInPic: string | undefined): Promise<Response> {
    let url: string | undefined;
    if (req.method === "PUT") {
      const b: any = await req.json().catch(() => ({}));
      const data = typeof b?.data === "string" ? b.data : "";
      if (!data || data.length > 2_800_000) return json({ error: "that picture is too big (2 MB at most)" }, 413);
      let bytes: Uint8Array;
      try {
        bytes = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
      } catch {
        return json({ error: "that isn't a picture" }, 400);
      }
      const is = (sig: number[], at = 0) => sig.every((x, i) => bytes[at + i] === x);
      const type = is([0xff, 0xd8, 0xff]) ? "image/jpeg" : is([0x89, 0x50, 0x4e, 0x47]) ? "image/png" : is([0x52, 0x49, 0x46, 0x46]) && is([0x57, 0x45, 0x42, 0x50], 8) ? "image/webp" : is([0x47, 0x49, 0x46, 0x38]) ? "image/gif" : "";
      if (!type) return json({ error: "use a JPG, PNG, WebP or GIF" }, 400);
      if (!this.env.CLIPS) return json({ error: "pictures aren't set up" }, 503);
      const ver = Date.now().toString(36);
      await this.env.CLIPS.put(`pfp/${who.id}/${ver}`, bytes, { httpMetadata: { contentType: type } });
      url = `https://midnite.club/p/${encodeURIComponent(who.id)}/${ver}`;
      await this.storage.put(`pfp:${who.id}`, url);
    } else {
      await this.storage.delete(`pfp:${who.id}`);
    }
    // the old one goes
    const old = had?.match(/\/p\/[^/]+\/([a-z0-9]+)$/)?.[1];
    if (old) await this.env.CLIPS?.delete(`pfp/${who.id}/${old}`).catch(() => {});
    // and every place that keeps a copy of their picture takes the new one
    const pic = url ?? signInPic;
    const people = (await this.storage.get<Record<string, Person>>("people")) ?? {};
    if (people[who.id]) {
      people[who.id].avatar = pic;
      await this.storage.put("people", people);
    }
    const acct = await this.storage.get<any>(`acct:${who.id}`);
    if (acct) {
      acct.avatar = pic;
      await this.storage.put(`acct:${who.id}`, acct);
    }
    return json({ avatar: pic ?? null, own: !!url });
  }

  /** keep the people index (who has a page) current. accent "" = clear it */
  async touchPerson(who: Who, accent?: string) {
    const people = (await this.storage.get<Record<string, Person>>("people")) ?? {};
    const prev = people[who.id];
    people[who.id] = { id: who.id, name: who.name, avatar: who.avatar, accent: accent === undefined ? prev?.accent : accent || undefined, at: Date.now() };
    await this.storage.put("people", people);
  }

  /** the lasting part (kept in the Durable Object's storage): favourites,
   *  reviews and ratings, and the crew's activity feed */
  async social(req: Request, url: URL, b: any, who: Who): Promise<Response | null> {
    const p = url.pathname;
    const title = (t: any) => {
      const id = str(t?.id, 100);
      if (!id || !/^[A-Za-z0-9:._-]+$/.test(id)) return null;
      return { id, type: str(t?.type, 20) ?? "movie", name: str(t?.name, 200) ?? id, poster: str(t?.poster, 500), background: str(t?.background, 500), logo: str(t?.logo, 500) };
    };
    if (p === "/v1/favs") {
      const key = `favs:${who.id}`;
      if (req.method === "GET") return json({ favs: (await this.storage.get<Fav[]>(key)) ?? [] });
      if (req.method === "PUT") {
        const favs: Fav[] = [];
        for (const f of Array.isArray(b?.favs) ? b.favs.slice(0, 500) : []) {
          const t = title(f);
          if (t) favs.push({ id: t.id, type: t.type, name: t.name, poster: t.poster, at: num(f.at) || Date.now() });
        }
        await this.storage.put(key, favs);
        return json({ ok: true });
      }
    }
    // ---- watch parties
    if (p === "/v1/parties" && req.method === "GET") {
      const now = Date.now();
      const every = (await this.storage.get<Party[]>("parties")) ?? [];
      const all = every.filter((x) => x.at > now - 4 * 3600_000);
      if (all.length !== every.length) {
        // (the ones that have been and gone: remembered with who said they'd come)
        for (const x of every.filter((y) => y.at <= now - 4 * 3600_000)) {
          const came = Object.entries(x.rsvp).filter(([, v]) => v.yes).map(([id, v]) => ({ id, name: v.name, avatar: v.avatar }));
          await this.pastAdd({ id: `party:${x.id}`, at: x.at, host: x.host, title: x.title, people: [{ id: x.host, name: x.hostName, avatar: x.hostAvatar }, ...came.filter((c) => c.id !== x.host)].slice(0, 13) });
        }
        await this.storage.put("parties", all);
      }
      // (an open party is only for the host's friends; and of who's coming, only people you've added are named)
      const fr = new Set(await this.accounts.friendIds(who.id));
      const mine = all
        // (only a host you've added: an invite from someone you haven't is never shown)
        .filter((x) => x.host === who.id || (fr.has(x.host) && (x.invited === "all" || x.invited.includes(who.id))))
        .map((x) => ({ ...x, rsvp: Object.fromEntries(Object.entries(x.rsvp).filter(([id]) => id === who.id || id === x.host || fr.has(id))) }));
      return json({ parties: mine.sort((a, b) => a.at - b.at) });
    }
    // the get-togethers you were at, newest first
    if (p === "/v1/parties/past" && req.method === "GET") {
      const all = (await this.storage.get<Past[]>("parties:past")) ?? [];
      const fr = new Set([who.id, ...(await this.accounts.friendIds(who.id))]);
      return json({ past: all.filter((x) => x.people.some((y) => y.id === who.id)).slice(0, 20).map((x) => ({ ...x, people: x.people.filter((y) => fr.has(y.id)) })) });
    }
    // the people you've watched with: what you watched together, and what each of you has seen and loved
    // (the app mixes the two tastes into "for you and X")
    if (p === "/v1/together" && req.method === "GET") {
      const all = ((await this.storage.get<Past[]>("parties:past")) ?? []).filter((x) => x.people.some((y) => y.id === who.id));
      const fr = new Set(await this.accounts.friendIds(who.id));
      const by = new Map<string, { id: string; name: string; avatar?: string; titles: Past["title"][]; n: number }>();
      for (const x of all) for (const y of x.people) {
        if (y.id === who.id || !fr.has(y.id)) continue;
        const e = by.get(y.id) ?? { id: y.id, name: y.name, avatar: y.avatar, titles: [], n: 0 };
        e.n++;
        if (x.title.id && !e.titles.some((t) => t.id === x.title.id)) e.titles.push(x.title);
        by.set(y.id, e);
      }
      const top = [...by.values()].sort((a, b) => b.n - a.n).slice(0, 4);
      const out = [];
      for (const e of top) {
        const prof = await this.storage.get<Profile>(`profile:${e.id}`);
        out.push({ ...e, titles: e.titles.slice(0, 12), seen: (prof?.taste?.ids ?? []).slice(0, 600), loved: (prof?.taste?.loved ?? []).slice(0, 12) });
      }
      return json({ with: out });
    }
    if (p === "/v1/party" && req.method === "POST") {
      const t = title(b?.title);
      const at = num(b?.at);
      if (!t || at < Date.now() - 5 * 60_000 || at > Date.now() + 90 * 86400_000) return json({ error: "pick a title and a time" }, 400);
      const invited = b?.invite === "all" ? "all" : (Array.isArray(b?.invite) ? b.invite : []).filter((x: unknown) => typeof x === "string" && PERSON.test(x)).slice(0, 50);
      const party: Party = {
        id: Math.random().toString(36).slice(2, 10),
        host: who.id,
        hostName: who.name,
        hostAvatar: who.avatar,
        title: { ...t, year: str(b?.title?.year, 10), runtime: str(b?.title?.runtime, 20) },
        videoId: str(b?.videoId, 200),
        at,
        note: str(b?.note, 140),
        invited,
        rsvp: { [who.id]: { yes: true, name: who.name, avatar: who.avatar } },
        created: Date.now(),
      };
      const now = Date.now();
      const list = ((await this.storage.get<Party[]>("parties")) ?? []).filter((x) => x.at > now - 4 * 3600_000).slice(-99);
      list.push(party);
      await this.storage.put("parties", list);
      // within eight hours (as long as a countdown may run): it starts ticking on their Lock Screen and in the Island
      if (at > Date.now() && at - Date.now() < 8 * 3600_000) {
        const hostFriends = await this.accounts.friendIds(who.id);
        const to = invited === "all" ? hostFriends : invited.filter((x: string) => hostFriends.includes(x)); // (only the host's friends hear of it)
        for (const x of [who.id, ...to.filter((y: string) => y !== who.id)].slice(0, 300)) {
          const l = await this.liveOf(x);
          if (!l.party) continue;
          const st = await livePush(this.env, l.party, {
            event: "start",
            "content-state": { at: appleDate(at), going: 1 },
            "stale-date": Math.floor(at / 1000) + 900,
            "attributes-type": "PartyAttributes",
            attributes: { partyId: party.id, title: t.name ?? "a film", host: who.name, metaId: t.id.match(/^tt\d+/)?.[0] ?? t.id, type: t.type },
            alert: { title: `${who.name} is hosting a watch party`, body: t.name ?? "a film" },
          }).catch(() => 0);
          if (st === 410 || st === 400) {
            l.party = undefined;
            await this.storage.put(`live:${x}`, l);
          }
        }
      }
      // the people asked along hear about it (everyone in the crew with a phone, when it's open to all)
      {
        const hostFriends = await this.accounts.friendIds(who.id);
        const to = invited === "all" ? hostFriends : invited.filter((x: string) => hostFriends.includes(x)); // (only the host's friends hear of it)
        for (const x of to.slice(0, 300)) if (x !== who.id) void this.notify(x, "parties", `${who.name} is hosting a watch party`, `${t.name ?? "a film"}: are you in?`, "couch://tab/home", { cat: "PARTY", party: party.id, img: t.poster ?? (/^tt\d+/.test(t.id) ? `https://images.metahub.space/poster/medium/${t.id.match(/^tt\d+/)![0]}/img` : undefined) }).catch(() => {});
      }
      return json({ party });
    }
    const pm2 = p.match(/^\/v1\/party\/([a-z0-9]{4,16})(\/rsvp)?$/);
    if (pm2) {
      const list = (await this.storage.get<Party[]>("parties")) ?? [];
      const party = list.find((x) => x.id === pm2[1]);
      if (!party) return json({ error: "that party's over" }, 404);
      if (pm2[2] && req.method === "POST") {
        if (party.invited !== "all" && !party.invited.includes(who.id) && party.host !== who.id) return json({ error: "not invited" }, 403);
        party.rsvp[who.id] = { yes: !!b?.yes, name: who.name, avatar: who.avatar };
        await this.storage.put("parties", list);
        return json({ party });
      }
      if (!pm2[2] && req.method === "DELETE") {
        if (party.host !== who.id) return json({ error: "only the host can call it off" }, 403);
        await this.storage.put("parties", list.filter((x) => x.id !== party.id));
        return json({ ok: true });
      }
    }

    // ---- profiles: everyone's page on the couch
    if (p === "/v1/profile" && req.method === "PUT") {
      const items = (a: unknown, max: number): PItem[] => {
        const out: PItem[] = [];
        for (const x of Array.isArray(a) ? a.slice(0, max) : []) {
          const t = title(x);
          if (!t) continue;
          const r = num((x as any).rating);
          const e = Array.isArray((x as any).eps) ? [num((x as any).eps[0]), num((x as any).eps[1])] as [number, number] : undefined;
          const pct = num((x as any).pct);
          out.push({ ...t, rating: r >= 1 && r <= 10 ? Math.round(r) : undefined, at: num((x as any).at) || undefined, eps: e, spot: str((x as any).spot, 24), pct: pct > 0 && pct <= 100 ? Math.round(pct) : undefined });
        }
        return out;
      };
      const stats: Record<string, number> = {};
      for (const k of ["movies", "shows", "episodes", "watching", "plan"]) stats[k] = Math.max(0, Math.round(num(b?.stats?.[k])));
      const follows: Follow[] = [];
      for (const f of Array.isArray(b?.follows) ? b.follows.slice(0, 60) : []) {
        const kind = f?.kind === "studio" ? "studio" : f?.kind === "person" ? "person" : null;
        const fid = num(f?.id);
        if (kind && fid > 0) follows.push({ kind, id: Math.round(fid), name: str(f?.name, 120) ?? "", img: str(f?.img, 500) });
      }
      const t = b?.taste;
      const tIds = (Array.isArray(t?.ids) ? t.ids : []).filter((x: unknown) => typeof x === "string" && /^tt\d{5,10}$/.test(x)).slice(0, 1000) as string[];
      const tRatings: Record<string, number> = {};
      for (const [k, v] of Object.entries(t?.ratings && typeof t.ratings === "object" ? t.ratings : {}).slice(0, 1000)) {
        const n = num(v);
        if (/^tt\d{5,10}$/.test(k) && n >= 1 && n <= 10) tRatings[k] = Math.round(n);
      }
      const taste: Taste = { ids: tIds, ratings: tRatings, loved: items(t?.loved, 60) };
      // (another of their apps may not send these: what isn't sent stays)
      const was = await this.storage.get<Profile>(`profile:${who.id}`);
      const source = b?.source === "simkl" ? "simkl" : "couch";
      // (the iPhone app sends what it has seen here; a Simkl page from the PC in the last few days is fuller: kept)
      if (source === "couch" && was?.source === "simkl" && Date.now() - (was.at ?? 0) < 3 * 86400_000) return json({ ok: true, kept: true });
      const prof: Profile = { watching: items(b?.watching, 30), recent: items(b?.recent, 30), plan: items(b?.plan, 30), list: Array.isArray(b?.list) ? items(b.list, 60) : was?.list, fan: typeof b?.fan === "string" ? str(b.fan, 30) : was?.fan, follows: Array.isArray(b?.follows) ? follows : (was?.follows ?? []), taste: t ? taste : (was?.taste ?? taste), stats, source, at: Date.now() };
      await this.storage.put(`profile:${who.id}`, prof);
      await this.touchPerson(who);
      return json({ ok: true });
    }
    // My List for their page (and whether others may see it), and the genre they watch most
    if (p === "/v1/profile/list" && req.method === "PUT") {
      const prof = (await this.storage.get<Profile>(`profile:${who.id}`)) ?? { watching: [], recent: [], plan: [], stats: {}, source: "couch" as const, at: Date.now() };
      const out: PItem[] = [];
      for (const x of Array.isArray(b?.list) ? b.list.slice(0, 60) : []) { const t = title(x); if (t) out.push(t); }
      if (Array.isArray(b?.list)) prof.list = out;
      if (typeof b?.fan === "string") prof.fan = str(b.fan, 30);
      await this.storage.put(`profile:${who.id}`, prof);
      if (typeof b?.open === "boolean") {
        const st = (await this.storage.get<Style>(`style:${who.id}`)) ?? {};
        st.list = b.open;
        await this.storage.put(`style:${who.id}`, st);
      }
      await this.touchPerson(who);
      return json({ ok: true, open: ((await this.storage.get<Style>(`style:${who.id}`)) ?? {}).list === true });
    }
    if (p === "/v1/profile/style" && req.method === "PUT") {
      // (one app sets the colour, another the banner: what isn't sent stays as it was)
      const prev = (await this.storage.get<Style>(`style:${who.id}`)) ?? {};
      const has = (k: string) => b && Object.prototype.hasOwnProperty.call(b, k);
      const accent = has("accent") || has("glow")
        ? (typeof b?.accent === "string" && /^#[0-9a-fA-F]{6}$/.test(b.accent) ? b.accent.toLowerCase() : undefined)
        : prev.accent;
      const style: Style = {
        accent,
        glow: has("glow") || has("accent") ? b?.glow !== false : prev.glow,
        banner: has("banner") ? (b.banner === "top" ? "top" : "discord") : prev.banner,
        list: has("list") ? b.list === true : prev.list,
      };
      await this.storage.put(`style:${who.id}`, style);
      await this.touchPerson(who, accent ?? "");
      return json({ ok: true, style });
    }
    if (p === "/v1/people" && req.method === "GET") {
      // (only you and the people you've added: nobody is listed to anyone who hasn't added them)
      const fr = new Set([who.id, ...(await this.accounts.friendIds(who.id))]);
      const people = Object.values((await this.storage.get<Record<string, Person>>("people")) ?? {}).filter((x) => fr.has(x.id)).sort((a, b) => b.at - a.at);
      // (the endless champion, for the crown by their picture: only when it's someone shown here)
      const champ = await this.game.champion();
      // (and who of them has Pro, for the star)
      const pro = (await Promise.all([...fr].map(async (id) => ((await this.hasPro(id)) ? id : "")))).filter(Boolean);
      return json({ people, champion: champ && fr.has(champ) ? champ : null, pro });
    }
    // display-name styles for a few people at once (names drawn in their font)
    if (p === "/v1/looks" && req.method === "GET") {
      const ids = (url.searchParams.get("ids") ?? "").split(",").filter((x) => /^[0-9]{5,25}$/.test(x)).slice(0, 40);
      const looks: Record<string, any> = {};
      await Promise.all(ids.map(async (id) => { looks[id] = (await this.discordLook(id))?.nameStyle ?? null; }));
      return json({ looks });
    }
    const pm = p.match(/^\/v1\/profile\/([A-Za-z0-9-]{3,40})$/);
    if (pm && req.method === "GET") {
      const id = pm[1];
      // (someone's page is for them and the people they've added)
      if (id !== who.id && !(await this.accounts.friendIds(who.id)).includes(id)) return json({ error: "not found" }, 404);
      const [prof, style, favs, people, feed] = await Promise.all([
        this.storage.get<Profile>(`profile:${id}`),
        this.storage.get<Style>(`style:${id}`),
        this.storage.get<Fav[]>(`favs:${id}`),
        this.storage.get<Record<string, Person>>("people"),
        this.storage.get<Act[]>("feed"),
      ]);
      const person = people?.[id];
      const look = await this.discordLook(id);
      const game = await this.game.card(id);
      // what they've earned, to wear on their page
      const badges: { key: string; label: string; symbol: string }[] = [];
      if (game.crown) badges.push({ key: "crown", label: "Endless champion", symbol: "crown.fill" });
      if (game.streak >= 3) badges.push({ key: "streak", label: `${game.streak}-day streak`, symbol: "flame.fill" });
      const st = prof?.stats ?? {};
      if ((st.movies ?? 0) >= 200) badges.push({ key: "films", label: "Film buff", symbol: "film.fill" });
      if ((st.episodes ?? 0) >= 1000) badges.push({ key: "binge", label: "Binge watcher", symbol: "tv.fill" });
      if (prof?.fan) badges.push({ key: "fan", label: `${prof.fan} fan`, symbol: "heart.fill" });
      // most watched of everyone on the couch
      const mine = (st.movies ?? 0) + (st.shows ?? 0);
      if (mine > 0 && people && Object.keys(people).length > 1) {
        let top = true;
        for (const k of Object.keys(people).slice(0, 80)) {
          if (k === id) continue;
          const o = (await this.storage.get<Profile>(`profile:${k}`))?.stats ?? {};
          if ((o.movies ?? 0) + (o.shows ?? 0) > mine) { top = false; break; }
        }
        if (top) badges.unshift({ key: "most", label: "Most watched", symbol: "trophy.fill" });
      }
      const open = style?.list === true || id === who.id;
      return json({
        id,
        look,
        name: person?.name,
        avatar: person?.avatar,
        game,
        badges,
        pro: await this.hasPro(id),
        profile: prof ? { ...prof, list: open ? prof.list ?? [] : undefined } : null,
        style: style ?? {},
        favs: (favs ?? []).slice(0, 30),
        activity: (feed ?? []).filter((a) => a.who === id).slice(0, 20),
      });
    }

    if (p === "/v1/activity") {
      if (req.method === "GET") {
        // (only what you and the people you've added did)
        const mine = new Set([who.id, ...(await this.accounts.friendIds(who.id))]);
        // (and of the games, only the last one worth telling: they crowded everything else out)
        let game = false;
        const feed = ((await this.storage.get<Act[]>("feed")) ?? []).filter((a) => mine.has(a.who) && (a.kind !== "game" || (gameNews(a) && !game && (game = true)))).slice(0, 60);
        // names as they are now; one that came through garbled ("â¿ mari â¿"
        // for "✿ mari ✿") is asked of Discord again
        const people = (await this.storage.get<Record<string, Person>>("people")) ?? {};
        const garbled = (n: string) => /[\u0080-\u009f]|â[\u0080-\u00bf]|Ã[\u0080-\u00bf]|ð/.test(n);
        const names = new Map<string, string>();
        let fixed = false;
        for (const a of feed) {
          if (!names.has(a.who)) {
            let n = people[a.who]?.name ?? a.name;
            if (garbled(n)) {
              const d = (await this.discordLook(a.who))?.name;
              if (d) {
                n = d;
                if (people[a.who]) { people[a.who].name = d; fixed = true; }
              }
            }
            names.set(a.who, n);
          }
          a.name = names.get(a.who) ?? a.name;
          a.avatar = people[a.who]?.avatar ?? a.avatar;
        }
        if (fixed) await this.storage.put("people", people);
        return json({ feed });
      }
      if (req.method === "POST") {
        const t = title(b?.title);
        const kind = b?.kind === "review" || b?.kind === "rating" || b?.kind === "finished" ? b.kind : null;
        if (!t || !kind) return json({ error: "bad activity" }, 400);
        const rating = Math.max(0, Math.min(10, Math.round(num(b?.rating)))) || undefined;
        const text = str(b?.text, 1200)?.trim() || undefined;
        if (kind === "review" && !text && !rating) return json({ error: "empty review" }, 400);
        const a: Act = { id: crypto.randomUUID(), who: who.id, name: who.name, avatar: who.avatar, kind: text ? "review" : kind, title: t, rating, text, at: Date.now() };
        let feed = (await this.storage.get<Act[]>("feed")) ?? [];
        // one line per person per title: a newer word replaces the older one
        // (a bare "finished" doesn't replace a review)
        const old = feed.find((x) => x.who === who.id && x.title.id === t.id);
        if (old && kind === "finished" && old.kind !== "finished") return json({ ok: true });
        feed = feed.filter((x) => !(x.who === who.id && x.title.id === t.id));
        if (kind === "finished" && old?.rating) a.rating = old.rating;
        feed.unshift(a);
        await this.storage.put("feed", feed.slice(0, FEED_MAX));
        if (a.kind !== "finished") {
          const rk = `rev:${t.id}`;
          const revs = ((await this.storage.get<Act[]>(rk)) ?? []).filter((x) => x.who !== who.id);
          revs.unshift(a);
          await this.storage.put(rk, revs.slice(0, 200));
        }
        return json({ ok: true, id: a.id });
      }
    }
    const m = p.match(/^\/v1\/reviews\/([A-Za-z0-9:._-]{1,100})$/);
    if (m) {
      const rk = `rev:${m[1]}`;
      if (req.method === "GET") {
        // (couch from before asks here: the same rule as everywhere, only yours and the people you've added)
        const mine = new Set([who.id, ...(await this.accounts.friendIds(who.id))]);
        return json({ reviews: ((await this.storage.get<Act[]>(rk)) ?? []).filter((x) => mine.has(x.who)) });
      }
      if (req.method === "DELETE") {
        await this.storage.put(rk, ((await this.storage.get<Act[]>(rk)) ?? []).filter((x) => x.who !== who.id));
        const feed = (await this.storage.get<Act[]>("feed")) ?? [];
        await this.storage.put("feed", feed.filter((x) => !(x.who === who.id && x.title.id === m[1] && x.kind !== "finished")));
        return json({ ok: true });
      }
    }
    return null;
  }

  sweep() {
    const now = Date.now();
    for (const [k, m] of this.members) if (now - m.at > STALE_MS) { this.members.delete(k); this.endAsks(k); }
    for (const [k, a] of this.asks) if (now - a.at > ASK_TTL) this.asks.delete(k);
    for (const [k, r] of this.rooms) {
      const h = this.members.get(k);
      if (isOver(r, h ? { at: h.at, metaId: str(h.watching?.metaId, 100) } : null, now)) this.endRoom(k);
    }
    for (const k of this.frames.keys()) if (!this.members.get(k)?.watching) this.frames.delete(k);
  }

  /** everyone on the couch someone is on (host and guests), or just them */
  partyOf(id: string): string[] {
    // (and in The Theatre, whoever's at the same film)
    return [...new Set([...party(this.rooms.values(), id, Date.now()), ...this.theatre.company(id)])];
  }

  /** wrong access codes, per account */
  private codeTries = new Map<string, { n: number; at: number }>();

  /** couches are kept in storage too: a deploy (or a move to another machine) restarts
   *  the server, and everyone's app picks its couch up again instead of being thrown off */
  private savedAt = 0;
  private saving: Promise<void> | null = null;
  saveRooms(soon = true) {
    if (this.saving || (!soon && Date.now() - this.savedAt < 10_000)) return;
    this.saving = (async () => {
      await new Promise((f) => setTimeout(f, soon ? 50 : 0));
      this.saving = null;
      this.savedAt = Date.now();
      // (the host's subtitle file stays out: it's big, and they can put it on again)
      const out = [...this.rooms.values()].filter((r) => r.guests.length || r.web).map((r) => ({ ...r, subs: undefined, reacts: undefined, cmds: undefined }));
      await this.storage.put("rooms", out);
    })().catch(() => {});
  }
  async loadRooms() {
    const kept = (await this.storage.get<Room[]>("rooms")) ?? [];
    for (const r of kept) {
      // (a browser guest's line can't be picked up again: they open the link anew)
      r.guests = r.guests.filter((g) => !g.startsWith("web-"));
      this.rooms.set(r.host, r);
      if (r.web) this.webCodes.set(r.web.code, r.host);
    }
  }
  /** a guest was heard from: they're still on the couch */
  sawGuest(r: Room | null | undefined, id: string) {
    if (!r || !r.guests.includes(id)) return;
    (r.seen ??= {})[id] = Date.now();
  }

  /** watch together: asking, answering, and the host's playback for guests */
  async together(req: Request, url: URL, b: any, who: Who): Promise<Response | null> {
    const okId = (v: unknown) => {
      const id = str(v, 40);
      return id && /^[A-Za-z0-9_-]+$/.test(id) ? id : null;
    };
    const p = url.pathname;
    // ask to join someone's couch
    if (req.method === "POST" && p === "/v1/ask") {
      const from = who.id, to = okId(b?.to);
      if (!from || !to || from === to) return json({ error: "bad ask" }, 400);
      // you don't have to be watching anything yourself to ask
      const me = this.members.get(from) ?? { name: who.name, avatar: who.avatar };
      // (watching on someone else's couch: that couch's host is the one who's asked)
      const on = couchOf(this.rooms.values(), to, Date.now());
      const host = on && on.host !== to && on.host !== from ? on.host : to;
      const them = this.members.get(to);
      // only someone you've added, and only a couch where you know everyone on it
      const fr = new Set(await this.accounts.friendIds(from));
      if (!fr.has(to) || !them?.watching) return json({ error: "they're not watching anything right now" }, 409);
      // (host or guest: everyone on that couch, not just whose card it is)
      if (this.partyOf(to).some((g) => g !== from && g !== to && !fr.has(g))) return json({ error: "that couch is private" }, 403);
      for (const a of this.asks.values()) if (a.from === from && a.to === host && a.status === "pending") return json({ id: a.id });
      // (one ask at a time: an older one to someone else is withdrawn)
      for (const a of this.asks.values()) if (a.from === from && a.status === "pending") a.status = "ended";
      const id = crypto.randomUUID();
      // the ask is for what they're on right now: a different title later can't take it
      this.asks.set(id, { id, from, fromName: me.name, fromAvatar: me.avatar, to: host, via: host === to ? undefined : to, at: Date.now(), status: "pending", metaId: str(them.watching.metaId, 100), title: str(them.watching.name, 200) ?? str(them.watching.title, 200) });
      return json({ id });
    }
    let m = p.match(/^\/v1\/inbox\/([A-Za-z0-9_-]{1,40})$/);
    if (req.method === "GET" && m) {
      const asks = [...this.asks.values()].filter((a) => a.to === who.id && a.status === "pending");
      // (and who's asking them to come to The Theatre)
      return json({ asks, theatre: await this.theatre.asked(who.id) });
    }
    m = p.match(/^\/v1\/ask\/([0-9a-f-]{36})$/);
    if (m) {
      const a = this.asks.get(m[1]);
      if (!a) return json({ status: "gone" });
      if (req.method === "GET") return json({ status: a.status });
      // the asker changed their mind: it's gone from the host's screen too
      if (req.method === "DELETE") {
        if (who.id !== a.from) return json({ error: "not yours" }, 403);
        this.asks.delete(a.id);
        return json({ ok: true });
      }
      if (req.method === "POST") {
        if (who.id !== a.to) return json({ error: "not yours" }, 403);
        if (a.status !== "pending") return json({ error: "that ask ran out", gone: true }, 409);
        // the host has moved to another title since: this ask was for the old one
        const nowOn = str(b?.metaId, 100) ?? str(this.members.get(a.to)?.watching?.metaId, 100);
        if (b?.accept && a.metaId && nowOn && nowOn !== a.metaId) {
          a.status = "ended";
          return json({ error: "they asked while you were on something else", moved: true }, 409);
        }
        a.status = b?.accept ? "accepted" : "declined";
        a.at = Date.now();
        if (a.status === "accepted") {
          // (someone they don't know got on in the meantime: still private)
          const fr = new Set(await this.accounts.friendIds(a.from));
          if (this.partyOf(a.to).some((g) => g !== a.from && !fr.has(g))) {
            a.status = "ended";
            return json({ error: "someone on that couch hasn't added them", private: true }, 409);
          }
          const host = this.members.get(a.to);
          const r = this.rooms.get(a.to) ?? { host: a.to, metaId: str(host?.watching?.metaId, 100) ?? "", type: str(host?.watching?.type, 20) ?? "", videoId: "", pos: host?.pos ?? 0, paused: !!host?.paused, at: Date.now(), guests: [] };
          if (!r.guests.includes(a.from)) r.guests.push(a.from);
          this.rooms.set(a.to, r);
          this.sawGuest(r, a.from);
          if (a.via) (r.via ??= {})[a.from] = a.via;
          else if (r.via) delete r.via[a.from];
          this.saveRooms();
          this.roster(a.to);
        }
        return json({ ok: true });
      }
    }
    // the host's player reports here about once a second while it has guests
    if (req.method === "PUT" && p === "/v1/room") {
      const r = this.rooms.get(who.id);
      if (!r || !r.guests.length) return json({ error: "no room" }, 404);
      // the live line is newer and exact: the 1/s report only fills in when it's quiet
      const live = r.wsAt && Date.now() - r.wsAt < 4000;
      if (!live) Object.assign(r, {
        metaId: str(b.metaId, 100) ?? r.metaId,
        type: str(b.type, 20) ?? r.type,
        videoId: str(b.videoId, 200) ?? r.videoId,
        title: str(b.title, 200),
        pos: num(b.pos),
        paused: !!b.paused,
        shared: !!b.shared,
        stalled: !!b.stalled,
        at: Date.now() - Math.max(0, Math.min(1500, num(b.lag))),
      });
      if (!live) this.pushRoom(who.id);
      this.saveRooms(false);
      // hand the host whatever the guests asked for since last time
      const cmds = r.cmds ?? [];
      r.cmds = [];
      return json({ guests: r.guests.map((g) => this.face(g)?.name ?? "someone"), cmds });
    }
    // friends without couch: a link that plays the host's stream in a browser, in step
    if (p === "/v1/room/web" && req.method === "PUT") {
      const hls = str(b?.hls, 2000);
      if (!hls || !/^https:\/\//.test(hls)) return json({ error: "no stream" }, 400);
      const host = this.members.get(who.id);
      const r = this.rooms.get(who.id) ?? { host: who.id, metaId: str(b?.metaId, 100) ?? str(host?.watching?.metaId, 100) ?? "", type: str(b?.type, 20) ?? "", videoId: str(b?.v, 200) ?? "", pos: num(b?.pos), paused: !!b?.paused, at: Date.now(), guests: [] };
      const code = r.web?.code ?? Array.from(crypto.getRandomValues(new Uint8Array(8)), (x) => "abcdefghjkmnpqrstuvwxyz23456789"[x % 31]).join("");
      r.web = { code, hls, v: str(b?.v, 200) ?? r.videoId, title: str(b?.title, 200), poster: str(b?.poster, 500), bg: str(b?.background, 500) };
      this.rooms.set(who.id, r);
      this.webCodes.set(code, who.id);
      // (a new episode: the browsers pick up the new stream)
      this.toGuests(who.id, { k: "web", v: r.web.v });
      return json({ code, link: `https://midnite.club/w/${code}` });
    }
    if (p === "/v1/room/web" && req.method === "DELETE") {
      const r = this.rooms.get(who.id);
      if (r?.web) {
        this.webCodes.delete(r.web.code);
        const s = this.socks.get(who.id);
        for (const [ws, g] of s?.guests ?? []) {
          if (!g.startsWith("web-")) continue;
          try {
            ws.send(JSON.stringify({ k: "hostleft", name: who.name }));
            ws.close(1000, "ended");
          } catch {}
        }
        r.web = undefined;
      }
      return json({ ok: true });
    }
    // the host's own subtitle file: kept with the room (for this episode) and offered to every guest
    if (req.method === "PUT" && p === "/v1/room/subs") {
      const r = this.rooms.get(who.id);
      if (!r) return json({ error: "no room" }, 404);
      const text = typeof b?.text === "string" ? b.text : "";
      if (!text.trim() || text.length > 600_000) return json({ error: text ? "that file's too big to share" : "empty file" }, 400);
      const name = (str(b?.name, 80) ?? "subtitles").replace(/[\r\n]/g, " ");
      r.subs = { n: (r.subs?.n ?? 0) + 1, v: r.videoId, name, text };
      this.toGuests(who.id, { k: "subs", n: r.subs.n, v: r.subs.v, name, from: who.name });
      return json({ ok: true, n: r.subs.n });
    }
    m = p.match(/^\/v1\/room\/([A-Za-z0-9_-]{1,40})\/subs$/);
    if (m && req.method === "GET") {
      const r = roomFor(this.rooms, m[1], who.id);
      if (!r) return json({ error: "not in this room" }, 403);
      if (!r.subs || r.subs.v !== r.videoId) return json({ error: "no subtitles" }, 404);
      return json({ n: r.subs.n, name: r.subs.name, text: r.subs.text });
    }
    // a guest steering, when the host lets everyone control
    m = p.match(/^\/v1\/room\/([A-Za-z0-9_-]{1,40})\/cmd$/);
    if (m && req.method === "POST") {
      const r = roomFor(this.rooms, m[1], who.id);
      if (!r || !r.guests.includes(who.id)) return json({ error: "not in this room" }, 403);
      if (!(r.shared || r.remote?.includes(who.id))) return json({ error: "the host has the remote" }, 403);
      const action = b?.action === "pause" || b?.action === "play" || b?.action === "seek" ? b.action : null;
      if (!action) return json({ error: "bad command" }, 400);
      r.cmds = [...(r.cmds ?? []).slice(-10), { from: who.id, name: who.name, action, pos: action === "seek" ? num(b.pos) : undefined, at: Date.now() }];
      return json({ ok: true });
    }
    // reactions in watch together: anyone in the room sends, everyone polls
    m = p.match(/^\/v1\/react\/([A-Za-z0-9_-]{1,40})$/);
    if (m) {
      const r = roomFor(this.rooms, m[1], who.id);
      if (!r) return json({ reactions: [] });
      this.sawGuest(r, who.id);
      const now = Date.now();
      r.reacts = (r.reacts ?? []).filter((x) => now - x.at < 20_000);
      if (req.method === "POST") {
        // couch chat: a line of text rides the same way as a reaction
        const text = typeof b?.text === "string" ? b.text.replace(/\s+/g, " ").trim().slice(0, 200) : "";
        const emoji = text ? "💬" : REACTIONS.includes(b?.emoji) || isEmoji(b?.emoji) ? b.emoji : null;
        if (!emoji) return json({ error: "bad reaction" }, 400);
        const mine = r.reacts.filter((x) => x.who === who.id && now - x.at < 3000).length;
        if (mine >= 20) return json({ ok: true }); // easy there
        r.reacts.push({ n: ++this.reactN, who: who.id, name: who.name, avatar: who.avatar, emoji, text: text || undefined, at: now });
        return json({ ok: true });
      }
      const since = Number(url.searchParams.get("since") ?? 0) || 0;
      // who's on this couch (so everyone can see who they're watching with)
      const people = [r.host, ...r.guests].map((id) => {
        const mm = this.face(id);
        return { id, name: mm?.name ?? "someone", avatar: mm?.avatar, host: id === r.host };
      });
      return json({ reactions: r.reacts.filter((x) => x.n > since), last: this.reactN, people });
    }
    m = p.match(/^\/v1\/room\/([A-Za-z0-9_-]{1,40})(?:\/([A-Za-z0-9_-]{1,40}))?$/);
    if (m) {
      // (only for the people on it: nobody else gets to know who's watching what with whom)
      const r = roomFor(this.rooms, m[1], who.id);
      if (req.method === "GET") {
        if (!r || !r.videoId) return json({ room: null });
        this.sawGuest(r, who.id);
        // where the host is right now, by the server's clock (just what a guest's player needs)
        const { subs, web, reacts, cmds, seen, via, drift, buf, ...out } = r;
        return json({ room: { ...out, now: this.roomNow(r) } });
      }
      if (req.method === "DELETE") {
        // a guest leaves, or the host ends it
        if (r && m[2] && m[2] === who.id) this.dropGuest(r.host, who.id, false);
        else if (r && r.host === who.id) this.endRoom(who.id);
        return json({ ok: true });
      }
    }
    return null;
  }

  async fetch(req: Request): Promise<Response> {
    const url = new URL(req.url);
    this.sweep();
    // a Discord card (public): stored in pieces (storage values are small)
    const artGet = url.pathname.match(/^\/art\/([A-Za-z0-9_.-]{1,80})\.gif$/);
    if (artGet) {
      const meta = await this.storage.get<{ n: number; at: number }>(`art:${artGet[1]}`);
      if (!meta) return new Response("no card", { status: 404 });
      const parts = await this.storage.get<ArrayBuffer>(Array.from({ length: meta.n }, (_, i) => `art:${artGet[1]}:${i}`));
      const out = new Uint8Array(Array.from(parts.values()).reduce((n, b) => n + b.byteLength, 0));
      let o = 0;
      for (let i = 0; i < meta.n; i++) {
        const b = new Uint8Array(parts.get(`art:${artGet[1]}:${i}`) ?? new ArrayBuffer(0));
        out.set(b, o);
        o += b.byteLength;
      }
      return new Response(out, { headers: { "content-type": "image/gif", "cache-control": "public, max-age=604800" } });
    }
    // a browser link: what to play (public: the code is the key)
    const wInfo = url.pathname.match(/^\/internal\/w\/([a-z0-9]{6,16})(\/ws)?$/);
    if (wInfo) {
      if (wInfo[2]) return this.openWebLine(wInfo[1], (url.searchParams.get("name") ?? "a friend").slice(0, 30).replace(/[<>]/g, "") || "a friend");
      const hostId = this.webCodes.get(wInfo[1]);
      const r = hostId ? this.rooms.get(hostId) : undefined;
      if (!hostId || !r?.web || r.web.code !== wInfo[1]) return json({ error: "that link has ended" }, 404);
      return json({ hls: r.web.hls, v: r.web.v, title: r.web.title ?? r.title ?? "", poster: r.web.poster, bg: r.web.bg, host: this.face(hostId)?.name ?? "your friend" });
    }
    // from the worker only (it never forwards /internal/ from outside)
    if (url.pathname === "/internal/account") {
      const b: any = await req.json().catch(() => ({}));
      // (who's in, and with Pro, is the dashboard's say; the picture they chose wins)
      const out = async (a: { id: string; name: string; handle?: string; avatar?: string }, token: string | undefined, via?: string) => {
        const avatar = (await this.storage.get<string>(`pfp:${a.id}`)) ?? a.avatar;
        const g = await this.access.check(a.id, a.name, avatar, via);
        return json({ id: a.id, name: a.name, handle: a.handle, avatar, token, access: g.status, pro: g.pro, owner: await this.isOwner(a.id) });
      };
      if (b.op === "google" && typeof b.sub === "string") {
        const { account, token } = await this.accounts.googleSignIn(b.sub, typeof b.name === "string" ? b.name : null);
        return out(await this.accounts.resolve(account), token, "google");
      }
      if (b.op === "apple" && typeof b.sub === "string") {
        const { account, token } = await this.accounts.appleSignIn(b.sub, typeof b.name === "string" ? b.name : null, typeof b.refresh === "string" ? b.refresh : null);
        return out(await this.accounts.resolve(account), token, "apple");
      }
      const a = b.op === "token" && typeof b.token === "string" ? await this.accounts.byToken(b.token) : null;
      return a ? out(a, undefined) : json({ error: "gone" }, 404);
    }
    // the old Discord sign-in (older apps): in or not, from the dashboard
    if (url.pathname === "/internal/access") {
      const b: any = await req.json().catch(() => ({}));
      const id = String(b.id ?? "");
      if (!id) return json({ status: "none", pro: false });
      return json(await this.access.check(id, typeof b.name === "string" ? b.name : undefined, typeof b.avatar === "string" ? b.avatar : undefined, "discord"));
    }
    // the web sign-in's hand-off to a waiting app: kept 5 minutes, read once
    if (url.pathname === "/internal/weblogin") {
      if (req.method === "PUT") {
        const b: any = await req.json().catch(() => ({}));
        if (typeof b.n === "string" && typeof b.account === "string") await this.storage.put(`wl:${b.n}`, { account: b.account, at: Date.now() });
        return json({ ok: true });
      }
      const n = url.searchParams.get("n") ?? "";
      const v = await this.storage.get<{ account: string; at: number }>(`wl:${n}`);
      if (!v || Date.now() - v.at > 300_000) return json({ waiting: true });
      await this.storage.delete(`wl:${n}`);
      return json({ account: v.account });
    }
    // couch's source for one person's key: the real link never leaves the server
    if (url.pathname === "/internal/source") {
      const g = await this.access.byKey(url.searchParams.get("k") ?? "");
      const base = g ? await this.sourceBase() : null;
      return base ? json({ base }) : json({ error: "no access" }, 403);
    }
    if (url.pathname === "/internal/ios-access" && req.method === "POST") {
      const b: any = await req.json().catch(() => ({}));
      const email = String(b.email ?? "").slice(0, 254);
      const ip = String(b.ip ?? "").slice(0, 64);
      // (five a minute-ish per address, so the list can't be flooded)
      const rk = `iosip:${ip}`;
      const recent = ((await this.storage.get<number[]>(rk)) ?? []).filter((t) => Date.now() - t < 3600_000);
      if (ip && recent.length >= 5) return json({ error: "too many tries. wait a bit and try again" }, 429);
      if (ip) await this.storage.put(rk, [...recent, Date.now()]);
      const k = `iosreq:${email}`;
      const had = await this.storage.get<{ at: number; n: number; invited?: number }>(k);
      if (!had && (await this.storage.list({ prefix: "iosreq:", limit: 2000 })).size >= 2000) return json({ error: "the list is full for now" }, 503);
      await this.storage.put(k, { at: had?.at ?? Date.now(), n: (had?.n ?? 0) + 1, invited: had?.invited });
      // straight into couch's TestFlight group (Apple emails the invite); then anyone still waiting from before
      if (testflightReady(this.env)) {
        const go = async (addr: string) => {
          if (!(await inviteToTestFlight(this.env, addr))) return false;
          const v = await this.storage.get<{ at: number; n: number; invited?: number }>(`iosreq:${addr}`);
          if (v) await this.storage.put(`iosreq:${addr}`, { ...v, invited: Date.now() });
          return true;
        };
        if (await go(email)) {
          const waiting = [...(await this.storage.list<{ invited?: number }>({ prefix: "iosreq:", limit: 2000 }))].filter(([kk, v]) => !v.invited && kk !== k).slice(0, 10);
          for (const [kk] of waiting) await go(kk.slice(7));
        }
      }
      return json({ ok: true });
    }
    if (url.pathname === "/internal/list") {
      const l = await this.accounts.publicList(url.searchParams.get("id") ?? "");
      return l ? json(l) : json({ error: "gone" }, 404);
    }
    if (url.pathname === "/internal/src") {
      const link = await this.storage.get<string>(`src:${url.searchParams.get("id") ?? ""}`);
      return link ? json({ link }) : json({ error: "gone" }, 404);
    }
    if (url.pathname === "/internal/book") return json({ book: await book(this.storage, this.env.TMDB_KEY, url.searchParams.get("id") ?? "", this.env.CLIPS) });
    if (url.pathname === "/internal/extras") return json(await extras(this.storage, this.env.TMDB_KEY, url.searchParams.get("type") ?? "movie", url.searchParams.get("id") ?? ""));
    if (url.pathname === "/internal/arabic") return json(await new Rows(this.storage, this.env.TMDB_KEY).arabic());
    if (url.pathname === "/internal/rows") return json(await new Rows(this.storage, this.env.TMDB_KEY).get(url.searchParams.get("cc") ?? "US"));
    if (url.pathname === "/internal/game-upcoming") return json({ ids: await this.game.upcoming() });
    if (url.pathname === "/internal/game-clip") {
      const c = await this.game.clipOf(url.searchParams.get("g") ?? "", Number(url.searchParams.get("n")), url.searchParams.get("u") ?? "");
      return c ? json(c) : json({ error: "gone" }, 404);
    }
    let who: Who;
    try {
      const raw = req.headers.get("x-who") ?? "";
      who = JSON.parse(raw.startsWith("%7B") ? decodeURIComponent(raw) : raw);
    } catch {
      return json({ error: "sign in again" }, 401);
    }
    // a picture they chose themselves wins over Discord's everywhere
    const ownPic = await this.storage.get<string>(`pfp:${who.id}`);
    const signInPic = who.avatar;
    if (ownPic) who.avatar = ownPic;
    if (url.pathname === "/v1/me/avatar" && (req.method === "PUT" || req.method === "DELETE")) return this.setPicture(req, who, ownPic, signInPic);
    // the scenes game; people with an account (Discord or couch) go on the leaderboards
    // (with the scenes couch already keeps: those play without asking ClipCafe for anything)
    if (url.pathname === "/v1/game/feed" && req.method === "GET" && !this.env.CLIPS_PAUSED) {
      const r: any = await (await this.game.handle(req, url, who, false, who.pro !== false, false)).json();
      return json({ ...r, kept: who.pro === false ? [] : await this.keptClips() }, 200, { "cache-control": "no-store" });
    }
    if (url.pathname.startsWith("/v1/game/")) return this.game.handle(req, url, who, /^\d+$/.test(who.id) || (who.id.startsWith("ap-") || who.id.startsWith("go-")), who.pro !== false, !!this.env.CLIPS_PAUSED);
    // ---- access: asking to come in, couch's source, and the owner's dashboard
    if (url.pathname === "/v1/me/access") {
      if (who.id === "app-review") return json({ status: "ok", pro: true });
      if (!/^\d+$/.test(who.id) && !who.id.startsWith("ap-") && !who.id.startsWith("go-")) return json({ error: "sign in first" }, 401);
      if (req.method === "POST") {
        const b: any = await req.json().catch(() => ({}));
        const note = typeof b.note === "string" ? b.note.trim().replace(/[<>]/g, "").slice(0, 300) : "";
        // App Review's code (in their notes): in at once, on the demo source only
        if (typeof b.code === "string" && b.code.trim()) {
          const want = this.env.REVIEW_CODE ?? "";
          const enc = new TextEncoder();
          const [x, y] = await Promise.all([crypto.subtle.digest("SHA-256", enc.encode(b.code.trim())), crypto.subtle.digest("SHA-256", enc.encode(want))]);
          // (a handful of tries an hour each: it can't be guessed)
          const tries = this.codeTries.get(who.id);
          const t = tries && Date.now() - tries.at < 3600_000 ? tries : { n: 0, at: Date.now() };
          this.codeTries.set(who.id, { n: t.n + 1, at: t.at });
          if (t.n >= 8) return json({ error: "too many tries. try again in an hour" }, 429);
          if (!want || !new Uint8Array(x).every((v, i) => v === new Uint8Array(y)[i])) return json({ error: "that code didn't work" }, 403);
          await this.access.review(who.id, who.name);
          return json({ status: "ok", pro: true });
        }
        const via = who.id.startsWith("ap-") ? "apple" : who.id.startsWith("go-") ? "google" : "discord";
        const r = await this.access.ask(who.id, who.name, who.avatar, note, via);
        if (r.fresh) await this.askedIn(who.id, who.name, note);
        return json({ status: r.status, pro: false });
      }
      const g = await this.access.get(who.id);
      return json({ status: g?.status ?? "none", pro: g?.status === "ok" && g.pro });
    }
    // your source: couch's own address with your key (App Review gets the demo)
    if (url.pathname === "/v1/me/source" && req.method === "GET") {
      if (who.id === "app-review") return json({ url: "https://midnite.club/demo/manifest.json", name: "couch demo" });
      const g = await this.access.get(who.id);
      if (g?.status === "ok" && g.review) return json({ url: "https://midnite.club/demo/manifest.json", name: "couch demo" });
      if (g?.status !== "ok" || !g.tok) return json({ error: "no access yet", status: g?.status ?? "none" }, 403);
      if (!(await this.sourceBase())) return json({ error: "no source set yet" }, 503);
      return json({ url: `https://midnite.club/s/${g.tok}/manifest.json`, name: "midnite" });
    }
    if (url.pathname.startsWith("/v1/admin/")) {
      if (!(await this.isOwner(who.id))) return json({ error: "not yours" }, 403);
      if (req.method === "GET" && url.pathname === "/v1/admin/people") {
        const all = await this.access.all();
        return json({ people: all.map(({ tok, ...g }) => ({ ...g, owner: false })), source: !!(await this.sourceBase()) });
      }
      if (req.method === "POST" && url.pathname === "/v1/admin/decide") {
        const b: any = await req.json().catch(() => ({}));
        const id = typeof b.id === "string" ? b.id : "";
        if (!id || id === who.id) return json({ error: id ? "that's you" : "who?" }, 400);
        const status = ["ok", "denied", "revoked"].includes(b.status) ? b.status : undefined;
        const g = await this.access.decide(id, { status, pro: typeof b.pro === "boolean" ? b.pro : undefined });
        if (!g) return json({ error: "they haven't asked" }, 404);
        if (status === "ok") await this.notify(id, "access", "You're in", "couch is ready. Open it to start watching", "couch://").catch(() => {});
        const { tok, ...out } = g;
        return json({ person: out });
      }
      // the source everyone with access gets (never shown back, only whether it's set)
      if (req.method === "POST" && url.pathname === "/v1/admin/source") {
        const b: any = await req.json().catch(() => ({}));
        const link = typeof b.link === "string" ? b.link.trim().replace(/^stremio:\/\//i, "https://").replace(/\/manifest\.json$/, "") : "";
        if (!/^https:\/\/[^\s]{8,3000}$/.test(link)) return json({ error: "that isn't a source link (it starts with https://)" }, 400);
        await this.storage.put("source:main", link);
        this.srcBase = { v: link, at: Date.now() };
        return json({ ok: true });
      }
      return json({ error: "not here" }, 404);
    }
    // couch accounts and friends (for everyone signed in, couchers or not)
    if (url.pathname.startsWith("/v1/me/")) {
      const r = await this.accounts.handle(req, url.pathname.slice("/v1/me".length), who);
      // (an account deleted: its library and notification records go with it)
      if (r?.ok && req.method === "DELETE" && url.pathname === "/v1/me/account") {
        const x = await this.libIndex(who.id);
        const keys = [...Object.keys(x.ids).map((id) => `lib:${who.id}:${id}`), `libx:${who.id}`, `push:${who.id}`, `bells:${who.id}`];
        for (let i = 0; i < keys.length; i += 100) await this.storage.delete(keys.slice(i, i + 100));
        this.libx.delete(who.id);
        await this.goneEverywhere(who.id);
      }
      if (r) return r;
    }

    const line = url.pathname.match(/^\/v1\/room\/([A-Za-z0-9_-]{1,40})\/ws$/);
    if (line && req.headers.get("upgrade") === "websocket") return this.openLine(line[1], who);
    // The Theatre: your line into it, and which of your friends are in there
    if (url.pathname === "/v1/theatre/ws" && req.headers.get("upgrade") === "websocket") return this.theatre.open(who);
    if (req.method === "POST" && (url.pathname === "/v1/theatre/ask" || url.pathname === "/v1/theatre/answer")) {
      const b: any = await req.json().catch(() => null);
      if (url.pathname.endsWith("answer")) return json({ ok: await this.theatre.answer(who, str(b?.id, 40) ?? "", b?.yes === true) });
      const to = str(b?.to, 40);
      if (!to || !/^[A-Za-z0-9_-]+$/.test(to)) return json({ error: "who?" }, 400);
      const r = await this.theatre.ask(who.id, to);
      if ("error" in r) return json(r, 409);
      void this.notify(to, "parties", `${r.name} is at The Theatre`, `${r.film ? `${r.film} is on. ` : ""}There's a seat next to them, in couch on your computer.`, "couch://tab/home");
      return json({ id: r.id });
    }
    if (url.pathname === "/v1/theatre" && req.method === "GET") return json({ people: await this.theatre.who(who.id) }, 200, { "cache-control": "no-store" });

    // couch hands in a title's Discord card (a GIF, kept 30 days)
    const artPut = url.pathname.match(/^\/v1\/art\/([A-Za-z0-9_.-]{1,80})$/);
    if (artPut && req.method === "PUT") {
      const b = await req.arrayBuffer();
      const head = String.fromCharCode(...new Uint8Array(b.slice(0, 6)));
      if (b.byteLength > 1_500_000 || head !== "GIF89a") return json({ error: "not a card" }, 400);
      const key = artPut[1];
      const size = 100_000;
      const n = Math.ceil(b.byteLength / size);
      const put: Record<string, unknown> = { [`art:${key}`]: { n, at: Date.now() } };
      for (let i = 0; i < n; i++) put[`art:${key}:${i}`] = b.slice(i * size, (i + 1) * size);
      await this.storage.put(put);
      // forget cards nobody has shown in 30 days
      const old = await this.storage.list<{ n: number; at: number }>({ prefix: "art:", limit: 400 });
      for (const [k, v] of old) {
        if (k.split(":").length === 2 && v && Date.now() - v.at > 30 * 86400_000) {
          await this.storage.delete([k, ...Array.from({ length: v.n }, (_, i) => `${k}:${i}`)]);
        }
      }
      return json({ url: `${url.origin}/art/${key}.gif` });
    }

    if (url.pathname.startsWith("/v1/moments/")) {
      const r = await this.moments.handle(req, url.pathname, who);
      if (r) return r;
    }
    if (url.pathname.startsWith("/v1/match")) {
      const r = await this.matches.handle(req, url.pathname, who);
      if (r) return r;
    }
    if (req.method === "GET" && url.pathname === "/v1/presence") {
      // only the people you've added (and you): nobody shows to anyone who hasn't added them
      const mine = new Set([who.id, ...(await this.accounts.friendIds(who.id))]);
      // watching with someone you haven't added: you don't see what they're on (nor can you join)
      const members = [...this.members.values()]
        .filter((m) => mine.has(m.id))
        .sort((a, b) => b.at - a.at)
        .map((m) => (m.id !== who.id && this.partyOf(m.id).some((x) => !mine.has(x)) ? { ...m, watching: undefined } : { ...m, frameAt: this.frames.get(m.id)?.at }));
      return json({ members });
    }
    const fm = url.pathname.match(/^\/v1\/frame(?:\/([A-Za-z0-9_-]{1,40}))?$/);
    if (fm && req.method === "GET" && fm[1]) {
      // (the same rule as the list: only a friend, and only a couch with nobody you haven't added)
      const mine = new Set([who.id, ...(await this.accounts.friendIds(who.id))]);
      if (fm[1] !== who.id && (!mine.has(fm[1]) || this.partyOf(fm[1]).some((x) => !mine.has(x)))) return json({ img: null });
      return json({ img: this.frames.get(fm[1])?.img ?? null });
    }
    if (fm && req.method === "PUT" && !fm[1]) {
      let b: any;
      try {
        b = await req.json();
      } catch {
        return json({ error: "bad json" }, 400);
      }
      const img = str(b?.img, 200_000);
      if (!img || !img.startsWith("data:image/jpeg;base64,")) return json({ error: "bad frame" }, 400);
      if (!this.members.get(who.id)?.watching) return json({ ok: false });
      this.frames.set(who.id, { img, at: Date.now() });
      return json({ ok: true });
    }

    if (req.method === "PUT" && url.pathname === "/v1/presence") {
      let b: any;
      try {
        b = await req.json();
      } catch {
        return json({ error: "bad json" }, 400);
      }
      const id = who.id;
      if (!this.members.has(id) && this.members.size >= MAX_MEMBERS) return json({ error: "couch is full" }, 429);
      // anyone who's been on the couch stays in the crew list, online or not
      if ((this.lastSeenWrite.get(id) ?? 0) < Date.now() - 3_600_000) {
        this.lastSeenWrite.set(id, Date.now());
        await this.touchPerson(who);
      }
      const w = b.watching && typeof b.watching === "object" ? b.watching : null;
      const was = this.members.get(id);
      if (w && was?.watching?.metaId !== str(w.metaId, 100)) void this.sat(id, who.name, w).catch(() => {});
      // back after being away (a crash, a restart, a lost connection): their old asks, either way, are over
      if (!was) this.endAsks(id);
      // stopped, or onto another title: asks to join what they were on are over
      else if (was.watching && (!w || was.watching.metaId !== str(w.metaId, 100))) this.endAsks(id, "to");
      this.members.set(id, {
        id,
        name: who.name,
        avatar: who.avatar,
        watching: w && {
          title: str(w.title, 200),
          year: typeof w.year === "number" ? w.year : undefined,
          poster: str(w.poster, 500),
          background: str(w.background, 500),
          episode: str(w.episode, 200),
          link: str(w.link, 500),
          metaId: str(w.metaId, 100),
          type: str(w.type, 20),
        },
        paused: !!b.paused,
        pos: num(b.pos),
        duration: num(b.duration),
        at: Date.now(),
      });
      return json({ ok: true });
    }

    // your devices: each says what it's playing every few seconds and collects
    // what your other devices asked it to do (pause, seek, stop, hand over)
    if (req.method === "PUT" && url.pathname === "/v1/me/device") {
      let b: any;
      try {
        b = await req.json();
      } catch {
        return json({ error: "bad json" }, 400);
      }
      const id = str(b?.id, 64);
      if (!id || !/^[A-Za-z0-9_-]+$/.test(id)) return json({ error: "bad device" }, 400);
      const mine = this.devices.get(who.id) ?? new Map<string, Dev>();
      this.devices.set(who.id, mine);
      const pl = b.playing && typeof b.playing === "object" ? b.playing : null;
      let stream: any = undefined;
      if (pl?.stream && typeof pl.stream === "object") {
        const raw = JSON.stringify(pl.stream);
        if (raw.length <= 6000) stream = pl.stream;
      }
      const prev = mine.get(id);
      // when this device's playing began (by its own clock): the newest start is the one place you're watching
      const sameVideo = (a: any, b: any) => !!a && !!b && (a.videoId ?? a.metaId) === (b.videoId ?? b.metaId);
      let since = Number(pl?.since);
      if (!Number.isFinite(since) || since <= 0) since = prev?.playing && sameVideo(prev.playing, pl) ? prev.playing.since ?? Date.now() : Date.now();
      const lead = this.leads.get(who.id);
      const leadDev = lead ? mine.get(lead.id) : undefined;
      const leadLive = !!lead && lead.id !== id && !!leadDev?.playing && Date.now() - leadDev.at < 60_000;
      // older than what's playing elsewhere (a phone waking up still holding the film you left it on): told to stop, now,
      // and not shown to your other devices as playing
      let outdone: { cmd: string; from: string; at: number; name?: string } | null = null;
      if (pl && leadLive && since < lead!.since) outdone = { cmd: "stop", from: lead!.id, name: lead!.name, at: Date.now() };
      const d: Dev = {
        id,
        name: str(b.name, 60) ?? "couch",
        kind: str(b.kind, 20) ?? "pc",
        playing: pl && {
          metaId: str(pl.metaId, 100),
          type: str(pl.type, 20),
          title: str(pl.title, 200),
          episode: str(pl.episode, 200),
          videoId: str(pl.videoId, 120),
          poster: str(pl.poster, 500),
          background: str(pl.background, 500),
          logo: str(pl.logo, 500),
          pos: num(pl.pos),
          duration: num(pl.duration),
          paused: !!pl.paused,
          stream,
          since,
          party: str(pl.party, 10),
          partyHost: str(pl.partyHost, 64),
          partyName: str(pl.partyName, 80),
        },
        at: Date.now(),
        cmds: [],
      };
      if (outdone) d.playing = null;
      else if (d.playing && (!lead || lead.id !== id || lead.since !== since)) this.leads.set(who.id, { id, since, name: d.name });
      const cmds = prev?.cmds ?? [];
      mine.set(id, d);
      // one place at a time: something starting here stops what your other devices play
      // (so nobody joins you on a film you've left for another)
      if (d.playing && (!prev?.playing || (prev.playing.videoId ?? prev.playing.metaId) !== (d.playing.videoId ?? d.playing.metaId))) {
        for (const [k, v] of mine) {
          if (k === id || !v.playing || Date.now() - v.at > 60_000) continue;
          // (the same film on both for a moment is a hand-over, which stops the old one itself)
          if (!v.cmds.some((c) => c.cmd === "stop" && Date.now() - c.at < 10_000)) v.cmds.push({ cmd: "stop", from: id, name: d.name, at: Date.now() });
        }
      }
      await this.livePlaying(who.id, id, d.name, d.kind, prev?.playing, d.playing).catch(() => {});
      // gone quiet for a minute: not online anymore
      for (const [k, v] of mine) if (Date.now() - v.at > 60_000) mine.delete(k);
      const devices = [...mine.values()].map((v) => ({ id: v.id, name: v.name, kind: v.kind, playing: v.playing, at: v.at, me: v.id === id }));
      // (lib: the library's change count, so a device knows at once there's something to fetch)
      // (a stop is kept until it's collected, however long that takes: a phone asleep for an hour still hears it.
      // everything else goes stale in half a minute)
      const due = cmds.filter((c) => c.cmd === "stop" || Date.now() - c.at < 30_000);
      if (outdone && !due.some((c) => c.cmd === "stop")) due.push(outdone);
      return json({ devices, cmds: due, lib: (await this.libIndex(who.id)).seq });
    }
    // where sources are handed out: a channel on the Discord server, for the people who are in it
    if (req.method === "GET" && url.pathname === "/v1/me/sources-channel") {
      const ch = await this.storage.get<string>("sources:channel");
      const owner = await this.isOwner(who.id);
      const member = !!this.env.GUILD_ID && /^\d+$/.test(who.id) && (owner || (await this.inServer(who.id)));
      // midnite's source: the one the owner posted last, one tap away for anyone in the server
      const crewId = member ? await this.storage.get<string>("sources:crew") : undefined;
      const crew = crewId ? await this.storage.get<string>(`src:${crewId}`) : undefined;
      return json({ url: ch && member ? `https://discord.com/channels/${this.env.GUILD_ID}/${ch}` : null, owner, crew: crew ?? null });
    }
    // a link to send a friend: midnite.club/add/<id> opens couch and offers that source (the link itself stays out of the message)
    if (req.method === "POST" && url.pathname === "/v1/me/share-source") {
      const b: any = await req.json().catch(() => ({}));
      const link = typeof b.link === "string" ? b.link.trim().replace(/^stremio:\/\//i, "https://") : "";
      if (!/^https:\/\/[^\s]{8,3000}$/.test(link)) return json({ error: "that isn't a source link" }, 400);
      // (the same source shared twice gets the same link)
      const known = await this.storage.get<string>(`srcby:${link}`);
      if (known && (await this.storage.get<string>(`src:${known}`)) === link) return json({ url: `https://midnite.club/add/${known}` });
      const id = [...crypto.getRandomValues(new Uint8Array(8))].map((x) => (x % 36).toString(36)).join("");
      await this.storage.put(`src:${id}`, link);
      await this.storage.put(`srcby:${link}`, id);
      return json({ url: `https://midnite.club/add/${id}` });
    }
    // the server's owner: who asked for TestFlight on the install page (oldest first)
    if (req.method === "GET" && url.pathname === "/v1/me/ios-requests") {
      if (!(await this.isOwner(who.id))) return json({ error: "only the server's owner" }, 403);
      const all = await this.storage.list<{ at: number; n: number; invited?: number }>({ prefix: "iosreq:", limit: 2000 });
      return json({ requests: [...all].map(([k, v]) => ({ email: k.slice(7), at: v.at, n: v.n, invited: v.invited ?? null })).sort((a, b) => a.at - b.at) });
    }
    // the server's owner: send everyone still waiting to TestFlight now (50 at a time)
    if (req.method === "POST" && url.pathname === "/v1/me/ios-invite-all") {
      if (!(await this.isOwner(who.id))) return json({ error: "only the server's owner" }, 403);
      if (!testflightReady(this.env)) return json({ error: "the App Store Connect key isn't on the server" }, 503);
      const all = await this.storage.list<{ at: number; n: number; invited?: number }>({ prefix: "iosreq:", limit: 2000 });
      let sent = 0, failed = 0;
      for (const [k, v] of [...all].filter(([, v]) => !v.invited).slice(0, 50)) {
        if (await inviteToTestFlight(this.env, k.slice(7))) { await this.storage.put(k, { ...v, invited: Date.now() }); sent++; } else failed++;
      }
      return json({ sent, failed });
    }
    // the server's owner: make a source midnite's source (members get it in one tap), without posting anything
    if (req.method === "POST" && url.pathname === "/v1/me/crew-source") {
      if (!(await this.isOwner(who.id))) return json({ error: "only the server's owner" }, 403);
      const b: any = await req.json().catch(() => ({}));
      const link = typeof b.link === "string" ? b.link.trim().replace(/^stremio:\/\//i, "https://") : "";
      if (!/^https:\/\/[^\s]{8,3000}$/.test(link)) return json({ error: "that isn't a source link" }, 400);
      const id = [...crypto.getRandomValues(new Uint8Array(8))].map((x) => (x % 36).toString(36)).join("");
      await this.storage.put(`src:${id}`, link);
      await this.storage.put("sources:crew", id);
      return json({ ok: true });
    }
    // the server's owner: put the "add to couch" button in a channel (the bot posts it), and make that the sources channel
    if (req.method === "POST" && url.pathname === "/v1/me/sources-post") {
      if (!(await this.isOwner(who.id))) return json({ error: "only the server's owner" }, 403);
      const b: any = await req.json().catch(() => ({}));
      const channel = typeof b.channel === "string" ? (b.channel.match(/(\d{15,22})\/?$/)?.[1] ?? "") : "";
      const link = typeof b.link === "string" ? b.link.trim().replace(/^stremio:\/\//i, "https://") : "";
      if (!channel) return json({ error: "paste the channel's link (or its id)" }, 400);
      if (!/^https:\/\/[^\s]{8,3000}$/.test(link)) return json({ error: "that isn't a source link (it starts with https://)" }, 400);
      const id = [...crypto.getRandomValues(new Uint8Array(8))].map((x) => (x % 36).toString(36)).join("");
      await this.storage.put(`src:${id}`, link);
      const r = await fetch(`https://discord.com/api/channels/${channel}/messages`, {
        method: "POST",
        headers: { authorization: `Bot ${this.env.DISCORD_BOT_TOKEN}`, "content-type": "application/json" },
        body: JSON.stringify({
          embeds: [{
            title: str(b.title, 100) ?? "Add the couch source",
            description: str(b.words, 600) ?? "Tap the button on the phone or computer where couch is installed. couch opens and asks before it adds anything.",
            color: 0x0b0b0c,
            thumbnail: { url: "https://midnite.club/couch.png" },
          }],
          components: [{ type: 1, components: [{ type: 2, style: 5, label: "Add to couch", url: `https://midnite.club/add/${id}` }] }],
        }),
      });
      if (!r.ok) {
        await this.storage.delete(`src:${id}`);
        const why: any = await r.json().catch(() => ({}));
        return json({ error: r.status === 403 || r.status === 404 ? "the bot can't post in that channel (check it can see it and send messages there)" : `discord said no: ${why?.message ?? r.status}` }, 400);
      }
      await this.storage.put("sources:channel", channel);
      // and this is midnite's source now: members get it in one tap in the app
      await this.storage.put("sources:crew", id);
      return json({ ok: true, url: `https://discord.com/channels/${this.env.GUILD_ID}/${channel}` });
    }
    if (req.method === "POST" && url.pathname === "/v1/me/lib") return this.libSync(who.id, await req.json().catch(() => ({})));
    // notifications: this phone's token, which kinds are on, whose bells are on
    if (url.pathname === "/v1/me/push") {
      const p = (await this.storage.get<Pushes>(`push:${who.id}`)) ?? { tokens: [] };
      if (req.method === "PUT") {
        const b: any = await req.json().catch(() => ({}));
        const tok = (x: unknown) => (typeof x === "string" && /^[0-9a-f]{32,200}$/i.test(x) ? x.toLowerCase() : undefined);
        const t = tok(b.token);
        if (t && !p.tokens.includes(t)) p.tokens = [...p.tokens, t].slice(-4);
        const gone = tok(b.forget);
        if (gone) p.tokens = p.tokens.filter((x) => x !== gone);
        if (b.kinds && typeof b.kinds === "object") p.off = NOTE_KINDS.filter((k) => b.kinds[k] === false);
        p.crew = !!who.crew;
        await this.storage.put(`push:${who.id}`, p);
        // (who a party open to the whole crew goes out to)
        const all = (await this.storage.get<string[]>("pushers")) ?? [];
        const want = !!who.crew && p.tokens.length > 0;
        if (want !== all.includes(who.id)) await this.storage.put("pushers", want ? [...all, who.id].slice(-2000) : all.filter((x) => x !== who.id));
      }
      const bells: string[] = [];
      for (const id of ((await this.storage.get<string[]>(`bells:${who.id}`)) ?? [])) bells.push(id);
      return json({ kinds: Object.fromEntries(NOTE_KINDS.map((k) => [k, !p.off?.includes(k)])), bells, ready: pushReady(this.env) });
    }
    // a person's bell: tell me when they sit down to watch something (friends, or crew to crew)
    if (req.method === "PUT" && url.pathname === "/v1/me/bell") {
      const b: any = await req.json().catch(() => ({}));
      const id = typeof b.id === "string" && /^[A-Za-z0-9-]{3,40}$/.test(b.id) && b.id !== who.id ? b.id : null;
      if (!id) return json({ error: "who?" }, 400);
      const on = b.on === true;
      if (on) {
        if (!(await this.accounts.friends(who.id, id))) return json({ error: "only for your friends" }, 403);
      }
      const mine = ((await this.storage.get<string[]>(`bells:${who.id}`)) ?? []).filter((x) => x !== id);
      const theirs = ((await this.storage.get<string[]>(`bell:${id}`)) ?? []).filter((x) => x !== who.id);
      if (on) {
        if (mine.length >= 100) return json({ error: "that's a lot of bells" }, 400);
        mine.push(id);
        theirs.push(who.id);
      }
      await this.storage.put({ [`bells:${who.id}`]: mine, [`bell:${id}`]: theirs.slice(-500) });
      return json({ ok: true, on });
    }
    // a phone's Live Activity push tokens (so the "playing on your PC" card keeps up with the app shut)
    if (req.method === "POST" && url.pathname === "/v1/me/live") {
      const b: any = await req.json().catch(() => ({}));
      const l = await this.liveOf(who.id);
      const tok = (x: unknown) => (typeof x === "string" && /^[0-9a-f]{32,400}$/i.test(x) ? x.toLowerCase() : undefined);
      if (typeof b.from === "string" && /^[A-Za-z0-9_-]{1,64}$/.test(b.from)) l.from = b.from;
      if (tok(b.start)) l.start = tok(b.start);
      // the app turned the "playing on" card off: never start or move one again
      if (b.stop === true) { l.start = undefined; l.acts = {}; }
      if (tok(b.party)) l.party = tok(b.party);
      const dev = typeof b.device === "string" && /^[A-Za-z0-9_-]{1,64}$/.test(b.device) ? b.device : null;
      if (dev && tok(b.activity)) l.acts[dev] = { token: tok(b.activity)!, video: str(b.video, 120) ?? "", at: Date.now() };
      if (dev && b.ended === true) delete l.acts[dev];
      for (const k of Object.keys(l.acts).slice(0, -8)) delete l.acts[k];
      await this.storage.put(`live:${who.id}`, l);
      return json({ ok: true, push: pushReady(this.env) });
    }
    const dc = url.pathname.match(/^\/v1\/me\/device\/([A-Za-z0-9_-]{1,64})\/cmd$/);
    if (req.method === "POST" && dc) {
      let b: any;
      try {
        b = await req.json();
      } catch {
        return json({ error: "bad json" }, 400);
      }
      const cmd = str(b?.cmd, 20);
      if (!cmd || !["pause", "play", "seek", "stop", "next"].includes(cmd)) return json({ error: "bad command" }, 400);
      const d = this.devices.get(who.id)?.get(dc[1]);
      if (!d) return json({ error: "that device isn't online" }, 404);
      const from = str(b.from, 64);
      // (a stop that's a hand-over replaces any plain stop still waiting, so the party isn't ended by the other)
      if (cmd === "stop" && b.keep) d.cmds = d.cmds.filter((c) => c.cmd !== "stop");
      d.cmds.push({ cmd, pos: typeof b.pos === "number" ? b.pos : undefined, from, name: from ? this.devices.get(who.id)?.get(from)?.name : undefined, keep: cmd === "stop" && !!b.keep, at: Date.now() });
      if (d.cmds.length > 20) d.cmds.splice(0, d.cmds.length - 20);
      return json({ ok: true });
    }
    const dd = url.pathname.match(/^\/v1\/me\/device\/([A-Za-z0-9_-]{1,64})$/);
    if (req.method === "DELETE" && dd) {
      this.devices.get(who.id)?.delete(dd[1]);
      return json({ ok: true });
    }

    const m = url.pathname.match(/^\/v1\/presence\/([A-Za-z0-9_-]{1,40})$/);
    if (req.method === "DELETE" && m) {
      if (m[1] !== who.id) return json({ error: "not yours" }, 403);
      this.members.delete(m[1]);
      this.rooms.delete(m[1]);
      this.frames.delete(m[1]);
      // stopped watching with people still asking: that's a no
      for (const a of this.asks.values()) if (a.to === m[1] && a.status === "pending") {
        a.status = "ended";
        a.at = Date.now();
      }
      return json({ ok: true });
    }

    let body: any = null;
    if (req.method === "POST" || req.method === "PUT") {
      try {
        body = await req.json();
      } catch {
        return json({ error: "bad json" }, 400);
      }
    }
    const t = await this.together(req, url, body, who);
    if (t) return t;
    const s2 = await this.social(req, url, body, who);
    if (s2) return s2;

    return json({ error: "not here" }, 404);
  }
}

const ADD_PAGE = `<!doctype html><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1">
<meta name=robots content=noindex><title>Add a source to couch</title>
<style>body{margin:0;min-height:100vh;display:grid;place-items:center;background:#0b0b0c;color:#fff;font:16px -apple-system,system-ui,sans-serif}
main{max-width:340px;padding:28px;text-align:center}img{width:96px}h1{font-size:22px;margin:18px 0 8px}p{color:#9a9aa2;margin:0 0 22px;line-height:1.4}
a.b{display:block;background:#fff;color:#000;font-weight:600;text-decoration:none;padding:14px;border-radius:14px}small{display:block;margin-top:16px;color:#6d6d75}</style>
<main><img src="/couch.png" alt="couch"><h1>Add a source to couch</h1><p id=w>Someone sent you a source for couch.</p>
<a class=b id=go href="#">Open in couch</a><small>couch asks before it adds anything. You need the couch app.</small></main>
<script>
var h=location.hash.slice(1);try{if(/^https?%3A/i.test(h))h=decodeURIComponent(h)}catch(e){}
var w=document.getElementById("w"),go=document.getElementById("go");
if(h.indexOf("https://")===0||h.indexOf("http://")===0){try{w.textContent="A source from "+new URL(h).host+"."}catch(e){}
var deep="couch://source?url="+encodeURIComponent(h);go.href=deep;
/* (Safari sometimes ignores a tap on an app link: open it from script too, on the tap and once on arrival) */
go.addEventListener("click",function(e){e.preventDefault();location.href=deep});
setTimeout(function(){location.href=deep},350);
var left=false;addEventListener("blur",function(){left=true});document.addEventListener("visibilitychange",function(){if(document.hidden)left=true});
setTimeout(function(){if(!left){w.innerHTML='If couch didn\u2019t open, <a href="/install#ios" style="color:#fff">get couch here</a>, then tap Open in couch again.'}},2200)}else{w.textContent="This link has no source in it.";go.style.display="none"}
</script>`;
