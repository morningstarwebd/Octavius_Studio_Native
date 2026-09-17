/**
 * Tests for probe-value merging (highest confidence wins).
 * Run with: node --import tsx --test tests/probe-merge.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { exactValue, estimatedValue, inferredValue, mergeProbeValue, unknownValue } from "../src/features/editor/media/types";
import { mergeProbeResults } from "../src/features/editor/media/probe/probe-manager";
import type { MediaProbeResult } from "../src/features/editor/media/types";

test("mergeProbeValue keeps the highest-confidence value", () => {
  const exact = exactValue(30, "mediainfo");
  const estimated = estimatedValue(29.9, "browser");
  assert.equal(mergeProbeValue(estimated, exact).value, 30);
  assert.equal(mergeProbeValue(exact, estimated).value, 30);
});

test("mergeProbeValue keeps primary on ties", () => {
  const a = exactValue(1000, "browser");
  const b = exactValue(2000, "mediainfo");
  assert.equal(mergeProbeValue(a, b).value, 1000);
});

test("mergeProbeValue never lets an unknown overwrite an exact", () => {
  const exact = exactValue(5, "browser");
  const unknown = unknownValue(0, "mediainfo");
  assert.equal(mergeProbeValue(exact, unknown).value, 5);
});

test("mergeProbeResults lets a deeper probe upgrade streams", () => {
  const browser: MediaProbeResult = {
    version: 1,
    source: "browser",
    container: "mp4",
    streams: [],
    durationMs: estimatedValue(12_000, "browser"),
    diagnostics: [{ code: "OK", severity: "info", message: "browser ok" }],
  };
  const mediainfo: MediaProbeResult = {
    version: 1,
    source: "mediainfo",
    container: "mp4",
    streams: [
      { index: 0, kind: "video", codec: "h264", codecName: "AVC", width: 1920, height: 1080 },
    ],
    durationMs: exactValue(12_345, "mediainfo"),
    frameRate: exactValue(30, "mediainfo"),
    diagnostics: [{ code: "OK", severity: "info", message: "deep ok" }],
  };

  const merged = mergeProbeResults(browser, mediainfo);
  assert.equal(merged.source, "mediainfo");
  assert.equal(merged.streams.length, 1);
  assert.equal(merged.durationMs.value, 12_345);
  assert.equal(merged.durationMs.confidence, "exact");
  assert.equal(merged.frameRate?.value, 30);
});

test("mergeProbeResults drops NO_PROBE_RESULT errors when a deeper probe succeeded", () => {
  const browser: MediaProbeResult = {
    version: 1,
    source: "browser",
    container: "unknown",
    streams: [],
    durationMs: inferredValue(0, "browser"),
    diagnostics: [{ code: "NO_PROBE_RESULT", severity: "error", message: "browser failed" }],
  };
  const mediainfo: MediaProbeResult = {
    version: 1,
    source: "mediainfo",
    container: "mkv",
    streams: [{ index: 0, kind: "video", codec: "h264", codecName: "AVC" }],
    durationMs: exactValue(8000, "mediainfo"),
    diagnostics: [{ code: "OK", severity: "info", message: "deep ok" }],
  };

  const merged = mergeProbeResults(browser, mediainfo);
  assert.equal(merged.container, "mkv");
  const codes = merged.diagnostics.map((d) => d.code);
  assert.ok(!codes.includes("NO_PROBE_RESULT"));
  assert.ok(codes.includes("OK"));
});

test("mergeProbeResults keeps the earlier result when secondary is empty", () => {
  const primary: MediaProbeResult = {
    version: 1,
    source: "browser",
    container: "webm",
    streams: [],
    durationMs: estimatedValue(5000, "browser"),
    diagnostics: [{ code: "OK", severity: "info", message: "ok" }],
  };
  const empty: MediaProbeResult = {
    version: 1,
    source: "mediainfo",
    container: "unknown",
    streams: [],
    durationMs: unknownValue(0, "mediainfo"),
    diagnostics: [{ code: "NO_PROBE_RESULT", severity: "error", message: "failed" }],
  };
  const merged = mergeProbeResults(primary, empty);
  assert.equal(merged.source, "browser");
  assert.equal(merged.container, "webm");
});
