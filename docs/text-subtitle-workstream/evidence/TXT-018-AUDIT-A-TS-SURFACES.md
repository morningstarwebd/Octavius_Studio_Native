# TXT-018 Audit A — TS editor text/subtitle surfaces (source-level, read-only)

Provenance: subagent `ses_d8dacf85dffeE7tDXgAh6t3Sbs`. P = `apps/editor-ui/src/features/editor/`.
All findings source-level; runtime claims labelled Hypothesis. TXT-017 D3 branch
confirmed present (`part_01.ts:252-257`, `animation-preview-style.ts:69-94`).

## Inspected (full unless noted)
player/styles/index.ts, part_01.ts (423), part_02.ts (111); render/shared/caption-box-style.ts (225), caption-layout.ts (67); panels/caption-preview.tsx (708), subtitle-edit-panel.tsx (575), subtitle-panel.tsx (127), text-properties-panel.tsx (205), preset-gallery-panel.tsx (406), caption-review-panel.tsx (1-110), utils/per-word-effects.ts, caption-targets.ts, caption-text.ts, animation-preview-style.ts, components/text-section.tsx (554), format-section.tsx (199), spacing-section.tsx (49), layout-section.tsx (171), colors-section.tsx (276), background-section/part_01+part_02, effects-section/part_01+part_02, animations-section/part_01 (462) + part_02 (1-60), presets-section.tsx (109), animation-gallery-panel/part_01.tsx (1-260); control-item/clip-compat.ts (259), basic-text.tsx, basic-caption.tsx, common/text/part_01.tsx (477), common/caption-colors.tsx (50-94), floating-controls/text-preset-picker.tsx, caption-preset-picker.tsx; data/caption-template-apply.ts (340), caption-template-types.ts, caption-templates.ts (1-60); captions/caption-clip-factory.ts; timeline/header.tsx (280-464); engine-core/types/part_01.ts (170-289); engine/commands/part_01.ts (1-90); layout/editor-storage.ts (347); utils/fonts.ts (109); editor.tsx (320-359); render/export/snapshot.ts (ranges), native-export-adapter/part_02.ts (320-399), tauri-export-adapter.ts (120-159); ai/tools/caption-tools.ts, text-tools.ts; player/animated/css-keyframes/gallery-keyframes.ts (395), frame-based-style.ts (157). TXT-011 matrix full.
Key structural fact: `calculateTextStyles` callers = dock + anim-preview only; `calculateMediaStyles`/`calculateContainerStyles` have NO src caller; no TS scene/player text renderer found (monitor text = native surface).

## Ownership map (condensed; full table in subagent report)
Storage `Clip.details: Record<string,unknown>` (`types/part_01.ts:199`); writers funnel `updateDetails` (`commands/part_01.ts:38-40`); persistence whole Project JSON `acs_project_v1` (`editor-storage.ts:118`), load spreads verbatim, NO per-key text sanitization (`:187,318-335`); export `deepCopyDetails` one-level spread (`snapshot.ts:530-548`).
Load-bearing rows:
- effects.stroke: writers effects-section/part_02, template apply, clip-compat; readers FIRST layer only single slot (`part_01.ts:288-298,377-381`; dock `:340-357`; clip-compat `layers[0]` `:92`).
- effects.outline: template-only writer, NO panel UI (`part_02.tsx:131-133`); first-layer, only if no stroke (`part_01.ts:300-310`).
- appeared/active/fill/keyword colors: writers exist; NO TS dock/resolver reader (native-only).
- wordBehavior: layoutMode/breakMode/isolatePower/balance/breakRowScale have NO TS reader (writers+types only); dock reads `mode` only.
- wordXs/Ys/Scales: written, dock reads rotation only.
- boxPaddingX/Y canonical chain (`caption-box-style.ts:58-73`); per-word defaults 8/4 (`:81-96`).
- opacity: canonical `transform.opacity` vs legacy `details.opacity` shadow carrier — duplicate owners (A5).
- animations keys: `details.animations.{in,out,loop}` + scalars; readers frame switch + CSS maps.

