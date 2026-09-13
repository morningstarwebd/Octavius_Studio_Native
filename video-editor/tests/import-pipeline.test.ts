/**
 * Tests for the import pipeline orchestration.
 * Run with: node --import tsx --test tests/import-pipeline.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { ImportPipelineImpl, DEFAULT_IMPORT_LIMITS } from "../src/features/editor/media/pipeline/import-pipeline";
import { CapabilityRegistry } from "../src/features/editor/media/capabilities/capability-registry";
import type { ProbeManager } from "../src/features/editor/media/probe/probe-manager";
import { exactValue, estimatedValue } from "../src/features/editor/media/types";
import type { MediaProbeResult } from "../src/features/editor/media/types";

const registry = CapabilityRegistry.withRuntimeMatrix(() => null);

const browserResult: MediaProbeResult = {
  version: 1,
  source: "browser",
  container: "mp4",
  streams: [{ index: 0, kind: "video", codec: "h264", codecName: "AVC", width: 640, height: 360 }],
  durationMs: estimatedValue(5000, "browser"),
  frameRate: estimatedValue(30, "browser"),
  diagnostics: [{ code: "OK", severity: "info", message: "browser ok" }],
};

const noopProbe = {
  probe: async () => browserResult,
} as unknown as ProbeManager;

function pipeline(): ImportPipelineImpl {
  return new ImportPipelineImpl({ probe: noopProbe, registry, limits: DEFAULT_IMPORT_LIMITS });
}

test("rejects an empty file with EMPTY_FILE diagnostics", async () => {
  const result = await pipeline().importFile({ file: new File([], "empty.mp4") });
  assert.equal(result.plan.action, "reject");
  assert.ok(result.diagnostics.some((d) => d.code === "EMPTY_FILE"));
  assert.equal(result.runtimeUrl, "");
});

test("rejects an oversized file with FILE_TOO_LARGE diagnostics", async () => {
  const pipeline = new ImportPipelineImpl({ probe: noopProbe, registry, limits: { maxBytes: 100, maxChunkBytes: 64 } });
  const file = new File([new Uint8Array(1024)], "big.mp4");
  const result = await pipeline.importFile({ file });
  assert.equal(result.plan.action, "reject");
  assert.ok(result.diagnostics.some((d) => d.code === "FILE_TOO_LARGE"));
});

test("accepts a browser-decodable file and registers content identity", async () => {
  const result = await pipeline().importFile({
    file: new File(["hello media"], "clip.mp4", { type: "video/mp4" }),
  });

  assert.equal(result.plan.action, "accept");
  assert.equal(result.plan.strategy, "browser");
  assert.equal(result.kind, "video");
  assert.equal(result.fileName, "clip.mp4");
  assert.ok(result.fileSize > 0);
  assert.ok(result.assetRef?.startsWith("asset://sha256:"));
  assert.ok(result.runtimeUrl.startsWith("blob:"));
  assert.ok(result.diagnostics.some((d) => d.code === "OK"));
});

test("custom strategy context can force native for native-capable files", async () => {
  const nativeResult: MediaProbeResult = {
    version: 1,
    source: "mediainfo",
    container: "mov",
    streams: [{ index: 0, kind: "video", codec: "prores", codecName: "ProRes", width: 1920, height: 1080 }],
    durationMs: exactValue(8000, "mediainfo"),
    diagnostics: [{ code: "OK", severity: "info", message: "deep ok" }],
  };
  const nativeProbe = { probe: async () => nativeResult } as unknown as ProbeManager;
  const p = new ImportPipelineImpl({ probe: nativeProbe, registry, limits: DEFAULT_IMPORT_LIMITS });

  const withoutRuntime = await p.importFile({
    file: new File(["native media"], "clip.mov", { type: "video/quicktime" }),
  });
  assert.equal(withoutRuntime.plan.action, "reject");
  assert.ok(withoutRuntime.diagnostics.some((d) => d.code === "NATIVE_NOT_AVAILABLE"));

  const withRuntime = await p.importFile({
    file: new File(["native media"], "clip.mov", { type: "video/quicktime" }),
    strategyContext: { nativeRuntimeAvailable: true },
  });
  assert.equal(withRuntime.plan.action, "accept");
  assert.equal(withRuntime.plan.strategy, "native");
});
