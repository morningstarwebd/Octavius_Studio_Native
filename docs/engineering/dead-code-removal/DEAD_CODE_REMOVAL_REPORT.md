# Dead Code Removal — TypeScript Effects & Transitions (2026-11-09)

**Branch:** `dead-code-removal-of-the-webeditor` (forked from `chore/octavius-oversized-file-modularization`)
**Date:** 2026-11-09
**Scope:** Editor UI (`apps/editor-ui`) and `verify/` — TypeScript logic for **effects and transitions** that was not in use in the (native) product. Explicitly requested by the user: "remove all the unnecessary or the dead codes that is not in use … so that we don't break anything", after the earlier read-only audit that concluded the same.

> This document is the single source of truth for what was removed, why, what was kept, how it was verified, and what must be maintained. Read this before touching anything effect/transition/render related in the editor.

---

## 1. Background — product reality (verified, not assumed)

Octavius Studio ships **one codebase** with a platform switch (`isNativeShell()` in `bridge/native-event-bridge.ts`, i.e. "inside Tauri"):

| Build | Devs | `isNativeShell()` | Effects/Transitions pixels |
|---|---|---|---|
| Native developer build | `tauri dev` (devUrl `http://localhost:3000`) | `true` | **Rust** — `octavius-playback` → `ner-evaluation`/`ner-renderer`/`ner-gpu` (WGSL via wgpu, CPU donor-faithful fallback) |
| Native production build | `tauri build` (static `out/`) | `true` | **Rust** — identical runtime path |
| Webapp (`dev:web`, browser) | not supported, not going to be supported | `false` | No working monitor anymore (browser fallback removed) |

Confirmed facts (static inspection + greps, all reproducible):

