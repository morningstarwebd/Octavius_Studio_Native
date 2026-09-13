/**
 * Keyframe evaluator tests — spec §30.A (pure evaluator tests).
 *
 * Covers: empty/single tracks, edge holds, all interpolation modes,
 * per-segment (outgoing) interpolation semantics, discrete domains
 * (boolean/enum → hold-only), color interpolation, duplicate-timestamp
 * determinism, unsorted-input equivalence, and time-remap integration.
 * The numeric math must remain identical to the original implementation.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  sampleKeyValue,
  sampleKeyframeTrack,
  computeSourceTimeAtFrame,
  segmentInterpolation,
  type KeyframeTrack,
  type Keyframe,
  type InterpolationType,
} from "../src/features/editor/engine/keyframe-engine";

let kfCounter = 0;
function kf(time: number, value: number | string | boolean, interpolation: InterpolationType = "linear", extra: Partial<Keyframe> = {}): Keyframe {
  return { id: `kf-${++kfCounter}`, time, value, interpolation, ...extra };
}

function track(keyframes: Keyframe[], defaultValue: number | string | boolean = 0, valueTypeName?: KeyframeTrack["valueTypeName"]): KeyframeTrack {
  return { property: "test", keyframes, defaultValue: defaultValue as number, ...(valueTypeName ? { valueTypeName } : {}) };
}

// ─── Empty / single / edges ──────────────────────────────────────────────────

test("empty track returns default value", () => {
  const t = track([], 42);
  assert.equal(sampleKeyframeTrack(t, 0), 42);
  assert.equal(sampleKeyframeTrack(t, 9999), 42);
});

test("single keyframe always returns its value", () => {
  const t = track([kf(1000, 7)]);
  assert.equal(sampleKeyframeTrack(t, 0), 7);
  assert.equal(sampleKeyframeTrack(t, 5000), 7);
});

test("before first keyframe holds first value", () => {
  const t = track([kf(1000, 10), kf(2000, 20)]);
  assert.equal(sampleKeyframeTrack(t, 0), 10);
  assert.equal(sampleKeyframeTrack(t, 999), 10);
});

test("after last keyframe holds last value", () => {
  const t = track([kf(0, 10), kf(1000, 20)]);
  assert.equal(sampleKeyframeTrack(t, 1000), 20);
  assert.equal(sampleKeyframeTrack(t, 99999), 20);
});

test("exact keyframe time returns that keyframe's value", () => {
  const t = track([kf(0, 0), kf(1000, 50), kf(2000, 100)]);
  assert.equal(sampleKeyframeTrack(t, 1000), 50);
});

// ─── Linear ──────────────────────────────────────────────────────────────────

test("linear midpoint is exact average", () => {
  const t = track([kf(0, 0), kf(1000, 100)]);
  assert.equal(sampleKeyframeTrack(t, 500), 50);
});

test("linear quarter point", () => {
  const t = track([kf(0, 10), kf(1000, 30)]);
  assert.equal(sampleKeyframeTrack(t, 250), 15);
});

test("unsorted input evaluates identically to sorted input", () => {
  const a = track([kf(0, 0), kf(1000, 100)]);
  const b = track([kf(1000, 100), kf(0, 0)]);
  for (const ms of [0, 250, 500, 750, 1000]) {
    assert.equal(sampleKeyframeTrack(a, ms), sampleKeyframeTrack(b, ms));
  }
});

// ─── Hold ────────────────────────────────────────────────────────────────────

test("hold keeps left value across the whole segment", () => {
  const t = track([kf(0, 5, "hold"), kf(1000, 50)]);
  assert.equal(sampleKeyframeTrack(t, 1), 5);
  assert.equal(sampleKeyframeTrack(t, 500), 5);
  assert.equal(sampleKeyframeTrack(t, 999), 5);
  assert.equal(sampleKeyframeTrack(t, 1000), 50);
});

// ─── Bezier / ease ───────────────────────────────────────────────────────────

test("bezier with default handles hits endpoints and midpoint near center", () => {
  const t = track([kf(0, 0, "bezier"), kf(1000, 100, "bezier")]);
  assert.equal(sampleKeyframeTrack(t, 0), 0);
  assert.equal(sampleKeyframeTrack(t, 1000), 100);
  const mid = sampleKeyframeTrack(t, 500);
  // Default handles [out 0.75,1 / in 0.25,0] give y(0.5) ≈ 0.5 (symmetric)
  assert.ok(Math.abs(mid - 50) < 1e-6, `mid was ${mid}`);
});

test("ease-in starts slower than linear", () => {
  const lin = track([kf(0, 0), kf(1000, 100)]);
  const ease = track([kf(0, 0, "ease-in"), kf(1000, 100, "ease-in")]);
  const vLin = sampleKeyframeTrack(lin, 250);
  const vEase = sampleKeyframeTrack(ease, 250);
  assert.ok(vEase < vLin, `ease-in ${vEase} should be < linear ${vLin} at 25%`);
});

test("ease-out starts faster than linear", () => {
  const lin = track([kf(0, 0), kf(1000, 100)]);
  const ease = track([kf(0, 0, "ease-out"), kf(1000, 100, "ease-out")]);
  const vLin = sampleKeyframeTrack(lin, 250);
  const vEase = sampleKeyframeTrack(ease, 250);
  assert.ok(vEase > vLin, `ease-out ${vEase} should be > linear ${vLin} at 25%`);
});

// ─── Per-segment interpolation semantics ─────────────────────────────────────

test("segment uses the LEFT keyframe's outgoingInterpolation when present", () => {
  const t = track([
    { ...kf(0, 0, "linear"), outgoingInterpolation: "hold" },
    kf(1000, 100, "linear"),
  ]);
  assert.equal(segmentInterpolation(t.keyframes[0]), "hold");
  assert.equal(sampleKeyframeTrack(t, 500), 0);
});

test("second segment is unaffected by first segment's outgoing mode", () => {
  const t = track([
    { ...kf(0, 0, "linear"), outgoingInterpolation: "hold" },
    kf(1000, 100, "linear"),
    kf(2000, 200, "linear"),
  ]);
  assert.equal(sampleKeyframeTrack(t, 500), 0);   // segment 1: hold
  assert.equal(sampleKeyframeTrack(t, 1500), 150); // segment 2: linear
});

test("legacy single-sided interpolation still governs its outgoing segment", () => {
  const t = track([kf(0, 0, "hold"), kf(1000, 100, "linear")]);
  assert.equal(sampleKeyframeTrack(t, 500), 0);
});

// ─── Discrete domains ────────────────────────────────────────────────────────

test("boolean values never interpolate even with linear declared", () => {
  const t = track(
    [kf(0, false, "linear"), kf(1000, true, "linear")],
    false,
    "boolean"
  );
  assert.equal(sampleKeyValue(t, 250), false);
  assert.equal(sampleKeyValue(t, 750), false);
  assert.equal(sampleKeyValue(t, 1000), true);
});

test("boolean domain inferred from values without explicit valueTypeName", () => {
  const t = track([kf(0, false, "bezier"), kf(1000, true, "bezier")]);
  assert.equal(sampleKeyValue(t, 500), false);
});

test("enum (string) values hold until the next keyframe", () => {
  const t = track(
    [kf(0, "both"), kf(1000, "horizontal")],
    "both",
    "enum"
  );
  assert.equal(sampleKeyValue(t, 499), "both");
  assert.equal(sampleKeyValue(t, 1000), "horizontal");
});

// ─── Color ───────────────────────────────────────────────────────────────────

test("color interpolates per RGB channel", () => {
  const t = track(
    [kf(0, "#000000"), kf(1000, "#ffffff")],
    "#000000",
    "color"
  );
  const mid = sampleKeyValue(t, 500);
  assert.equal(mid, "#808080");
});

test("color quarter point rounds channels independently", () => {
  const t = track(
    [kf(0, "#000000"), kf(1000, "#ff0066")],
    "#000000",
    "color"
  );
  // At t=0.25: r=63.75→64(0x40), g=0, b=25.5→26(0x1a)
  assert.equal(sampleKeyValue(t, 250), "#40001a");
});

test("short-form hex colors interpolate correctly", () => {
  const t = track([kf(0, "#000"), kf(1000, "#fff")], "#000", "color");
  assert.equal(sampleKeyValue(t, 500), "#808080");
});

test("unparseable color strings hold instead of mangling", () => {
  const t = track([kf(0, "rgb(1,2,3)"), kf(1000, "#ffffff")], "rgb(1,2,3)", "color");
  assert.equal(sampleKeyValue(t, 500), "rgb(1,2,3)");
});

// ─── Duplicate timestamps ────────────────────────────────────────────────────

test("duplicate timestamps resolve deterministically (last wins at exact hit)", () => {
  const t = track([kf(0, 0), kf(1000, 11), kf(1000, 22), kf(2000, 100)]);
  // Exact hit on the duplicated time: last keyframe wins.
  assert.equal(sampleKeyframeTrack(t, 1000), 22);
  // After duplicates: interpolate toward next using the winning KF.
  assert.equal(sampleKeyframeTrack(t, 1500), 61);
});

// ─── Numeric coercion of non-numeric scalar values ──────────────────────────

test("sampleKeyframeTrack coerces string numerics", () => {
  const t = track([kf(0, "0"), kf(1000, "100")], 0, "number");
  assert.equal(sampleKeyframeTrack(t, 500), 50);
});

// ─── Time remap integration ──────────────────────────────────────────────────

test("time remap: constant 100% speed maps source time 1:1", () => {
  const t = track([], 100);
  assert.equal(computeSourceTimeAtFrame(t, 1234), 1234);
});

test("time remap: constant 50% speed halves source time", () => {
  const t = track([kf(0, 50)], 100);
  assert.equal(computeSourceTimeAtFrame(t, 1000), 500);
});

test("time remap: linear ramp integral is exact trapezoid", () => {
  // 0ms=0%, 1000ms=200%. Integral to 1000ms = 1000*(0 + 2)/2 = 1000ms.
  const t = track([kf(0, 0), kf(1000, 200)], 100);
  assert.equal(computeSourceTimeAtFrame(t, 1000), 1000);
  // To 500ms: avg speed (0+1)/2 = 0.5x over 500ms → 250ms.
  assert.equal(computeSourceTimeAtFrame(t, 500), 250);
});

test("time remap: hold segment integrates as constant", () => {
  const t = track([kf(0, 100, "hold"), kf(1000, 300, "hold")], 100);
  assert.equal(computeSourceTimeAtFrame(t, 1000), 1000);
});

test("time remap beyond last keyframe continues at last speed", () => {
  const t = track([kf(0, 100), kf(1000, 200)], 100);
  // Integral to 1000 = 1500; then 500ms more at 2x = +1000 → 2500.
  assert.equal(computeSourceTimeAtFrame(t, 1500), 2500);
});
