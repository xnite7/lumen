// Home's "cool rows", from TMDB: what's trending, the Top 10 where you are,
// and what's on each streaming service there. Titles are handed out by IMDb
// id (what the apps open), so each TMDB title is looked up once and kept.
//
// Built a bit at a time: one call may only fetch and look up so much (the
// platform caps outgoing requests), so a first call returns what's ready
// and later ones fill in the rest. Lists are refreshed twice a day.
// Needs the TMDB_KEY secret; without it there are no rows.

type Storage = DurableObjectStorage;
type Raw = { t: "movie" | "tv"; id: number; name: string; poster?: string; backdrop?: string; year?: string };
type List = { key: string; title: string; kind: "row" | "top10" | "service" | "soon"; service?: string; items: Raw[]; at: number };

const API = "https://api.themoviedb.org/3";
const IMG = "https://image.tmdb.org/t/p";
const FRESH = 12 * 3600_000;
/// outgoing requests one call may make (well under the platform's cap)
const BUDGET = 38;

const SERVICES: [number, string][] = [
  [8, "Netflix"], [337, "Disney+"], [119, "Prime Video"], [350, "Apple TV+"], [1899, "Max"], [283, "Crunchyroll"], [531, "Paramount+"], [15, "Hulu"],
];

export class Rows {
  constructor(private storage: Storage, private key: string | undefined) {}

  private left = 0;
  private async tmdb(path: string, params = ""): Promise<any | null> {
    if (this.left <= 0) return null;
    this.left--;
    try {
      const r = await fetch(`${API}${path}?api_key=${this.key}${params}`, { headers: { accept: "application/json" } });
      return r.ok ? await r.json() : null;
    } catch {
      return null;
    }
  }

  /// (only what's out, unless asked for what's coming: nothing you can't watch yet belongs in a row)
  private raw(v: any, t?: "movie" | "tv", coming = false): Raw[] {
    const out: Raw[] = [];
    const now = new Date().toISOString().slice(0, 10);
    for (const x of Array.isArray(v?.results) ? v.results : []) {
      const type = t ?? (x.media_type === "tv" ? "tv" : x.media_type === "movie" ? "movie" : null);
      const name = x.title ?? x.name;
      if (!type || typeof x.id !== "number" || !name || !x.poster_path || x.adult) continue;
      const date = String(x.release_date ?? x.first_air_date ?? "");
      if (!coming && (!date || date > now)) continue;
      out.push({ t: type, id: x.id, name: String(name).slice(0, 200), poster: x.poster_path, backdrop: x.backdrop_path ?? undefined, year: String(x.release_date ?? x.first_air_date ?? "").slice(0, 4) || undefined });
    }
    return out;
  }

  /** The streaming services of a country: the well-known ones first, then
   *  whatever else people subscribe to there (TMDB's own list for the country,
   *  in its order), so the UAE gets its regional services and the US gets its
   *  own. Shops (rent or buy), channels sold inside another app, and the
   *  with-ads doubles of a service are left out. Kept a month. */
  private async services(cc: string): Promise<[number, string][]> {
    const k = `rows:svc:${cc}`;
    const have = await this.storage.get<{ at: number; list: [number, string][] }>(k);
    if (have && Date.now() - have.at < 30 * 86400_000) return have.list;
    const [m, t] = [await this.tmdb("/watch/providers/movie", `&watch_region=${cc}`), await this.tmdb("/watch/providers/tv", `&watch_region=${cc}`)];
    if (!m && !t) return have?.list ?? SERVICES;
    const seen = new Map<number, { name: string; rank: number }>();
    const art: Record<string, string> = {};
    for (const p of [...(m?.results ?? []), ...(t?.results ?? [])]) {
      if (typeof p?.provider_id !== "number" || typeof p.provider_name !== "string") continue;
      if (typeof p.logo_path === "string") art[String(p.provider_id)] = `${IMG}/w154${p.logo_path}`;
      const rank = Number(p.display_priorities?.[cc] ?? p.display_priority ?? 999);
      const old = seen.get(p.provider_id);
      if (!old || rank < old.rank) seen.set(p.provider_id, { name: p.provider_name, rank });
    }
    const shop = /^(apple tv|apple tv store|google play|amazon video|youtube|microsoft store|rakuten tv|fandango|vudu|sky store|chili|plex|kanopy|hoopla)\b|amazon channel|apple tv channel|roku|with ads|\bads\b|\bkids\b|free with ads/i;
    const core = SERVICES.filter(([id]) => seen.has(id));
    const rest = [...seen.entries()]
      .filter(([id, v]) => !SERVICES.some(([c]) => c === id) && !shop.test(v.name) && v.name !== "Apple TV")
      .sort((a, b) => a[1].rank - b[1].rank)
      .slice(0, Math.max(0, 16 - core.length))
      .map(([id, v]) => [id, v.name] as [number, string]);
    const list = [...core, ...rest];
    if (list.length) await this.storage.put(k, { at: Date.now(), list });
    // (their logos, alongside the ones already kept)
    const kept = await this.storage.get<{ at: number; logos: Record<string, string> }>("rows:logos");
    await this.storage.put("rows:logos", { at: kept?.at ?? Date.now(), logos: { ...(kept?.logos ?? {}), ...art } });
    return list.length ? list : SERVICES;
  }

