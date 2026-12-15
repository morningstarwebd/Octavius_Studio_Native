# Typography Rework — Phase 1H Font Instance and Raster Coverage

## Scope

1. Phase 1H keeps the Skia branch opt-in.
2. The legacy painter stays default throughout.
3. Frozen fixtures and thresholds stay unchanged.
4. Phase 0 through 1G evidence stays unchanged.

## Font instance findings

1. Export painters both resolve real Inter Bold faces.
2. The snapshot fonts entry loads bundled faces in export.
3. Editor seed fonts entry changes no preview pixels.
4. Page FontFace injection changes no monitor glyphs.
5. Monitor text renders through the native canvas path.
6. Browser synthetic bold does not explain editor coverage.
7. Preview scaling blur explains the editor ink surplus.

## Raster findings

1. Hinting none plus subpixel moves Skia RMS 11.65 to 11.57.
2. Glyph coverage differences persist across both painters.
3. Ink bounding boxes match within six pixels everywhere.
4. Background regions stay near zero RMS in all pairs.
5. Genuine 4K editor capture measures RMS 12.73 versus legacy.
6. Genuine 4K editor capture measures RMS 13.08 versus Skia.
7. Phase 1F 4K pass used mismatched canvas scales.

## Results

1. Editor versus legacy measures RMS 6.63 to 6.85 at 1080p.
2. Editor versus Skia measures RMS 11.73 to 11.76 at 1080p.
3. Skia versus legacy measures RMS 11.57 at 1080p.
4. Skia versus legacy measures RMS 5.82 at 4K carried.
5. Word spacing stays at 20px in every export frame.

## Evidence

1. Frames live in `evidence/typo-phase1h/`.
2. Phase 1E and 1F frames stay preserved beside them.
3. Analysis scripts live in `tools/typography-bench/`.

## Verdicts per exit criterion

1. Export font instance parity: PASS.
2. Browser font instance parity: FAIL by native-canvas path.
3. 1080p editor parity: FAIL above the 6.0 threshold.
4. 1080p Skia parity: FAIL above the 6.0 threshold.
5. Genuine 4K parity: FAIL on superseded 1F comparison.
6. Legacy painter stays default until 1080p passes.
