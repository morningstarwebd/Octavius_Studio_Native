/**
 * time-stretch-apply.test.ts — Time Stretch clip-transform certification.
 *
 * These tests cover the HOST integration layer (apply-time-stretch), which
 * is what the editor calls when the user changes the time-stretch effect.
 * Browser-level certification (UI → mixer → WSOLA) lives in
 * tests/audio/browser/time-stretch.spec.ts.
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { applyTimeStretchToClip } from "../src/features/editor/audio/time-stretch/apply";

const SR = 48000;
const FIXTURE_SEC = 1.0;

// Minimal sine fixture (inline — the measure/ directory was removed in the
// native-execution cleanup; apply-time-stretch only needs deterministic samples).
function sineTone(opts: { freq: number; durationSec: number; sampleRate: number; amplitude?: number }) {
  const amp = opts.amplitude ?? 0.8;
  const n = Math.floor(opts.durationSec * opts.sampleRate);
  const data = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    data[i] = amp * Math.sin((2 * Math.PI * opts.freq * i) / opts.sampleRate);
  }
  return {
    numberOfChannels: 1,
    length: n,
    sampleRate: opts.sampleRate,
    duration: opts.durationSec,
    getChannelData: () => data,
  };
}

// AudioBuffer shim for Node (the harness only runs in a real browser). The
// shim mirrors the AudioBuffer interface used by the apply function.
class AudioBufferShim {
  numberOfChannels: number;
  length: number;
  sampleRate: number;
  duration: number;
  private channels: Float32Array[];
  constructor(opts: { numberOfChannels: number; length: number; sampleRate: number }) {
    this.numberOfChannels = opts.numberOfChannels;
    this.length = opts.length;
    this.sampleRate = opts.sampleRate;
    this.duration = opts.length / opts.sampleRate;
    this.channels = new Array(opts.numberOfChannels).fill(0).map(() => new Float32Array(opts.length));
  }
  getChannelData(c: number): Float32Array { return this.channels[c]; }
  copyToChannel(src: Float32Array, c: number, offset: number): void {
    this.channels[c].set(src, offset);
  }
  copyFromChannel(dst: Float32Array, c: number, offset: number): void {
    dst.set(this.channels[c].subarray(offset, offset + dst.length));
  }
}
(globalThis as any).AudioBuffer = AudioBufferShim;

/** Build a real AudioBuffer from a fixture (the harness only has Float32-backed fakes). */
function fixtureToAudioBuffer(fx: any): AudioBuffer {
  const buf = new (globalThis as any).AudioBuffer({
    numberOfChannels: fx.numberOfChannels,
    length: fx.length,
    sampleRate: fx.sampleRate,
  });
  for (let c = 0; c < fx.numberOfChannels; c++) {
    buf.copyToChannel(fx.getChannelData(c), c, 0);
  }
  return buf;
}

test("applyTimeStretchToClip: stretch=1.0 → identity (no re-render, no playback rate change)", () => {
  const fx = sineTone({ freq: 440, durationSec: FIXTURE_SEC, sampleRate: SR });
  const buf = fixtureToAudioBuffer(fx);
  const r = applyTimeStretchToClip(buf, { speedPct: 100, preservePitch: true });
  assert.equal(r.prerendered, false);
  assert.equal(r.playbackRate, 1);
  assert.equal(r.source, buf);
  assert.ok(Math.abs(r.durationSec - 1.0) < 0.001);
});

test("applyTimeStretchToClip: preservePitch=false, 50% speed → playbackRate=0.5, no re-render", () => {
  const fx = sineTone({ freq: 440, durationSec: FIXTURE_SEC, sampleRate: SR });
  const buf = fixtureToAudioBuffer(fx);
  const r = applyTimeStretchToClip(buf, { speedPct: 50, preservePitch: false });
  assert.equal(r.prerendered, false);
  assert.equal(r.playbackRate, 0.5);
  assert.equal(r.source, buf);
  // Duration: 1 sec / 0.5 = 2 sec.
  assert.ok(Math.abs(r.durationSec - 2.0) < 0.001);
});

/**
 * Pitch-preserved WSOLA is a browser-DSP implementation that has been retired:
 * Rust is the only audio authority, and it does not implement native WSOLA yet.
 * The contract is therefore an explicit refusal, never a silent browser
 * fallback. When the native implementation lands, restore the execution
 * assertions from this test's git history against the native path.
 */
test("applyTimeStretchToClip: preservePitch=true fails explicitly instead of running browser WSOLA", () => {
  const fx = sineTone({ freq: 440, durationSec: FIXTURE_SEC, sampleRate: SR, amplitude: 0.7 });
  const buf = fixtureToAudioBuffer(fx);
  const cases: Array<{
    speedPct: number;
    preservePitch: boolean;
    quality?: "draft" | "balanced" | "high";
  }> = [
    { speedPct: 50, preservePitch: true },
    { speedPct: 200, preservePitch: true },
    { speedPct: 50, preservePitch: true, quality: "draft" },
    { speedPct: 50, preservePitch: true, quality: "high" },
  ];
  for (const params of cases) {
    assert.throws(
      () => applyTimeStretchToClip(buf, params),
      /time-stretch pitch-preserved \(WSOLA\) is not yet supported natively/,
      JSON.stringify(params),
    );
  }
});

test("applyTimeStretchToClip: speedPct out of range is clamped to [25, 400]", () => {
  const fx = sineTone({ freq: 440, durationSec: 0.5, sampleRate: SR, amplitude: 0.7 });
  const buf = fixtureToAudioBuffer(fx);
  // Below min: should clamp to 25% (4x stretch).
  const r1 = applyTimeStretchToClip(buf, { speedPct: 5, preservePitch: false });
  assert.equal(r1.playbackRate, 0.25);
  // Above max: should clamp to 400% (0.25x stretch).
  const r2 = applyTimeStretchToClip(buf, { speedPct: 999, preservePitch: false });
  assert.equal(r2.playbackRate, 4);
});
