// One place at a time, across your own devices: whichever of them started
// playing last keeps playing, and the others let go. Decided from when each
// one's playing began (by the server's clock), on every check-in, so it holds
// however the check-ins arrive: a phone that slept for an hour with its player
// open doesn't take the film back from the PC when it wakes, and a "stop"
// that was never collected is simply asked again.

export type Cmd = { cmd: string; pos?: number; from?: string; at: number };
/** one of your own devices (couch on a PC, a Mac, an iPhone), Spotify-style */
export type Dev = {
  id: string;
  name: string;
  kind: string;
  playing: any;
  at: number;
  /** what another of your devices asked it to do, waiting for it to collect */
  cmds: Cmd[];
  /** when what it plays began, by the server's clock (the last to start is the one that plays) */
  since?: number;
  /** another of your devices started something after it: it's been told to let go, and isn't shown as playing */
  out?: boolean;
};
export type Turn = Pick<Dev, "id" | "playing" | "at" | "since">;

/** A device counts as playing while it has said so within this long. */
export const HEARD = 60_000;

/**
 * When what a device reports began, by the server's clock.
 * `age`: how long ago it began, by the device's own clock (newer apps send it).
 * `prev`: what this device said last time (its video, and when that began).
 */
export function began(now: number, video: string, age: number | undefined, prev: { video: string; since: number } | null): number {
  const said = typeof age === "number" && isFinite(age) && age >= 0 ? now - Math.min(age, 30 * 86_400_000) : undefined;
  if (prev && prev.video === video) {
    // the same thing as last time: the same start, unless the device says it began again since
    // (a check-in takes a few seconds to arrive: small differences aren't a new start)
    return said !== undefined && said - prev.since > 15_000 ? said : prev.since;
  }
  return said ?? now;
}

/**
 * Who keeps playing. `me` is the device checking in (already holding what it
 * just reported). Returns the device that started last, or null when nothing
 * of yours is playing.
 */
export function holder(devices: Iterable<Turn>, now: number, me: string): Turn | null {
  let top: Turn | null = null;
  for (const d of devices) {
    if (!d.playing || now - d.at > HEARD) continue;
    const a = d.since ?? 0;
    const b = top?.since ?? 0;
    // (started in the same instant: the one checking in now, so there's always exactly one)
    if (!top || a > b || (a === b && d.id === me)) top = d;
  }
  return top;
}

const vidOf = (p: any) => String(p?.videoId ?? p?.metaId ?? "");

/** what a device plays as far as the others (and the phone's card) are concerned: nothing, once it's letting go */
export const shown = (v: Dev | undefined | null) => (v && !v.out ? v.playing : null);

/**
 * One device checks in. `d` is what it just said (no asks waiting on it yet);
 * `age` is how long ago its playing began, by its own clock, if it said.
 * Puts it among `mine`, forgets the ones not heard from, and settles who
 * plays. Returns the asks this device should carry out now, the devices just
 * told to let go (as they were), what this device said last time, and whether
 * it started the same thing afresh.
 */
export function checkIn(mine: Map<string, Dev>, d: Dev, age: number | undefined, now: number): { cmds: Cmd[]; letGo: Dev[]; prev: Dev | undefined; again: boolean } {
  const id = d.id;
  const prev = mine.get(id);
  if (d.playing) {
    d.since = began(now, vidOf(d.playing), age, prev?.playing ? { video: vidOf(prev.playing), since: prev.since ?? prev.at } : null);
  }
  const cmds = (prev?.cmds ?? []).filter((c) => now - c.at < 30_000);
  mine.set(id, d);
  // gone quiet for a minute: not online anymore
  for (const [k, v] of mine) if (now - v.at > HEARD) mine.delete(k);
  const top = d.playing ? holder(mine.values(), now, id) : null;
  const again = !!d.playing && !!prev?.playing && vidOf(prev.playing) === vidOf(d.playing) && d.since !== (prev.since ?? prev.at);
  const letGo: Dev[] = [];
  if (top && top.id !== id) {
    d.out = true;
    if (!cmds.some((c) => c.cmd === "stop")) cmds.push({ cmd: "stop", from: top.id, at: now });
  } else if (top) {
    for (const [k, v] of mine) {
      if (k === id || !v.playing || v.out) continue;
      letGo.push({ ...v });
      v.out = true;
      // (the same film on both for a moment is a hand-over, which stops the old one itself)
      if (!v.cmds.some((c) => c.cmd === "stop" && now - c.at < 10_000)) v.cmds.push({ cmd: "stop", from: id, at: now });
    }
  }
  return { cmds, letGo, prev, again };
}
