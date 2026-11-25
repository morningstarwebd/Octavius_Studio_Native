# Ripple Edit Tool — Fix & Implementation Documentation

## 1. Overview
This documents the implementation and bug-fixes for the **non-destructive Trim + Ripple Edit**
tool in the browser NLE (`D:\caption-tool-master\video-editor`, Next.js / React / TypeScript / Remotion).

The tool lets the user drag a clip's edge to:
- **Trim** a clip non-destructively (reveal hidden source media via the `trim` in/out window
  while the `display` box on the timeline stays 1:1 with the selected source window).
- **Ripple** — when the dedicated **Ripple (B)** tool is active, dragging an edge shifts every
  downstream clip on every track (captions included) so the timeline reflows.

Decisions locked with the user:
- Ripple = dedicated tool (B), **not** a global toggle.
- Scope = Trim + Ripple + linked-AV + caption/transition sync only.
- **Hybrid recovery bounds**: `insertionIn`/`insertionOut` = soft bounds (default drag);
  **Shift-drag / "Expand to Master Source"** = `recovery:"full"` reaching the hard bound
  `[0, sourceDuration*1000]`. No `sourceStart` field is used (hard bound is always `[0, sourceDuration*1000]`).
- Non-ripple trim: orphaned captions are allowed (least destructive); they are NOT moved.
  Ripple moves them.
- Transitions: **never auto-grow, only shrink** (removed if a handle collapses below `MIN_CLIP_MS`).
- Exporter must stay stable regardless of trim/ripple state (it only consumes final `display` + `trim`).

## 2. What Was Done

### 2.1 Data model (`engine-core.ts`)
- Added `insertionIn?: number` and `insertionOut?: number` (ms) to `Clip`.
- Added `TRIM_CLIP_EDGE` to the `EditorCommand` union:
  `{ clipId, edge:"left"|"right", newTrim:{from,to}, ripple:boolean, recovery?:"soft"|"full" }`.
- Added a reducer case for `TRIM_CLIP_EDGE` that calls `computeTrimEdge` and merges the result.
- Added `"TRIM_CLIP_EDGE"` to `EDIT_MUTATION_COMMANDS` (so trimming triggers the play-start
  stabilization gate).

### 2.2 Core trim/ripple engine — NEW `engine/trim-logic.ts` (pure, side-effect-free)
Exports: `MIN_CLIP_MS = 100`, `hardBoundsMs`, `softBoundsMs`, `clampTrim`, `computeTrimEdge`,
`TrimEdgePayload`, `TrimEdgeResult`.

Anchoring rules (the heart of correct ripple):
- **Tail (right-edge) trim** always anchors the clip **START**; the tail moves.
- **Head (left-edge) trim, NON-ripple** anchors the **TAIL** (the head edge moves).
- **Head (left-edge) trim, RIPPLE** anchors the **START** instead, so the tail and every
  downstream clip genuinely ripple (mathematically correct ripple for a head edit).

