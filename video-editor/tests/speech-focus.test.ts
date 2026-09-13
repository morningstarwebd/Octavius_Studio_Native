/**
 * speech-focus.test.ts — Speech Focus (Voice EQ) certification.
 *
 * Verifies:
 *   - Every control has a measurable effect on the built chain.
 *   - Each control maps to a real DSP change (not metadata).
 *   - The chain is a real, valid audio processing chain.
 *   - The status is now "production" (after certification).
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
  getAudioEffectDef,
  defaultAudioParams,
  isAudioEffectLive,
} from "../src/features/editor/data/audio-effects";
import { validateAudioChain } from "../src/features/editor/audio/graph/graph-validator";

const def = getAudioEffectDef("speech-focus")!;

test("Speech Focus is now a production-status effect", () => {
  assert.equal(def.status, "production");
  assert.equal(isAudioEffectLive("speech-focus"), true);
});

test("Speech Focus has Amount, Clarity, and Background Suppression controls", () => {
  const keys = def.controls.map((c) => c.key);
  assert.ok(keys.includes("amount"));
  assert.ok(keys.includes("clarity"));
  assert.ok(keys.includes("backgroundSuppression"));
});

test("Speech Focus chain is a valid audio processing graph", () => {
  const chain = def.buildChain(defaultAudioParams(def));
  const errors = validateAudioChain(chain).filter((i) => i.severity === "error");
  assert.deepEqual(errors, []);
});

test("Speech Focus: Amount=0 produces a different chain than Amount=100", () => {
  const base = defaultAudioParams(def);
  const a0 = def.buildChain({ ...base, amount: 0 });
  const a100 = def.buildChain({ ...base, amount: 100 });
  // Look at the HPF node — its frequency should differ.
  const hpf0 = (a0.nodes as any[]).find((n: any) => n.id === "hpf");
  const hpf100 = (a100.nodes as any[]).find((n: any) => n.id === "hpf");
  assert.ok(hpf0 && hpf100, "both chains have an HPF");
  // amount=0 → hpfFreq=60; amount=100 → hpfFreq=140
  assert.equal(hpf0.params.frequency, 60);
  assert.equal(hpf100.params.frequency, 140);
});

test("Speech Focus: Clarity=0 produces no presence boost; Clarity=100 produces +6 dB", () => {
  const base = defaultAudioParams(def);
  const c0 = def.buildChain({ ...base, clarity: 0 });
  const c100 = def.buildChain({ ...base, clarity: 100 });
  const p0 = (c0.nodes as any[]).find((n: any) => n.id === "presence");
  const p100 = (c100.nodes as any[]).find((n: any) => n.id === "presence");
  assert.ok(p0 && p100);
  assert.equal(p0.params.gain, 0);
  assert.ok(Math.abs(p100.params.gain - 6) < 0.01, `p100.gain=${p100.params.gain}`);
});

test("Speech Focus: Background Suppression=0 leaves LPF at 18 kHz; =100 drops to 8 kHz", () => {
  const base = defaultAudioParams(def);
  const b0 = def.buildChain({ ...base, backgroundSuppression: 0 });
  const b100 = def.buildChain({ ...base, backgroundSuppression: 100 });
  const lpf0 = (b0.nodes as any[]).find((n: any) => n.id === "lpf");
  const lpf100 = (b100.nodes as any[]).find((n: any) => n.id === "lpf");
  assert.ok(lpf0 && lpf100);
  assert.equal(lpf0.params.frequency, 18000);
  assert.equal(lpf100.params.frequency, 8000);
});

test("Speech Focus: Amount scales the compressor threshold and ratio", () => {
  const base = defaultAudioParams(def);
  const a0 = def.buildChain({ ...base, amount: 0 });
  const a100 = def.buildChain({ ...base, amount: 100 });
  const c0 = (a0.nodes as any[]).find((n: any) => n.id === "compressor");
  const c100 = (a100.nodes as any[]).find((n: any) => n.id === "compressor");
  assert.ok(c0 && c100);
  // amount=0 → threshold=-30, ratio=1
  // amount=100 → threshold=-50, ratio=6
  assert.equal(c0.params.threshold, -30);
  assert.equal(c0.params.ratio, 1);
  assert.equal(c100.params.threshold, -50);
  assert.equal(c100.params.ratio, 6);
});

test("Speech Focus: Amount=0 chain is a complete processing chain (still EQ + LPF, no compression)", () => {
  // Even at amount=0, the chain must remain structurally valid.
  const base = defaultAudioParams(def);
  const a0 = def.buildChain({ ...base, amount: 0 });
  const errors = validateAudioChain(a0).filter((i) => i.severity === "error");
  assert.deepEqual(errors, []);
  // The chain should still have the LPF and the HPF (they just use default settings).
  const nodeIds = (a0.nodes as any[]).map((n: any) => n.id);
  assert.ok(nodeIds.includes("hpf"));
  assert.ok(nodeIds.includes("lpf"));
  assert.ok(nodeIds.includes("compressor"));
});

test("Speech Focus: does not fake source separation (no ML claim, no deceptive description)", () => {
  // The description must not promise voice isolation from arbitrary background.
  // It must clearly state this is a voice EQ / speech enhancement, not stem separation.
  const desc = def.description.toLowerCase();
  assert.ok(desc.includes("voice eq") || desc.includes("speech enhancement") || desc.includes("not source separation"),
    "description must disclose that this is voice EQ, not source separation");
});
