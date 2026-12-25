// Who may use couch. Nobody gets in by having the app or a link: each account
// asks once, and the owner says yes or no on midnite.club/admin. Access
// belongs to the account (not a code), so passing the app around gives
// nothing. Pro is its own switch on top of access.
//
// acc:<id> = Grant. The people who were couchers before (the old Discord
// role) come in already let in, with Pro.

type Storage = DurableObjectStorage;

export type Status = "none" | "pending" | "ok" | "denied" | "revoked";
export type Grant = {
  id: string;
  name: string;
  avatar?: string;
  /** what they wrote when they asked (who they are, who sent them) */
  note?: string;
  status: Exclude<Status, "none">;
  pro: boolean;
  asked: number;
  decided?: number;
  seen?: number;
  /** "apple" | "google" | "discord" */
  via?: string;
  /** their own key to the source: midnite.club/s/<tok>/… (a new one each time they're let back in) */
  tok?: string;
  /** App Review: in with the review code, gets the demo source only */
  review?: boolean;
};

const rnd = (n: number) => [...crypto.getRandomValues(new Uint8Array(n))].map((x) => x.toString(16).padStart(2, "0")).join("");

export class Access {
  private cache = new Map<string, Grant | null>();
  constructor(
    private storage: Storage,
    /** the people who were couchers (the old Discord role): let in, with Pro */
    private wasCoucher: (id: string) => Promise<boolean>,
    private isOwner: (id: string) => Promise<boolean>,
  ) {}

  async get(id: string): Promise<Grant | null> {
    if (this.cache.has(id)) return this.cache.get(id)!;
    let g = (await this.storage.get<Grant>(`acc:${id}`)) ?? null;
    // (couchers from before, and the owner: in, with Pro, the first time they're looked up)
    if (!g && ((await this.isOwner(id)) || (await this.wasCoucher(id)))) {
      g = { id, name: "", status: "ok", pro: true, asked: Date.now(), decided: Date.now(), via: "before", tok: rnd(16) };
      await this.put(g);
    }
    this.cache.set(id, g);
    return g;
  }

  private async put(g: Grant) {
    this.cache.set(g.id, g);
    await this.storage.put(`acc:${g.id}`, g);
    if (g.tok) await this.storage.put(`acctok:${g.tok}`, g.id);
  }

  /** what a sign-in gets: in or not, Pro or not (and the name and picture, kept fresh for the dashboard) */
  async check(id: string, name?: string, avatar?: string, via?: string): Promise<{ status: Status; pro: boolean }> {
    if (id === "app-review") return { status: "ok", pro: true };
    const g = await this.get(id);
    if (!g) return { status: "none", pro: false };
    const now = Date.now();
    if ((name && g.name !== name) || (avatar && g.avatar !== avatar) || !g.seen || now - g.seen > 3600_000 || (via && !g.via)) {
      if (name) g.name = name;
      if (avatar) g.avatar = avatar;
      if (via && !g.via) g.via = via;
      g.seen = now;
      await this.put(g);
    }
    return { status: g.status, pro: g.status === "ok" && g.pro };
  }

  /** "let me in": pending until the owner decides. Asking again after a no does nothing. */
  async ask(id: string, name: string, avatar: string | undefined, note: string, via: string): Promise<{ status: Status; fresh: boolean }> {
    const g = await this.get(id);
    if (g && g.status !== "revoked") return { status: g.status, fresh: false };
    // (a revoked account may ask again; the owner sees it as a new ask)
    const n: Grant = { id, name, avatar, note: note.slice(0, 300) || undefined, status: "pending", pro: false, asked: Date.now(), via };
    await this.put(n);
    return { status: "pending", fresh: true };
  }

  /** App Review's code: in at once, with Pro, on the demo source */
  async review(id: string, name: string): Promise<Grant> {
    const g: Grant = { id, name: name || "App Review", status: "ok", pro: true, asked: Date.now(), decided: Date.now(), via: "review", review: true };
    const old = await this.get(id);
    if (old?.tok) await this.storage.delete(`acctok:${old.tok}`);
    await this.put(g);
    return g;
  }

  /** the owner's decisions */
  async decide(id: string, change: { status?: "ok" | "denied" | "revoked"; pro?: boolean }): Promise<Grant | null> {
    const g = await this.get(id);
    if (!g) return null;
    if (change.status) {
      // (a new key each time they're let in: an old copied link stays dead)
      if (change.status === "ok" && g.status !== "ok") {
        if (g.tok) await this.storage.delete(`acctok:${g.tok}`);
        g.tok = rnd(16);
      }
      if (change.status !== "ok" && g.tok) {
        await this.storage.delete(`acctok:${g.tok}`);
        g.tok = undefined;
      }
      g.status = change.status;
      g.decided = Date.now();
    }
    if (typeof change.pro === "boolean") g.pro = change.pro;
    await this.put(g);
    return g;
  }

  /** the owner adds someone who hasn't asked yet (by their couch account id) */
  async add(id: string, name: string, pro: boolean): Promise<Grant> {
    const g: Grant = (await this.get(id)) ?? { id, name, status: "pending", pro: false, asked: Date.now() };
    await this.put(g);
    return (await this.decide(id, { status: "ok", pro }))!;
  }

  /** their key → whose it is, if they're still in */
  async byKey(tok: string): Promise<Grant | null> {
    if (!/^[0-9a-f]{32}$/.test(tok)) return null;
    const id = await this.storage.get<string>(`acctok:${tok}`);
    const g = id ? await this.get(id) : null;
    return g && g.status === "ok" && g.tok === tok ? g : null;
  }

  async all(): Promise<Grant[]> {
    const m = await this.storage.list<Grant>({ prefix: "acc:", limit: 5000 });
    return [...m.values()].sort((a, b) => (b.seen ?? b.asked) - (a.seen ?? a.asked));
  }

  /** when an account is joined into another, its grant goes with it (the better of the two stays) */
  async merge(from: string, into: string) {
    const a = await this.get(from);
    if (!a) return;
    const b = await this.get(into);
    const rank = (g: Grant | null) => (g?.status === "ok" ? 3 : g?.status === "pending" ? 2 : g ? 1 : 0);
    if (rank(a) > rank(b) || (rank(a) === rank(b) && a.pro && !b?.pro)) {
      if (b?.tok) await this.storage.delete(`acctok:${b.tok}`);
      await this.put({ ...a, id: into, name: b?.name || a.name, avatar: b?.avatar ?? a.avatar, pro: a.pro || !!b?.pro, tok: a.status === "ok" ? rnd(16) : undefined });
    } else if (b && a.pro && !b.pro && b.status === "ok") {
      await this.put({ ...b, pro: true });
    }
    if (a.tok) await this.storage.delete(`acctok:${a.tok}`);
    await this.storage.delete(`acc:${from}`);
    this.cache.delete(from);
  }

  /** a deleted account: out of the list (`keepNo`: the no is kept, without their name or what they wrote) */
  async forget(id: string, keepNo: boolean) {
    const g = await this.get(id);
    this.cache.delete(id);
    if (!g) return;
    if (keepNo) await this.put({ id, name: "", status: g.status, pro: false, asked: g.asked, decided: g.decided });
    else await this.storage.delete(`acc:${id}`);
  }
}
