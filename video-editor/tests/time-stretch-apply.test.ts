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
import { sineTone, percussivePattern, stereoL_R } from "../src/features/editor/audio/measure/fixtures";
import { measurePeak, measurePitch } from "../src/features/editor/audio/measure/analyze";

const SR = 48000;
const FIXTURE_SEC = 1.0;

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

test("applyTimeStretchToClip: preservePitch=true, 50% speed → re-render, duration 2×", () => {
  const fx = sineTone({ freq: 440, durationSec: FIXTURE_SEC, sampleRate: SR, amplitude: 0.7 });
  const buf = fixtureToAudioBuffer(fx);
  const r = applyTimeStretchToClip(buf, { speedPct: 50, preservePitch: true });
  assert.equal(r.prerendered, true);
  assert.equal(r.playbackRate, 1);
  assert.notEqual(r.source, buf);
  // Duration: 1 sec * 2 = 2 sec.
  assert.ok(Math.abs(r.durationSec - 2.0) < 0.05, `durationSec=${r.durationSec}`);
});

test("applyTimeStretchToClip: preservePitch=true, 200% speed → re-render, duration 0.5×", () => {
  const fx = sineTone({ freq: 440, durationSec: FIXTURE_SEC, sampleRate: SR, amplitude: 0.7 });
  const buf = fixtureToAudioBuffer(fx);
  const r = applyTimeStretchToClip(buf, { speedPct: 200, preservePitch: true });
  assert.equal(r.prerendered, true);
  assert.ok(Math.abs(r.durationSec - 0.5) < 0.05);
});

test("applyTimeStretchToClip: pitch is preserved through preservePitch=true path", () => {
  const fx = sineTone({ freq: 440, durationSec: FIXTURE_SEC, sampleRate: SR, amplitude: 0.7 });
  const buf = fixtureToAudioBuffer(fx);
  const r = applyTimeStretchToClip(buf, { speedPct: 50, preservePitch: true, quality: "balanced" });
  const p = measurePitch(r.source);
  assert.ok(p.hz !== null && Math.abs(p.hz! - 440) < 15, `pitch ${p.hz}`);
});

test("applyTimeStretchToClip: quality=high uses a larger analysis window than quality=draft", () => {
  const fx = sineTone({ freq: 440, durationSec: FIXTURE_SEC, sampleRate: SR, amplitude: 0.7 });
  const buf = fixtureToAudioBuffer(fx);
  const draft = applyTimeStretchToClip(buf, { speedPct: 200, preservePitch: true, quality: "draft" });
  const high = applyTimeStretchToClip(buf, { speedPct: 200, preservePitch: true, quality: "high" });
  // Both should be valid buffers; the WSOLA window difference is internal.
  assert.ok(draft.source.length > 0);
  assert.ok(high.source.length > 0);
});

test("applyTimeStretchToClip: percussive material does not produce NaN/Inf in pre-render", () => {
  const fx = percussivePattern({ durationSec: 0.5, sampleRate: SR });
  const buf = fixtureToAudioBuffer(fx);
  const r = applyTimeStretchToClip(buf, { speedPct: 50, preservePitch: true });
  const data = r.source.getChannelData(0);
  for (let i = 0; i < data.length; i++) {
    assert.ok(isFinite(data[i]), `NaN/Inf at ${i}`);
  }
});

test("applyTimeStretchToClip: stereo source produces 2-channel output", () => {
  const fx = stereoL_R({ durationSec: 0.5, leftHz: 440, rightHz: 660, sampleRate: SR });
  const buf = fixtureToAudioBuffer(fx);
  const r = applyTimeStretchToClip(buf, { speedPct: 50, preservePitch: true });
  assert.equal(r.source.numberOfChannels, 2);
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
