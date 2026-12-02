// (deployed with the push key: 1 Dec 2026)
// Pushes that keep a Live Activity current while the app isn't running: the
// "playing on your PC" card on the Lock Screen and in the Dynamic Island.
// Needs a key with Apple Push Notifications enabled:
//   APPLE_TEAM_ID                   the 10-character team id
//   APNS_KEY_ID / APNS_KEY_P8       that key's id and .p8 text
// (falls back to the Sign in with Apple key, which works only if that same
// key also has push switched on). Without a key nothing is sent.

const TOPIC = "com.midnite.couch.push-type.liveactivity";
type E = { APPLE_TEAM_ID?: string; APNS_KEY_ID?: string; APNS_KEY_P8?: string; APPLE_SIWA_KEY_ID?: string; APPLE_SIWA_P8?: string };

const b64u = (b: ArrayBuffer | Uint8Array) => btoa(String.fromCharCode(...new Uint8Array(b))).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");

let kept: { jwt: string; at: number } | null = null;

/** the provider token Apple wants (good for up to an hour; kept 40 minutes) */
async function provider(env: E): Promise<string | null> {
  const kid = env.APNS_KEY_ID || env.APPLE_SIWA_KEY_ID;
  const p8 = env.APNS_KEY_P8 || env.APPLE_SIWA_P8;
  if (!env.APPLE_TEAM_ID || !kid || !p8) return null;
  if (kept && Date.now() - kept.at < 40 * 60_000) return kept.jwt;
  try {
    const der = Uint8Array.from(atob(p8.replace(/-----[A-Z ]+-----/g, "").replace(/\s+/g, "")), (c) => c.charCodeAt(0));
    const key = await crypto.subtle.importKey("pkcs8", der, { name: "ECDSA", namedCurve: "P-256" }, false, ["sign"]);
    const enc = new TextEncoder();
    const head = b64u(enc.encode(JSON.stringify({ alg: "ES256", kid })));
    const body = b64u(enc.encode(JSON.stringify({ iss: env.APPLE_TEAM_ID, iat: Math.floor(Date.now() / 1000) })));
    const sig = await crypto.subtle.sign({ name: "ECDSA", hash: "SHA-256" }, key, enc.encode(`${head}.${body}`));
    kept = { jwt: `${head}.${body}.${b64u(sig)}`, at: Date.now() };
    return kept.jwt;
  } catch {
    return null;
  }
}

export const pushReady = (env: E) => !!(env.APPLE_TEAM_ID && (env.APNS_KEY_ID || env.APPLE_SIWA_KEY_ID) && (env.APNS_KEY_P8 || env.APPLE_SIWA_P8));

/** One Live Activity push. Returns Apple's status (0: not set up, or couldn't reach Apple; 410: that token is dead). */
export async function livePush(env: E, token: string, aps: Record<string, unknown>): Promise<number> {
  if (!/^[0-9a-f]{32,400}$/i.test(token)) return 0;
  const jwt = await provider(env);
  if (!jwt) return 0;
  try {
    const r = await fetch(`https://api.push.apple.com/3/device/${token}`, {
      method: "POST",
      headers: {
        authorization: `bearer ${jwt}`,
        "apns-topic": TOPIC,
        "apns-push-type": "liveactivity",
        "apns-priority": "10",
        "apns-expiration": String(Math.floor(Date.now() / 1000) + 120),
        "content-type": "application/json",
      },
      body: JSON.stringify({ aps: { timestamp: Math.floor(Date.now() / 1000), ...aps } }),
    });
    // (a provider token Apple no longer takes: sign a new one next time)
    if (r.status === 403) kept = null;
    await r.body?.cancel();
    return r.status;
  } catch {
    return 0;
  }
}

/** Seconds since 2001, which is how the app's dates travel in a Live Activity's state. */
export const appleDate = (ms: number) => ms / 1000 - 978307200;

/** One ordinary notification (a banner) to the app on a phone. Same answers as livePush. */
export async function alertPush(env: E, token: string, n: { title: string; body: string; url?: string; thread?: string; more?: Record<string, unknown> }): Promise<number> {
  if (!/^[0-9a-f]{32,400}$/i.test(token)) return 0;
  const jwt = await provider(env);
  if (!jwt) return 0;
  try {
    const r = await fetch(`https://api.push.apple.com/3/device/${token}`, {
      method: "POST",
      headers: {
        authorization: `bearer ${jwt}`,
        "apns-topic": "com.midnite.couch",
        "apns-push-type": "alert",
        "apns-priority": "10",
        // (news of a friend sitting down is stale in an hour)
        "apns-expiration": String(Math.floor(Date.now() / 1000) + 3600),
        "content-type": "application/json",
      },
      // (category: which buttons the banner gets; mutable-content: the phone may add the picture named in "img")
      body: JSON.stringify({
        aps: { alert: { title: n.title, body: n.body }, sound: "default", "thread-id": n.thread ?? "couch", category: typeof n.more?.cat === "string" ? n.more.cat : undefined, "mutable-content": n.more?.img ? 1 : undefined },
        url: n.url,
        ...(n.more ?? {}),
      }),
    });
    if (r.status === 403) kept = null;
    await r.body?.cancel();
    return r.status;
  } catch {
    return 0;
  }
}
