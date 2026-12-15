# Typography Rework — Phase 0C Addendum

## Scope

1. Phase 0C changes no production code.
2. Phase 0C keeps the current renderer as control.
3. Phase 0C fetches one OFL Devanagari font only.
4. Phase 1 stays blocked behind fetch approvals.

## Bundled Devanagari font

1. The font file measures 641944 bytes in `tools/typography-bench/fonts/`.
2. The SIL Open Font License 1.1 text sits beside the font file.
3. ttf-parser reports a variable font with two axes.
4. The wght axis spans 100 to 900 with default 400.
5. The wdth axis spans 62.5 to 100 with default 100.
6. TYPO-F08, TYPO-F09, and TYPO-F10 show zero missing glyphs.
7. Weight 700 variation renders visibly bolder strokes.
8. System Nirmala stays test-only and never enters the repo.

## Equivalent workload results

1. Both painters now consume identical shaped glyph runs.
2. Faces parse once before all timing samples start.
3. TYPO-F01 tiny-skia averages 5.18ms with p95 at 7.01ms.
4. TYPO-F01 stamp paint averages 0.28ms with p95 at 0.42ms.
5. TYPO-F03 tiny-skia averages 5.05ms with p95 at 6.44ms.
6. TYPO-F03 stamp paint averages 0.50ms with p95 at 0.81ms.
7. Per-glyph path rebuilds dominate the tiny-skia cost.
8. Path caching must precede any production paint decision.
9. TYPO-F06 gradient paint averages 6.49ms per frame.
10. TYPO-F07 stroke paint averages 6.46ms per frame.
11. The 60-frame animation loop averages 0.89ms per frame.
12. Frame 35 shows word overlap from prototype advance math.

## Evidence

1. Results live in `evidence/typo-phase0c/bench-results2.json`.
2. Frames live beside the results file in the same folder.
3. Phase 0 and Phase 0B evidence stays unchanged.

## Pending approvals

1. Step one (font) completes with this addendum.
2. Step two (Skia) needs explicit fetch approval.
3. Step three (CanvasKit) needs a concrete browser question.
4. Step four (Vello) needs a wgpu impact report first.
5. Editor captures at 1080p and 4K remain manual work.
