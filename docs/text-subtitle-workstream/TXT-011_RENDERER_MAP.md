# TXT-011 — Renderer Map (text/caption fidelity trace)

Investigation only; no application code changed. All paths repo-relative to
`D:\Octavius_Studio_Native`. Verdicts and evidence references are in
TXT-011_DISCREPANCY_MATRIX.md; fixtures in TXT-011_TEST_FIXTURES.md.

Pipeline under trace:

```
Preset definition (caption-templates.ts / TEXT_PRESETS)
  -> applied clip properties (buildTemplateDetailsPatch / text-preset applyPreset)
  -> TS preview components (R1 dock, R2 resolver, R3 animation cards, R4/R5/R6 thumbnails)
  -> export snapshot (render/export/snapshot.ts -> ExportSnapshot)
  -> Rust evaluation (TextRenderIR single reader -> typography layout -> animation)
  -> Rust rendering (text_renderer CPU raster, wgpu frame graph)
  -> encoder (ffmpeg libx264 default / native-h264 opt-in) -> MP4
```

---

## Stage 0 — Boundary: TS clip → export snapshot → Rust

- `apps/editor-ui/src/features/editor/render/export/snapshot.ts:171-179`:
  clips copied with **full details preserved** — `details:
  canonicalizeClipMasks(canonicalizeCropDetails(deepCopyDetails(c.details)))`
  (deep copy; crop/mask canonicalisation only). `transform` spread-copied.
  Fonts list derived from `details.fontFamily` + `wordFontFamilies` values
  (:289-291).
- Rust side: `ner-protocol ExportSnapshot` → `ner-snapshot ProjectState`,
  `Clip { details: HashMap<String,Value> }` — the details bag crosses
  **untyped and verbatim**; no field-level schema enforcement at the boundary.
- Native preview reaches the same state via
  `octavius-playback` `project_to_state` (details preserved).
- **Survives:** every details key (typography, box*, effects layers,
  animations, per-word maps, wordBehavior, lineBreaks). **Transformed:**
  crop/mask canonicalisation in snapshot writer; safeTrim clamps display
  windows. **Dropped:** nothing observed at this boundary. Risk is therefore
  downstream: each Rust consumer re-reads the bag with its own defaults
  (see R7), and unknown/misspelled keys are silently ignored everywhere.

## Stage 1 — Preset definition → applied properties

Definitions: `data/caption-templates.ts` (31 `CaptionTemplate`,
`caption-template-types.ts`); text presets separate (`TEXT_PRESETS` ×14 +
`NONE_PRESET`, legacy-shaped).

Applier (captions): `data/caption-template-apply.ts`
`buildTemplateDetailsPatch(template, words?) :28`, applied by
`applyCaptionTemplate :320`. It writes the canonical bag the spec fixture
records verbatim (TXT-006 regeneration sequence), including:

- Typography: `fontWeight ??400`, `lineHeight ??1.2`, `letterSpacing`
  `"normal"` or `"<n>px"`, `textTransform ??"none"`, `fontStyle ??"normal"`;
  `fontSize` written only from template (all 31 declare it).
- Effects: authored `layers[]` win; shorthand expands to one layer;
  glow `blur ?? radius ??18`, `intensity ??1`, `spread ??0`, `opacity ??1`;
  stroke/outline `width<1` treated as fraction of `fontSize ??120`;
  absent kinds → `{enabled:false,layers:[]}`; legacy neutralisers written
  (`boxShadow/glow:null`, `borderWidth:0`, `borderColor:"transparent"`,
  `backgroundColor/background:"transparent"`).
- Box: `boxOpacity = layout.boxOpacity ?? 0.8`; `boxStyle:"solid"` always;
  `boxRadius ??8` (separate legacy `borderRadius ??0`);
  `boxPaddingX/Y = containerPadding ?? 16/8` while `containerPaddingX/Y ??0`
  are **also** written — two padding systems coexist in every applied clip.
- Animation: canonical `animations{in:{name},out:null,loop:null}` +
  `animDurationMs ??200` + `perWordStaggerMs ??0`.
- Per-word: all `word*` maps cleared, then `activeTypography` expanded for
  `is_keyword||is_power` words only when caller supplies `words`.