  /** the lists for a country: kept ones while fresh, the rest fetched as far as the budget goes */
  private async lists(cc: string, region: string): Promise<List[]> {
    const services = await this.services(cc);
    const k = `rows3:${cc}`;
    const have = ((await this.storage.get<List[]>(k)) ?? []).filter((l) => l && Array.isArray(l.items));
    const by = new Map(have.map((l) => [l.key, l]));
    const want: { key: string; title: string; kind: List["kind"]; service?: string; get: () => Promise<Raw[] | null> }[] = [
      { key: "trend", title: "Trending This Week", kind: "row", get: async () => {
        const v = await this.tmdb("/trending/all/week");
        // (only what's out: a film everyone's talking about that hasn't opened yet can't be watched)
        const now = new Date().toISOString().slice(0, 10);
        return v && this.raw({ results: (v.results ?? []).filter((x: any) => { const d = String(x.release_date ?? x.first_air_date ?? ""); return d && d <= now; }) });
      } },
      { key: "topm", title: `Top 10 Movies in ${region}`, kind: "top10", get: async () => { const v = await this.tmdb("/movie/popular", `&region=${cc}`); return v && this.raw(v, "movie").slice(0, 10); } },
      { key: "tops", title: `Top 10 TV Shows in ${region}`, kind: "top10", get: async () => {
        const v = await this.tmdb("/discover/tv", `&watch_region=${cc}&with_watch_monetization_types=flatrate&sort_by=popularity.desc`);
        return v && this.raw(v, "tv").slice(0, 10);
      } },
      { key: "soon", title: "Coming Soon", kind: "soon" as const, get: async () => {
        const v = await this.tmdb("/movie/upcoming", `&region=${cc}`);
        const today = new Date().toISOString().slice(0, 10);
        return v && this.raw({ results: (v.results ?? []).filter((x: any) => String(x.release_date ?? "") > today) }, "movie", true).slice(0, 14);
      } },
      ...services.map(([id, name]) => ({
        key: `svc${id}`, title: `On ${name}`, kind: "service" as const, service: name,
        get: async () => {
          const q = `&with_watch_providers=${id}&watch_region=${cc}&with_watch_monetization_types=flatrate%7Cfree%7Cads&sort_by=popularity.desc`;
          const [m, s] = [await this.tmdb("/discover/movie", q), await this.tmdb("/discover/tv", q)];
          if (!m && !s) return null;
          // films and shows, turn about
          const a = this.raw(m, "movie").slice(0, 12), b = this.raw(s, "tv").slice(0, 12);
          const mix: Raw[] = [];
          for (let i = 0; i < 12; i++) { if (a[i]) mix.push(a[i]); if (b[i]) mix.push(b[i]); }
          return mix;
        },
      })),
    ];
    let changed = false;
    const out: List[] = [];
    for (const w of want) {
      const old = by.get(w.key);
      if (old && Date.now() - old.at < FRESH) { out.push({ ...old, title: w.title }); continue; }
      const items = this.left >= 2 ? await w.get() : null;
      if (items) { out.push({ key: w.key, title: w.title, kind: w.kind, service: w.service, items, at: Date.now() }); changed = true; }
      else if (old) out.push({ ...old, title: w.title }); // couldn't refresh now: yesterday's is better than nothing
    }
    if (changed) await this.storage.put(k, out);
    return out;
  }

