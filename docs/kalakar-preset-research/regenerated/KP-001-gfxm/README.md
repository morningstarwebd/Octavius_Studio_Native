# KP-001 "GFXM" — Octavius recreation

Native recreation of the Kalakar preset in `presets/KP-001-gfxm/`, built with
Octavius's own caption-template system (not a copy of the research JSON).

- **Template**: `kalakar-gfxm` in
  `apps/editor-ui/src/features/editor/data/caption-templates.ts`
- **Render**: `octavius-render.png` — real CPU pipeline
  (`TimelineRenderer::render_frame`) at 1080×1920 with Anton + Libre Bodoni
  loaded into a `FontStore`. Words: `debug SESSIONS DRAG on` (the two middle
  words are power words, as in the source demo).

## What was added to Octavius for this preset

- `softFocus` caption animation (TS gallery + Rust evaluator): fade + defocus
  blur + scale settle, calibrated to the source mid-state
  (opacity .368 / blur 5.78px / scale .916).
- `ActiveTypography.textTransform` / `.gradient`, expanded by
  `buildTemplateDetailsPatch` into the existing `wordTextTransforms` /
  `wordGradients` detail maps both renderers already consume.
- Optional `opacity` on template glow effects (default 1, unchanged for
  existing templates) — needed for the source's 40px @ 25% soft halo.
- Libre Bodoni registered in `font-definitions.ts` (Anton already existed).

## Bug found by this recreation

`composite_colorized_mask_at` (`rust/export/crates/evaluation/src/text_renderer/blur_raster.rs`)
multiplied the byte-space composite by 255 a second time, saturating every
glow/shadow pixel over an opaque destination to the full layer color
(a 25% white glow painted solid white). Fixed + regression test
`colorized_mask_blends_over_opaque_destination`.

## Approximations vs source

- Gradient is computed over the whole caption block in Octavius, not per
  word (CSS `background-clip: text` in the source). `SESSIONS` reads
  yellow-orange top→bottom; `DRAG` sits lower in the block so it lands
  deeper in the ramp.
- Glow radius goes through Octavius's caption clamp (`min(blur,14) ×
  intensity` = 28px here, dual-pass ×0.4), matching Preview behavior.
- Exact source easing/duration unknown (research pack marks them unknown);
  `softFocus` uses 400ms.
