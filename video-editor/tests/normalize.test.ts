/**
 * Tests for probe-result normalization.
 * Run with: node --import tsx --test tests/normalize.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { normalizeProbeResult } from "../src/features/editor/media/pipeline/normalize";
import { exactValue, estimatedValue } from "../src/features/editor/media/types";
import type { MediaProbeResult } from "../src/features/editor/media/types";

function probe(overrides: Partial<MediaProbeResult> = {}): MediaProbeResult {
  return {
    version: 1,
    source: "mediainfo",
    container: "mp4",
    streams: [{ index: 0, kind: "video", codec: "h264", codecName: "AVC", width: 1920, height: 1080 }],
    durationMs: exactValue(10_000, "mediainfo"),
    frameRate: exactValue(30, "mediainfo"),
    diagnostics: [],
    ...overrides,
  };
}

test("normalizes rotation to [0, 360)", () => {
  assert.equal(normalizeProbeResult(probe({ rotation: exactValue(-90, "mediainfo") })).rotation, 270);
  assert.equal(normalizeProbeResult(probe({ rotation: exactValue(450, "mediainfo") })).rotation, 90);
  assert.equal(normalizeProbeResult(probe()).rotation, 0);
});

test("swaps display dimensions for 90/270 rotation", () => {
  const rotated = normalizeProbeResult(probe({ rotation: exactValue(90, "mediainfo") }));
  assert.equal(rotated.width, 1080);
  assert.equal(rotated.height, 1920);
  const normal = normalizeProbeResult(probe({ rotation: exactValue(180, "mediainfo") }));
  assert.equal(normal.width, 1920);
  assert.equal(normal.height, 1080);
});

test("applies pixel aspect ratio to display width", () => {
  const wide = normalizeProbeResult(
    probe({
      color: { pixelAspectRatio: exactValue({ x: 2, y: 1 }, "mediainfo") },
    }),
  );
  assert.equal(wide.width, 3840);
  assert.equal(wide.height, 1080);
  const warnings = wide.warnings.map((w) => w.code);
  assert.ok(warnings.includes("LOW_CONFIDENCE_METADATA"));
});

test("flags VFR with an estimate warning", () => {
  const normalized = normalizeProbeResult(probe({ vfr: exactValue(true, "mediainfo") }));
  assert.equal(normalized.vfr, true);
  assert.ok(normalized.warnings.some((w) => /variable frame rate/.test(w.message)));
});

test("clamps duration and derives frame rate", () => {
  const normalized = normalizeProbeResult(probe({ durationMs: exactValue(-5, "mediainfo"), frameRate: estimatedValue(29.97, "browser") }));
  assert.equal(normalized.durationMs, 0);
  assert.equal(normalized.frameRate, 29.97);
});

test("passes the probe through immutably", () => {
  const source = probe();
  const normalized = normalizeProbeResult(source);
  assert.equal(normalized.probe, source);
  assert.equal(source.streams[0]?.codec, "h264");
});
