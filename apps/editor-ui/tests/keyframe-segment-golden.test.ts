/**
 * tests/keyframe-segment-golden.test.ts
 *
 * Shared golden corpus for keyframe segment evaluation. Consumes exactly the
 * same fixture as `rust/export/crates/evaluation/tests/keyframe_segment_golden.rs`:
 * `verify/fixtures/keyframe-segment-golden.json`.
 *
 * Expected values are derived from the documented canonical rule (the LEFT
 * keyframe owns the interpolation mode), not from this sampler.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import {
  computeSourceTimeAtFrame,
  sampleKeyValue,
  type Keyframe,
  type KeyframeTrack,
  type InterpolationType,
} from "../src/features/editor/engine/keyframe-engine";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const FIXTURE = path.resolve(HERE, "../../../verify/fixtures/keyframe-segment-golden.json");

interface GoldenCase {
  name: string;
  defaultValue: number;
  keyframes: Array<{ time: number; value: number; interpolation: string }>;
  samples: Array<{ t: number; expected: number }>;
}

test("shared speed-ramp fixture matches the TS source-time integral", () => {
  const fixture = JSON.parse(fs.readFileSync(FIXTURE, "utf8")) as {
    speedCases: Array<{
      name: string;
      defaultValue: number;
      keyframes: Array<{ time: number; value: number; interpolation: string }>;
      samples: Array<{ t: number; expected: number }>;
    }>;
  };
  assert.ok(fixture.speedCases.length > 0, "speed corpus must not be empty");
  for (const c of fixture.speedCases) {
    const track: KeyframeTrack = {
      property: "speed",
      defaultValue: c.defaultValue,
      keyframes: c.keyframes.map(
        (k, i): Keyframe => ({
          id: `s${i}`,
          time: k.time,
          value: k.value,
          interpolation: k.interpolation as InterpolationType,
        }),
      ),
    };
    for (const s of c.samples) {
      const got = computeSourceTimeAtFrame(track, s.t);
      assert.ok(
        Math.abs(got - s.expected) < 1e-6,
        `${c.name} at t=${s.t}: expected ${s.expected}, got ${got}`,
      );
    }
  }
});

test("shared fixture matches the TS sampler", () => {
  const fixture = JSON.parse(fs.readFileSync(FIXTURE, "utf8")) as { cases: GoldenCase[] };
  assert.ok(fixture.cases.length > 0, "corpus must not be empty");

  for (const c of fixture.cases) {
    const track: KeyframeTrack = {
      property: "x",
      defaultValue: c.defaultValue,
      keyframes: c.keyframes.map(
        (k, i): Keyframe => ({
          id: `k${i}`,
          time: k.time,
          value: k.value,
          // The fixture stores the authored mode string; the sampler's union
          // is the validated set. Unknown modes fall back to linear there.
          interpolation: k.interpolation as InterpolationType,
        }),
      ),
    };
    for (const s of c.samples) {
      const got = Number(sampleKeyValue(track, s.t));
      assert.ok(
        Math.abs(got - s.expected) < 1e-6,
        `${c.name} at t=${s.t}: expected ${s.expected}, got ${got}`,
      );
    }
  }
});

/**
 * Duplicate-timestamp policy (pinned cross-runtime):
 *  - the segment ENTERING a timestamp interpolates to the FIRST key there,
 *  - an EXACT sample and the segment LEAVING use the LAST key there.
 * Both production samplers implement this (TS binary search "last <= t",
 * Rust `partition_point(time <= t)`); duplicate keys can only arise from
 * MOVE onto an occupied time or hand-authored tracks, since ADD replaces.
 */
test("duplicate timestamps resolve by the documented policy", () => {
  const fixture = JSON.parse(fs.readFileSync(FIXTURE, "utf8")) as {
    duplicateCases?: GoldenCase[];
  };
  assert.ok(fixture.duplicateCases && fixture.duplicateCases.length > 0, "duplicate corpus must not be empty");
  for (const c of fixture.duplicateCases) {
    const track: KeyframeTrack = {
      property: "x",
      defaultValue: c.defaultValue,
      keyframes: c.keyframes.map(
        (k, i): Keyframe => ({
          id: `d${i}`,
          time: k.time,
          value: k.value,
          interpolation: k.interpolation as InterpolationType,
        }),
      ),
    };
    for (const s of c.samples) {
      const got = Number(sampleKeyValue(track, s.t));
      assert.ok(
        Math.abs(got - s.expected) < 1e-6,
        `${c.name} at t=${s.t}: expected ${s.expected}, got ${got}`,
      );
    }
  }
});