  /** TMDB id → IMDb id ("" = it has none); looked up once, kept for good */
  private async imdb(items: Raw[]): Promise<Map<string, string>> {
    const keys = [...new Set(items.map((x) => `tmid:${x.t}:${x.id}`))];
    const known = new Map<string, string>();
    for (let i = 0; i < keys.length; i += 120) {
      for (const [k, v] of await this.storage.get<string>(keys.slice(i, i + 120))) known.set(k, v);
    }
    const puts: Record<string, string> = {};
    for (const x of items) {
      const k = `tmid:${x.t}:${x.id}`;
      if (known.has(k) || this.left <= 0) continue;
      const v = await this.tmdb(`/${x.t}/${x.id}/external_ids`);
      if (!v) continue; // (try again another time)
      const id = typeof v.imdb_id === "string" && /^tt\d+$/.test(v.imdb_id) ? v.imdb_id : "";
      known.set(k, id);
      puts[k] = id;
    }
    if (Object.keys(puts).length) await this.storage.put(puts);
    return known;
  }

  /** each service's logo (TMDB's provider art), kept a month */
  private async logos(cc: string): Promise<Record<string, string>> {
    const have = await this.storage.get<{ at: number; logos: Record<string, string> }>("rows:logos");
    if (have && Date.now() - have.at < 30 * 86400_000) return have.logos;
    const v = await this.tmdb("/watch/providers/movie", `&watch_region=${cc}`);
    if (!v) return have?.logos ?? {};
    const logos: Record<string, string> = {};
    for (const p of Array.isArray(v.results) ? v.results : []) {
      if (typeof p?.provider_id === "number" && typeof p.logo_path === "string") logos[String(p.provider_id)] = `${IMG}/w154${p.logo_path}`;
    }
    // (a service this country doesn't list keeps the logo it had)
    const all = { ...(have?.logos ?? {}), ...logos };
    await this.storage.put("rows:logos", { at: Date.now(), logos: all });
    return all;
  }

  /** Arabic collections (Egyptian, Khaleeji, Levant, Maghreb, comedy, new): each a few rows, from TMDB's
   *  Arabic-language titles by country. Built a bit at a time like the rows; kept a day. */
  async arabic(): Promise<{ collections: any[]; filling: boolean }> {
    if (!this.key) return { collections: [], filling: false };
    this.left = BUDGET;
    const ago = new Date(Date.now() - 365 * 86400_000).toISOString().slice(0, 10);
    const d = (t: "movie" | "tv", q: string) => async () => {
      const v = await this.tmdb(`/discover/${t}`, `&with_original_language=ar&sort_by=popularity.desc&include_adult=false${q}`);
      return v && this.raw(v, t);
    };
    const defs: { key: string; name: string; flavour: string; blurb: string; rows: { key: string; title: string; get: () => Promise<Raw[] | null> }[] }[] = [
      { key: "egypt", name: "Egyptian", flavour: "egyptian", blurb: "Cairo's series, films and the classics", rows: [
        { key: "eg-tv", title: "Egyptian Series", get: d("tv", "&with_origin_country=EG") },
        { key: "eg-mv", title: "Egyptian Movies", get: d("movie", "&with_origin_country=EG") },
        { key: "eg-old", title: "Egyptian Classics", get: d("movie", "&with_origin_country=EG&primary_release_date.lte=1999-12-31&sort_by=vote_count.desc") },
      ] },
      { key: "gulf", name: "Khaleeji", flavour: "gulf", blurb: "Saudi, Emirati, Kuwaiti and the rest of the Gulf", rows: [
        { key: "gl-tv", title: "Khaleeji Series", get: d("tv", "&with_origin_country=SA|AE|KW|QA|BH|OM") },
        { key: "gl-mv", title: "Khaleeji Movies", get: d("movie", "&with_origin_country=SA|AE|KW|QA|BH|OM") },
      ] },
      { key: "levant", name: "Syrian & Lebanese", flavour: "levant", blurb: "From Damascus, Beirut and Amman", rows: [
        { key: "lv-tv", title: "Syrian & Lebanese Series", get: d("tv", "&with_origin_country=SY|LB|JO|PS") },
        { key: "lv-mv", title: "Syrian & Lebanese Movies", get: d("movie", "&with_origin_country=SY|LB|JO|PS") },
      ] },
      { key: "maghreb", name: "Maghreb", flavour: "maghreb", blurb: "Moroccan, Algerian and Tunisian", rows: [
        { key: "mg-tv", title: "Maghreb Series", get: d("tv", "&with_origin_country=MA|DZ|TN") },
        { key: "mg-mv", title: "Maghreb Movies", get: d("movie", "&with_origin_country=MA|DZ|TN") },
      ] },
      { key: "comedy", name: "Arabic Comedy", flavour: "comedy", blurb: "Something to laugh at", rows: [
        { key: "cm-mv", title: "Comedy Movies", get: d("movie", "&with_genres=35") },
        { key: "cm-tv", title: "Comedy Series", get: d("tv", "&with_genres=35") },
      ] },
      { key: "new", name: "New in Arabic", flavour: "arabic", blurb: "Out in the last year", rows: [
        { key: "nw-tv", title: "New Arabic Series", get: d("tv", `&first_air_date.gte=${ago}`) },
        { key: "nw-mv", title: "New Arabic Movies", get: d("movie", `&primary_release_date.gte=${ago}`) },
      ] },
    ];
    const k = "rows:arabic";
    const have = new Map(((await this.storage.get<List[]>(k)) ?? []).filter((l) => l && Array.isArray(l.items)).map((l) => [l.key, l]));
    let changed = false;
    const lists = new Map<string, List>();
    for (const c of defs) for (const r of c.rows) {
      const old = have.get(r.key);
      if (old && Date.now() - old.at < 2 * FRESH) { lists.set(r.key, old); continue; }
      const items = this.left >= 2 ? await r.get() : null;
      if (items) { lists.set(r.key, { key: r.key, title: r.title, kind: "row", items, at: Date.now() }); changed = true; }
      else if (old) lists.set(r.key, old);
    }
    if (changed) await this.storage.put(k, [...lists.values()]);
    const ids = await this.imdb([...lists.values()].flatMap((l) => l.items));
    let filling = this.left <= 1 || lists.size < defs.reduce((n, c) => n + c.rows.length, 0);
    const collections: any[] = [];
    for (const c of defs) {
      const rows: any[] = [];
      for (const r of c.rows) {
        const l = lists.get(r.key);
        if (!l) continue;
        const items = l.items
          .map((x) => ({ x, id: ids.get(`tmid:${x.t}:${x.id}`) }))
          .filter((p) => { if (p.id === undefined) filling = true; return !!p.id; })
          .map(({ x, id }) => ({ id, type: x.t === "tv" ? "series" : "movie", name: x.name, poster: `${IMG}/w342${x.poster}`, background: x.backdrop ? `${IMG}/w780${x.backdrop}` : undefined, releaseInfo: x.year }));
        if (items.length >= 5) rows.push({ title: r.title, items });
      }
      if (!rows.length) continue;
      const lead = rows[0].items.find((x: any) => x.background) ?? rows[0].items[0];
      collections.push({ key: c.key, name: c.name, flavour: c.flavour, blurb: c.blurb, poster: lead.poster, background: lead.background, rows });
    }
    return { collections, filling };
  }

