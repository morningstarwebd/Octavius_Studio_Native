# Typography Rework — Phase 1E Aligned Scene Parity

## Scope

1. Phase 1E changes no renderer behavior.
2. Phase 1E aligns one snapshot across editor and export.
3. Phase 1E preserves all Phase 0 through 1D evidence.
4. The legacy painter stays default throughout.

## Aligned scene

1. One snapshot file drives editor seed and export render.
2. Background color matches at #102030 on both surfaces.
3. Canvas matches at 1920 by 1080 on both surfaces.
4. Latin clip carries weight 700 with stroke, shadow, and glow.
5. Transform Y is absolute from top on both surfaces.
6. Devanagari export coverage stays a separate known gap.
7. Editor boot seeding uses pre-document storage injection.

## Results

1. Editor versus legacy export measures RMS 13.04 full frame.
2. Editor versus Skia export measures RMS 14.36 full frame.
3. Best integer shift stays near zero at minus 6, minus 1.
4. Export word gap widens beyond the editor space width.
5. Glyph shapes match while word spacing diverges.
6. Skia versus legacy export measures RMS 11.53 at 1080p.
7. DOM divergence exceeds Skia-to-legacy divergence.
8. The 4K editor capture exists without a 4K export frame.

## Evidence

1. Frames live in `evidence/typo-phase1e/`.
2. The shared snapshot lives beside the frames.
3. Capture harnesses live in `tools/typography-bench/`.

## Verdicts per exit criterion

1. Aligned capture pipeline: PASS.
2. DOM versus legacy parity: FAIL on word-gap layout.
3. DOM versus Skia parity: FAIL on word-gap layout.
4. Skia versus legacy export parity: FAIL at RMS 11.53.
5. Four-K parity: BLOCKED without a 4K export frame.
6. Production adoption stays unapproved.
