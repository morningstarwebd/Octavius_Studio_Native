# Typography Rework — Phase 0H Skia/WGPU Interoperability

## Scope

1. Phase 0H changes no production code.
2. Phase 0H upgrades no workspace dependency.
3. Phase 0H preserves all Phase 0 through 0G evidence.
4. Production adoption stays unapproved after this report.

## Workstream A — FBO diagnostic resolution

1. The checked object is a manually created FBO.
2. Attachment name, type, level, size, and format all verify correct.
3. DRAW and READ target checks return invalid enum on this driver.
4. Plural draw buffers change no completeness state.
5. Re-attachment changes no completeness state.
6. A 256px probe FBO reports the same incomplete status.
7. Skia renders correct pixels into the manual attachment.
8. Readback succeeds and the 200-frame loop stays error free.
9. The status reports a driver quirk, not a rendering defect.
10. Exact driver cause stays undetermined after five experiments.

## Workstream B — Interoperability feasibility

1. wgpu 0.19 exposes no direct texture upload call.
2. wgpu 0.19 exposes no external texture import API.
3. GL textures cannot enter wgpu 0.19 pipelines directly.
4. CPU readback plus staging upload forms the only bridge.
5. Graphite features need wgpu 30 or 31 inside skia-safe.
6. Workspace wgpu stays at 0.19 in export and GPUI.
7. Direct sharing needs a workspace upgrade decision first.

## Workstream C — End-to-end performance

1. CPU paint averages 5.43ms with p95 at 8.56ms.
2. CPU pixel readback averages 2.59ms with p95 at 5.23ms.
3. WGPU staging upload averages 4.73ms with p95 at 7.47ms.
4. WGPU poll-wait synchronization averages 4.50ms.
5. Path 1 totals 12.74ms without sync and 17.24ms with sync.
6. Path 2 totals 17.06ms without sync on composed stages.
7. GL submit averages 0.37ms in the Phase 0H run.
8. GL readback averages 11.96ms in the Phase 0H run.
9. Readback dominates every GPU-inclusive path today.
10. Direct sharing path 3 stays infeasible on wgpu 0.19.

## Workstream D — Application evidence

1. Manual editor captures at 1080p and 4K remain pending.
2. Preview versus export parity stays unmeasured in the app.
3. Prototype frames never substitute for editor frames.

## Evidence

1. Results live in `evidence/typo-phase0h/bench-results-e2e.json`.
2. GL results and frame live beside the results file.
3. Harness sources live under `tools/typography-bench/src/bin/`.

## Verdicts per exit criterion

1. FBO correctness: PASS with driver-status caveat recorded.
2. Interoperability feasibility: FAIL for direct sharing on wgpu 0.19.
3. End-to-end performance: PASS with measured path totals.
4. Editor preview quality: BLOCKED.
5. Export parity: BLOCKED.
6. Production adoption stays unapproved.
