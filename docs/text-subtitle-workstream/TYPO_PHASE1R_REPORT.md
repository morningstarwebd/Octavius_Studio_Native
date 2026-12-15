# Typography Rework — Phase 1R Correction and Effects Fix

## Scope

1. Phase 1R keeps the Skia branch opt-in.
2. The legacy painter path stays unchanged.
3. Frozen fixtures and thresholds stay unchanged.
4. Phase 1R corrects Phase 1P and Phase 1Q conclusions.
5. Historical Phase 1K numbers stay preserved unmodified.

## Correction of record

1. Phase 1K legacy Bold frames render Inter Regular glyphs.
2. The old harness never sets a painter font store.
3. Legacy fallback resolves to bundled Inter Regular only.
4. Legacy synthetic-bold stamps thicken Regular glyphs instead.
5. Skia fallback resolves closest bundled weight 700 bytes.
6. Phase 1K compares Regular faux-bold against real Bold.
7. Phase 1P attribution percentages measure that mismatch.
8. Phase 1Q effects amplification conclusion stands withdrawn.
9. Advance contract code facts from Phase 1Q stand.

## Exact fixture re-measure

1. Exact 1080p fixture measures RMS 4.72 harness units.
2. Exact 1080p significant fraction measures 0.7304 percent.
3. Exact 4K fixture measures RMS 2.36 harness units.
4. Exact 4K significant fraction measures 0.1826 percent.
5. Both exact results pass the frozen 6.0 threshold.
6. Skia exact-frame hash matches Phase 1K hash identically.
7. Current legacy hash differs from Phase 1K legacy hash.
8. Array-form fixture effects parse to zero layers.
9. The IR reader expects object-form effect entries only.
10. Exact fixture effects stay inert on both painters.

## Skia defects fixed

1. N32 premul readback bytes carry B,G,R,A order.
2. The composite loop reads bytes as R,G,B order.
3. Colored Skia output swaps red and blue channels.
4. Phase 1R maps readback channels through ORDER [2, 1, 0].
5. Mask filters on text blobs emit zero halo pixels.
6. Image filters on text blobs emit zero halo pixels.
7. Phase 1R adds `draw_blurred_blob` temp-image passes.
8. Glow and shadow now render through blurred temp images.
9. Fractional glyph origins stay preserved through effects.
10. The legacy painter path receives zero changes.

## Object-form effects check

1. Object-form Bold effects measure RMS 5.16 after fix.
2. Object-form RMS passes the frozen 6.0 threshold.
3. Object-form significant fraction measures 2.1731 percent.
4. The fraction exceeds the frozen 1.0 percent gate.
5. Skia glow halo renders visibly weaker than legacy.
6. Legacy box-blur masks spread halo wider than Skia.
7. The residual reflects blur model differences only.
8. No glyph shape defect appears in either crop.

## Evidence

1. Frames live in `evidence/typo-phase1r/`.
2. Channel mapping lives in `skia_paint.rs` composite loop.
3. Blurred blob helper lives in `skia_paint.rs`.
4. Tests `glow_paints_halo_outside_glyph` pass in this run.
5. All six Skia painter tests pass in this run.
6. Default suite shows 423 passed and 1 pre-existing failure.
7. The failing probe lives outside this phase change set.

## Verdicts per exit criterion

1. Phase 1P attribution validity: WITHDRAWN as Bold evidence.
2. Phase 1Q amplification conclusion: WITHDRAWN from record.
3. Exact 1080p Bold gate: PASS at RMS 4.72.
4. Exact 4K Bold gate: PASS at RMS 2.36.
5. Object-form effects RMS gate: PASS at RMS 5.16.
6. Object-form fraction gate: FAIL at 2.1731 percent.
7. Fractional origin preservation: PASS through effects passes.
8. Adoption: PENDING user decision on residual fraction.