Applier (text presets): `text-preset-picker.tsx applyPreset :149` — writes
`boxOpacity:1` hardcoded, `fontWeight:"bold"`, stroke width raw, shadow
coordinates divided by 8.

## Stage 2 — TypeScript preview renderers

### R1 — Dock `CaptionPreview` (Subtitle panel mini-preview)

File: `panels/caption-preview.tsx` (+ `render/shared/caption-box-style.ts`,
`render/shared/caption-layout.ts`, `panels/utils/per-word-effects.ts`).

- Input: full `details` bag + `words[]`/`lineBreaks` from clip.
- Font: `details.fontSize ?? 64`, scaled `round(fontSize * scale)`,
  `scale = min(1, containerWidth/800)` (panel-dependent!); lineHeight
  `"normal"→1.2`, else `parseFloat||1.2`; per-word spans force
  `lineHeight:"normal"`. Family from resolver default `Inter`; no font
  loading here (inherits globally registered faces; re-measures on
  `document.fonts.ready`).
- Layout: flex rows from `lineBreaks` (no breaks → single row), flex-wrap
  inside panel width, `fitScale` zoom-to-fit transform on overflow;
  `wordSpacing` **value never applied** (gap is `0px` if >0 else `2px`);
  alignment via `resolveLineAlignment` (first per-word align wins, else
  `textAlign ?? "center"`).
- Background: shared `buildCaptionBoxStyle` — solid opacity folded via
  `applyOpacityToColor`; **gradient stops ignore opacity**; glass =
  `rgba(255,255,255, opacity*0.15)`; single `boxShadow2` shadow; backdrop
  blur `max(blur,12)` for glass. Defaults mirror Rust (opacity 0.8, pad
  16/8, radius 8). Line-level modes (`stackedLines|doubleLine`) reduce
  container style — but spread order leaves `calculateTextStyles`
  padding/background in place (defect D8).
- Stroke/outline: global via R2 single slot (stroke wins); per-word first
  enabled layer only, outline as transparent-fill wrapper span (per-word
  stroke+outline can coexist here, unlike global).
- Shadow/glow: **all layers**, shadow opacity `??0.5`; glow
  `r = min(blur,14)*intensity + spread`, two passes `r` and `r*0.4`,
  **unscaled** by panel `scale`. Per-word effects replace (not merge with)
  global stack when present for that word.
- Per-word: colors/weights/styles/sizes(gradients/backgrounds incl. per-word
  box with opacity `??0.8`, padding `??4/8`, radius `??4`; per-word box
  shadow opacity **not folded**); `is_power/is_keyword` flags ignored
  (only maps matter); inter-word spacing value ignored.
- Animation: **none** (static; no playhead/RAF/CSS animation reads).
- Output: fluid panel pixels (~800px design width × panel height 120–200px
  clamp), not clip-space 1920×1080.

### R2 — Player style resolvers (`calculateTextStyles`, `calculateContainerStyles`)

File: `player/styles/part_01.ts:142`, `part_02.ts:6`. Consumers found:
`calculateTextStyles` → only R1 (base style) and R3 (cards);
`calculateContainerStyles` → **no live consumer found** (dead-ish; transform/
container logic exists only there). No TS Program-Monitor text renderer
exists — the monitor is the native surface (R7) or black (`no-shell`).

`calculateTextStyles` key behaviour:

- Defaults: `fontFamily||"Inter"`, `fontWeight||"normal"`,
  `lineHeight||"normal"`, `letterSpacing||"normal"`, `fontSize||"16px"`,
  `color||"#000000"`, `textAlign||"left"`, `maxWidth = maxWidth||width||600`.
- Shadow: all `effects.shadow` layers, opacity `??0.5`; else legacy
  `boxShadow` single. Glow: `r = blur*intensity + spread` (**no clamp**),
  two passes `r`, `r*0.5`; else legacy glow `blur??18`, color `#c4b5fd`.
- Stroke/outline: **first enabled layer only; single CSS slot — stroke
  wins, outline only if no stroke**; `outline.offset` never read.
