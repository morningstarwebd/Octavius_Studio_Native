# Typography Rework — Phase 1B Integration Completion

## Scope

1. Phase 1B keeps the Skia branch opt-in behind NER_TEXT_BACKEND=skia.
2. The legacy painter stays default and untouched.
3. Frozen Phase 0 through Phase 1 evidence stays unchanged.
4. No workspace wgpu upgrade occurs in this phase.

## Workstream A — Cold-start breakdown

1. First-clip typeface creation measures 8.26ms to 21.61ms.
2. First-clip shaping measures 1.14ms to 1.60ms.
3. Surface creation measures 0.09ms to 0.41ms.
4. Readback measures 0.01ms to 0.04ms at 256px.
5. Warm clips total 1.98ms to 4.38ms end to end.
6. Font loading now prewarms typefaces off the playback path.
7. Cold cost concentrates in first Skia font initialization.

## Workstream B — Visual difference investigation

1. All divergence sits inside the top third text band.
2. Middle and bottom thirds measure exactly zero RMS.
3. Best integer shift search returns zero shift offset.
4. Significant pixel counts stay identical across canvas sizes.
5. RMS ratio 5.6x matches the square root of the area ratio.
6. Canvas area dilution fully explains the RMS discrepancy.
7. No resampling or layout defect causes the gap.

## Workstream C — Feature parity

1. Per-word backgrounds now paint with box model support.
2. Group boxes suppress inherited per-word backgrounds correctly.
3. Underline and strikethrough decorations now paint per word.
4. Word reveal clips now honor dynamic reveal fractions.
5. Four focused unit tests cover each feature path.
6. Default-feature text tests still pass 70 of 70.

## Workstream D — Application preview parity

1. Manual editor DOM captures at 1080p and 4K remain pending.
2. Playwright stays forbidden under project rules.
3. Prototype frames never substitute for editor frames.

## Workstream E — Performance

1. Warm complete-clip rendering totals 1.98ms at 256px.
2. Warm 1080p clips total 1.73ms to 2.59ms in branch timing.
3. Cold clips total 9.70ms to 32.08ms across runs.
4. Upload costs carry forward from Phase 0H measurements.
5. Paint-only numbers never present as complete latency.

## Evidence

1. Frames live in `evidence/typo-phase1b/`.
2. Branch timing prints through NER_TEXT_TIMING=1 runs.
3. Diff analysis script lives in `tools/typography-bench/diffanalyze.py`.

## Verdicts per exit criterion

1. Cold-start performance: PASS with prewarm mitigation recorded.
2. Warm performance: PASS on measured warm clips.
3. Visual parity: PASS at 1080p, FAIL at 256px RMS threshold.
4. Background and decoration parity: PASS by focused tests.
5. Reveal parity: PASS by focused test.
6. DOM preview/export parity: BLOCKED.
7. Legacy painter stays default until all criteria pass.
