// Pick Together: a stack of titles, the same for everyone in it. Each says yes or no
// in their own time; the ones everybody wants come up as a match.
//
//   POST   /v1/match               { with: [ids], kind: movie|series|any, genre? } → { match }
//   GET    /v1/match               the ones you're in
//   GET    /v1/match/<id>          { match } (your own answers, how far the others are, and what matched)
//   POST   /v1/match/<id>          { answers: { <title>: true|false } } → { match, hit?: [titles just matched] }
//   DELETE /v1/match/<id>          done with it (whoever started it ends it; anyone else leaves)
//
// Nobody is told what somebody else said no to: only how far they've got, and the matches.

type Storage = DurableObjectStorage;
export type Card = { id: string; type: string; name: string; year?: string; poster?: string; background?: string; logo?: string; rating?: string; genres?: string[]; about?: string; runtime?: string };
type Person = { id: string; name: string; avatar?: string };
type Match = {
  id: string;
  host: string;
  people: string[];
  kind: "movie" | "series" | "any";
  genre?: string;
  cards: Card[];
  /** who said what: yes is 1, no is 0 */
  said: Record<string, Record<string, 0 | 1>>;
  hits: { id: string; at: number }[];
  at: number;
  /** last time anybody answered */
  moved: number;
};

export const GENRES = ["Action", "Adventure", "Animation", "Comedy", "Crime", "Documentary", "Drama", "Family", "Fantasy", "Horror", "Mystery", "Romance", "Sci-Fi", "Thriller", "War"];
const CARDS = 40;
const LAST = 14 * 86400_000;
const CINEMETA = "https://v3-cinemeta.strem.io";

const pic = (v: unknown) => (typeof v === "string" && /^https:\/\/[a-z0-9.-]+\/\S{1,400}$/i.test(v) ? v : undefined);

export class Matches {
  constructor(
    private storage: Storage,
    private friendIds: (id: string) => Promise<string[]>,
    private card: (id: string) => Promise<Person | null>,
    /** what somebody has seen already (it never leaves the server) */
    private seen: (id: string) => Promise<string[]>,
    private tell: (to: string, title: string, body: string, url: string, img?: string) => void,
    private get: (url: string) => Promise<any> = async (u) => {
      const r = await fetch(u, { cf: { cacheTtl: 21600, cacheEverything: true } } as RequestInit);
      return r.ok ? r.json() : null;
    },
  ) {}

  /** well known and well liked titles nobody in it has seen, in an order that's new every time */
  private async stack(kind: Match["kind"], genre: string | undefined, people: string[]): Promise<Card[]> {
    const gone = new Set((await Promise.all(people.map((p) => this.seen(p)))).flat());
    const kinds = kind === "any" ? ["movie", "series"] : [kind];
    const asks: string[] = [];
    for (const k of kinds) for (const [cat, pages] of [["top", 3], ["imdbRating", 2]] as const) for (let i = 0; i < pages; i++) {
      const more = [genre ? `genre=${encodeURIComponent(genre)}` : "", i ? `skip=${i * 100}` : ""].filter(Boolean).join("&");
      asks.push(`${CINEMETA}/catalog/${k}/${cat}${more ? `/${more}` : ""}.json`);
    }
    const lists = await Promise.all(asks.map((u) => this.get(u).catch(() => null)));
    const all = new Map<string, Card>();
    for (const l of lists) for (const m of Array.isArray(l?.metas) ? l.metas : []) {
      const id = String(m?.id ?? "");
      if (!/^tt\d{5,10}$/.test(id) || gone.has(id) || all.has(id) || !pic(m.poster)) continue;
      // (not out yet, or only just in cinemas: there's nothing to watch)
      const out = Date.parse(m.released ?? "");
      if (out && out > Date.now() - (m.type === "series" ? 0 : 45 * 86400_000)) continue;
      const r = parseFloat(m.imdbRating);
      // (a stack of films nobody's heard good things about is no fun)
      if (!r || r < 6.2) continue;
      all.set(id, {
        id,
        type: m.type === "series" ? "series" : "movie",
        name: String(m.name ?? "").slice(0, 200),
        year: m.releaseInfo ? String(m.releaseInfo).slice(0, 20) : undefined,
        poster: pic(m.poster),
        background: pic(m.background),
        logo: pic(m.logo),
        rating: r ? String(m.imdbRating).slice(0, 4) : undefined,
        genres: Array.isArray(m.genres) ? m.genres.slice(0, 3).map((g: unknown) => String(g).slice(0, 30)) : undefined,
        about: typeof m.description === "string" ? m.description.slice(0, 320) : undefined,
        runtime: m.runtime ? String(m.runtime).slice(0, 20) : undefined,
      });
    }
    const a = [...all.values()];
    for (let i = a.length - 1; i > 0; i--) {
      const k = Math.floor(Math.random() * (i + 1));
      [a[i], a[k]] = [a[k], a[i]];
    }
    return a.slice(0, CARDS);
  }

