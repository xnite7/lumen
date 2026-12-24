// The novel a title comes from, for its page: which book (or which books, in order), who wrote it, its
// cover, what it's about, and where it can be read. Looked up once per title and kept.
//
// Which book: two lists say, made on 24 December 2026, because neither place lets a server ask often. They
// aren't part of the server itself (it's near Cloudflare's 3 MB): they're read from the repo's main branch.
//   books.txt         from Wikidata ("based on"): IMDb id, the book, who wrote it, the year it came out (or
//                     a + for a whole series). Some sixty were added by hand.
//   light-novels.txt  from AniList, for anime: IMDb id, the name, who wrote it, the year, how many volumes,
//                     AniList's own id, and its cover.
// For a title newer than the lists: AniList and Wikidata themselves, if they'll answer, then TMDB's writing
// credit ("Novel: Frank Herbert") and a book of the same name.
// The book itself: Open Library, which also knows a series and its order.
// Comics and manga aren't novels: those titles have none.

const DAY = 86400_000;

const WHERE = "https://raw.githubusercontent.com/xnite7/lumen/main/worker/src/";
const kept = new Map<string, { text: string; at: number }>();
/** One of the lists: from the repo, once a day at most, with a copy in the bucket for when GitHub doesn't answer.
 *  undefined = neither did. */
export async function list(file: "books.txt" | "light-novels.txt", bucket?: R2Bucket): Promise<string | undefined> {
  const have = kept.get(file);
  if (have && Date.now() - have.at < DAY) return have.text;
  const r = await fetch(WHERE + file, { headers: UA, signal: AbortSignal.timeout(9000) }).catch(() => null);
  let text = r?.ok ? await r.text().catch(() => "") : "";
  if (text.startsWith("\ntt")) await bucket?.put(`data/${file}`, text).catch(() => {});
  else text = (await (await bucket?.get(`data/${file}`).catch(() => null))?.text().catch(() => "")) ?? "";
  if (!text) return have?.text;
  kept.set(file, { text, at: Date.now() });
  return text;
}
/** the light novel an anime was made from, by its line in that list */
async function drawnFrom(LIST: string, id: string): Promise<Book | null> {
  const i = LIST.indexOf(`\n${id}\t`);
  if (i < 0) return null;
  const [, title, author, year, volumes, at, cover] = LIST.slice(i + 1, LIST.indexOf("\n", i + 1)).split("\t");
  // (what it's about, if they'll say)
  const m = await fetch("https://graphql.anilist.co", { method: "POST", headers: { ...UA, "content-type": "application/json" }, body: JSON.stringify({ query: "query($i:Int){Media(id:$i){description(asHtml:false)}}", variables: { i: Number(at) } }), signal: AbortSignal.timeout(5000) })
    .then((r) => (r.ok ? (r.json() as Promise<any>) : null))
    .catch(() => null);
  return {
    kind: "light novel",
    books: [{ title, author: author || undefined, year: Number(year) || undefined, volumes: Number(volumes) || undefined, cover: `https://s4.anilist.co/file/anilistcdn/media/manga/cover/large/${cover}`, about: about(m?.data?.Media?.description), link: `https://anilist.co/manga/${at}` }],
  };
}
/** its line in the list (never read as a whole: only searched) */
export function listed(LIST: string, id: string): { title: string; author?: string; series: boolean; year?: number } | null {
  const i = LIST.indexOf(`\n${id}\t`);
  if (i < 0) return null;
  const [, title, author, more] = LIST.slice(i + 1, LIST.indexOf("\n", i + 1)).split("\t");
  return { title, author: author || undefined, series: more === "+", year: more && more !== "+" ? Number(more) : undefined };
}
const UA = { "user-agent": "midnite-couch/1.0 (https://midnite.club)", accept: "application/json" };

export type Novel = { title: string; author?: string; year?: number; pages?: number; volumes?: number; cover: string; about?: string; /** out of copyright: the whole text, free */ read?: string; link: string; /** its place in the series */ n?: number };
export type Book = { kind: "novel" | "light novel"; series?: string; /** which of them this title is */ at?: number; books: Novel[] };
type Kept = { book: Book | null; at: number; /** a source didn't answer: asked again sooner */ shaky?: boolean };

