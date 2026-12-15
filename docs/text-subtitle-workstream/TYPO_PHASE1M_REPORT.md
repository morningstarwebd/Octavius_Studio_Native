# Typography Rework — Phase 1M 1080p Differential Attribution

## Scope

1. Phase 1M changes no production code.
2. Phase 1M keeps the Skia branch opt-in.
3. Frozen fixtures and thresholds stay unchanged.
4. Legacy painter stays default throughout.

## Method

1. Legacy export passes through a simulated presentation chain.
2. The chain downsamples to 711 by 400 then upsamples back.
3. Skia export passes through the identical chain.
4. Editor capture compares against both chain outputs.
5. All RMS values use native 1920 by 1080 pixels.

## Findings

1. Resampling alone costs RMS 2.75 on legacy pixels.
2. Editor versus legacy measures RMS 8.29 native.
3. Editor versus resampled legacy measures RMS 7.16.
4. Skia versus legacy measures RMS 8.99 native.
5. Skia versus resampled legacy measures RMS 8.19.
6. Both resampled measures RMS 7.07 for Skia versus legacy.
7. Editor versus resampled Skia measures RMS 5.33.
8. Background RMS stays near zero in export pairs.

## Attribution

1. Editor-versus-legacy carries a pre-existing presentation gap.
2. Texture conversion and resampling explain part of that gap.
3. A residual near 7.16 remains after resampling match.
4. Skia-versus-legacy carries a genuine raster difference.
5. Matched resampling leaves 7.07 RMS on Skia pairs.
6. Skia matches the presented editor image within threshold.

## Evidence

1. Frames stay preserved under Phase 1K and 1L folders.
2. Analysis script lives at `tools/typography-bench/chainanalyze.py`.
3. Frozen aligned snapshot stays unchanged from Phase 1E.

## Verdicts per exit criterion

1. Resampling attribution: PASS by chain simulation.
2. Editor-versus-legacy 1080p: FAIL above 6.0 matched.
3. Skia-versus-legacy 1080p: FAIL above 6.0 matched.
4. Editor-versus-Skia presentation: PASS at RMS 5.33.
5. Genuine 4K parity: PASS carried from Phase 1K.
6. Legacy painter stays default pending adoption decision.