- `scene.tsx` mounts `NativePreviewSurface` as the Program Monitor's **only** pixel surface; the comment in `scene.tsx` reads "the Program Monitor's only pixel surface is `NativePreviewSurface … No Remotion player is mounted."
- `startNativePreviewAlwaysOn()` (called from `editor.tsx`) enables the native render worker in the shell and keeps re-asserting it.
- Frames come from the Rust worker (`apps/desktop/src-tauri/src/preview_loop/render.rs`) → `octavius_playback::scene::PreviewRenderContext` → shared `ner-*` crates (same code as export).
- Transitions are fail-closed: `validate_transition_supported()` refuses parity-**unverified** kinds at export time rather than degrade to cross-dissolve.
- WebGL appears in the native build **only** as a dumb texture blit (`native-preview-shared.ts` uploads Rust-rendered RGBA via `texImage2D`). It never evaluates effects, transitions or grading.
- Export (`startExport` → `createExportSnapshot()` → Tauri IPC) runs the Rust exporter on the same `ner-*` crates.

---

## 2. What was removed

**253 files changed (excluding docs/tools/.gitignore): 229 deleted, 24 modified, 1 added** — ~**50,149 lines removed**, 65 added. **31 test files deleted.**

### 2.1 Dead WebGL/GLSL rendering path (never mounted anywhere in the tree)

| Removed | Notes |
|---|---|
| `render/gpu-video-wrapper.tsx` + `gpu-video-wrapper/` (mega-shader GLSL etc.) | "GpuVideoWrapper" had no importers; only tests |
| `render/gpu-pipeline/`, `render/backends/webgl.ts`, `render/gpu-renderer.tsx` | Shader compilation pipeline; no importers |
| `render/transition-engine.ts`, `render/transition-executor.ts` | WebGL TransitionEngine; no live importers |
| `render/transition-shaders.ts` + `render/transition-shaders/` (GLSL families) | Registry for the WebGL engine; only consumer was dead |
| `render/transition-debug/`, `render/webgl-tracker.ts`, `render/phase-timer.ts`, `render/media-monitor.ts` | Instrumentation for the dead path |
| `render/color-grading-engine.ts`, `render/color-grading-pipeline.ts`, `render/grading/` | Initialised at boot but **nothing consumed its output** (vestigial) |
| `render/effect-executor/`, `render/local-render.ts`, `render/render-graph.ts`, `render/render-orchestrator.ts`, `render/render-test.ts`, `render/render-types.ts`, `render/index.ts` | Unreachable via the unused `render/index.ts` barrel |
| `render/frame-cache.ts`, `render/media-source.ts`, `render/render.worker.ts`, `render/debug-panel.tsx` | Old browser render plumbing |
| `render/render-queue.ts`, `render/queue-monitor.ts`, `panels/render-queue-panel.tsx`, `debug/render-debug-overlay.tsx` | Unmounted debug/queue UI |
| `render/preview-cache/{manager,opfs-storage,idb,preview-tiers}.ts`, `render/proxy-generator/`, `hooks/use-proxy-generator.ts`, `engine/preview-cache-middleware.ts` | Dead preview-cache OPFS pipeline (see §5 for what was kept) |

### 2.2 Remotion player skeleton (nothing mounted it)

`player/items/*` (except `audio-bars/`), `player/items/screen-recording-*` (see §6 restore note), `player/base-sequence.tsx`, `player/sequence-item.tsx`, `player/transitions/` (TransitionSeries + presentations + timings), `player/webgl-transition/` + `webgl-transition-compositor.tsx`, `player/get-clip-source.ts`, `player/use-media-pacing.ts`, `player/merge-boundaries.ts`, `player/handoff-telemetry*.ts(x)`, `player/motion-text.tsx`.

### 2.3 Unreferenced engine mirrors (TS reimplementations of native logic)

`engine/transition-instance.ts`, `engine/transition-context.ts`, `engine/presentation-clip.ts`, `engine/render-graph-ir.ts`, `engine/tests/source-time-handoff.test.ts`, `player/clip-transition-visibility.ts`, `player/filter-active-clips.ts`, `player/effect-param-override-context.tsx`.

### 2.4 `render/shared/` — 30 of 74 files deleted (zero references in src, tests or scripts)

**Kept (44 files, all live via export parity/tests/scripts):**
`canonical/*` (TS↔Rust canonical contract, pinned by `tests/canonical-schema` + `tests/caption-template-suite`), `compile-scene/*`, `evaluated-scene`, `evaluate-dynamic`, `evaluation-cache`, `evaluation-input`, `preview-evaluation*` (8 files), `caption-word-evaluator/*`, `caption-layout`, `caption-box-style`, `caption-details-validator`, `caption-feature-registry`, `golden-harness` (test scripts), `export-tracer` (used by `export/snapshot.ts`), `protocol.ts` (used by `hooks/use-native-runtime.ts`), `snapshot-validator/*` (export gate), `screen-recording-evaluation.ts` (used by `recordly/appearance-section.tsx`), `renderers/canvas-renderer.ts`, `renderer-interface.ts`, `render-instruction.ts`, `render-instruction-builder.ts`, `revision-token.ts`, `scene-ir.ts`, `clip-box.ts`, `compile-cache.ts`, `debug-config.ts`.

**Deleted:** `webgl-renderer.ts`, `scene-graph.ts`, `compositor.ts` + `compositors/`, `features/*-feature.ts` (5), `frame-evaluator.ts`, `reproducer-capture.ts`, `resource-manager.ts`, `validate-scene.ts`, `render-context.ts`, `encoder-interface.ts`, `evaluation-context.ts`, `evaluation-trace.ts`, `feature-registry.ts`, `capability-registry.ts`, `capability-report.ts`, `asset-provider.ts`, `compile-audio.ts`, `presentation-cache.ts`, `parity-dashboard.ts`, `parity-validation.ts`, `pipeline-instrumentor.ts`, `render-statistics.ts`, `renderer-backend.ts`, `renderer-contract.ts`, `__tests__/parity.test.ts`.

### 2.5 Transitions directory slims

Deleted: `transitions/pipeline.ts`, `transitions/renderers/`, `transitions/index.ts`, `transitions/diagnostics.ts`, `transitions/uniform-names.ts`, `transitions/__tests__/{combination,family-parity}.test.ts`.
Kept (live): `transitions/easing.ts`, `transitions/params.ts`, `transitions/family-map.ts` (slimmed), `transitions/parity-verified.ts` (slimmed), `transitions/uniform-defaults.ts` (new).

### 2.6 verify/ harness (WebGL preview oracle) — stale and broken

Deleted: `verify/engine-harness.ts`, `harness.html`, `capture-preview.mjs`, `diff.mjs`, `generate-manifest.mjs`, `promote.mjs`, `parity/capture-scene.mjs`, `parity/scene-harness.ts`, `parity/scene-project.json`, `parity/scene-cases.json`, `parity/probe-web.ts`, `parity/replay-web.ts`, `parity/probe-diff.mjs`, `parity/scene-diff.mjs`.
**Kept:** `verify/bridge-wiring-gate.mjs` + `.test.mjs` + `bridge-wiring-allowlist.json` (used by CI `bridge-wiring-gate.yml`), `capture-native.ps1`, `parity-report.json`, `parity-verified.json`, `kind-manifest.json`, `N*.md`, all `.png`, `PARITY_REPORT.md` (historical evidence), `upload-store-facade-gate.mjs`.

### 2.7 Tests deleted (31)

Source-side: `transitions/__tests__/combination.test.ts`, `transitions/__tests__/family-parity.test.ts`, `render/shared/__tests__/parity.test.ts`, `engine/tests/source-time-handoff.test.ts`, `render/render-test.ts`.
Runner-side: `tests/{adaptive-resolution, background-scheduler, cold-start-torture, color-grading-engine-deprecation-contract, effect-chain-flip-parity, effect-multipass-chain, filter-active-clips, gpu-demand, gpu-matte-mask-uniforms, gpu-pipeline-parity, hsl-feather-contract, mask-layer-spec, mask-matte-provider, native-src-and-executed-pass-parity, perf-taps, render-loop-hygiene}.test.ts`, `tests/transitions/golden/{clip-transition-visibility, presentation-clip, render-graph-ir, transition-context, transition-instance}.test.ts`, `tests/parity/{browser,fixtures,matte-mask-parity,png,reference}.ts`.

Mixed tests **slimmed, not deleted**: `tests/transitions/golden/transition-overlap.golden.test.ts` (keeps the live `computeTransitionOverlap` contract), `tests/compare-view-contract.test.ts` (the deleted browser render-path sub-test removed; the live compare-view contract kept), `tests/effect-nested-lumetri-path.test.ts` (native + engine contract kept; the two deleted-render-path merge sub-tests removed), `tests/caption-word-evaluator.test.ts` (shim assertions removed), `tests/mask-matte-runtime.test.ts` (matte-time contract kept; browser matte-fold cases removed).

---

## 3. What was kept — and the contract that keeps it alive

These are **used at export time** (the Rust exporter consumes them):

- `render/export/snapshot.ts` — builds the export snapshot (family + shader kind + fully resolved `resolvedControls` per transition).
- `transitions/params.ts` — `encodeTransitionParams`, `resolveUniformBag`, `defaultTransitionParams`.
- `transitions/family-map.ts` — `FAMILY_OF_KIND` + `getFamily` (used by the snapshot).
- `transitions/uniform-defaults.ts` — **NEW.** `TRANSITION_DEFAULT_UNIFORMS` (69 kinds), extracted **verbatim** from the deleted WebGL shader registry (`TRANSITION_SHADERS[kind].defaultUniforms`). The native engine owns its own Rust defaults; this map exists **only** so the snapshot can emit fully-resolved `resolvedControls`. Do not hand-edit; regenerate from the donor registry or the Rust defaults if they ever change in lockstep.
- `transitions/parity-verified.ts` — the selectability gate for transition UI. **Now static** (its generator `verify/promote.mjs` is deleted). Change only through a native export-parity decision.
- `render/shared/snapshot-validator*` — the export gate; the whole export path depends on it.
- `render/preview-cache/{hash,invalidate-rules,types}.ts` — pure hash/invalidation logic covered by `tests/keyframe-cache-invalidation.test.ts` (was the reason for the restore, see §6).
- `player/items/audio-bars/`, `player/items/screen-recording-preview-focus.tsx`, `player/lib/`, `player/styles/` — live imports (audio meters, monitor surface, captions).
- `render/shared/` canonical evaluation spine (used by export parity tests + `tests/snapshot-validator.test.ts`).
- `data/video-effects/*`, `data/audio-effects/*`, `data/video-transitions/*`, `data/adopted-transitions/*` — UI catalogues / `[Rust]` badges. **The UI was not changed.**

---

## 4. Verification (all on the final state)

| Check | Result |
|---|---|
| `npx tsc --noEmit` (`pnpm typecheck`) | **exit 0** |
| `node --import tsx --test tests/*.test.ts` (`pnpm test`) | **3709 pass / 6 fail / 3728 tests / 110 suites** |
| `verify/bridge-wiring-gate.test.mjs` (CI negative tests) | **30/30 pass** |
| `verify/bridge-wiring-gate.mjs` | **56 problems — identical to base commit**, 0 introduced |
| `pnpm build` (connector tsc + `next build`, Next 16.2.9 webpack) | **exit 0** — compiled in 49s, TS in 93s, 14/14 static pages generated |
| Referenced-module sweeps (node-based, repo-wide) | no code references to deleted modules |

**The 6 failing tests are the pre-existing baseline failures, untouched by this work:**
`tests/audio-presets.test.ts` (1), `tests/audio-visualization-contract.test.ts` (4), `tests/frontend-conventions.test.ts` (1 — Tailwind `transition-all` in history dialogs). Baseline before this branch: **3844 pass / 6 fail**. The delta (-135 passing tests) is fully accounted for by the 31 deleted test files + slimmed mixed tests.

**Not run:** `tauri build` (heavy). **Nothing has been committed** — the branch contains this work plus pre-existing uncommitted files (`.gitignore`, `tools/*.py`, `docs/splitFiles.md`, and `docs/*.md` + `apps/desktop/MANUAL_TEST_CHECKLIST.md` which are being edited by **another concurrent agent — not this one**). Do not commit blindly; split the tree first.

---

## 5. Maintenance rules for what remains

1. **`transitions/uniform-defaults.ts` is the export/Rust contract for default uniforms.** If the native engine ever changes default uniform values, update both sides in lockstep (Rust `transition_eval` + this file) or the export snapshot's `resolvedControls` will diverge silently.
2. **`transitions/parity-verified.ts` is now static.** It gates transition selectability in the UI and the export parity gate in Rust (`VERIFIED_TRANSITION_KINDS`/`validate_transition_supported`). Changing it requires a native export parity decision, not a hand edit.
3. **`render/shared/snapshot-validator` is the export gate.** It is pinned to the Rust validator (`native-export-runtime/crates/snapshot/src/validate.rs`) by tests; keep tests and validator in lockstep.
4. **The TS evaluation mirror is intentionally retained** (`render/shared/compile-scene`, `preview-evaluation*`, `evaluate-dynamic`, …) because `tests/snapshot-validator.test.ts` and others prove TS↔Rust semantics. It is **not** in the runtime path of the app. Deleting it means deleting the parity evidence suite — a separate, explicit decision.
5. **UI files were not changed** (effect/transition panels, catalogues, `[Rust]` badges).
6. **Line-ending / encoding hygiene:** repo files are UTF-8 LF. PowerShell `Set-Content -Encoding utf8` (PS 5.1) adds a BOM and CP1252-decodes UTF-8 — corrupts non-ASCII comments. Use .NET `ReadAllText`/`WriteAllText` with `UTF8Encoding($false)`.

---

## 6. Known limitations, restores, mistakes and post-fix notes (honest history)

- **Build fix (2026-11-09, after the report was first written):** the production build caught a pre-existing splitter bug — in **9** `part_01.tsx` files the `"use client"` directive was left **after** the imports (two files also had a stray U+FEFF zero-width space glued to the directive line). Fixed by moving the directive to line 1 in all 9 (no logic changed). Full-tree re-scan afterwards: zero misplaced directives. `pnpm build` then succeeded (see §4). Root cause: the `oversized-file-modularization` split left the directive below the imports; not caused by this branch's dead-code removal.
- **Two modules were initially mis-deleted and restored** (caught by typecheck): `player/items/screen-recording-preview-focus.tsx` (imported by live `scene.tsx`) and `render/preview-cache/{hash,invalidate-rules,types}.ts` (imported by `tests/keyframe-cache-invalidation.test.ts`). Both restored byte-identical from git; final typecheck + suite are clean.
- **Two other agents/processes** are (or have been) editing this tree concurrently: the `docs/*.md` set (including a 2026-11-09 "audio engine re-audit" addendum in `NATIVE_PARITY_MEMORY.md`) and `apps/desktop/MANUAL_TEST_CHECKLIST.md`. They are **not** part of this change; do not sweep them into this branch.
- **The `isNativeShell() === false` web branches** (dispatch facade, native-event-bridge no-ops) remain — stripping the web fallback is a larger, separate decision; the webapp is already non-functional as a monitor and is not supported.
- **No runtime execution** of the native app was performed (tests + typecheck + analysis only).
- **Nothing committed.** The branch is dirty (contains other agents' uncommitted work).
- `docs/` still contains historical references to the removed WebGL path — left intact as history.

---

## 7. Rollback

Everything is on branch `dead-code-removal-of-the-webeditor` from `chore/octavius-oversized-file-modularization` (`7cc1752c`). To revert: delete the files (they are deleted in git), or reset. Mixed test files restored by `git checkout -- <file>` then re-edited (see §2.7). `player/items/screen-recording-preview-focus.tsx` and `render/preview-cache/{hash,invalidate-rules,types}.ts` were restored with `git checkout --`.

---

## 8. Verification matrix (one line)

`Runtime path (Rust) unchanged` · `Export snapshot output unchanged` · `UI unchanged` · `Typecheck clean` · `Test suite: same 6 pre-existing failures` · `Wiring gate: identical to base` · `WebGL/CSS-effect dead path removed` · `TS export metadata preserved and rewired` · `31 test files removed (validated by green suite)`.

## 9. Appendix — deleted-file inventory

See `git status --short` on the branch for the authoritative list. `git diff --stat -- . ':!docs' ':!tools' ':!.gitignore'` → **253 files changed, 65 insertions(+), 50,149 deletions(-)**.
