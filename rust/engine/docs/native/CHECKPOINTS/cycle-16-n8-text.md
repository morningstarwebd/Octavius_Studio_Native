# cycle-16 — N8 Text / Captions / Fonts / Animations closure

Status: **N8 COMPLETE**

Authority:
- frozen behavioral source: `D:\Octavius_Studio_Native\video-editor`
- native app: `D:\Octavius_Studio_Native\video-editor-native`
- native runtime: `D:\Octavius_Studio_Native\native-export-runtime`
- converter: `D:\Octavius_Studio_Native\typescript-to-rust\ttr.cmd`

## 1. Source inventories (measured, not remembered)

| Surface | Source | Measured |
|---|---|---|
| Font catalog | `data/fonts.ts` | `DEFAULT_FONT` + 991 rows |
| Font families | `data/fonts.ts` grouped via `utils/fonts.ts` | 187 families |
| Font categories | `data/fonts.ts` | 5 categories |
| UI font definitions | `data/font-definitions.ts` | 15 `FONT_CATEGORIES`, 124 `FONT_DEFINITIONS` |
| Caption templates | `data/caption-templates.ts` | 30 templates, 8 ordered categories |
| Caption animation taxonomy | `caption-template-types.ts` | 11 `AnimationEntry`, 12 `WordBehaviorMode` |
| Text gallery animations | `panels/animation-gallery-panel.tsx` | 12 keys |
| Legacy animation presets | `player/animated/presets.ts` | 61 `PresetName` + 61 entries |

Generators (source-exact and re-runnable):
- `tools/migration/extract-font-inventory.cjs`
- `tools/migration/extract-caption-template-inventory.cjs`
- `tools/migration/extract-text-animation-inventory.cjs`

Generated evidence:
- `docs/native/FONT_INVENTORY.json`
- `docs/native/CAPTION_TEMPLATE_INVENTORY.json`
- `docs/native/TEXT_ANIMATION_INVENTORY.json`

Parity tests compare generated native constants to JSON count/order and assert
default font, default caption template, taxonomy counts, and source template
effects/word behavior.

## 2. TTR attempts and semantic adaptation

`TTR-first` was attempted for each applicable pure module before Rust porting.

| Module | Result | Exact unsupported construct / adaptation |
|---|---|---|
| `data/fonts.ts` | `TTR_FAILED` | `Unsupported ExportNamedDeclaration`; source-generated Rust registry |
| `data/caption-templates.ts` | `TTR_FAILED` | `Unsupported ExportNamedDeclaration`; source-generated JSON registry |
| `player/items/caption-word-animations.ts` | `TTR_FAILED` | cross-directory import of `render/shared/caption-word-evaluator.ts`; runtime already owns this evaluation authority |
| `player/items/caption-animations.ts` | `TTR_FAILED` | bare `remotion` package import; runtime `word_animation.rs` already owns caption word evaluation |
| `utils/fonts.ts` | `TTR_FAILED` | imports engine core outside entry directory; only canonical FontData/detail semantics ported |
| `engine/keyframe-engine.ts` (N11 start) | `TTR_FAILED` | `Unsupported ExportNamedDeclaration`; minimal typed port later |

React/JSX panels/pickers were explicitly not forced through TTR. The native
port follows behavior:

- `font-family-picker.tsx`: selection writes canonical `fontFamily`, `fontUrl`
  and source-inferable PostScript weight/style metadata.
- `editing-toolbar.tsx:112-156`: exact text track search, last-end placement,
  default details and 5s duration.
- `text-properties-panel.tsx`: `UPDATE_CLIP.details` semantics with nested
  `effects` merge, transform via `updateTransform`.
- `animation-gallery-panel.tsx`: exact 12 gallery keys and `animations` /
  `animDurationMs` / `perWordStaggerMs` patch.
- `caption-template-apply.ts` behavior: apply registry patch and stamp
  `appliedTemplateId`.

## 3. Implementation

### `octavius-core`
- `fonts.rs` + generated `fonts_registry.rs`
  - catalog, families, categories, definitions and default font;
  - `FontData` conversion;
  - weight/style inference;
  - `font_details_for_face` matching TS `onChangeFontFamily`.
- `caption_templates.rs` + generated `caption_templates_registry.rs`
  - 30 source JSON templates;
  - source-derived `template_details_patch`.
- `text.rs`
  - exact default Text details and creation;
  - Text detail merge semantics;
  - gallery animation patch/clear;
  - caption track/clip creation at 0.85 source scale;
  - source caption template/font application;
  - generated text-animation registry included.
- `keyframes.rs` (N11 foundation landed early)
  - typed track/keyframe model;
  - built-in property defaults/ranges;
  - effect-property path parse/make;
  - add/remove/move/value/handle/preset mutations;
  - source easing/hold/bezier/preset progress and clip-local endpoint hold;
  - time-remap speed integration;
  - canonical snapshot keyframe tracks.
