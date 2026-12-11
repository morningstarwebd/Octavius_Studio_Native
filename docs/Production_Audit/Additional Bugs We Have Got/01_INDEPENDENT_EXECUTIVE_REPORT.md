# OCTAVIUS-IND-UAT-001 — Independent Executive Report

**Overall: PARTIAL.** The installed editor completes a real editing workflow
(import → place → split → effects/keyframes/caption → export) and the export
pipeline produces valid files, but two drag-drop crashes, black matte/
adjustment export segments, project-name loss, and unproven pre-bake cache
consumption prevent a fuller qualification. Not release-ready.

## Confirmed defects (see 10_DEFECT_REGISTER.md)
1. **Crash on drag-drop of long real-audio video** (vd6s AV1 662 s; ai.mp4 H264 762 s) — 2/2 reproductions, WER APPCRASH 0xe0000008 ~10 s after drop; placement lost. P1.
2. **Color Matte and Adjustment Layer export as black** (matte #3B82F6 → RGB 0,0,0 in output). P1.
3. **Project name never persists** (New-dialog name and Settings edit both lost; saved file stores "Untitled Project"). P2.
4. **Width/Height spinners inert; FPS increment inert** (decrement works). P2.
5. **Keyboard Ctrl+Z does not undo timeline deletion** (toolbar Undo/Redo work). P2.
6. **Pre-bake invalidation gap**: explicit Render Previews no-ops after split/effects/duplicates/caption edits; cache consumption unproven (zero index access updates across all sessions). P2/inconclusive.
7. Export ignores In/Out (always full timeline); overlays persist/overlap. P3.

## Verified working (independent, this campaign)
Fresh project, native-dialog imports (454 MB listed ≤15 s), context-add and
drag placement (clip663), Source Monitor load/play, split, Levels effect
apply, Position X keyframes + curve (2-keyframe linear ramp, interpolated
values), caption create + custom text, toolbar undo/redo, Save As + reopen
persistence (content), full export (40,077 frames, valid h264+A AAC,
ffprobe/ffplay verified), realtime playback advance on testsrc timeline.

## Benchmark headlines
- Startup to CDP/UI ~2.5 s to endpoint, usable UI <30 s.
- Import 454 MB: listed ≤15 s (file copy ~2 s). Earlier "slow import" failures were dialog-automation misses, not processing.
- Export 22:15 timeline (320×240): 20,118→40,077 frames, ~19–160 fps varying by segment (AV1 SW decode slowest), ≈19 min wall.
- Memory: main process WS ~159–180 MB + WebView2 child ~122 MB (process-tree total >300 MB; main-process alone understates footprint).

## Unresolved risks
- Cache consumption/invalidation semantics (strip teal/olive/dark) inconclusive.
- Insert/Overwrite, media "+" button, transition drag-to-cut, trim-by-edge, clip movement: not conclusively demonstrated.
- Stress coverage reached only light levels with real instances (see 06).
