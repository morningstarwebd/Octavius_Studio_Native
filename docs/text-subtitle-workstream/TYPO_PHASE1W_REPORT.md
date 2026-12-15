# Typography Rework — Phase 1W Coordinate-Contract Verification

## Scope

1. Phase 1W keeps the Skia branch opt-in.
2. The legacy painter path stays unchanged.
3. Frozen fixtures and thresholds stay unchanged.
4. Phase 1W verifies mask geometry consumption only.
5. Phase 1W changes no rendering behavior.

## Contract trace

1. Skia masks rasterize the fill blob directly.
2. Glow masks consume identical shaped glyph geometry.
3. Shadow masks consume identical shaped glyph geometry.
4. Stroke paths translate to identical glyph positions.
5. No mask code reconstructs rounded character advances.
6. Shadow offsets round matching legacy convention only.
7. Fractional pen positions feed masks and fill equally.
8. Region origins use integer floors without resampling.

## Alignment measurement

1. Skia fill edge crosses near x 772.
2. Skia halo alpha crosses 0.5 near x 771.
3. Legacy halo alpha crosses 0.5 near x 771.
4. Skia mask geometry aligns with Skia fill within one pixel.
5. Legacy mask geometry aligns with legacy fill similarly.
6. Cross-painter edges differ by shaped advance deltas.
7. Glow support beyond thirteen pixels holds zero samples.

## Residual attribution

1. Shaped advances diverge from per-character advances.
2. Text positions diverge up to three pixels.
3. Blur derivatives amplify position divergence in halos.
4. Strip alignment estimates fraction 1.06 percent.
5. No-effects baseline fraction measures 0.75 percent.
6. Antialias coverage differences account for remaining samples.
7. Mask geometry errors account for zero measured samples.

## Evidence

1. Script lives at `tools/typography-bench/sigdecompose.py`.
2. Phase 1V report holds decomposition measurements.
3. Phase 1T frames hold object-form comparisons.

## Verdicts per exit criterion

1. Mask geometry consumption: PASS, blob-sourced masks exact.
2. Rounded-advance reconstruction: NONE FOUND in Skia masks.
3. Exact Bold 1080p gate: PASS carried from Phase 1T.
4. Exact Bold 4K gate: PASS carried from Phase 1T.
5. Object-form RMS gate: PASS carried at 4.35.
6. Object-form fraction gate: FAIL at 1.71 percent.
7. Glow halo regression: PASS carried by unit test.
8. Adoption: PENDING contract revision or waiver decision.
