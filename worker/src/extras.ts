// A title's one-liner and its mood (TMDB's tagline and keywords), by IMDb
// id, for the title page. Looked up once and kept for a week.
// Needs the TMDB_KEY secret; without it there is nothing to show.

const API = "https://api.themoviedb.org/3";
const KEEP = 7 * 24 * 3600_000;

export type Extras = { tagline?: string; mood: string[]; at: number };

export async function extras(storage: DurableObjectStorage, key: string | undefined, type: string, id: string): Promise<Extras> {
  const none: Extras = { mood: [], at: 0 };
  if (!key || !/^tt\d{5,10}$/.test(id)) return none;
  const k = `ex:${id}`;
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
    const full = await get(`/${kind}/${hit.id}`, "&append_to_response=keywords");
    if (!full) return have ?? none;
    const words: any[] = (kind === "tv" ? full.keywords?.results : full.keywords?.keywords) ?? [];
    const tagline = typeof full.tagline === "string" ? full.tagline.trim().slice(0, 200) : "";
    out = {
      tagline: tagline || undefined,
      mood: words.map((w) => String(w?.name ?? "").trim().slice(0, 40)).filter(Boolean).slice(0, 12),
      at: Date.now(),
    };
  }
  await storage.put(k, out);
  return out;
}
