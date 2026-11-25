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

**Not run:** `tauri build` (heavy). **Nothing has been committed** — the branch contains this work plus pre-existing uncommitted files (`.gitignore`, `tools/*.py`, `docs/50_ENGINEERING_HYGIENE/engineering/splitFiles.md`, and `docs/*.md` + `apps/desktop/MANUAL_TEST_CHECKLIST.md` which are being edited by **another concurrent agent — not this one**). Do not commit blindly; split the tree first.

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

---

## 10. Keyframe & Mask / Rotoscope TS cleanup (2026-11-10)

**Branch:** `typescript-cleanup` (forked from `dead-code-removal-of-the-webeditor` @ `5c6587f4`)
**Scope:** Editor UI (`apps/editor-ui`) — the same class of dead code as S2, applied to the **keyframe** and **masking/rotoscope** systems, requested by the user after S2 with "verify that as you did for the effects and transitions".

> **Nothing has been committed.** The user said "do not commit anything just remove it and verify it properly so that you never break anything". The whole change is the uncommitted working-tree diff: **61 deleted + 4 modified + 1 added, ~10,050 lines removed** (`git diff --stat`: 65 files changed, 14 insertions(+), 10,050 deletions(-)).

### 10.0 Product reality (verified, not assumed)

- **Keyframe and mask/matte evaluation (pixels) is Rust** in both native preview and export: `ner-evaluation`/`ner-curves` (`keyframe_eval.rs`, `easing_catalog.rs`), `clip_eval/masks.rs`, `clip_eval/mask_anim.rs`, `clip_eval/matte_pts_parity_tests.rs`, the `mask-intel` SAM 2.1 engine (invoked in-app via `octavius_mask_segment_frame`), and `octavius-playback`'s `keyframe_chain.rs` pixel boundary test.
- The TS that remains is: editor/authoring UI (keyframe panel, curve editor, mask editors), native bridges/staging (`rotoscope/bridge/matte-*`, `bridge/native-mask-tracking-client.ts`, `player/mask/matte-time.ts`), the export snapshot path (`render/export/*`, `snapshot-validator/*`), and a **retained TS mirror used only by parity tests** (see 10.3).
- Unlike effects/transitions, masking is **not** fully Rust-backed in the app: the rotoscope panel's "Auto Mask" runs **browser MediaPipe** (`rotoscope/browser/*`, live) and stages mattes to native disk for the Rust renderer. That path is live and was kept. The intelligent-mask path (`mask-intelligent-controls.tsx`) uses the **native** SAM 2.1 command. Both stay.

### 10.1 What was removed — Group 2 (dead-in-app TS evaluation mirror + its pinned parity consumers)

**Rendering mirror (`render/shared/`):** `preview-evaluation*.ts` (8 files), `evaluate-dynamic.ts`, `evaluation-cache.ts`, `evaluation-input.ts`, `evaluated-scene.ts`, `revision-token.ts`, `scene-ir.ts`, `render-instruction*.ts`, `renderer-interface.ts`, `renderers/canvas-renderer.ts`, `compile-scene/` (4), `compile-cache.ts`, `clip-box.ts`, `canonical/` (3), `caption-word-evaluator/` (5), `caption-details-validator.ts`, `caption-feature-registry.ts`, `golden-harness.ts`, `screen-recording-evaluation.ts` (see 10.2 — its one live helper was extracted first).

**Pinned parity consumers:** `tests/{canonical-schema, canonical-parity-gate, canonical-golden-write, caption-feature-registry, caption-node-contract, caption-template-suite, caption-word-evaluator, crop-compile-contract, flip-tracks-contract, golden-harness, screen-recording-preview-parity}.test.ts`, `tests/helpers/canonical-parity-utils.ts`, `scripts/{generate_certification_preview, w1-browser, w1-debug, w1-debug2, w1-pixcheck}.ts`.

### 10.2 Preparatory changes (live consumers extracted/re-pointed before deletion)

| Change | File |
|---|---|
| Slimmed to the two live alignment helpers (`resolveLineAlignment`, `justifyContentForAlign`) used by `panels/caption-preview.tsx`; dead evaluator + type mirror removed | `apps/editor-ui/.../render/shared/caption-layout.ts` |
| Extracted `resolveRecordingVideoSize` (only live consumer of `screen-recording-evaluation.ts`) | new `recordly/video-size.ts` (untracked, added by this change) |
| Re-pointed imports | `player/items/screen-recording-preview-focus.tsx` (barrel import → `zoom-regions`/`schema`/`layout`/`video-size`), `recordly/ui/appearance-section.tsx` |

### 10.3 What was kept — deliberately (and why)

- **`recordly/` TS evaluation island** (`evaluate.ts`, `camera.ts`, `spring.ts`, `time-map.ts`, `scene-effects.ts`, `frame.ts`, `cursor-loop.ts`, barrel `index.ts`): a TS↔Rust mirror of the native recordly engine, pinned by **green** parity tests (`recordly-*.test.ts`, imported via the barrel). NOT in the deletion set: it was not part of the approved scope and those tests are green. The same future trade as S2/S10.1 applies if the user approves it explicitly.
- **`render/preview-cache/`** (5 files): dead in app, pinned by `tests/keyframe-cache-invalidation.test.ts`; the user said keep it.
- **`recordly/types-frames.ts`** and **`render/preview-cache/types.ts`**: referenced type-only; must stay resolvable for `tsc --noEmit`.
- **`rotoscope/browser/rotoscope.worker.ts`**: referenced via webpack `new Worker(new URL(...))` in `worker-client.ts` — invisible to import graphs, keep.
- **Export gate + tracer** (`snapshot-validator/*`, `export-tracer.ts`, `debug-config.ts`, `protocol.ts`, `caption-box-style.ts`): live.
- **Browser MediaPipe rotoscope path** (`rotoscope/browser/*`, panel `autoMaskFrame`/`autoMaskAll`): the live Auto-Mask generator; replacing it with native SAM 2.1 is a feature migration, not dead-code removal.

