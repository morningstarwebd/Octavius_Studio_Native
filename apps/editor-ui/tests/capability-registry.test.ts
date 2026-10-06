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

test("an unlisted container is not browser-decodable, but the native decoder still reads it", () => {
  const registry = CapabilityRegistry.withRuntimeMatrix(matrix);
  // H.264 inside WebM is an odd pairing, and the codec profile's container list
  // says so, which is exactly right for the BROWSER: WebM carries VP8/VP9/AV1
  // and a browser will not be handed this to decode.
  //
  // The native answer is different, and the two used to be conflated. The
  // native decoder is ffmpeg, and ffmpeg opens an H.264 stream in a WebM
  // container without complaint. `nativeDecodable` therefore asks "will the
  // decoder open it", not "is this pairing one our tables happen to list" —
  // otherwise every format the tables had not been taught about read as
  // undecodable and the import pipeline refused files the editor opens fine.
  const caps = registry.get({ container: "webm", kind: "video", videoCodec: "h264" });
  assert.equal(caps.browserDecodable, false);
  assert.equal(caps.nativeDecodable, true);
});

test("a codec the tables have never heard of still routes to the native decoder", () => {
  // This is the regression that made formats look unsupported. `getCodecProfile`
  // returns `native: false` for a codec it does not know, and the previous
  // implementation read that flag directly — so any codec missing from the
  // tables produced `nativeDecodable: false` and the pipeline rejected the file
  // instead of handing it to the decoder that could read it.
  const registry = CapabilityRegistry.withRuntimeMatrix(matrix);
  const caps = registry.get({ container: "mkv", kind: "video", videoCodec: "unknown" });
  assert.equal(caps.browserDecodable, false, "no browser can be promised this");
  assert.equal(caps.nativeDecodable, true, "the native decoder must still be offered it");
});

test("a recognised container with an unknown codec reaches the native decoder", () => {
  const registry = CapabilityRegistry.withRuntimeMatrix(matrix);
  // One entry per container the editor supports but a browser will not open.
  // These are the formats that used to import and then show a black frame.
  for (const container of [
    "mxf",
    "mpeg-ts",
    "m2ts",
    "wmv",
    "asf",
    "vob",
    "dv",
    "3gp",
    "flv",
    "mpeg",
    "avi",
    "mkv",
  ] as const) {
    const caps = registry.get({ container, kind: "video", videoCodec: "unknown" });
    assert.equal(
      caps.nativeDecodable,
      true,
      `${container} must route to the native decoder`,
    );
  }
});

test("an unrecognised container is never claimed decodable", () => {
  // The one thing that must stay refused: a container nothing recognises has no
  // decoder path worth promising. Sniffing the content is the answer here, not
  // optimism in a capability table.
  const registry = CapabilityRegistry.withRuntimeMatrix(matrix);
  const caps = registry.get({ container: "unknown", kind: "video", videoCodec: "h264" });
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
