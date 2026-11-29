# 07 — Effect Control, Keyframe and Curves Audit

## Findings

### EFF-001 — `KeyframePanel` and `CurveTab` Subscribe to Entire `clips` Dictionary & `playheadTime`
- **Status**: CONFIRMED BOTTLENECK
- **Severity**: High | **Classification**: React rendering overhead / State-management overhead
- **Source**:
  - `apps/editor-ui/src/features/editor/panels/keyframe-panel.tsx:136-143`
  - `apps/editor-ui/src/features/editor/curves/graph/curve-tab.tsx:62-67`
- **Technical Cause**: Both components subscribe to:
  1. `allClips = useEngineSelector((p) => p.clips ?? {})` — any change to any clip in the project triggers a re-render.
  2. `playheadTime = useEngineSelector(selectPlayheadTime, { skipPlayhead: false })` — every 10 Hz `SET_PLAYHEAD` tick during playback triggers a full React re-render of `KeyframePanel` and `CurveTab` (including re-running `getAnimatedPropertiesForClip` and sorting keyframes in `CurveTab`).
- **Correction**: Select only the active clip by ID (`s.clips?.[activeId]`), and move the playhead indicator in `KeyframePanel` and `CurveTab` to an imperative DOM/canvas subscription (matching `timeline/playhead.tsx`).

### EFF-002 — `ColorWorkspace` Subscribes to Entire `clips` Dictionary
- **Status**: CONFIRMED BOTTLENECK
- **Severity**: Medium | **Classification**: React rendering overhead
- **Source**: `apps/editor-ui/src/features/editor/panels/color-workspace.tsx:64-67` (and `effects-list.tsx:20`, `layer-grade-stack.tsx:32`)
- **Technical Cause**: Subscribes to `s.clips ?? {}` instead of selecting only the active/selected clip ID.

### EFF-003 — `EffectParamCoalescer` and `native-preview-revision.ts` Coalescing Is Sound, But Render Still Blocks on Readback
- **Status**: CONFIRMED (Mixed)
- **Source**:
  - `apps/editor-ui/src/features/editor/engine/effect-param-coalescer.ts:82-141` (1 update/rAF per `(clipId, effectId, paramKey)`)
  - `apps/editor-ui/src/features/editor/player/native-preview-revision.ts:45, 112-180` (`DRAG_PREVIEW_THROTTLE_MS = 33`, trailing `120ms` full-quality debounce)
- **Observation**: The frontend coalescing and throttling architecture is well-designed, but each 33ms drag preview still hits `octavius_render_frame` -> `paused_preview_context.lock()` -> GPU readback -> `FrameStream` IPC.
