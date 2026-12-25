// A title's one-liner and its mood (TMDB's tagline and keywords), by IMDb
// id, for the title page. Looked up once and kept for a week.
// Needs the TMDB_KEY secret; without it there is nothing to show.

const API = "https://api.themoviedb.org/3";
const KEEP = 7 * 24 * 3600_000;

type Part = { id: string; type: "movie"; name: string; poster?: string; releaseInfo?: string };
export type Extras = { tagline?: string; age?: string; reasons?: string[]; backdrop?: string; tall?: string; /** a scene "after" the credits, "during" them, or "both" */ stay?: string; service?: { name: string; logo?: string; wordmark?: string; network?: number }; mood: string[]; collection?: { name: string; items: Part[] }; at: number };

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

// Why it's rated so ("violence", "language"), where a ratings board says: the US one first,
// then the other English-speaking ones.
function reasons(kind: string, full: any): string[] | undefined {
  const all: any[] = (kind === "tv" ? full.content_ratings?.results : full.release_dates?.results) ?? [];
  for (const cc of ["US", "GB", "AU", "CA", "IE", "NZ"]) {
    const r = all.find((x) => x?.iso_3166_1 === cc);
    if (!r) continue;
    const from: any[] = kind === "tv" ? [r] : r.release_dates ?? [];
    const d = [...new Set(from.flatMap((x) => (Array.isArray(x?.descriptors) ? x.descriptors : [])).map((s: unknown) => String(s).trim().toLowerCase()).filter((s) => s && s.length <= 40))];
    if (d.length) return d.slice(0, 4);
  }
  return undefined;
}

// The title's artwork with no words on it (so its logo can sit on top without saying the name twice).
function clean(full: any): string | undefined {
  const all: any[] = (full.images?.backdrops ?? []).filter((b: any) => b?.file_path && !b.iso_639_1 && (b.width ?? 0) >= 1280);
  all.sort((a, b) => (Number(b.vote_average) || 0) - (Number(a.vote_average) || 0) || (Number(b.vote_count) || 0) - (Number(a.vote_count) || 0));
  return all[0] ? `https://image.tmdb.org/t/p/w1280${all[0].file_path}` : undefined;
}

// The title's art standing up, with no words on it: a textless poster (for full-screen phones, the clips page).
function tall(full: any): string | undefined {
  const all: any[] = (full.images?.posters ?? []).filter((p: any) => p?.file_path && !p.iso_639_1 && (p.height ?? 0) >= 1200);
  all.sort((a, b) => (Number(b.vote_average) || 0) - (Number(a.vote_average) || 0) || (Number(b.vote_count) || 0) - (Number(a.vote_count) || 0));
  return all[0] ? `https://image.tmdb.org/t/p/w780${all[0].file_path}` : undefined;
}

// The one service a title belongs to: the network that made a series, or the
// only place a film streams. [network id, provider id, name]
const HOMES: [number, number, string][] = [
  [213, 8, "Netflix"], [2552, 350, "Apple TV+"], [1024, 9, "Prime Video"], [2739, 337, "Disney+"],
  [3186, 1899, "Max"], [453, 15, "Hulu"], [4330, 531, "Paramount+"], [3353, 386, "Peacock"],
];
function home(kind: string, full: any): { name: string; logo?: string; wordmark?: string; network?: number } | undefined {
  const regions: any = full["watch/providers"]?.results ?? {};
  const flat = (cc: string): any[] => regions[cc]?.flatrate ?? [];
  let hit: [number, number, string] | undefined;
  if (kind === "tv") {
    const nets = new Set<number>((full.networks ?? []).map((n: any) => Number(n?.id)));
    hit = HOMES.find((h) => nets.has(h[0]));
  } else {
    // a film: streaming in one place only (its with-ads tier is the same place)
    const us = [...new Set(flat("US").map((p: any) => Number(p?.provider_id)).map((id) => (id === 1796 ? 8 : id)))];
    if (us.length === 1) hit = HOMES.find((h) => h[1] === us[0]);
  }
  if (!hit) return undefined;
  let logo: string | undefined;
  for (const cc of Object.keys(regions)) {
    const p = flat(cc).find((x: any) => Number(x?.provider_id) === hit![1]);
    if (p?.logo_path) { logo = `https://image.tmdb.org/t/p/w92${p.logo_path}`; break; }
  }
  // its wide name mark (the network's own logo, as TMDB has it)
  const net = (full.networks ?? []).find((n: any) => Number(n?.id) === hit![0]);
  const wordmark = net?.logo_path ? `https://image.tmdb.org/t/p/w300${net.logo_path}` : undefined;
  return { name: hit[2], logo, wordmark, network: hit[0] };
}

export async function extras(storage: DurableObjectStorage, key: string | undefined, type: string, id: string): Promise<Extras> {
  const none: Extras = { mood: [], at: 0 };
  if (!key || !/^tt\d{5,10}$/.test(id)) return none;
  const k = `ex8:${id}`;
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
    const full = await get(`/${kind}/${hit.id}`, `&append_to_response=keywords,images,watch/providers,${kind === "tv" ? "content_ratings" : "release_dates"}&include_image_language=null`);
    if (!full) return have ?? none;
    const words: any[] = (kind === "tv" ? full.keywords?.results : full.keywords?.keywords) ?? [];
    const tagline = typeof full.tagline === "string" ? full.tagline.trim().slice(0, 200) : "";
    out = {
      tagline: tagline || undefined,
      age: age(kind, full),
      reasons: reasons(kind, full),
      backdrop: clean(full),
      tall: tall(full),
      service: await (async () => {
        const sv = home(kind, full);
        // (a film has no network: its service's name mark is looked up by the network's id)
        if (sv && !sv.wordmark && sv.network) {
          const n = await get(`/network/${sv.network}`);
          if (n?.logo_path) sv.wordmark = `https://image.tmdb.org/t/p/w300${n.logo_path}`;
        }
        return sv;
      })(),
      mood: words.map((w) => String(w?.name ?? "").trim().slice(0, 40)).filter((w) => w && !/creditsstinger$/i.test(w)).slice(0, 12),
      stay: (() => {
        const has = (t: string) => words.some((w) => String(w?.name ?? "").toLowerCase() === t);
        const [during, after] = [has("duringcreditsstinger"), has("aftercreditsstinger")];
        return during && after ? "both" : after ? "after" : during ? "during" : undefined;
      })(),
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
