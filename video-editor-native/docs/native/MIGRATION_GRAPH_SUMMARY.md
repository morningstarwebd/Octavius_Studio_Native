# Migration graph summary

Generated from AST analysis of actual TypeScript imports. Web editor remains unchanged.

- files: 1075
- ts: 706
- tsx: 369
- local edges: 3158
- unresolved local imports: 0
- engine closure: 67
- engine-core/commands/selectors closure: 26

## Engine core closure (AST dependency order)

1. src/features/editor/audio/automation/types.ts
2. src/features/editor/audio/graph/types.ts
3. src/features/editor/data/video-effects.ts
4. src/features/editor/engine/keyframe-engine.ts
5. src/features/editor/engine/lumetri-types.ts
6. src/features/editor/engine/ripple-delete/intervals.ts
7. src/features/editor/engine/transition-overlap.ts
8. src/features/editor/interfaces/editor.ts
9. src/features/editor/media/types.ts
10. src/features/editor/player/playback-resource-counters.ts
11. src/features/editor/scene/guides/types.ts
12. src/features/editor/utils/debug-logger.ts
13. src/features/editor/audio/graph/graph-validator.ts
14. src/features/editor/data/audio-effects.ts
15. src/features/editor/utils/fonts.ts
16. src/features/editor/engine/commands.ts
17. src/features/editor/engine/selectors.ts
18. src/features/editor/engine/trim-logic.ts
19. src/features/editor/engine/engine-core.ts
20. src/features/editor/engine/ripple-delete/plan.ts
21. src/features/editor/engine/ripple-delete/apply.ts
22. src/features/editor/engine/ripple-delete/index.ts
23. src/features/editor/engine/ripple-delete/scope.ts
24. src/features/editor/engine/ripple-delete/ui-state.ts
25. src/features/editor/engine/ripple-delete/transitions.ts
26. src/features/editor/engine/ripple-delete/relationships.ts

## Top hub files by imported-by

| source | kind | local imports | external imports | imported by |
|---|---:|---:|---:|---:|
| src/features/editor/engine/engine-core.ts | ts | 8 | 0 | 145 |
| src/features/editor/engine/engine-provider.tsx | tsx | 3 | 1 | 101 |
| src/lib/utils.ts | ts | 0 | 2 | 98 |
| src/features/editor/engine/commands.ts | ts | 2 | 0 | 96 |
| src/features/editor/engine/selectors.ts | ts | 5 | 0 | 86 |
| src/components/ui/button.tsx | tsx | 1 | 3 | 54 |
| src/features/editor/engine/index.ts | ts | 6 | 0 | 51 |
| src/components/ui/input.tsx | tsx | 1 | 1 | 49 |
| src/components/ui/slider.tsx | tsx | 1 | 2 | 42 |
| src/features/editor/types/index.ts | ts | 0 | 0 | 38 |
| src/features/editor/data/video-effects.ts | ts | 0 | 0 | 35 |
| src/components/ui/scroll-area.tsx | tsx | 1 | 2 | 32 |
| src/features/editor/ai/tools/approval-policy.ts | ts | 1 | 0 | 32 |
| src/features/editor/render/export/types.ts | ts | 0 | 0 | 30 |
| src/features/editor/data/audio-effects.ts | ts | 4 | 0 | 29 |
| src/components/ui/label.tsx | tsx | 1 | 2 | 27 |
| src/features/editor/media/types.ts | ts | 0 | 0 | 26 |
| src/features/editor/utils/debug-logger.ts | ts | 0 | 0 | 26 |
| src/features/editor/store/use-layout-store.ts | ts | 2 | 1 | 24 |
| src/features/editor/ai/tools/resolve.ts | ts | 5 | 0 | 23 |
| src/features/editor/store/use-keyframe-store.ts | ts | 5 | 1 | 22 |
| src/features/editor/engine/keyframe-engine.ts | ts | 0 | 0 | 22 |
| src/features/editor/player/base-sequence.tsx | tsx | 4 | 2 | 21 |
| src/features/editor/render/diagnostics.ts | ts | 4 | 0 | 21 |
| src/features/editor/render/shared/evaluation-input.ts | ts | 3 | 0 | 20 |
| src/features/editor/store/use-store.ts | ts | 3 | 3 | 20 |
| src/components/ui/popover.tsx | tsx | 1 | 2 | 19 |
| src/features/editor/utils/fonts.ts | ts | 2 | 1 | 16 |
| src/features/editor/engine/lumetri-types.ts | ts | 0 | 0 | 16 |
| src/store/upload-store.ts | ts | 8 | 1 | 15 |
