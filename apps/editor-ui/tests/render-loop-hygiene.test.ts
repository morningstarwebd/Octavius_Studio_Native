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
const SHADER_DIR = path.join(__dirname, "../src/features/editor/render/gpu-video-wrapper/mega-shader");
// The mega-shader is assembled from `mega-shader/` at import time, so the
// source scan has to read every module, not the re-export barrel.
const SHADER_SOURCE = fs
  .readdirSync(SHADER_DIR)
  .filter((file) => file.endsWith(".ts"))
  .map((file) => fs.readFileSync(path.join(SHADER_DIR, file), "utf8"))
  .join("\n");
const content = fs.readFileSync(WRAPPER_PATH, "utf8") + "\n" + SHADER_SOURCE;

test("paused skip — zero upload/draw when paused, clean, frame unchanged", () => {
  assert.match(content, /_canSkip[\s\S]*_isPaused[\s\S]*!uniformsDirtyRef\.current[\s\S]*_frameUnchanged/, "missing paused skip guard");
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
  // Per-kind programs each own their own uniform-location cache (`locCache` on
  // the cached program entry), so there is no longer a single module-level
  // `uniformLocationsRef` map. The invariant is unchanged: uniform lookups are
  // cached per program, never re-queried on the per-frame path.
  assert.match(content, /programCacheRef/, "missing per-kind program cache");
  assert.match(content, /locCache/, "missing per-program uniform location cache");
  assert.match(content, /gpu-wrapper-uniform-cache-init/, "missing uniform cache init emit");
  assert.match(content, /getCachedUniform/, "missing getCachedUniform helper");
  // Verify that the expensive per-frame getUniformLocation is cached, not direct.
  // NOTE (fix 5): the single `if (uniformsDirtyRef.current) { ...upload... }` block
  // was replaced by the multi-pass chain, so this anchors on the render loop's
  // uniform-upload path instead. The invariant is unchanged: no direct
  // gl.getUniformLocation for u_* on the per-frame path.
  const renderLoop = content.slice(content.indexOf("const uniforms = uniformsRef.current"));
  assert.ok(
    !renderLoop.includes('gl.getUniformLocation(program, "u_'),
    "per-frame path should not contain direct gl.getUniformLocation for u_*",
  );
  assert.ok(renderLoop.includes('getCachedUniform("u_'), "per-frame path should use getCachedUniform");
});

test("multi-pass effect chain — one pass per instance, in stack order", () => {
  // Fix 5: a single pass can only bind one value per uniform, so it can only
  // represent one instance per effect kind. The chain must therefore iterate
  // the per-instance pass list rather than reading shared per-kind scalars.
  assert.match(content, /getEffectPasses/, "missing per-instance pass list builder");
  assert.match(content, /uniform float u_passKind/, "shader must select its arm per pass");
  assert.match(content, /uploadEffectPassUniforms/, "missing per-pass uniform upload");
  assert.match(content, /for \(let i = 0; i < passCount; i\+\+\)/, "missing per-instance pass loop");

  // Each pass must bind its own input texture and target, i.e. ping-pong.
  assert.match(content, /srcForPass = dst as WebGLTexture/, "passes must chain outputs");
  assert.match(content, /getChainTargets/, "missing reusable ping-pong targets");

  // The old collapse: `r.effectCount = 1` was written per kind, so only the last
  // same-kind instance survived. It must not come back.
  assert.ok(
    !/r\.effectCount = 1;/.test(content),
    "per-kind effectCount assignment would reintroduce same-kind instance collapse",
  );
});

test("preserveDrawingBuffer behind flag with fallback", () => {
  assert.match(content, /preserveBufferRef/, "missing preserveBufferRef");
  assert.match(content, /GPU_PRESERVE_BUFFER/, "missing kill-switch flag");
  assert.match(content, /preserveDrawingBuffer:\s*preserveBufferRef\.current/, "getContext should use flag, not hardcoded true");
  // Ensure default is false (test & remove)
  assert.match(content, /return false;[\s\S]*default false/, "default should be false");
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
