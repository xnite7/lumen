// An actor's (or a creator's) page: their picture, a few lines about them, and what they're in,
// best known first. From TMDB by name (the apps only have names), kept a week.
// Each title is filed under its IMDb id so the apps open it like any other.

const API = "https://api.themoviedb.org/3";
const IMG = "https://image.tmdb.org/t/p";

type Item = { id: string; type: "movie" | "series"; name: string; poster?: string; releaseInfo?: string };
export type Person = { name: string; photo?: string; bio?: string; born?: string; known?: string; items: Item[] };

export async function person(key: string | undefined, name: string, ctx: ExecutionContext): Promise<Response> {
  const json = (v: unknown, keep = true) => new Response(JSON.stringify(v), { headers: { "content-type": "application/json", "cache-control": keep ? "public, max-age=604800" : "no-store" } });
  const clean = name.trim().slice(0, 80);
  if (!key || !clean) return json({ name: clean, items: [] }, false);
  const cache = caches.default;
  const k = new Request(`https://couch.people/v2/${encodeURIComponent(clean.toLowerCase())}`);
  const hit = await cache.match(k);
  if (hit) return hit;
  const get = async (p: string, q = "") => (await fetch(`${API}${p}?api_key=${key}${q}`)).json() as Promise<any>;
  const found = await get("/search/person", `&query=${encodeURIComponent(clean)}`);
  const p = (found?.results ?? []).sort((a: any, b: any) => (b.popularity ?? 0) - (a.popularity ?? 0))[0];
  if (!p) return json({ name: clean, items: [] }, false);
  const full = await get(`/person/${p.id}`, "&append_to_response=combined_credits");
  const directing = full.known_for_department === "Directing" || full.known_for_department === "Writing";
  const credits: any[] = directing
    ? (full.combined_credits?.crew ?? []).filter((c: any) => ["Director", "Creator", "Writer", "Screenplay"].includes(c.job))
    : (full.combined_credits?.cast ?? []).filter((c: any) => !(c.genre_ids ?? []).includes(10767) && !(c.genre_ids ?? []).includes(10763)); // no talk shows or news
  const seen = new Set<string>();
  const top = credits
    .filter((c) => c.poster_path && (c.media_type === "movie" || c.media_type === "tv"))
    .filter((c) => seen.has(`${c.media_type}${c.id}`) ? false : (seen.add(`${c.media_type}${c.id}`), true))
    .sort((a, b) => (b.vote_count ?? 0) - (a.vote_count ?? 0))
    .slice(0, 24);
  // (the apps open titles by IMDb id)
  const items = (await Promise.all(top.map(async (c): Promise<Item | null> => {
    const x = await get(`/${c.media_type}/${c.id}/external_ids`).catch(() => null);
    const id = typeof x?.imdb_id === "string" && /^tt\d+$/.test(x.imdb_id) ? x.imdb_id : "";
    if (!id) return null;
    const date = String(c.release_date ?? c.first_air_date ?? "");
    return { id, type: c.media_type === "tv" ? "series" : "movie", name: String(c.title ?? c.name ?? ""), poster: `${IMG}/w342${c.poster_path}`, releaseInfo: date.slice(0, 4) || undefined };
  }))).filter((x): x is Item => !!x);
  const out: Person = {
    name: String(full.name ?? clean),
    photo: full.profile_path ? `${IMG}/w342${full.profile_path}` : undefined,
    bio: typeof full.biography === "string" && full.biography ? full.biography.slice(0, 1200) : undefined,
    born: full.birthday ?? undefined,
    known: full.known_for_department ?? undefined,
    items,
  };
  const res = json(out, items.length > 0);
  if (items.length) ctx.waitUntil(cache.put(k, res.clone()));
  return res;
}
