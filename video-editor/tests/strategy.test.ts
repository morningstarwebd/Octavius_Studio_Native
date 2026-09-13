/**
 * Tests for the stateless decode-strategy resolver.
 * Run with: node --import tsx --test tests/strategy.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  resolveDecodeStrategy,
  resolveImportPlan,
  buildUnsupportedDiagnostics,
} from "../src/features/editor/media/capabilities/strategy";
import type { MediaCapabilities } from "../src/features/editor/media/types";

const browserCaps: MediaCapabilities = {
  browserDecodable: true,
  nativeDecodable: true,
  ffmpegDecodable: true,
  exportable: true,
  proxiable: true,
  scrubbable: true,
};

const nativeOnlyCaps: MediaCapabilities = {
  browserDecodable: false,
  nativeDecodable: true,
  ffmpegDecodable: true,
  exportable: true,
  proxiable: true,
  scrubbable: true,
};

const noneCaps: MediaCapabilities = {
  browserDecodable: false,
  nativeDecodable: false,
  ffmpegDecodable: true,
  exportable: false,
  proxiable: false,
  scrubbable: false,
};

test("browser-decodable files use the browser strategy", () => {
  assert.equal(resolveDecodeStrategy(browserCaps, { nativeRuntimeAvailable: false, ffmpegAvailable: false }), "browser");
});

test("native-only files use native when the runtime is available", () => {
  assert.equal(
    resolveDecodeStrategy(nativeOnlyCaps, { nativeRuntimeAvailable: true, ffmpegAvailable: true }),
    "native",
  );
});

test("native-only files are unsupported without the runtime", () => {
  assert.equal(
    resolveDecodeStrategy(nativeOnlyCaps, { nativeRuntimeAvailable: false, ffmpegAvailable: false }),
    "unsupported",
  );
});

test("transcode is the fallback when ffmpeg exists", () => {
  assert.equal(
    resolveDecodeStrategy(noneCaps, { nativeRuntimeAvailable: false, ffmpegAvailable: true }),
    "transcode",
  );
});

test("explicit native preference wins over browser", () => {
  assert.equal(
    resolveDecodeStrategy(browserCaps, { nativeRuntimeAvailable: true, ffmpegAvailable: true, preference: "native" }),
    "native",
  );
});

test("import plan accepts browser-decodable media", () => {
  const plan = resolveImportPlan(browserCaps, { nativeRuntimeAvailable: false, ffmpegAvailable: false }, { container: "mp4" });
  assert.equal(plan.action, "accept");
  assert.equal(plan.strategy, "browser");
});

test("import plan rejects with actionable diagnostics for native-only media", () => {
  const plan = resolveImportPlan(
    nativeOnlyCaps,
    { nativeRuntimeAvailable: false, ffmpegAvailable: false },
    { container: "mov", videoCodec: "prores" },
  );
  assert.equal(plan.action, "reject");
  assert.equal(plan.diagnostics[0]?.code, "NATIVE_NOT_AVAILABLE");
});

test("unsupported media names the codec", () => {
  const notDecodable: MediaCapabilities = { ...noneCaps, ffmpegDecodable: false };
  const diagnostics = buildUnsupportedDiagnostics(notDecodable, { container: "mxf", videoCodec: "cineform" });
  assert.equal(diagnostics[0]?.code, "UNSUPPORTED_CODEC");
  assert.equal(diagnostics[0]?.codec, "cineform");
});
