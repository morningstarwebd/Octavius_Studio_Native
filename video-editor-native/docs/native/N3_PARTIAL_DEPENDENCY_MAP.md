# N3 command behavioral dependency map

This map is derived from:

- `COMMAND_INVENTORY.json`
- `PARTIAL_COMMAND_AUDIT.json`
- the actual TS command factories/reducers/helpers
- the current Rust `octavius-core` command/reducer implementation
- the existing native architecture (`octavius-core`, `octavius-app`,
  `octavius-media`, `octavius-playback`, `ner-*`)

It does **not** invent a new dependency layer. It records where each PARTIAL
command is waiting.

## First-level result

```text
85 TS command union entries
  ├─ 1 COMPLETE at command-contract level
  │    RIPPLE_DELETE
  ├─ 2 DIVERGENT
  │    UNDO
  │    REDO
  ├─ 2 BLOCKED_BY_NATIVE_BOUNDARY
  │    SET_PLAYER_REF
  │    SET_SCENE_MOVEABLE_REF
  └─ 80 PARTIAL
       ├─ 39 IMPLEMENTATION_INCOMPLETE
       ├─ 26 TEST_INCOMPLETE
       ├─ 14 WIRING_INCOMPLETE
       └─ 1 DEPENDENCY_NOT_MIGRATED
```

## Interpretation

- `IMPLEMENTATION_INCOMPLETE` means the Rust reducer/helper behavior differs
  from the TS source or is a placeholder. This is the next behavioral work.
- `TEST_INCOMPLETE` means the reducer behavior appears to be ported and is
  usually state-simple, but command-level observable parity evidence is missing.
- `WIRING_INCOMPLETE` means reducer behavior and tests are adequate, but the
  native action layer does not yet dispatch the command. UI wiring is deferred.
- `DEPENDENCY_NOT_MIGRATED` means the command depends on a future subsystem,
  not merely on a UI panel.

## Behavior clusters

### 1. Project and sequence state

Commands:

- `LOAD_PROJECT`
- `SET_CANVAS`
- `SET_FPS`
- `SET_VIEW_TIMELINE`
- `SET_BACKGROUND`
- `SET_GLOBAL_GRADING`
- `SET_GUIDES`
- `CLEAR_ALL`

Current dependency:

- Model fields exist in `octavius-core::model`.
- Exact no-op/clamp/nullable semantics are incomplete.
- `LOAD_PROJECT` additionally depends on the native persistence/loader subsystem.

Next migration layer:

1. Fix `SET_CANVAS`, `SET_FPS`, `SET_CLIP_LABEL`, `SET_LAYOUT`, `SET_MARK_*`,
   `SET_PLAYHEAD`, `SET_SCROLL` and `SET_ZOOM` exact no-op/clamp semantics.
2. Defer full `LOAD_PROJECT` migration to N12/N13 project persistence.

### 2. Uploads, folders, media assets and fonts

Commands:

- `ADD_UPLOAD`
- `UPDATE_UPLOAD`
- `REMOVE_UPLOAD`
- `CLEAR_UPLOADS`
- `ADD_FOLDER`
- `REMOVE_FOLDER`
- `RENAME_FOLDER`
- `MOVE_FILE_TO_FOLDER`
- `SET_FOLDER_STATE`
- `ADD_MEDIA_ASSET`
- `SET_FONTS`
- `SET_UPLOAD_MODAL`

Current dependency:

- Reducer state operations are mostly ported.
- Native factory functions and OS-level media producers are incomplete.
- Font/image/blob production is browser/native media work.

Next migration layer:

1. Factory-command parity pass.
2. N12 media/import/probe.
3. N8 font registry and font enumeration.

### 3. Selection and linked clip behavior

Commands:

- `SET_SELECTION`
- `LINK_CLIPS`
- `UNLINK_CLIPS`
- `DELETE_CLIP`
- `MOVE_CLIP`
- `SPLIT_CLIP`

Actual TS dependencies found:

