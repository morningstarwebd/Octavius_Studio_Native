# 05 — Timeline Engine Audit

## Findings

### TL-001 — Zero Clip or Track Virtualization in `TimelineTracksLayer`
- **Status**: CONFIRMED BOTTLENECK
- **Severity**: High | **Classification**: React rendering overhead / Main-thread blocking
- **Source**: `apps/editor-ui/src/features/editor/timeline/timeline-tracks-layer.tsx:241-306`
- **Technical Cause**: `TimelineTracksLayer` maps over **all** `clips` (`clips.map((clip) => <TimelineClip ... />)`) and all `trackGroups` without horizontal (time-range) or vertical (track-row) virtualization. Every clip in the project mounts DOM nodes, waveform/spectrogram canvases, and store subscriptions (`useEngineSelector((s) => s.clips[clipId])` in `audio-waveform.tsx:173` and `clip-spectrogram.tsx:70`).
- **Impact**: As timeline clip count grows, DOM size, React reconciliation time, and zoom/pan layout recalculation scale linearly with total project clips rather than visible viewport clips.
- **Correction**: Virtualize `clips` against `[visibleStartMs - overscan, visibleEndMs + overscan]` and virtualize vertical track rows when track count exceeds viewport height.

### TL-002 — `Timeline` Subscribes to Full `clips` and `tracks` Collections
- **Status**: CONFIRMED BOTTLENECK
- **Severity**: Medium | **Classification**: React rendering overhead / State-management overhead
- **Source**: `apps/editor-ui/src/features/editor/timeline/timeline.tsx:94-100, 142`
- **Technical Cause**: `Timeline` subscribes to `selectOrderedTracks`, `selectAllClips`, `selectTransitions`, `selectSelection`, `zoom`, `sequenceDuration`, and `naturalEndMs`. Any mutation to any clip's effect parameter, name, or keyframe produces a new `clips` array reference, re-running `useTimelineGeometry` and re-reconciling `TimelineTracksLayer` even when no clip's `display` range or `trackId` changed.
- **Correction**: Separate layout geometry state (`id, trackId, display, type`) from clip payload/effect state, or memoize `TimelineClip` with shallow-equal layout props.

### TL-003 — Playhead Imperative Positioning Good, But Other Components Still Subscribe to `playheadTime`
- **Status**: CONFIRMED (Mixed)
- **Source**: `apps/editor-ui/src/features/editor/timeline/playhead.tsx:110-121`
- **Observation**: `Playhead` correctly updates `playheadRef.current.style.left` imperatively without React re-renders. However, `Playhead` still calls `useLayoutEffect` without a dependency array (`playhead.tsx:126-135`), running on every render of `Playhead`.
