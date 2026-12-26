// The Theatre with friends in it: who's in the building, where they're standing, and
// what's on in the rooms they're in. One WebSocket each (/v1/theatre/ws); nothing is kept.
//
// The rule that doesn't bend: you only ever see people you've added (and who've added you).
// And a film somebody's at with a person you haven't added isn't told to you, nor can you
// walk in on it: you'd get a showing of your own.
//
// A showing has one clock, this server's: when the lights went down (`show`), or when the
// film's first second was (`film`). Everyone's player goes by that, so nobody hosts it.
//
//   you say                                     you hear
//   hi    { wear, photo }                       in    { p: { id, name, wear, photo } }   a friend's in the building
//   m     { s: [...] }   where you are          off   { f }                              …and gone home
//   t     { film, n, seat }   a ticket          m     { f, s }                           a friend, same place as you
//   go    { to: "show" | "film", pos }          gone  { f }                              …through a door
//   able  { on }   your player has the film
//   pause { on }   at    { pos }   out          on    { me, list }                       your showing, and the ones you could join
//   say   { t }    v     { d, q, e }            say, v (with f: who)
//                                               answer { f, name, yes }              what a friend you asked along said
//
// Asking along: POST /v1/theatre/ask { to }, they see it in /v1/inbox (`theatre`), and say so with
// POST /v1/theatre/answer { id, yes }.

import { cleanName, soften } from "./social";

export type Film = { id: string; name: string; poster?: string; background?: string; runtime?: string; year?: string };
type Seat = [number, number];
type Visitor = { id: string; name: string; avatar?: string; ws: WebSocket; wear?: string; photo?: string; hi: boolean; s: number[]; friends: Set<string>; show?: string; heard: number; said: number; /** when their last game ended */ played?: number; m: { at: number; n: number }; v: { at: number; n: number } };
type Show = { id: string; film: Film; n: number; turn: number; st: "idle" | "show" | "film"; at: number; pa: boolean; pos: number; seats: Map<string, Seat>; /** whose player has the film, and who's ready for it to start (from where) */ able: Set<string>; ready: Map<string, number>; hold: number };
type Who = { id: string; name: string; avatar?: string };

/** how long a film waits for a friend whose player isn't ready yet */
const HOLD = 10_000;
/** nothing heard for this long: their line has died */
const QUIET = 25_000;
/** how long somebody's asked for */
const CALL = 5 * 60_000;
const ACROSS = 5;
const DEEP = 4;
const MOST = 60;

