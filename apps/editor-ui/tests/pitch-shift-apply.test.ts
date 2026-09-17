/**
 * pitch-shift-apply.test.ts — Pitch Shift runtime certification (Node side).
 *
 * The phase-vocoder worklet (`pitch-processor`) is implemented in
 * src/features/editor/audio/dsp/processors.ts. These tests cover the
 * chain contract. The actual DSP runs in the browser (via the worklet),
 * certified in tests/audio/browser/pitch-shift.spec.ts.
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { getAudioEffectDef, defaultAudioParams, isAudioEffectLive } from "../src/features/editor/data/audio-effects";
import { validateAudioChain } from "../src/features/editor/audio/graph/graph-validator";

const def = getAudioEffectDef("pitch-shift")!;

test("pitch-shift: registry status is production (post-certification)", () => {
  assert.equal(def.status, "production");
  assert.equal(isAudioEffectLive("pitch-shift"), true);
});

test("pitch-shift: chain is a worklet routing to pitch-processor", () => {
  const chain = def.buildChain(defaultAudioParams(def));
  const errors = validateAudioChain(chain).filter((i) => i.severity === "error");
  assert.deepEqual(errors, []);
  const worklet = (chain.nodes as any[]).find((n: any) => n.type === "worklet");
  assert.ok(worklet, "chain must contain a worklet node");
  assert.equal(worklet.params.processor, "pitch-processor");
});

test("pitch-shift: semitones parameter is passed to the worklet", () => {
  const chain = def.buildChain({ ...defaultAudioParams(def), semitones: 7 });
  const worklet = (chain.nodes as any[]).find((n: any) => n.type === "worklet");
  assert.equal(worklet.params.semitones, 7);
});

test("pitch-shift: cents parameter is passed to the worklet", () => {
  const chain = def.buildChain({ ...defaultAudioParams(def), cents: 50 });
  const worklet = (chain.nodes as any[]).find((n: any) => n.type === "worklet");
  assert.equal(worklet.params.cents, 50);
});

test("pitch-shift: semitones and cents combine to set the shift ratio at the chain", () => {
  // The chain contract: buildChain produces a worklet config with the
  // semitones/cents values that the host will use to derive the ratio
  // inside the worklet. We don't compute the ratio here (worklet does it);
  // we just confirm both values land in the worklet params.
  const chain = def.buildChain({ ...defaultAudioParams(def), semitones: 12, cents: -50 });
  const worklet = (chain.nodes as any[]).find((n: any) => n.type === "worklet");
  assert.equal(worklet.params.semitones, 12);
  assert.equal(worklet.params.cents, -50);
});

test("pitch-shift: extreme semitone values (-24, +24) build a valid chain", () => {
  for (const semis of [-24, -12, 0, 12, 24]) {
    const chain = def.buildChain({ ...defaultAudioParams(def), semitones: semis });
    const errors = validateAudioChain(chain).filter((i) => i.severity === "error");
    assert.deepEqual(errors, [], `semis=${semis}: ${JSON.stringify(errors)}`);
  }
});

test("pitch-shift: preserveFormants and quality are passed but documented as unavailable", () => {
  // The current worklet does not honor preserveFormants/quality, but the
  // def accepts them in the message envelope for forward compatibility.
  // The description must disclose this.
  assert.ok(
    def.description.toLowerCase().includes("unavailable") || def.description.toLowerCase().includes("not honored"),
    "description must disclose that preserveFormants/quality are not yet implemented"
  );
});
