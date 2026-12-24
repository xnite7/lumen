// The couch rules on their own (src/rooms.ts), with a clock we control.
import assert from "node:assert/strict";
import { test } from "node:test";
import { couchOf, isOver, party, roomFor, roomNow, SEAT_MS, WAIT_MS } from "../.test/rooms.mjs";

const T = 1_800_000_000_000;
const min = 60_000;
const couch = (host, guests, o = {}) => ({ host, guests, metaId: "tt1", pos: 100, paused: false, at: T, wsAt: T, seen: Object.fromEntries(guests.map((g) => [g, T])), ...o });

test("everyone on a couch counts, asked about the host or a guest", () => {
  const rooms = [couch("alia", ["sultan"])];
  assert.deepEqual(party(rooms, "alia", T).sort(), ["alia", "sultan"]);
  assert.deepEqual(party(rooms, "sultan", T).sort(), ["alia", "sultan"]);
  assert.deepEqual(party(rooms, "mom", T), ["mom"]);
});

test("a friend watching in a browser doesn't hide you from everyone", () => {
  assert.deepEqual(party([couch("alia", ["web-1234"])], "alia", T), ["alia"]);
});

test("someone who left without saying stops counting after two minutes", () => {
  const rooms = [couch("alia", ["sultan"])];
  assert.deepEqual(party(rooms, "sultan", T + SEAT_MS + 1), ["sultan"]);
});

test("back on your own couch: an old one you were a guest on doesn't win", () => {
  const rooms = [couch("alia", ["sultan"], { seen: { sultan: T - min } }), couch("sultan", ["mari"])];
  assert.equal(couchOf(rooms, "sultan", T).host, "sultan");
});

test("only the people on a couch can open it, and a guest's friend gets the host's", () => {
  const rooms = new Map([["alia", couch("alia", ["sultan", "mari"], { via: { mari: "sultan" } })]]);
  assert.equal(roomFor(rooms, "alia", "stranger"), null);
  assert.equal(roomFor(rooms, "alia", "sultan").host, "alia");
  assert.equal(roomFor(rooms, "sultan", "mari").host, "alia");
  assert.equal(roomFor(rooms, "sultan", "stranger"), null);
});

test("a host who goes quiet is waited for, 15 minutes", () => {
  const seen = (t) => ({ seen: { sultan: t } });
  assert.equal(isOver(couch("alia", ["sultan"], seen(T + 10 * min)), null, T + 10 * min), false);
  assert.equal(isOver(couch("alia", ["sultan"], seen(T + 16 * min)), null, T + WAIT_MS + 1), true);
});

test("a host who's clearly on something else ends it sooner", () => {
  const r = couch("alia", ["sultan"], { seen: { sultan: T + min } });
  assert.equal(isOver(r, { at: T + min, metaId: "tt1" }, T + min), false);
  assert.equal(isOver(r, { at: T + min, metaId: "tt2" }, T + min), true);
  assert.equal(isOver(r, { at: T + min }, T + min), true);
  // (but never while the live line is reporting)
  assert.equal(isOver({ ...r, wsAt: T + min }, { at: T + min }, T + min), false);
});

test("the clock stops at the end of the film, and while paused", () => {
  assert.equal(roomNow(couch("a", [], { du: 130 }), T + 10_000), 110);
  assert.equal(roomNow(couch("a", [], { du: 130 }), T + 10 * min), 130);
  assert.equal(roomNow(couch("a", [], { paused: true }), T + 10_000), 100);
});