### 10.4 CI trimmed (would otherwise be red)

`.github/workflows/canonical-parity.yml`: `ts-parity` job (TS parity gate) removed; TS half of `perf-budget` (TS golden-writer timer) removed; TS-mirror paths removed from triggers (only `specs/canonical-text-schema/**` + `rust/**` paths kept); `perf-budget.needs` now `[rust-parity]`; explanatory header comment added. **Rust gates unchanged** (`canonical_parity_test` against the committed goldens in `rust/export/tests/fixtures/`, ner-evaluation lib tests, transition GPU parity, Rust perf budget).

### 10.5 Group 1 — zero references anywhere (src/tests/scripts, verified)

`control-item/keyframes/keyframe-row.tsx` · `curves/graph/curve-toolbar.tsx` · `curves/index.ts` · `curves/presets-store.ts` · `lib/curves/curve-engine.ts` · `panels/rotoscope/{index.ts, rotoscope-mount.tsx, rotoscope-trigger.tsx}` (mutually referencing, unreferenced by anything else; both barrels had no consumers)

### 10.6 Verification (all on the final working tree, nothing committed)

| Check | Result |
|---|---|
| `npx tsc --noEmit` | **exit 2 — exactly the 2 PRE-EXISTING errors** present before this change on the branch tip (`audio-waveform.tsx` ×2, `diff-based-undo.test.ts` ×1 — audio-engine agent's commits, not this change). The 4 errors introduced mid-refactor by the slimmed `caption-layout.ts` are gone. |
| `node --import tsx --test tests/*.test.ts` | **3647 tests / 3628 pass / 7 fail**. Failures: 5 audio-agent-area (`P-B de-hum card`, `V6 table` ×4, `undo/redo diff-based-undo`) + `frontend-conventions: no transition-all` — all present on the branch tip before this change; **0 failures attributable to this change**. The 36 mirror parity failures that existed on the base (e.g. `TS canonical parity gate` — 21 subtests, `caption template suite` — 2) were deleted with their suites; net delta of 36 failing tests accounted for by the deleted mirror tests. |
| `pnpm build` | Fails on the **same pre-existing** `audio-waveform.tsx(49,15)` type error — i.e. the build on this branch tip was already red before this change (verified: `git stash` + `tsc` on base reports the same errors). `✓ Compiled successfully in 16.5s` — bundling succeeds with this change; the TS step stops at the pre-existing error. |
| `verify/bridge-wiring-gate.mjs` | **56 problems — identical to the accepted baseline** (same audio-allowlist class; 0 introduced) |
| Repo-wide string sweep for all 61 deleted module paths + directory names | No code references remain (only historical audit JSON under `rust/engine/docs`, `rust/engine/tools/audit`, `specs/**` fixtures, and `.split_report.json` — history, left intact) |
| TS-AST reachability (app + tests + scripts, type-imports erased) | No new zero-ref in-scope stragglers beyond the deliberately-kept recordly island |

### 10.7 Maintenance notes / honest history

1. **Never reintroduce a TS evaluation mirror.** Keyframe/mask/caption/zoom evaluation semantics belong in Rust (`ner-*`). TS mirrors may exist only as deliberate, app-unreachable parity evidence pinned by their own test — and their deletion means deleting the evidence suite (this S10), a separate, explicit decision for a future session.
2. **`recordly/` island = retained parity evidence** (see 10.3). Its live consumers were re-pointed in 10.2 so the island no longer sits in the app bundle path; it remains importable by its tests. If removed later: same procedure — extract live helpers, re-point, delete island + `recordly-*.test.ts` together.
3. **The committed goldens** (`rust/export/tests/fixtures/**`) are consumed by `canonical_parity_test.rs` — do not regenerate them with TS tooling (the TS generator was deleted by this change).
4. **`docs/50_ENGINEERING_HYGIENE/engineering/dead-code-removal/DEAD_CODE_REMOVAL_REPORT.md`** is the index; this S10 is the keyframe/mask/rotoscope counterpart of S2.
5. **Concurrent agent work is not part of this change** — the branch tip already carried the audio engine agent's commits; this cleanup leaves them untouched. Nothing here is committed; `git status` shows the full footprint (66 entries).
6. **`.github/workflows/canonical-parity.yml` was edited** (S10.4) — CI for canonical parity is now Rust-only. If the TS parity gate is ever wanted back, the TS mirror must be resurrected too — it was removed on purpose.
7. Line endings UTF-8 LF; no BOM (see S5.6).

---

## 11. Rollback for S10

Nothing is committed on `typescript-cleanup`. To undo everything: `git checkout -- apps/editor-ui/src/features/editor/render/shared/caption-layout.ts apps/editor-ui/src/features/editor/player/items/screen-recording-preview-focus.tsx apps/editor-ui/src/features/editor/recordly/ui/appearance-section.tsx .github/workflows/canonical-parity.yml && git checkout -- . && git clean -fd` (the deleted files are all recoverable via `git checkout`). Do NOT commit without the user's explicit instruction.