- `LINK_CLIPS` has a `< 2` clip no-op guard.
- `MOVE_CLIP` validates target track group via `getTrackGroup` and
  `validateClipMoveToTrack` and moves only the named clip.
- `SPLIT_CLIP` splits the whole linked group and creates left/right group ids.
- `DELETE_CLIP` expands the whole link group and prunes transitions/keyframes.
- `SET_PLAYHEAD` uses `clampPlayheadToContent`, not just a zero floor.

Current gap:

- Several Rust behaviors intentionally or accidentally move/copy more state than
  TS does.
- Existing `link_group_moves_by_same_delta` test encodes behavior absent from the
  TS `MOVE_CLIP` reducer.

Next migration layer:

1. Correct linked clip movement and split semantics.
2. Replace approximate tests with source-derived command integration tests.
3. Then wire timeline selection.

### 4. Clip, track and compound-clip primitives

Commands:

- `ADD_CLIP`
- `ADD_TRACK`
- `REMOVE_TRACK`
- `UPDATE_TRACK`
- `INSERT_TRACK_ABOVE`
- `INSERT_TRACK_BELOW`
- `CLONE_CLIP`
- `CLONE_CLIP_TO_NEW_LANE`
- `MERGE_CLIPS`
- `UNMERGE_CLIP`
- `UPDATE_CLIP`

Current state:

- `UNMERGE_CLIP` is the strongest already-tested primitive in this cluster.
- `ADD_TRACK`, `REMOVE_TRACK`, `UPDATE_TRACK`, and `UPDATE_CLIP` have reducer
  surface but not exact wire/observable parity.
- `CLONE_CLIP`, `CLONE_CLIP_TO_NEW_LANE`, `INSERT_TRACK_*`, `MERGE_CLIPS` and
  `SPLIT_CLIP` remain approximate or placeholders.

Dependency direction:

```text
Track/sequence ordering
        ↓
Clip insertion and lane numbering
        ↓
Linked split/clone/merge
        ↓
Timeline UI dispatch
```

Next migration chunk:

**N3.6 timeline/clip/track primitives exactness**, before any panels.

### 5. Playhead and transport state

Commands:

- `SET_PLAYHEAD`
- `SET_PLAYING`
- `SET_PLAYBACK_RATE`
- `SET_MARK_IN`
- `SET_MARK_OUT`
- `CLEAR_MARKS`

Current state:

- `SET_PLAYBACK_RATE` and `CLEAR_MARKS` are the only tested ones.
- `SET_PLAYHEAD` lacks `clampPlayheadToContent`.
- Mark in/out lack TS clamp.
- No native store or `octavius-playback` transport bridge exists.

Dependency:

```text
project clips/sequence
        ↓
clampPlayheadToContent
        ↓
core transport state
        ↓
octavius-playback clock
        ↓
N4/N5 timeline and preview consumers
```

Next layer after command exactness:

**Playback state bridge**, not yet UI panels.

### 6. Effects

Commands:

- `APPLY_EFFECT`
- `REMOVE_EFFECT`
- `UPDATE_EFFECT`
- `TOGGLE_EFFECT`

Current state:

- `UPDATE_EFFECT` deep merge is tested.
- `APPLY_EFFECT` incorrectly overwrites a duplicate id where TS no-ops.
- `REMOVE_EFFECT`, `TOGGLE_EFFECT` need command-level observable tests.
- TS convenience factories include Lumetri-specific paths.

Dependencies:

- Effect model exists in core.
- Lumetri types and rendering are later N6/N9.

Next chunk:

1. Fix effect command reducer exactness.
2. Add effect command tests.
3. Defer Lumetri convenience factories to N9.

### 7. Transitions

Commands:

- `APPLY_TRANSITION`
- `REMOVE_TRANSITION`
- `UPDATE_TRANSITION`

Current state:

- Helper math exists: `transition_interval_ms`, handle clamping, shrink behavior.
- `UPDATE_TRANSITION` reducer is tested.
- `APPLY_TRANSITION` is a naive store insertion.
- `REMOVE_TRANSITION` does not clear outgoing `details.transition`.

Dependency:

```text
transition model + transition-overlap helpers (partial present)
        ↓
APPLY/REMOVE/UPDATE command exactness
        ↓
timeline/preview transition consumers
```

Next chunk:

**N7 transition command primitives**, but transition helpers already needed for
ripple/trim should be centralized during N3 exactness.

### 8. Keyframes

Commands:

- `SET_KEYFRAME_TRACK`
- `REMOVE_KEYFRAME_TRACK`
- `CLEAR_KEYFRAMES_FOR_CLIP`

Current state:

- JSON keyframe storage works at core state level.
- Typed keyframe engine, curve UI and playback sampling are later.

Dependency:

```text
core keyframe JSON state
        ↓
keyframe-engine typed model/evaluation
        ↓
keyframe UI + playback sampling
```

Next chunk:

**N11 keyframes**, after timeline state/selection primitives are stable.

### 9. Preview cache and native runtime references

Commands:

- `APPLY_SEGMENT_CACHE`
- `INVALIDATE_SEGMENT_CACHE`
- `SET_PLAYER_REF`
- `SET_SCENE_MOVEABLE_REF`

State-only cache commands are tested and await native preview-cache dispatch.

The two ref commands are not command-reducer work:

- Remotion `PlayerRef` is an imperative browser media clock.
- Interactify `Moveable` is an imperative browser DOM selection controller.
- See `RUNTIME_REF_BOUNDARIES.md`.

Dependency:

```text
octavius-playback controller
        ↓
native preview clock + seek/event bridge
        ↓
runtime player handle surface
```

```text
Slint/wgpu scene selection controller
        ↓
layout invalidation + pointer gestures + Moveable equivalent
        ↓
runtime scene handle surface
```

These remain blocked until those runtime subsystems exist.

### 10. UI-only project shell state

Commands:

- `SET_LAYOUT`
- `SET_ZOOM`
- `SET_SCROLL`
- `SET_TOOL`
- rotoscope/audio-graph panel commands
- export state commands
- crop commands

Dependency direction:

```text
core UiState fields
        ↓
AppState / shell bindings bridge
        ↓
Slint callbacks dispatching EditorCommand
```

These are not first-priority behavioral engine work despite their visibility.

## Command-level history dependency

Current `is_undoable` is centralized and matches the TS reducer dispatch rule
for excluded commands. The remaining history issues are not missing command
handlers; they are native store behavior:

- TS store uses pre-mutation snapshot history and future command replay.
- Native history uses pre-mutation and current-state snapshots.
- Native depth is 120 versus TS 10.
- Native shortcut path calls `History` directly, which matches the TS UI pattern.
- Native `UNDO`/`REDO` reducer commands are no-ops, matching the TS reducer
  contract.

No command should be marked COMPLETE merely because `is_undoable` returns true.

## Desktop render baseline

The current `octavius-desktop` render failure is:

```text
navbar_rail_and_media_icons_rasterize
left = 145
right = 900
```

It is a software-snapshot geometry failure in `apps/desktop/tests/render.rs`.

Evidence that it is unrelated to N3 command work:

1. `octavius-core` tests pass independently.
2. The failing test imports Slint shell/state rendering, not command reducer
   behavior.
3. No N3 code path participates in Slint window snapshot sizing.
4. The failure predates this second-level PARTIAL audit and was recorded before
   RIPPLE_DELETE was added.
5. The desktop command layer currently dispatches no `EditorCommand`, so it
   cannot be caused by new N3 command handlers.

Do not modify desktop rendering to force green while this audit is the active
task.

## N3 exit conclusion

N3 remains incomplete because 39 commands still have implementation-level
divergence or placeholder behavior.

The next dependency-driven chunk is:

```text
N3.6 command exactness and parity evidence
  ├─ project/UI clamp + guard semantics
  ├─ selection/linked clip semantics
  ├─ clip/track/split/clone/merge primitives
  ├─ command factory surface
  ├─ transition/effect/remove-transition cleanup
  └─ source-derived command tests
```

It must remain focused on `octavius-core` and helper modules.

It must not jump to panels merely because they are visible.
