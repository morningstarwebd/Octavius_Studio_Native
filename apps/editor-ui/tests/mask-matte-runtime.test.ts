/**
 * Matte clock resolution (three-clock) — mirrors the Rust mask semantics.
 * The browser matte-rendering chain that consumed the fold was removed with
 * the dead browser preview path; the timebase resolver is shared with the
 * rotoscope export bridge.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  matteFrameIndex,
  matteTimeSeconds,
  resolveMaskTimes,
} from "../src/features/editor/player/mask/matte-time";

const near = (a: number, b: number, eps = 1e-9) => Math.abs(a - b) < eps;

function matteMask(extra: Record<string, unknown> = {}) {
  return {
    id: "m1",
    name: "m1",
    enabled: true,
    type: "rectangle",
    shape: "rectangle",
    centerX: 0,
    centerY: 0,
    radiusX: 0,
    radiusY: 0,
    x: 0,
    y: 0,
    width: 0,
    height: 0,
    cornerRadius: 0,
    points: [],
    closed: true,
    feather: 24,
    opacity: 100,
    expansion: 0,
    inverted: false,
    matteSetId: "set-a",
    ...extra,
  };
}

test("source clock: trim, speed, reverse, LUT and clamp match the Rust mapping", () => {
  const trim = { from: 20_000, to: 80_000 };
  const base = { clipMs: 5_000, timelineMs: 5_000, trim, details: {} as Record<string, unknown> };

  assert.ok(near(resolveMaskTimes(base).sourceMs, 25_000));
  assert.ok(near(resolveMaskTimes({ ...base, details: { timeRemap: 200 } }).sourceMs, 30_000));
  assert.ok(
    near(
      resolveMaskTimes({ ...base, trim: { from: 0, to: 60_000 }, details: { reverse: true } }).sourceMs,
      55_000,
    ),
  );
  assert.ok(
    near(
      resolveMaskTimes({
        ...base,
        trim: { from: 20_000, to: 50_000 },
        details: { timeRemap: 400 },
        clipMs: 10_000,
      }).sourceMs,
      50_000,
    ),
  );
});

test("keyframed speed integrates the same LUT the player uses", () => {
  const speedTrack = {
    property: "timeRemap",
    defaultValue: 100,
    keyframes: [
      { id: "k0", time: 0, value: 100, interpolation: "linear" as const },
      { id: "k1", time: 1000, value: 200, interpolation: "linear" as const },
    ],
  };
  const times = resolveMaskTimes({
    clipMs: 500,
    timelineMs: 500,
    trim: { from: 20_000, to: 80_000 },
    details: {},
    speedTrack,
  });
  assert.ok(near(times.sourceMs, 20_625));
});

test("matte timestamps honour the domain and the pinned override", () => {
  const times = { clipMs: 500, sourceMs: 3_000, timelineMs: 4_500 };
  assert.equal(matteTimeSeconds(matteMask() as any, times), 0.5);
  assert.equal(matteTimeSeconds(matteMask({ matteTimeDomain: "source" }) as any, times), 3);
  assert.equal(matteTimeSeconds(matteMask({ matteTimeDomain: "timeline" }) as any, times), 4.5);
  assert.equal(matteTimeSeconds(matteMask({ mattePtsUs: 250_000 }) as any, times), 0.25);
  assert.equal(matteFrameIndex(1.05, 10, 20), 11);
  assert.equal(matteFrameIndex(99, 10, 20), 19);
});
