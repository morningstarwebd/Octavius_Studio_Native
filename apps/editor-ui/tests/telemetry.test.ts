/**
 * Tests for import telemetry.
 * Run with: node --import tsx --test tests/telemetry.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { ImportTelemetry } from "../src/features/editor/media/telemetry";

test("records marks and computes stage timings", () => {
  const telemetry = new ImportTelemetry("f1", "clip.mp4", 1024);
  telemetry.mark("validating");
  telemetry.mark("probing");
  telemetry.mark("metadata-ready");
  telemetry.mark("completed");
  const timings = telemetry.finish();

  assert.equal(timings.fileId, "f1");
  assert.equal(timings.fileName, "clip.mp4");
  assert.equal(timings.fileSize, 1024);
  assert.ok(timings.totalMs >= 0);
  assert.ok(timings.probeMs >= 0);
  assert.ok(timings.stages["probing"] !== undefined);
});

test("elapsed is zero when a stage was never marked", () => {
  const telemetry = new ImportTelemetry("f2", "song.mp3", 100);
  telemetry.mark("probing");
  telemetry.finish();
  assert.equal(telemetry.finish().thumbnailMs, 0);
});

test("mark is idempotent per stage (keeps the first timestamp)", () => {
  const telemetry = new ImportTelemetry("f3", "a.mp4", 1);
  telemetry.mark("probing");
  const first = telemetry.finish().stages["probing"] as number;
  telemetry.mark("probing");
  assert.equal(telemetry.finish().stages["probing"], first);
});
