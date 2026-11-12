/**
 * audio-transport-reanchor.test.ts
 * ─────────────────────────────────────────────────────────────────────────────
 * P8 (audible keyframes) — transport classification + re-anchor contract.
 *
 * Two coupled invariants:
 *  1. TRANSPORT — align at play start, seek only on GENUINE discontinuities
 *     (> SEEK_THRESHOLD_MS). The store playhead advances at ~100ms cadence
 *     during playback; the old `> 0.4` (millisecond!) threshold tripped
 *     "seek" on every playback update and re-scrubbed the element 10×/sec.
 *  2. AUTOMATION ANCHOR — lanes are scheduled against ctx.currentTime at rack
 *     build; the ctx clock keeps running while paused. Every transport
 *     transition (play/resume/seek) must rebuild the rack when effect-param
 *     keyframes exist, or keyframed automation is inaudible.
 */
import { test } from "node:test";
import assert from "node:assert/strict";

import {
  transportReason,
  SEEK_THRESHOLD_MS,
  clipHasEffectKeyframes,
} from "../src/features/editor/audio/preview-mixer";

const base = {
  elPaused: true,
  isPlaying: false,
  playheadTime: 1000,
  lastPlayhead: 1000,
};

// ─── Transport: play start / resume ─────────────────────────────────────────

test("transport: paused → play must ALIGN (fresh anchor + correct start position)", () => {
  assert.equal(transportReason({ ...base, isPlaying: true }), "align");
});

test("transport: pause→resume (playhead unchanged) must ALIGN, never free-run stale", () => {
  // Resumption re-enters through the `elPaused && isPlaying` branch (the
  // element was paused, the user hit play): the align rule fires, giving the
  // rack a fresh automation anchor and the element the exact playhead.
  assert.equal(
    transportReason({ ...base, isPlaying: true, lastPlayhead: 1000 }),
    "align"
  );
});

test("transport: scrub-while-paused then play must ALIGN to the new position", () => {
  assert.equal(
    transportReason({ elPaused: true, isPlaying: true, playheadTime: 9000, lastPlayhead: 9000 }),
    "align",
    "the element must start at the playhead, not at its stale pre-scrub position"
  );
});

// ─── Transport: steady playback vs genuine seek ─────────────────────────────

test("transport: steady playback (~100ms store cadence) must FREE-RUN", () => {
  // The old threshold (> 0.4 ms) classified every playback update as a seek
  // and rewrote el.currentTime 10×/sec — the repeating-audio stutter.
  assert.equal(
    transportReason({
      elPaused: false,
      isPlaying: true,
      playheadTime: 1100,
      lastPlayhead: 1000,
    }),
    null,
    "a 100ms playhead advance is normal playback cadence, not a seek"
  );
});

test("transport: a jump beyond SEEK_THRESHOLD_MS while playing is a SEEK", () => {
  assert.ok(SEEK_THRESHOLD_MS > 100, "threshold must exceed the playback store cadence");
  assert.equal(
    transportReason({
      elPaused: false,
      isPlaying: true,
      playheadTime: 5000,
      lastPlayhead: 1000,
    }),
    "seek"
  );
});

test("transport: paused scrub must NOT be classified as transport motion", () => {
  assert.equal(
    transportReason({ ...base, isPlaying: false, playheadTime: 9000, lastPlayhead: 1000 }),
    null,
    "paused scrubbing is handled by the align-at-play-start rule"
  );
});

test("transport: idle pause→pause must do nothing", () => {
  assert.equal(transportReason({ ...base }), null);
});

// ─── Keyframe-presence gate: static racks never pay the rebuild cost ─────────

test("keyframe gate: effect.* tracks with keyframes → true", () => {
  assert.equal(
    clipHasEffectKeyframes({
      "transform.x": { keyframes: [{}] },
      "effect.fx1.gainDb": { keyframes: [{ time: 0, value: 0 }] },
    }),
    true
  );
});

test("keyframe gate: only visual keyframes → false (no audio rebuild)", () => {
  assert.equal(
    clipHasEffectKeyframes({ "transform.x": { keyframes: [{}] }, opacity: { keyframes: [{}] } }),
    false
  );
});

test("keyframe gate: empty effect track → false", () => {
  assert.equal(clipHasEffectKeyframes({ "effect.fx1.gainDb": { keyframes: [] } }), false);
  assert.equal(clipHasEffectKeyframes(undefined), false);
});
