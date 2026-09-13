/**
 * Tests for capability resolution (facts, never decisions).
 * Run with: node --import tsx --test tests/capability-registry.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { CapabilityRegistry } from "../src/features/editor/media/capabilities/capability-registry";
import type { BrowserDecodeMatrix } from "../src/features/editor/media/capabilities/browser-decoding";

const matrix: BrowserDecodeMatrix = () => null;

test("H.264 MP4 is browser-decodable per profile", () => {
  const registry = CapabilityRegistry.withRuntimeMatrix(matrix);
  const caps = registry.get({ container: "mp4", kind: "video", videoCodec: "h264" });
  assert.equal(caps.browserDecodable, true);
  assert.equal(caps.nativeDecodable, true);
  assert.equal(caps.exportable, true);
});

test("ProRes is native-only and never browser-decodable", () => {
  const registry = CapabilityRegistry.withRuntimeMatrix(matrix);
  const caps = registry.get({ container: "mov", kind: "video", videoCodec: "prores" });
  assert.equal(caps.browserDecodable, false);
  assert.equal(caps.nativeDecodable, true);
  assert.equal(caps.ffmpegDecodable, true);
});

test("HEVC depends on the runtime matrix, not the profile", () => {
  const matrixTrue: BrowserDecodeMatrix = (container, codec) => (codec === "hevc" ? true : null);
  const registry = CapabilityRegistry.withRuntimeMatrix(matrixTrue);
  const caps = registry.get({ container: "mp4", kind: "video", videoCodec: "hevc" });
  assert.equal(caps.browserDecodable, true);
});

test("unknown codec yields no decodability", () => {
  const registry = CapabilityRegistry.withRuntimeMatrix(matrix);
  const caps = registry.get({ container: "unknown", kind: "video", videoCodec: "unknown" });
  assert.equal(caps.browserDecodable, false);
  assert.equal(caps.nativeDecodable, false);
  assert.equal(caps.ffmpegDecodable, true);
});

test("codec inside a disallowed container is not browser-decodable", () => {
  const registry = CapabilityRegistry.withRuntimeMatrix(matrix);
  const caps = registry.get({ container: "webm", kind: "video", videoCodec: "h264" });
  assert.equal(caps.browserDecodable, false);
  assert.equal(caps.nativeDecodable, false);
});

test("images are always decodable", () => {
  const registry = CapabilityRegistry.withRuntimeMatrix(matrix);
  const caps = registry.get({ container: "png", kind: "image" });
  assert.equal(caps.browserDecodable, true);
  assert.equal(caps.exportable, true);
});

test("static unknown facts never claim decodability", () => {
  const caps = CapabilityRegistry.unknown({ container: "unknown", kind: "video" });
  assert.equal(caps.browserDecodable, false);
  assert.equal(caps.ffmpegDecodable, true);
});
