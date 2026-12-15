# Typography Rework — Phase 1 Skia Application Integration Spike

## Scope

1. Phase 1 adds an opt-in Skia paint branch inside export rendering.
2. The legacy ab_glyph painter stays default and untouched.
3. Env var NER_TEXT_BACKEND=skia selects the new painter.
4. Feature skia-paint gates all new production code.
5. No workspace wgpu upgrade occurs in this spike.
6. GStreamer and composition pipelines stay unchanged.
7. Phase 0 through 0H evidence stays unchanged.

## Implementation

1. FontStore now retains raw font bytes per resolved key.
2. Bundled Inter bytes serve unresolved families as fallback.
3. rustybuzz shapes each word with variation coordinates.
4. ttf-parser supplies outlines for strokes at the same instance.
5. Skia variation-cloned blobs paint fills and gradients.
6. A thread-local cache reuses raster surfaces across clips.
7. A thread-local cache reuses typefaces across words.
8. Executor upload into wgpu 0.19 stays unchanged.

## Validation results

1. Default-feature text tests pass with 70 passed and 0 failed.
2. The 256px monster frame diverges at RMS 16.03.
3. The 1080p monster frame diverges at RMS 2.85.
4. Significant pixels stay identical at 14916 in both sizes.
5. Cold Skia paint measures 32.08ms on the first clip.
6. Warm Skia paint measures 2.59ms on the second clip.
7. Baseline frames and Skia frames share composition and layout.
8. Skia glyphs render cleaner with real bundled weight faces.

## Known limitations

1. Per-word box backgrounds skip in the Skia branch.
2. Underline and strikethrough skip in the Skia branch.
3. Reveal wipes skip in the Skia branch.
4. Shadow blur uses stamp approximation without filtering.
5. Baseline offsets differ slightly from the legacy painter.
6. Editor DOM preview parity stays unmeasured at 1080p and 4K.
7. Animated playback pacing stays unmeasured in the editor.

## Evidence

1. Frames live in `evidence/typo-phase1/`.
2. Harness source lives at `tools/typography-bench/src/bin/skia_wgpu_e2e.rs`.
3. Production seam lives in `text_renderer/skia_paint.rs`.

## Decision inputs

1. The export path paints correctly through Skia today.
2. Warm paint latency fits the 60 FPS budget at 1080p.
3. Cold-start cost needs warmup work before adoption.
4. Editor preview evidence remains the missing gate item.