- `reducer`/`model`/`commands` reuse existing canonical `UPDATE_CLIP`,
  `UPDATE_TRANSFORM`, `ADD_CLIP`, `ADD_TRACK`, `SET_SELECTION`,
  `SET_KEYFRAME_TRACK` commands — no duplicate state authority.

### `octavius-playback`
- `scene::project_to_state` now bridges:
  - canonical crop percent/legacy to native fractions;
  - keyframe tracks from `keyframes_by_clip` through `ner_snapshot` contract;
  - all source font catalog plus project/clip-detail font overrides;
  - fonts consumed by the same `ner_renderer::fonts` builder as export.
- `render_monitor` evaluates at the actual sequence canvas then downsamples to
  the monitor buffer, fixing a text-layout canvas/monitor coordinate mismatch.
- `text_chain.rs`: 9 real pixel/raster tests for content, font family,
  caption timing, caption templates, gallery animation, clear animation and
  inventory parity.

### `octavius-app`
- `text_ops.rs`
  - one Text/Caption selection target authority;
  - Add Text/Add Caption batch commands;
  - detail/font/animation/template operations;
  - transform-key command mapping;
  - nested `effects` preservation through text-panel semantics.

### native app
- `ui/main.slint`
  - working Effect Controls / Text / Subtitle tabs;
  - inspector fields and controls for text, font, size, color, alignment,
    opacity, X/Y, scale, rotate, stroke, background;
  - font browser + search;
  - 12 animation gallery actions; **of these, `flip` / `flipEntry` (and the
    `flipIn` / `flipOut` aliases) are DEGRADED** — they render as a fade fallback
    because true 3D `rotateY` (TS `perspective(600px) rotateY(θ)`) has no native
    geometric equivalent. `gallery.rs::capability_for` marks them
    `parity_verified: false` and the runtime never advertises them as verified. A
    faithful 2D projection (`scale_x = cos θ`) is deferred pending a non-uniform
    `scale_x` field on `GalleryStyle`/`FrameStyle` (see D-21 in IMPLEMENTATION_CHECKLIST.md).
    All other 10 gallery modes are parity-verified.
  - 30 caption templates and caption creation/edit controls;
  - all controls route through Rust callbacks.
- `apps/desktop/src/lib.rs`
  - `TextUi`, `apply_text_panel`, `bind_text`;
  - projects generated registries and selected target;
  - every callback dispatches `Store` and calls real `push_monitor`.
- `apps/desktop/tests/text_panel.rs`
  - one real generated window proving Add Text, edit, font choice, size,
    color, transform, animation over time/clear, caption add and template.

## 4. Runtime integration and regression evidence

Commands used:
- `cargo check --workspace -j 2`
- `cargo test -p octavius-core -j 2 --lib`
- `cargo test -p octavius-app -j 2 --lib`
- `cargo test -p octavius-playback -j 2 --lib scene::`
- `cargo test -p octavius-playback -j 2 --lib text_chain`
- `cargo test -p octavius-desktop -j 2 --test player_monitor --test effects_panel --test transitions_panel --test preview_pipeline --test text_panel`

Observed:
- `octavius-core`: **87 passed**
- `octavius-app`: **100 passed** (text ops adds 3)
- `octavius-playback`: existing 23 + 9 text-chain tests
- desktop:
  - `player_monitor`: 1/1
  - `effects_panel`: 1/1
  - `transitions_panel`: 1/1
  - `preview_pipeline`: 1/1
  - `text_panel`: 1/1
- `font_selection_changes_rendered_typography` downloaded/cached two distinct
  source registry TTF faces and produced different rendered pixels; it is not
  a fake fallback-only comparison.
- No existing N3-N7 test weakened.

## 5. Boundaries / divergences

- Automatic transcription backend (`caption-backend`, `transcribeMedia`,
  fetch URL) is not available from the native desktop surface and is a real
  remote-dependency boundary. N8 migrated local caption creation/editing,
  timing, visibility, templates, typography, word behavior consumption, SRT-like
  manual captions, and the full runtime caption renderer. Automatic speech
  transcription remains an explicit external service dependency; no fake
  transcript was generated.
- Browser `FontFace` loading is replaced by shared `ner_renderer::fonts` cache
  and URL download behavior. This is intentional native-runtime authority, not
  duplicated font logic.
- React `use-font-library` favorites/recently-used UI metadata remains optional
  N14 shell/library polish. The complete source font catalog and functional
  font selection/rendering are now live.
- Caption word evaluation and text animation math remain exclusively in
  `ner-evaluation`; no native second evaluator was created.

## 6. Final N8 status

Implemented + integrated + wired + tested + runtime verified.

`N8 COMPLETE`.