## D-defect re-verification (TS parts)
- **D2 STILL PRESENT**: resolver breaks after first enabled stroke/outline, single WebkitTextStroke slot, stroke>outline (`part_01.ts:288-310,377-381`, comment `:372-376` admits degradation). Dock/tiles/clip-compat first-layer same.
- **D5 PARTLY FIXED (dock align), PRESENT (wrap)**: dock justify→space-between + per-word aligns (`caption-layout.ts:31-67`); dock wraps by panel (fitScale `caption-preview.tsx:82`, flexWrap `:498`, maxWidth 100% `:464`).
- **D6 STILL PRESENT**: dock global wordSpacing→binary 0/2px gap (`:62-63,500`); per-word `wordWordSpacings` no renderer consumer.
- **D7 STILL PRESENT**: writers exist (`layout-section.tsx:39-42,120-162`), no TS reader for breakMode family; stale phantom-renderer comments (`caption-preview.tsx:272-276`).
- **D8 STILL PRESENT**: spread `{...effectiveTextStyle,...containerBoxStyle}` keeps resolver padding/bg in line-level modes (`caption-preview.tsx:279-284,454-456`; padding from `part_01.ts:385-386`).
- **D9 PARTLY**: boot loads regular faces only (`editor.tsx:334-339`); all loadFonts callers omit weight (`utils/fonts.ts:22-30`); tiles 400-only; R5 tile default 700 vs applied 400 (`caption-preset-picker.tsx:60`).
- **D10 STILL PRESENT (TS)**: frame switch excludes softFocus/wordReveal/scalePop/pulseGlow/karaoke/staggeredLineReveal/slideUpImpact/typeIn → `{}` (`frame-based-style.ts:126-127`); CSS map lacks them (`gallery-keyframes.ts:27-33`); canvas gallery 8 names linear (`preset-gallery-panel.tsx:175-213`).
- **D11 PARTLY FIXED**: snapshot rational fps (`snapshot.ts:62-86,500-502`); Tauri adapter preserves (`tauri...:120-143`); **WS adapter still `Math.round(fps)` no rational** (`part_02.ts:347`).
- **D12 STILL PRESENT**: canvas hardcoded words (`preset-gallery-panel.tsx:137`), boxOpacity ignored (`:129-135`), stroke `width*100` (`:260`), glow/shadow single slot overwrite (`:246-270`), shorthand-only reads (`:251-261`); R6 stroke constants differ; R5 opacity/intensity dropped, `Math.max(1,width)` (`caption-preset-picker.tsx:69-71`).
- **D13 PARTLY FIXED (TS)**: resolver else-if legacy (`part_01.ts:288-298`); canonical writers neutralise; LIVE exceptions header shorthand+borderWidth:2 (`header.tsx:312-316,408-409`), factory borderWidth:2 (`caption-clip-factory.ts:76-77`).
- **D14 PRESENT as evidence gap**: no TS mid-animation golden; corpus names return {} (D10).
- **D15 STILL PRESENT (TS)**: CSS linear-gradient angle semantics everywhere (`part_01.ts:283,348`); gradient opacity never folded (`boxOpacity 0.2` ignored, source-predicted).

## Additional defects A1–A16 (proven unless noted)
- A1 clip-compat destructive collapse: reads layers[0], patches rewrite single layer (`clip-compat.ts:92,113,182-184`) — extra layers silently deleted on horizontal-bar tweak.
- A2 LayoutSection overwrites wordBehavior.mode from layoutMode (`layout-section.tsx:48-50`) destroying template modes; dual owner.
- A3 dock first-word overlay as global (`subtitle-edit-panel.tsx:476-492`→CaptionPreview `:516-521`); magnitude Hypothesis.
- A4 batch effects routing: multi-key patches lack effects in perWordKeys → effects applied globally (`:157-229` vs single-key `:296-355`).
- A5 duplicate opacity owners (transform vs details.opacity/wordOpacities).
- A6 dead exports calculateMedia/ContainerStyles; phantom renderer comments.
- A7 header shorthand effects shape TS-invisible (`header.tsx:312-316`) → auto captions lose glow/stroke in TS, EffectsSection empty.
- A8 textGradient.stops[] dropped in TS (A/B or precomputed string only, `part_01.ts:279-283`).
- A9 caption-review-panel legacy-only preview (`:54-76`), applied presets unstyled there.
- A10 NaN paths: applyOpacityToColor NaN (`caption-box-style.ts:110,125-142`), blur NaN flows (`part_01.ts:232,253-257`), dock fontSize NaN (`caption-preview.tsx:56,83`); TextPropertiesPanel coerces NaN→0 (`:61-63`), SubtitleEditPanel no guard.
- A11 no per-layer enable UI; outline UI removed (`effects-section/part_02.tsx:131-133,138-381`).
- A12 BackgroundSection pad slider reset 16/8 even word-mode vs defaults reset 8/4 (`part_02.tsx:249,260` vs `:437-438`).
- A13 shallow deepCopyDetails (impact Hypothesis).
- A14 AI tools: textAlign enum excludes justify; whole-details dispatch stale-race Hypothesis.
- A15 FormatSection dead locals (`:47-49`).
- A16 duplicated card loop logic; caption cards pass domain hint true, text cards omit (`animations-section/part_01.tsx:254`).

## TS test inventory (text-relevant, 26 files)
animation-preview-style, caption-copy-mapping, caption-creation-cp-honesty, caption-export-roundtrip, caption-file-import, caption-import-acceptance, caption-import-adapter, caption-import-command, caption-migration-harness, caption-preset-plan, caption-selection-targets, caption-template-layers, caption-text, caption-timeline-build, caption-words-edit, font-contract, native-captions-contract, padding-canonical, per-word-effects, presentation-padding-sink, preset-params-contract, preview-style-parity, text-canonical-writers, text-native-dispatch-contract, text-template-contract, word-identity (.test.ts each).
