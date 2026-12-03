// A title's one-liner and its mood (TMDB's tagline and keywords), by IMDb
// id, for the title page. Looked up once and kept for a week.
// Needs the TMDB_KEY secret; without it there is nothing to show.

const API = "https://api.themoviedb.org/3";
const KEEP = 7 * 24 * 3600_000;

type Part = { id: string; type: "movie"; name: string; poster?: string; releaseInfo?: string };
export type Extras = { tagline?: string; age?: string; mood: string[]; collection?: { name: string; items: Part[] }; at: number };

// How old you should be, the short way ("16+"), from the US rating.
const AGES: Record<string, string> = {
  G: "All", "TV-G": "All", "TV-Y": "All", PG: "7+", "TV-PG": "7+", "TV-Y7": "7+", "PG-13": "13+", "TV-14": "13+", R: "16+", "NC-17": "18+", "TV-MA": "18+",
};
function age(kind: string, full: any): string | undefined {
  let cert = "";
  if (kind === "tv") {
    const all: any[] = full.content_ratings?.results ?? [];
    cert = String((all.find((r) => r?.iso_3166_1 === "US") ?? all[0])?.rating ?? "");
  } else {
    const us: any[] = (full.release_dates?.results ?? []).find((r: any) => r?.iso_3166_1 === "US")?.release_dates ?? [];
    cert = String(us.map((d) => d?.certification).find((c) => c) ?? "");
  }
  return AGES[cert.trim().toUpperCase()];
}

export async function extras(storage: DurableObjectStorage, key: string | undefined, type: string, id: string): Promise<Extras> {
  const none: Extras = { mood: [], at: 0 };
  if (!key || !/^tt\d{5,10}$/.test(id)) return none;
  const k = `ex3:${id}`;
  const have = await storage.get<Extras>(k);
  if (have && Date.now() - have.at < KEEP) return have;
  const get = async (path: string, params = ""): Promise<any | null> => {
    try {
      const r = await fetch(`${API}${path}?api_key=${key}${params}`, { headers: { accept: "application/json" } });
      return r.ok ? await r.json() : null;
    } catch {
      return null;
    }
  };
  const found = await get(`/find/${id}`, "&external_source=imdb_id");
  if (!found) return have ?? none;
  const tv = type === "series";
  const hit = (tv ? found.tv_results?.[0] : found.movie_results?.[0]) ?? found.movie_results?.[0] ?? found.tv_results?.[0];
  const kind = hit && found.tv_results?.includes(hit) ? "tv" : "movie";
  let out: Extras = { mood: [], at: Date.now() };
  if (hit && typeof hit.id === "number") {
    const full = await get(`/${kind}/${hit.id}`, `&append_to_response=keywords,${kind === "tv" ? "content_ratings" : "release_dates"}`);
    if (!full) return have ?? none;
    const words: any[] = (kind === "tv" ? full.keywords?.results : full.keywords?.keywords) ?? [];
    const tagline = typeof full.tagline === "string" ? full.tagline.trim().slice(0, 200) : "";
    out = {
      tagline: tagline || undefined,
      age: age(kind, full),
      mood: words.map((w) => String(w?.name ?? "").trim().slice(0, 40)).filter(Boolean).slice(0, 12),
      at: Date.now(),
    };
    // a film in a series of films: the others (each looked up for its IMDb id, kept for good)
    const cid = kind === "movie" ? full.belongs_to_collection?.id : null;
    if (typeof cid === "number") {
      const col = await get(`/collection/${cid}`);
      const parts: any[] = (col?.parts ?? []).filter((p: any) => p?.poster_path && typeof p.id === "number")
        .sort((a: any, b: any) => String(a.release_date || "9").localeCompare(String(b.release_date || "9"))).slice(0, 12);
      const items: Part[] = [];
      for (const p of parts) {
        const tk = `tmid:movie:${p.id}`;
        let imdb = await storage.get<string>(tk);
        if (imdb === undefined) {
          const x = await get(`/movie/${p.id}/external_ids`);
          if (!x) continue;
          imdb = typeof x.imdb_id === "string" && /^tt\d+$/.test(x.imdb_id) ? x.imdb_id : "";
          await storage.put(tk, imdb);
        }
        if (imdb) items.push({ id: imdb, type: "movie", name: String(p.title ?? "").slice(0, 200), poster: `https://image.tmdb.org/t/p/w342${p.poster_path}`, releaseInfo: String(p.release_date ?? "").slice(0, 4) || undefined });
      }
      if (items.length >= 2) out.collection = { name: String(col?.name ?? "Collection").slice(0, 120), items };
    }
  }
  await storage.put(k, out);
  return out;
}