  async get(country: string): Promise<{ rows: any[]; filling: boolean }> {
    if (!this.key) return { rows: [], filling: false };
    const cc = /^[A-Za-z]{2}$/.test(country) ? country.toUpperCase() : "US";
    let region = cc;
    try { region = new Intl.DisplayNames(["en"], { type: "region" }).of(cc) ?? cc; } catch { /* the code will do */ }
    this.left = BUDGET;
    const lists = await this.lists(cc, ["United States", "United Kingdom", "Netherlands", "Philippines"].includes(region) ? `the ${region}` : region);
    const logos = lists.some((l) => l.kind === "service") ? await this.logos(cc) : {};
    const ids = await this.imdb(lists.flatMap((l) => l.items));
    // (more services than one call can fetch: the rest come with the next asks)
    let filling = this.left <= 1;
    const rows: any[] = [];
    for (const l of lists) {
      const items = l.items
        .map((x) => ({ x, id: ids.get(`tmid:${x.t}:${x.id}`) }))
        .filter((p) => { if (p.id === undefined) filling = true; return !!p.id; })
        .map(({ x, id }) => ({ id, type: x.t === "tv" ? "series" : "movie", name: x.name, poster: `${IMG}/w342${x.poster}`, background: x.backdrop ? `${IMG}/w780${x.backdrop}` : undefined, releaseInfo: x.year }));
      // a row worth showing (a service that isn't in this country comes back empty)
      if (items.length >= (l.kind === "top10" ? 6 : l.kind === "soon" ? 3 : 5)) rows.push({ key: l.key, title: l.title, kind: l.kind, service: l.service, logo: l.kind === "service" ? logos[l.key.slice(3)] : undefined, items });
    }
    return { rows, filling };
  }
}
