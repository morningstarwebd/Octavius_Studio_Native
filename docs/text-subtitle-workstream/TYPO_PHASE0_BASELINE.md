# Typography Rework — Phase 0 Baseline

## Status

1. Phase 0 changes no production code.
2. Phase 0 freezes fixtures and captures baseline evidence.
3. Phase 1 waits for reviewer approval of this file.

## Amendments incorporated

1. Amendment A splits the canonical model into Typography, TextLayout, and TextAppearance.
2. Amendment B requires variable-font axis verification on both surfaces.
3. Amendment B requires deterministic fallback plus a visible substitution warning.
4. Amendment C fixes supersample dimensions before all benchmarking.
5. Amendment C documents color-space and alpha semantics explicitly.
6. Amendment D defines template per-word semantics before implementation.
7. Amendment E sets measurable parity thresholds in the manifest.
8. Amendment F authorizes Phase 0 only.

## Baseline runs

1. The coverage audit test passed in 0.27 seconds (`text_caption_coverage_audit.rs:15`).
2. The matrix counts 82 OK, 5 DEGRADED, and 8 BROKEN properties.
3. DEGRADED rows cover per-word shadow, glow, stroke, outline, and boxShadow2.
4. BROKEN rows cover legacy strokeWidth/strokeColor and six animation keys.
5. The monster parity test passed in 0.92 seconds (`torture_pipeline.rs:642`).
6. The harness wrote a 256px export frame and project JSON.
7. The log shows Arial 700 italic falls back to bundled Inter.
8. The log shows one GPU device lost event after capture.
9. Evidence files live under `evidence/typo-phase0/`.

## Visual comparison procedure

1. You load `monster_project.json` in the editor.
2. You set the canvas to the fixture resolution.
3. You capture frame zero as preview PNG.
4. You run the parity test with `BROWSER_PREVIEW_PNG` set (`torture_pipeline.rs:635`).
5. You read RMS, significant pixels, and first divergence from test output (`torture_pipeline.rs:765`).
6. You compare RMS against manifest thresholds per fixture class.
7. You repeat the capture at 1920x1080 and 3840x2160.

## Framework benchmark protocol

1. You build one isolated crate outside production code.
2. You render TYPO-F01 through TYPO-F12 with ab_glyph, skia-safe, and Vello.
3. You measure latency, memory, shaping correctness, and parity.
4. You record license files for every candidate dependency.
5. You keep GStreamer for media and wgpu for composition.
6. You adopt no framework before benchmark evidence passes review.

## Pending items

1. Manual editor preview captures at 1080p and 4K remain pending.
2. Export frames above 256px need a test harness canvas change.
3. The Skia and Vello prototype needs dependency fetch approval.
4. Template per-word semantics need a product decision record.
5. Variable-font axis checks need a Phase 1 spike result.
