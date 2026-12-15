// TXT-032C browser parity investigation: variant matrix for the player
// resolver (calculateTextStyles, part_01.ts) against TXT-032B Option A
// semantics (all eligible layers, widest-first nested rings).
// These tests PIN CURRENT browser behaviour; they are red against Option A
// multi-ring semantics wherever the CSS single slot applies.
import assert from "node:assert/strict";
import { test } from "node:test";
import { calculateTextStyles } from "../src/features/editor/player/styles/part_01";

const base = (overrides: Record<string, unknown> = {}) =>
  ({
    text: "I",
    color: "#FF0000",
    fontFamily: "Inter",
    fontSize: 80,
    fontWeight: 700,
    fontStyle: "italic",
    letterSpacing: "2px",
    wordBehavior: { mode: "plain" },
    borderWidth: 0,
    borderColor: "transparent",
    ...overrides,
  }) as never;

const strokeOf = (details: unknown) =>
  String(
    (calculateTextStyles(details as never) as Record<string, unknown>)
      .WebkitTextStroke ?? "",
  );

const layers = (ls: unknown[]) => ({ enabled: true, layers: ls });
const L = (color: string, width: number, extra: object = {}) => ({
  color,
  width,
  opacity: 1,
  ...extra,
});

test("asc [blue3, yellow6]: browser shows FIRST layer only (blue 3px)", () => {
  const s = strokeOf(
    base({ effects: { stroke: layers([L("#0000FF", 3), L("#FFFF00", 6)]) } }),
  );
  assert.match(s, /^3px/);
  assert.ok(s.includes("0, 0, 255"), s);
});

test("desc [yellow6, blue3]: browser shows FIRST layer only (yellow 6px)", () => {
  const s = strokeOf(
    base({ effects: { stroke: layers([L("#FFFF00", 6), L("#0000FF", 3)]) } }),
  );
  assert.match(s, /^6px/);
  assert.ok(s.includes("255, 255, 0"), s);
});

test("equal [blue4, yellow4]: browser first authored wins (blue)", () => {
  const s = strokeOf(
    base({ effects: { stroke: layers([L("#0000FF", 4), L("#FFFF00", 4)]) } }),
  );
  assert.match(s, /^4px/);
  assert.ok(s.includes("0, 0, 255"), s);
});

test("single [blue6]: browser shows the only layer", () => {
  const s = strokeOf(base({ effects: { stroke: layers([L("#0000FF", 6)]) } }));
  assert.match(s, /^6px/);
  assert.ok(s.includes("0, 0, 255"), s);
});

test("disabled first [blue3 off, yellow6]: browser skips to first ELIGIBLE (yellow)", () => {
  const s = strokeOf(
    base({
      effects: {
        stroke: layers([L("#0000FF", 3, { enabled: false }), L("#FFFF00", 6)]),
      },
    }),
  );
  assert.match(s, /^6px/);
  assert.ok(s.includes("255, 255, 0"), s);
});

test("all layers disabled: browser emits no stroke slot", () => {
  const s = strokeOf(
    base({
      effects: {
        stroke: layers([
          L("#0000FF", 3, { enabled: false }),
          L("#FFFF00", 6, { enabled: false }),
        ]),
      },
    }),
  );
  assert.equal(s, "");
});

test("border only (no canonical stroke): browser uses borderWidth/borderColor", () => {
  const s = strokeOf(base({ borderWidth: 5, borderColor: "#FF0000" }));
  assert.match(s, /^5px/);
  // Border path emits the raw color string (hex passthrough, no rgb() conversion).
  assert.ok(s.includes("#FF0000") || s.includes("255, 0, 0"), s);
});

test("both present (canonical enabled + borderWidth): browser canonical wins, border ignored", () => {
  const s = strokeOf(
    base({
      effects: { stroke: layers([L("#0000FF", 3)]) },
      borderWidth: 5,
      borderColor: "#FF0000",
    }),
  );
  assert.match(s, /^3px/);
  assert.ok(s.includes("0, 0, 255"), s);
});

test("kind disabled + border: browser falls back to border (else-if chain)", () => {
  const s = strokeOf(
    base({
      effects: { stroke: { enabled: false, layers: [L("#0000FF", 3)] } },
      borderWidth: 5,
      borderColor: "#FF0000",
    }),
  );
  assert.match(s, /^5px/);
  assert.ok(s.includes("#FF0000") || s.includes("255, 0, 0"), s);
});
