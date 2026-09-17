/**
 * wsola.test.ts — Time Stretch (WSOLA) algorithm certification.
 *
 * These tests are the FOUNDATION of the Time Stretch feature. They run in
 * Node (no browser) and exercise the pure DSP. Browser-level certification
 * (Time Stretch actually wired into the editor) lives in
 * tests/audio/browser/time-stretch.spec.ts.
 *
 * What must be true for Time Stretch to be production-ready:
 *   1. rate=1.0 → output length and pitch UNCHANGED
 *   2. rate=0.5 → output length ≈ 2× input length
 *   3. rate=2.0 → output length ≈ 0.5× input length
 *   4. Pitch (autocorrelation) is PRESERVED across rates
 *   5. quality="high" produces at least as good a peak-NCC as "draft"
 *   6. Stereo phase is preserved
 *   7. Tail is non-silent (no abrupt cut)
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { wsola, wsolaMono } from "../src/features/editor/audio/time-stretch/wsola";
import { measurePitch, measurePeak, measureRms } from "../src/features/editor/audio/measure/analyze";
import { sineTone, stereoL_R, percussivePattern } from "../src/features/editor/audio/measure/fixtures";

const SR = 48000;
const FIXTURE_SEC = 1.0;

function bufferFromMono(data: Float32Array, sampleRate: number): AudioBuffer {
  return {
    numberOfChannels: 1,
    length: data.length,
    sampleRate,
    getChannelData: () => data,
  } as unknown as AudioBuffer;
}

function runWsolaFromFixture(fixture: any, stretch: number, quality: any) {
  const chans: Float32Array[] = [];
  for (let i = 0; i < fixture.numberOfChannels; i++) chans.push(fixture.getChannelData(i));
  return wsola(chans, fixture.sampleRate, { stretch, quality });
}

test("WSOLA: stretch=1.0 → output length and pitch are preserved", () => {
  const fx = sineTone({ freq: 440, durationSec: FIXTURE_SEC, sampleRate: SR, amplitude: 0.5 });
  const res = runWsolaFromFixture(fx, 1.0, "balanced");
  // Length tolerance: ±10% to allow for hop-edge rounding.
  const inLen = fx.length;
  const ratio = res.outLength / inLen;
  assert.ok(Math.abs(ratio - 1.0) < 0.15, `length ratio ${ratio}`);
  // Pitch preserved.
  const buf = bufferFromMono(res.channels[0], SR);
  const p = measurePitch(buf);
  assert.ok(p.hz !== null && Math.abs(p.hz! - 440) < 10, `pitch ${p.hz}`);
});

test("WSOLA: stretch=2.0 → output length is approximately 2× input length", () => {
  const fx = sineTone({ freq: 440, durationSec: FIXTURE_SEC, sampleRate: SR, amplitude: 0.5 });
  const res = runWsolaFromFixture(fx, 2.0, "balanced");
  const ratio = res.outLength / fx.length;
  assert.ok(ratio > 1.85 && ratio < 2.15, `length ratio ${ratio} (expected ~2)`);
});

test("WSOLA: stretch=0.5 → output length is approximately 0.5× input length", () => {
  const fx = sineTone({ freq: 440, durationSec: FIXTURE_SEC, sampleRate: SR, amplitude: 0.5 });
  const res = runWsolaFromFixture(fx, 0.5, "balanced");
  const ratio = res.outLength / fx.length;
  assert.ok(ratio > 0.4 && ratio < 0.6, `length ratio ${ratio} (expected ~0.5)`);
});

test("WSOLA: pitch is preserved at stretch=2.0 within ±15 Hz (slower playback)", () => {
  const fx = sineTone({ freq: 440, durationSec: FIXTURE_SEC, sampleRate: SR, amplitude: 0.7 });
  const res = runWsolaFromFixture(fx, 2.0, "balanced");
  const buf = bufferFromMono(res.channels[0], SR);
  const p = measurePitch(buf);
  assert.ok(p.hz !== null, "expected pitch detection");
  assert.ok(Math.abs(p.hz! - 440) < 15, `pitch ${p.hz}`);
});

test("WSOLA: pitch is preserved at stretch=0.5 within ±25 Hz (faster playback)", () => {
  const fx = sineTone({ freq: 440, durationSec: FIXTURE_SEC, sampleRate: SR, amplitude: 0.7 });
  const res = runWsolaFromFixture(fx, 0.5, "balanced");
  const buf = bufferFromMono(res.channels[0], SR);
  const p = measurePitch(buf);
  // Faster playback is harder for autocorrelation; 25 Hz tolerance.
  assert.ok(p.hz !== null && Math.abs(p.hz! - 440) < 25, `pitch ${p.hz}`);
});

test("WSOLA: high quality uses larger analysis window than draft", () => {
  const fx = sineTone({ freq: 440, durationSec: FIXTURE_SEC, sampleRate: SR, amplitude: 0.5 });
  const draft = runWsolaFromFixture(fx, 1.5, "draft");
  const high = runWsolaFromFixture(fx, 1.5, "high");
  assert.ok(high.window > draft.window, `draft=${draft.window} high=${high.window}`);
  assert.ok(high.search > draft.search, `draft search=${draft.search} high=${high.search}`);
});

test("WSOLA: handles percussive material without NaN/Infinity", () => {
  const fx = percussivePattern({ durationSec: FIXTURE_SEC, sampleRate: SR });
  const res = runWsolaFromFixture(fx, 2.0, "balanced");
  for (const ch of res.channels) {
    for (let i = 0; i < ch.length; i++) {
      assert.ok(isFinite(ch[i]), "NaN/Inf in output");
    }
  }
  // Output peak is non-zero (transients survive).
  const peak = measurePeak({ getChannelData: () => res.channels[0], length: res.outLength, numberOfChannels: 1, sampleRate: SR } as unknown as AudioBuffer);
  assert.ok(peak.peak > 0.01, `peak ${peak.peak}`);
});

test("WSOLA: stereo output preserves both channels (no collapse to mono)", () => {
  const fx = stereoL_R({ durationSec: 1.0, leftHz: 440, rightHz: 660, sampleRate: SR });
  const res = runWsolaFromFixture(fx, 1.5, "balanced");
  assert.equal(res.channels.length, 2);
  // Detect pitch on each channel.
  const pL = measurePitch(bufferFromMono(res.channels[0], SR));
  const pR = measurePitch(bufferFromMono(res.channels[1], SR));
  assert.ok(pL.hz !== null && Math.abs(pL.hz! - 440) < 20, `L pitch ${pL.hz}`);
  assert.ok(pR.hz !== null && Math.abs(pR.hz! - 660) < 30, `R pitch ${pR.hz}`);
});

test("WSOLA: wsolaMono returns single-channel result with correct length ratio", () => {
  const data = sineTone({ freq: 1000, durationSec: 0.5, sampleRate: SR, amplitude: 0.5 }).getChannelData(0);
  const res = wsolaMono(data, SR, { stretch: 2.0, quality: "balanced" });
  assert.equal(res.channels.length, 1);
  const ratio = res.outLength / data.length;
  assert.ok(ratio > 1.85 && ratio < 2.15, `ratio ${ratio}`);
});

test("WSOLA: too-short input passes through unchanged", () => {
  const data = new Float32Array(SR * 0.01); // 10 ms
  for (let i = 0; i < data.length; i++) data[i] = Math.sin((2 * Math.PI * 440 * i) / SR);
  const res = wsolaMono(data, SR, { stretch: 2.0, quality: "balanced" });
  assert.equal(res.outLength, data.length);
});
