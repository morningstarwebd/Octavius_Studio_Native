# ARCHITECTURE_MAP — video-transitions split

## Original file

`apps/editor-ui/src/features/editor/data/video-transitions.ts` (738 lines)

Responsibility: static transition catalog — category types, `TransitionControl`/`VideoTransitionDef`
shapes, reusable `durationControl`/`directionControl`/`easingControl`/`softnessFactor` control
presets, the built-in transition definitions (dissolves, irises, wipes, zoom, page-peel, all
Film Impact families), the aggregate registry (`VIDEO_TRANSITIONS`, `ADOPTED_VIDEO_TRANSITIONS`),
enable/disable sets, category labels and order.

## New layout

```
apps/editor-ui/src/features/editor/data/
└── video-transitions/          (directory replaces the module file)
    ├── index.ts                (3 lines — public facade, re-exports the ORIGINAL surface only)
    ├── transitions-base.ts     (492 lines — types + control presets + built-in catalog)
    └── transitions-extended.ts (252 lines — registry aggregates, disable sets, labels, order)
```

## Responsibilities

| Module | Contains | Depends on |
|---|---|---|
| `transitions-base.ts` | `TransitionCategory`, `TransitionControlType`, `TransitionControl`, `VideoTransitionDef` types; `durationControl`, `directionControl`, `easingControl`, `softnessFactor` control presets; all built-in transition definitions (dissolves, irises, page peel, slides, wipes, zoom, Film Impact animation + distortion families); internal factory helpers (`makeFilmImpactAnimation`, `makeFilmImpactDistortion`) | nothing (leaf) |
| `transitions-extended.ts` | Essentials/smart-tools/transformers/immersive Film Impact families, `DISABLED_TRANSITION_CATEGORIES`, `DISABLED_TRANSITION_KINDS`, `isTransitionDisabled`, `VIDEO_TRANSITIONS`, `getTransitionDef`, `ADOPTED_VIDEO_TRANSITIONS`, `getTransitionsByCategory`, `TRANSITION_CATEGORY_LABELS`, `TRANSITION_CATEGORY_ORDER` | `transitions-base` (one-directional) |
| `index.ts` | Public re-exports of exactly the original 12 exported names | `transitions-base`, `transitions-extended` |

## Public contract compatibility

- Importing the path `@/features/editor/data/video-transitions` (and relative equivalents)
  resolves to the new `index.ts` — every existing import site compiles unchanged.
- Public export surface compared with the TypeScript Compiler API on the original
  (restored from backup) vs the new `index.ts`: **identical, 12/12 entries**
  (`TransitionCategory`, `TransitionControlType`, `TransitionControl`, `VideoTransitionDef`
  [types]; `DISABLED_TRANSITION_CATEGORIES`, `isTransitionDisabled`, `VIDEO_TRANSITIONS`,
  `getTransitionDef`, `ADOPTED_VIDEO_TRANSITIONS`, `getTransitionsByCategory`,
  `TRANSITION_CATEGORY_LABELS`, `TRANSITION_CATEGORY_ORDER` [values]).
- No default export existed; none was introduced.
- No deep import into the part files exists anywhere in `src/`.

## Internal sharing (intentional, documented)

Declarations that were module-private in the original file (e.g. `CROSS_DISSOLVE`,
`durationControl`) are now `export`ed by the part files so the sibling part can
import them. They are **not** re-exported by `index.ts`, so the module's public
API is unchanged. This is the minimum mechanical visibility change required to keep
modules linkable; see DECISIONS.md “Forced part-level exports”.

## Known structural artifacts

- `index.ts` re-export lines exceed Biome's default 80-column width; Biome reports
  the same `format` fingerprint on the three generated files (baseline had 1 for the
  single original file). No Biome rule kind was violated other than formatter width;
  no autofix was applied (mechanical restructuring stays format-clean by policy).
- The entry point is 3 lines and carries only re-exports — it adds no behavior.