- Box: same defaults as R1 (opacity `??0.8`, pad 16/8, radius 8 corners,
  glass `×0.15`); gradient box ignores opacity; `boxShadow2` **not read**.
  Text gradient uses `background-clip:text` with `drop-shadow()` filter
  stack instead of `text-shadow` (avoids bleed-through).
- `calculateContainerStyles` (unused): transform order
  translate→rotate→scale (comment documents a past preview/export placement
  mismatch fix), legacy `borderRadius% → px = min(w,h)*v/100`, legacy
  `backgroundColor` only — a second, divergent container model.

### R3 — Animation gallery cards (two duplicated components)

Files: `panels/animation-gallery-panel/part_01.tsx AnimCard`,
`panels/components/animations-section/part_01.tsx TextAnimCard` (near-duplicate);
shared style `panels/utils/animation-preview-style.ts`.

- Words: from `details.text.split(/\s+/)` (not `words[]`/power flags),
  cap 8, placeholder only when empty. All preview words animate
  (`animatedWordIndices` ignored).
- Style: R2 resolver output with fontSize replaced by
  `clamp(round(fontSize*0.16), 11, 20)` (fallback 15); layout props stripped
  (`position/width/margins/display`); per-word maps ignored (container style
  only); `boxShadow2` dropped via R2.
- Time: RAF from mount/param-change; per-word `progress=(elapsed−i·stagger)/dur`
  clamp 0..1 (loop modulo); duration from clip `animDurationMs` else
  per-kind defaults (slide/zoom 220–250, typewriter 400, loops 1000);
  no zero-duration guard. Sliders clamp UI-side only (80–1500 ms).
- Engine: `computeFrameBasedStyle` (`frame-based-style.ts`) — covers
  fadeIn/slide*/popUp/popDown/zoomIn/Out/typewriter/rotation/flipEntry +
  loops/shakes. **Preset-corpus names `softFocus`, `wordReveal`, `scalePop`,
  `pulseGlow`, `karaoke`, `staggeredLineReveal`, `slideUpImpact`, `typeIn`
  are NOT in the switch → `{}` (static)** except via `resolveGalleryAnimation`
  aliases for gallery keys (different namespace). Easings: `impact`
  (cubic+bounce·intensity²·0.18), `flow` (cubic 0.1/0.7 + late bounce),
  `spring` (2^-10t damped sine), `variableMotion` (power S-curve);
  spin/flip loops ignore impact/variable (raw `t*360`).
- CSS-keyframes path (`gallery-keyframes.ts computeAnimationStyle`) is a
  **separate** system: in/out window `max(200, animDurationMs ?? min(clipDur*0.5,1500))`,
  loop fixed `1.2s ease-in-out infinite`; its preset→keyframe maps also lack
  most corpus names (returns `{}`).

### R4 — Preset gallery thumbnails (Canvas2D `PresetCard`)

File: `panels/preset-gallery-panel.tsx:33`. Input: template only (no clip).

- Text: hardcoded `["Your","Text","Here"]`, single centered line, fixed
  8px word spacing, no wrapping (fit-shrink font instead).
- Font: `clamp(round(fontSize*0.26),14,30)` (default 96), weight
  `??400`, family + `sans-serif` fallback; parent preloads weight **400
  only** via `document.fonts.load`. Ignores lineHeight/letterSpacing/
  textTransform/fontStyle/layout entirely.
- Background: full-canvas `roundRect(0,0,w,h,8)` solid at **100% opacity**
  (template `boxOpacity`/radius/padding ignored).
- Effects (single shorthand only; `layers[]` ignored): glow sets canvas
  shadow `radius*intensity` (opacity ignored) **only** for active/plain
  words; stroke `lineWidth = width*100` (unscaled fraction bug vs applied
  `width<1 → fraction×fontSize`); shadow then **overwrites** glow state
  (glow lost when shadow present). No outline/blur/backdrop handling.
- Per-word: only `keywordHighlight` (word index 1, hover) and
  `currentWord` (colour while in-progress) hacks; `activeTypography`,
  power words, per-word maps ignored.
- Animation: own switch with **linear** progress (no easing): fadeIn,
  slideUp (+10px), scalePop (0.6→1), bounce, pulseGlow (0.95→1),
  wordReveal, softFocus (scale .87→1 + blur 9px — constants match Rust
  calibration), karaoke (0.3→1 opacity, .9→1 scale),
  staggeredLineReveal (+ `xPos` side-effect); `slideUpImpact`, `typeIn`,
  others → static. Loop restarts after duration+stagger·words+500 ms.
