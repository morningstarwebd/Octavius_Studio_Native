# Typography Rework — Phase 1G 1080p Differential Analysis

## Scope

1. Phase 1G keeps the Skia branch opt-in.
2. The legacy painter stays default throughout.
3. Frozen fixtures and thresholds stay unchanged.
4. Phase 0 through 1F evidence stays unchanged.

## Regional findings

1. Background regions measure near zero RMS in all pairs.
2. All divergence concentrates inside glyph ink regions.
3. Editor ink count exceeds legacy ink count by 27 percent.
4. Skia ink count exceeds legacy ink count by 21 percent.
5. Ink bounding boxes match within six pixels across surfaces.
6. Best integer shift stays near zero for every pair.

## Editor versus legacy cause

1. DOM preview loads Inter without weight descriptors.
2. The browser synthesizes bold from the regular face.
3. Synthetic bold thickens glyphs beyond real Bold outlines.
4. Coverage growth explains the editor ink surplus.
5. RMS 6.63 sits 0.63 above the 6.0 effect threshold.

## Skia versus legacy cause

1. Glow and shadow layer lists evaluate empty for this fixture.
2. Both painters skip glow and shadow entirely on this scene.
3. Mask blur replacement changes no pixels on this fixture.
4. Remaining diff comes from glyph raster coverage differences.
5. Skia glyph-cache antialiasing differs from ab_glyph coverage.
6. Stroke passes widen ink beyond the legacy dilation mask.

## Results

1. Editor versus legacy measures RMS 6.63 at 1080p.
2. Editor versus Skia measures RMS 11.73 at 1080p.
3. Skia versus legacy measures RMS 11.65 at 1080p.
4. Mask blur keeps byte-identical output on this fixture.
5. Four focused unit tests still pass after the change.
6. Default-feature text tests stay green at 70 passed.

## Evidence

1. Frames live in `evidence/typo-phase1g/`.
2. Phase 1F frames stay preserved beside them.
3. Analysis scripts live in `tools/typography-bench/`.

## Verdicts per exit criterion

1. Word-spacing parity: PASS carried from Phase 1F.
2. 1080p editor parity: FAIL by synthetic-bold coverage.
3. 1080p Skia-to-legacy parity: FAIL by raster coverage.
4. 4K parity: PASS carried from Phase 1F evidence.
5. Legacy painter stays default until 1080p passes.
