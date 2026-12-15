# Typography Rework — Phase 0G Skia GPU Runtime Qualification

## Scope

1. Phase 0G changes no production code.
2. Phase 0G upgrades no workspace dependency.
3. Phase 0G keeps the variation-cloned blob painter.
4. Phase 0G preserves all Phase 0 through 0F evidence.

## Workstream A — GL runtime harness

1. The harness creates a hidden-window WGL context.
2. The driver reports OpenGL 3.3 core support.
3. Ganesh direct context creation succeeds.
4. GPU surface creation succeeds on a manual FBO.
5. The driver reports incomplete attachment on every FBO.
6. Skia still renders correct pixels into the attachment.
7. The 200-frame loop finishes with glError zero.
8. Context destroy and recreate renders again successfully.
9. Manual FBO deletion runs cleanly after every phase.

## Workstream B — GPU performance

1. GPU submit averages 0.23ms with p95 at 0.42ms.
2. GPU readback averages 16.88ms with p95 at 29.06ms.
3. Surface creation averages 1.57ms with p95 at 10.79ms.
4. Readback dominates end-to-end GPU frame latency.
5. CPU blob paint averages 3.08ms on the same fixture.
6. Submit timing excludes GPU completion synchronization.
7. Readback timing includes the synchronization stall.

## Workstream C — Workspace compatibility

1. Editor preview ownership stays with wgpu 0.19.
2. Export ownership stays with wgpu 0.19.
3. The GL harness owns a separate WGL context.
4. No shared textures cross into wgpu pipelines.
5. CPU readback copies remain the only bridge path.
6. Graphite wgpu features target wgpu 30 and 31.
7. Direct interop claims stay unproven without demonstration.

## Workstream D — Application evidence

1. Manual editor captures at 1080p and 4K remain pending.
2. Preview versus export parity stays unmeasured in the app.
3. Prototype frames never substitute for editor frames.

## Evidence

1. Results live in `evidence/typo-phase0g/bench-results-gl.json`.
2. The GPU frame lives beside the results file.
3. The harness source lives at `tools/typography-bench/src/bin/skia_gl.rs`.

## Verdicts per exit criterion

1. GL runtime: PASS.
2. GPU rendering correctness: PASS by visual frame check.
3. GPU performance: PASS with readback-bound latency.
4. Workspace compatibility: BLOCKED.
5. Editor preview/export parity: BLOCKED.
6. Production adoption stays unapproved.
