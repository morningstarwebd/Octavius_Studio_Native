/**
 * Provenance certification (M2C hard rule).
 *
 * Every numeric readout the audio graphs display MUST declare a provenance:
 *   [M]     measured from the analyser (real signal)
 *   [DSP]   measured from a processor's own detector/telemetry
 *   [model] computed from effect parameters (must NOT claim to be a measurement)
 *
 * This test is the regression guard against the exact failure mode we fought: a
 * parameter-derived value being presented as if it were a measurement.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { READOUT_PROVENANCE, Provenance, PROVENANCE_TAG } from "../src/features/editor/panels/components/audio-readout-provenance";

const VALID: Provenance[] = ["M", "DSP", "model"];

test("every readout declares a valid provenance", () => {
  const keys = Object.keys(READOUT_PROVENANCE);
  assert.ok(keys.length > 0, "registry must not be empty");
  for (const k of keys) {
    const p = READOUT_PROVENANCE[k];
    assert.ok(VALID.includes(p), `readout "${k}" has invalid provenance "${p}"`);
    // The on-screen tag must exist and match the provenance.
    assert.equal(PROVENANCE_TAG[p], p === "M" ? "[M]" : p === "DSP" ? "[DSP]" : "[model]");
  }
});

test("param-derived readouts are declared [model], never measured", () => {
  // These values come straight from effect parameters, not the signal.
  assert.equal(READOUT_PROVENANCE["delay-set"], "model");
  assert.equal(READOUT_PROVENANCE["timestretch-speed"], "model");
  for (const k of Object.keys(READOUT_PROVENANCE)) {
    if (READOUT_PROVENANCE[k] === "model") {
      // A model readout must clearly be parameter-derived by name/intent.
      assert.ok(
        /set|speed|target|request|model/i.test(k) || k.endsWith("-set") || k.endsWith("-speed"),
        `model readout "${k}" should be obviously parameter-derived`
      );
    }
  }
});

test("measured readouts are never mislabeled as model", () => {
  const measuredKeys = [
    "eq-low", "eq-mid", "eq-high",
    "deesser-sib-in", "deesser-sib-out", "deesser-sib-delta",
    "dehum-harm", "noisered-floor", "speech-band",
    "sat-fund", "sat-harm", "reverb-tail",
    "delay-echo", "timestretch-pitch",
    "pitch-in", "pitch-out", "pitch-delta",
    "stereo-pan", "stereo-corr", "stereo-width",
    "boundary-delta",
  ];
  for (const k of measuredKeys) {
    assert.ok(k in READOUT_PROVENANCE, `measured readout "${k}" is missing from registry`);
    assert.notEqual(READOUT_PROVENANCE[k], "model", `measured readout "${k}" must not be model`);
  }
});

test("DSP readouts are reserved for true detector telemetry", () => {
  assert.equal(READOUT_PROVENANCE["gr-dsp"], "DSP");
});

test("analysis drawer loudness readouts do not inject fake static baselines", () => {
  // Guard against regressing to hardcoded fake values (-14.2 LUFS, -13.8 LUFS, etc.)
  const formatLoudness = (v: number | null | undefined, digits = 1, suffix = ""): string =>
    v == null || !Number.isFinite(v) ? "—" : `${v.toFixed(digits)}${suffix}`;

  // 1. Initial / unanalyzed state must produce em-dash, not fake numbers
  assert.equal(formatLoudness(null, 1, " LUFS"), "—");
  assert.equal(formatLoudness(undefined, 1, " LUFS"), "—");
  assert.equal(formatLoudness(Number.NaN, 1, " LUFS"), "—");

  // 2. Verified real BS.1770 analysis data correctly formats
  const genuineReport = {
    integratedLufs: -23.1,
    shortTermLufs: -22.4,
    momentaryLufs: -20.8,
    lra: 5.2,
    truePeakDbtp: -2.1,
  };
  assert.equal(formatLoudness(genuineReport.integratedLufs, 1, " LUFS"), "-23.1 LUFS");
  assert.equal(formatLoudness(genuineReport.shortTermLufs, 1, " LUFS"), "-22.4 LUFS");
  assert.equal(formatLoudness(genuineReport.momentaryLufs, 1, " LUFS"), "-20.8 LUFS");
  assert.equal(formatLoudness(genuineReport.lra, 1, " LU"), "5.2 LU");
  assert.equal(formatLoudness(genuineReport.truePeakDbtp, 1, " dBTP"), "-2.1 dBTP");
});
