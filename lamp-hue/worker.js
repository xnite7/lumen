// Signing in with Hue, for lamp: after somebody says yes on Hue's own page, this presses the button on their bridge for
// them. lamp, which is at their home, waits for that button and gets its key from the bridge itself. Nothing is kept
// here: not who it was, not their key, not what Hue gave us.
const HUE = "https://api.meethue.com";

const page = (title, text, code = 200, more = {}) => new Response(`<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>lamp</title>
<style>html{height:100%;background:#0b0a0a;color:#f4efe8;font:16px/1.5 system-ui,sans-serif}body{min-height:90%;margin:0;display:grid;place-content:center;text-align:center;padding:24px}h1{font-size:34px;letter-spacing:-.02em;margin:0 0 6px}p{margin:0;color:#b9b0a4;max-width:34ch}</style>
<div><h1>${title}</h1><p>${text}</p></div></html>`, { status: code, headers: { "content-type": "text/html; charset=utf-8", "cache-control": "no-store", "content-security-policy": "default-src 'none'; style-src 'unsafe-inline'", "referrer-policy": "no-referrer", ...more } });

const no = (why) => page("that didn't work", why, 400);

export async function press(env, code) {
  const r = await fetch(`${HUE}/v2/oauth2/token`, {
    method: "POST",
    headers: { authorization: "Basic " + btoa(`${env.HUE_CLIENT_ID}:${env.HUE_CLIENT_SECRET}`), "content-type": "application/x-www-form-urlencoded" },
    body: new URLSearchParams({ grant_type: "authorization_code", code }),
  });
  const token = r.ok && (await r.json().catch(() => ({}))).access_token;
  if (!token) return "Hue didn't let lamp in. Try it again.";
  const p = await fetch(`${HUE}/route/api/0/config`, { method: "PUT", headers: { authorization: `Bearer ${token}`, "content-type": "application/json" }, body: JSON.stringify({ linkbutton: true }) });
  const said = await p.json().catch(() => null);
  return p.ok && Array.isArray(said) && said[0]?.success ? "" : "Hue can't reach your bridge. Is it online in the Hue app, away from home too?";
}

export default {
  async fetch(req, env) {
    const u = new URL(req.url), at = u.pathname.replace(/\/+$/, ""), ready = !!(env.HUE_CLIENT_ID && env.HUE_CLIENT_SECRET);
    if (req.method !== "GET") return new Response(null, { status: 405 });
    if (at === "/lamp/hue/ready") return Response.json({ ready }, { headers: { "cache-control": "no-store" } });
    if (at !== "/lamp/hue" && at !== "/lamp/hue/done") return page("nothing here", "", 404);
    if (!ready) return page("not yet", "Press the button on your bridge for now.", 503);
    if (at === "/lamp/hue") {
      const state = crypto.randomUUID();
      const to = `${HUE}/v2/oauth2/authorize?${new URLSearchParams({ client_id: env.HUE_CLIENT_ID, response_type: "code", state })}`;
      return new Response(null, { status: 302, headers: { location: to, "cache-control": "no-store", "set-cookie": `hue=${state}; Path=/lamp/hue; Max-Age=900; HttpOnly; Secure; SameSite=Lax` } });
    }
    // it has to be the same browser that asked
    const mine = /(?:^|;\s*)hue=([\w-]+)/.exec(req.headers.get("cookie") || "")?.[1];
    if (!mine || mine !== u.searchParams.get("state")) return no("Start again from lamp.");
    const code = u.searchParams.get("code");
    if (!code) return no("You said no to Hue, so nothing happened.");
    const why = await press(env, code);
    return why ? no(why) : page("done", "You can go back to lamp.", 200, { "set-cookie": "hue=; Path=/lamp/hue; Max-Age=0; HttpOnly; Secure; SameSite=Lax" });
  },
};
