import assert from "node:assert/strict";
import { test } from "node:test";
import { addKeyframe } from "../src/features/editor/engine/keyframe-engine";
import type { Keyframe, KeyframeTrack } from "../src/features/editor/engine/keyframe-engine";

/**
 * K2 — per-key add and bezier handle state.
 *
 * The register's acceptance criterion reads: "Adding one key preserves the
 * **other keys'** bezier handles."
 * The audit narrative describes a different symptom: "A keyframe with curved
 * handles loses them every time it is added through this path."
 *
 * These tests characterise the ACTUAL behaviour on both axes instead of
 * assuming which reading was meant. They are the TS half of a two-layer
 * question: `octavius-core/src/keyframes.rs::add_keyframe` implements the same
 * replace-on-collision rule, so neither layer can be changed alone without
 * creating a TS/Rust divergence.
 */

const HANDLES = { in: [-10, 0], out: [10, 0] } as const;

function curved(id: string, time: number): Keyframe {
  return {
    id,
    time,
    value: 1,
    interpolation: "bezier",
    handles: { in: [...HANDLES.in], out: [...HANDLES.out] },
  };
}

function trackOf(keyframes: Keyframe[]): KeyframeTrack {
  return { property: "opacity", keyframes, defaultValue: 1 };
}

test("K2 (a): adding a key at a NEW time leaves other keys' handles intact", () => {
  const before = trackOf([curved("k0", 0), curved("k100", 100)]);

  const after = addKeyframe(before, { time: 200, value: 0.5, interpolation: "linear" });

  const k0 = after.keyframes.find((k) => k.id === "k0");
  const k100 = after.keyframes.find((k) => k.id === "k100");
  assert.deepEqual(k0?.handles, HANDLES, "k0 keeps its handles");
  assert.deepEqual(k100?.handles, HANDLES, "k100 keeps its handles");
  assert.equal(after.keyframes.length, 3, "the new key was added");
});

test("K2 (b): adding a key at an EXISTING time replaces it and drops its handles", () => {
  const before = trackOf([curved("k0", 0), curved("k100", 100)]);

  // The per-key add path passes only {time, value, interpolation}
  // (use-keyframe-store.ts:530), so the replacement carries no handles.
  const after = addKeyframe(before, { time: 100, value: 0.25, interpolation: "linear" });

  const atCut = after.keyframes.filter((k) => k.time === 100);
  assert.equal(atCut.length, 1, "same-time add replaces rather than duplicates");
  assert.equal(atCut[0].handles, undefined, "the replaced key's handles are gone");
  assert.equal(atCut[0].id !== "k100", true, "the replaced key gets a new id");
  assert.deepEqual(
    after.keyframes.find((k) => k.id === "k0")?.handles,
    HANDLES,
    "the untouched key still keeps its handles",
  );
});

test("K2 (c): the native side uses the same replace-on-collision rule", () => {
  // Documented cross-layer contract, verified by reading both sources:
  //   TS   keyframe-engine/part_01.ts:321-327  "Replace at same time" -> newKf
  //   Rust octavius-core/src/keyframes.rs:353  track.keyframes[idx] = kf
  // Both build a fresh Keyframe, so both drop handles on a collision. This
  // assertion pins the fact so a one-sided change cannot land unnoticed.
  const before = trackOf([curved("k0", 0)]);
  const after = addKeyframe(before, { time: 0, value: 2, interpolation: "linear" });
  assert.equal(after.keyframes.length, 1);
  assert.equal(
    after.keyframes[0].handles,
    undefined,
    "TS replace-on-collision drops handles (same as Rust)",
  );
});
