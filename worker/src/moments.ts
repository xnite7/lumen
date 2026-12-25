// Moments: an emoji or a few words left at a second of a film. When a friend
// watches it later and gets to that second, it comes up on their screen.
//
//   GET    /v1/moments/<video>       your own and your friends' (nobody else's, ever)
//   POST   /v1/moments/<video>       { at, emoji?, text? } → { moment }
//   DELETE /v1/moments/<video>/<n>   take one of yours back
//   GET    /v1/moments/of/<title>    who left some in a title (names and how many, not what they say)
//
// Kept per person and video, `mo:<who>:<video>`, so reading only ever opens the
// drawers of the people who've added each other.

type Storage = DurableObjectStorage;
export type Moment = { n: string; at: number; emoji?: string; text?: string; made: number };
type Card = { id: string; name: string; avatar?: string };

/** how many somebody can leave in one video */
const MOST = 60;
const VIDEO = /^[A-Za-z0-9:._-]{1,100}$/;

export class Moments {
  constructor(
    private storage: Storage,
    private friendIds: (id: string) => Promise<string[]>,
    private card: (id: string) => Promise<Card | null>,
    private isEmoji: (s: unknown) => boolean,
  ) {}

  private key = (who: string, video: string) => `mo:${who}:${video}`;

  /** (storage hands over 128 at a time) */
  private async many<T>(keys: string[]): Promise<Map<string, T>> {
    const out = new Map<string, T>();
    for (let i = 0; i < keys.length; i += 128) for (const [k, v] of await this.storage.get<T>(keys.slice(i, i + 128))) out.set(k, v);
    return out;
  }

  async handle(req: Request, path: string, who: Card): Promise<Response | null> {
    const j = (v: unknown, s = 200) => new Response(JSON.stringify(v), { status: s, headers: { "content-type": "application/json" } });
    const of = path.match(/^\/v1\/moments\/of\/([A-Za-z0-9._-]{1,60})$/);
    if (of && req.method === "GET") {
      const people = [];
      for (const id of (await this.friendIds(who.id)).slice(0, 100)) {
        const all = await this.storage.list<Moment[]>({ prefix: `mo:${id}:${of[1]}`, limit: 400 });
        // (tt12 isn't tt123)
        let n = 0;
        const videos: Record<string, number> = {};
        for (const [k, l] of all) {
          const v = k.slice(`mo:${id}:`.length);
          if (v !== of[1] && !v.startsWith(`${of[1]}:`)) continue;
          n += l.length;
          videos[v] = l.length;
        }
        const c = n ? await this.card(id) : null;
        if (c) people.push({ ...c, n, videos });
      }
      people.sort((a, b) => b.n - a.n);
      return j({ people, total: people.reduce((a, p) => a + p.n, 0) });
    }
    const m = path.match(/^\/v1\/moments\/([^/]{1,140})(?:\/([a-z0-9]{6,20}))?$/);
    if (!m) return null;
    let video = m[1];
    try { video = decodeURIComponent(m[1]); } catch { /* as it came */ }
    if (!VIDEO.test(video)) return j({ error: "which video?" }, 400);

    if (req.method === "GET" && !m[2]) {
      const ids = [who.id, ...(await this.friendIds(who.id)).filter((x) => x !== who.id)];
      const got = await this.many<Moment[]>(ids.map((id) => this.key(id, video)));
      const out = [];
      for (const id of ids) {
        const l = got.get(this.key(id, video));
        if (!l?.length) continue;
        const c = id === who.id ? { id, name: who.name, avatar: who.avatar } : await this.card(id);
        // (an account that's gone)
        if (!c) continue;
        for (const x of l) out.push({ ...x, who: c.id, name: c.name, avatar: c.avatar, mine: id === who.id || undefined });
      }
      out.sort((a, b) => a.at - b.at);
      return j({ moments: out.slice(0, 600) });
    }
    if (req.method === "POST" && !m[2]) {
      const b: any = await req.json().catch(() => ({}));
      const at = typeof b?.at === "number" && isFinite(b.at) && b.at >= 0 && b.at < 86400 ? Math.round(b.at * 10) / 10 : null;
      if (at === null) return j({ error: "at what second?" }, 400);
      const text = typeof b.text === "string" ? b.text.replace(/\s+/g, " ").trim().slice(0, 120) : "";
      const emoji = this.isEmoji(b.emoji) ? String(b.emoji) : "";
      if (!text && !emoji) return j({ error: "nothing to leave" }, 400);
      const k = this.key(who.id, video);
      const l = (await this.storage.get<Moment[]>(k)) ?? [];
      // the same thing pressed twice: once is enough
      const twice = l.find((x) => Math.abs(x.at - at) < 1.5 && (x.emoji ?? "") === emoji && (x.text ?? "") === text);
      if (twice) return j({ moment: twice });
      if (l.length >= MOST) return j({ error: `that's ${MOST} in this one already` }, 409);
      const x: Moment = { n: crypto.randomUUID().replace(/-/g, "").slice(0, 10), at, emoji: emoji || undefined, text: text || undefined, made: Date.now() };
      l.push(x);
      l.sort((a, c) => a.at - c.at);
      await this.storage.put(k, l);
      return j({ moment: x });
    }
    if (req.method === "DELETE" && m[2]) {
      const k = this.key(who.id, video);
      const l = (await this.storage.get<Moment[]>(k)) ?? [];
      const rest = l.filter((x) => x.n !== m[2]);
      if (rest.length === l.length) return j({ error: "not there" }, 404);
      if (rest.length) await this.storage.put(k, rest);
      else await this.storage.delete(k);
      return j({ ok: true });
    }
    return j({ error: "not here" }, 404);
  }

  /** an account that's deleted takes its moments with it; one joined into another brings them along */
  async gone(id: string, into?: string) {
    for (;;) {
      const all = await this.storage.list<Moment[]>({ prefix: `mo:${id}:`, limit: 100 });
      if (!all.size) return;
      if (into) for (const [k, l] of all) {
        const to = this.key(into, k.slice(`mo:${id}:`.length));
        const was = (await this.storage.get<Moment[]>(to)) ?? [];
        await this.storage.put(to, [...was, ...l].sort((a, b) => a.at - b.at).slice(0, MOST));
      }
      await this.storage.delete([...all.keys()]);
    }
  }
}
