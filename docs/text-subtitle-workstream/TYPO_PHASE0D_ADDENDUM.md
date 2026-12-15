# Typography Rework — Phase 0D Skia Addendum

## Scope

1. Phase 0D changes no production code.
2. Phase 0D fetches skia-safe for `tools/typography-bench/` only.
3. Cargo resolves skia-safe 0.159.0 with the textlayout feature.
4. Phase 0, 0B, and 0C evidence stays unchanged.
5. The current renderer stays untouched as control.

## Method

1. Both painters consume identical rustybuzz-shaped runs.
2. Faces parse once before timing samples start.
3. Timing excludes shaping, parsing, and PNG encoding.
4. Timing includes surface allocation and clear per sample.
5. Each fixture runs 100 samples with p50 and p95 reporting.

## Results

1. TYPO-F01 Skia averages 3.43ms mean with p95 at 5.43ms.
2. TYPO-F03 Skia averages 3.25ms mean with p95 at 4.93ms.
3. TYPO-F09 Skia averages 5.05ms mean with p95 at 11.81ms.
4. TYPO-F06 gradient Skia averages 6.51ms mean.
5. Tiny-skia F01 averages 5.18ms on the same workload.
6. Stamp paint F01 averages 0.28ms on the same runs.
7. Per-glyph path rebuilds dominate both path painters.
8. The first Skia run included PNG encoding and stays discarded.

## Visual checks

1. Skia F01 Latin paint matches tiny-skia frame quality.
2. Skia gradient frame shows all three stops across the text.
3. Paragraphbuilder shapes Devanagari conjuncts correctly.
4. The paragraph smoke test resolves fonts through system fallback.

## Limitations

1. CPU raster surfaces only; GPU backends stay unmeasured.
2. CanvasKit coexistence stays unmeasured per staged decision.
3. Vello stays deferred behind the wgpu impact report.
4. Editor captures at 1080p and 4K remain manual pending items.
5. Path caching remains required before production paint applies.
