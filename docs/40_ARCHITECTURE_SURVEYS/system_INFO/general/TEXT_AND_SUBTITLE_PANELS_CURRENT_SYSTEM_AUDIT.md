# Text Panel & Subtitle Panel — Current System Audit

> **Scope:** the two inspector panels that edit text and caption clips in Octavius Studio:
> the **Text** panel (`text-properties-panel.tsx`) and the **Subtitle** panel
> (`subtitle-panel.tsx` → `subtitle-edit-panel.tsx` + animation/preset galleries).
> Covered end-to-end: where they live, how they look, every drawer and option,
> the `details` JSON they write, the canonical evaluation schema, presets,
> animations, per-word overrides, the native Rust render/export path, SRT/VTT
> interchange, the native GPUI port, and verified gaps.
>
> **Method:** source inspection on 2026-12-08 of `apps/editor-ui/src`,
> `apps/native-gpui/src/ui`, `rust/engine`, `rust/export`, `connector/src`,
> `specs/canonical-text-schema`, and `docs/caption_preset_schema`. Numbers and
> defaults below are read from code, not inferred from screenshots. Where an older
> document disagrees with the current tree, the code wins and the document is not
> repeated.
>
> **Status vocabulary:** `Implemented` · `Unit-tested` · `Contract-tested` ·
> `Integration-tested` · `E2E-tested` · `Independently audited` · `Deferred` ·
> `Not implemented` (the repo's eight-state reporting rule).

---

**Contents:** [0 Executive summary](#0-executive-summary) ·
[1 Where the panels live](#1-where-the-panels-live-and-how-they-are-reached) ·
[2 Visual anatomy](#2-visual-anatomy) ·
[3 Drawer map](#3-drawer--disclosure-map) ·
[4 Data model & JSON schemas](#4-data-model-and-json-schemas) ·
[5 Text panel](#5-text-panel-deep-dive) ·
[6 Subtitle panel](#6-subtitle-panel-deep-dive) ·
[7 Presets](#7-presets-three-distinct-systems) ·
[8 Per-word overrides](#8-the-per-word-override-system) ·
[9 Render system](#9-the-interlinked-render-system) ·
[10 Export & import](#10-export-and-import) ·
[11 Native GPUI port](#11-native-gpui-port-status) ·
[12 Mathematics](#12-mathematics-reference) ·
[13 Gaps](#13-verified-gaps-risks-and-current-limitations) ·
[14 Source map](#14-source-map) ·
[Appendices](#appendix-a--editor-key-registry-85-spec-keys)

---

## 0. Executive summary

There are **two editor UIs** over one data model:

| UI | Location | Text editor | Subtitle editor |
|---|---|---|---|
| React/Next editor | `apps/editor-ui` | `panels/text-properties-panel.tsx` | `panels/subtitle-panel.tsx` → `subtitle-edit-panel.tsx` |
| Native GPUI port | `apps/native-gpui` | `src/ui/text_tab.rs` + `text_tab_model.rs` + `text_tab_sections.rs` + `text_tab_editable.rs` + `text_patch.rs` | `src/ui/subtitle_tab.rs` + `subtitle_tab_model.rs` + `subtitle_catalog.rs` + `subtitle_editable.rs` + `subtitle_patch.rs` |

Both live inside the **Effect Controls** right sidebar as tabs
(`Effect Controls · Text · Subtitle · Recording`) and both mutate the same
authoritative `Clip.details` JSON bag through `UPDATE_CLIP` /
`UPDATE_TRANSFORM` commands.

The rendering/export authority is **not React**. The current pipeline is:

```
React/GPUI panel
  → EditorCommand (UPDATE_CLIP details / transform)
  → octavius-core Store (Project JSON)
  → octavius-playback::scene::project_to_state  (Project → ner_snapshot ProjectState)
  → ner-evaluation EvaluationEngine
      → build_text_render_ir(clip)         one reader of clip.details
      → build_layout(...)                  LayoutResult + WordLayout[]
      → word_resolve                       CanonicalWord[] (53 fields each)
      → typography::animation::evaluate_dynamic
      → EvaluatedTypography
  → ner-renderer raster (CPU) / RenderGraph (GPU)
  → composite / muxer / export
```

The **canonical contract** is `specs/canonical-text-schema/`:
`canonical.schema.json` (resolved output, 88 fields), `feature-registry.json`
(85 editor keys), `field-inventory.json`, and a 30-template golden suite.
Two independent implementations (TypeScript historically, Rust now) must emit
identical Canonical JSON; renderers consume only the canonical form and never
re-interpret editor semantics.

Key numbers:

| Thing | Count |
|---|---:|
| Text panel sections/drawers | 8 |
| Subtitle Edit sections/drawers | 8 |
| Subtitle panel tabs | 3 (Edit / Animations / Presets) |
| Caption template presets | 30 (default `clean-motion`) |
| Template categories | 8 |
| Template animation entries | 11 |
| Word-behavior modes | 12 |
| Text-panel animation gallery cards | 12 (+ None) |
| Legacy text animation preset names | 61 |
| Canonical editor keys (spec JSON) | 85 |
| Canonical editor keys (Rust `FEATURES`) | 95 |
| Canonical output fields | 88 (25 typography + 53 word + 10 layout) |
| Font catalog rows | 991 |

---

## 1. Where the panels live and how they are reached

### 1.1 Hosting in the React editor

`apps/editor-ui/src/features/editor/layout/sidebar-panels.tsx:78-125`
(`RightSidebar`) renders a `Tabs` group inside the Effect Controls panel:

```tsx
<Tabs defaultValue="effects">
  <TabsTrigger value="effects">Effect Controls</TabsTrigger>
  <TabsTrigger value="text">Text</TabsTrigger>
  <TabsTrigger value="subtitle">Subtitle</TabsTrigger>
  <TabsTrigger value="recording">Recording</TabsTrigger>
  ...
  <TabsContent value="text"><TextPropertiesPanel /></TabsContent>
  <TabsContent value="subtitle"><SubtitlePanel /></TabsContent>
```

- Tab bar: `studio-tabbar flex-none h-9 px-1 border-b ...`; triggers are
  `text-[10px] h-full px-2`, horizontally scrollable (`overflow-x-auto no-scrollbar`).
- The sidebar itself is a `ResizablePanel` with `defaultSize={20}`, `minSize={10}`
  (`editor.tsx:390-394`). It sits in a horizontal group whose panels declare
  default weights left 25 / center 55 / right 20 / AI chat 24; panels are
  conditional and the group normalizes whatever is visible.
- Panel visibility is gated by `panelVisibility.effectControls`
  (`panel-visibility-context.tsx`).

### 1.2 Hosting in the native GPUI port

`apps/native-gpui/src/ui/panels.rs:42` defines the same four tabs:

```rust
pub const EFFECT_CONTROLS_TABS: [&str; 4] =
    ["Effect Controls", "Text", "Subtitle", "Recording"];
```

`InteractivePanel` holds `tab: usize` and, for the Subtitle panel,
`subtitle_subtab: usize` (`panels.rs:149-153`). `shell.rs:520-617` contains the
verification-only fixture routing (`text_tab`, `subtitle_tab`,
`subtitle_animations`, `subtitle_presets`, …) used for reproducible captures.

### 1.3 Empty / wrong-selection states

| Situation | React behavior | Exact string |
|---|---|---|
| No clip | Text panel empty state (Clock icon 16 px, 9 px text) | `Select a text or caption clip` |
| Caption selected while on Text tab | Header + centered notice | `Subtitle / caption layers are edited in the Subtitle tab.` |
| No caption clip anywhere | Subtitle panel replaced entirely | `Select a caption clip to edit subtitles` |
| Presets tab, no caption | Gallery empty state | `Select a caption clip to apply presets` |
| Animations tab, no caption | Gallery empty state | `Select a caption clip to apply animations` |
| Native subtitle empty | `SUBTITLE_EMPTY` | `Select a caption clip` (native wording differs) |

The Text panel **deliberately stays visible** for caption clips so the tab does
not disappear; it just shows the notice (`text-properties-panel.tsx:113-135`).

### 1.4 Selection resolution

**Text panel** (`text-properties-panel.tsx:26-36`):

```
activeClip   = selectActiveClip() ?? first clip in selection
selectedIds  = selection.length > 0 ? selection : activeClip ? [activeClip.id] : []
```

Every edit is broadcast to **all** `selectedIds`.

**Subtitle panel** (`subtitle-panel.tsx:15-50`) resolves caption targets in this
order:

1. every selected id whose clip type is `caption`;
2. if none, the active clip if it is a caption;
3. if still none, **every caption clip in the project**.

Only the **first** target's `details` is passed down for display
(`clipDetails = allClips[firstClipId]?.details || {}`), while writes broadcast
to every target. That asymmetry is the documented multi-selection defect (see
§13).

---

## 2. Visual anatomy

### 2.1 Shared design language

Both panels use the Octavius dark theme. Native tokens are copied verbatim from
`apps/editor-ui/src/app/globals.css` into
`apps/native-gpui/src/design_tokens.rs`:

| Token | Hex | Use |
|---|---|---|
| background | `#101014` | app background |
| foreground | `#E6E6EC` | primary text |
| muted foreground | `#9999A6` | labels, secondary text |
| muted dim | `#6E6E79` | placeholders, inactive |
| card | `#17171C` | cards |
| popover / input | `#202027` | dropdowns, input wells |
| border | `#34343E` | borders |
| primary | `#A78BFA` | purple accent |
| stage | `#0A0A0D` | video stage |
| destructive | `#FF6B61` | danger |

Panel-specific colors read from source:

- Caption preview stage: `#171a21`.
- Textarea: `#1C1C21`, border `rgba(255,255,255,0.06)`.
- Animation/preset card: `#1D1D23`; card preview `#0E0E12`; expanded controls `#16161B`.
- Subtitle Edit tab text color: `#d2c4b3`.
- Active card border: `rgba(167,139,250,0.85)` + `ring rgba(167,139,250,0.35)`.
- Treatment swatches: cyan `#00FFFF`, yellow `#FFDE00`, red `#FF3333`.

Typographic scale is tiny and dense: 8 px metadata, 9 px small labels, 10 px
row labels/section headers, 11 px inputs, 13-15 px gallery preview text.

### 2.2 Text panel

Root (`text-properties-panel.tsx:139`):

```
flex flex-col h-full overflow-hidden text-foreground
text-[10px] gap-[2px] leading-[12px] px-[4px]
```

Header (`:141-151`): `px-1.5 py-1.5 border-b border-border/35`; name 10 px
medium, truncated at `max-w-[80px]`; type label 8 px uppercase.

Body: `flex-1 overflow-y-auto overflow-x-hidden no-scrollbar`.

Sections, top to bottom (from `text-properties-panel.tsx:155-195`):

1. `TextSection` (Edit)
2. `PresetsSection`
3. `FormatSection`
4. `ColorsSection`
5. `EffectsSection`
6. `BackgroundSection`
7. `TransformSection`
8. `AnimationsSection` (renders only for `clip.type === "text"`)

### 2.3 Subtitle panel

Outer shell (`subtitle-panel.tsx:52-119`):

- Root `flex flex-col h-full min-h-0 overflow-hidden`.
- Tab bar: `studio-tabbar flex-none px-3 ... h-auto border-b border-[rgba(255,255,255,0.05)]`;
  triggers `text-[11px] h-9 px-4 rounded-none font-medium`.
- Edit tab inner container inline style:
  `color:#d2c4b3; fontSize:10px; gap:0; letterSpacing:0; lineHeight:12px; padding:0`.
- Edit header: `px-3 py-1.5 border-b border-[rgba(255,255,255,0.04)]`;
  left name 10 px medium `max-w-[80px]`; right literal `SUBTITLE` 8 px muted.
- Edit body: `flex-1 min-h-0 overflow-hidden flex flex-col`.
- `ScrollArea` with hidden scrollbar; content `flex flex-col gap-1 py-1`.

The Edit tab contains, in order (`subtitle-edit-panel.tsx:495-567`):

1. `TextSection` + embedded **Caption Preview**
2. `TransformSection`
3. `LayoutSection`
4. `FormatSection`
5. `ColorsSection`
6. `BackgroundSection`
7. `SpacingSection`
8. `EffectsSection`

### 2.4 Section chrome

`SectionShell` (`components/ui/section-renderer.tsx:45-97`):

- Wrapper: `border-b border-border/30`.
- Header button: full width, `px-1.5 py-1`, 10 px medium muted text,
  chevron 8 px (`ChevronDown` open / `ChevronRight` closed), hover white.
- When a header action exists (e.g. Background master switch):
  `flex items-center justify-between px-1.5 py-0.5`.
- Body: `pb-1 px-1.5` by default, rendered only when open **and** `enabled`.

Property rows: `flex items-center gap-1 py-0.5 hover:bg-white/5 rounded`; label
column is `w-12` (48 px) at 10 px muted; control column is `flex-1 min-w-0`.

### 2.5 Caption Preview (Subtitle Edit only)

`caption-preview.tsx` renders an interactive miniature of the caption:

- Stage: `background:#171a21`, `padding:12px`, rounded, width 100%.
- Height: `panelMinHeight = max(120, min(200, contentNeededHeight))`, where
  `contentNeededHeight = estimatedRows * scaledLineHeight + 2*boxPadY + 2*border + 24`.
- Reference width is **800 px** (not `details.width`):
  `scale = min(1, containerWidth / 800)`,
  `scaledFontSize = round(fontSize * scale)`,
  `scaledLineHeight = round(scaledFontSize * lineHeight)`.
- A second `fitScale` (measured with `ResizeObserver` + `document.fonts.ready`)
  uniformly shrinks the block when it overflows horizontally.
- Each word is a span with `padding: 1px 2px` scaled, transparent 1 px border,
  selected border `#4ea1ff`, radius 4.
- The selected caption gets `outline: 2px solid #4ea1ff; border-radius: 6px`.
- A 16 px line gutter sits at `left:-20px` per row for line selection.
- `Escape` clears the selection.

### 2.6 Gallery cards

**Animations tab** (`animation-gallery-panel/part_01.tsx:278-400`):

- Card: `rounded-lg` border; active `rgba(167,139,250,0.85)` + ring;
  inactive `rgba(255,255,255,0.06)`; None card dashed.
- Preview area: height **84 px**, background `#0E0E12`, three words
  `["Your","Text","Here"]` at 15 px / 600, gap 6, each word `padding:2px 4px`.
- Footer: `px-2 py-1.5` on `#1D1D23`; name 10 px medium; category 8 px
  capitalized; chevron 12 px.
- Expanded controls only when the card is active: `bg #16161B`,
  `px-3 py-2.5`, 12 px gap.

**Presets tab** (`preset-gallery-panel.tsx:291-320`):

- Card border: active **2 px** `rgba(167,139,250,0.85)`, inactive 1 px
  `rgba(255,255,255,0.06)`.
- Canvas preview: 120 px tall, device-pixel-ratio aware, animated on a RAF loop
  with the template's entry/duration/stagger.
- Footer: `px-2.5 py-2` on `#0E0E12`, top border `rgba(255,255,255,0.04)`;
  name 9 px medium, category 8 px capitalized.

**Text panel Presets drawer**: 14 preset tiles in a 280 px scroll area, each
72 px tall with a live-styled “The quick brown fox” swatch, plus a 52 px None
tile (`presets-section.tsx:44-104`).

### 2.7 Native GPUI rendering

The native panels intentionally follow the React look but are a **reduced**
port:

- Text tab: 4 px horizontal padding, header, 64 px static text box, 9 px
  character counter, read-only Font/Weight/Face rows, Size ± buttons, 9 preset
  chips, Format toggles, Colors/Effects toggle rows, collapsed
  Background/Transform headers, 240 px animation grid.
- Subtitle tab: 36 px sub-tab bar with pill buttons, Edit header, 120 px
  “Caption Preview” stage placeholder (a small purple bar, not real words),
  64 px static text box, read-only Font/Weight/Face, Size ±, Mode pill,
  Format glyphs, Colors/Effects toggle rows, collapsed
  Transform/Background/Spacing headers.
- Input wells are 22 px tall; section headers are 9 px semibold; animation
  cards are 84 px preview + 10/8 px footer; preset cards are 120 px preview
  + 9/8 px footer.

Exact native geometry lives in `text_tab_sections.rs`,
`text_tab_editable.rs`, `subtitle_tab.rs`, `subtitle_catalog.rs`,
`subtitle_animation_model.rs`, and `subtitle_preset_model.rs`.

### 2.8 Existing visual references

Captured panel imagery already in the repo (not regenerated for this audit):

- `docs/10_UI_PORT_ATLAS/all-about-front-end/panels/27-text-property-panel.png`
- `docs/10_UI_PORT_ATLAS/all-about-front-end/panels/26-subtitle-tab.png`
- `docs/10_UI_PORT_ATLAS/all-about-front-end/panels/38-subtitle-animations.png`
- `docs/10_UI_PORT_ATLAS/all-about-front-end/panels/39-subtitle-presets.png`
- Measurement JSON: `docs/10_UI_PORT_ATLAS/all-about-front-end/measurements/`
  (`righttab-text.json`, `righttab-subtitle.json`, `tab-subtitle-*.json`, …)
- Parity measurements: `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/measurements/`
  (`S004_text_tab.json`, `S005_subtitle_edit.json`, `S006_subtitle_animations.json`,
  `S007_subtitle_presets.json`, `p04_text_tab_compare.json`, `p05_subtitle_edit_compare.json`)

---

## 3. Drawer / disclosure map

Every collapsible in the two panels. “Default” is the initial state on mount.

### 3.1 Text panel

| # | Drawer | Component | Default | Nested disclosures |
|---|---|---|---|---|
| 1 | **Edit** | `text-section.tsx:72` | **Open** | textarea expand 84→180 px; font popover; weight popover; face popover |
| 2 | **Presets** | `presets-section.tsx:26` | Closed | 280 px preset list |
| 3 | **Format** | `SectionShell defaultOpen` | **Open** | none |
| 4 | **Colors** | `colors-section.tsx:138` | **Open** | gradient sub-block (only when enabled); angle row (only linear) |
| 5 | **Effects** | `SectionShell defaultOpen` | **Open** | Shadow / Glow / Stroke rows are an accordion (`openRow` holds at most one); each row expands its layer list |
| 6 | **Background** | `SectionShell defaultOpen` | **Open** (master switch off by default) | solid / gradient / glass conditional blocks; radius linked vs 4 corners; border color only when width > 0 |
| 7 | **Transform** | `transform-section.tsx:187` | Closed | per-row keyframe stopwatch |
| 8 | **Animations** | `animations-section/part_01.tsx:22` | **Open** | each active animation card expands its parameter block |

### 3.2 Subtitle panel

| # | Drawer | Component | Default | Nested disclosures |
|---|---|---|---|---|
| 1 | **Text / Edit** | `text-section.tsx` + Caption Preview | **Open** | same as Text Edit; quick styles hidden (`showQuickStyles=false`) |
| 2 | **Transform** | `transform-section.tsx` | Closed | keyframe stopwatch per row |
| 3 | **Layout** | `SectionShell defaultOpen` | **Open** | Power row only with word selection; Break/Balance/Isolate/Power Size only in Break mode |
| 4 | **Format** | `SectionShell defaultOpen` | **Open** | none |
| 5 | **Colors** | `colors-section.tsx` | **Open** | gradient sub-block |
| 6 | **Background** | `SectionShell defaultOpen` | **Open** | same as Text Background |
| 7 | **Spacing** | `SectionRenderer` (no `defaultOpen`) | Closed | none |
| 8 | **Effects** | `SectionShell defaultOpen` | **Open** | same effect accordion |

### 3.3 Native GPUI defaults (current divergence)

The open/closed state of the native Text and Subtitle drawers is **hardcoded in
the render composition**, not read from the `InteractivePanel` fields:

- Text (`text_tab.rs:36-101`): Edit open, Presets closed, Format open, Colors
  open, Effects open, Background closed, Transform closed, Animations open.
- Subtitle (`subtitle_tab.rs:199-260`): Edit open, Transform closed, Layout
  open, Format open, Colors open, Background closed, Spacing closed, Effects
  open.

Versus React: native closes Background in both panels (React opens it), and the
Subtitle port collapses Spacing (React opens it).

The `text_*_open` / `sub_settings_open` / `sub_colors_open` / `sub_box_opacity`
fields on `InteractivePanel` (`panels.rs:140-153, 216-229`) are initialized but
**never read anywhere** (verified by grep). They are dead drawer state, and the
comment above them (“Spacing, Presets, Styling CLOSED”) does not describe the
actual rendered composition.

---

## 4. Data model and JSON schemas

### 4.1 Clip envelope

Authoritative TypeScript shape (`engine-core/types/part_01.ts:188-253`):

```ts
interface Clip {
  id: string;
  type: "video" | "audio" | "image" | "text" | "caption" | "transition" |
        "shape" | "overlay" | "colormatte" | "adjustment" | "motion-graphic";
  trackId: string;
  assetId?: string;
  name: string;
  display: { from: number; to: number };   // timeline ms
  trim:    { from: number; to: number };   // source ms
  transform: Transform;
  details: Record<string, unknown>;        // <- the panel writes here
  appliedEffects: AppliedEffect[];
  effectIds: string[];
  keyframeIds: string[];
  metadata?: Record<string, unknown>;
  // ... rotoscope / link group / source fps / insertion bounds / merged data
}

interface Transform {
  x: number; y: number;
  scaleX: number; scaleY: number;
  rotate: number;
  opacity: number;        // 0..1, the single canonical opacity location
  flipX: boolean; flipY: boolean;
  anchorX: number;        // 0..1
  anchorY: number;
}
```

Caption clips normally live on a track whose `type` is `caption` and whose
`group` is `subtitle`; text clips live on `type:"text"`, `group:"text"`
(`engine-core/types/part_01.ts:151-173`).

### 4.2 The `details` bag and its ownership

`details` is deliberately an open `Record<string, unknown>` at the engine
boundary. It is **not** a typed struct. The typed contracts around it are:

1. **VCS property ownership** (`rust/engine/crates/octavius-vcs`): each
   persistent property has exactly one owning adapter.
2. **Canonical text schema** (`specs/canonical-text-schema`): the resolved
   output contract + the registry of every editor key.
3. **Evaluator IR** (`ner-evaluation`): the single reader that turns
   `details` into renderer input.

VCS ownership facts:

| Adapter | Owns | Notes |
|---|---|---|
| `TextAdapter` (`adapter/text.rs`) | `clip.details.text`, `clip.details.fontFamily`, `clip.details.fontUrl` | per-key presence merge; font references validated; `TEXT_FONT_REFERENCE_MISSING` at the publication gate |
| `CaptionAdapter` (`adapter/caption.rs`) | `project.captions` keyed map | presence merge per caption id; concurrent same-key edits fail closed as `ScalarDivergence`; word-union merge is explicitly not implemented |
| `ClipAdapter` | clip identity/envelope and the rest of the details bag | every other text/caption style key rides the details-bag presence merge, per key |

Consequence: two branches editing different detail keys merge cleanly; the same
detail key on both branches conflicts explicitly (`ours` kept, publication
blocked until resolved). Nothing is silently discarded.

### 4.3 Editor key catalog

Two registries exist today:

- `specs/canonical-text-schema/feature-registry.json` — **85** editor keys.
- `rust/export/crates/evaluation/src/feature_registry.rs` `FEATURES` — **95**
  keys.

The Rust registry is the live evaluator registry and is currently a superset.
Ten keys exist only in Rust:

`postScriptName`, `strokeColor`, `strokeWidth`, `textShadow`, `wordBreak`,
`writingMode`, `animatedWordIndices`, `animDurationMs`, `impactIntensity`,
`motionVariability`.

Still absent from **both** registries while being written into `details` by
current code:

- `fontUrl` (font picker: `text-section.tsx:278`; native font face: `fonts.rs`).
- `appliedTemplateId` (caption preset apply).
- `highlight`, `secondary`, `muted`, `glowColor` (native caption creation via
  `octavius_core::caption_templates::template_details_patch`, lines 122-137).

The full 85-key spec table is reproduced in **Appendix A**.

### 4.4 Canonical evaluated schema

`specs/canonical-text-schema/canonical.schema.json` (JSON Schema draft-07,
`additionalProperties:false`):

```
{
  schemaVersion: { schemaMajor, schemaMinor, schemaPatch },
  layout: CanonicalLayout,
  canonicalTypography: CanonicalTypography,
  canonicalWords: CanonicalWord[]
}
```

Definitions: `ColorRGBA`, `Gradient`, `Stroke`, `Shadow`, `Glow`, `Border`,
`Highlight`, `Reveal`, `Transform2D`, `AnimationMeta`, `AnimOutput`,
`CanonicalLayout`, `Bounds4`, `CanonicalTypography`, `CanonicalWord`.

Field counts (machine-verified from `field-inventory.json`):

- 25 typography fields
- 53 word fields
- 10 layout fields
- **88 total**

Notable enums:

- `AnimationMeta.kind`: 22 values (`none`, `fade-in`, `slide-up`, `scale-pop`,
  `bounce`, `pulse-glow`, `word-reveal`, `karaoke`, `type-in`, `slide-up-impact`,
  `staggered-line-reveal`, `slide-down`, `slide-left`, `slide-right`, `pop-up`,
  `pop-down`, `zoom-in`, `zoom-out`, `typewriter`, `rotation`, `flip`, `spin`).
- `Reveal.direction`: `left-to-right`, `right-to-left`, `top-to-bottom`,
  `bottom-to-top`, `karaoke`.
- `blendMode`: 16 CSS blend modes.

Semantics:

- `canonicalTypography` is the clip-level base.
- Every `canonicalWords[i]` is **fully resolved**; renderers never inherit,
  merge, or compute.
- Glyph-paint properties (stroke/glow/shadow/fillGradient) are materialized on
  both levels.
- Word-level box properties appear only when actually word-scoped
  (`boxBackgroundEnabled` or an explicit `wordBoxes`/`wordBackgrounds` entry).
- `layoutHash` is a deterministic SHA-256 over version, box, pivot, baseline,
  line metrics and words; CI fails if TS and Rust hashes differ.

`CONTRACT.md` records the F3 decision (2026-08-22): box/background stays
word-scoped only when the editor state is word-scoped; a bare legacy
`backgroundColor` remains container state.

### 4.5 Caption template schema

`docs/caption_preset_schema/caption-template.schema.json` (draft 2020-12,
`additionalProperties:false`) mirrors
`caption-template-types.ts`. Required: `id`, `name`, `category`, `typography`,
`colors`, `animation`.

```
CaptionTemplate
├─ id            kebab-case
├─ name          non-empty
├─ category      one of 8
├─ typography    { fontFamily*, fontWeight, fontSize, lineHeight,
│                  letterSpacing, textTransform, fontStyle }
├─ layout        { align, containerPaddingX/Y, borderRadius, maxWidth, lineGap }
├─ colors        { text, background, highlight, secondary, muted, glow }
├─ effects       { shadow, glow, stroke, blur, backdropBlur }
├─ wordBehavior  { mode*, activeWordColor, inactiveWordOpacity,
│                  highlightBackground, layoutMode, breakMode,
│                  breakRowScale, isolatePower, balance, activeTypography }
└─ animation     { entry*, easing, durationMs, perWordStaggerMs }
```

Closed vocabularies: 8 categories, 11 animation entries, 12 word-behavior
modes. `easing` is declared but unused.

### 4.6 Example: `details` written by a template

`buildTemplateDetailsPatch` (`caption-template-apply.ts:28-214`) returns this
shape (values shown for `kalakar-glow`; keys are exact):

```jsonc
{
  "fontFamily": "Bebas Neue",
  "fontWeight": 400,
  "fontSize": 104,
  "textTransform": "uppercase",
  "letterSpacing": "normal",
  "fontStyle": "normal",
  "lineHeight": 1,
  "textDecoration": "none",
  "color": "#FFFFFF",
  "activeColor": "#C8FF00",
  "appearedColor": "#FFFFFF",
  "activeFillColor": "transparent",
  "isKeywordColor": "#C8FF00",
  "effects": {
    "shadow": { "enabled": false, "layers": [] },
    "glow":   { "enabled": true,
                "layers": [{ "color": "#C8FF00", "blur": 22,
                             "intensity": 1.2, "spread": 0,
                             "opacity": 1, "enabled": true }] },
    "stroke": { "enabled": false, "layers": [] },
    "outline":{ "enabled": false, "layers": [] }
  },
  "boxShadow": null,
  "glow": null,
  "borderWidth": 0,
  "borderColor": "transparent",
  "blur": 0,
  "wordBehavior": { "mode": "keywordHighlight",
                    "activeWordColor": "#C8FF00",
                    "layoutMode": "break",
                    "breakMode": "centre",
                    "breakRowScale": 0.55 },
  "animation": "slideUpImpact",
  "animationDuration": 200,
  "perWordStaggerMs": 0,
  "textAlign": "center",
  "borderRadius": 0,
  "containerPaddingX": 0,
  "containerPaddingY": 0,
  "boxBackgroundEnabled": false,
  "boxColor": "transparent",
  "boxOpacity": 0.8,
  "boxStyle": "solid",
  "boxRadius": 8,
  "boxRadiusLinked": true,
  "boxRadiusTL": 8, "boxRadiusTR": 8, "boxRadiusBL": 8, "boxRadiusBR": 8,
  "boxPaddingX": 16,
  "boxPaddingY": 8,
  "backgroundColor": "transparent",
  "background": "transparent",
  "wordColors": {}, "wordWeights": {}, "wordFontStyles": {},
  "wordFontFamilies": {}, "wordDecorations": {}, "wordSizes": {},
  "wordLetterSpacings": {}, "wordWordSpacings": {}, "wordTextTransforms": {},
  "wordTextAligns": {}, "wordGradients": {}, "wordShadows": {},
  "wordGlows": {}, "wordStrokes": {}, "wordOutlines": {},
  "wordBackgrounds": {}, "wordXs": {}, "wordYs": {}, "wordRotations": {},
  "wordScales": {}, "wordOpacities": {}
}
```

`applyCaptionTemplate` adds `appliedTemplateId` and dispatches this patch to
every selected caption.

The native mirror `octavius_core::caption_templates::template_details_patch`
(`caption_templates.rs:47-158`) emits a smaller patch (text, typography,
layout, colors incl. `highlight`/`secondary`/`muted`/`glowColor`, effects,
word behavior, animation, `appliedTemplateId`) and uses different defaults when
a template omits a value (`animationDuration` 150, `perWordStaggerMs` 70).

### 4.7 Animation registries

| Registry | Location | Contents |
|---|---|---|
| Gallery animations | `animation-gallery-panel/part_01.tsx:17-30`; Rust mirror `text_animations_registry.rs` | 12: slideUp, slideDown, slideLeft, slideRight, popUp, popDown, zoomIn, zoomOut, typewriter, spin, flip, rotation |
| Legacy text presets | `player/animated/presets.ts`; Rust mirror `text_animations_registry.rs:149-276` | 61 names with label/keyframe/default FPS (fadeIn/Out, scaleIn/Out, slide*, rotate*, flip*, pop*, handwriting*, shake*, typeWriter*, animatedText*, sunnyMornings*, dominoDreams*, greatThinkers*, beautifulQuestions*, madeWithLove*, realityIsBroken*, descompress*, drop*, vogue*, dragonFly*, billboard*, heartbeat*, spin*, wave*, rotate3d*, shakeText*, shakyLetters*, vintage*, textFontChange*, pulse*, glitch*, countDown*, soundWave*, backgroundAnimation*) |
| Template entries | `caption_templates_registry.rs:23-35` | 11: none, fadeIn, slideUp, scalePop, bounce, pulseGlow, wordReveal, karaoke, typeIn, slideUpImpact, staggeredLineReveal |
| Word-behavior modes | `caption_templates_registry.rs:37-50` | 12: plain, keywordHighlight, currentWord, bubbleHighlight, blurInactive, splitBlocks, doubleLine, singleWordPunch, retroPixel, glass, travellingPill, stackedLines |
| Per-word animation functions | `word_animation.rs:287-351` | 21 concrete keys + `none` (22 total) |

### 4.8 Other writers to the same `details` bag

The two panels are not the only producers of text/caption details. The same
keys are written by:

- **Creation:** `editing-toolbar.tsx` `doAddText`; `captions/caption-clip-factory.ts`
  (auto-caption + SRT/VTT import); `ai/tools/text-tools.ts` (`add_text`);
  `ai/tools/caption-tools.ts` (`add_caption`); native
  `octavius_core::text::{create_text_clip, make_caption_clip}`.
- **Mutation:** `ai/tools/text-tools.ts` (`update_text`), `caption-tools.ts`
  (`update_caption`), `animation-tools.ts` (animation keys via
  `updateDetails`), `transform-tools.ts`, `style-tools.ts`.
- **Style/preset application:** `text-preset-picker.tsx`,
  `caption-template-apply.ts`.
- **Import/recording:** `caption-import-command.ts`,
  `recordly/caption-to-clip.ts`, `hooks/use-auto-caption.ts`.

Any change to the details contract must consider all of these writers, not only
the panels.

---

## 5. Text panel deep dive

File: `apps/editor-ui/src/features/editor/panels/text-properties-panel.tsx`.
Write path: `dispatchEdit` → `UPDATE_CLIP { clipId, details }` for every selected
clip; `handleTransform` → `UPDATE_TRANSFORM`. Numbers are sanitized with
`Number.isFinite(value) ? value : 0`. `effects` is merged into the existing
effects object instead of being replaced.

### 5.1 Edit drawer (`components/text-section.tsx`)

**Text Box**

- Textarea value: `details.text ?? "Heading and some body"`.
- Styling: 11 px, line-height 16 px, `#1C1C21`, border `rgba(255,255,255,0.06)`,
  `resize-none`, min-height **84 px** collapsed / **180 px** expanded.
  An expand/collapse chevron toggles the height.
- Live counter: `{text.length} characters`, 8 px tabular.
- On change it re-tokenizes and writes **three** details keys in three commands:
  `text`, `words`, `lineBreaks` (`text-section.tsx:191-210`).

Retokenization (`panels/utils/caption-text.ts:59-139`):

1. Split the new text into lines on `\n`, then each line on whitespace.
2. For position *i*, reuse the previous word's `start`/`end` (and its
   `is_keyword`/`is_power` flags) when that word has finite, increasing timing.
3. If the previous word is unusable, chain after the last usable word at that
   word's duration; if there is none, distribute evenly across the clip display
   window; if there is no window, use 1 ms slots.
4. Timestamps are **never NaN** (a legacy NaN permanently broke highlighting).
5. Every non-trailing line with words pushes a line break index.

**Font family**

- Popover picker over `FONT_DEFINITIONS` (`data/font-definitions.ts`), filtered
  by `source !== "unavailable"`, category, and case-insensitive name search.
- Category tabs from `FONT_CATEGORIES`; Favorites and Recent pseudo-categories.
- Favorites / recents persist in Zustand `localStorage` under
  `font-library-storage`; recents are capped at 20 (`store/use-font-library.ts`).
- Each row: 72×32 swatch “AaBbCcDd”, family name, category, star.
- Selecting loads the face at runtime (`loadFonts([{family,url}])` →
  `@font-face`) then writes `fontFamily` and `fontUrl`, and records the recent.

**Weight**

- Popover list `100…900`; writes `fontWeight` (string).

**Face**

- Combined list: every weight available on the active font definition ×
  `Regular` / `Italic` (italic entries only when the family ships italics).
- Writes `fontWeight` + `fontStyle` together; a Check marks the active pair.
- Labels are humanized from numeric/keyword weights (`Thin` … `Black`).

**Size**

- Numeric field min 1, max 1000, step 1, unit `px`.
- Minus button clamps to ≥1; plus button adds 1.
- Paired slider min 8, max 200.

**Quick styles** (`showQuickStyles`, default `true`; hidden in Subtitle)

Six typography presets:

| Chip | Writes |
|---|---|
| Title | color #ffffff, weight 700, transform uppercase |
| Heading | color #ffffff, weight 700, transform none |
| Subtitle | color #aaaaaa, weight 500, transform none |
| Body | color #ffffff, weight 400, transform none |
| Impact | color #ffffff, weight 900, transform uppercase |
| Elegant | color #d4af37, weight 300, fontStyle normal, transform none |

Five decorative treatments:

| Chip | Writes |
|---|---|
| Bold White | color #ffffff, weight 700, transform none |
| Uppercase | weight 700, transform uppercase |
| Glow Border | color #00ffff; effects = stroke cyan width 2, others off |
| Yellow Highlight | color #000000, weight 700, box enabled #ffde00 opacity 1 solid radius 8 linked; effects off; legacy backgroundColor transparent |
| Red Border | color #ffffff; effects = stroke #ff3333 width 4, others off |

The active chip is detected by comparing the relevant details keys, so it is a
reflection of state, not a separate stored id.

### 5.2 Presets drawer (`components/presets-section.tsx`)

14 presets + None, sourced from
`control-item/floating-controls/text-preset-picker.tsx:29-141`. Values
(`bg` / `color` / radius / border / shadow):

| # | Name | Background | Color | Radius | Border | Shadow |
|---|---|---|---|---|---|---|
| 0 | Clean | #000 | #fff | 20 | – | – |
| 1 | Inverse | #fff | #000 | 20 | – | – |
| 2 | Black Stroke | transparent | #fff | 0 | 12 #000 | – |
| 3 | White Stroke | transparent | #000 | 0 | 12 #fff | – |
| 4 | Purple Pill | #8120fd | #fff | 20 | – | – |
| 5 | Caption | #ffde00 | #000 | 20 | – | – |
| 6 | Blue Pop | transparent | #6eb5d6 | 10 | 12 #0f1fac | #0f1fac −12 12 0 |
| 7 | Shadow Punch | transparent | #fff | 10 | 12 #000 | #000 −12 12 0 |
| 8 | Mint Block | #000 | #6af1af | 20 | – | – |
| 9 | Neon Glow | transparent | #fff | 10 | 12 #dd4882 | #dd4882 0 0 100 |
| 10 | Offset Green | transparent | #000 | 10 | – | #5ed869 8 8 0 |
| 11 | Retro Gold | transparent | #f5be36 | 10 | – | #b12019 8 8 0 |
| 12 | Comic | transparent | #eed955 | 10 | 12 #000 | – |
| 13 | Cloud Stroke | transparent | #5ba2eb | 10 | 12 #fff | – |

`applyPreset(preset, clip)` (`text-preset-picker.tsx:149-246`) translates the
legacy preset into **canonical** details keys:

- `color`
- box model: `boxBackgroundEnabled`, `boxColor`, `boxOpacity:1`,
  `boxStyle:"solid"`, `boxRadius` + all four corners + `boxRadiusLinked:true`
- `effects.stroke` from border width/color; `effects.shadow` from boxShadow
  (coordinates divided by 8, matching the old preview's CSS scaling);
  `effects.glow` disabled
- neutralizes legacy carriers: `backgroundColor:"transparent"`,
  `borderWidth:0`, `borderColor:"transparent"`, `boxShadow:undefined`,
  `boxBorderWidth:0`, `boxBorderColor:"transparent"`, `boxShadow2:undefined`,
  `boxBlur:0`, `backdropBlur:0`
- sets `fontWeight:"bold"` for every preset except None
- clears `wordBackgrounds`, `wordBoxes`, `wordShadows`, `wordGlows`,
  `wordStrokes`, `wordOutlines`

Then dispatches `updateDetails(clip.id, details)` through the editor dispatcher.
The None preset is the neutral baseline (transparent background, white text,
no border, no shadow) and does not force bold.

### 5.3 Format drawer (`components/format-section.tsx`)

| Control | Manages | Options | Written value |
|---|---|---|---|
| Style | Bold, Italic | multi toggle | `fontWeight: "700"` or `"400"`; `fontStyle: "italic"` or `"normal"` |
| Decor | Underline, Strike | multi toggle | `textDecoration` space-joined or `"none"` |
| Align | alignment | left / center / right (single) | `textAlign` |
| Case | transform | As Typed / uppercase / lowercase / capitalize | `textTransform` |

`justify` is supported by the data model and renderer but is not offered by
this control. The section exists separately from Edit specifically because a
shared multi-toggle previously cleared underline/strike when Bold changed.

### 5.4 Colors drawer (`components/colors-section.tsx`)

**Fill**

- Color chip + hex field; the popover is a 280 px color picker with a
  pending value and explicit OK / Cancel. Nothing is written until OK.

**Gradient** (switch)

| Key | Control | Default |
|---|---|---|
| `textGradient.enabled` | switch | false |
| `textGradient.colorA` | color picker | current fill color |
| `textGradient.colorB` | color picker | `#c4b5fd` |
| `textGradient.type` | select linear / radial | linear |
| `textGradient.angle` | slider + numeric 0-360 step 1 (linear only) | 90 |

Application in `player/styles/part_01.ts:407-410`: gradient becomes
`background-image`, `background-clip:text`, `-webkit-background-clip:text`,
`-webkit-text-fill-color:transparent`. With a gradient fill, text shadows are
emitted as `filter: drop-shadow(...)` instead of `text-shadow` so shadows trace
the clipped glyph alpha rather than bleeding through the transparent fill.

### 5.5 Effects drawer (`components/effects-section/part_02.tsx`)

Three effect rows in a single-open accordion. Each effect stores
`{ enabled: boolean, layers: [...] }` under `details.effects.<kind>` and supports
multiple layers with Add / Remove.

**Text Shadow** (`shadow`)

- Layer fields: `color` (#000000), `opacity` 0-100 % (0.5), `x`/`y` ±50 px (2),
  `blur` 0-50 px (4), `enabled`.
- CSS: `Xpx Ypx Blurpx rgba(...)` per enabled layer, opacity folded into alpha.

**Glow** (`glow`)

- Layer fields: `color` (#FFFFFF), `blur` 0-50 px (18), `intensity` 0-300 %
  (1.0), `spread` 0-50 px (0), `opacity` 0-100 % (1).
- CSS emits **two** shadows per layer:
  radius `r = min(blur,14)*intensity + spread`, then
  `0 0 r px color, 0 0 (r*0.4) px color`.
  The 14 px clamp applies to the caption path; plain text uses raw blur.

**Stroke** (`stroke`)

- Layer fields: `color` (#000000), `width` 0-20 px step 0.5 (2),
  `opacity` 0-100 % (1).
- CSS: `-webkit-text-stroke: Wpx color` + `paint-order: stroke fill`;
  the first enabled layer wins.

**Outline**

- The UI was removed by product decision, but `effects.outline` is still parsed
  by the native evaluator (`outline_layers`) for backward compatibility with
  existing projects. Old projects can therefore carry an outline that has no
  control to edit it.

Legacy fallbacks are still read by the evaluator: `boxShadow` (single shadow),
`glow` (single glow), `borderWidth` + `borderColor` (legacy stroke).

Layer opacity is applied to color: `#rrggbb` → `rgba(r,g,b,o)`, and an existing
alpha is multiplied (`rgba(0,0,0,0.75)` × 0.5 → 0.375).

### 5.6 Background drawer (`components/background-section/part_02.tsx`)

Master enable: `boxBackgroundEnabled` (header switch, off by default).
Re-enabling repairs unpaintable state: transparent/empty color → `#000000`,
missing or zero opacity → `0.8`.

**Fill type** (`boxStyle`): `solid` | `gradient` | `glass`.

| Property | Key | Range / options | Default |
|---|---|---|---|
| Fill color | `boxColor` | hex + color picker | #000000 |
| Opacity | `boxOpacity` | 0-100 % → stored 0-1 | 0.8 |
| Padding X | `boxPaddingX` | 0-120 px | 16 |
| Padding Y | `boxPaddingY` | 0-120 px | 8 |
| Corner radius | `boxRadius` | 0-120 px, linked | 8 |
| Per-corner radius | `boxRadiusTL/TR/BL/BR` | 0-120 px each | 8 |
| Radius link | `boxRadiusLinked` | boolean | true |
| Backdrop blur | `boxBlur` | 0-40 px (glass forces ≥12) | 0 |
| Border width | `boxBorderWidth` | 0-10 px | 0 |
| Border color | `boxBorderColor` | hex (shown only if width > 0) | #ffffff |
| Gradient type | `boxGradientType` | linear / radial | linear |
| Gradient A/B | `boxGradientColorA/B` | hex | #ffffff / #c4b5fd |
| Gradient angle | `boxGradientAngle` | 0-360 deg (linear) | 90 |

Behavioral notes:

- Turning the master switch on also stamps valid color/opacity when the stored
  state would paint nothing.
- Choosing gradient stamps its defaults immediately so the export snapshot
  always carries gradient colors.
- Linking corners writes `boxRadiusLinked`, `boxRadius`, and all four corner
  keys in one atomic patch; the Curve slider also writes all five.
- “Reset to defaults” restores the full set above (plus `boxShadow2` disabled).
- The **Background Shadow (`boxShadow2`) UI was removed** by product decision,
  but the evaluator still parses it; the reset button just clears it.

Rendered box math (`caption-box-style.ts:60-138`, mirrored natively):

```
glass  → backgroundColor = rgba(255,255,255, opacity * 0.15)
solid  → backgroundColor = applyOpacity(color, opacity)
gradient → backgroundImage = linear-gradient(angle, A, B)
                          | radial-gradient(circle, A, B)
backdrop = blur(glass ? max(blur,12) : blur)
radius  = TL TR BR BL px
border  = width > 0 ? "Wpx solid color" : none
padding = "padYpadX" when either > 0
shadow  = enabled ? "x y blur rgba(color,opacity)"
```

### 5.7 Transform drawer (`components/transform-section.tsx`)

Section closed by default. All rows are keyframe-aware.

| Row | Property | Range | Notes |
|---|---|---|---|
| Position presets | `transform.y` | Top / Center / Bottom | `y = round(ratio * canvasHeight)`, ratios −0.4 / 0 / 0.3 |
| Position X | `positionX` | ±4000 px | auto-keyframes when animated |
| Position Y | `positionY` | ±4000 px | same |
| Scale | `scale` | 1-500 % | writes `scaleX` **and** `scaleY` as factor/100 |
| Rotation | `rotation` | ±360° | |
| Anchor X | `anchorX` | 0-100 % | stored 0-1 |
| Anchor Y | `anchorY` | 0-100 % | stored 0-1 |

Position presets are computed against the live canvas height and are marked
active when the stored `transform.y` is within 4 px of the target.

Keyframes (`store/use-keyframe-store.ts`):

- Stopwatch button per row: add/remove a keyframe at the current clip-local
  playhead.
- `kfEpsilon(fps)` decides whether a keyframe is “at” the playhead.
- Once a property has keyframes, changing the slider auto-adds/updates a
  keyframe at the playhead.
- Reset restores `PROPERTY_DEFAULTS[property]` and removes the whole track.
- Slider commits are rAF-throttled; the thumb updates locally every frame.
- `beginKeyframeEdit` / `endKeyframeEdit` group a multi-keyframe mutation into
  one undo entry.

Container CSS (`player/styles/part_02.ts:45-110`):

```
transform = translate(x px, y px) rotate(deg) scale(s)
transform-origin = anchorX*100% anchorY*100%
opacity = transform.opacity ?? details.opacity ?? 1
filter = blur(px) brightness(%) contrast(%) saturate(%) + applied effect filters
```

CSS applies the rightmost function first, so this is **scale → rotate →
translate** in point order. The comment records this was changed from
`scale → translate → rotate` to match native `composite_block_transform` and
fix scaled text placement.

### 5.8 Animations drawer (`components/animations-section/`)

Only rendered for text clips (`if (!clip || clip.type !== "text") return null`).

- None card + 12 gallery cards (the `ANIMATIONS` table, §4.7).
- Applying a card writes:
  - non-loop: `animations = { in: { name, direction }, out: null, loop: null }`
  - loop: `animations = { in: null, out: null, loop: { name } }`
  - `animDurationMs = defaultDurationMs`
  - `perWordStaggerMs = defaultStaggerMs`
- None/clear writes `animations = { in:null, out:null, loop:null }`.

Expanded active-card parameters:

| Control | Key | Range | Default |
|---|---|---|---|
| Duration | `animDurationMs` | 80-1500 ms step 10 | per animation (250/220/400/1000/300) |
| Word Delay | `perWordStaggerMs` | 0-200 ms step 5 (hidden for loops) | per animation (40/35/0/50) |
| Impact | `impactIntensity` | 0-100 % → 0-1 | 0.5 |
| Motion | `motionVariability` | 0-100 % → 0-1 | 0.5 |
| Animated words | `animatedWordIndices` | multi-select word chips | [] = whole clip |

Word selection in the card: click toggles, Shift extends from the last click,
Ctrl/Cmd toggles. The preview loop uses
`requestAnimationFrame` + `computeFrameBasedStyle` for three preview words,
with per-word delay `i * stagger`.

---

## 6. Subtitle panel deep dive

### 6.1 Shell (`subtitle-panel.tsx`)

Three tabs: **Edit** (default), **Animations**, **Presets**. The Edit tab header
shows either `N captions` (multi-target) or the active clip name (fallback
“Subtitle”), plus the literal `SUBTITLE`.

Target resolution and the first-clip display caveat are in §1.4.

### 6.2 Edit tab (`subtitle-edit-panel.tsx`)

The panel receives `clipIds` and the first clip's `details`, then hands each
section a `resolvedDetails` view that overlays the selected word's per-word
overrides.

Section-by-section:

**Text + Caption Preview**

- Same `TextSection` as the Text panel with `showQuickStyles={false}`.
- `beforeContent` inserts “Caption Preview” + `CaptionPreview`.
- Caption Preview is a DOM approximation; the authoritative preview is the
  native renderer.

**Transform**

- Same component and ranges as the Text panel.
- Exposes X/Y/rotation/scale/anchors and keyframes.
- `handleOpacity` exists in `subtitle-edit-panel.tsx:399-405` but is **not
  wired to any control** in the current JSX. Opacity is edited through
  `transform.opacity` elsewhere (or not at all in this panel).

**Layout** (`layout-section.tsx`)

Writes into `details.wordBehavior`.

| Control | Key | Values | Default |
|---|---|---|---|
| Mode | `layoutMode` + mirrored `mode` | straight / break | straight |
| Power word | `words[i].is_power` | toggle for the selected word | – |
| Break | `breakMode` | centre / splash | centre |
| Isolate Power Word | `isolatePower` | boolean | true |
| Balance Lines | `balance` | boolean | true |
| Power Size | `breakRowScale` | 40-100 % (stored 0.4-1.0) | 0.6 |

The Power row appears only when a word selection exists. Break/Balance/Isolate/
Power Size appear only in Break mode. Mode writes preserve all other
`wordBehavior` keys.

**Format** (`format-section.tsx`) — same as §5.3.

**Colors** (`colors-section.tsx`) — same as §5.4.

**Background** (`background-section`) — same as §5.6.

**Spacing** (`spacing-section.tsx`)

| Row | Key | Range | Default | Stored as |
|---|---|---|---|---|
| Letter | `letterSpacing` | −5…20 step 0.1 | 0 | `"Npx"` |
| Word | `wordSpacing` | −5…20 step 0.1 | 0 | `"Npx"` |
| Line H | `lineHeight` | 0.5…3 step 0.1 | 1.5 | `String(N)` |

`lineHeight:"normal"` is displayed as 1.5. The section is closed by default.

**Effects** (`effects-section`) — same as §5.5.

### 6.3 Selection model

`Selection` (`subtitle-edit-panel.tsx:38-42`, mirrored in `caption-preview.tsx:20-24`):

```ts
{ type: "caption" | "line" | "word" | "multi-word";
  wordIndices: number[];
  lineIndex?: number }
```

Initial state: `{ type:"caption", wordIndices:[] }`.

Three guards run as effects:

1. **Multi-clip guard:** when more than one caption target is selected, reset
   to caption-level.
2. **Preset guard:** when `details.appliedTemplateId` changes, reset to
   caption-level (a preset clears per-word maps, so keeping a word selection
   would route edits into an empty map and make sliders look dead).
3. **Retokenize guard:** when `details.words.length` changes, clamp indices to
   `[0, wordCount)`; drop the selection entirely if none survive.

Click semantics in Caption Preview:

- Click word → `word` with `[index]`.
- Shift+click word → toggle it; result is `word` or `multi-word`, empty →
  `caption`.
- Click the line gutter → `line` with every index on that row + `lineIndex`.
- Click empty space → `caption`.
- `Escape` → `caption`.

### 6.4 Animations tab (`animation-gallery-panel`)

Same 12 gallery animations + None as the Text panel, but applied to **caption
clips**. Writes `animations`, `perWordStaggerMs`, `animDurationMs` to every
caption target. Exposes the same duration/stagger/impact/motion/word-selection
parameters. Empty state text differs (§1.3).

### 6.5 Presets tab (`preset-gallery-panel.tsx`)

- Renders all 30 caption templates as animated canvas cards (§2.6).
- Active card is the one whose `id` equals the first caption's
  `appliedTemplateId`.
- Clicking applies the full template patch to every caption target and sets
  `appliedTemplateId`.
- Fonts used by templates are preloaded with `document.fonts.load`.

### 6.6 Multi-selection semantics

- Display: first target only (`subtitle-panel.tsx:48-50`).
- Writes: broadcast to every target (`dispatchToAll` / `dispatchToAllTransform`).
- Per-word edits: disabled by the multi-clip guard; all edits become
  caption-level.
- The known consequence: with mixed captions, the panel can show clip A's
  values while the user edits A and B together (defect O1 in
  `DEFECT_REGISTER.md`).

---

## 7. Presets: three distinct systems

The word “preset” means three different things in these panels. They must not
be conflated.

| System | Where | Count | Stored identity |
|---|---|---|---|
| Text visual presets | Text panel → Presets drawer | 14 + None | none (only the written detail values) |
| Caption templates | Subtitle panel → Presets tab | 30 | `details.appliedTemplateId` |
| Text animations | Text panel → Animations; Subtitle → Animations | 12 gallery (+61 legacy names) | `details.animations.{in,out,loop}.name` |

### 7.1 Text visual presets

- Source of truth: `text-preset-picker.tsx` (`TEXT_PRESETS`, `NONE_PRESET`,
  `applyPreset`).
- UI: `presets-section.tsx`.
- No preset id is persisted; the applied look is just the set of details keys.
- Applying a preset overwrites typography-adjacent style keys and clears
  per-word overrides.
- The tile preview is a CSS approximation (`getTextShadow` divides shadow
  coordinates by 8).

### 7.2 Caption templates (30)

Source of truth:
`apps/editor-ui/src/features/editor/data/caption-templates.ts` (30 objects),
typed by `caption-template-types.ts`, applied by `caption-template-apply.ts`,
documented by `docs/caption_preset_schema/README.md`, and mirrored natively in
`rust/engine/crates/octavius-core/src/caption_templates*.rs`.

- Default template: `clean-motion`.
- Categories in gallery order: viral, bold, neon, minimal, cinematic, creator,
  retro, glass.
- Category order is declared in `caption_templates_registry.rs:12-21`.
- Identity: `id` (kebab-case), written to `details.appliedTemplateId`.
- Applying a template **clears every per-word override map** before writing
  the template's own expanded activeTypography maps.

The 30 ids in source order:

`kalakar-glow`, `kalakar`, `deep-glow`, `kalakar-word`, `kalakar-shadow`,
`hormozi-style`, `double-trouble`, `devin-jatho`, `black-punch`, `tabahi`,
`seedha-saadha`, `ziada`, `mota`, `ali-abdaal`, `clean-motion`,
`clean-glow-style`, `kalakar-clean`, `search-bar`, `dull` (display name
“Lobster Soft”), `bubble-style`, `editing-skool`, `mr-beast-style-1`,
`mr-beast-style-2`, `highlighted-word`, `top-up`, `zero-gravity`, `delhi`,
`iman-gadzhi`, `pixelated-word`, `liquid-glass`.

**Template → details mapping** (`docs/caption_preset_schema/README.md:71-111`):

| Template field | Written to details | Consumed by |
|---|---|---|
| typography.fontFamily | `fontFamily` | preview, evaluator |
| typography.fontWeight | `fontWeight` | preview, evaluator |
| typography.fontSize | `fontSize` | preview, evaluator; fractional stroke widths derive from it |
| typography.lineHeight | `lineHeight` | layout |
| typography.letterSpacing | `letterSpacing` (`"Npx"`) | evaluator |
| typography.textTransform | `textTransform` | preview, evaluator |
| typography.fontStyle | `fontStyle` | evaluator |
| colors.text | `color`; fallback for `activeColor`/`appearedColor` | preview, evaluator |
| colors.highlight | `isKeywordColor`; fallback for `activeColor` | evaluator |
| colors.muted | `appearedColor` | evaluator |
| colors.background | `boxBackgroundEnabled`, `boxColor` | preview, evaluator |
| colors.glow / secondary | nothing in the TS apply patch | declared only |
| effects.shadow | `effects.shadow.layers[0]` | preview, effects |
| effects.glow | `effects.glow.layers[0]` | preview, effects |
| effects.stroke | `effects.stroke.layers[0]`; width < 1 × fontSize | preview, evaluator |
| effects.blur.amount | `blur`, or `wordBlurAmount` for blurInactive | evaluator |
| effects.backdropBlur | `backdropBlur` | renderer where supported |
| wordBehavior.mode | `wordBehavior.mode` | CaptionPreview, native word resolver; toggles `wordBlurAmount` |
| wordBehavior.activeWordColor | `activeColor` | evaluator |
| wordBehavior.inactiveWordOpacity | inside `wordBehavior` | native resolver |
| wordBehavior.highlightBackground | `activeFillColor` | preview, evaluator |
| wordBehavior.layoutMode | `wordBehavior.layoutMode` | native layout inserts breaks around power word |
| wordBehavior.breakMode / breakRowScale / isolatePower / balance | inside `wordBehavior` | **no consumer found** (see §13) |
| wordBehavior.activeTypography | `wordFontFamilies`, `wordWeights`, `wordFontStyles`, `wordSizes` for keyword/power words | preview, export |
| animation.entry | `animation` | preview loop, export evaluator |
| animation.durationMs | `animationDuration` | preview, export |
| animation.perWordStaggerMs | `perWordStaggerMs` | preview, export |
| animation.easing | nothing | declared only |
| layout.align | `textAlign` | renderer |
| layout.borderRadius | `borderRadius`, `boxRadius*` | renderer |
| layout.containerPaddingX/Y | `boxPaddingX/Y` | renderer |
| layout.maxWidth / lineGap | carried but not written | unused in apply |

### 7.3 Animation presets

- **Gallery (12):** the modern system used by both panels. Applied identity is
  `animations.in.name` / `animations.loop.name` plus duration and stagger.
- **Legacy (61):** the older `PresetName` union in
  `player/animated/presets.ts`, preserved in the native registry as the
  command/action name contract. They map to CSS keyframes
  (`KEYFRAMES_CSS`) and to the frame-based resolver through alias tables.
- **Template entries (11):** the `animation.entry` vocabulary used by caption
  templates.
- **Legacy caption aliases** (`lib/animation/alias.ts`):
  `fade-in-full→fadeIn`, `scale-up-0→scalePop`, `typewriter-effect→typeIn`,
  `slide-left→slideLeft`, `slide-right→slideRight`, `slide-up→slideUp`,
  `slide-down→slideDown`, `jump→bounce`, `pop→popUp`.
  Aliasing preserves the full legacy spec and only changes the name.

### 7.4 Persistence and identity

| What persists | Where |
|---|---|
| Applied caption template | `clip.details.appliedTemplateId` |
| Applied text preset | only its detail keys (no id) |
| Applied animation | `clip.details.animations` |
| Animation timing/tuning | `animDurationMs`, `perWordStaggerMs`, `impactIntensity`, `motionVariability`, `animatedWordIndices` |
| Template/word overrides | `word*` maps inside `details` |

Template data itself is compile-time static in both React and Rust; there is no
user-editable preset store for text/caption templates in the current tree
(`save-preset-modal.tsx` belongs to effect presets via `preset-dropdown.tsx`).

---

## 8. The per-word override system

The Subtitle Edit panel is the only panel that writes word-scoped values. This
is the mechanism that makes “select a word, change its color/size/effect”
possible without a second data model.

### 8.1 Maps

Every word-scoped property is a JSON object keyed by the **word index as a
string** (`"0"`, `"1"`, …), stored alongside the global value in `details`.

| Global key(s) | Per-word map | Value shape |
|---|---|---|
| `color` | `wordColors` | string |
| `fontWeight` | `wordWeights` | string/number |
| `fontStyle` | `wordFontStyles` | string |
| `fontFamily` | `wordFontFamilies` | string |
| `textDecoration` | `wordDecorations` | string |
| `fontSize` | `wordSizes` | number |
| `letterSpacing` | `wordLetterSpacings` | string/number |
| `wordSpacing` | `wordWordSpacings` | number |
| `opacity` | `wordOpacities` | number |
| `textTransform` | `wordTextTransforms` | string |
| `textAlign` | `wordTextAligns` | string |
| `textGradient` | `wordGradients` | object |
| `transform.x` | `wordXs` | number |
| `transform.y` | `wordYs` | number |
| `transform.rotate` | `wordRotations` | number |
| `transform.scaleX` | `wordScales` | number |
| all 20 `box*` keys | `wordBackgrounds` | object per index holding a partial box config |
| `effects.shadow` | `wordShadows` | array / `{enabled,layers}` |
| `effects.glow` | `wordGlows` | array / `{enabled,layers}` |
| `effects.stroke` | `wordStrokes` | array / `{enabled,layers}` |
| `effects.outline` | `wordOutlines` | array / `{enabled,layers}` |

The box keys routed to `wordBackgrounds` are:
`boxBackgroundEnabled`, `boxColor`, `boxOpacity`, `boxPaddingX`, `boxPaddingY`,
`boxRadius`, `boxRadiusTL/TR/BL/BR`, `boxRadiusLinked`, `boxBlur`,
`boxBorderWidth`, `boxBorderColor`, `boxShadow2`, `boxStyle`,
`boxGradientColorA/B`, `boxGradientAngle`, `boxGradientType`.

### 8.2 Write algorithm (`updateProp`)

`subtitle-edit-panel.tsx:151-366`:

1. Accept either `(key, value)` or a patch object.
2. **Multi-key patch** (e.g. linked radius writes 5 keys):
   - If a word selection exists, group keys by their target map.
   - `wordBackgrounds` entries are **deep-merged** (`{...existing, ...subPatch}`)
     so a radius change does not erase the color.
   - Other maps take the first value of the sub-patch.
   - Everything else goes into a global patch.
   - One `dispatchToAll(combined)` for the whole change (one undo step, no
     stale-closure lost updates).
3. **Single key with word selection:** write the map entry for every selected
   index, then `dispatchToAll({ [mapKey]: next })`.
4. **Effects with word selection:** each of shadow/glow/stroke/outline is
   normalized (`normalizeEffectLayers` → `applyEffectMaster(..., enabled !== false)`)
   and written into its word map; one dispatch carries all updated maps.
5. **Global effects:** shallow-merge into `details.effects` so sibling effects
   survive.
6. Otherwise: `dispatchToAll({ [key]: value })`.

`handleTransform` routes X/Y/rotate/scaleX into word maps when a word is
selected; otherwise it calls `updateTransform` on every clip.

### 8.3 Read-back (`resolvedDetails`)

When words are selected, the panel builds a view object overlaying the **first**
selected word's map values over the global details, including `wordBackgrounds`
box keys and the resolved per-word effects. All section components read this
view, so they show the selected word's effective values without knowing about
the maps.

### 8.4 Precedence

At evaluation time, the native resolver applies:

```
per-word map value  →  global details value  →  word-behavior mode default
```

The per-word maps are registered editor features (`wordColors`, `wordWeights`,
`wordSizes` and the other `word*` maps, `wordBackgrounds`) and resolve into the corresponding `CanonicalWord`
fields. `wordBoxes` and `wordBackgrounds` are both recognized as word-scoped box
sources; a non-empty map disables the unified container box so the word boxes
stay authoritative.

### 8.5 Known limitations of the model

- Identity is the **numeric index**, not a stable word id. Editing text
  re-tokenizes `words[]`, so overrides can shift to a different word; the
  selection is clamped but the map entries are not remapped.
- Applying a template clears all maps, so per-word customization is lost by
  design when a preset is applied.
- Multi-selection shows the first clip's maps and broadcasts writes to all.
- The native GPUI panel has no word-level hit testing; per-word routing exists
  only in the React panel.

---

## 9. The interlinked render system

### 9.1 Project → snapshot bridge

For live preview, `octavius-playback/src/scene/projection.rs` converts the live
`Project` into the same `ner_snapshot::ProjectState` the export path uses:

- canvas size/fps/duration from the project;
- clip types mapped (`Text`, `Caption`, …); transitions skipped;
- track type strings (`text`, `caption`, …);
- `details_map(clip)` copies the JSON bag;
- `canonical_details(...)` applies the boundary canonicalization shared with
  export (crop legacy/percent → fractions; mask geometry → element-local
  fractions), so live preview and export see identical input;
- fonts: project fonts + the 991-row built-in catalog + every text/caption
  clip's `fontFamily`/`fontUrl`/`postScriptName`;
- root-sequence background is used for the program monitor.

`evaluate_scene(&project, time_ms)` then runs the same `EvaluationEngine` used
by export. This is why preview/export parity is structurally possible.

### 9.2 `TextRenderIR` — the single reader of `details`

`rust/export/crates/evaluation/src/text_render_ir/` builds one IR from a clip
(`build_text_render_ir`) so no other module needs to re-parse editor semantics.

`TextRenderIR` carries:

- `text`, `font` (family, PostScript name, weight, style, size, line height,
  letter/word spacing, alignment)
- `fill` (`Solid(RGBA)` or `Gradient { stops, angle, kind, origin, units }`)
- `decorations` (underline, strikethrough)
- `stroke`, legacy glyph `shadow`, `glow`
- `box: BoxIR` (`enabled`, fill, opacity, padding X/Y, 4 radii, border, shadow)
- `transform: TransformIR` (x, y, scale, rotation, anchors, skew, flips, opacity)
- `words: WordIR[]` (only explicit overrides; absent = inherit clip)
- `color_raw` (the exact editor string)
- container fields: `background_color`, `background_opacity`,
  `border_radius`, `padding`, `box_shadow`
- effect layer arrays: `stroke_layers`, `glow_layers`, `shadow_layers`,
  `glyph_shadow_layers`, `outline_layers`
- `background_gradient`, `max_width`, `word_break`, `writing_mode`
- the rest of the `TypographyStyle` surface (see `types.rs`).

`ir_to_typography_style(&ir, canvas_width)` converts it to the layout style.
`build_text_render_ir` is also the place that resolves legacy/camelCase/
snake_case key families and the editor's multiple historical representations.

### 9.3 Layout (`typography_eval`)

`build_layout(clip, canvas_width, canvas_height, transform, measurer, time_ms, fps)`
(`typography_eval/builder.rs:19-111`):

1. Read `details.text`; proceed if text **or** parsed `words` exist.
2. `parse_typography_style(clip, canvas_width)` builds `TypographyStyle` from
   the IR (font, color, align, spacing, box, gradients, effects).
3. `layout_with_style_full(...)` measures and wraps words into lines:
   - layout box width = `details.width` or the canvas width;
   - captions use TS-parity layout (center coordinates, `lineBreaks` rows, no
     width-wrap), while plain text wraps at `maxWidth → width → 600 px`
     (DOM parity) minus horizontal box padding;
   - inter-word advance = measured space glyph + `wordSpacing`;
   - `letterSpacing` is added per character;
   - line height resolves from `lineHeight` (multiplier) or font metrics;
   - alignment resolves left/center/right (justify is supported by the data model and shared align helpers) per line;
   - power-word break layout is computed for captions when
     `wordBehavior.layoutMode == "break"` and a word is `is_power`.
4. Words are shifted by `transform.x/y` (box top-left at the object position).
5. `LayoutResult` is built: box width/height, baseline
   (`first line height * 0.8`), `contentBounds`, `pivot = box + anchor * box`,
   `lineMetrics`, `lineCount`, `wordCount`, `wordBehavior`, and a deterministic
   `layoutHash = SHA-256(version, box, pivot, baseline, line metrics, words)`.
6. `BuiltLayout { layout, words }` is returned. The layout is immutable
   downstream; renderers never re-derive it.

### 9.4 Word resolution and canonical emission

`word_resolve.rs` converts `WordLayout[]` into `CanonicalWord[]`:

- `parse_color` accepts `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb()/rgba()`;
  unrecognized → opaque white (the frozen resolved default).
- `read_word_behavior` reads `mode`, `activeWordColor`,
  `inactiveWordOpacity`.
- `read_word_defaults` reads `color` (#FFFFFF), `activeColor` (#FFD700),
  `appearedColor` (#FFFFFF), `isKeywordColor` (transparent).
- `resolve_word_color` / `resolve_word_opacity` implement the behavior modes:

| Mode | Color rule | Opacity rule |
|---|---|---|
| `keywordHighlight` | keyword → `isKeywordColor` if set, else active color; other → base | animation |
| `currentWord` | active → active color; appeared → appeared color; else base | animation |
| `bubbleHighlight`, `singleWordPunch` | keyword → active color (default #FFFFFF); else base | animation |
| `blurInactive`, `glass` | base | blurInactive: animating → anim opacity; settled future → inactive opacity (0.4); glass: active 1, else 0.7 |
| default (plain, splitBlocks, stackedLines, doubleLine, retroPixel, travellingPill) | active → active color; appeared → appeared color; else base | animation |

- `resolve_canonical_words` then fills every one of the 53 word fields:
  geometry, typography, paint, box, transform, state flags (`isActive`,
  `isAppeared`, `isKeyword`, `isPower`), highlight/reveal, blend mode, clip
  opacity/transform, animation metadata, and animation output.
- `caption_group_box_for` / `resolve_text_group_box` resolve the single
  container box for splitBlocks/stackedLines/doubleLine and plain text, and
  return `None` when per-word backgrounds exist.

### 9.5 Animation evaluation

Two animation producers feed one shape:

1. **Gallery / clip animations** (`typography/animation/gallery.rs`):
   - phase priority: `in` while `rel ≤ 50 %` of the clip → `loop` → `out`
     when `rel ≥ 50 %`;
   - in progress `= min(1, rel / max(120, animDurationMs ?? 280))`;
   - loop progress `= (rel % loopDuration) / loopDuration`;
   - out progress `= 1 − remaining / max(default, remaining)`.
2. **Caption word animation** (`word_animation.rs`):
   - `frame = round(timeMs / 1000 * fps)`;
   - per-word window from `words[i].start/end`;
   - stagger frames `= round(perWordStaggerMs * i / 1000 * fps)`;
   - progress clamped to [0,1].

Both fold into `WordRenderState` / `TypographyDynamicState` (opacity, scale,
translate, rotation, reveal), so the renderer never knows which producer ran.

### 9.6 Rasterization

- CPU: `text_renderer::render_text` draws actual font glyphs into an RGBA buffer,
  painting container box → per-word box → glyph fill/gradient → stroke →
  outline → shadow/glow → decorations, with per-word transforms and animation
  state.
- GPU: `RenderNode::Text` is executed by `gpu::executor::text::render_text_node`.
  Text is still rasterized on the CPU (optionally supersampled, SSAA) into a
  texture, then uploaded; the GPU performs the block transform and compositing.
  The executor consumes canonical `bounds` from the render graph and never
  computes layout.
- Non-identity text transforms (scale/rotate/flip) go through
  `render_text_clip_transformed`: rasterize the content box into a temp buffer,
  then inverse-map composite with the same similarity transform the GPU uses
  (scale/rotate about the pivot, then translate), so CPU and GPU agree.

### 9.7 End-to-end diagram

```
┌──────────────────────────── UI ────────────────────────────┐
│ TextPropertiesPanel / SubtitlePanel                        │
│   sections → UPDATE_CLIP(details) / UPDATE_TRANSFORM        │
└───────────────────────────┬────────────────────────────────┘
                            │ EditorCommand
┌───────────────────────────▼────────────────────────────────┐
│ octavius-core Store / Project (clip.details, clip.transform)│
│ VCS adapters own text/fontFamily/fontUrl + project.captions │
└───────────────────────────┬────────────────────────────────┘
                            │ project_to_state (live) / ExportSnapshot
┌───────────────────────────▼────────────────────────────────┐
│ ner-evaluation EvaluationEngine                            │
│  evaluate_typography                                       │
│    build_text_render_ir(clip)   ← single details reader    │
│    build_layout(...)            ← LayoutResult + WordLayout│
│    word_resolve                 ← CanonicalWord[53 fields] │
│    typography::animation        ← dynamic state             │
│    → EvaluatedTypography                                   │
└───────────────────────────┬────────────────────────────────┘
                            │
┌───────────────────────────▼────────────────────────────────┐
│ RenderGraph builder → RenderNode::Text                     │
│   CPU raster (text_renderer)  →  GPU texture upload         │
│   Transform node → composite → muxer / program monitor      │
└────────────────────────────────────────────────────────────┘
```

### 9.8 Canonical contract and parity gates

- Schema: `specs/canonical-text-schema/canonical.schema.json`.
- Field inventory: 88 fields, machine-verified.
- Feature registry: every editor key must be registered.
- Golden suite: `caption-template-suite.json` (30 templates) plus fixtures
  (`animation`, `color-opacity`, `composite`, `effects`, `layout`, `state`,
  `typography`, `word-level`) and goldens.
- `layoutHash` must match between independent implementations.
- The contract decision (F3) is recorded in `CONTRACT.md`.
- Known current gap: the Rust feature registry (95) and the spec JSON (85) are
  out of sync, and `validate_caption_details` is not wired into the export
  pipeline (see §13).

---

## 10. Export and import

“Export” has four distinct meanings for these panels.

### 10.1 Project persistence (VCS)

- Text clips: `TextAdapter` owns `text`, `fontFamily`, `fontUrl`; everything
  else rides the details-bag presence merge per key.
- Caption clips: `CaptionAdapter` owns `project.captions`; clip details ride
  the same details merge.
- Merge conflicts on the same detail key are typed conflicts, not silent
  “ours”.
- Font references are validated at the publication gate
  (`TEXT_FONT_REFERENCE_MISSING` error).
- Caption records are validated: object shape, id matches map key, finite
  non-negative timing with `endMs > startMs`, non-empty text or words, and
  well-formed word entries (`CAPTION_*` violation codes).
- `clip.details.recordly.*` caption payloads are preserved byte-identically.

### 10.2 Rendered video export

- The editor serializes an `ExportSnapshot` (version 2, evaluator version 1)
  with tracks, clips (`details` included), transitions, keyframes, fonts,
  global grading (`connector/src/types/snapshot.ts` mirrors the editor type).
- `ner-evaluation` resolves typography exactly as in preview.
- `RenderGraph` builds text nodes; the GPU executor's Text node rasterizes the
  text on the CPU into a texture, uploads it, and composites it on the GPU.
- Text and captions are **baked into the video frames**. There is no separate
  text stream in the container.
- Alpha-capable codecs matter when text overlays are exported over
  transparency: ProRes 4444/4444 XQ/RAW, EXR, DPX, Targa, PNG
  (`export-formats.ts:257-265`).

### 10.3 Subtitle sidecars (SRT / VTT)

Three independent producers exist:

1. **Connector SRT writer** (`connector/src/writers/srt-writer.ts`):
   - only caption clips, sorted by `display.from`;
   - text from `details.text` → `details.caption` → joined `details.words[]`
     → `details.lines[]` → `clip.name`/“Caption”;
   - SRT time formatting, one blank line between cues.
2. **Recordly caption sidecar** (`recordly/caption-sidecar.ts`):
   - `cuesToSrt` / `cuesToVtt` from canonical cue lists;
   - cues sorted by start; non-finite/negative times clamped; zero-length cue
     becomes 1 ms rather than disappearing;
   - SRT `HH:MM:SS,mmm`; VTT `HH:MM:SS.mmm` plus `WEBVTT` header;
   - returns `{filename, content, mime}`.
3. **Interchange package**: the export modal offers a ZIP with XML + manifest +
   SRT, or a self-contained runtime ZIP with baked ProRes media.

SRT semantics in the connector README:

| Object | SRT | Baked |
|---|---|---|
| caption (subtitle group) | yes | yes |
| text | no | yes |
| motion-graphic | no | yes |

### 10.4 NLE interchange (XMEML / manifest)

- XMEML writer maps every non-audio track (`video`, `text`, `subtitle`,
  `overlay`) to a video track (`xmeml-writer.ts:82`).
- Captions are dual-represented: editable SRT + baked visual fidelity.
- The manifest records text plans with `srtFile: "captions.srt"` when the
  representation is `srt` or `both`.
- The classifier gives every snapshot object exactly one transfer decision
  (`assertPlanCoverage`); nothing silently disappears.
- Modes: universal (ZIP → import XML) and integrated runtime (self-contained ZIP
  with baked media).

### 10.5 Import (SRT / WebVTT)

`captions/caption-file-import.ts`:

- Detects VTT by a `WEBVTT` header, SRT by `-->`.
- Parses blocks, with SRT index recovery when a blank separator is missing.
- Returns cues + warnings.

`captions/caption-import-adapter.ts`:

- Cues → absolute ms, offset optional, sorted, invalid cues dropped;
- Non-overlap resolution (authored timing wins; minimum 1 ms for imports);
- Word timings are **synthetic**, distributed proportionally to word length,
  last word ends exactly at the cue end.

`captions/caption-import-command.ts`:

- Reuses one subtitle track or creates `S1`;
- One `createCaptionClip` + `ADD_CLIP` per cue;
- Returns a single command batch → one transaction / one undo step;
- Metadata stores source file name, format, and the derived word array;
- `extraDetails.wordTimingSource = "synthetic"`.

Timeline header accepts `.srt,.vtt,text/plain,text/vtt`
(`timeline/header.tsx:722`).

---

## 11. Native GPUI port status

The native panels are a **working but reduced** port. This is the current state
of every piece.

### 11.1 Modules

| Module | Responsibility |
|---|---|
| `text_tab.rs` | render composition of the Text tab |
| `text_tab_model.rs` | typed `TextPanelDto`, section order, chip/label constants, defaults |
| `text_tab_sections.rs` | presentational helpers (header, field row, chips, toggles) |
| `text_tab_editable.rs` | clickable variants + `TextEdit` enum + command building |
| `text_patch.rs` | typed write model (presets, format, effects, font size, text retokenize) |
| `subtitle_tab.rs` | Subtitle tab composition (Edit / Animations / Presets) |
| `subtitle_tab_model.rs` | `SubtitlePanelDto`, constants, defaults |
| `subtitle_catalog.rs` | animation cards + preset cards rendering |
| `subtitle_animation_model.rs` | animation card definitions and geometry |
| `subtitle_preset_model.rs` | 30 caption preset identities/colors and geometry |
| `subtitle_editable.rs` | `SubtitleEdit` enum + command building + apply |
| `subtitle_patch.rs` | animation apply, mode, preset identity, format/effects reuse |

### 11.2 What actually works

Text tab:

- DTO read from the selected clip; empty/caption branches.
- Font size −/+ (clamped 1-1000, rounded).
- 9 quick chips (Heading/Subtitle/Body/Elegant/Bold White/UPPERCASE/Glow Border/Yellow Highlight/Red Border) → typed preset commands.
- Format B/I/U/S, 3 align glyphs, case cycle.
- Text Shadow / Glow / Stroke toggle rows (default layer created when empty; existing layers preserved when toggled off).
- Animation grid **selection is local UI state only** in the Text tab (`selected_anim`), with no engine dispatch (`panels.rs:1250-1259`).

Subtitle tab:

- Edit / Animations / Presets switching.
- Font size −/+, Mode straight/break toggle, format glyphs, case cycle, effect toggles.
- Animation card selection → the same payload as React (`animations`,
  `perWordStaggerMs`, `animDurationMs`) through `subtitle_editable::apply_animation`
  (`panels.rs:1273`).
- Preset card selection → `appliedTemplateId` + `colors.text` only.

All of the above dispatch real `EditorCommand`s through the bridge into the
authoritative `Store` (asserted by `subtitle_patch.rs` tests).

### 11.3 What is read-only / deferred

- Editable text box (content is a static label).
- Font/Weight/Face pickers (read-only rows).
- Colors / gradient pickers (rows have no click affordance).
- Background controls (header only; no controls, no master switch).
- Transform controls (header only).
- Layout options other than Mode (Break/Centre/Splash, Isolate, Balance,
  Power Size, Power word toggle).
- Spacing controls (header only).
- Per-word selection and every per-word map.
- Caption Preview (placeholder stage, not a rendered caption).
- Animation card motion preview (cards are static; no RAF animation).
- Preset canvas animation (static styled text with an approximate glow wash).
- Full caption-template expansion (native preset apply is identity + text color only).
- Effects layer editing (toggle only; no layer parameters).

### 11.4 Verified divergences from React

| Area | React | Native GPUI |
|---|---|---|
| Text quick chips | 6 typography + 5 treatments = 11 | 3 title + 1 impact + 5 treatments = 9 (Title and Impact missing) |
| Background drawer default | open | closed |
| Subtitle Background/Spacing default | open | closed |
| Preset apply | full template patch + id | id + `color` only |
| Text box | editable textarea | static 64 px label |
| Caption preview | interactive words/lines | 120 px placeholder |
| Layout Mode pill | reads `wordBehavior.layoutMode/mode` | display reads `wordLayoutMode` (`subtitle_tab_model.rs:68`), a key the write path never writes; the pill can show “Straight” for a Break caption |
| Empty subtitle string | “Select a caption clip to edit subtitles” | “Select a caption clip” |
| Animation preview | RAF-driven | static |
| Text-tab animation selection | writes `animations` + timing | local `selected_anim` only, no dispatch |
| Subtitle animation selection | writes `animations` + timing | same payload, dispatched |
| Per-word edits | full map routing | none |

---

## 12. Mathematics reference

All formulas below are the ones in the current source. They are collected here
so the behavior can be reasoned about without jumping between files.

### 12.1 Caption preview scale

```
scale           = min(1, containerWidth / 800)
scaledFontSize  = round(fontSize * scale)
scaledLineHeight= round(scaledFontSize * lineHeight)
fitScale        = min(1, (containerWidth - 24) / neededWidth)
wordsPerRow     = max(1, floor(800 / max(1, scaledFontSize * 5)))
estimatedRows   = max(1, ceil(wordCount / wordsPerRow))
boxExtra        = isLineLevel ? 0 : 2*boxPadY + 2*boxBorderWidth
panelMinHeight  = clamp(estimatedRows*scaledLineHeight + boxExtra + 24, 120, 200)
```

`neededWidth = max(textBlock.scrollWidth, widestWord + 16)`.
`fitScale` is applied as `transform: scale(fitScale)` with origin center.
The `+ 24` is the 12 px outer padding on each side.

### 12.2 Layout

```
spaceAdvance = width of the space glyph (real measurer; heuristic = 0.6 * fontSize)
interWordGap = spaceAdvance + wordSpacing
letterAdvance= glyph advance + letterSpacing (per character)
lineWidth    = Σ word widths + interWordGap * (wordsInLine - 1)
wrap         = next word would exceed maxWidth
maxWidth     = details.maxWidth ?? details.width ?? 600   (plain text wrap)
captionBox   = details.width ?? canvasWidth                 (caption layout box)
pivot        = (boxX + anchorX * boxW, boxY + anchorY * boxH)
baseline     = boxY + firstLineHeight * 0.8
layoutHash   = SHA-256(version, box, pivot, baseline, lineMetrics, words)
```

### 12.3 Paint

```
wordColor   = per-word map → mode rule → global default
wordOpacity = per-word map → mode rule → animation opacity
shadowCss   = Σ "x px y px blur px rgba(color, opacity)"
glowRadius  = min(blur, 14) * intensity + spread        (caption path)
glowCss     = "0 0 r px C, 0 0 (0.4 r) px C"
strokeCss   = first enabled layer: "width px color"
boxGlass    = rgba(255,255,255, opacity * 0.15)
boxSolid    = rgba(r,g,b, opacity)
boxGradient = linear-gradient(angle, A, B) | radial-gradient(circle, A, B)
boxBlur     = blur(glass ? max(blur,12) : blur)
```

### 12.4 Transform

```
CSS:    transform = translate(x,y) rotate(θ) scale(s)
        transform-origin = (anchorX*100)% (anchorY*100)%
        (rightmost applies first: scale → rotate → translate)
opacity = transform.opacity ?? details.opacity ?? 1
filter  = blur(b) brightness(B%) contrast(C%) saturate(S%) + effect filters
legacy container radius = min(width,height) * (borderRadius / 100)
```

### 12.5 Easing functions (frame-based gallery)

```
easeOut(t)          = 1 - (1-t)^2
spring(t)           = 2^(-10t) * sin((10t - 0.75) * 2π/3) + 1
impact(t, i)        = (1 - (1-t)^3) + sin(2.5πt) * (i^2 * 0.18) * (1-t)
flow(t, i)          = 3u²t*0.1 + 3ut²*0.7 + t³
                      + (t > 0.7 ? sin((t-0.7)π/0.3) * (0.08i) * (1-t) : 0)
                      clamped to 1,  u = 1-t
variableMotion(t,v) = s / (2 * mid)
                      power = 1 - 0.75v
                      s     = t^power * (1 - (1-t)^power)
                      mid   = 0.5^power * (1 - 0.5^power)
lerp(a,b,t)         = a + (b-a)t
```

Per gallery mode (`computeFrameBasedStyle`):

```
p  = clamp(progress, 0, 1)
t  = reverse ? 1-p : p
vt = variableMotion(t, motionVariability)
slideUp    : opacity=flow(vt), translateY=lerp(60,0,flow(vt))
slideDown  : opacity=flow(vt), translateY=lerp(-60,0,flow(vt))
slideLeft  : opacity=flow(vt), translateX=lerp(60,0,flow(vt))
slideRight : opacity=flow(vt), translateX=lerp(-60,0,flow(vt))
pop        : opacity=min(1,5vt), scale=lerp(0.8,1,spring(vt))
zoom       : opacity=impact(vt), scale=lerp(0.85,1,spring(vt))
typewriter : clipPath = inset(0 (100-100*impact(vt))% 0 0)
rotation   : opacity=impact(vt), rotate=lerp(-12,0,spring(vt)),
             scale=lerp(0.95,1,spring(vt))
flipEntry  : opacity=impact(vt), perspective(600px) rotateY(lerp(-35,0,spring(vt)))
spin       : rotate(t*360deg)
flip       : perspective(600px) rotateY(t*360deg)
pulseLoop  : scale(1 + 0.05 sin(2πt))
waveLoop   : translateY(3 sin(2πt))
heartbeat  : two beats as defined in frame-based-style.ts:111-114
shake      : sin(4πt) * 3 * (1-t) on X or Y
```

### 12.6 Caption word animation

```
frame            = round(timeMs / 1000 * fps)
startFrame       = round(word.start / 1000 * fps)
endFrame         = round(word.end / 1000 * fps)
isActive         = startFrame ≤ frame ≤ endFrame
isAppeared       = frame > startFrame
staggerFrames    = round(perWordStaggerMs * index / 1000 * fps)
animStartFrame   = startFrame + staggerFrames
animEndFrame     = animStartFrame + round(animationDurationSec * fps)
progress         = clamp((frame - animStartFrame) / (animEndFrame - animStartFrame), 0, 1)
settled          = frame ≥ animEndFrame
```

Animation kinds use clamp-interpolation between the animation window:
`fadeIn` opacity 0→1, `slideUp` translateY 30→0, `scalePop` scale 0.6→1 with
`easeOutBack`, `slideUpImpact` translateY 30→0 + scale 0.85→1 with back ease,
`bounce` translateY −40→0 with `easeOutBounce`, `wordReveal` opacity 0→1 and
blur 8→0, `karaoke` opacity 0.3→1 + scale 0.9→1, `typeIn` opacity 0→1,
`staggeredLineReveal` opacity 0→1 + translateX −20→0.

### 12.7 Gallery phase and loop math (native)

```
clipStart   = display.from
clipDuration= display.to - display.from
rel         = max(0, time - clipStart)
in:   rel ≤ 0.5*clipDuration → progress = min(1, rel / max(120, animDurationMs ?? 280))
loop: loopDur = max(animDurationMs ?? 1200, 1)
      progress = (rel % loopDur) / loopDur
out:  rel ≥ 0.5*clipDuration → outDur = max(max(120, animDurationMs ?? 280), clipDuration - rel)
      progress = max(0, 1 - (clipDuration - rel) / outDur)
```

### 12.8 Template-derived values

```
strokePx = width < 1 ? width * typography.fontSize : width
active word size = round(template.fontSize * activeTypography.fontSize)   // fontSize is a multiplier
template shadow/glow coordinates → effects layers (shadow x/y/blur verbatim,
glow radius → blur, intensity → intensity)
```

---

## 13. Verified gaps, risks and current limitations

Severity is about user-visible correctness, not code tidiness. “Verified” means
the claim was checked against the current source, not copied from an older
report.

| # | Gap | Severity | Evidence | Current consequence |
|---|---|---|---|---|
| G1 | Subtitle multi-selection displays the **first** caption's values but writes to **all** targets | High | `subtitle-panel.tsx:48-50`; `subtitle-edit-panel.tsx:57-72` | Mixed captions can silently overwrite clip B with values shown from clip A. Documented as defect O1. |
| G2 | `validate_caption_details` is defined but **never called** in the export pipeline | High | `feature_registry.rs:640-657`; only test call sites | Unregistered detail keys are never rejected; coverage is merely logged. |
| G3 | Rust feature registry (95) and spec JSON (85) are out of sync | Medium | `feature_registry.rs` vs `specs/.../feature-registry.json` | The “single source of truth” claim is currently false; 10 keys exist only in Rust. |
| G4 | `fontUrl` and `appliedTemplateId` are written but unregistered | Medium | `text-section.tsx:278`; `caption-template-apply.ts:231` | Wiring G2 would flag valid clips. |
| G5 | Native caption creation writes `highlight`, `secondary`, `muted`, `glowColor`, also unregistered | Medium | `caption_templates.rs:122-137` | Same as G4 for natively created captions. |
| G6 | `wordBehavior.breakMode`, `breakRowScale`, `isolatePower`, `balance` have **no consumer** in the native evaluator | Medium | UI writes them (`layout-section.tsx:40-162`); no `breakRowScale` / `isolatePower` / `breakMode` / `break_mode` matches anywhere in `rust/export` | Splash / small-BIG-small layouts export as a straight break; Power Size and isolate/balance do nothing. |
| G7 | 61 legacy animation names vs 12 resolvable gallery names | Medium | `text_animations_registry.rs`; `animation_eval/styles.rs:33-200` (`resolve_gallery_animation` → unknown evaluates to `FrameStyle::STATIC`) | Only the 12 gallery entries and their alias subset are guaranteed to animate in the native path; other legacy names silently render static. |
| G8 | 3D flip animations are degraded | Low | `typography/animation/gallery.rs:139-160` (`parity_verified: false`) | `flipEntry`/`flip` render a fade fallback and deliberately advertise no 3D parity. |
| G9 | Box-opacity default mismatch | Medium | Panel default 0.8 (`background-section/part_02.tsx:45`); mini preview/renderer fallback 1 (`caption-preview.tsx:236-237`); native group box 0.8 (`word_resolve.rs:315`) | Same clip can look different in panel vs renderer when the key is absent. |
| G10 | Effects **Outline** UI removed but data still parsed | Low | `effects-section/part_02.tsx:131-133`; `text_render_ir/builder.rs:603-605` | Old projects can carry an outline that has no control to edit it. |
| G11 | Background **Shadow** (`boxShadow2`) UI removed but data still parsed | Low | `background-section/part_02.tsx:416-420` | Same: visible effect, no editor. |
| G12 | `handleOpacity` is defined but not wired in the Subtitle panel | Low | `subtitle-edit-panel.tsx:399-405`; no JSX consumer | Opacity has no control in that panel despite a command builder existing. |
| G13 | Word identity is the numeric index | Medium | `caption-preview.tsx:176-182`; `word-identity.ts` exists but maps are index-keyed | Re-tokenizing text can move an override to a different word; selection is clamped, maps are not remapped. |
| G14 | Native GPUI panels are a reduced port | High for native UX | §11 | Text editing, colors, background, transform, layout, spacing, per-word editing, full template expansion and animated previews are read-only or deferred. |
| G15 | Native preset apply writes only `appliedTemplateId` + text color | Medium | `subtitle_patch.rs:139-147` | Native preset cards do not reproduce the template's typography, effects or word behavior. |
| G16 | React and native caption creation defaults diverge | Low | `caption-clip-factory.ts:44-85` vs `text.rs:195-252` | New captions differ by platform (template patch + scale 0.85 vs factory style + passed scale). |
| G17 | Panel display fallbacks differ from new-clip defaults | Info | `text-section.tsx:87-91` vs `text.rs:26-34` | Empty details show 120 px / “Heading and some body” / Inter Variable, while a new clip is 80 px / “New Text” / Inter. |
| G18 | Legacy subtitle control-items are still in the tree but unused | Low | `control-item/common/subtitle-*.tsx`; no importers in `apps/editor-ui/src` | Dead UI surface; only `subtitle-animation.tsx` names are referenced by the alias mapper. |
| G19 | `caption-review-panel.tsx` is exported but unused | Low | no importer found | Dead panel; the `subtitle.json` panel schema still describes its “Caption Settings / Caption Colors” drawers, so that schema is partly stale relative to the live Subtitle tab. |
| G19b | Native drawer-state fields are dead | Low | `panels.rs:140-153`; no reader outside their definitions | `text_*_open`, `sub_settings_open`, `sub_colors_open`, `sub_box_opacity` do not control the rendered panels. |
| G19c | Native Layout Mode display reads a different key than it writes | Low | display `subtitle_tab_model.rs:68` (`wordLayoutMode`); write `subtitle_patch.rs:76-86` (`wordBehavior`) | The Mode pill can show “Straight” while the caption is in Break mode. |
| G20 | Template gallery preview honors only a subset of the template | Low | `docs/caption_preset_schema/README.md:117-120` | Cards do not show fontSize, transform, bubble fills, inactive blur or break layout. |
| G21 | Declared-but-unused template fields | Low | `easing`, `colors.glow`, `colors.secondary`, `layout.maxWidth`, `layout.lineGap` | Authoring surface promises more than the apply path delivers. |
| G22 | `animationDuration` vs `animDurationMs` | Info | Template patch writes `animationDuration`; gallery writes `animDurationMs` | Two timing keys coexist; the evaluator reads both families, but the registry only knows one. |

Intentionally preserved behavior worth knowing:

- Legacy fallbacks still win when modern effects are absent
  (`boxShadow`, single `glow`, `borderWidth`/`borderColor`).
- `textGradient` with `enabled:false` is ignored by the current IR path
  (the old gap report's claim was fixed by gating on `enabled`).
- `"5.5px"`-style numeric strings are accepted by `get_f64_lenient`
  (the old spacing gap was fixed).
- Radial gradients are carried as `kind:"radial"` in `FillIR` (the old
  hardcoded-linear gap was fixed).
- `effects.outline` layers are read into `outline_layers` (the old
  “not exported at all” gap was fixed).

---

## 14. Source map

### Panel UI (React)

- `apps/editor-ui/src/features/editor/layout/sidebar-panels.tsx` — tab hosting
- `apps/editor-ui/src/features/editor/panels/text-properties-panel.tsx`
- `apps/editor-ui/src/features/editor/panels/subtitle-panel.tsx`
- `apps/editor-ui/src/features/editor/panels/subtitle-edit-panel.tsx`
- `apps/editor-ui/src/features/editor/panels/caption-preview.tsx`
- `apps/editor-ui/src/features/editor/panels/animation-gallery-panel/`
- `apps/editor-ui/src/features/editor/panels/preset-gallery-panel.tsx`
- `apps/editor-ui/src/features/editor/panels/components/`
  `text-section.tsx`, `format-section.tsx`, `colors-section.tsx`,
  `effects-section/`, `background-section/`, `transform-section.tsx`,
  `spacing-section.tsx`, `layout-section.tsx`, `animations-section/`,
  `presets-section.tsx`, `collapsible-section.tsx`
- `apps/editor-ui/src/features/editor/panels/utils/`
  `caption-text.ts`, `per-word-effects.ts`
- `apps/editor-ui/src/components/ui/section-renderer.tsx`

### Panel data / catalogues

- `apps/editor-ui/src/features/editor/data/caption-templates.ts`
- `apps/editor-ui/src/features/editor/data/caption-template-types.ts`
- `apps/editor-ui/src/features/editor/data/caption-template-apply.ts`
- `apps/editor-ui/src/features/editor/data/font-definitions.ts` + `data/fonts/`
- `apps/editor-ui/src/features/editor/control-item/floating-controls/text-preset-picker.tsx`
- `apps/editor-ui/src/features/editor/store/use-font-library.ts`
- `apps/editor-ui/src/features/editor/store/use-keyframe-store.ts`

### Engine / state

- `apps/editor-ui/src/features/editor/engine/engine-core/types/part_01.ts`
- `apps/editor-ui/src/features/editor/engine/engine-core/reducer.ts`
- `apps/editor-ui/src/features/editor/engine/commands/`
- `apps/editor-ui/src/features/editor/engine/property-registry.ts`
- `rust/engine/crates/octavius-core/src/text.rs`
- `rust/engine/crates/octavius-core/src/text_animations_registry.rs`
- `rust/engine/crates/octavius-core/src/caption_templates.rs`
- `rust/engine/crates/octavius-core/src/caption_templates_registry.rs`
- `rust/engine/crates/octavius-core/src/fonts.rs`
- `rust/engine/crates/octavius-core/src/reducer/text.rs`

### Native playback / preview

- `rust/engine/crates/octavius-playback/src/scene/projection.rs`
- `rust/engine/crates/octavius-playback/src/scene/rendering.rs`
- `rust/engine/crates/octavius-playback/src/text_chain.rs`

### Evaluation (export + live preview)

- `rust/export/crates/evaluation/src/text_render_ir/`
  (`types.rs`, `builder.rs`, `typography.rs`, `consumption.rs`, `parity.rs`,
  `validation.rs`)
- `rust/export/crates/evaluation/src/typography_eval/`
  (`builder.rs`, `layout.rs`, `words.rs`, `word_box.rs`, `color.rs`)
- `rust/export/crates/evaluation/src/word_resolve.rs`
- `rust/export/crates/evaluation/src/word_animation.rs`
- `rust/export/crates/evaluation/src/typography/animation/gallery.rs`
- `rust/export/crates/evaluation/src/animation_eval/`
- `rust/export/crates/evaluation/src/clip_eval/typography.rs`
- `rust/export/crates/evaluation/src/types/typography.rs`
- `rust/export/crates/evaluation/src/feature_registry.rs`

### Renderer

- `rust/export/crates/evaluation/src/text_renderer/`
  (`pipeline.rs`, `layout.rs`, `word_run.rs`, `background.rs`,
  `decorations.rs`, `blur_raster.rs`, `font_store.rs`)
- `rust/export/crates/render-graph/src/builder.rs`
- `rust/export/crates/renderer/src/timeline/clips.rs`
- `rust/export/crates/gpu/src/executor/text.rs`
- `rust/export/crates/gpu/src/executor/core.rs`

### Contracts / schemas

- `specs/canonical-text-schema/canonical.schema.json`
- `specs/canonical-text-schema/feature-registry.json`
- `specs/canonical-text-schema/field-inventory.json`
- `specs/canonical-text-schema/CONTRACT.md`
- `specs/canonical-text-schema/caption-template-suite.json`
- `docs/caption_preset_schema/caption-template.schema.json`
- `docs/caption_preset_schema/curated-presets.json`
- `docs/caption_preset_schema/README.md`

### VCS

- `rust/engine/crates/octavius-vcs/src/schema/text_schema.rs`
- `rust/engine/crates/octavius-vcs/src/schema/caption_schema.rs`
- `rust/engine/crates/octavius-vcs/src/adapter/text.rs`
- `rust/engine/crates/octavius-vcs/src/adapter/caption.rs`

### Interchange / captions I/O

- `connector/src/types/snapshot.ts`
- `connector/src/writers/srt-writer.ts`
- `connector/src/writers/xmeml-writer.ts`
- `connector/src/writers/manifest-writer.ts`
- `apps/editor-ui/src/features/editor/captions/caption-file-import.ts`
- `apps/editor-ui/src/features/editor/captions/caption-import-adapter.ts`
- `apps/editor-ui/src/features/editor/captions/caption-import-command.ts`
- `apps/editor-ui/src/features/editor/captions/caption-clip-factory.ts`
- `apps/editor-ui/src/features/editor/recordly/caption-sidecar.ts`

### Native GPUI

- `apps/native-gpui/src/ui/text_tab.rs`, `text_tab_model.rs`,
  `text_tab_sections.rs`, `text_tab_editable.rs`, `text_patch.rs`
- `apps/native-gpui/src/ui/subtitle_tab.rs`, `subtitle_tab_model.rs`,
  `subtitle_catalog.rs`, `subtitle_animation_model.rs`,
  `subtitle_preset_model.rs`, `subtitle_editable.rs`, `subtitle_patch.rs`
- `apps/native-gpui/src/ui/panels.rs`, `shell.rs`, `design_tokens.rs`

---

## Appendix A — Editor key registry (85 spec keys)

Owner abbreviations: `layout` = caption layout, `word` = word resolver,
`typo` = typography evaluator, `anim` = word animation.

| Editor key | Type | Canonical target | Owner |
|---|---|---|---|
| `text` | string | canonicalWord.text | layout |
| `words` | array<{word,start,end,is_keyword,is_power}> | canonicalWord.text/startMs/endMs | layout |
| `wordBehavior` | string | layout.wordBehavior | layout |
| `wordColors` | record<number,string> | canonicalWord.fillColor | word |
| `wordDecorations` | record<number,string> | canonicalWord.underline/strikethrough | word |
| `wordWeights` | record<number,number/string> | canonicalWord.fontWeight | word |
| `wordSizes` | record<number,number> | canonicalWord.fontSize | word |
| `wordLetterSpacings` | record<number,number> | canonicalWord.letterSpacing | word |
| `wordWordSpacings` | record<number,number> | canonicalWord.wordSpacing | word |
| `wordOpacities` | record<number,number> | canonicalWord.opacity | word |
| `wordFontFamilies` | record<number,string> | canonicalWord.fontFamily | word |
| `wordFontStyles` | record<number,string> | canonicalWord.fontStyle | word |
| `wordTextTransforms` | record<number,string> | canonicalWord.text | word |
| `wordTextAligns` | record<number,string> | canonicalWord.textAlign | word |
| `wordXs` | record<number,number> | canonicalWord.offsetX | word |
| `wordYs` | record<number,number> | canonicalWord.offsetY | word |
| `wordRotations` | record<number,number> | canonicalWord.rotationDeg | word |
| `wordScales` | record<number,number> | canonicalWord.scale | word |
| `wordShadows` | record<number,array<layer>> | canonicalWord.shadow | word |
| `wordGlows` | record<number,array<layer>> | canonicalWord.glow | word |
| `wordStrokes` | record<number,array<layer>> | canonicalWord.stroke | word |
| `wordOutlines` | record<number,array<layer>> | canonicalWord.stroke | word |
| `wordGradients` | record<number,object> | canonicalWord.fillGradient | word |
| `wordBackgrounds` | record<number,object> | canonicalWord.backgroundColor/backgroundOpacity | word |
| `wordBoxes` | record<number,object> | canonicalWord.backgroundColor/borderRadius/padding | word |
| `wordBlurAmount` | number | canonicalWord.blur | word |
| `activeColor` | string | canonicalWord.fillColor | word |
| `appearedColor` | string | canonicalWord.fillColor | word |
| `isKeywordColor` | string | canonicalWord.fillColor | word |
| `activeFillColor` | string | canonicalWord.fillColor | word |
| `color` | string | canonicalWord.fillColor/canonicalTypography.color | typo |
| `fontFamily` | string | canonicalWord.fontFamily/canonicalTypography.fontFamily | typo |
| `fontSize` | number | canonicalWord.fontSize/canonicalTypography.fontSize | typo |
| `fontWeight` | number/string | canonicalWord.fontWeight/canonicalTypography.fontWeight | typo |
| `fontStyle` | string | canonicalWord.fontStyle/canonicalTypography.fontStyle | typo |
| `letterSpacing` | number/string | canonicalWord.letterSpacing/canonicalTypography.letterSpacing | typo |
| `lineHeight` | number/string | canonicalWord.lineHeight/canonicalTypography.lineHeight | typo |
| `lineGap` | number | canonicalWord.lineHeight | typo |
| `lineBreaks` | array<number> | layout.lines | layout |
| `textAlign` | string | canonicalWord.textAlign/canonicalTypography.textAlign | typo |
| `textTransform` | string | canonicalWord.text/canonicalTypography.textTransform | typo |
| `textDecoration` | string | canonicalWord.underline/strikethrough | typo |
| `wordSpacing` | number/string | canonicalWord.wordSpacing/canonicalTypography.wordSpacing | typo |
| `textPosition` | string | layout.startY | layout |
| `maxWidth` | number | canonicalTypography.maxWidth | typo |
| `width` | number | canonicalTypography.maxWidth | typo |
| `backdropBlur` | number | canonicalWord.blur | word |
| `blur` | number | canonicalWord.blur | word |
| `backgroundColor` | string/null | canonicalWord.backgroundColor/canonicalTypography.backgroundColor | typo |
| `background` | string/null | canonicalWord.backgroundColor | typo |
| `backgroundOpacity` | number | canonicalWord.backgroundOpacity/canonicalTypography.backgroundOpacity | typo |
| `borderWidth` | number | canonicalWord.stroke.width | typo |
| `borderColor` | string | canonicalWord.stroke.color | typo |
| `borderRadius` | number | canonicalWord.borderRadius/canonicalTypography.borderRadius | typo |
| `padding` | number | canonicalWord.padding/canonicalTypography.padding | typo |
| `containerPaddingX` | number | canonicalWord.padding | typo |
| `containerPaddingY` | number | canonicalWord.padding | typo |
| `boxBackgroundEnabled` | boolean | canonicalWord.backgroundColor | word |
| `boxColor` | string | canonicalWord.backgroundColor | word |
| `boxOpacity` | number | canonicalWord.backgroundOpacity | word |
| `boxPaddingX` | number | canonicalWord.padding | word |
| `boxPaddingY` | number | canonicalWord.padding | word |
| `boxRadius` | number | canonicalWord.borderRadius | word |
| `boxRadiusTL` | number | canonicalWord.borderRadius | word |
| `boxRadiusTR` | number | canonicalWord.borderRadius | word |
| `boxRadiusBL` | number | canonicalWord.borderRadius | word |
| `boxRadiusBR` | number | canonicalWord.borderRadius | word |
| `boxRadiusLinked` | boolean | canonicalWord.borderRadius | word |
| `boxBorderWidth` | number | canonicalWord.border.width | word |
| `boxBorderColor` | string | canonicalWord.border.color | word |
| `boxShadow2` | object<{enabled,color,x,y,blur,opacity}> | canonicalWord.shadow | word |
| `boxStyle` | string | canonicalWord.backgroundColor | word |
| `boxBlur` | number | canonicalWord.blur | word |
| `boxGradientType` | string | canonicalWord.backgroundGradient | word |
| `boxGradientColorA` | string | canonicalWord.backgroundGradient | word |
| `boxGradientColorB` | string | canonicalWord.backgroundGradient | word |
| `boxGradientAngle` | number | canonicalWord.backgroundGradient | word |
| `boxShadow` | object<{x,y,blur,color}> | canonicalTypography.boxShadow/canonicalWord.shadow | typo |
| `glow` | object | canonicalTypography.glow/canonicalWord.glow | typo |
| `textGradient` | object | canonicalTypography.textGradient/canonicalWord.fillGradient | typo |
| `effects` | object<{stroke,glow}> | canonicalTypography.stroke/glow | typo |
| `animation` | string | canonicalWord.animation.kind | anim |
| `animationDuration` | number | canonicalWord.animation.durationMs | anim |
| `perWordStaggerMs` | number | canonicalWord.animation.delayMs | anim |
| `animations` | object | canonicalWord.animation (gallery) | anim |

Rust-only additions (not in the spec JSON): `postScriptName`, `strokeColor`,
`strokeWidth`, `textShadow`, `wordBreak`, `writingMode`, `animatedWordIndices`,
`animDurationMs`, `impactIntensity`, `motionVariability`.

---

## Appendix B — The 30 caption templates

`-` = template does not set that field. Effects are given as `kind(value)`.
All templates are `category`-grouped in the gallery in source order.

| ID | Name | Category | Font / weight / size | Effects | Word mode | Entry | Duration ms | Stagger ms |
|---|---|---|---|---|---|---|---|---|
| kalakar-glow | Kalakar Glow | neon | Bebas Neue / 400 / 104 | glow(22) | keywordHighlight | slideUpImpact | 200 | - |
| kalakar | Kalakar | neon | Bebas Neue / 400 / 100 | glow(10) | keywordHighlight | slideUpImpact | 180 | - |
| deep-glow | Deep Glow | neon | Bebas Neue / 400 / 100 | glow(24) | plain | pulseGlow | 300 | - |
| kalakar-word | Kalakar Word | neon | Bebas Neue / 400 / 88 | blur(6) | blurInactive | wordReveal | 300 | 70 |
| kalakar-shadow | Kalakar Shadow | bold | Bebas Neue / 400 / 96 | shadow(4) | keywordHighlight | slideUpImpact | 200 | - |
| hormozi-style | Hormozi Style | bold | Bebas Neue / 400 / 112 | shadow(8), stroke(0.03) | plain | scalePop | 180 | - |
| double-trouble | Double Trouble | bold | Bebas Neue / 400 / 88 | - | doubleLine | staggeredLineReveal | 260 | 50 |
| devin-jatho | Devin Jatho | bold | Bebas Neue / 400 / 108 | shadow(6) | plain | scalePop | 160 | - |
| black-punch | Black Punch | bold | Luckiest Guy / 400 / 110 | stroke(0.04), shadow(3) | plain | scalePop | 180 | - |
| tabahi | Tabahi | bold | Luckiest Guy / 400 / 108 | stroke(0.05), shadow(3) | plain | slideUpImpact | 180 | - |
| seedha-saadha | Seedha Saadha | bold | Luckiest Guy / 400 / 100 | stroke(0.04), shadow(4) | plain | scalePop | 180 | - |
| ziada | Ziada | bold | Bebas Neue / 400 / 80 | - | stackedLines | staggeredLineReveal | 220 | 60 |
| mota | Mota | bold | Bebas Neue / 400 / 92 | - | keywordHighlight | karaoke | 100 | - |
| ali-abdaal | Ali Abdaal | minimal | Poppins / 600 / 72 | - | splitBlocks | slideUp | 160 | - |
| clean-motion | Clean Motion | minimal | Inter / 500 / 68 | - | plain | fadeIn | 120 | - |
| clean-glow-style | Clean Glow Style | minimal | Inter / 500 / 64 | glow(10) | plain | fadeIn | 130 | - |
| kalakar-clean | Kalakar Clean | minimal | Inter / 500 / 68 | shadow(1) | plain | fadeIn | 140 | - |
| search-bar | Search Bar | minimal | Bebas Neue / 400 / 76 | - | plain | slideUp | 160 | - |
| dull | Lobster Soft | minimal | Lobster / 400 / 84 | stroke(0.04), shadow(3) | plain | wordReveal | 180 | 50 |
| bubble-style | Bubble Style | viral | Bebas Neue / 400 / 92 | - | bubbleHighlight | scalePop | 140 | - |
| editing-skool | Editing Skool | viral | Bebas Neue / 400 / 100 | - | singleWordPunch | scalePop | 130 | - |
| mr-beast-style-1 | Mr Beast Style 1 | viral | Luckiest Guy / 400 / 110 | stroke(0.055), shadow(2) | plain | scalePop | 180 | - |
| mr-beast-style-2 | Mr Beast Style 2 | viral | Bebas Neue / 400 / 108 | stroke(0.03), shadow(2) | plain | scalePop | 180 | - |
| highlighted-word | Highlighted Word | viral | Bebas Neue / 400 / 92 | - | keywordHighlight | karaoke | 100 | - |
| top-up | Top Up | viral | Bebas Neue / 400 / 92 | - | keywordHighlight | karaoke | 100 | - |
| zero-gravity | Zero Gravity | viral | Bebas Neue / 400 / 88 | - | stackedLines | staggeredLineReveal | 200 | 55 |
| delhi | Delhi | cinematic | Inter / 300 / 60 | glow(20) | keywordHighlight | fadeIn | 250 | - |
| iman-gadzhi | Iman Gadzhi | creator | Poppins / 700 / 80 | shadow(2) | plain | slideUp | 160 | - |
| pixelated-word | Pixelated Word | retro | VT323 / 400 / 92 | glow(8) | retroPixel | typeIn | 90 | - |
| liquid-glass | Liquid Glass | glass | Poppins / 400 / 64 | backdropBlur(16), stroke(0.0078125) | glass | fadeIn | 180 | - |

Template `background` colors (for the box): `double-trouble` rgba(0,0,0,0.85),
`ziada` rgba(10,10,10,0.9), `ali-abdaal` rgba(255,255,255,0.95), `search-bar`
rgba(0,0,0,0.88). `editing-skool` sets the punch background `#F48601`;
`zero-gravity` uses `#E5325E` as a highlight. The rest are transparent or
unset.

---

## Appendix C — Canonical word fields (53)

Grouped in schema order:

- **Identity, text, timing (4):** `index`, `text`, `startMs`, `endMs`
- **Geometry (7):** `x`, `y`, `width`, `height`, `lineIndex`, `positionInLine`,
  `lineWordCount`
- **Typography (10):** `fontFamily`, `fontSize`, `fontWeight`, `fontStyle`,
  `letterSpacing`, `lineHeight`, `wordSpacing`, `textAlign`, `underline`,
  `strikethrough`
- **Glyph paint (6):** `fillColor`, `fillGradient`, `backgroundGradient`,
  `stroke`, `shadow`, `glow`
- **Box (5):** `backgroundColor`, `backgroundOpacity`, `borderRadius`,
  `padding`, `border`
- **Transform & state (19):** `opacity`, `rotationDeg`, `scale`, `offsetX`,
  `offsetY`, `skewXDeg`, `skewYDeg`, `anchorX`, `anchorY`, `blur`, `isActive`,
  `isAppeared`, `isKeyword`, `isPower`, `highlight`, `reveal`, `blendMode`,
  `clipOpacity`, `clipTransform`
- **Animation (2):** `animation`, `animOutput`

Typography adds the clip-level base for the same families plus `writingMode`,
`wordBreak`, `maxWidth`, `padding`, `boxShadow`, `textGradient`,
`backgroundGradient`.

---

## Appendix D — Gallery animation defaults

| Key | Label | Category | Keyframe | Duration ms | Stagger ms | Direction | Loop |
|---|---|---|---|---:|---:|---|---|
| slideUp | Slide Up | slide | anim-slide-bottom | 250 | 40 | normal | no |
| slideDown | Slide Down | slide | anim-slide-top | 250 | 40 | reverse | no |
| slideLeft | Slide Left | slide | anim-slide-right | 250 | 40 | normal | no |
| slideRight | Slide Right | slide | anim-slide-left | 250 | 40 | normal | no |
| popUp | Pop Up | pop | anim-pop-bounce | 250 | 35 | normal | no |
| popDown | Pop Down | pop | anim-pop-bounce | 250 | 35 | reverse | no |
| zoomIn | Zoom In | zoom | anim-pop | 220 | 35 | normal | no |
| zoomOut | Zoom Out | zoom | anim-pop | 220 | 35 | reverse | no |
| typewriter | Typewriter | type | anim-typewriter | 400 | 0 | normal | no |
| spin | Spin | spin | anim-spin-loop | 1000 | 0 | normal | yes |
| flip | Flip | flip | anim-flip-loop | 1000 | 0 | normal | yes |
| rotation | Rotation | rotate | anim-rotate | 300 | 50 | normal | no |

---

## Appendix E — Legacy text animation preset names (61)

`fadeIn, fadeOut, scaleIn, scaleOut, slideInRight, slideInLeft, slideInTop,
slideInBottom, slideOutRight, slideOutLeft, slideOutTop, slideOutBottom,
rotateIn, rotateOut, flipIn, flipOut, popIn, popOut, handwritingIn,
handwritingOut, shakeHorizontalIn, shakeVerticalIn, shakeHorizontalOut,
shakeVerticalOut, typeWriterIn, typeWriterOut, animatedTextIn,
sunnyMorningsAnimationIn, dominoDreamsIn, greatThinkersAnimationIn,
beautifulQuestionsAnimationIn, madeWithLoveAnimationIn,
realityIsBrokenAnimationIn, animatedTextOut, sunnyMorningsAnimationOut,
dominoDreamsAnimationOut, beautifulQuestionsAnimationOut,
madeWithLoveAnimationOut, realityIsBrokenAnimationOut,
greatThinkersAnimationOut, vogueAnimationLoop, dragonFlyAnimationLoop,
billboardAnimationLoop, descompressAnimationIn, dropAnimationIn,
dropAnimationOut, descompressAnimationOut, heartbeatAnimationLoop,
spinAnimationLoop, waveAnimationLoop, rotate3dAnimationLoop,
shakeTextAnimationLoop, shakyLettersTextAnimationLoop, vintageAnimationLoop,
textFontChangeAnimationLoop, pulseAnimationLoop, glitchAnimationLoop,
countDownAnimationIn, soundWaveIn, backgroundAnimationOut,
backgroundAnimationIn`

Only a subset resolves through the current gallery alias table; unresolved
names evaluate to a static frame in the native export path.

---

## Appendix F — Defaults at a glance

| Context | Value |
|---|---|
| New text clip (React + Rust) | text “New Text”, fontSize 80, color #ffffff, fontFamily Inter, textAlign center, 5000 ms, identity transform |
| Text panel display fallbacks | fontFamily “Inter Variable”, fontSize 120, text “Heading and some body”, weight 400, style normal |
| React caption factory | textAlign center, color #FFFFFF, appearedColor #FFFFFF, activeColor #A0D83E, activeFillColor transparent, border #000000 2 px, anchors 0.5 |
| Native caption creation | `clean-motion` template patch, single word entry, transform scale 0.85 |
| Background box | enabled false, color #000000, opacity 0.8, pad 16/8, radius 8, blur 0, border 0/#ffffff, gradient linear #ffffff→#c4b5fd @90° |
| Shadow layer | x2 y2 blur4 #000000 opacity 0.5 |
| Glow layer | #FFFFFF blur18 intensity1 spread0 opacity1 |
| Stroke layer | #000000 width2 opacity1 |
| Gradient fill | enabled false, linear, A = current color, B #c4b5fd, angle 90 |
| Layout | straight, centre, isolate true, balance true, power size 0.6 |
| Spacing | letter 0, word 0, line 1.5 |
| Caption box opacity (panel) | 0.8 (80 %) |
| Caption box opacity (renderer fallback) | 1.0 when absent |
| Animation | none, duration per card (250 default), stagger per card (40 default), impact 0.5, motion 0.5 |

---

## Closing notes

This document describes the system as it exists on 2026-12-08. The most
important architectural fact is that the **editor panels are thin writers**:
their entire output is `Clip.details` + `Clip.transform`, and the canonical
evaluator is the only place that interprets those values. The most important
operational fact is that **there are two UIs** with different completeness:
React owns the full interactive experience; the native GPUI port currently
covers the chrome and a subset of the commands. Any work on these panels should
first decide which UI is being changed, then verify the `details` contract
against `specs/canonical-text-schema`, and finally check the native evaluator
and VCS adapters, because the same key can be read by one, merged by another,
and silently ignored by a third.



