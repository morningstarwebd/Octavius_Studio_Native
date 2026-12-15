# Typography Rework — Phase 1O Bold and Devanagari Closure

## Scope

1. Phase 1O keeps the Skia branch opt-in.
2. The legacy painter stays default throughout.
3. Frozen fixtures and thresholds stay unchanged.
4. Phase 1O changes harness and test code only.

## Registration root cause

1. The harness never sets a painter font store.
2. The pipeline keeps an empty store by default.
3. The fallback Inter font lacks Devanagari glyphs.
4. Both painters draw missing-glyph boxes consequently.
5. The production builder registers the Noto font correctly.

## Harness correction

1. The harness calls `build_font_store` from `rust/export/crates/renderer/src/fonts.rs:338`.
2. The harness passes the store through `set_font_store`.
3. The measurer and painter share one store instance.
4. A dedicated thread runs the blocking HTTP download path.
5. The Hindi run reports `font_count=1` with zero fallback warnings.
6. The Inter Regular run reports `font_count=5` bundled faces.

## Devanagari findings

1. Both painters render real Devanagari glyphs now.
2. The harness RMS measures 9.37 on RGBA channels.
3. The Python RGB RMS measures 10.82 on identical frames.
4. Legacy ink counts 7613 pixels in box (800,296)-(1121,370).
5. Skia ink counts 5736 pixels in box (800,296)-(1087,363).
6. Left and top edges align exactly at 800 and 296.
7. Width difference comes from shaping advances versus per-character advances.
8. Skia forms correct conjuncts for the Hindi fixture text.
9. Legacy shows separated virama component forms in the crop.
10. The legacy painter lacks complex-script shaping entirely.
11. RMS against legacy cannot serve as a Skia quality gate here.

## Shift correction legitimacy

1. The Phase 1N shift result measured missing-glyph boxes.
2. Real glyphs invalidate the 0.58 shift-corrected figure.
3. Best shift on real glyphs stays at RMS 10.77.
4. Phase 1O withdraws the earlier shift-correction claim.
5. The typo-metric baseline change stays legitimate independently.
6. The Inter Bold frame hashes identical before and after.
7. Metric equality explains the identical Inter hash directly.

## Bold findings

1. Word strip RMS measures 23.00 for the first word.
2. Word strip RMS measures 15.14 for the second word.
3. Legacy row 340 stem starts read 777, 804, 823, 845, 862, 889, 908, 930.
4. Skia row 340 stem starts read 772, 798, 818, 839, 859, 889, 910, 937.
5. Drift accumulates from -5 pixels to +7 pixels across glyphs.
6. Legacy stem widths span 11 to 16 pixels at row 340.
7. Skia stem widths span 10 to 15 pixels at row 340.
8. No missing strokes and no extra strokes appear in crops.
9. Advance rounding plus coverage lift drives the Bold RMS.
10. Genuine 4K Bold parity passes at RMS 3.89 from Phase 1K.

## Regression check

1. Inter Regular measures RMS 4.96 with the corrected harness.
2. The frozen 6.0 effect threshold stays unchanged.
3. The torture pipeline sanity test passes in this run.

## Evidence

1. Frames live in `evidence/typo-phase1o/`.
2. The harness lives in `rust/export/crates/evaluation/tests/torture_pipeline.rs:704`.
3. The metric baseline lives in `rust/export/crates/evaluation/src/text_renderer/skia_paint.rs:356`.
4. Phase 1N frames stay preserved without modification.

## Verdicts per exit criterion

1. Devanagari registration: PASS through the production path.
2. Devanagari Skia glyph shapes: PASS by crop inspection.
3. Devanagari legacy parity: NOT APPLICABLE, legacy lacks shaping.
4. Shift correction legitimacy: FAIL, Phase 1N figure withdrawn.
5. Bold glyph defect: NONE FOUND by stem and crop analysis.
6. Bold 1080p RMS gate: FAIL at 7.78 above threshold 6.0.
7. Inter Regular 1080p: PASS at RMS 4.96.
8. Genuine 4K parity: PASS carried from Phase 1K.
9. Adoption: PENDING explicit tolerance decision from the user.
