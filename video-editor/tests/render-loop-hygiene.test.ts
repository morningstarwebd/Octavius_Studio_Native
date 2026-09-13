/**
 * Tests for render-loop hygiene (Chunk 3)
 * Verifies file-level invariants without needing a full WebGL mock.
 * Run with: node --import tsx --test tests/render-loop-hygiene.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";

const WRAPPER_PATH = path.join(__dirname, "../src/features/editor/render/gpu-video-wrapper.tsx");
const content = fs.readFileSync(WRAPPER_PATH, "utf8");

test("paused skip — zero upload/draw when paused, clean, frame unchanged", () => {
  assert.match(content, /_canSkip.*_isPaused.*!uniformsDirtyRef\.current.*_frameUnchanged/s, "missing paused skip guard");
  assert.match(content, /lastVideoTimeRef\.current/, "missing lastVideoTimeRef");
  assert.match(content, /gpu-wrapper-skip-paused/, "missing skip diagnostics emit");
});

test("texSubImage2D after first alloc — not always texImage2D", () => {
  assert.match(content, /texSubImage2D/, "missing texSubImage2D optimization");
  assert.match(content, /texAllocatedRef\.current/, "missing texAllocatedRef");
  assert.match(content, /texAllocatedSizeRef/, "missing texAllocatedSizeRef");
  // Ensure both paths exist: texImage2D for first/size-change, texSubImage2D for reuse
  const texImageCount = (content.match(/texImage2D/g) || []).length;
  const texSubCount = (content.match(/texSubImage2D/g) || []).length;
  assert.ok(texImageCount >= 1, "should have at least one texImage2D");
  assert.ok(texSubCount >= 1, "should have at least one texSubImage2D");
});

test("uniform location cache — init-only", () => {
  assert.match(content, /uniformLocationsRef/, "missing uniformLocationsRef");
  assert.match(content, /gpu-wrapper-uniform-cache-init/, "missing uniform cache init emit");
  assert.match(content, /getCachedUniform/, "missing getCachedUniform helper");
  // Verify that the expensive per-frame getUniformLocation is cached, not direct
  // After Chunk 3, the dirty block should use getCachedUniform, not gl.getUniformLocation
  const dirtyBlock = content.slice(content.indexOf("if (uniformsDirtyRef.current)"));
  assert.ok(!dirtyBlock.includes('gl.getUniformLocation(program, "u_'), "dirty block should not contain direct gl.getUniformLocation for u_*");
  assert.ok(dirtyBlock.includes('getCachedUniform("u_'), "dirty block should use getCachedUniform");
});

test("preserveDrawingBuffer behind flag with fallback", () => {
  assert.match(content, /preserveBufferRef/, "missing preserveBufferRef");
  assert.match(content, /GPU_PRESERVE_BUFFER/, "missing kill-switch flag");
  assert.match(content, /preserveDrawingBuffer:\s*preserveBufferRef\.current/, "getContext should use flag, not hardcoded true");
  // Ensure default is false (test & remove)
  assert.match(content, /return false;.*default false/s, "default should be false");
});

test("adaptive resolution integration still present", () => {
  assert.match(content, /adaptiveControllerRef/, "missing adaptiveControllerRef");
  assert.match(content, /getCappedSize/, "missing getCappedSize call");
  assert.match(content, /adaptive-resolution/, "missing adaptive import");
});

test("export pipeline untouched — adaptive only in preview", async () => {
  const exportFiles = [
    "../src/features/editor/render/export-v2/render-session.tsx",
    "../src/features/editor/render/export/frame-renderer.tsx",
  ];
  for (const rel of exportFiles) {
    const p = path.join(__dirname, rel);
    if (fs.existsSync(p)) {
      const c = fs.readFileSync(p, "utf8");
      assert.ok(!c.includes("adaptive-resolution"), `export file ${rel} should not import adaptive-resolution`);
      assert.ok(!c.includes("getAdaptiveResolutionController"), `export file ${rel} should not use adaptive controller`);
    }
  }
});