Key behaviors:
- `clampTrim` keeps the window within `[lo, hi]` with a `MIN_CLIP_MS` minimum.
- `computeTrimEdge` recomputes `display` from the clamped source window (speed handled separately).
- **Linked-AV**: link-group partners shift source + display by the same delta (mirroring the
  primary's anchor so they never desync).
- **Ripple**: every other clip with `display.from >=` the primary's right edge shifts by the
  ripple `delta` across ALL tracks (captions included).
- **Transitions**: `clampTransitionDuration` shrinks a transition to the new available handle;
  never grows; removed if a handle < `MIN_CLIP_MS`.
- `display.from` is **always clamped >= 0** (the reveal window is capped to the space available
  before timeline 0), so the exporter never receives a negative `startFrom`.

Keyframe audit (mandatory blocker): `Keyframe.time` is **clip-local** (per `keyframe-engine.ts`),
so trimming edges needs no keyframe remapping. `trim-logic.ts` never touches keyframes.

### 2.3 Command builder (`engine/commands.ts`)
- Added `trimClipEdge(...)` that returns the `TRIM_CLIP_EDGE` command.

### 2.4 Timeline UI (`timeline/timeline.tsx`)
- Added `startClipTrimDrag(clip, edge, e)` bound to real clip **edge-resize handles**
  (left/right `<div>`s with `z-20`, title: *"Drag to trim · Hold Shift to extend beyond source
  selection"*).
- Frame-snapped; `requestAnimationFrame`-throttled; one undo entry via `beginBatch`/`endBatch`.
- `recovery = shiftKey ? "full" : "soft"`; `ripple = activeTool === "rippleEdit"`.
- **Removed the dead, destructive `rippleTrimLeft` function** (it split + deleted the clip's left
  half and shifted downstream — the cause of "click → clip weirdly shortens").
- `handleClipClick` for the `rippleEdit` tool now only **selects** the clip + its linked group
  (ripple is performed by dragging the edge handles).

### 2.5 Ripple indicator (`editing-toolbar.tsx`)
- Shows a **"RIPPLE ACTIVE"** badge when `activeTool === "rippleEdit"`.

### 2.6 Export guard (`render/export/snapshot.ts`)
- Added `safeTrim()` which clamps every clip to `[0, sourceDuration*1000]`, asserts
  `trim.to > trim.from`, logs `"Invalid clip state detected"`, and clamps defensively before
  handing frames to Remotion.

### 2.7 Insertion bounds wired at clip-creation sites
- `store/upload-store.ts` (~line 368): `insertionIn:0, insertionOut:durationMs` for normal clips.
- `panels/source-control-panel.tsx` (~line 252): `insertionIn/insertionOut` from the Source-panel
  In/Out selection (the key hybrid-recovery case).
- `scene/droppable.tsx` (~line 187): `insertionIn:0, insertionOut:durationMs` on drop.
- **Audio fix** (`store/upload-store.ts`, extracted-audio clip): added
  `sourceDuration: durationSec`, `insertionIn: 0`, `insertionOut: durationSec * 1000` — previously
  the audio clip had **no `sourceDuration`**, so `hardBoundsMs` collapsed to the *current trimmed
  window* and the audio could never be lengthened back to full.

## 3. Bugs Fixed
1. **`Cannot read properties of undefined (reading 'state')`** when clicking a clip with the Ripple
   tool — `const stateDispatch = engineStore.dispatch` was called unbound (lost `this`). Fixed by
   calling `engineStore.dispatch(...)` directly (and ultimately removed the function entirely).
2. **`startFrom must be >= 0 got -229`** — left-edge trim computed
   `display.from = clip.display.to - newDuration`, going negative when more head-source was revealed
   than fits before timeline 0. Fixed by capping the reveal window so `display.from >= 0` and
   re-clamping `trim`; ripple/linked clips also clamped to `>= 0`.
3. **Ripple moved downstream the wrong way** — head ripple previously anchored the tail, so the
   `delta` derived from the head's motion pushed downstream *away* (gap grew). Rewrote anchoring so
   a head ripple anchors the clip START and downstream genuinely ripples (left / right correctly).
4. **Extracted audio could not be lengthened** — missing `sourceDuration` collapsed the hard bound
   to the trimmed window. Added full-source bounds to the extracted audio clip.

## 4. Files Changed
- `src/features/editor/engine/engine-core.ts`
- `src/features/editor/engine/trim-logic.ts` (new)
- `src/features/editor/engine/commands.ts`
- `src/features/editor/timeline/timeline.tsx`
- `src/features/editor/editing-toolbar.tsx`
- `src/features/editor/render/export/snapshot.ts`
- `src/store/upload-store.ts`
- `src/features/editor/panels/source-control-panel.tsx`
- `src/features/editor/scene/droppable.tsx`
- `src/features/editor/engine/tests/trim-logic.test.ts` (new)

## 5. Tests
`engine/tests/trim-logic.test.ts` — **15/15 passing**. Covers: bounds + `clampTrim`,
soft vs full (hybrid) recovery, all-track ripple (+ captions), linked-AV sync, transition
shrink-only, no-negative/valid `display`, sourceDuration-enabled lengthening, and a left-edge
ripple regression (start anchored, downstream pulled left).

## 6. Known Limitations / Notes
- Pre-existing type errors remain (NOT regressions): `timeline.tsx` `TimelineMarker`,
  `upload-store.ts` `Transform` missing `anchorX/anchorY`, legacy `engine/trim-engine.ts`.
- In non-ripple mode, a clip at the very start of the timeline (display.from = 0) cannot reveal
  extra head-source by dragging its LEFT edge (would go before 0) — lengthen via the RIGHT edge or
  move the clip first.
- Dead legacy trim files (`engine/trim-engine.ts`, `engine/subsystems/trim-engine.ts`,
  `use-tool-behavior.ts` handleTrim) remain unimported; safe to delete later.
