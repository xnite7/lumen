// The install page's "get the iPhone app": puts that Apple ID email straight
// into couch's external TestFlight group, and Apple emails the invite.
// Uses the App Store Connect API key the iOS build already uploads with:
//   ASC_KEY_ID / ASC_ISSUER_ID / ASC_KEY_P8
// Without it nothing is sent (the email just waits in the list, as before).
// The group needs a build that's passed Beta App Review once; testers added
// before that get their invite as soon as one has.

type E = { ASC_KEY_ID?: string; ASC_ISSUER_ID?: string; ASC_KEY_P8?: string };

const API = "https://api.appstoreconnect.apple.com";
const BUNDLE = "com.midnite.couch";
const GROUP = "couch testers";

const b64u = (b: ArrayBuffer | Uint8Array) => btoa(String.fromCharCode(...new Uint8Array(b))).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");

let kept: { jwt: string; at: number } | null = null;
let ids: { app: string; group: string } | null = null;

export const testflightReady = (env: E) => !!(env.ASC_KEY_ID && env.ASC_ISSUER_ID && env.ASC_KEY_P8);

/** App Store Connect's token: ES256, good for 20 minutes (kept 15) */
async function token(env: E): Promise<string | null> {
  if (!testflightReady(env)) return null;
  if (kept && Date.now() - kept.at < 15 * 60_000) return kept.jwt;
  try {
    const der = Uint8Array.from(atob(env.ASC_KEY_P8!.replace(/-----[A-Z ]+-----/g, "").replace(/\s+/g, "")), (c) => c.charCodeAt(0));
    const key = await crypto.subtle.importKey("pkcs8", der, { name: "ECDSA", namedCurve: "P-256" }, false, ["sign"]);
    const enc = new TextEncoder();
    const now = Math.floor(Date.now() / 1000);
    const head = b64u(enc.encode(JSON.stringify({ alg: "ES256", kid: env.ASC_KEY_ID, typ: "JWT" })));
    const body = b64u(enc.encode(JSON.stringify({ iss: env.ASC_ISSUER_ID, iat: now, exp: now + 1200, aud: "appstoreconnect-v1" })));
    const sig = await crypto.subtle.sign({ name: "ECDSA", hash: "SHA-256" }, key, enc.encode(`${head}.${body}`));
    kept = { jwt: `${head}.${body}.${b64u(sig)}`, at: Date.now() };
    return kept.jwt;
  } catch {
    return null;
  }
}

async function call(env: E, path: string, init: { method?: string; body?: unknown } = {}): Promise<{ status: number; json: any }> {
  const jwt = await token(env);
  if (!jwt) return { status: 0, json: null };
  const r = await fetch(API + path, {
    method: init.method ?? "GET",
    headers: { authorization: `Bearer ${jwt}`, "content-type": "application/json" },
    body: init.body === undefined ? undefined : JSON.stringify(init.body),
  });
  return { status: r.status, json: await r.json().catch(() => null) };
}

/** couch's app id and its external tester group (made if there's none) */
async function where(env: E): Promise<{ app: string; group: string } | null> {
  if (ids) return ids;
  const apps = await call(env, `/v1/apps?filter[bundleId]=${BUNDLE}&fields[apps]=bundleId`);
  const app = apps.json?.data?.find((a: any) => a.attributes?.bundleId === BUNDLE)?.id;
  if (!app) return null;
  const groups = await call(env, `/v1/apps/${app}/betaGroups?limit=200&fields[betaGroups]=name,isInternalGroup`);
  const ext = (groups.json?.data ?? []).filter((g: any) => !g.attributes?.isInternalGroup);
  let group = (ext.find((g: any) => String(g.attributes?.name).toLowerCase() === GROUP) ?? ext[0])?.id;
  if (!group) {
    const made = await call(env, "/v1/betaGroups", {
      method: "POST",
      body: { data: { type: "betaGroups", attributes: { name: GROUP }, relationships: { app: { data: { type: "apps", id: app } } } } },
    });
    group = made.json?.data?.id;
  }
  if (!group) return null;
  ids = { app, group };
  return ids;
}

/** the newest processed build goes to the group, and off to Beta App Review if it hasn't been (both quietly skip when already done) */
async function newestBuild(env: E, w: { app: string; group: string }) {
  const b = await call(env, `/v1/builds?filter[app]=${w.app}&filter[processingState]=VALID&sort=-uploadedDate&limit=1&fields[builds]=version`);
  const build = b.json?.data?.[0]?.id;
  if (!build) return;
  await call(env, `/v1/betaGroups/${w.group}/relationships/builds`, { method: "POST", body: { data: [{ type: "builds", id: build }] } });
  await call(env, "/v1/betaAppReviewSubmissions", { method: "POST", body: { data: { type: "betaAppReviewSubmissions", relationships: { build: { data: { type: "builds", id: build } } } } } });
}

/** Adds this email to couch's TestFlight group. true: Apple has them (and emails the invite once a build is out to the group). */
export async function inviteToTestFlight(env: E, email: string): Promise<boolean> {
  try {
    const w = await where(env);
    if (!w) return false;
    await newestBuild(env, w).catch(() => {});
    const made = await call(env, "/v1/betaTesters", {
      method: "POST",
      body: { data: { type: "betaTesters", attributes: { email }, relationships: { betaGroups: { data: [{ type: "betaGroups", id: w.group }] } } } },
    });
    if (made.status === 201) return true;
    // already a tester of this account: put them in the group and send the invite again
    const found = await call(env, `/v1/betaTesters?filter[email]=${encodeURIComponent(email)}&limit=1`);
    const tester = found.json?.data?.[0]?.id;
    if (!tester) return false;
    await call(env, `/v1/betaGroups/${w.group}/relationships/betaTesters`, { method: "POST", body: { data: [{ type: "betaTesters", id: tester }] } });
    const inv = await call(env, "/v1/betaTesterInvitations", {
      method: "POST",
      body: { data: { type: "betaTesterInvitations", relationships: { betaTester: { data: { type: "betaTesters", id: tester } }, app: { data: { type: "apps", id: w.app } } } } },
    });
    return inv.status === 201 || inv.status === 409;
  } catch {
    return false;
  }
}

/** Every hour: the newest processed build goes out to the testers' group (and to Beta App Review),
 *  so people on TestFlight get each new build without anyone adding it by hand. */
export async function shareNewestBuild(env: E): Promise<void> {
  try {
    const w = await where(env);
    if (w) await newestBuild(env, w);
  } catch {}
}
