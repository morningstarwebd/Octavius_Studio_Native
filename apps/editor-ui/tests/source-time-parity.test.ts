/**
 * tests/source-time-parity.test.ts
 *
 * Pins the shared display→source mapping (source-time.ts) to the documented
 * Rust contract (`octavius_core::time_convert::source_time_for_display`) and
 * proves the matte-time consumer resolves through it.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { computeSourceTimeAtFrame, type KeyframeTrack } from "../src/features/editor/engine/keyframe-engine";
import { sourceTimeForDisplay } from "../src/features/editor/engine/keyframe-engine/source-time";
import { resolveMaskTimes } from "../src/features/editor/player/mask/matte-time";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const FIXTURE = path.resolve(HERE, "../../../verify/fixtures/keyframe-segment-golden.json");

test("shared source-time mapping matches the documented contract", () => {
  // Forward: trimFrom + (display - start) * speed
  assert.equal(
    sourceTimeForDisplay({ displayMs: 1500, clipStartMs: 1000, trimFrom: 200, trimTo: 900, speed: 1, reverse: false }),
    700,
  );
  // Reverse: trimTo - rel (the exclusive-end anchor is pinned, not changed)
  assert.equal(
    sourceTimeForDisplay({ displayMs: 1500, clipStartMs: 1000, trimFrom: 200, trimTo: 900, speed: 1, reverse: true }),
    400,
  );
  // Preroll is an explicit clamp: display before the clip start maps to trimFrom
  assert.equal(
    sourceTimeForDisplay({ displayMs: 0, clipStartMs: 1000, trimFrom: 200, trimTo: 900, speed: 2, reverse: false }),
    200,
  );
  // Speed scales the offset and its sign is ignored (direction is explicit)
  assert.equal(
    sourceTimeForDisplay({ displayMs: 1250, clipStartMs: 1000, trimFrom: 0, trimTo: 1000, speed: -2, reverse: false }),
    500,
  );
});

test("matte-time reverse resolution uses the shared formula", () => {
  const times = resolveMaskTimes({
    clipMs: 300,
    timelineMs: 300,
    trim: { from: 100, to: 900 },
    details: { reverse: true },
    speedTrack: null,
  });
  // local = 100 + 300*1 = 400; mirrored = 900 - (400 - 100) = 600; clamp keeps 600.
  assert.equal(times.sourceMs, 600);
});

test("shared fixture display cases match both runtimes", () => {
  const fixture = JSON.parse(fs.readFileSync(FIXTURE, "utf8")) as {
    displayCases: Array<{
      name: string; displayMs: number; clipStartMs: number;
      trimFrom: number; trimTo: number; speed: number; reverse: boolean; expected: number;
    }>;
  };
  assert.ok(fixture.displayCases.length > 0, "display corpus must not be empty");
  for (const c of fixture.displayCases) {
    const got = sourceTimeForDisplay({
      displayMs: c.displayMs, clipStartMs: c.clipStartMs, trimFrom: c.trimFrom,
      trimTo: c.trimTo, speed: c.speed, reverse: c.reverse,
    });
    assert.ok(Math.abs(got - c.expected) < 1e-9, `${c.name}: expected ${c.expected}, got ${got}`);
  }
});

test("constant-speed integration agrees with the shared mapping", () => {
  for (const percent of [50, 100, 150]) {
    const track: KeyframeTrack = { property: "speed", defaultValue: percent, keyframes: [] };
    for (const t of [0, 250, 500, 1000]) {
      const integrated = computeSourceTimeAtFrame(track, t);
      const mapped = sourceTimeForDisplay({
        displayMs: t, clipStartMs: 0, trimFrom: 0,
        trimTo: Number.MAX_SAFE_INTEGER, speed: percent / 100, reverse: false,
      });
      assert.ok(
        Math.abs(integrated - mapped) < 1e-9,
        `speed ${percent}% at t=${t}: integral ${integrated} vs mapping ${mapped}`,
      );
    }
  }
});
