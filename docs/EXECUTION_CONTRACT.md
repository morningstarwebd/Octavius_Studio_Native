# Execution Contract (source-backed, current checkout)

Single coordinated adoption: donor algorithms plug into the existing
pipeline. No second editor, graph, renderer, or exporter.

## Actual paths (verified in source)

- Export job: `rust/export/crates/runtime/src/job.rs:786-833`
  (`analyze_project_requirements` vs `CapabilityRegistry::gpu/cpu_supported`
  → `preferred_backend` → `RenderPipeline::with_backend`). If GPU cannot
  cover a required kind, the pipeline is forced to CPU (`Backend::Cpu`) and
  the reason is logged. No backend can cover → export fails loudly.
- Render: `rust/export/crates/renderer/src/pipeline.rs:24-106,194-...`
  GPU-first, CPU-fallback. GPU = build `RenderGraph` → `wgpu` execute →
  readback; any GPU failure falls back to CPU `TimelineRenderer` per frame.
- Preview (desktop): native render loop pixels via
  `apps/editor-ui/.../player/native-preview-overlay.ts` +
  `scene/native-preview-surface.tsx`, clips through `player/items/video.tsx` →
  `render/gpu-video-wrapper` (browser GL preview path documented in
  `renderer/src/lumetri.rs`, `grading.rs`). Preview and export do NOT share
  a backend by assumption — verify per feature.
- Effect dispatch (CPU): `renderer/src/lib.rs` match on `effect.kind`
  (blur/adjust → Batch A warp arms → Batch B/C arms). GPU distort/looks:
  `gpu/src/executor.rs` generic CSS-FX body (`executor.rs:6634+`) driven by
  packed `fx_*` params.

## Extension contract (per feature)

1. Stable ID + definition (TS `video-effects.ts` → generated Rust registry).
2. Canonical serializable params + defaults (`evaluation/src/types.rs`
   `EffectParams::from_browser`; animation resolved in `effect_eval.rs`).
3. Registered implementation for the right family (single-frame pixel op,
   2-frame transition, matte/motion temporal, PCM audio) — no forced
   `process(image)->image` uniformity.
4. Explicit backend capability + fallback (see `BACKEND_CAPABILITY.md`).
5. Tests on the real path (kernel unit + CPU dispatch + preview/export
   integration where applicable).

## Boundary rules

- Time: `octavius-compat/time.rs` (`ms_to_tick`, `clip_local_to_media_tick`).
- Pixels: `octavius-compat/pixels.rs` + `evaluation` adapters; kernels never
  mix sRGB-u8 straight-alpha with donor linear-f32 premult inline.
- Donor math lives in `renderer/src/vendor/` with source path + lines,
  adaptation diff, license, tests. Zero `use filmcraft_*` outside that dir.