  private async mine(id: string): Promise<string[]> {
    return (await this.storage.get<string[]>(`mts:${id}`)) ?? [];
  }
  private async drop(id: string, m: string) {
    const l = (await this.mine(id)).filter((x) => x !== m);
    if (l.length) await this.storage.put(`mts:${id}`, l);
    else await this.storage.delete(`mts:${id}`);
  }
  private async end(m: Match) {
    for (const p of m.people) await this.drop(p, m.id);
    await this.storage.delete(`mt:${m.id}`);
  }

  /** what one of them gets to see */
  private async view(m: Match, who: string) {
    const friends = new Set(await this.friendIds(who));
    const said = m.said[who] ?? {};
    // the ones somebody else already wants come up sooner (never said, or it'd give their answers away)
    const wanted = (c: Card) => m.people.filter((p) => p !== who && m.said[p]?.[c.id] === 1).length;
    const left = m.cards.filter((c) => said[c.id] === undefined);
    const order = left.map((c, i) => ({ c, k: i - wanted(c) * 6 })).sort((a, b) => a.k - b.k).map((x) => x.c);
    const people = [];
    for (const p of m.people) {
      // (somebody the starter knows and you haven't added: they're in it, without a name)
      const c = p === who || friends.has(p) ? await this.card(p) : null;
      people.push({ id: c ? p : "", name: c?.name ?? "someone on couch", avatar: c?.avatar, me: p === who || undefined, done: Object.keys(m.said[p] ?? {}).length });
    }
    const by = new Map(m.cards.map((c) => [c.id, c]));
    return { id: m.id, host: m.host === who || friends.has(m.host) ? m.host : "", mine: m.host === who, kind: m.kind, genre: m.genre, total: m.cards.length, left: order, hits: m.hits.map((h) => ({ ...by.get(h.id)!, at: h.at })), people, at: m.at };
  }

