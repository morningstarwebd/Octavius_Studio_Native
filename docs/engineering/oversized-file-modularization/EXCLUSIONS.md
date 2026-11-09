# EXCLUSIONS

## Standing exclusions (not auto-split, ever)

| Category | Paths | Reason |
|---|---|---|
| Generated font data | `apps/editor-ui/src/features/editor/data/fonts/*` | generated registries; manual review only |
| Tests | `tests/`, `*.test.ts`, `*.test.tsx`, Rust `tests.rs` | behavior contracts; separate review workflow |
| Vendor | `vendor/` | third-party source |
| Examples / scripts | `examples/`, `scripts/` | invocation contracts; fragile — manual review only |
| `filmcraft-main/`, `native/`, `verify/` | — | outside granted scope |
| CSS/SCSS, docs, binaries, `.d.ts`, images | various | not TypeScript/Rust source |
| Bands 400–500 lines | inventory `watchlist` rows | monitor-only by project policy |

## Indivisible / refused-by-tool cases

| File | Lines | Reason |
|---|---:|---|
| `apps/editor-ui/src/features/editor/data/adopted-transitions.ts` | 924 | single array literal `ADOPTED_TRANSITIONS` > 500 lines; refused pre-write; manual restructure needed |
| `apps/editor-ui/src/features/editor/ai/capability-map/categories/media-effects.ts` | 696 | single array literal; same refusal class |
| `apps/editor-ui/src/features/editor/ai/capability-map/categories/project-system.ts` | 508 | single array literal; same refusal class |

## Batch 1 rejected ledger — 56 eligible `.ts` > 500 lines, zero criterion-clean leaf modules remain

