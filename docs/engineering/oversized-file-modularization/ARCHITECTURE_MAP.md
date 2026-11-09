# ARCHITECTURE_MAP

## Module: video-transitions (split 2026-11-09)

Original `apps/editor-ui/src/features/editor/data/video-transitions.ts` (738 lines) →

```
apps/editor-ui/src/features/editor/data/
└── video-transitions/
    ├── index.ts                — public facade (3 lines of multiline re-exports; Biome-clean)
    ├── transitions-base.ts     — 492 lines — TransitionCategory / TransitionControlType /
    │                            TransitionControl / VideoTransitionDef types; control presets
    │                            (durationControl, directionControl, easingControl, softnessFactor);
    │                            built-in transition definitions
    └── transitions-extended.ts — 252 lines — Film Impact essentials/smart-tools/transformers/immersive,
                                 DISABLED_TRANSITION_*, isTransitionDisabled, VIDEO_TRANSITIONS,
                                 getTransitionDef, ADOPTED_VIDEO_TRANSITIONS, getTransitionsByCategory,
                                 TRANSITION_CATEGORY_LABELS, TRANSITION_CATEGORY_ORDER
```

Public path `@/features/editor/data/video-transitions` unchanged (facade resolves it).
Surface 12/12 identical. Deps one-directional extended → base. No cycles.

## Module: lumetri-types (split 2026-11-09, after test migration)

Original `apps/editor-ui/src/features/editor/engine/lumetri-types.ts` (530 lines) →

```
apps/editor-ui/src/features/editor/engine/lumetri-types/
├── index.ts                — public facade, multiline re-exports
├── model.ts                — LumetriColorParams + all nested params interfaces (Mask/BasicCorrection/
│                            WhiteBalance/Light/Creative/Adjustments/Curves/RGB/HueSat/ColorWheels/
│                            HSLSecondary/HSLKey/HSLSelectors/Refine/HSLCorrection/Vignette),
│                            LUMETRI_DEFAULTS, *_OPTIONS constants, create* factories, reset*,
│                            clampLumetriValue, getLumetriDefault
└── validation-helpers.ts   — clampLumetriParams, isLumetriColorParams, parse-time guard helpers
```

Public path unchanged. Surface 32/32 identical. Deps one-directional validation-helpers → model.

## Module: css-keyframes (split 2026-11-09, after test migration)

Original `apps/editor-ui/src/features/editor/player/animated/css-keyframes.ts` (546 lines) →

```
apps/editor-ui/src/features/editor/player/animated/css-keyframes/
├── index.ts                — public facade, multiline re-exports
├── gallery-keyframes.ts    — AnimationPhase, getKeyframeFor, KEYFRAMES_CSS template, injection flags
│                            (ensureKeyframesInjected), computeAnimationStyle, easing functions,
│                            lerp, FrameBasedAnimationName (used by the parity + gallery contract
│                            tests as the CSS-property reference)
└── frame-based-style.ts    — computeFrameBasedStyle, resolveGalleryAnimation
│                            (frame-based caption animation runtime; carries case "flipEntry" / "flip"
│                            rotateY arms)
```

Public path unchanged. Surface 7/7 identical. Deps one-directional frame-based-style → gallery-keyframes.
No cycles.

## Internal sharing (all three modules)

Module-private top-level declarations were force-exported inside part files (sibling visibility);
the facades re-export ONLY the original module surface — no wider public API.

## Not restructured

`adopted-transitions.ts` — refused by tool (single array-literal declaration > 500 lines).
`docs/splitFiles.md` — user working file, untouched.
Everything else — see EXCLUSIONS.md (batch authored-out ledger).
