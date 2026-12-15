# Typography Rework — Phase 1U Mask-Origin Snapping Experiment

## Scope

1. Phase 1U keeps the Skia branch opt-in.
2. The legacy painter path stays unchanged.
3. Frozen fixtures and thresholds stay unchanged.
4. Phase 1U tests mask-origin snapping only.
5. Fill positioning stays fractional throughout.

## Experiment variants

1. Variant one snaps bounds origins by floor arithmetic.
2. Variant one measures objfx fraction 1.81 percent.
3. Variant two snaps pen origins to integers.
4. Variant two measures objfx fraction 1.76 percent.
5. Fractional masks measure objfx fraction 1.71 percent.
6. Both snapping variants worsen the fraction gate.
7. Phase 1U reverts snapping completely after measurement.
8. Fractional mask code returns to Phase 1T state.

## Residual attribution

1. Shaped advances differ from per-character advances by design.
2. Text word positions diverge up to three pixels.
3. Blurred halo derivatives amplify position shifts strongly.
4. Antialias coverage methods differ between painters independently.
5. Snapping origins cannot correct shaped position differences.
6. Fraction gate needs near-exact legacy position replication.
7. Position replication contradicts shaping preservation constraints.
8. No tested variant passes the 1.0 percent gate.

## Acceptance results

1. Exact Bold 1080p measures RMS 4.75 and fraction 0.75 percent.
2. Exact Bold 4K measures RMS 2.37 and fraction 0.19 percent.
3. Object-form effects measure RMS 4.35 after revert.
4. Object-form fraction measures 1.71 percent after revert.
5. Glow halo unit test passes after revert.
6. All seven Skia painter tests pass after revert.
7. Exact fixture results match Phase 1T measurements.

## Evidence

1. Variant measurements appear in this report only.
2. Final fractional code lives in `skia_paint.rs`.
3. Phase 1T frames stay preserved under prior folders.

## Verdicts per exit criterion

1. Exact Bold 1080p gate: PASS at RMS 4.75.
2. Exact Bold 4K gate: PASS at RMS 2.37.
3. Object-form RMS gate: PASS at RMS 4.35.
4. Object-form fraction gate: FAIL at 1.71 percent.
5. Glow halo regression: PASS by unit test.
6. Existing Skia tests: PASS seven of seven.
7. Snapping experiment: FAIL, reverted after measurement.
8. Adoption: PENDING waiver or constraint revision decision.
