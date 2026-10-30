/**
 * Tests for gpu-pipeline (Chunk 4) — shader split & parity harness
 * Run with: node --import tsx --test tests/gpu-pipeline-parity.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  FAMILY_SHADERS,
  FAMILY_EFFECT_KINDS,
  getFamilyShaderSizes,
  type ShaderFamily,
} from "../src/features/editor/render/gpu-pipeline/shaders";
import {
  familiesForEffects,
  compareRgbaBuffers,
  parityForFamily,
  isPipelineEnabled,
} from "../src/features/editor/render/gpu-pipeline/pipeline";
import fs from "node:fs";
import path from "node:path";
import { FRAGMENT_SHADER } from "../src/features/editor/render/gpu-video-wrapper/mega-shader";

test("flag defaults to off (mega-shader until parity)", () => {
  // In node, localStorage is absent → default false
  assert.equal(isPipelineEnabled(), false);
});

test("per-family shaders are small vs mega-shader", () => {
  // The mega-shader is assembled from the `mega-shader/` modules at import
  // time, so the real length is the runtime string — not a regex over one
  // source file (the old single-file layout).
  const megaChars = FRAGMENT_SHADER.length;
  assert.ok(megaChars > 5000, `mega-shader looks short: ${megaChars} chars`);
  const sizes = getFamilyShaderSizes();
  for (const [family, chars] of Object.entries(sizes) as Array<[ShaderFamily, number]>) {
    assert.ok(chars < megaChars, `${family} shader (${chars}) should be smaller than mega (${megaChars})`);
    assert.ok(chars < 5000, `${family} shader should be <5k chars, got ${chars}`);
  }
  // Sum of all families should still be less than mega (or at least not 2x mega)
  const total = Object.values(sizes).reduce((a, b) => a + b, 0);
  assert.ok(total < megaChars * 1.2, `total family shaders (${total}) should be ~comparable to mega (${megaChars})`);
});

test("familiesForEffects maps kinds to families correctly", () => {
  assert.deepEqual(familiesForEffects([{ kind: "brightness", enabled: true }]), ["basic"]);
  assert.deepEqual(familiesForEffects([{ kind: "gaussian-blur", enabled: true }]), ["blur"]);
  assert.deepEqual(
    familiesForEffects([
      { kind: "brightness", enabled: true },
      { kind: "gaussian-blur", enabled: true },
    ]).sort(),
    ["basic", "blur"].sort(),
  );
  // Disabled effects don't count
  assert.deepEqual(familiesForEffects([{ kind: "brightness", enabled: false }]), []);
  // Unknown kind → no family
  assert.deepEqual(familiesForEffects([{ kind: "unknown-effect", enabled: true }]), []);
});

test("compareRgbaBuffers — identical buffers pass ≤1 LSB", () => {
  const a = new Uint8Array([10, 20, 30, 255, 0, 0, 0, 255]);
  const b = new Uint8Array([10, 20, 30, 255, 0, 0, 0, 255]);
  const r = compareRgbaBuffers(a, b);
  assert.equal(r.maxDelta, 0);
  assert.equal(r.passed, true);
  assert.equal(r.psnr, Infinity);
});

test("compareRgbaBuffers — 1 LSB difference still passes", () => {
  const a = new Uint8Array([10, 20, 30, 255]);
  const b = new Uint8Array([11, 20, 30, 255]); // 1 LSB on R
  const r = compareRgbaBuffers(a, b);
  assert.equal(r.maxDelta, 1);
  assert.equal(r.passed, true);
});

test("compareRgbaBuffers — 2 LSB fails", () => {
  const a = new Uint8Array([10, 20, 30, 255]);
  const b = new Uint8Array([12, 20, 30, 255]); // 2 LSB
  const r = compareRgbaBuffers(a, b);
  assert.equal(r.maxDelta, 2);
  assert.equal(r.passed, false);
});

test("compareRgbaBuffers — PSNR calculation", () => {
  const a = new Uint8Array([0, 0, 0, 255]);
  const b = new Uint8Array([10, 10, 10, 255]);
  const r = compareRgbaBuffers(a, b);
  assert.ok(r.psnr < 50 && r.psnr > 20, `PSNR ${r.psnr} should be in range for moderate error`);
});

test("parityForFamily — basic family golden fixture (brightness/contrast)", () => {
  // Simulate a 2x2 image with known pixels, apply basic math in JS vs "pipeline" (same math)
  // For now, both produce same output (placeholder for real WebGL parity)
  const mega = new Uint8Array([
    100, 100, 100, 255,
    50, 50, 50, 255,
    200, 200, 200, 255,
    0, 0, 0, 255,
  ]);
  const pipeline = new Uint8Array(mega); // identical → should pass
  const r = parityForFamily("basic", mega, pipeline);
  assert.equal(r.family, "basic");
  assert.equal(r.passed, true);
  assert.equal(r.maxDelta, 0);
});

test("all families have at least one effect kind", () => {
  for (const [family, kinds] of Object.entries(FAMILY_EFFECT_KINDS) as Array<[ShaderFamily, string[]]>) {
    assert.ok(kinds.length > 0, `${family} should have at least one kind`);
  }
});

test("wrapper still contains mega-shader for fallback (until parity)", () => {
  const wrapperPath = path.join(__dirname, "../src/features/editor/render/gpu-video-wrapper.tsx");
  const wrapper = fs.readFileSync(wrapperPath, "utf8");
  assert.ok(wrapper.includes("FRAGMENT_SHADER"), "wrapper should still contain mega-shader for fallback");
  assert.ok(wrapper.includes("FAMILY_SHADERS") || wrapper.includes("mega-shader") || wrapper.includes("FRAGMENT_SHADER"), "wrapper should reference fallback");
});

test("pipeline shaders are valid GLSL (have main, precision, gl_FragColor)", () => {
  for (const [family, src] of Object.entries(FAMILY_SHADERS) as Array<[ShaderFamily, string]>) {
    assert.ok(src.includes("void main()"), `${family} missing main()`);
    assert.ok(src.includes("gl_FragColor"), `${family} missing gl_FragColor`);
    assert.ok(src.includes("precision"), `${family} missing precision`);
  }
});