/** null = there's nothing; undefined = it didn't answer */
async function get(url: string, init: RequestInit = {}): Promise<any | null | undefined> {
  for (let go = 0; go < 2; go++) {
    try {
      const r = await fetch(url, { ...init, headers: { ...UA, ...(init.headers ?? {}) }, signal: AbortSignal.timeout(9000) });
      if (r.ok) return await r.json();
      if (r.status === 404) return null;
      await r.body?.cancel();
      if (r.status !== 429 && r.status < 500) return undefined;
    } catch {}
    if (!go) await new Promise((ok) => setTimeout(ok, 700));
  }
  return undefined;
}

/** "The Lord of the Rings: Part 1" and "lord of the rings part 1" are the same words */
export const plain = (s: unknown) =>
  String(s ?? "").normalize("NFKD").replace(/[\u0300-\u036f]/g, "").toLowerCase().replace(/&/g, " and ").replace(/['’]/g, "").replace(/[^\p{L}\p{N}]+/gu, " ").trim().replace(/^(the|a|an) /, "");

// ------------------------------------------------------------ Open Library

const FIELDS = "key,title,author_name,first_publish_year,cover_i,edition_count,number_of_pages_median,ebook_access,id_project_gutenberg,series_name,series_position,editions,editions.title,editions.language,editions.cover_i";
type Doc = { key: string; title: string; author_name?: string[]; first_publish_year?: number; cover_i?: number; edition_count?: number; number_of_pages_median?: number; ebook_access?: string; id_project_gutenberg?: string[]; series_name?: string[]; series_position?: string[]; n?: number; editions?: { docs?: { title?: string; language?: string[]; cover_i?: number }[] } };
/** the name it has in English, when it was written in another language ("Krew elfów" is "Blood of Elves") */
function english(d: Doc): { title: string; cover?: number } | null {
  const e = d.editions?.docs?.[0];
  const t = String(e?.title ?? "").replace(/\s*[([].*$/, "").trim();
  if (!t || !e?.language?.includes("eng") || !/^[\p{Script=Latin}\p{N}\p{P}\p{S}\s]+$/u.test(t)) return null;
  const [a, b] = [plain(t), plain(d.title)];
  return a.includes(b) || b.includes(a) ? null : { title: t, cover: e.cover_i };
}

async function search(q: Record<string, string>): Promise<Doc[] | undefined> {
  const r = await get(`https://openlibrary.org/search.json?${new URLSearchParams({ ...q, lang: "en", fields: FIELDS })}`);
  return r === undefined ? undefined : ((r?.docs ?? []) as Doc[]);
}
/** many books in one, study guides, colouring books */
const NOT_IT = /\b(box(ed)? set|collection set|books? set|coll?ou?ring book|calendar|companion|study guide|summary|sparknotes|cliffs ?notes|screenplay|graphic novel|trilogy collection|\d+ books?|\d+-\d+)\b| \/ /i;

/** the one that is that book: the same name, and the most editions */
async function find(title: string, author?: string): Promise<Doc | null | undefined> {
  const all = await search({ title, ...(author ? { author } : {}), sort: "editions", limit: "20" });
  if (!all) return undefined;
  const want = plain(title);
  const same = all.filter((d) => d.cover_i && (plain(d.title) === want || plain(english(d)?.title) === want) && !NOT_IT.test(d.title));
  same.sort((a, b) => (b.edition_count ?? 0) - (a.edition_count ?? 0));
  return same[0] ?? null;
}
/** a series, in order, each book once */
async function inSeries(name: string, author?: string): Promise<Doc[] | undefined> {
  const all = await search({ q: `series_name:"${name.replace(/["\\]/g, " ")}"${author ? ` author_name:"${author.replace(/["\\]/g, " ")}"` : ""}`, sort: "editions", limit: "60" });
  if (!all) return undefined;
  const at = new Map<number, Doc>();
  for (const d of all) {
    const i = (d.series_name ?? []).findIndex((s) => plain(s) === plain(name));
    const n = Number(d.series_position?.[i]);
    // (whole numbers only: 1.5 is a short story, 1-3 is a box)
    if (i < 0 || !Number.isInteger(n) || n < 1 || n > 40 || !d.cover_i || NOT_IT.test(d.title) || at.has(n)) continue;
    at.set(n, { ...d, n });
  }
  // from the first, for as long as none is missing (they only know some of a long one: "28, 30, 31" is no order)
  const out: Doc[] = [];
  for (let n = 1; at.has(n) && n <= 12; n++) out.push(at.get(n)!);
  return out;
}

/** what it's about: the first proper paragraph, without where it was copied from */
export function about(raw: unknown): string | undefined {
  const s = String((raw as any)?.value ?? raw ?? "");
  const t = s
    .split(/\r?\n-{3,}|\r?\n\*{3,}|\(\[?source|\[source\]|\*\*(?:also )?contained in|contains?:/i)[0]
    .replace(/\[([^\]]+)\](\([^)]*\)|\[[^\]]*\])/g, "$1")
    .replace(/<[^>]+>|\*+|__|\[\d+\]/g, "")
    .replace(/\s+/g, " ")
    .trim();
  return t.length < 40 ? undefined : t.length <= 700 ? t : t.slice(0, 700).replace(/\s+\S*$/, "") + "…";
}

async function novel(d: Doc, author?: string, translated = false, year?: number): Promise<Novel> {
  const w = await get(`https://openlibrary.org${d.key}.json`);
  const pg = d.id_project_gutenberg?.[0];
  const en = translated ? english(d) : null;
  return {
    // ("A Lion Among Men (The Wicked Years, Book 3)")
    title: (en?.title ?? d.title).replace(/\s*\([^)]*(?:\bbook\b|\bvol|#|series|trilogy|saga)[^)]*\)\s*$/i, "").slice(0, 160),
    author: (author ?? d.author_name?.[0])?.slice(0, 100),
    // (0: nobody knows, and theirs is only an edition's. The Odyssey isn't from 1946)
    year: year === 0 ? undefined : (year ?? d.first_publish_year),
    pages: d.number_of_pages_median && d.number_of_pages_median > 20 ? d.number_of_pages_median : undefined,
    cover: `https://covers.openlibrary.org/b/id/${en?.cover ?? d.cover_i}-L.jpg`,
    about: about(w?.description),
    read: pg && /^\d+$/.test(pg) ? `https://www.gutenberg.org/ebooks/${pg}` : undefined,
    link: `https://openlibrary.org${d.key}`,
    n: d.n,
  };
}

/** written in another language: one of its titles has a letter English hasn't ("Wieża Jaskółki") */
const foreign = (all: Doc[]) => all.some((d) => /[^\u0000-\u007f\u2010-\u2026]/.test(d.title.normalize("NFC")));
const row = (all: Doc[], author?: string, own?: { at: number; title?: string; year?: number }) =>
  Promise.all(all.map((x, i) => (i === own?.at ? novel({ ...x, title: own.title ?? x.title }, author, foreign(all), own.year) : novel(x, author, foreign(all)))));

/** a book, and the rest of its series when it's in one */
async function whole(d: Doc, author?: string, year?: number, title?: string): Promise<Book> {
  // (its name the way it's usually written: they often have "The queen's gambit")
  if (title && plain(title) === plain(d.title)) d = { ...d, title };
  const name = d.series_name?.[0];
  const by = author ?? d.author_name?.[0];
  const rest = name ? await inSeries(name, by) : undefined;
  const at = (rest ?? []).findIndex((x) => x.key === d.key || plain(x.title) === plain(d.title));
  if (name && rest && rest.length > 1 && at >= 0) return { kind: "novel", series: name.slice(0, 120), at, books: await row(rest, by, { at, year, title: d.title }) };
  return { kind: "novel", books: [await novel(d, by, foreign([d]), year)] };
}

/** a book by its name, or a series by its name. null = Open Library hasn't got it */
export async function named(title: string, author?: string, series = false, year?: number): Promise<Book | null | undefined> {
  if (series) {
    // (a series can have had more than one author: then anyone's)
    let all = await inSeries(title, author);
    if (all && !all.length && author) all = await inSeries(title);
    if (all === undefined) return undefined;
    if (all.length) return { kind: "novel", series: title.slice(0, 120), books: await row(all) };
  }
  // (their name for the author can be spelled another way: then the title alone, if only one book is called that)
  let d = await find(title, author);
  if (d === null && author) d = await find(title);
  return d ? whole(d, author, year, title) : d;
}

// ---------------------------------------------------------------- Wikidata

const WD = "https://www.wikidata.org/w/api.php?format=json&";
const claims = (e: any, p: string): any[] => (e?.claims?.[p] ?? []).filter((s: any) => s?.rank !== "deprecated" && s?.mainsnak?.datavalue).map((s: any) => s.mainsnak.datavalue.value);
const name = (e: any): string => e?.labels?.en?.value ?? e?.labels?.mul?.value ?? "";
/** the series itself ("A Song of Ice and Fire"), not one book of it */
const SERIES = /series|trilogy|tetralogy|cycle|saga/i;
const WRITTEN = /novel|\bbook|literary|novella|short stor|fairy tale|poem|memoir|biograph|written work|trilogy|tetralogy|children's|fiction/i;
const DRAWN = /comic|manga|manhwa|manhua|webtoon|graphic novel|film|television|video game|character|play\b|musical|franchise|anime/i;

async function entities(ids: string[], props: string): Promise<Record<string, any> | undefined> {
  if (!ids.length) return {};
  const r = await get(`${WD}action=wbgetentities&ids=${ids.slice(0, 50).join("|")}&props=${props}&languages=en|mul`);
  return r === undefined ? undefined : (r?.entities ?? {});
}

async function wikidata(id: string): Promise<Book | null | undefined> {
  const s = await get(`${WD}action=query&list=search&srlimit=1&srsearch=${encodeURIComponent(`haswbstatement:P345=${id}`)}`);
  if (s === undefined) return undefined;
  const film = s?.query?.search?.[0]?.title;
  if (!film || !/^Q\d+$/.test(film)) return null;
  const from = await get(`${WD}action=wbgetclaims&entity=${film}&property=P144`);
  if (from === undefined) return undefined;
  const ids = claims(from, "P144").map((v) => v?.id).filter((x) => /^Q\d+$/.test(x ?? "")).slice(0, 6);
  if (!ids.length) return null;
  const items = await entities(ids, "labels|claims");
  if (!items) return undefined;
  const more = [...new Set(ids.flatMap((i) => [...claims(items[i], "P31"), ...claims(items[i], "P50").slice(0, 1)].map((v) => v?.id)).filter(Boolean))] as string[];
  const words = await entities(more, "labels");
  if (!words) return undefined;
  let quiet = false;
  for (const i of ids) {
    const e = items[i];
    const types = claims(e, "P31").map((v) => name(words[v?.id]));
    if (!name(e) || !types.some((t) => WRITTEN.test(t)) || types.some((t) => DRAWN.test(t))) continue;
    const author = name(words[claims(e, "P50")[0]?.id]) || undefined;
    const b = await named(name(e), author, types.some((t) => SERIES.test(t)));
    if (b === undefined) quiet = true;
    if (b) return b;
  }
  return quiet ? undefined : null;
}

// ----------------------------------------------------------------- AniList

const ANI = `query($s:String){Page(perPage:5){media(search:$s,type:ANIME){title{romaji english native} startDate{year} relations{edges{relationType(version:2) node{...N relations{edges{relationType(version:2) node{...N}}}}}}}}}
fragment N on Media{format title{romaji english} volumes startDate{year} siteUrl description(asHtml:false) coverImage{extraLarge} staff(perPage:6){edges{role node{name{full}}}}}`;

export async function lightNovel(names: string[], year?: number): Promise<Book | null | undefined> {
  const r = await get("https://graphql.anilist.co", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ query: ANI, variables: { s: names[0] } }) });
  if (r === undefined) return undefined;
  const want = new Set(names.map(plain).filter(Boolean));
  const all: any[] = r?.data?.Page?.media ?? [];
  const same = all.filter((m) => [m?.title?.romaji, m?.title?.english, m?.title?.native].some((t) => want.has(plain(t))));
  // (the first season has the same name as the show; a remake years later doesn't count)
  const show = same.find((m) => !year || Math.abs((m.startDate?.year ?? year) - year) <= 1) ?? same[0];
  const source = (m: any): any[] => (m?.relations?.edges ?? []).filter((e: any) => e?.relationType === "SOURCE").map((e: any) => e.node);
  const near = source(show);
  // (a comic made from a novel first: that novel)
  const n = near.find((x) => x?.format === "NOVEL") ?? near.flatMap(source).find((x) => x?.format === "NOVEL");
  if (!n?.coverImage?.extraLarge) return null;
  const by = (n.staff?.edges ?? []).find((e: any) => /^(story|original story|story & art|original creator)/i.test(e?.role ?? ""))?.node?.name?.full;
  return {
    kind: "light novel",
    books: [{ title: String(n.title?.english ?? n.title?.romaji ?? "").slice(0, 160), author: by ? String(by).slice(0, 100) : undefined, year: n.startDate?.year ?? undefined, volumes: n.volumes ?? undefined, cover: n.coverImage.extraLarge, about: about(n.description), link: String(n.siteUrl) }],
  };
}

// -------------------------------------------------------------------- TMDB

async function credited(key: string, kind: "movie" | "tv", hit: any): Promise<Book | null | undefined> {
  const c = await get(`https://api.themoviedb.org/3/${kind}/${hit.id}/${kind === "tv" ? "aggregate_credits" : "credits"}?api_key=${key}`);
  if (c === undefined) return undefined;
  const jobs = (x: any): string[] => (x?.jobs ? x.jobs.map((j: any) => j?.job) : [x?.job]);
  const who = (c?.crew ?? []).find((x: any) => jobs(x).some((j) => /^(novel|book|novella|short story)$/i.test(j ?? "")))?.name;
  if (!who) return null;
  const title = String(hit.title ?? hit.name ?? "");
  // ("Dune: Part Two" is Dune)
  for (const t of [...new Set([title, title.split(/:| - /)[0]])]) {
    const d = await find(t, who);
    if (d === undefined) return undefined;
    if (d) return whole(d, who);
  }
  return null;
}

// ---------------------------------------------------------------- together

export async function book(storage: DurableObjectStorage, key: string | undefined, id: string, bucket?: R2Bucket): Promise<Book | null> {
  if (!/^tt\d{5,10}$/.test(id)) return null;
  const k = `bk2:${id}`;
  const have = await storage.get<Kept>(k);
  if (have && Date.now() - have.at < (have.shaky ? DAY / 4 : have.book ? 90 * DAY : 30 * DAY)) return have.book;
  const seen = key ? await get(`https://api.themoviedb.org/3/find/${id}?api_key=${key}&external_source=imdb_id`) : null;
  const tv = seen?.tv_results?.[0], hit = seen?.movie_results?.[0] ?? tv;
  const kind = hit && hit === tv ? "tv" : "movie";
  let out: Book | null | undefined = null;
  let shaky = seen === undefined;
  const ask = async (f: () => Promise<Book | null | undefined>) => {
    if (out) return;
    const b = await f().catch(() => undefined);
    if (b === undefined) shaky = true;
    else out = b;
  };
  const [all, drawn] = await Promise.all([list("books.txt", bucket), list("light-novels.txt", bucket)]);
  if (!all || !drawn) shaky = true;
  if (drawn) await ask(() => drawnFrom(drawn, id));
  // drawn, from Japan, Korea or China, and newer than the list
  if (!out && !(all && listed(all, id)) && hit && ["ja", "ko", "zh"].includes(hit.original_language) && (hit.genre_ids ?? []).includes(16)) {
    const year = Number(String(hit.first_air_date ?? hit.release_date ?? "").slice(0, 4)) || undefined;
    await ask(() => lightNovel([hit.name ?? hit.title, hit.original_name ?? hit.original_title].filter(Boolean), year));
  }
  const line = all ? listed(all, id) : null;
  if (line) await ask(() => named(line.title, line.author, line.series, line.year));
  else await ask(() => wikidata(id));
  if (key && hit?.id) await ask(() => credited(key, kind, hit));
  const b = (out as Book | null) ?? null;
  // (nobody answered this time, but there was one: it stays)
  if (!b && shaky && have?.book) return have.book;
  await storage.put(k, { book: b, at: Date.now(), ...(shaky && !b ? { shaky: true } : {}) } satisfies Kept);
  return b;
}
