# Typography Rework — Phase 1P Bold Acceptance Assessment

## Scope

1. Phase 1P keeps the Skia branch opt-in.
2. The legacy painter stays default throughout.
3. The frozen 6.0 RMS threshold stays unchanged.
4. Phase 1P changes no painter behavior.
5. Phase 1P attributes the Bold RMS only.

## Method

1. The script loads Phase 1K legacy and Skia frames.
2. The band spans x[765,1161] and y[302,397] pixels.
3. Strip alignment shifts 12-pixel columns independently.
4. Stem runs come from row 340 pixel columns.
5. Presentation frames resize both exports to 711 by 400.

## Positioning findings

1. Band RMS measures 66.73 before any shift correction.
2. One global shift reaches only RMS 63.53 at dx 2.
3. Global alignment explains 9.4 percent of band variance.
4. Word zero improves only from 77.54 to 74.02 RMS.
5. Word one improves only from 51.06 to 47.68 RMS.
6. Strip alignment reaches RMS 28.50 across the band.
7. Local alignment explains 81.8 percent of band variance.
8. Strip shifts span -6 to +6 pixels, median +2.
9. Derived aligned estimate gives 3.33 full-frame RGBA RMS.
10. Positioning dominates the Bold RMS attribution clearly.

## Drift pattern findings

1. Word zero stem deltas read -5, -6, -5, -6, -3, 0, 2, 7, 8.
2. Word zero drift accumulates 13 pixels across nine stems.
3. Word zero slope measures +8.57 pixels per 100 pixels.
4. Word one stem deltas read 0, -2, -4 pixels.
5. Drift resets near zero at the word one start.
6. Drift accumulates within words and resets between words.
7. Local jitter of 1 to 3 pixels rides the trend.
8. No single translation fixes the accumulated drift.

## Coverage findings

1. Legacy ink counts 10187 pixels at the test threshold.
2. Skia ink counts 9448 pixels at the test threshold.
3. Shared ink counts 7788 pixels between both painters.
4. Legacy-only ink counts 2399 pixels in the band.
5. Skia-only ink counts 1660 pixels in the band.
6. Shared ink carries mean absolute delta 29.67 levels.
7. Legacy stems span 11 to 16 pixels at row 340.
8. Skia stems span 10 to 15 pixels at row 340.
9. Coverage residual remains real after local alignment.
10. Coverage alone estimates below threshold after alignment.

## Presentation findings

1. Presentation RMS measures 8.40 on RGB channels.
2. RGBA equivalent measures 7.27 against threshold 6.0.
3. Downscaling shrinks drift but keeps RMS above threshold.
4. Band crops show correct glyph shapes on both painters.
5. Skia word zero ends slightly wider than legacy.
6. No visible defect appears at presentation size visually.

## Evidence

1. Frames live in `evidence/typo-phase1p/`.
2. The script lives at `tools/typography-bench/boldattribute2.py`.
3. Phase 1K source frames stay preserved unchanged.

## Verdicts per exit criterion

1. RMS attribution: PASS, positioning explains 81.8 percent variance.
2. Drift characterization: PASS, accumulates within words only.
3. Presentation visual inspection: PASS, shapes correct both painters.
4. Bold 1080p RMS gate: FAIL at 7.78 above threshold 6.0.
5. Presentation RMS gate: FAIL at 7.27 RGBA equivalent.
6. Adoption: PENDING user tolerance or advance-parity decision.