- Output: canvas height 120px × panel width, DPR-scaled bitmap.

### R5 — Caption preset picker tiles (DOM)

File: `control-item/floating-controls/caption-preset-picker.tsx:37`
(`templateTileStyle`), text “The quick brown fox”, fixed 13px.

- Reads first glow/shadow/stroke layers only; glow radius only
  (`blur??radius??18`, intensity/opacity/spread dropped); shadow opacity
  dropped; stroke `max(1, width)px`.
- `fontWeight ?? 700` (**applied clips get 400** — tiles render bolder);
  fontSize ignored (fixed 13px); background raw color (opacity/radius/
  padding ignored); transform/letterSpacing honoured; outline unread;
  no animation. Fonts: `document.fonts.load('400 24px …')` per family.

### R6 — Text preset tiles (two surfaces, same data)

Files: `floating-controls/text-preset-picker.tsx:280`,
`panels/components/presets-section.tsx:86`. Shared `getTextShadow`
(coordinates ÷8). Both show raw preset colors/radius, bold 13px text.

- Floating surface: stroke hardcoded `2px` regardless of `borderWidth`.
- Section surface: stroke `min(2, borderWidth/6)px` — **different constant
  for the same preset on two surfaces**.
- No fontFamily/size, gradients, outline; glow faked via wide boxShadow→
  text-shadow in a few presets. No animation/font loading.

### Cross-cutting TS font loading

No `@font-face` in `apps/editor-ui/src`. UI font via `next/font` (Inter).
Editor fonts register via FontFace API (`utils/fonts.ts loadFonts`, deduped
family+weight+style) from Google/local catalog URLs. Boot loads **regular
weight faces only** (`editor.tsx`, `/regular/i` filter); other weights load
on demand at pick sites. Preset surfaces (R4/R5) only call
`document.fonts.load('400 …')`, which loads already-registered faces and
registers none — tile fidelity for non-400 weights depends on prior loads.

## Stage 3 — Rust evaluation (native preview + export share this)

Entry (preview): `octavius-playback scene/rendering.rs render_monitor →
project_to_state → EvaluationEngine::evaluate → TimelineRenderer::render_frame`.
Entry (export): `ner-runtime pipeline.rs` frame loop
`evaluate → render_frame_timed → encode` with rational fps
(`frame_time_ms`), resolution/fps from snapshot settings → muxer
(`new_with_frame_rate`, ffmpeg `libx264` default; opt-in `native-h264`).

### TextRenderIR (single reader)

`evaluation/src/text_render_ir/builder.rs build_text_render_ir`:

- Box: `boxOpacity ?? 0.8` (aligned; extensive divergence-history tests in
  `text_render_ir/tests.rs`); `boxShadow2|boxShadow` box shadow (opacity
  folded, default 1.0); background visible only via modern flag or legacy
  non-transparent color (`box_background_visible`).
- Glyph shadow layers: opacity default **0.5** (parity with TS previews).
- Stroke layers: width default 1.0; outline layers: width default 2.0;
  legacy `borderWidth/borderColor` appended as an **additional** stroke
  layer after effects layers.
- Glow modern layers: caption clips → `r = min(blur,14)*intensity + spread`,
  two entries (`r`, `r*0.4`); plain text → unclamped, `r*0.5`. Legacy
  single glow: caption clamp+intensity+spread; text raw blur only.
  Defaults: blur `??18`, intensity `??1`, spread `??0`, opacity `??1`.
- Padding: **single scalar** — first present of
  `[padding, containerPaddingX, containerPaddingY, boxPaddingX, boxPaddingY, …]`,
  default `0.0` (both axes from one value; differs from TS dual-pad model).
- Per-word: `wordColors/wordWeights/wordBackgrounds/wordStrokes/wordGradients/
  wordSizes/wordXs/…` read in `typography_eval/*` with per-word box override
  (`word_box.rs`, opacity default 0.8).