| File | Lines | Reason |
|---|---:|---|
| `apps/editor-ui/src/features/browser-agent/browser-agent-client.ts` | 1200 | browser/agent SDK client (runtime service); not a leaf; §11-critical domain |
| `apps/editor-ui/src/features/browser-agent/types.ts` | 654 | browser/agent boundary types (BrowserOwner/CredentialClass, permission-relevant); contract-complexity; 0-import leaf but permission semantics — not for mechanical split |
| `apps/editor-ui/src/features/editor/ai/capability-map/categories/media-effects.ts` | 696 | single indivisible declaration (one array literal, 696 lines); tool refuses; manual restructure required, not authorized |
| `apps/editor-ui/src/features/editor/ai/capability-map/categories/project-system.ts` | 508 | single indivisible declaration (one array literal, 508 lines); tool refuses; manual restructure required, not authorized |
| `apps/editor-ui/src/features/editor/ai/capability-map/categories/research-browser.ts` | 809 | browser domain + single declaration indivisible? no — but browser/agent-critical domain; excluded |
| `apps/editor-ui/src/features/editor/ai/capability-map/categories/timeline.ts` | 767 | timeline; forbidden domain |
| `apps/editor-ui/src/features/editor/ai/gateway/gateway-client.ts` | 628 | AI gateway IPC streaming runtime; not a leaf; behavior-heavy |
| `apps/editor-ui/src/features/editor/ai/gateway/gateway-model.ts` | 1161 | AI gateway model/runtime (telemetry, budgets, IPC); not a leaf utility |
| `apps/editor-ui/src/features/editor/ai/hooks/use-agent-chat.ts` | 845 | React hook; excluded (React lifecycle) and AI-critical |
| `apps/editor-ui/src/features/editor/ai/runtime/agent-tasks.ts` | 879 | AI runtime; not a leaf; heavy deps |
| `apps/editor-ui/src/features/editor/ai/slash-commands.ts` | 554 | AI command parser with engine-core runtime deps; not low-dependency |
| `apps/editor-ui/src/features/editor/ai/tools/audio-tools.ts` | 538 | audio; forbidden domain |
| `apps/editor-ui/src/features/editor/ai/tools/browser-tools.ts` | 1249 | browser/agent AI tools; forbidden (browser domain) and runtime |
| `apps/editor-ui/src/features/editor/ai/tools/capability-planner.ts` | 833 | AI tooling runtime; not low-dependency |
| `apps/editor-ui/src/features/editor/ai/tools/media-search-tools.ts` | 586 | AI tooling runtime; not low-dependency |
| `apps/editor-ui/src/features/editor/ai/tools/media-workflow.ts` | 1011 | AI tooling runtime; not low-dependency |
| `apps/editor-ui/src/features/editor/audio/dsp/processors.ts` | 942 | audio; forbidden domain |
| `apps/editor-ui/src/features/editor/data/audio-effects/categories/delay-reverb.ts` | 605 | audio; forbidden domain |
| `apps/editor-ui/src/features/editor/data/video-effects/categories/color.ts` | 748 | color-grading data registry; runtime imports; not a leaf; rendering-adjacent |
| `apps/editor-ui/src/features/editor/engine/commands.ts` | 940 | engine command builders; engine domain; runtime deps |
| `apps/editor-ui/src/features/editor/engine/engine-core/reducer.ts` | 1714 | engine core reducer; highest-risk state code; forbidden in practice |
| `apps/editor-ui/src/features/editor/engine/engine-core/types.ts` | 656 | engine core domain; runtime imports (debug-logger, bridges); not low-dependency |
| `apps/editor-ui/src/features/editor/engine/keyframe-engine.ts` | 865 | timeline; forbidden domain |
| `apps/editor-ui/src/features/editor/engine/selectors.ts` | 853 | engine state selectors; engine domain; runtime deps (engine-core, lumetri) |
| `apps/editor-ui/src/features/editor/engine/silence-detection.ts` | 832 | audio; forbidden domain |
| `apps/editor-ui/src/features/editor/player/animated/presets.ts` | 689 | playback/player animation presets; forbidden domain |
| `apps/editor-ui/src/features/editor/player/native-preview-scrub.ts` | 551 | playback; forbidden domain |
| `apps/editor-ui/src/features/editor/player/native-preview-shared.ts` | 914 | playback; forbidden domain |
| `apps/editor-ui/src/features/editor/player/native-preview.ts` | 762 | playback; forbidden domain |
| `apps/editor-ui/src/features/editor/player/native-transport-driver.ts` | 600 | playback; forbidden domain |
| `apps/editor-ui/src/features/editor/player/styles.ts` | 531 | playback; runtime style computation |
| `apps/editor-ui/src/features/editor/render/backends/webgl.ts` | 1211 | WebGL; forbidden domain |
| `apps/editor-ui/src/features/editor/render/color-grading-engine.ts` | 782 | rendering; forbidden domain |
| `apps/editor-ui/src/features/editor/render/color-grading-pipeline.ts` | 572 | rendering; forbidden domain |
| `apps/editor-ui/src/features/editor/render/diagnostics.ts` | 842 | rendering; diagnostics but render-domain |
| `apps/editor-ui/src/features/editor/render/effect-executor.ts` | 503 | rendering; forbidden domain |
| `apps/editor-ui/src/features/editor/render/gpu-video-wrapper/uniforms.ts` | 815 | rendering/GPU; forbidden domain |
| `apps/editor-ui/src/features/editor/render/native-export-adapter.ts` | 898 | export; forbidden domain |
| `apps/editor-ui/src/features/editor/render/preview-cache/invalidate-rules.ts` | 541 | render preview-cache; forbidden domain |
| `apps/editor-ui/src/features/editor/render/preview-cache/manager.ts` | 591 | render preview-cache; forbidden domain |
| `apps/editor-ui/src/features/editor/render/preview-cache/opfs-storage.ts` | 532 | render preview-cache/storage; forbidden domain |
| `apps/editor-ui/src/features/editor/render/proxy-generator.ts` | 559 | rendering; forbidden domain |
| `apps/editor-ui/src/features/editor/render/render-orchestrator.ts` | 853 | rendering; forbidden domain |
| `apps/editor-ui/src/features/editor/render/render.worker.ts` | 836 | rendering; forbidden domain |
| `apps/editor-ui/src/features/editor/render/shared/canonical.ts` | 562 | byte-exact cross-language contract with Rust canonical serializer; contract-complexity; not low-risk |
| `apps/editor-ui/src/features/editor/render/shared/caption-word-evaluator.ts` | 1231 | rendering; forbidden domain |
| `apps/editor-ui/src/features/editor/render/shared/compile-scene.ts` | 612 | rendering; forbidden domain |
| `apps/editor-ui/src/features/editor/render/shared/pipeline-instrumentor.ts` | 772 | render pipeline audit instrumentation; render-domain; forbidden domain |
| `apps/editor-ui/src/features/editor/render/shared/renderers/canvas-renderer.ts` | 725 | rendering; forbidden domain |
| `apps/editor-ui/src/features/editor/render/shared/snapshot-validator.ts` | 547 | export snapshot validation; export-domain; forbidden domain |
| `apps/editor-ui/src/features/editor/render/transition-debug.ts` | 1237 | rendering (transition debug overlay); forbidden domain |
| `apps/editor-ui/src/features/editor/render/transition-engine.ts` | 614 | rendering; forbidden domain |
| `apps/editor-ui/src/features/editor/store/use-keyframe-store.ts` | 845 | timeline store; timeline domain; forbidden domain |
| `apps/editor-ui/src/features/editor/store/use-preset-store.ts` | 657 | preset store; runtime zustand store; not a leaf utility |
| `apps/editor-ui/src/features/editor/timeline/items/video.ts` | 574 | timeline; forbidden domain |
| `apps/editor-ui/src/store/upload-store.ts` | 1200 | store; runtime upload logic (network/progress); not a leaf utility |


## Notes on the files SPLIT by this project (see ARCHITECTURE_MAP.md)

`video-transitions.ts`, `lumetri-types.ts`, `css-keyframes.ts`.

## Frozen migration artifacts (not modified by policy)

`rust/engine/tools/migration/*`, `rust/engine/tools/audit/*`, audit `*.json`/`*.txt`,
`transitions_registry.rs` doc comment, `extract-*-inventory.cjs`, `generate_gallery_golden.ts` —
historical snapshots of the pre-split layout (`video-editor/...` paths; fail differently in this
checkout by design). Rewriting frozen history is incorrect; documented, not edited.

## `.split_backup_*` / `.split_report.json`

Tool artifacts; git-ignored; never deleted during this task.
