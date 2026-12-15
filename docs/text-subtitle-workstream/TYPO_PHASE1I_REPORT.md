# Typography Rework — Phase 1I Rasterization Parity

## Scope

1. Phase 1I keeps the Skia branch opt-in.
2. The legacy painter stays default throughout.
3. Frozen fixtures and thresholds stay unchanged.
4. No speculative painter adjustment ships in this phase.

## Export raster isolation

1. Identical glyph IDs and positions feed both painters.
2. Fractional offsets sweep 0.00 to 0.75 with RMS 44.26 to 45.73.
3. Offset contribution stays below 0.5 RMS across the sweep.
4. Rounded points match subpixel points within 0.1 RMS.
5. Linear color space matches sRGB surface within 0.2 RMS.
6. Skia ink count exceeds legacy ink count by 47 percent.
7. Skia ascent extent exceeds legacy extent by 10px at 72px.
8. Antialiasing fringe width drives the coverage surplus.

## Preview scaling findings

1. Monitor text renders through the native canvas path.
2. Page font injection changes no monitor glyphs.
3. Preview backing renders at 1.25 times sequence size.
4. Screenshot resampling spreads glyph coverage wider.
5. Editor ink surplus follows preview scaling blur.
6. Identical backing dimensions need preview changes.

## Results

1. Skia versus legacy stays at RMS 11.57 at 1080p.
2. Editor versus legacy stays at RMS 6.63 at 1080p.
3. Genuine 4K comparisons stay above the 6.0 threshold.
4. Word spacing stays at 20px in every export frame.
5. Focused feature tests stay green after mask blur.

## Evidence

1. Bench source lives at `tools/typography-bench/src/bin/raster_compare.rs`.
2. Phase 1H frames stay preserved beside this report.
3. Frozen fixtures stay unchanged from Phase 1E.

## Verdicts per exit criterion

1. Fractional positioning parity: PASS by offset sweep.
2. Color-space parity: PASS by linear surface test.
3. Hinting parity: PASS by variant measurement.
4. Raster coverage parity at 1080p: FAIL.
5. Preview scaling parity: FAIL by backing mismatch.
6. Legacy painter stays default until 1080p passes.
