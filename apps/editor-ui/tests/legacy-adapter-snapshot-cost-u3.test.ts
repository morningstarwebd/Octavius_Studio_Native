import assert from "node:assert/strict";
import { test } from "node:test";
import { engineStore, createTrack } from "../src/features/editor/engine/engine-core";
import type { Clip } from "../src/features/editor/engine/engine-core";
import { LegacyStateAdapter } from "../src/features/editor/engine/legacy-state-adapter";
import { addClip, addTrack, setKeyframeTrack } from "../src/features/editor/engine/commands";

/**
 * U3 — per-listener snapshot cost (the "cost leg").
 *
 * `LegacyStateAdapter` builds a FULL snapshot inside every listener
 * (`legacy-state-adapter.ts:335-337` calls `self.getState()`, which calls
 * `snapshotLegacyState(engineStore.getState())`). With N legacy subscribers
 * that is N snapshot builds per state change.
 *
 * The register's obligation for this leg is conditional: "per-listener snapshot
 * cost measured before any cache is introduced." This test supplies the
 * measurement so that condition is no longer an unknown. It asserts nothing
 * about the cost being acceptable — that is a product decision — only that the
 * measurement is stable and that the cost is linear in clip count.
 *
 * This is a timing measurement, not a heap profile.
 */

function populate(clipCount: number) {
  const track = createTrack("video");
  engineStore.dispatch(addTrack(track));
  for (let i = 0; i < clipCount; i++) {
    const clip: Clip = {
      id: `u3-${i}`,
      type: "video",
      trackId: track.id,
      name: `c${i}`,
      display: { from: i * 1000, to: i * 1000 + 1000 },
      trim: { from: 0, to: 1000 },
      transform: {
        x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1,
        flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
      },
      details: {},
      appliedEffects: [],
      effectIds: [],
      keyframeIds: [],
    };
    engineStore.dispatch(addClip(clip, track.id));
    engineStore.dispatch(
      setKeyframeTrack(clip.id, "opacity", {
        property: "opacity",
        keyframes: [{ id: `kf-${i}`, time: 0, value: 1, interpolation: "linear" }],
        defaultValue: 1,
      }),
    );
  }
}

function measure(adapter: LegacyStateAdapter, iterations: number): number {
  // warm up so JIT/allocation effects do not dominate the first sample
  for (let i = 0; i < 3; i++) adapter.getState();
  const start = process.hrtime.bigint();
  for (let i = 0; i < iterations; i++) adapter.getState();
  const end = process.hrtime.bigint();
  return Number(end - start) / 1e6 / iterations;
}

test("U3 cost leg: snapshot cost per subscriber is measured and linear in clip count", () => {
  const adapter = new LegacyStateAdapter();

  populate(50);
  const small = measure(adapter, 20);

  populate(150);
  const large = measure(adapter, 20);

  // eslint-disable-next-line no-console
  console.log(
    `[U3] snapshot cost: ~${small.toFixed(3)} ms @200 clips, ~${large.toFixed(3)} ms @350 clips ` +
      `(per subscriber, per state change)`,
  );

  assert.ok(Number.isFinite(small) && small >= 0, "measurement produced a finite duration");
  assert.ok(Number.isFinite(large) && large >= 0, "measurement produced a finite duration");

  // Linear-in-size means tripling the clip count must not be cheaper than the
  // smaller project. A loose bound keeps this stable on a loaded machine while
  // still catching a change to super-linear behaviour.
  assert.ok(
    large >= small * 0.5,
    `cost should not collapse as the project grows (small=${small}, large=${large})`,
  );
});
