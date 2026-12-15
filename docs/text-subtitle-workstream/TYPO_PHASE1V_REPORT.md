# Typography Rework — Phase 1V Significant-Fraction Decomposition

## Scope

1. Phase 1V keeps the Skia branch opt-in.
2. The legacy painter path stays unchanged.
3. Frozen fixtures and thresholds stay unchanged.
4. Phase 1V measures sig-pixel origins only.
5. Phase 1V changes no rendering behavior.

## Method

1. The script compares object-form and exact frames.
2. Sig samples use the harness channel basis.
3. Fill zones dilate no-effects ink by two pixels.
4. Halo zones extend fill zones to thirteen pixels.
5. Strip alignment shifts twelve-pixel columns independently.
6. Aligned sig counts strip interiors only.

## Measured decomposition

1. Object-form sig totals 35508 channel samples.
2. Object-form fraction measures 1.7124 percent.
3. No-effects sig totals 15598 channel samples.
4. No-effects fraction measures 0.7522 percent.
5. Fill zone holds 23885 object-form sig samples.
6. Fill zone fraction measures 1.1519 percent.
7. Halo ring holds 11623 object-form sig samples.
8. Halo ring fraction measures 0.5605 percent.
9. Far zone beyond thirteen pixels holds zero samples.
10. Glow spread extent matches legacy support exactly.

## Alignment attribution

1. Strip alignment removes 9100 band sig samples.
2. Band sig falls from 23989 to 14889 samples.
3. Alignment removes thirty-eight percent of band sig.
4. Scaled aligned fraction estimates 1.06 percent.
5. Residual sig matches no-effects positional baseline.
6. Excess over no-effects equals 0.96 percentage points.
7. Position shifts amplified by blur drive most excess.
8. Inherent compositing residuals stay near zero far out.

## Evidence

1. Script lives at `tools/typography-bench/sigdecompose.py`.
2. Object-form frames live in Phase 1T evidence.
3. Exact frames live in Phase 1R evidence.

## Verdicts per exit criterion

1. Decomposition measurement: PASS with three measured quantities.
2. Glow spread extent: PASS, far zone holds zero samples.
3. Positional attribution: PASS, alignment removes excess sig.
4. Exact Bold 1080p gate: PASS carried from Phase 1T.
5. Exact Bold 4K gate: PASS carried from Phase 1T.
6. Object-form RMS gate: PASS carried at 4.35.
7. Object-form fraction gate: FAIL at 1.71 percent.
8. Adoption: PENDING coordinate-contract or waiver decision.