const str = (v: unknown, n: number) => (typeof v === "string" && v.length <= n ? v : undefined);
const num = (v: unknown, lo: number, hi: number) => (typeof v === "number" && Number.isFinite(v) ? Math.max(lo, Math.min(hi, v)) : lo);
const link = (v: unknown) => { const s = str(v, 500); return s && /^https:\/\//.test(s) ? s : undefined; };

export class Theatre {
  here = new Map<string, Visitor>();
  shows = new Map<string, Show>();
  private beat: ReturnType<typeof setInterval> | null = null;
  /** "come and sit with me": who asked whom, a few minutes long */
  private calls = new Map<string, { id: string; from: string; to: string; at: number; done?: boolean }>();

  constructor(
    private friendIds: (id: string) => Promise<string[]>,
    private storage: DurableObjectStorage,
    private face: (id: string) => Promise<{ name: string } | null>,
  ) {}

  /** best scores on the machine in the lobby (Kernel Panic): yours, and those of people you've both added */
  private async bests(v: Visitor) {
    const ids = [v.id, ...v.friends].slice(0, 120);
    const got = await this.storage.get<{ n: number }>(ids.map((i) => `kp:${i}`));
    const l: { id: string; name: string; n: number; me: boolean }[] = [];
    for (const [k, b] of got) {
      const id = k.slice(3);
      // (added by them isn't enough: it goes both ways)
      if (id !== v.id && !(await this.friendIds(id)).includes(v.id)) continue;
      l.push({ id, name: id === v.id ? v.name : ((await this.face(id))?.name ?? "someone"), n: b.n, me: id === v.id });
    }
    if (l.length) this.send(v, { k: "bests", l: l.sort((a, b) => b.n - a.n).slice(0, 10) });
  }
  private async scored(v: Visitor, n: number) {
    const was = (await this.storage.get<{ n: number }>(`kp:${v.id}`))?.n ?? 0;
    if (n > was) await this.storage.put(`kp:${v.id}`, { n, at: Date.now() });
    await this.bests(v);
    if (n > was) for (const o of this.here.values()) if (o.hi && this.know(v, o)) await this.bests(o);
  }

  /** have these two added each other? */
  private know = (a: Visitor, b: Visitor) => a.id !== b.id && a.friends.has(b.id) && b.friends.has(a.id);
  private inside = (v: Visitor) => v.s[0] === 1;
  /** both out in the lobby, or both in the same showing's room */
  private together = (a: Visitor, b: Visitor) => (this.inside(a) ? this.inside(b) && !!a.show && a.show === b.show : !this.inside(b));
  private send(v: Visitor, d: unknown) {
    try {
      v.ws.send(typeof d === "string" ? d : JSON.stringify(d));
    } catch {}
  }
  private near(v: Visitor): Visitor[] {
    return [...this.here.values()].filter((o) => o.hi && this.know(v, o) && this.together(v, o));
  }
  private people(s: Show): Visitor[] {
    return [...this.here.values()].filter((v) => v.show === s.id);
  }
  /** could they be at this one? (everybody in it is somebody they've added) */
  private welcome = (v: Visitor, s: Show) => this.people(s).every((o) => o.id === v.id || this.know(v, o));

  /** who else is at the film they're at: watching with someone a friend hasn't added hides it from that friend */
  company(id: string): string[] {
    const v = this.here.get(id);
    const s = v?.show ? this.shows.get(v.show) : undefined;
    return s ? this.people(s).map((o) => o.id).filter((x) => x !== id) : [];
  }

  /** the friends in there now, for The Theatre's card in the app */
  async who(id: string): Promise<{ id: string; name: string; avatar?: string; film?: string }[]> {
    const mine = new Set(await this.friendIds(id));
    return [...this.here.values()].filter((v) => v.hi && v.id !== id && mine.has(v.id) && v.friends.has(id)).map((v) => {
      const s = v.show ? this.shows.get(v.show) : undefined;
      return { id: v.id, name: v.name, avatar: v.avatar, film: s && this.people(s).every((o) => o.id === id || mine.has(o.id)) ? s.film.name : undefined };
    });
  }

  /** the film they're at, if whoever's asking may know (everyone at it is a friend of theirs) */
  private filmFor(v: Visitor, to: string, friends: Set<string>): Film | undefined {
    const s = v.show ? this.shows.get(v.show) : undefined;
    return s && this.people(s).every((o) => o.id === v.id || o.id === to || friends.has(o.id)) ? s.film : undefined;
  }
  /** somebody in here asks a friend who isn't to come */
  async ask(from: string, to: string): Promise<{ error: string } | { id: string; name: string; film?: string }> {
    const v = this.here.get(from);
    if (!v?.hi) return { error: "you're not in there" };
    const theirs = new Set(await this.friendIds(to));
    if (from === to || !v.friends.has(to) || !theirs.has(from)) return { error: "you haven't both added each other" };
    if (this.here.get(to)?.hi) return { error: "they're here already" };
    const now = Date.now();
    for (const [k, c] of this.calls) if (now - c.at > CALL) this.calls.delete(k);
    const mine = [...this.calls.values()].filter((c) => c.from === from);
    if (mine.some((c) => c.to === to)) return { error: "you've only just asked them" };
    if (mine.length >= 12) return { error: "that's plenty of people for now" };
    const id = crypto.randomUUID();
    this.calls.set(id, { id, from, to, at: now });
    return { id, name: v.name, film: this.filmFor(v, to, theirs)?.name };
  }
  /** who's asking this person to come, while they're still in there */
  async asked(to: string): Promise<{ id: string; from: string; fromName: string; at: number; film?: { name: string; poster?: string } }[]> {
    const all = [...this.calls.values()].filter((c) => c.to === to && !c.done && Date.now() - c.at < CALL);
    if (!all.length || this.here.get(to)?.hi) return [];
    const theirs = new Set(await this.friendIds(to));
    return all.flatMap((c) => {
      const v = this.here.get(c.from);
      if (!v?.hi || !v.friends.has(to) || !theirs.has(c.from)) return [];
      const f = this.filmFor(v, to, theirs);
      return [{ id: c.id, from: c.from, fromName: v.name, at: c.at, film: f && { name: f.name, poster: f.poster } }];
    });
  }
  /** and what they said */
  async answer(who: Who, id: string, yes: boolean): Promise<boolean> {
    const c = this.calls.get(id);
    if (!c || c.to !== who.id || c.done) return false;
    c.done = true;
    const v = this.here.get(c.from);
    if (v?.hi && v.friends.has(who.id)) this.send(v, { k: "answer", f: who.id, name: cleanName(who.name) ?? "someone", yes });
    return true;
  }

  private card = (v: Visitor) => ({ id: v.id, name: v.name, wear: v.wear, photo: v.photo });
  private showing = (s: Show, v: Visitor) => ({
    id: s.id, film: s.film, n: s.n, turn: s.turn, st: s.st, at: s.at, pa: s.pa, pos: s.pos,
    seats: this.people(s).filter((o) => s.seats.has(o.id)).map((o) => ({ f: o.id, me: o.id === v.id, s: s.seats.get(o.id), in: this.inside(o) })),
  });
  /** your showing, and the ones you could walk in on */
  private tell(v: Visitor) {
    if (!v.hi) return;
    const mine = v.show ? this.shows.get(v.show) : undefined;
    const list = [...this.shows.values()].filter((s) => s !== mine && this.people(s).length && this.welcome(v, s));
    this.send(v, { k: "on", ts: Date.now(), me: mine ? this.showing(mine, v) : null, list: list.map((s) => this.showing(s, v)) });
  }
  private tellAll() {
    for (const v of this.here.values()) this.tell(v);
  }

  async open(who: Who): Promise<Response> {
    const friends = new Set(await this.friendIds(who.id));
    if (this.here.size >= MOST && !this.here.has(who.id)) return new Response(JSON.stringify({ error: "it's full tonight" }), { status: 429, headers: { "content-type": "application/json" } });
    this.drop(who.id, "somewhere else");
    const pair = new WebSocketPair();
    const [client, server] = [pair[0], pair[1]];
    server.accept();
    const v: Visitor = { id: who.id, name: cleanName(who.name) ?? "someone", avatar: who.avatar, ws: server, hi: false, s: [0], friends, heard: Date.now(), said: 0, m: { at: 0, n: 0 }, v: { at: 0, n: 0 } };
    this.here.set(v.id, v);
    server.addEventListener("message", (ev: MessageEvent) => {
      if (this.here.get(v.id) !== v || typeof ev.data !== "string" || ev.data.length > 120_000) return;
      v.heard = Date.now();
      let d: any;
      try {
        d = JSON.parse(ev.data);
      } catch {
        return;
      }
      if (d && typeof d === "object") this.hear(v, d);
    });
    const bye = () => this.here.get(v.id) === v && this.drop(v.id);
    server.addEventListener("close", bye);
    server.addEventListener("error", bye);
    this.beat ??= setInterval(() => void this.rounds(), 12_000);
    return new Response(null, { status: 101, webSocket: client });
  }

  /** gone home (or their account is) */
  drop(id: string, why = "") {
    const v = this.here.get(id);
    if (!v) return;
    this.leave(v);
    this.here.delete(id);
    if (v.hi) for (const o of this.here.values()) if (o.hi && this.know(v, o)) this.send(o, { k: "off", f: id });
    try {
      v.ws.close(1000, why);
    } catch {}
    if (v.hi) this.tellAll();
    if (!this.here.size && this.beat) {
      clearInterval(this.beat);
      this.beat = null;
    }
  }

  /** every few seconds: lines that died are let go, and who's added whom is looked at again */
  async rounds() {
    const now = Date.now();
    for (const v of [...this.here.values()]) if (now - v.heard > QUIET) this.drop(v.id, "quiet");
    let changed = false;
    for (const v of [...this.here.values()]) {
      const f = new Set(await this.friendIds(v.id));
      if (f.size === v.friends.size && [...f].every((x) => v.friends.has(x))) continue;
      const before = [...this.here.values()].filter((o) => o.hi && this.know(v, o));
      v.friends = f;
      if (!v.hi) continue;
      const after = [...this.here.values()].filter((o) => o.hi && this.know(v, o));
      for (const o of before) if (!after.includes(o)) (this.send(v, { k: "off", f: o.id }), this.send(o, { k: "off", f: v.id }));
      for (const o of after) if (!before.includes(o)) this.meet(v, o);
      changed = true;
    }
    if (changed) {
      // (at a film with someone they no longer have: whoever came last gets a showing of their own)
      for (const s of this.shows.values()) for (const v of this.people(s).slice(1)) if (!this.welcome(v, s)) this.part(v, s);
      this.tellAll();
    }
  }
  /** two friends in the building: each hears of the other */
  private meet(a: Visitor, b: Visitor) {
    for (const [x, y] of [[a, b], [b, a]]) {
      this.send(x, { k: "in", p: this.card(y) });
      if (this.together(x, y) && y.s.length > 1) this.send(x, { k: "m", f: y.id, s: y.s });
    }
  }
  /** the same film, where it is, but by yourself */
  private part(v: Visitor, s: Show) {
    const seat = s.seats.get(v.id);
    for (const o of this.people(s)) if (this.know(v, o) && this.together(v, o)) (this.send(o, { k: "gone", f: v.id }), this.send(v, { k: "gone", f: o.id }));
    s.seats.delete(v.id);
    s.ready.delete(v.id);
    s.able.delete(v.id);
    const own: Show = { ...s, id: crypto.randomUUID().slice(0, 8), seats: new Map(seat ? [[v.id, seat]] : []), able: new Set([v.id]), ready: new Map() };
    this.shows.set(own.id, own);
    v.show = own.id;
  }

  private leave(v: Visitor) {
    const s = v.show ? this.shows.get(v.show) : undefined;
    if (!s) return;
    v.show = undefined;
    s.seats.delete(v.id);
    s.ready.delete(v.id);
    s.able.delete(v.id);
    if (!this.people(s).length) this.shows.delete(s.id);
    else if (s.st === "show") this.ready(s);
  }

  /** somebody's ready for it to start, and everyone in the room has their film (or has been waited for long enough): it starts, for all of them at once */
  private ready(s: Show) {
    if (s.st === "film" || !s.ready.size) return;
    const waiting = this.people(s).some((o) => this.inside(o) && !s.ready.has(o.id) && !s.able.has(o.id));
    if (waiting && Date.now() - s.hold < HOLD) return;
    // (a film come back to carries on from the furthest anyone had got)
    s.pos = Math.max(0, ...s.ready.values());
    s.st = "film";
    s.pa = false;
    s.at = Date.now() - s.pos * 1000;
    s.ready.clear();
    this.tellAll();
  }

  private hear(v: Visitor, d: any) {
    const now = Date.now();
    const s = v.show ? this.shows.get(v.show) : undefined;
    switch (d.k) {
      case "ping":
        return this.send(v, { k: "pong", c: num(d.c, 0, 1e15), t: now });
      case "hi": {
        v.wear = str(d.wear, 8000);
        const photo = str(d.photo, 60_000);
        v.photo = photo && /^[A-Za-z0-9+/=]+$/.test(photo) ? photo : undefined;
        const first = !v.hi;
        v.hi = true;
        for (const o of this.here.values()) if (o.hi && this.know(v, o)) first ? this.meet(v, o) : this.send(o, { k: "in", p: this.card(v) });
        if (first) void this.bests(v).catch(() => {});
        return this.tell(v);
      }
      case "m": {
        if (!v.hi || !Array.isArray(d.s) || d.s.length < 2 || d.s.length > 20) return;
        if (now - v.m.at > 1000) v.m = { at: now, n: 0 };
        if (++v.m.n > 25) return;
        const was = this.near(v);
        const inside = this.inside(v);
        v.s = d.s.map((x: unknown) => Math.round(num(x, -1000, 1000) * 1000) / 1000);
        if (!v.show) v.s[0] = 0;
        const is = this.near(v);
        const msg = JSON.stringify({ k: "m", f: v.id, s: v.s });
        for (const o of is) this.send(o, msg);
        if (inside !== this.inside(v)) {
          // through a door: gone from there, and whoever's in here is there to be seen
          for (const o of was) if (!is.includes(o)) (this.send(o, { k: "gone", f: v.id }), this.send(v, { k: "gone", f: o.id }));
          for (const o of is) if (o.s.length > 1) this.send(v, { k: "m", f: o.id, s: o.s });
          if (s?.st === "show") this.ready(s);
          this.tellAll();
        }
        return;
      }
      case "t": {
        const id = str(d.film?.id, 80);
        const name = str(d.film?.name, 200);
        if (!v.hi || !id || !name) return;
        const seat: Seat = [Math.floor(num(d.seat?.[0], 0, DEEP - 1)), Math.floor(num(d.seat?.[1], 0, ACROSS - 1))];
        if (s?.film.id !== id) this.leave(v);
        let show = v.show ? this.shows.get(v.show) : undefined;
        if (!show) {
          // a friend's at it already: that one. (The fullest, if there are two)
          show = [...this.shows.values()].filter((x) => x.film.id === id && this.people(x).length && this.welcome(v, x)).sort((a, b) => this.people(b).length - this.people(a).length)[0];
          if (!show) {
            show = { id: crypto.randomUUID().slice(0, 8), film: { id, name, poster: link(d.film.poster), background: link(d.film.background), runtime: str(d.film.runtime, 40), year: str(d.film.year, 12) }, n: Math.floor(num(d.n, 0, 11)), turn: Math.floor(num(d.turn, 0, 1000)), st: "idle", at: now, pa: false, pos: 0, seats: new Map(), able: new Set(), ready: new Map(), hold: 0 };
            this.shows.set(show.id, show);
          }
          v.show = show.id;
        }
        show.seats.delete(v.id);
        show.seats.set(v.id, this.free(show, seat));
        return this.tellAll();
      }
      case "go": {
        if (!s) return;
        if (d.to === "show" && s.st === "idle") {
          // the lights are going down (`pos`: how far into it they already are)
          s.st = "show";
          s.at = now - num(d.pos, 0, 120) * 1000;
          return this.tellAll();
        }
        if (d.to === "film" && s.st !== "film") {
          if (!s.ready.size) {
            s.hold = now;
            setTimeout(() => this.shows.get(s.id) === s && this.ready(s), HOLD + 100);
          }
          s.ready.set(v.id, num(d.pos, 0, 60_000));
          return this.ready(s);
        }
        return this.tell(v);
      }
      case "able":
        if (!s) return;
        if (d.on) s.able.add(v.id);
        else s.able.delete(v.id);
        return this.ready(s);
      case "pause": {
        if (s?.st !== "film" || !!d.on === s.pa) return;
        if (d.on) s.pos = (now - s.at) / 1000;
        else s.at = now - s.pos * 1000;
        s.pa = !!d.on;
        return this.tellAll();
      }
      // on your own your player is the clock (it may have stopped to load); with friends the clock is
      case "at":
        if (s?.st !== "film" || s.pa || this.people(s).length > 1) return;
        s.at = now - num(d.pos, 0, 60_000) * 1000;
        return;
      case "out":
        if (!s) return;
        this.leave(v);
        v.s[0] = 0;
        return this.tellAll();
      // a game on the machine in the lobby: only their best is kept
      case "score": {
        const n = Math.floor(num(d.n, 0, 20_000));
        if (!v.hi || !n || now - (v.played ?? 0) < 4000) return;
        v.played = now;
        return void this.scored(v, n).catch(() => {});
      }
      case "say": {
        const t = typeof d.t === "string" ? soften(d.t.replace(/[\u0000-\u001f\u007f\u200b-\u200f\u2028-\u202e]/g, " ").replace(/\s+/g, " ").trim().slice(0, 90)) : "";
        if (!v.hi || !t || now - v.said < 600) return;
        v.said = now;
        for (const o of this.near(v)) this.send(o, { k: "say", f: v.id, t });
        return;
      }
      // a short piece of their voice, straight on to whoever's near (nothing is kept)
      case "v": {
        if (!v.hi) return;
        if (now - v.v.at > 1000) v.v = { at: now, n: 0 };
        if (++v.v.n > 30) return;
        const data = typeof d.d === "string" && d.d.length <= 8000 && /^[A-Za-z0-9+/=]*$/.test(d.d) ? d.d : "";
        const msg = JSON.stringify({ k: "v", f: v.id, d: data, q: num(d.q, 0, 1e9), e: !!d.e });
        for (const o of this.near(v)) this.send(o, msg);
        return;
      }
    }
  }

  /** that seat, or the nearest one nobody's in */
  private free(s: Show, want: Seat): Seat {
    const taken = new Set([...s.seats.values()].map((x) => x.join()));
    const all: Seat[] = [];
    for (let r = 0; r < DEEP; r++) for (let c = 0; c < ACROSS; c++) all.push([r, c]);
    const far = (x: Seat) => Math.abs(x[1] - want[1]) + 1.5 * Math.abs(x[0] - want[0]);
    return all.filter((x) => !taken.has(x.join())).sort((a, b) => far(a) - far(b))[0] ?? want;
  }
}
