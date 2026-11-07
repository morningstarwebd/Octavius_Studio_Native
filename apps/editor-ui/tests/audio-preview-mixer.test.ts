import { test } from "node:test";
import assert from "node:assert";

import * as mixer from "../src/features/editor/audio/preview-mixer";

// The legacy Web Audio preview mixer was deleted: Rust is the sole audio
// execution authority. This module must stay a PURE helper surface — importing
// it in Node must work and it must expose no AudioContext / graph singleton.
test("preview mixer module is pure (no Web Audio execution surface)", () => {
  assert.equal(typeof mixer.transportReason, "function");
  assert.equal(typeof mixer.clipHasEffectKeyframes, "function");
  assert.equal(typeof mixer.SEEK_THRESHOLD_MS, "number");
  assert.equal(
    Object.prototype.hasOwnProperty.call(mixer, "previewAudioMixer"),
    false,
    "the removed previewAudioMixer singleton must not be re-introduced",
  );
});

test("transport classification stays pure and deterministic", () => {
  assert.equal(
    mixer.transportReason({
      elPaused: true,
      isPlaying: true,
      playheadTime: 0,
      lastPlayhead: null,
    }),
    "align",
  );
  assert.equal(
    mixer.transportReason({
      elPaused: false,
      isPlaying: true,
      playheadTime: 5_000,
      lastPlayhead: 1_000,
    }),
    "seek",
  );
  assert.equal(
    mixer.transportReason({
      elPaused: false,
      isPlaying: true,
      playheadTime: 1_100,
      lastPlayhead: 1_000,
    }),
    null,
  );
});

test("keyframe gate ignores non-effect tracks", () => {
  assert.equal(
    mixer.clipHasEffectKeyframes({
      "transform.x": { keyframes: [{}] },
      opacity: { keyframes: [{}] },
    }),
    false,
  );
  assert.equal(
    mixer.clipHasEffectKeyframes({
      "effect.fx1.gainDb": { keyframes: [{ time: 0, value: 0 }] },
    }),
    true,
  );
});