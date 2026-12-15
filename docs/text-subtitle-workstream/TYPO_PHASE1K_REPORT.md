# Typography Rework — Phase 1K Raster Coverage Correction

## Scope

1. Phase 1K keeps the Skia branch opt-in.
2. The legacy painter stays default throughout.
3. Frozen fixtures and thresholds stay unchanged.
4. Phase 0 through 1J evidence stays unchanged.

## Root cause

1. ab_glyph PxScale means ascent-descent pixel height.
2. Legacy code passed em size as PxScale directly.
3. Inter glyphs rendered at 0.83 times nominal em size.
4. Skia size equals em size and matched the editor.
5. Measurer and painter shared the same shrink factor.
6. Legacy layout stayed self-consistent at smaller glyphs.

## Fix

1. em_px_scale converts em pixels to PxScale correctly.
2. FontStore measurer uses the conversion everywhere.
3. Word-run glyph creation uses the conversion everywhere.
4. Renderer burn-text uses the conversion as well.
5. Default text tests stay green at 70 passed.
6. Desktop shell rebuilt with the corrected measurer.

## Results at 1080p

1. Editor versus legacy measures RMS 7.89.
2. Editor versus Skia measures RMS 6.06.
3. Skia versus legacy measures RMS 7.78.
4. All three pairs exceed the 6.0 effect threshold.

## Results at genuine 4K

1. Editor versus legacy measures RMS 4.01.
2. Editor versus Skia measures RMS 3.73.
3. Skia versus legacy measures RMS 3.89.
4. All three pairs pass the 6.0 effect threshold.

## Evidence

1. Frames live in `evidence/typo-phase1k/`.
2. Phase 1E through 1J frames stay preserved.
3. Bench source lives at `tools/typography-bench/src/bin/cumulative.rs`.

## Verdicts per exit criterion

1. Word-spacing parity: PASS carried.
2. Raster scale parity: PASS by em_px_scale correction.
3. 1080p editor parity: FAIL above the 6.0 threshold.
4. 1080p Skia parity: FAIL above the 6.0 threshold.
5. Genuine 4K parity: PASS on all three pairs.
6. Legacy painter stays default until 1080p passes.
