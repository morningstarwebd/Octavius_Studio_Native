# TXT-018 — End-to-end dependency map (traced in source, identity bd94dec79da9)

## Main authoring → export chain
```
User input (dock panels / horizontal bar / pickers / AI tools / import / presets)
  → updateDetails patch (engine/commands) → Clip.details bag (Record<string,unknown>)
  → localStorage acs_project_v1 (whole Project JSON, load verbatim)
  → export snapshot.ts: deepCopyDetails (1-level) + fonts[] rebuild-by-name
       + face expansion + URL sanitization + rational fps (fpsNum/fpsDen)
  → adapter: Tauri (rational preserved) | WS native-export-adapter (fps ROUNDED, no rational)
  → wire: protocol snapshot {clips.tracks, fonts[{name,ps,url}], fps...}
  → ner_runtime::run_export_job (pipeline.rs:176)
       preflight → asset preload → audio mix → build_font_store (HTTP/cache/bundled)
       → EvaluationEngine::evaluate per frame (rational frame_time_ms)
            eval clip → build_text_render_ir (text_render_ir/builder.rs:415)
                     → second details read: parse_word_data + layout + resolve_word_box
                     → EvaluatedTypography (clip_eval/typography.rs)
                     → animation_eval anim_* AND gallery::evaluate_dynamic (BOTH)
            → render-graph RenderNode::Text (verbatim clone)
            → render_text CPU rasterizer (ab_glyph char-by-char; GPU path uploads same raster)
       → encode: ffmpeg libx264 pipe (default) | native-h264 opt-in → Mp4Muxer
       → ffprobe validate (streams/duration) → atomic promote
```

## Preview branches (divergent by construction)
- TS dock: CaptionPreview own renderer (panel-width wrap, per-word maps) — NOT export path.
- TS anim tiles: calculateTextStyles + computeFrameBasedStyle wall-clock RAF — NOT playhead.
- Native preview library: octavius-playback evaluate_scene (measurer=None heuristic) / render_monitor (font-store measurer, 0.5× raster while playing) → TimelineRenderer/RenderPipeline (same render_text) → Tauri PNG-base64-to-WebView | opt-in Win32 HWND wgpu surface. No octavius-app caller found for PreviewRenderContext (library/tests only).
- GPUI shell: thumbnail extractor stills; NO text raster path.

## Font supply chain (parallel, name-based)
```
details.fontFamily/fontUrl (bag) ──fontUrl IGNORED by export Rust (no IR field, zero reads)
project.fonts registry + FONT_DEFINITIONS ──snapshot.ts rebuilds fonts[] BY NAME
  (first-wins dedup, extension-only sanitization, derived-URL guessing, face expansion labels)
  → protocol Font{name,ps,url} → build_font_store: bundled Inter/JetBrains bypass
      else HTTP GET (10s/req, 300s store deadline) + URL-hash disk cache
      → registration keys INFERRED FROM NAMES → lookup chain → Inter fallback (warn-once)
Browser: @fontsource CSS faces + loadFonts FontFace (400/normal descriptors always)
      + boot Regular-only → UA matching/synthesis (independent approximation)
```

## Animation chains (three, only one playhead-pure in Rust)
- TS tiles: RAF wall-clock computeFrameBasedStyle (gallery 12 keys animate; corpus names {}).
- TS CSS path: computeAnimationStyle — dead, no caller.
- Rust template: word_animation frame-quantised (23 keys) — reachable ONLY via legacy details.animation shape.
- Rust gallery ×2 producers (animation_eval + gallery::evaluate_dynamic) both fold in renderer (double-apply structural).
- Applier writes gallery shape (animations.in.name=corpus) → gallery alias None → STATIC in native path (routing qualifier on D10).

## Key single-points / risks
- `Clip.details` untyped bag: two Rust readers (IR builder + typography_eval) with different key coverage (embedded words[].fontSize/fontFamily IR-only; stops[] unread both sides; layoutMode breakMode-family unread TS+Rust).
- snapshot.ts fonts[] rebuild is the ONLY export font supply; clip fontUrl dead on export path.
- WS adapter fps rounding is the only rational-loss hop (Tauri path preserves).
- render_text is the single pixel producer for native preview+export; TS dock/tiles are separate renderers (parity is empirical, never structural).