- Font size default **32.0** (`text_render_ir/typography.rs:14`) when absent
  (vs TS fallbacks 16px/64px/96px per surface; presets always set size).
  letterSpacing/lineHeight use NaN sentinel resolved downstream.

### Layout

`typography_eval/builder.rs compute_caption_lines / layout_caption_ts_parity`:
manual `lineBreaks` + break-mode around first power/keyword word only;
**no width-based wrapping** (comment: “no width-wrapping”); alignment via
left=0 / right=boxWidth−lineWidth margins (center computed). Per-word
overrides resolved in `word_resolve.rs` (stroke/glow/shadow per word,
group-box resolution).

### Fonts / rasterization

`evaluation/src/text_renderer/font_store.rs`: `ab_glyph` CPU raster;
`load_font(family, weight, style, bytes)` — bytes supplied by
`renderer/src/fonts.rs` builder, which downloads/caches **only families
referenced by clips** (snapshot font list, `%LOCALAPPDATA%\OctaviusStudio\cache\fonts`,
ETag/last-modified cache, timeout-bounded), then falls back through loaded
faces to bundled **Inter** (`include_bytes!`). Measurement via `ab_glyph`
advances. wgpu executes the frame graph; glyphs rasterise on CPU into RGBA
(transformed text via temp buffer composite).

### Compositing (paint order)

`text_renderer/word_run.rs` (documented CSS-equivalence intent), one
run-wide alpha mask, bottom→top:

1. Glow layers — independent gaussian `sigma = radius*scale/2` per IR entry
   (skip if sigma < 0.3), alpha = amount×opacity.
2. Glyph shadows — offset by `(x,y)*scale`, gaussian `sigma = blur*scale/2`.
3. Strokes — **all** layers, silhouette dilated by `width*scale*0.5`
   (centered, like `-webkit-text-stroke`).
4. Outlines — **all** layers, same dilation (visible outer half mirrors
   transparent-fill wrapper).
5. Glyph fill — solid or per-glyph-center gradient; faux-bold overstrike
   when no bold face loaded.

Box/group backgrounds paint before glyphs (`background.rs`: SDF
rounded-rect with per-corner radii, gradient via `box_gradient_at`,
opacity × clip opacity; per-word boxes via `render_word_background`).

### Animation (Rust)

- Config: `animation_eval/config.rs` — gallery `animations.{in,out,loop}` +
  `animDurationMs`/`perWordStaggerMs` (Option, downstream defaults) +
  `impactIntensity ??0.5`, `motionVariability ??0.5`; legacy template path
  `animation`/`animationDuration ??200`. Gallery takes precedence.
- Word evaluation: `word_animation.rs evaluate_word_animation_at_frame`
  (port of TS `evaluateWordAnimationAtFrame`; frame = round(ms/1000·fps)) —
  covers **all corpus names** with calibrated constants (e.g. softFocus:
  fade + scale 0.87→1 + blur 9→0; scalePop 0.6→1 `ease_out_back`;
  karaoke fade 0.3→1). Unknown keys → settled state.
- Golden resolver samples at fixed 1000/1900 ms — **after** every corpus
  animation (90–400 ms + stagger) has settled, so goldens verify settled
  state, not motion (see matrix).

## Sharing verdict

- **Native preview ≡ export:** shared. Same evaluation, renderer, font
  store, and `render_text`; only the sink differs (monitor surface vs
  encoder/muxer). Preview/export divergence risk is limited to frame
  parameters (fps/resolution from settings) and encoder loss.

## Addendum — Rust trace verification (post-map corrections)

Verified against Rust source after the map above was drafted; these refine
or correct earlier statements:

- **Per-layer `enabled:false` is NOT honoured by the IR reader**
  (`read_effect_layers` checks only kind-level `enabled`). Disabled effect
  layers paint in native/export; all TS surfaces skip them. (Defect D1.)
