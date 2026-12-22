// Who is on whose couch (watch together), as plain rules with no server in
// them, so they can be tested on their own.
//
// A couch belongs to its host. Guests stay listed while their phone is locked
// or their connection drops (they can come back), but someone who hasn't been
// heard from for a while no longer counts as being there: not for who may see
// or join, and not for keeping a dead couch alive.

/** the parts of a couch these rules need */
export type Couch = {
  host: string;
  guests: string[];
  metaId: string;
  pos: number;
  paused: boolean;
  stalled?: boolean;
  /** when "pos" was true, and when the host's live line last reported */
  at: number;
  wsAt?: number;
  /** the length of the host's file, seconds */
  du?: number;
  /** when each guest was last heard from */
  seen?: Record<string, number>;
  /** a guest who asked to join another guest: whose name their app knows this couch by */
  via?: Record<string, string>;
};

/** a guest this quiet isn't sitting there any more */
export const SEAT_MS = 2 * 60_000;
/** a couch with nobody on it but a quiet host */
export const EMPTY_MS = 90_000;
/** a couch with guests waits this long for a host who went quiet */
export const WAIT_MS = 15 * 60_000;
/** the host is online but clearly not on this couch any more */
export const MOVED_MS = 45_000;

/** browser guests (a link, no account): nobody's friend, invited by the host */
export const isWeb = (id: string) => id.startsWith("web-");

/** the guests who are really there now */
export function seated(r: Couch, now: number): string[] {
  return r.guests.filter((g) => now - (r.seen?.[g] ?? 0) <= SEAT_MS);
}

/** The couch someone is on right now: their own if anyone's on it, else the one they're a guest on. */
export function couchOf<R extends Couch>(rooms: Iterable<R>, id: string, now: number): R | null {
  let own: R | null = null;
  let guest: R | null = null;
  for (const r of rooms) {
    if (r.host === id) own = r;
    else if (seated(r, now).includes(id) && (!guest || (r.seen?.[id] ?? 0) > (guest.seen?.[id] ?? 0))) guest = r;
  }
  if (own && seated(own, now).length) return own;
  return guest ?? own;
}

/** Everyone with an account on the couch someone is on (them included). */
export function party(rooms: Iterable<Couch>, id: string, now: number): string[] {
  const r = couchOf(rooms, id, now);
  return r ? [...new Set([id, r.host, ...seated(r, now).filter((g) => !isWeb(g))])] : [id];
}

/** The couch an app means by an id: the host's, or (for a guest who came through another guest) the one they're on. */
export function roomFor<R extends Couch>(rooms: ReadonlyMap<string, R>, id: string, who: string): R | null {
  const own = rooms.get(id);
  if (own && (who === id || own.guests.includes(who))) return own;
  for (const r of rooms.values()) if (r.via?.[who] === id && r.guests.includes(who)) return r;
  return null;
}

/** Where the host is now, never past the end of the film. */
export function roomNow(r: Couch, now: number): number {
  if (r.paused || r.stalled) return r.pos;
  const p = r.pos + Math.max(0, now - r.at) / 1000;
  return r.du && r.du > 0 ? Math.min(p, r.du) : p;
}

/** Is this couch over? `host`: what the host's own app last said (null = not online). */
export function isOver(r: Couch, host: { at: number; metaId?: string } | null, now: number): boolean {
  const quiet = now - Math.max(r.at, r.wsAt ?? 0);
  if (!seated(r, now).length) return quiet > EMPTY_MS && quiet > (r.guests.length ? WAIT_MS : 0);
  if (quiet > WAIT_MS) return true;
  // (their app is open and they're on something else, or nothing: they left without saying)
  return quiet > MOVED_MS && !!host && now - host.at < 30_000 && !!r.metaId && host.metaId !== r.metaId;
}
