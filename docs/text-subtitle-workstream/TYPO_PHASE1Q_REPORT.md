# Typography Rework — Phase 1Q Bold Positioning Contract

## Scope

1. Phase 1Q keeps the Skia branch opt-in.
2. The legacy painter stays default throughout.
3. The frozen 6.0 RMS threshold stays unchanged.
4. Phase 1Q inspects contracts and measures only.
5. Phase 1Q adds one print-only probe test.

## Legacy contract

1. The measurer sums per-character `h_advance` values.
2. The measurer ignores kerning and ligature shaping.
3. The painter recomputes the identical per-character sum.
4. The painter centers each run on `word.x` identically.
5. The painter cursor accumulates fractional `f64` advances.
6. The mask stamp truncates each glyph position to integers.
7. The fill stamp truncates each glyph position to integers.
8. Outline rasterization always uses zero fractional phase.
9. Stroke geometry dilates the floored coverage mask.
10. Glow and shadow blur the floored coverage mask.

## Skia contract

1. Rustybuzz shaping produces glyph ids and advances.
2. Shaping applies kerning adjustments between glyph pairs.
3. Shaping applies substitution and ligature rules.
4. The painter centers each run on `word.x` identically.
5. The painter pen accumulates fractional shaped advances.
6. TextBlob rendering keeps fractional glyph origins.
7. Stroke geometry strokes the fractional blob paths.
8. Glow and shadow blur fractional blob masks.

## Advance probe at 72px

1. Legacy Parity advances read 46.65, 41.80, 29.32, 19.51, 26.37, 43.35.
2. Shaped Parity advances read 45.74, 41.80, 29.64, 19.51, 27.95, 43.35.
3. Legacy Parity total measures 207.00 pixels exactly.
4. Shaped Parity total measures 207.98 pixels exactly.
5. Centered Parity start deltas span only -1.40 to +0.49 pixels.
6. Legacy Text advances read 48.06, 42.89, 41.77, 26.37 pixels.
7. Shaped Text advances read 42.43, 41.45, 42.79, 26.37 pixels.
8. Legacy Text total measures 159.08 pixels exactly.
9. Shaped Text total measures 153.04 pixels exactly.
10. Centered Text start deltas read +3.02, -2.61, -4.05, -3.03.
11. The T-e kerning pair drives most Text divergence.
12. Probe deltas match measured no-effects stem deltas closely.

## No-effects rerun

1. Inter Bold without effects measures RMS 4.72 harness units.
2. The no-effects result passes the frozen 6.0 threshold.
3. No-effects band RMS measures 39.93 before alignment.
4. Effects band RMS measures 66.73 for comparison.
5. No-effects strip alignment explains 87.6 percent variance.
6. No-effects stem deltas span only -3 to +3 pixels.
7. First five stem deltas read 0, 0, 0, 0, -1 pixels.
8. Presentation RMS measures 4.16 RGBA equivalent here.
9. Effects amplify RMS from 4.72 to 7.78 harness units.
10. Effect masks amplify floored-versus-fractional phase differences.

## Correction options

1. Option A fixes legacy stamps to fractional origins.
2. Option A matches the fractional cursor design intent.
3. Option A aligns legacy raster phase with browser rendering.
4. Option B adds shaped advances to measurer and legacy painter.
5. Option B changes evaluator layout across all surfaces.
6. Option B carries wider regression risk than Option A.
7. Neither option introduces artificial per-word alignment.
8. Both options preserve the frozen acceptance threshold.

## Evidence

1. Frames live in `evidence/typo-phase1q/`.
2. The probe lives in `skia_paint.rs` test `advance_contract_probe`.
3. Legacy stamps live in `blur_raster.rs:13` and `layout.rs:719`.
4. Legacy advances live in `word_run.rs:75` and `font_store.rs:390`.
5. Skia shaping lives in `skia_paint.rs:111` and `skia_paint.rs:363`.

## Verdicts per exit criterion

1. Legacy advance source identification: PASS per-character sums.
2. Skia advance source identification: PASS shaped rustybuzz advances.
3. Word-run boundary comparison: PASS with fractional positions.
4. Inherent glyph positioning defect: NONE beyond kerning deltas.
5. Effects amplification: CONFIRMED from 4.72 to 7.78 RMS.
6. Correction implementation: PENDING user option selection.
7. Bold 1080p gate with effects: FAIL at 7.78 above 6.0.
8. Adoption: PENDING correction or explicit tolerance decision.
