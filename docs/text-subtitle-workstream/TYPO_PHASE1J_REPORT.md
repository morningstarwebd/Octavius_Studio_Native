# Typography Rework — Phase 1J Raster Coverage

## Scope

1. Phase 1J keeps the Skia branch opt-in.
2. The legacy painter stays default throughout.
3. Frozen fixtures and thresholds stay unchanged.
4. No speculative painter adjustment ships.

## Single-glyph measurement

1. Both painters render H at nominal 72px size.
2. Full-frame RMS measures 3.24 for the single glyph.
3. Legacy ink counts 1109 pixels above threshold.
4. Skia ink counts 1482 pixels above threshold.
5. Skia ink exceeds legacy ink by 34 percent.
6. Bounding boxes differ by at most four pixels per side.
7. Shared ink RMS measures 47.13 on coverage values.

## Bench isolation results

1. Fractional offsets sweep RMS 44.26 to 45.73.
2. Linear color space matches sRGB within 0.2 RMS.
3. Hinting variants stay within 0.1 RMS of each other.
4. Path fill matches blob fill within 1 RMS.
5. Alias edging worsens RMS against legacy coverage.
6. Size scaling worsens RMS against legacy coverage.
7. No tested setting closes the coverage gap.

## Root cause characterization

1. Skia glyph-cache antialiasing spreads fringe wider.
2. Coverage values remap upward versus analytic coverage.
3. Glyph geometry matches while coverage values diverge.
4. The difference is inherent backend raster behavior.
5. No settings fix demonstrates convergence to legacy.

## Results

1. Aligned 1080p Skia RMS stays at 11.57.
2. Aligned 4K Skia RMS stays at 5.82 carried.
3. Single-glyph full-frame RMS passes at 3.24.
4. Word-level accumulation exceeds the 6.0 threshold.
5. Default-feature text tests stay green at 70 passed.

## Evidence

1. Frames live in `evidence/typo-phase1j/`.
2. Bench source lives at `tools/typography-bench/src/bin/raster_compare.rs`.
3. Phase 1H frames stay preserved beside them.

## Verdicts per exit criterion

1. Fractional positioning parity: PASS carried.
2. Color-space parity: PASS carried.
3. Hinting parity: PASS carried.
4. Raster coverage parity at 1080p: FAIL.
5. Single-glyph parity: PASS at RMS 3.24.
6. Legacy painter stays default until 1080p passes.
