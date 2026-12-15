# Typography Rework — Phase 1L Preview Scaling Correction

## Scope

1. Phase 1L keeps the Skia branch opt-in.
2. The legacy painter stays default throughout.
3. Frozen fixtures and thresholds stay unchanged.
4. No image-processing compensation enters the comparison.

## Preview chain findings

1. Sequence canvas measures 1920 by 1080 pixels.
2. Preview raster runs at Full scale when parked.
3. The blit canvas backing equals sequence times DPR.
4. Display DPR measures 1.25 on this machine.
5. Monitor CSS box measures 711 by 400 pixels.
6. Screenshot clip scale reaches 4.22 at native DPR.
7. Emulated DPR 1.0 makes backing equal sequence size.
8. Buffering pill overlays contaminate late captures.

## Corrected capture results

1. Editor versus legacy measures RMS 8.29 at native pixels.
2. Editor versus Skia measures RMS 6.52 at native pixels.
3. Editor versus legacy measures RMS 7.78 at presentation size.
4. Editor versus Skia measures RMS 5.92 at presentation size.
5. Background regions stay near zero RMS in all pairs.
6. Ink overlap RMS stays near 60 to 100 across pairs.

## Evidence

1. Frames live in `evidence/typo-phase1l/`.
2. Phase 1K frames stay preserved beside them.
3. Capture harness lives in `tools/typography-bench/capture_aligned.mjs`.

## Verdicts per exit criterion

1. Preview scaling diagnosis: PASS.
2. Backing correction: PASS by DSF 1.0 capture.
3. 1080p native editor parity: FAIL above 6.0.
4. 1080p presentation parity: FAIL legacy, PASS Skia.
5. Genuine 4K parity: PASS carried from Phase 1K.
6. Legacy painter stays default until 1080p passes.
