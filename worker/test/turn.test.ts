// node --experimental-strip-types worker/test/turn.test.ts
import { checkIn, shown, began, type Dev } from "../src/turn.ts";
import assert from "node:assert/strict";

const dev = (id: string, video: string | null, at: number): Dev => ({ id, name: id, kind: "pc", playing: video ? { videoId: video, metaId: video } : null, at, cmds: [] });
let t = 1_000_000;
const stops = (c: { cmd: string }[]) => c.filter((x) => x.cmd === "stop").length;

// 1. PC plays A; phone starts B: PC is told to stop, phone isn't, PC no longer shown as playing
{
  const m = new Map<string, Dev>();
  let r = checkIn(m, dev("pc", "A", t), 0, t);
  assert.equal(stops(r.cmds), 0);
  t += 2000; r = checkIn(m, dev("pc", "A", t), 2000, t);
  assert.equal(stops(r.cmds), 0); assert.equal(r.again, false);
  t += 1000; r = checkIn(m, dev("phone", "B", t), 300, t);
  assert.equal(stops(r.cmds), 0); assert.equal(r.letGo.length, 1); assert.equal(r.letGo[0].id, "pc");
  assert.equal(shown(m.get("pc")), null); assert.ok(shown(m.get("phone")));
  // PC collects the stop
  t += 1000; r = checkIn(m, dev("pc", "A", t), 5000, t);
  assert.equal(stops(r.cmds), 1, "pc gets exactly one stop");
  assert.equal(shown(m.get("pc")), null);
  // PC ignores it (bug/lag) and reports again: asked again, phone untouched
  t += 2000; r = checkIn(m, dev("pc", "A", t), 7000, t);
  assert.equal(stops(r.cmds), 1); assert.equal(r.letGo.length, 0);
  t += 500; r = checkIn(m, dev("phone", "B", t), 3800, t);
  assert.equal(stops(r.cmds), 0, "phone keeps playing"); assert.equal(r.letGo.length, 0);
  // PC lets go
  t += 1500; r = checkIn(m, dev("pc", null, t), undefined, t);
  assert.equal(stops(r.cmds), 0);
  // PC picks A up again (the user's case): now the phone is told to stop, and it's a fresh start
  t += 5000; r = checkIn(m, dev("pc", "A", t), 200, t);
  assert.equal(stops(r.cmds), 0); assert.equal(r.letGo.map((x) => x.id).join(), "phone");
  assert.ok(shown(m.get("pc")));
}

// 2. a phone asleep for an hour with its player open wakes: it lets go, the PC is untouched
{
  const m = new Map<string, Dev>();
  t += 1e7;
  checkIn(m, dev("phone", "B", t), 0, t);
  t += 3_600_000; // phone suspended; forgotten by the server
  let r = checkIn(m, dev("pc", "A", t - 1_800_000), 0, t - 1_800_000);
  assert.equal(r.letGo.length, 0, "phone was forgotten, nothing to stop");
  r = checkIn(m, dev("pc", "A", t - 1000), 1_799_000, t - 1000);
  r = checkIn(m, dev("phone", "B", t), 3_600_000, t);
  assert.equal(stops(r.cmds), 1, "the woken phone lets go");
  assert.equal(r.letGo.length, 0, "and the PC is not stopped");
  assert.ok(shown(m.get("pc"))); assert.equal(shown(m.get("phone")), null);
}

// 3. an older app (no age) behaves as before: a new video there stops the others
{
  const m = new Map<string, Dev>();
  t += 1e7;
  checkIn(m, dev("pc", "A", t), undefined, t);
  t += 3000; let r = checkIn(m, dev("phone", "B", t), undefined, t);
  assert.equal(r.letGo.map((x) => x.id).join(), "pc");
  t += 2000; r = checkIn(m, dev("phone", "B", t), undefined, t);
  assert.equal(stops(r.cmds), 0); assert.equal(r.again, false);
}

// 4. hand-over: the stop is already waiting, not doubled
{
  const m = new Map<string, Dev>();
  t += 1e7;
  checkIn(m, dev("pc", "A", t), 0, t);
  m.get("pc")!.cmds.push({ cmd: "stop", from: "phone", at: t + 500 });
  t += 1000; checkIn(m, dev("phone", "A", t), 100, t);
  assert.equal(stops(m.get("pc")!.cmds), 1);
}

// 5. same video, stopped and started afresh without a null in between: counted as a new start
{
  const m = new Map<string, Dev>();
  t += 1e7;
  checkIn(m, dev("pc", "A", t), 0, t);
  t += 60_000 - 1; const r = checkIn(m, dev("pc", "A", t), 500, t);
  assert.equal(r.again, true);
  // jitter of a few seconds is not a new start
  t += 2000; const r2 = checkIn(m, dev("pc", "A", t), 500 + 2000 - 4000, t);
  assert.equal(r2.again, false);
}

// 6. clock nonsense is harmless
assert.equal(began(100, "A", -5, null), 100);
assert.equal(began(100, "A", NaN, null), 100);
assert.equal(began(100, "A", undefined, { video: "A", since: 40 }), 40);

// 7. three devices: only ever one shown as playing
{
  const m = new Map<string, Dev>();
  t += 1e7;
  for (const [i, id] of ["a", "b", "c", "a", "c", "b"].entries()) {
    t += 3000; checkIn(m, dev(id, "V" + i, t), 0, t);
    assert.equal([...m.values()].filter((v) => shown(v)).length, 1);
    assert.equal(shown(m.get(id))?.videoId, "V" + i);
  }
}
console.log("turn: all scenarios pass");
