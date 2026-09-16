# Runtime-reference native boundaries

This document records the complete behavioral trace for the two TS commands that
carry live runtime object references. They are intentionally **not** implemented
as serializable Rust values in `octavius-core`.

## Gate

Status: `BLOCKED_BY_NATIVE_BOUNDARY`

No placeholder `unknown`, JSON `null`, weak-handle enum variant, or reducer
mutation has been added to satisfy the command inventory. The commands remain
outside the serializable `Project` contract until their native owners exist.

---

## 1. `SET_PLAYER_REF`

### Command contract

- Reducer:
  `video-editor/src/features/editor/engine/engine-core.ts:2589`
- Command type:
  `video-editor/src/features/editor/engine/engine-core.ts:893`
- Factory:
  `video-editor/src/features/editor/engine/commands.ts:849`
- Reducer mutation:
  `{ ...state, playerRef: command.payload.ref }`
- TS state field:
  `Project.playerRef: unknown`, initialized to `null` in
  `video-editor/src/features/editor/engine/engine-core.ts:605`.

### Actual source type

The command parameter is typed `unknown`, but all browser consumers pass or
interpret a Remotion player:

- Type import: `PlayerRef` from `@remotion/player`
  (`video-editor/src/features/editor/engine/engine-hooks.ts:275`).
- Type guard:
  `video-editor/src/features/editor/engine/engine-hooks.ts:278`
  requires `play`, `pause`, `seekTo`, and `addEventListener`.
- `getPlayerRefFromState`:
  accepts either the direct `PlayerRef` or `{ current: PlayerRef }`
  (`video-editor/src/features/editor/engine/engine-hooks.ts:289`).
- Legacy Zustand shape is
  `React.RefObject<PlayerRef> | null`
  (`video-editor/src/features/editor/store/use-store.ts:49`).
- Player component dispatches the **direct `PlayerRef`** on mount and `null` on
  unmount
  (`video-editor/src/features/editor/player/player.tsx:484`).

### Lifetime

- Created by the Remotion `<Player ref={playerCallbackRef}>` callback ref when
  the live player mounts.
- Replaced by the callback ref when the player identity changes.
- Explicitly cleared to `null` when the live player unmounts, including during
  cache fast-path transitions.
- Not project data. It cannot be serialized or restored from saved project JSON.

### Consumers and accessed behavior

Direct engine-store consumers:

1. `usePlayerRef` and `getPlayerRefFromState`:
   `video-editor/src/features/editor/engine/engine-hooks.ts:289`.
2. Timeline frame clock and playhead synchronization:
   `video-editor/src/features/editor/hooks/use-timeline-events.ts:47`.
3. Transport, header, playhead, decibel meter, mini-timeline, color workspace,
   and editor meter components via `usePlayerRef`.
4. Keyframe playback samples `state.playerRef.getCurrentFrame()`:
   `video-editor/src/features/editor/hooks/use-keyframe-playback.ts:113`.
5. Clip-local keyframe time uses the player frame clock:
   `video-editor/src/features/editor/engine/clip-time.ts:26`.
6. Scene seek events:
   `video-editor/src/features/editor/scene/interactions.tsx:131`.
7. Frame capture:
   `video-editor/src/features/editor/ai/runtime/frame-capture.ts:52`.

Legacy or local player refs used by adjacent hooks/components include play,
pause, seek, frame-update listeners, and cached/segment render paths:

- `video-editor/src/features/editor/hooks/use-player-events.ts:27`
- `video-editor/src/features/editor/hooks/use-player-engine-sync.ts:22`
- `video-editor/src/features/editor/player/player.tsx:487`
- `video-editor/src/features/editor/render/export-v2/render-session.tsx:96`
- `video-editor/src/features/editor/render/preview-cache/clip-render.tsx:88`
- `video-editor/src/features/editor/render/preview-cache/segment-render.tsx:104`

Minimum observed interface:

```ts
{
  play(): void
  pause(): void
  seekTo(frame: number): void
  getCurrentFrame?(): number
  addEventListener(event, listener): void
  removeEventListener(event, listener): void
  setPlaybackRate?(rate: number): void
  isPlaying?(): boolean
}
```

