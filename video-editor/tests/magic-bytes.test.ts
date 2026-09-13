/**
 * Tests for container detection (magic bytes + extension hints).
 * Run with: node --import tsx --test tests/magic-bytes.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { detectContainer, readHeader } from "../src/features/editor/media/detect/magic-bytes";
import { detectContainerFromFile } from "../src/features/editor/media/probe/browser-probe";

const bytes = (...values: number[]) => new Uint8Array(values);
const ascii = (text: string) => Array.from(text, (c) => c.charCodeAt(0));

test("detects MP4 by ftyp brand", () => {
  const header = bytes(...[0, 0, 0, 24], ...ascii("ftyp"), ...ascii("isom"));
  const result = detectContainer(header);
  assert.equal(result.container, "mp4");
  assert.equal(result.confidence, "exact");
});

test("detects MOV by qt brand", () => {
  const header = bytes(...[0, 0, 0, 24], ...ascii("ftyp"), ...ascii("qt  "));
  const result = detectContainer(header);
  assert.equal(result.container, "mov");
  assert.equal(result.confidence, "exact");
});

test("detects WAV in RIFF", () => {
  const header = bytes(...ascii("RIFF"), 0, 0, 0, 0, ...ascii("WAVE"));
  const result = detectContainer(header);
  assert.equal(result.container, "wav");
  assert.equal(result.confidence, "exact");
});

test("detects AVI in RIFF", () => {
  const header = bytes(...ascii("RIFF"), 0, 0, 0, 0, ...ascii("AVI "));
  const result = detectContainer(header);
  assert.equal(result.container, "avi");
  assert.equal(result.confidence, "exact");
});

test("detects WebP in RIFF", () => {
  const header = bytes(...ascii("RIFF"), 0, 0, 0, 0, ...ascii("WEBP"));
  const result = detectContainer(header);
  assert.equal(result.container, "webp");
  assert.equal(result.confidence, "exact");
});

test("detects Matroska, distinguishing WebM", () => {
  const mkv = bytes(0x1a, 0x45, 0xdf, 0xa3, ...Array(32).fill(0));
  assert.equal(detectContainer(mkv).container, "mkv");
  const webm = bytes(0x1a, 0x45, 0xdf, 0xa3, 0x00, 0x00, 0x00, ...ascii("webm"));
  assert.equal(detectContainer(webm).container, "webm");
});

test("detects PNG and APNG", () => {
  const png = bytes(0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a);
  assert.equal(detectContainer(png).container, "png");
  // Realistic APNG: signature + IHDR chunk + acTL chunk.
  const apng = bytes(
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a,
    0x00, 0x00, 0x00, 0x0d, ...ascii("IHDR"), ...Array(13).fill(0),
    0x00, 0x00, 0x00, 0x08, ...ascii("acTL"),
  );
  assert.equal(detectContainer(apng).container, "apng");
});

test("detects JPEG, GIF, BMP, TIFF, FLAC, MP3 and AAC", () => {
  assert.equal(detectContainer(bytes(0xff, 0xd8, 0xff)).container, "jpeg");
  assert.equal(detectContainer(bytes(...ascii("GIF8"))).container, "gif");
  assert.equal(detectContainer(bytes(...ascii("BM"), 0, 0)).container, "bmp");
  assert.equal(detectContainer(bytes(0x49, 0x49, 0x2a, 0x00)).container, "tiff");
  assert.equal(detectContainer(bytes(...ascii("fLaC"))).container, "flac");
  assert.equal(detectContainer(bytes(...ascii("ID3"))).container, "mp3");
  assert.equal(detectContainer(bytes(0xff, 0xf1, 0x00, 0x00)).container, "aac");
  assert.equal(detectContainer(bytes(0x0b, 0x77, 0x00, 0x00)).container, "ac3");
});

test("detects MPEG-TS by sync bytes", () => {
  const ts = new Uint8Array(188 * 3);
  ts[0] = 0x47;
  ts[188] = 0x47;
  ts[376] = 0x47;
  assert.equal(detectContainer(ts).container, "mpeg-ts");
});

test("detects FLV, CAF, MXF and ASF", () => {
  assert.equal(detectContainer(bytes(...ascii("FLV"))).container, "flv");
  assert.equal(detectContainer(bytes(...ascii("caff"))).container, "caf");
  assert.equal(detectContainer(bytes(0x06, 0x0e, 0x2b, 0x34, 0x00)).container, "mxf");
  assert.equal(
    detectContainer(bytes(0x30, 0x26, 0xb2, 0x75, 0x8e, 0x66, 0xcf, 0x11, 0xa6, 0xd9, 0x00, 0xaa, 0x00, 0x62, 0xce, 0x6c)).container,
    "asf",
  );
});

test("returns unknown for empty and unrecognized input", () => {
  assert.equal(detectContainer(new Uint8Array(0)).container, "unknown");
  assert.equal(detectContainer(bytes(...ascii("nonsense"))).container, "unknown");
});

test("readHeader caps the returned slice", () => {
  const big = new Uint8Array(10_000).fill(7);
  const header = readHeader(big);
  assert.equal(header.length, 4096);
});

test("detectContainerFromFile falls back to the extension hint", () => {
  const file = new File([bytes(1, 2, 3, 4)], "clip.mov", { type: "video/quicktime" });
  const result = detectContainerFromFile(file, new Uint8Array([1, 2, 3, 4]));
  assert.equal(result.container, "mov");
  assert.equal(result.confidence, "inferred");
});
