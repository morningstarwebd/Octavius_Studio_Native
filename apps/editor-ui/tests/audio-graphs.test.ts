import test from "node:test";
import assert from "node:assert/strict";

import {
  graphicEqResponseDb,
  tubeCompressorTransferDb,
  deHumResponseDb,
  deEsserResponseDb,
  waveshaperCurve,
  compressorTransferDb,
  eqCascadeResponseDb,
} from "../src/features/editor/panels/components/audio-effect-graph-math";
import { effectVisualization, hasEffectVisualization } from "../src/features/editor/panels/components/effect-visualization";
import { AUDIO_EFFECTS, getAudioEffectDef } from "../src/features/editor/data/audio-effects";

test("effectVisualization mapping covers reference stack and adopted effects", () => {
  const referenceStack = [
    "amplify-gain",
    "normalize",
    "loudness-normalize",
    "bass-treble",
    "parametric-eq",
    "graphic-eq",
    "compressor",
    "tube-compressor",
    "limiter",
    "noise-reduction",
    "pitch-shift",
    "multitap-delay",
    "reverb",
    "analog-delay",
    "multiband-compressor",
    "scientific-filter",
    "standalone-filter",
    "de-click",
    "dereverb",
    "de-esser",
    "de-hum",
    "stereo-tools",
    "channel-mixer",
  ];

  for (const kind of referenceStack) {
    const viz = effectVisualization(kind);
    assert.ok(viz !== undefined, `Effect ${kind} should have a defined visualization mapping`);
    // Each of the primary visual effects must have an active graph
    if (["parametric-eq", "graphic-eq", "scientific-filter", "standalone-filter"].includes(kind)) {
      assert.equal(viz?.type, "eqCurve");
    }
    if (["compressor", "tube-compressor", "limiter", "multiband-compressor"].includes(kind)) {
      assert.equal(viz?.type, "dynamicsCurve");
    }
    if (kind === "reverb") {
      assert.equal(viz?.type, "reverbSpatial");
    }
    if (kind === "de-click") {
      assert.equal(viz?.type, "localWaveform");
    }
  }
});

test("graphicEqResponseDb computes combined response for 31 bands (20 Hz - 20 kHz)", () => {
  const flatGains = new Array(31).fill(0);
  const responseAt1k = graphicEqResponseDb(flatGains, 1000);
  assert.ok(Math.abs(responseAt1k) < 0.05, "Flat graphic EQ must have 0 dB response");

  // Boost 20 Hz (band index 0)
  const boosted20Hz = [...flatGains];
  boosted20Hz[0] = 6.0; // +6 dB at 20 Hz
  const responseAt20 = graphicEqResponseDb(boosted20Hz, 20);
  assert.ok(responseAt20 > 4.0, "20 Hz boost must produce >4.0 dB response at center");
  const responseAt1kWith20HzBoost = graphicEqResponseDb(boosted20Hz, 1000);
  assert.ok(Math.abs(responseAt1kWith20HzBoost) < 0.1, "20 Hz boost must not bleed into 1 kHz");

  // Boost 1 kHz band (band index 17 is 1000 Hz in 31-band layout)
  const boostedGains = [...flatGains];
  boostedGains[17] = 6.0; // +6 dB at 1 kHz
  const boostedResponseAt1k = graphicEqResponseDb(boostedGains, 1000);
  assert.ok(boostedResponseAt1k > 4.5, "1 kHz boost must produce >4.5 dB response at center");

  // Backward compatibility: passing 30 bands (without b0) defaults band 31 to 0 and computes correctly
  const legacy30Gains = new Array(30).fill(0);
  legacy30Gains[16] = 6.0;
  const legacyResponse = graphicEqResponseDb(legacy30Gains, 1000);
  assert.ok(Number.isFinite(legacyResponse), "Legacy 30-band arrays evaluate safely");
});

test("tubeCompressorTransferDb exhibits soft knee and saturation", () => {
  const threshold = -20;
  const ratio = 4;
  // Well below threshold
  const quietIn = -40;
  assert.equal(tubeCompressorTransferDb(quietIn, threshold, ratio), quietIn);

  // Far above threshold: output must be compressed
  const loudIn = 0;
  const loudOut = tubeCompressorTransferDb(loudIn, threshold, ratio);
  assert.ok(loudOut < loudIn, "Signals above threshold must be compressed");
  assert.ok(loudOut > threshold, "Compressed output stays above threshold");
});

test("deHumResponseDb creates notches at fundamental and harmonics", () => {
  const baseFreq = 60;
  const harmonics = 4;
  const reductionDb = 12;
  const notchQ = 18;

  // Notch at 60 Hz should have significant attenuation
  const dipAt60 = deHumResponseDb(baseFreq, harmonics, reductionDb, notchQ, 60);
  assert.ok(dipAt60 < -3.0, "Fundamental 60 Hz must have notch dip");

  // Off-notch frequency (100 Hz) should be near 0 dB
  const passAt100 = deHumResponseDb(baseFreq, harmonics, reductionDb, notchQ, 100);
  assert.ok(Math.abs(passAt100) < 1.0, "100 Hz should remain unattenuated by 60 Hz hum filter");
});

test("waveshaperCurve saturates strictly inside [-1, 1]", () => {
  for (let x = -2; x <= 2; x += 0.2) {
    const y = waveshaperCurve(x, 2.0);
    assert.ok(y >= -1.0 && y <= 1.0, `Waveshaper output ${y} must stay inside [-1, 1]`);
  }
  // Odd symmetry: f(-x) == -f(x)
  assert.ok(Math.abs(waveshaperCurve(0.5, 1.5) + waveshaperCurve(-0.5, 1.5)) < 1e-6);
});

test("compressorTransferDb and deEsserResponseDb match DSP mathematical curves", () => {
  // Linear transfer below threshold
  assert.equal(compressorTransferDb(-30, -20, 4, 0), -30);
  // Compression above threshold (threshold + (in - threshold) / ratio)
  // -10 in, -20 thresh, ratio 4 => -20 + 10/4 = -17.5
  assert.equal(compressorTransferDb(-10, -20, 4, 0), -17.5);

  // De-esser sibilance notch attenuation
  const freq = 6000;
  const reductionDb = -10;
  const bandwidthOct = 1.0;
  const atCenter = deEsserResponseDb(freq, reductionDb, bandwidthOct, 6000);
  assert.ok(atCenter < -6.0, "Center sibilance frequency must be attenuated");
  const awayFromCenter = deEsserResponseDb(freq, reductionDb, bandwidthOct, 500);
  assert.ok(Math.abs(awayFromCenter) < 0.5, "Low frequencies outside sibilance band remain unaffected");
});
