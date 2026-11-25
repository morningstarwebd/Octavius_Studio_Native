# ARCHITECTURE_MAP

## Module: video-transitions (pilot, 2026-11-09)

Original `data/video-transitions.ts` (738 lines) →

```
apps/editor-ui/src/features/editor/data/video-transitions/
├── index.ts                — public facade (multiline re-exports; format-clean)
├── transitions-base.ts     — TransitionCategory / TransitionControlType / TransitionControl / VideoTransitionDef types;
│                             control presets; built-in transition definitions (dissolves, irises, page-peel,
│                             slides, wipes, zoom, Film Impact motion/distortion families)
└── transitions-extended.ts — Film Impact essentials/smart-tools/transformers/immersive families,
                             DISABLED_TRANSITION_*, isTransitionDisabled, VIDEO_TRANSITIONS,
                             getTransitionDef, ADOPTED_VIDEO_TRANSITIONS, getTransitionsByCategory,
                             TRANSITION_CATEGORY_LABELS, TRANSITION_CATEGORY_ORDER
```

Public path unchanged. Surface 12/12 identical. Extended → base one-directional.

## Module: lumetri-types (2026-11-09)

Original `engine/lumetri-types.ts` (530 lines) →

```
apps/editor-ui/src/features/editor/engine/lumetri-types/
├── index.ts                — public facade (multiline re-exports)
├── model.ts                — LumetriColorParams + all nested params interfaces, LUMETRI_DEFAULTS,
│                             INPUT_LUT_OPTIONS/CREATIVE_LOOK_OPTIONS/COLOR_SPACE_OPTIONS,
│                             create* factories, reset*, clampLumetriValue, getLumetriDefault
└── validation-helpers.ts   — clampLumetriParams, isLumetriColorParams
```

Public path unchanged. Surface 32/32 identical. validation-helpers → model one-directional.

## Module: css-keyframes (2026-11-09)

Original `player/animated/css-keyframes.ts` (546 lines) →

```
apps/editor-ui/src/features/editor/player/animated/css-keyframes/
├── index.ts                — public facade (multiline re-exports)
├── gallery-keyframes.ts    — AnimationPhase, getKeyframeFor, KEYFRAMES_CSS template, injection flags
│                             (ensureKeyframesInjected), computeAnimationStyle, easing functions,
│                             lerp, FrameBasedAnimationName (read by the parity/golden contract tests)
└── frame-based-style.ts    — computeFrameBasedStyle, resolveGalleryAnimation
```

Public path unchanged. Surface 7/7 identical. frame-based-style → gallery-keyframes one-directional.

## Module: project-system (2026-11-09, declarative registry)

Original `ai/capability-map/categories/project-system.ts` (508 lines; one array; 33 capabilities) →

```
apps/editor-ui/src/features/editor/ai/capability-map/categories/project-system/
├── index.ts                — public facade; composes parts in original order; imports type Capability
├── project-read.ts         — 14 read/get_* capabilities (ids get_*)
├── project-manage.ts       — 12 manage capabilities (create/rename/move/remove/folder/invalidate)
└── project-export.ts       — 7 export/lifecycle capabilities (export_*, save/new/open, explain_editor)
```

Original file is unchanged-import facade. Runtime snapshot equality (33 rows) proof.

## Module: media-effects (2026-11-09, declarative registry)

Original `ai/capability-map/categories/media-effects.ts` (696 lines; one array; 45 capabilities) →

```
apps/editor-ui/src/features/editor/ai/capability-map/categories/media-effects/
├── index.ts                — public facade; composes parts in original order
├── effects-keyframes.ts    — 14 capabilities: apply/remove/update effect, transitions, set/get/copy/paste/clear keyframes
├── audio-and-masks.ts      — 12 capabilities: audio effect catalog/apply/update/remove, audio fades/duck, list masks
└── grading-and-motion.ts   — 19 capabilities: blend mode, global grading, color grading, RGB curves, vignette, motion presets
```

Runtime snapshot equality (45 rows) proof.

## Module: adopted-transitions (2026-11-09, declarative registry, order-sensitive)

Original `data/adopted-transitions.ts` (924 lines; 112 rows; order = donor build order — load-bearing) →

```
apps/editor-ui/src/features/editor/data/adopted-transitions/
├── index.ts                — public facade; re-exports original surface
├── types.ts                — AdoptedTransitionStatus, AdoptedTransitionDef
├── defs.ts                 — ready/partial/pending builders (exported for sibling parts)
├── catalog-base.ts         — 27 rows (base dissolve/wipe/iris/slide/zoom/page-peel/VR immersive)
├── catalog-legacy.ts       — 16 rows (donor legacy-kernel ports, _legacy aliases, CPU-ONLY tiers)
├── catalog-extended.ts     — 69 rows (vortex/blur/light/curve/warp, incl. Transformers skills)
├── catalog.ts              — ADOPTED_TRANSITIONS (composed, donor build order) + ADOPTED_TRANSITION_GROUPS
└── queries.ts              — getAdoptedTransition, getAdoptedByGroup, adoptedReadyCount (verbatim bodies)
```

Original file is unchanged-import facade (`AdoptedTransitionStatus`, `AdoptedTransitionDef`,
`ADOPTED_TRANSITIONS`, `ADOPTED_TRANSITION_GROUPS`, `getAdoptedTransition`, `getAdoptedByGroup`,
`adoptedReadyCount`). Runtime snapshot equality (112 rows + group index + wave query).
Rust parity reader (`adopted_rows`) migrated from the single file to the three family parts.

## Internal sharing (all six modules)

Module-private declarations were force-exported inside parts for sibling visibility; the entry
points re-export only the original module surface — no wider public API.

## Not restructured

`docs/50_ENGINEERING_HYGIENE/engineering/splitFiles.md` (user working file, untouched). All frozen migration/audit tools (documented in EXCLUSIONS.md).
