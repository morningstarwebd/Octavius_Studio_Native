# Migration graph summary

Generated from AST analysis of actual TypeScript imports. Web editor remains unchanged.

- files: 1400
- ts: 1014
- tsx: 386
- local edges: 4223
- unresolved local imports: 0
- engine closure: 105
- engine-core/commands/selectors closure: 32

## Engine core closure (AST dependency order)

1. src/features/editor/data/audio-effects
2. src/features/editor/data/video-transitions.ts
3. src/features/editor/engine/engine-core
4. src/features/editor/engine/keyframe-engine.ts
5. src/features/editor/engine/lumetri-types.ts
6. src/features/editor/engine/ripple-delete
7. src/features/editor/interfaces/editor.ts
8. src/features/editor/media/types.ts
9. src/features/editor/player/playback-resource-counters.ts
10. src/features/editor/scene/guides/types.ts
11. src/features/editor/transitions/easing.ts
12. src/features/editor/engine/transition-overlap.ts
13. src/features/editor/engine/trim-logic.ts
14. src/features/editor/transitions/params.ts
15. src/features/editor/engine/commands.ts
16. src/features/editor/utils/fonts.ts
17. src/features/editor/engine/selectors.ts
18. src/features/editor/utils/perf-mode.ts
19. src/features/editor/render/perf-probe.ts
20. src/features/editor/engine/engine-core.ts
21. src/features/editor/engine/engine-core/commands.ts
22. src/features/editor/engine/engine-core/factories.ts
23. src/features/editor/engine/engine-core/index.ts
24. src/features/editor/engine/engine-core/reducer.ts
25. src/features/editor/engine/engine-core/store.ts
26. src/features/editor/engine/engine-core/types.ts
27. src/features/editor/render/diagnostics.ts
28. src/features/editor/render/media-monitor.ts
29. src/features/editor/render/phase-timer.ts
30. src/features/editor/render/raf-monitor.ts
31. src/features/editor/render/webgl-tracker.ts
32. src/features/editor/utils/debug-logger.ts

## Top hub files by imported-by

| source | kind | local imports | external imports | imported by |
|---|---:|---:|---:|---:|
| src/features/editor/engine/commands.ts | ts | 3 | 0 | 120 |
| src/lib/utils.ts | ts | 0 | 2 | 104 |
| src/features/editor/engine/engine-provider.tsx | tsx | 6 | 1 | 97 |
| src/features/editor/engine/selectors.ts | ts | 5 | 0 | 86 |
| src/features/editor/bridge/dispatch-facade.ts | ts | 7 | 0 | 73 |
| src/components/ui/button.tsx | tsx | 1 | 3 | 54 |
| src/features/editor/bridge/native-event-bridge.ts | ts | 1 | 0 | 52 |
| src/components/ui/input.tsx | tsx | 1 | 1 | 51 |
| src/components/ui/slider.tsx | tsx | 1 | 2 | 42 |
| src/features/editor/ai/tools/approval-policy.ts | ts | 1 | 0 | 35 |
| src/components/ui/scroll-area.tsx | tsx | 1 | 2 | 32 |
| src/components/ui/label.tsx | tsx | 1 | 2 | 27 |
| src/features/editor/ai/tools/resolve.ts | ts | 3 | 0 | 25 |
| src/features/editor/engine/keyframe-engine.ts | ts | 0 | 0 | 25 |
| src/features/editor/render/export/types.ts | ts | 1 | 0 | 24 |
| src/features/editor/store/use-layout-store.ts | ts | 3 | 1 | 23 |
| src/features/editor/utils/debug-logger.ts | ts | 1 | 0 | 23 |
| src/features/editor/render/shared/evaluation-input.ts | ts | 5 | 0 | 22 |
| src/features/editor/store/use-keyframe-store.ts | ts | 7 | 1 | 22 |
| src/features/editor/data/video-transitions.ts | ts | 0 | 0 | 21 |
| src/features/editor/player/native-transport-driver.ts | ts | 12 | 0 | 21 |
| src/features/editor/bridge/preview-diag.ts | ts | 1 | 0 | 20 |
| src/store/upload-store.ts | ts | 13 | 1 | 20 |
| src/components/ui/popover.tsx | tsx | 1 | 2 | 19 |
| src/features/editor/player/native-audio-driver.ts | ts | 6 | 0 | 19 |
| src/features/editor/transitions/params.ts | ts | 1 | 0 | 19 |
| src/features/editor/engine/lumetri-types.ts | ts | 0 | 0 | 18 |
| src/features/editor/render/diagnostics.ts | ts | 6 | 0 | 18 |
| src/features/editor/audio/automation/types.ts | ts | 0 | 0 | 17 |
| src/features/editor/data/video-effects/types.ts | ts | 0 | 0 | 17 |
| src/features/editor/player/native-preview.ts | ts | 4 | 0 | 17 |
| src/features/editor/ai/tools/registry.ts | ts | 35 | 1 | 16 |
| src/features/editor/bridge/native-content-driver.ts | ts | 3 | 0 | 16 |
| src/features/editor/utils/fonts.ts | ts | 2 | 1 | 16 |
| src/features/editor/data/fonts/types.ts | ts | 0 | 0 | 15 |
