# TXT-018 — Full feature inventory (source-audited at identity bd94dec79da9)

Scope: every Text/Subtitle component found in source. Evidence: Audit A (TS),
B (Rust IR), C (animation), D (fonts), E (export/native) —
`evidence/TXT-018-AUDIT-{A,B,C,D,E}-*.md`. Classifications per dimension are in
`TXT-018_DISCREPANCY_MATRIX.md`; this inventory is the coverage checklist.

## 1. Authoring surfaces (TS)
- Dock panels: SubtitleEditPanel (per-word vs global routing), TextPropertiesPanel, Format/Spacing/Layout/Colors/Background/Effects/Animations/Presets sections, horizontal-bar editors (basic-text/basic-caption + clip-compat), floating pickers (font-family, text/caption preset, animation).
- Caption creation: header.tsx auto-captions (shorthand effects shape), caption-clip-factory, import paths (caption-import test family).
- AI tools: caption-tools/text-tools writers (whole-details dispatch).
- Timeline: selection/multi-selection (TXT-009/010 fixes), drag session (DI-injected router).

## 2. Canonical property families (details bag, `Clip.details: Record<string,unknown>`)
Typography (text, words[], lineBreaks, fontSize/Family/Url/Weight/Style, letterSpacing, wordSpacing, lineHeight, textAlign, textTransform, decorations); Fill (color, active/appeared/fill/keyword colors (native-only readers), textGradient {type,colorA,colorB,angle,gradient,stops[]}); Box (boxBackgroundEnabled/boxColor/boxPaddingX/Y/boxOpacity/boxStyle/boxGradient*/boxBlur/boxBorder*/boxRadius*/boxShadow2, legacy containerPadding*/padding/backgroundColor/borderWidth/borderColor/boxShadow/glow); Effects (effects.shadow/glow/stroke/outline {enabled,layers[]}, legacy flat fallbacks); Per-word (wordColors/Weights/Styles/Decorations/Sizes/LetterSpacings/WordSpacings/Opacities/FontFamilies/TextTransforms/TextAligns/Gradients, wordShadows/Glows/Strokes/Outlines/Backgrounds, wordXs/Ys/Rotations/Scales); wordBehavior {mode, layoutMode, breakMode, isolatePower, balance, breakRowScale, activeWordColor, highlightBackground, inactiveWordOpacity, activeTypography}; Animations {in:{name,direction},out,loop} + animDurationMs/perWordStaggerMs/impactIntensity/motionVariability/animatedWordIndices + legacy animation/animationDuration; Fonts registry (project.fonts FontData{name,postScriptName,url}); Transform (clip.transform canonical incl opacity — duplicate details.opacity carrier exists).

## 3. Resolvers/renderers (TS)
- Player resolver calculateTextStyles (player/styles/part_01.ts) — callers: dock + anim tiles ONLY (no TS monitor renderer; calculateMedia/ContainerStyles dead exports).
- Dock CaptionPreview (own word-row renderer, per-word maps, fitScale wrap-by-panel).
- Shared caption-box-style (canonical padding TXT-016, opacity fold), caption-layout (align), per-word-effects normalize.
- Animation: computeFrameBasedStyle (14 names + default {}), CSS keyframe maps (37+7 keys, dead computeAnimationStyle), clip-property keyframe engine (pure, WASM easing), lib/animation core (contracts, unwired to text).
- Tiles: animation cards ×2 (RAF, 12 gallery keys), preset canvas tiles (9 linear cases), floating picker CSS/webp tiles, R5/R6 preset pickers (DOM tiles).

## 4. Persistence/serialization
- localStorage acs_project_v1 whole-Project JSON (editor-storage.ts; load verbatim, no per-key sanitization except fonts/display repair).
- Export snapshot: deepCopyDetails (1-level), fonts[] rebuild-by-name + face expansion + URL sanitization, rational fps fields, WS adapter rounds fps (Tauri preserves).
- Snapshot validator (KNOWN_ANIMATION_KINDS 13), feature registry (Coverage::Unsupported unregistered).

## 5. Rust evaluation (rust/export/crates/evaluation)
- text_render_ir: builder (single details reader for IR), types, typography mapper, validation, consumption matrix, parity matrix.
- typography_eval: SECOND details reader (parse_word_data index maps; embedded words[].fontSize/fontFamily ignored), layout (caption manual-break vs plain greedy-wrap), word_box (group box), builder (layoutMode break).
- clip_eval/typography: IR→EvaluatedTypography, glyph-shadow first() stamp vs all-layers preserve.
- word_animation (template evaluator 23 keys, frame-quantised), animation_eval (gallery, 32 aliases), typography/animation/gallery (second gallery producer, 3D degraded).
- text_renderer: render_text CPU raster (ab_glyph char-by-char, faux bold/italic, dilation strokes, box-blur glow, glyph-center gradient), font_store (name-keyed lookup chain, Inter fallback), bundled Inter/JetBrains.

## 6. Native consumption (rust/export + engine + apps)
- render-graph Text node verbatim → renderer CPU clips.rs / gpu executor (CPU raster upload) → muxer ffmpeg libx264 (default) / opt-in native-h264 → ffprobe validate → atomic promote.
- Runtime daemon WS (legacy) + ner_runtime run_export_job (canonical in-process).
- Preview: octavius-playback render_monitor/PreviewRenderContext (library-complete; no octavius-app caller found) → Tauri commands PNG-base64 WebView or opt-in Win32 HWND surface. GPUI shell: no text raster path (thumbnail stills only).
- Fonts: build_font_store HTTP download+URL-hash cache; bundled bypass; preview projection.rs synthesizes from fontUrl (deduped last).

## 7. Test assets
- TS: 362 test files in dir (4016 tests); text-relevant 26+animation suites (named in Audit A/C).
- Rust ner-evaluation: 381 lib tests (txt013/015/016/017 pinned); integration-tests incl caption_template_suite_resolves (62 goldens), typography_e2e (real MP4), certification (artifact hashes — FAILING, see matrix), e2e_export (8), muxer export_formats (4), ner-runtime phase/parity real-file tests.
- Golden corpus: specs/canonical-text-schema (31 templates / 62 samples, settled-frame only).
