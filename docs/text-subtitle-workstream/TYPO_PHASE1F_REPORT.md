# Typography Rework — Phase 1F Word-Advance and Spacing Parity

## Scope

1. Phase 1F keeps the Skia branch opt-in.
2. The legacy painter stays default throughout.
3. Frozen Phase 0 through 1E evidence stays unchanged.
4. No threshold changes occur in this phase.

## Root cause

1. The torture harness passed no measurer to evaluation.
2. Layout fell back to the 0.6em heuristic measurer.
3. Space advance measured 43.2px instead of the real 20px.
4. Word widths inflated by heuristic per-character advances.
5. Production runtime passes the real FontStore measurer.
6. The widened gap was a harness artifact, not production layout.

## Fix

1. Aligned-snapshot mode now passes a real FontStore measurer.
2. Bundled Inter faces register into the harness store.
3. The snapshot lists Inter so painters resolve real faces.
4. A regression test pins gap to the real space advance.
5. Export ink gap measures 20px at 1080p and 4K.

## Results

1. Editor versus legacy export measures RMS 6.63 at 1080p.
2. Editor versus Skia export measures RMS 11.73 at 1080p.
3. Editor versus legacy export measures RMS 3.74 at 4K.
4. Editor versus Skia export measures RMS 5.56 at 4K.
5. Skia versus legacy export measures RMS 11.65 at 1080p.
6. Skia versus legacy export measures RMS 5.82 at 4K.
7. Effect threshold from the manifest is RMS 6.0.
8. Default-feature text tests stay green after the fix.

## Evidence

1. Frames live in `evidence/typo-phase1f/`.
2. The 4K snapshot lives beside the frames.
3. Regression test lives in typography_eval tests.

## Verdicts per exit criterion

1. Word-spacing parity: PASS at 20px both resolutions.
2. 1080p DOM parity: FAIL above the 6.0 effect threshold.
3. 4K DOM parity: PASS under the 6.0 effect threshold.
4. Skia-to-legacy parity: FAIL at 1080p, PASS at 4K.
5. Legacy painter stays default until 1080p passes.