Events observed: `frameupdate`, `play`, `pause`, `seeked`.

### Playback/UI consequences

- During live playback, the timeline playhead is derived from the player's actual
  current frame, not the logical `ui.playheadTime`.
- Seeking through the timeline seeks the live player and also updates engine
  transport state.
- Keyframe creation uses the player frame as canonical timeline time while
  playing.
- The decibel meter, color transport, caption UI, mini-timeline, and frame
  capture depend on the live frame clock.
- When the cached segment path owns playback, the live player ref can be null;
  consumers must then use the cached `<video>` clock.

### Browser dependency

`@remotion/player` renders DOM media/video elements and manages a browser media
clock. Its `PlayerRef` is an imperative React object, not a value object.

### Required native boundary

A non-serializable `octavius-playback` handle must own the native media clock
and renderer bridge. The smallest contract is:

```rust
pub trait NativePlayerHandle {
    fn play(&self);
    fn pause(&self);
    fn seek_to_frame(&self, frame: i64);
    fn current_frame(&self) -> Option<i64>;
    fn is_playing(&self) -> bool;
    fn set_playback_rate(&self, rate: f64);
    // Subscription methods are required before UI can be wired.
}
```

Ownership rules:

- `octavius-core::Project` remains serializable and stores no player handle.
- `octavius-playback::PlaybackEngine` owns the current transport and native
  media controller once N5 frame production is wired.
- The desktop app must expose a `Weak`/slot handle to UI hooks only while a
  preview instance is alive.
- The native equivalent must support two clock sources, matching TS behavior:
  cached native media output and live renderer output.
- `SET_PLAYER_REF` should become a runtime-boundary operation (or be deleted
  if the native architecture can wire refs directly without passing them
  through the serializable command reducer). It must not be forced into a
  serialized enum payload just to satisfy the 85-command inventory.

### Dependency required before implementation

N5 native playback/preview runtime:

- frame production from `ner-evaluation` / decoder stack,
- native media clock,
- transport controls,
- seeked/frame-update event delivery,
- cached-versus-live clock selection,
- desktop preview controller lifetime.

Exact status: `BLOCKED_BY_NATIVE_BOUNDARY`.

---

## 2. `SET_SCENE_MOVEABLE_REF`

### Command contract

- Reducer:
  `video-editor/src/features/editor/engine/engine-core.ts:2592`
- Command type:
  `video-editor/src/features/editor/engine/engine-core.ts:894`
- Factory:
  `video-editor/src/features/editor/engine/commands.ts:853`
- Reducer mutation:
  `{ ...state, sceneMoveableRef: command.payload.ref }`
- TS state field:
  `Project.sceneMoveableRef: unknown`, initialized to `null` in
  `video-editor/src/features/editor/engine/engine-core.ts:606`.

### Actual source type

The command parameter is typed `unknown`, but the runtime owner is an Interactify
`Moveable` React ref:

- `video-editor/src/features/editor/store/use-store.ts:50`
  uses `React.RefObject<Moveable> | null`.
- `video-editor/src/features/editor/scene/interactions.tsx:59`
  creates `useRef<Moveable>(null)`.
- The ref is assigned in `video-editor/src/features/editor/scene/interactions.tsx:238`.
- Composition text edit handlers use it in
  `video-editor/src/features/editor/player/composition.tsx:425` and
  `video-editor/src/features/editor/player/composition.tsx:450`.

### Important discovery

The command factory and reducer exist, but the current source does **not**
dispatch `SET_SCENE_MOVEABLE_REF`; `SceneInteractions` uses the local
`useStore().setSceneMoveableRef` wrapper. The command therefore remains part of
the TS command inventory, while the runtime ref is currently browser UI state.

This reinforces that the command must not be faked: the source behavior itself
is a live DOM controller reference, not project state.

### Lifetime

- The ref object is created on `SceneInteractions` mount.
- The Interactify `Moveable` instance is created by its JSX ref.
- The ref is stored once on mount; it may point to a null `current` value
  depending on timing.