  async handle(req: Request, path: string, who: Person): Promise<Response | null> {
    const j = (v: unknown, s = 200) => new Response(JSON.stringify(v), { status: s, headers: { "content-type": "application/json" } });
    const m0 = path.match(/^\/v1\/match(?:\/([a-z0-9]{8,20}))?$/);
    if (!m0) return null;
    if (!m0[1]) {
      if (req.method === "GET") {
        const out = [];
        for (const id of await this.mine(who.id)) {
          const m = await this.storage.get<Match>(`mt:${id}`);
          if (!m) { await this.drop(who.id, id); continue; }
          // (two weeks without anybody touching it: it's over)
          if (Date.now() - m.moved > LAST) { await this.end(m); continue; }
          const v = await this.view(m, who.id);
          out.push({ ...v, left: v.left.slice(0, 3), waiting: v.left.length });
        }
        return j({ matches: out.sort((a, b) => b.at - a.at) });
      }
      if (req.method !== "POST") return j({ error: "not here" }, 404);
      const b: any = await req.json().catch(() => ({}));
      const friends = new Set(await this.friendIds(who.id));
      const others = [...new Set<string>((Array.isArray(b.with) ? b.with : []).filter((x: unknown) => typeof x === "string" && friends.has(x) && x !== who.id))].slice(0, 5);
      if (!others.length) return j({ error: "pick a friend to do it with" }, 400);
      const kind = b.kind === "series" || b.kind === "any" ? b.kind : "movie";
      const genre = GENRES.includes(b.genre) ? (b.genre as string) : undefined;
      const people = [who.id, ...others];
      const had = await this.mine(who.id);
      if (had.length >= 12) return j({ error: "finish one of yours first" }, 409);
      const cards = await this.stack(kind, genre, people);
      if (cards.length < 5) return j({ error: "couldn't find enough to pick from. Try another kind" }, 502);
      const now = Date.now();
      const m: Match = { id: crypto.randomUUID().replace(/-/g, "").slice(0, 12), host: who.id, people, kind, genre, cards, said: {}, hits: [], at: now, moved: now };
      await this.storage.put(`mt:${m.id}`, m);
      for (const p of people) await this.storage.put(`mts:${p}`, [m.id, ...(await this.mine(p)).filter((x) => x !== m.id)].slice(0, 30));
      const what = genre ? `${genre.toLowerCase()} ${kind === "series" ? "show" : "film"}` : kind === "series" ? "a show" : "a film";
      for (const p of others) this.tell(p, who.name, `wants to pick ${genre && /^[aeiou]/i.test(genre) ? "an " : genre ? "a " : ""}${what} with you`, `couch://match/${m.id}`, cards[0]?.poster);
      return j({ match: await this.view(m, who.id) });
    }
    const m = await this.storage.get<Match>(`mt:${m0[1]}`);
    if (!m || !m.people.includes(who.id)) return j({ error: "that one's over" }, 404);
    if (req.method === "GET") return j({ match: await this.view(m, who.id) });
    if (req.method === "POST") {
      const b: any = await req.json().catch(() => ({}));
      const ids = new Set(m.cards.map((c) => c.id));
      const mine = (m.said[who.id] ??= {});
      const fresh: Card[] = [];
      for (const [id, v] of Object.entries(b.answers && typeof b.answers === "object" ? b.answers : {}).slice(0, CARDS)) {
        if (!ids.has(id) || typeof v !== "boolean") continue;
        mine[id] = v ? 1 : 0;
        const hit = m.people.every((p) => m.said[p]?.[id] === 1);
        const was = m.hits.some((h) => h.id === id);
        if (hit && !was) {
          m.hits.unshift({ id, at: Date.now() });
          fresh.push(m.cards.find((c) => c.id === id)!);
        }
        // (changed their mind)
        if (!hit && was) m.hits = m.hits.filter((h) => h.id !== id);
      }
      m.moved = Date.now();
      await this.storage.put(`mt:${m.id}`, m);
      if (fresh.length) for (const p of m.people) if (p !== who.id) this.tell(p, "It's a match", fresh.length > 1 ? `You all want ${fresh[0].name} and ${fresh.length - 1} more` : m.people.length > 2 ? `You all want to watch ${fresh[0].name}` : `You both want to watch ${fresh[0].name}`, `couch://match/${m.id}`, fresh[0].poster);
      return j({ match: await this.view(m, who.id), hit: fresh.length ? fresh : undefined });
    }
    if (req.method === "DELETE") {
      if (m.host === who.id || m.people.length <= 2) await this.end(m);
      else {
        m.people = m.people.filter((p) => p !== who.id);
        delete m.said[who.id];
        // (what they were the only one against is a match now)
        for (const c of m.cards) if (!m.hits.some((h) => h.id === c.id) && m.people.every((p) => m.said[p]?.[c.id] === 1)) m.hits.unshift({ id: c.id, at: Date.now() });
        await this.storage.put(`mt:${m.id}`, m);
        await this.drop(who.id, m.id);
      }
      return j({ ok: true });
    }
    return j({ error: "not here" }, 404);
  }

  /** an account that's deleted leaves the ones it was in */
  async gone(id: string) {
    for (const k of await this.mine(id)) {
      const m = await this.storage.get<Match>(`mt:${k}`);
      if (m) await this.end(m);
    }
    await this.storage.delete(`mts:${id}`);
  }
}
