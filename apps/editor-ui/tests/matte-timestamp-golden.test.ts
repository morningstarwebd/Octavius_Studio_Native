/**
 * Shared golden vectors for browser → native matte timestamp parity.
 *
 * `rust/export/tests/fixtures/matte-timestamp-golden.json` is the single
 * source of truth consumed by BOTH sides:
 *
 *   - this file drives the TypeScript planner (`resolveMaskTimes`,
 *     `matteFrameIndexFromSourceMs`, `nativeMatteRequestsForClip`,
 *     `planMatteSet`);
 *   - `rust/export/crates/evaluation/src/clip_eval/matte_pts_parity_tests.rs`
 *     drives the real native evaluator (`evaluate_clip`) over the same JSON.
 *
 * A scenario that only one side passes is a parity break: the browser would
 * stage a frame under a key the exporter never asks for (or ask for a key the
 * browser never staged).
 *
 * RUN: node --import tsx --test tests/matte-timestamp-golden.test.ts
 */
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import {
  nativeMatteRequestsForClip,
  planMatteSet,
  type MatteClipTiming,
  type MatteSetMeta,
} from "../src/features/editor/rotoscope/bridge/matte-plan";
import {
  matteFrameIndexFromSourceMs,
  resolveMaskTimes,
} from "../src/features/editor/player/mask/matte-time";

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = join(HERE, "..", "..", "..");
const FIXTURE = join(ROOT, "rust", "export", "tests", "fixtures", "matte-timestamp-golden.json");

interface GoldenFrame {
  timelineFrame: number;
  timelineMs: number;
  sourceMs: number;
  ptsUs: number;
  matteFrameIndex: number;
}

interface GoldenClip {
  clipId: string;
  display: { from: number; to: number };
  trim: { from: number; to: number };
  details: Record<string, unknown>;
  speedTrack: Record<string, unknown> | null;
  frames: GoldenFrame[];
}

interface GoldenScenario {
  name: string;
  window: { startFrame: number; totalFrames: number; fps: number };
  clips: GoldenClip[];
  unionPtsUs: number[];
}

interface GoldenFixture {
  version: number;
  meta: MatteSetMeta;
  scenarios: GoldenScenario[];
}

const fixture: GoldenFixture = JSON.parse(readFileSync(FIXTURE, "utf8"));

function asClip(golden: GoldenClip, meta: MatteSetMeta): MatteClipTiming {
  return {
    clipId: golden.clipId,
    setId: meta.setId,
    version: meta.version,
    display: golden.display,
    trim: golden.trim,
    details: golden.details,
    speedTrack: golden.speedTrack as MatteClipTiming["speedTrack"],
  };
}

test("fixture covers the scenarios parity actually depends on", () => {
  assert.equal(fixture.version, 1);
  const names = fixture.scenarios.map((s) => s.name);
  for (const required of [
    "normal_playback",
    "trimmed_in",
    "reverse",
    "constant_speed_50",
    "variable_speed_200",
    "mark_in",
    "mark_out",
    "display_filter",
    "seek_static_rate",
    "shared_set",
  ]) {
    assert.ok(names.includes(required), `missing scenario '${required}'`);
  }
});

for (const scenario of fixture.scenarios) {
  test(`golden scenario ${scenario.name}: TS clock and matte index match`, () => {
    const meta = fixture.meta;
    for (const golden of scenario.clips) {
      const clip = asClip(golden, meta);
      for (const frame of golden.frames) {
        const times = resolveMaskTimes({
          clipMs: frame.timelineMs - clip.display.from,
          timelineMs: frame.timelineMs,
          trim: clip.trim,
          details: clip.details,
          speedTrack: clip.speedTrack,
        });
        assert.ok(
          Math.abs(times.sourceMs - frame.sourceMs) < 1e-6,
          `${scenario.name}/${golden.clipId} frame ${frame.timelineFrame}: ` +
            `source ${times.sourceMs} != golden ${frame.sourceMs}`,
        );
        assert.equal(Math.round(times.sourceMs * 1000), frame.ptsUs);
        assert.equal(
          matteFrameIndexFromSourceMs(times.sourceMs, clip.trim.from, meta.fps, meta.totalFrames),
          frame.matteFrameIndex,
        );
      }
    }
  });

  test(`golden scenario ${scenario.name}: planner requests match frame vectors`, () => {
    const meta = fixture.meta;
    for (const golden of scenario.clips) {
      const requests = nativeMatteRequestsForClip(
        asClip(golden, meta),
        meta,
        scenario.window,
      );
      assert.deepEqual(
        requests.map((r) => r.ptsUs),
        golden.frames.map((f) => f.ptsUs),
        `${scenario.name}/${golden.clipId}: request timestamps drifted from golden`,
      );
      assert.deepEqual(
        requests.map((r) => r.frameIndex),
        golden.frames.map((f) => f.matteFrameIndex),
        `${scenario.name}/${golden.clipId}: request frame indices drifted from golden`,
      );
    }
  });

  test(`golden scenario ${scenario.name}: staged union matches`, () => {
    const meta = fixture.meta;
    const plan = planMatteSet(
      scenario.clips.map((c) => asClip(c, meta)),
      meta,
      scenario.window,
    );
    assert.deepEqual(
      plan.requests.map((r) => r.ptsUs),
      scenario.unionPtsUs,
      `${scenario.name}: staged timestamp union drifted from golden`,
    );
    for (const golden of scenario.clips) {
      for (const frame of golden.frames) {
        const req = plan.requests.find((r) => r.ptsUs === frame.ptsUs);
        assert.ok(req, `${scenario.name}: union is missing ${frame.ptsUs}us`);
        assert.equal(req.frameIndex, frame.matteFrameIndex);
      }
    }
  });
}