- The command factory can set a new ref, but no current TS call site dispatches
  the command.
- It is not project data and cannot be saved.

### Consumers and accessed behavior

- Scene selection update synchronization:
  `video-editor/src/features/editor/scene/interactions.tsx:180`,
  `video-editor/src/features/editor/scene/interactions.tsx:193`,
  `video-editor/src/features/editor/scene/interactions.tsx:218`.
- Text resize/blur handlers force Moveable layout refresh:
  `video-editor/src/features/editor/player/composition.tsx:425`,
  `video-editor/src/features/editor/player/composition.tsx:450`.
- Selection hooks expose it through `selectSceneMoveableRef`:
  `video-editor/src/features/editor/engine/selectors.ts:571` and
  `video-editor/src/features/editor/engine/engine-hooks.ts:314`,
  but no indexed UI currently consumes those helpers.

Minimum observed interface:

```ts
{
  moveable.updateRect(): void
  moveable.forceUpdate(): void
  moveable.isMoveableElement(el: HTMLElement): boolean
  moveable.dragStart(event: PointerEvent | MouseEvent): void
}
```

### Scene/UI consequences

- Keeps the visible selection handles aligned with preview DOM elements after
  text or clip layout changes.
- Allows the Selection interaction path to hand a selection gesture to Moveable
  without waiting for the next React render.
- Supports element hit testing and drag continuation in the browser overlay.
- Transform commits are not stored on this ref; they still go through
  `UPDATE_CLIP` / `updateTransform`.

### Browser dependency

`@interactify/toolkit` Moveable and `Selection` operate on `HTMLElement`, DOM
`style.transform`, pointer events, and layout measurement.

### Required native boundary

The native preview must provide a non-serializable scene interaction controller
owned by the preview/selection layer. Smallest contract:

```rust
pub trait NativeSceneMoveableHandle {
    fn update_rect(&self);
    fn force_update(&self);
    fn is_moveable_element(&self, target: SceneTargetId) -> bool;
    fn begin_drag(&self, event: NativePointerEvent);
}
```

Ownership rules:

- Do not store the handle in `Project`.
- The native scene overlay controller must own it alongside its wgpu/Slint hit
  test and transform-gesture state.
- Text layout invalidation calls must go to the controller after native text
  metrics/layout change.
- Selection/drag state cannot be reconstructed from project JSON alone.
- If the architecture chooses to keep the command surface, it must become a
  runtime command or handle-slot update in the app/preview layer, not a
  serializable reducer field.

### Dependency required before implementation

The native preview/scene interaction subsystem:

- hit-testing for scene items,
- selection targets,
- pointer/drag gestures,
- native text measurement and layout invalidation,
- Moveable-equivalent overlay handles,
- controller lifetime synchronization with the Slint/wgpu preview.

Exact status: `BLOCKED_BY_NATIVE_BOUNDARY`.

---

## Consequence for N3

The remaining 2/85 commands are not "missing" due to incomplete enum work. They
are command-contract divergences that cannot be resolved by adding fake Rust
payload fields. They remain open until the native playback/preview subsystems
provide authoritative runtime handles.

---

## N5 resolution (cycle-13)

The native playback subsystem now exists: `PlaybackEngine`/`PlaybackController`
own the clock, and `Store` owns transport state (`SET_PLAYING`/`SET_PLAYHEAD`).
The TS `SET_PLAYER_REF` payload (a Remotion DOM handle) and its rAF-coalesced
`seekPlayer` channel have no serializable native counterpart — direct
controller ownership supersedes both. These commands remain unimplemented by
architecture, not by gap:

- `SET_PLAYER_REF` — RESOLVED_BY_NATIVE_ARCHITECTURE (N5 controllers; no
  native dispatch site exists because no native code ever needs a remote handle).
- `SET_SCENE_MOVEABLE_REF` — the scene moveable is the crop/transform overlay
  pointer layer; its native owner is the N11 crop/transform UI. It stays
  `BLOCKED_BY_NATIVE_BOUNDARY` until N11, with N5 as the playback prerequisite
  that is now satisfied.
