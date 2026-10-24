/**
 * perf-taps.test.ts — Fix 6 (measurement only)
 *
 * The playback-lag report names no phase, so Fix 6 adds taps rather than
 * optimisations. These tests pin the properties that make the taps usable and
 * safe, and — importantly — that they cannot change frame behaviour:
 *
 *   1. every phase the render path taps is registered and returns a sampler
 *   2. at the default verbosity the taps are free no-ops, so enabling the
 *      instrumentation cannot itself change the timings it measures
 *   3. at FULL verbosity each tap contributes its own sample, per phase
 *   4. the taps the Fix 5 chain needs are declared where Fix 6 will read them
 *   5. the two new TS taps are actually wired at their sites (upload, chain)
 *      and the effect-chain tap wraps the pass loop rather than sitting inside
 *      it, so a 3-pass chain yields one sample, not three
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

import { phaseTimer } from "../src/features/editor/render/phase-timer";
import { setDiagLevel, DiagLevel } from "../src/features/editor/render/diagnostics";

const here = dirname(fileURLToPath(import.meta.url));
const read = (rel: string) => readFileSync(join(here, "..", rel), "utf8");

// ─── 1. the sampler contract ────────────────────────────────────────────────

test("every tapped phase returns a sampler", () => {
  const phases = [
    "cacheLookup",
    "playheadDispatch",
    "boundaryCheck",
    "videoSeek",
    "frameUpload",
    "effectChain",
    "present",
    "projectClone",
  ] as const;

  for (const p of phases) {
    const end = phaseTimer.start(p);
    assert.equal(typeof end, "function", `${p} returns a sampler`);
    const ms = end();
    assert.equal(typeof ms, "number", `${p} sampler returns a duration`);
    assert.ok(Number.isFinite(ms), `${p} duration is finite`);
    assert.ok(ms >= 0, `${p} duration is non-negative`);
  }
});

// ─── 2. the default verbosity must not perturb what it measures ─────────────

test("at the default verbosity the taps are no-ops", () => {
  setDiagLevel(DiagLevel.BASIC);

  const before = phaseTimer.getSnapshotData();
  const summaries = "phases" in before ? (before as any).phases : before;

  // Burn a few thousand samples across every phase. If the taps were live at
  // BASIC they would record and the snapshot would move — which would mean the
  // instrumentation changes the thing it measures.
  for (let i = 0; i < 500; i++) {
    for (const p of ["frameUpload", "effectChain", "present", "projectClone"] as const) {
      phaseTimer.start(p)();
    }
  }

  const after = phaseTimer.getSnapshotData();
  const afterSummaries = "phases" in after ? (after as any).phases : after;

  for (const p of ["frameUpload", "effectChain", "present", "projectClone"]) {
    const b = (summaries as any)?.[p];
    const a = (afterSummaries as any)?.[p];
    assert.deepEqual(
      a ?? null,
      b ?? null,
      `${p} produced no sample at BASIC — the tap is a no-op`,
    );
  }
});

// ─── 3. at FULL each tap contributes its own sample ─────────────────────────

test("at FULL verbosity each tap records its own phase", () => {
  setDiagLevel(DiagLevel.FULL);

  phaseTimer.start("frameUpload")();
  phaseTimer.start("effectChain")();
  phaseTimer.start("present")();
  phaseTimer.start("projectClone")();

  const raw = phaseTimer.getSnapshotData();
  const phases = "phases" in raw ? (raw as any).phases : raw;

  for (const p of ["frameUpload", "effectChain", "present", "projectClone"]) {
    assert.ok(
      phases?.[p],
      `${p} appears in the snapshot once its level is FULL`,
    );
  }

  // Restore, so a later file in the same run is not affected.
  setDiagLevel(DiagLevel.BASIC);
});

// ─── 4. the taps are wired at their real sites ──────────────────────────────

test("the frame-upload and effect-chain taps wrap the work they measure", () => {
  const src = read("src/features/editor/render/gpu-video-wrapper.tsx");

  // frameUpload must bracket the texture upload, not sit near it.
  const upload = src.indexOf("phaseTimer.start(\"frameUpload\")");
  const texImage = src.indexOf("gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, video)");
  const texSub = src.indexOf("gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, video)");
  const uploadEnd = src.indexOf("_endUpload();");

  assert.ok(upload >= 0, "frameUpload tap exists");
  assert.ok(texImage > upload, "the first-alloc upload happens after the tap starts");
  assert.ok(texSub > upload, "the steady-state upload happens after the tap starts");
  assert.ok(
    uploadEnd > texImage && uploadEnd > texSub,
    "the tap closes after both upload paths",
  );
});

test("the effect-chain tap brackets the whole pass loop, not each pass", () => {
  const src = read("src/features/editor/render/gpu-video-wrapper.tsx");

  const start = src.indexOf("phaseTimer.start(\"effectChain\")");
  const end = src.indexOf("_endEffectChain();");
  const loop = src.indexOf("for (let i = 0; i < passCount; i++)");

  assert.ok(start >= 0, "effectChain tap exists");
  assert.ok(end >= 0, "the effectChain tap closes");
  assert.ok(loop > start, "the pass loop is inside the tap");
  assert.ok(end > loop, "the tap closes after the loop");

  // The distinction matters: a tap inside the loop would report per-pass cost
  // and a 3-pass chain would look like three cheap frames instead of one
  // expensive one — the exact attribution Fix 6 exists to make.
  const between = src.slice(start, end);
  assert.equal(
    (between.match(/phaseTimer\.start\("effectChain"\)/g) ?? []).length,
    1,
    "the tap is entered exactly once per frame",
  );
});

test("the effect-chain tap does not change what the chain renders", () => {
  const src = read("src/features/editor/render/gpu-video-wrapper.tsx");
  const start = src.indexOf("phaseTimer.start(\"effectChain\")");
  const end = src.indexOf("_endEffectChain();");
  const body = src.slice(start, end);

  // A tap that mutates draw state would be a measurement that alters the
  // result. Only the two tap statements are allowed to be new.
  assert.ok(
    body.includes("uploadEffectPassUniforms("),
    "the per-pass uniform upload still runs inside the tap",
  );
  assert.ok(
    body.includes("gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4)"),
    "the draw still runs inside the tap",
  );
  assert.ok(
    body.includes("srcForPass = dst as WebGLTexture"),
    "the ping-pong hand-off still runs inside the tap",
  );
  assert.ok(
    !/phaseTimer[\s\S]{0,40}gl\.(clear|draw|bind|uniform)/.test(
      body.replace(/const _endEffectChain = phaseTimer\.start\("effectChain"\);/, ""),
    ),
    "no tap statement is interleaved with GL state changes",
  );
});

// ─── 5. the native tap exists and is registered ─────────────────────────────

test("the native shell exposes a perf snapshot command backing the same matrix", () => {
  const libSrc = readFileSync(
    join(here, "..", "..", "desktop", "src-tauri", "src", "lib.rs"),
    "utf8",
  );
  const cmdSrc = readFileSync(
    join(here, "..", "..", "desktop", "src-tauri", "src", "commands", "system.rs"),
    "utf8",
  );
  const previewSrc = readFileSync(
    join(here, "..", "..", "desktop", "src-tauri", "src", "preview_loop", "warmer_and_rebuilder.rs"),
    "utf8",
  );
  const appSrc = readFileSync(
    join(here, "..", "..", "desktop", "src-tauri", "src", "app.rs"),
    "utf8",
  );
  const src = libSrc + "\n" + appSrc + "\n" + cmdSrc + "\n" + previewSrc;

  assert.ok(
    src.includes("fn octavius_perf_snapshot("),
    "the perf snapshot command is defined",
  );
  assert.ok(
    /generate_handler!\[[\s\S]*octavius_perf_snapshot/.test(src),
    "the perf snapshot command is registered in the handler list",
  );
  assert.ok(
    src.includes("\"render-loop.project-clone\""),
    "the project-clone phase is tapped where the clone happens",
  );

  // Measurement only: the tap must not sit between the clone and its use in a
  // way that could change what is cloned or when.
  //
  // The render loop's freshness probe deliberately does NOT clone the project
  // (see `current_preview_key`); the only per-snapshot clone is in
  // `ensure_snapshot`, so that is the site this phase must measure.
  const clone = src.indexOf("Arc::new(s.project.clone())");
  const tap = src.indexOf('trace_perf(state, "render-loop.project-clone"');
  assert.ok(clone >= 0, "the snapshot build still clones the project");
  assert.ok(tap > clone, "the tap runs after the clone it measures");
  assert.ok(
    src.indexOf("build_snapshot(", tap) > tap,
    "the tap runs before the clone is handed to the snapshot build",
  );
});