- **Padding has three resolvers.** (i) IR gap-field: single scalar, first of
  `[padding, containerPaddingX, containerPaddingY, boxPaddingX, …]`, default
  0. (ii) Renderer `word_box.rs`: proper per-axis — caption container
  (16,8), plain text (16,16), per-word (8,4); explicit `boxPaddingX/Y` wins,
  then `containerPaddingX/Y`, then path default. (iii) Canonical word-box
  (`word_resolve.rs`): opacity/radius/padding defaults 0. The TS wire
  adapter also injects `boxPaddingX/Y=16/8` when a box is enabled and
  padding is missing — applied presets carry explicit `containerPadding*=0`,
  so (i) resolves 0 while (ii) uses boxPadding. Golden layout positions are
  computed by (ii)/(iii) paths; equivalence with TS dock padding is
  numeric only for captions (16,8), not plain text (16,16 vs TS 16,8).
- **Plain-text wrapping exists in Rust** (greedy, `max_line_width =
  min(cssMaxWidth, boxWidth) − 2·padX`, cssMaxWidth default 600 via style);
  **caption path never width-wraps** (manual `lineBreaks` + break-mode only).
  TS dock wraps captions by panel width — caption wrapping therefore
  differs TS↔Rust whenever text exceeds box width.
- **`justify` → center** in Rust raster alignment (mapper + layout);
  TS dock maps justify → `space-between`. Per-word `wordTextAligns` are
  emitted canonically but **not used for placement** in Rust; `wordBreak`
  likewise carried but never consulted in layout. `wordWordSpacings` parsed
  but consumed by neither layout.
- **`wordBehavior.breakMode/isolatePower/breakRowScale/balance` unsupported
  in Rust** (splash layouts export as straight breaks); TS types carry them
  with defaults in layout-section, dock implements none of them.
- **Embedded `words[].fontSize/fontFamily` are ignored by Rust**
  (`parse_word_data` sets them `None`); per-word sizing comes only from
  index-keyed maps. TS dock similarly uses maps for sizing.
- **Text measurement has no kerning/ligatures/shaping** (sum of
  `ab_glyph` advances; space advance measured in regular face). Faux bold =
  ±x overstrike `max(1, 0.04·fontSize)`; faux italic = 0.30 shear.
- **Export FPS rounding:** TS adapter sends float fps only
  (`Math.round` — 23.976→24); protocol drops the rational. Preview uses
  sequence float fps and **0.5× raster while playing** (1.0 parked).
  One preview call site (`evaluate_scene`) passes `measurer: None`
  (0.6×heuristic) unlike export/monitor paths.
- **Fonts:** export loads only `snapshot.fonts` (TS-rebuilt list; local
  filesystem `font.url` values are **not read** — HTTP fetch + cache only,
  Inter fallback on failure). Preview additionally loads all font-definition
  rows and per-clip `fontUrl` directly. Bundled faces: Inter (400/500/600/
  700 + 400 italic), JetBrains Mono 400.
- **Gallery animation double-application risk:** whole-text/per-word
  gallery state and container dynamic state are folded into word layout at
  two points with no dedup guard found; the two Rust gallery
  implementations diverge on typewriter (reveal cut vs static) and flip
  (fade-only vs 2D rotate). Template-path animation is entry-only,
  frame-quantised (`round(ms/1000·fps)`), unclamped durations.
- **Snapshot writer drops** (outside `details`): `linkGroupId`, `label`,
  `assetId`, `effectIds`, `metadata`, rotoscope fields, `insertionIn/Out`;
  grandchildren's `mergedClipData` dropped (2-level mapping);
  `safeTrim` clamps windows. `details` itself is deep-copied verbatim
  except crop/mask canonicalisation. Texture-relevant consequence: none
  for text styling; linked-clip behaviour does not reach export.
- **Box shadow sigma is unscaled** (`blur*0.5`, min 0.5) while glyph
  shadow sigma scales (`blur*scale/2`) — internal Rust inconsistency to
  note alongside D2/D3.
- **TS preview vs Rust:** duplicated formulas. Rust IR deliberately mirrors
  the legacy DOM stacks (dock clamp×0.4 for captions, player ×0.5 for text),
  but the two TS surfaces disagree with each other, stroke/outline layering
  differs (TS first-only/single-slot vs Rust all-layers), padding models
  differ, fonts load through different mechanisms (browser FontFace vs
  downloaded TTF + Inter fallback), and animation name coverage differs
  per surface (Rust complete; TS frame-based/CSS missing most corpus names;
  Canvas switch linear approximations). No shared code crosses TS↔Rust for
  text styling; the contract is the details bag + spec defaults.
