# Typography Rework — Phase 1N Final Visual Assessment

## Scope

1. Phase 1N keeps the Skia branch opt-in.
2. The legacy painter stays default throughout.
3. Frozen fixtures and thresholds stay unchanged.
4. No painter settings change in this phase.

## Glyph edge findings

1. Legacy edge rise averages 2.97px mean width.
2. Skia edge rise averages 3.04px mean width.
3. Median edge width measures 1px on both painters.
4. Editor preview edges measure 14.36px mean width.
5. Preview scaling dominates editor edge softness.
6. Skia and legacy edge profiles match within 0.07px.

## Multi-font results

1. Inter Regular 400 measures RMS 4.96 at 1080p.
2. Inter Bold 700 measures RMS 7.78 at 1080p.
3. JetBrains Mono falls back to Inter in the harness.
4. Hindi measures RMS 5.74 with both painters failing coverage.
5. Both painters draw NO GLYPH boxes for Devanagari.
6. Font registration gaps affect both painters equally.
7. Visual crops show correct glyph shapes on both painters.

## Coverage attribution

1. Skia coverage exceeds legacy by 21 to 47 percent.
2. Edge transition widths match within 0.07px mean.
3. Coverage values lift midtone fringe pixels upward.
4. One pixel baseline rounding explains Hindi RMS.
5. Shift correction drops Hindi RMS from 6.62 to 0.58.
6. No incorrect glyph shapes appear in any crop.

## Evidence

1. Frames live in `evidence/typo-phase1n/`.
2. Crops live in `tools/typography-bench/out/`.
3. Phase 1K frames stay preserved beside them.

## Verdicts per exit criterion

1. Inter Regular raster parity: PASS at RMS 4.96.
2. Inter Bold raster parity: FAIL at RMS 7.78.
3. Devanagari export coverage: FAIL on both painters.
4. JetBrains registration: BLOCKED by fallback path.
5. Genuine 4K parity: PASS carried from Phase 1K.
6. Legacy painter stays default pending adoption decision.
