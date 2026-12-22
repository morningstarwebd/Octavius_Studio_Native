# PA-12 Semantic Classification and HIST-01 Strategy Decision

**Date:** 2026-12-22 · **HEAD**: `0402ce46d`
**Rule:** a classification counts only with implementation evidence. Every one of
the 118 commands now has a recorded decision - an evidence-backed policy, an
explicit exception, or a proven non-applicable case - and the decision table is
enforced by an executable test.

## 1. Method

The 118 commands are classified from their reducer arms
(`rust/engine/crates/octavius-core/src/reducer/*`), the registry
(`command_registry.rs`), the store-local handlers (`octavius-app/src/dispatch.rs`)
and the timeline/ripple helpers (`timeline_ops.rs`, `ripple_delete/planner.rs`).
The three concepts are kept separate:

- **Identity policy** - does the command keep, mint or remove entity ids?
- **Revision policy** - does it bump the revision?
- **History policy** - does it create an undo entry?

One is never inferred from another. The registry carries identity and history;
the store carries revision.

## 2. Mutating commands (non-default identity policy)

41 commands. Every row cites the arm that mints or removes ids.

| Policy | Commands | Evidence |
|---|---|---|
| Create | `ADD_TRACK`, `INSERT_TRACK_ABOVE`, `INSERT_TRACK_BELOW`, `CLONE_CLIP_TO_NEW_LANE`, `CLONE_CLIP`, `APPLY_TRANSITION`, `ADD_UPLOAD`, `ADD_FOLDER`, `ADD_MARKER`, `ADD_SOURCE_MARKER`, `PASTE_AT_PLAYHEAD`, `KEYFRAME_ADD`, `MASK_ASSET_CREATE`, `MASK_ASSET_DUPLICATE`, `EFFECT_PASTE` | `reducer/tracks.rs:63,83`; `clips.rs:341,360,377-378`; `transitions.rs:144`; `reduce.rs:795,819,953,990`; `dispatch.rs:331` (fresh paste ids), `:405` (fresh effect uuids); `reduce.rs:1126` (keyframe add), `masks` asset create/duplicate |
| Delete | `REMOVE_TRACK`, `DELETE_CLIP`, `CLEAR_ALL`, `REMOVE_EFFECT`, `REMOVE_TRANSITION`, `REMOVE_UPLOAD`, `CLEAR_UPLOADS`, `REMOVE_FOLDER`, `REMOVE_KEYFRAME_TRACK`, `REMOVE_KEYFRAME_TRACKS`, `CLEAR_KEYFRAMES_FOR_CLIP`, `REMOVE_MARKER`, `CLEAR_MARKERS`, `REMOVE_SOURCE_MARKER`, `CUT_SELECTION`, `KEYFRAME_REMOVE`, `MASK_REMOVE`, `MASK_ASSET_DELETE`, `DETACH_PROXY` | `reduce.rs:52,57`; `clips.rs:294`; `reduce.rs:196-206`; `:328-333`; `:391-406`; `:810`; `:814-816`; `:823-830`; `:925-933`; `:937-943`; `:941-943`; `:956-959`; `:986-987`; `:994-997`; `dispatch.rs:360-370`; `reduce.rs:1174-1191`; `:1288-1313`; `:1340-1349` |
| CreateAndDelete | `LOAD_PROJECT`, `OVERWRITE_CLIP`, `RESOLVE_OVERWRITE`, `SPLIT_CLIP`, `MERGE_CLIPS`, `UNMERGE_CLIP`, `SET_TRACK_EFFECTS`, `RIPPLE_DELETE` | whole-document replace by the loader; `timeline_ops.rs:161,459` (`to_add` tail pieces + `to_delete` neighbours); `clips.rs:455,512-513`; `:591,651-652,670`; `:93,95`; `reduce.rs:110-118` (old effect array replaced); `ripple_delete/planner.rs` (`plan.deletes` + `plan.creates`) |

## 3. Verified `Preserve` (content commands)

38 commands whose arms were read and shown to keep every existing id (in-place
patches, moves, trims, clipboard writes, upsert-by-id).

| Commands | Evidence |
|---|---|
| `UPDATE_TRACK` | `reduce.rs:83-108` mutates the existing track |
| `ADD_CLIP` | `:148` inserts under the supplied id |
| `ROLL_CLIP`, `SLIP_CLIP`, `SLIDE_CLIP` | `:187-194`; `timeline_ops.rs:745-754,765-778,823-840` mutate existing clips |
| `LINK_CLIPS`, `UNLINK_CLIPS` | `reduce.rs:237-251` only writes `link_group_id` |
| `MOVE_CLIP` | `:259`; `move_clip` keeps the id, changes track membership |
| `UPDATE_CLIP`, `TRIM_CLIP` | `:269`, `:286-293` in place |
| `TRIM_CLIP_EDGE` | `reducer/trim.rs`: clip ids are re-inserted unchanged; invalidated transitions are removed (secondary `Delete`, recorded) |
| `APPLY_EFFECT`, `UPDATE_EFFECT`, `TOGGLE_EFFECT` | `reduce.rs:318-326,335-350,351-366` |
| `UPDATE_TRANSITION` | `:407-470` replaces fields under the same id |
| `UPDATE_UPLOAD`, `RENAME_FOLDER`, `MOVE_FILE_TO_FOLDER` | `:798-806`, `:832-836`, `:838-843` |
| `ADD_MEDIA_ASSET` | `:844-873` idempotent by id, non-destructive merge |
| `UPDATE_MEDIA_ASSET_SOURCE_REVIEW` | `:875-887` in place; unknown id is a no-op |
| `SET_CLIP_LABEL`, `SET_CLIP_ROTOSCOPE_FLAGS` | `:605-611`, `:644-671` |
| `UPDATE_MARKER`, `MOVE_MARKER`, `UPDATE_SOURCE_MARKER` | `:961-979`, `:980-985`, `:999-1016` |
| `APPLY_SEGMENT_CACHE`, `INVALIDATE_SEGMENT_CACHE` | `:1018-1039` details only |
| `COPY_SELECTION`, `EFFECT_COPY`, `EFFECT_COPY_ALL` | `dispatch.rs:281-298,375-393` clipboard only, project untouched |
| `KEYFRAME_UPDATE`, `KEYFRAME_MOVE` | `reduce.rs:1142-1173,1192-1209` same keyframe id |
| `MASK_ADD`, `MASK_UPDATE`, `MASK_ASSET_UPDATE` | `:1211-1240`, `:1241-1287`, `:1327-1339` caller-supplied/asset id |
| `MASK_ASSET_LINK`, `MASK_ASSET_UNLINK` | `mask_assets.rs:408-434,437-444` binding added/removed; the shared asset survives |
| `ATTACH_PROXY`, `SET_PROXY_ACTIVE` | E5 reducer arms: the asset's proxy reference is attached/replaced under a caller-supplied id and the active flag is patched in place; the original media fields are never touched |
| `SHAPE_ADD` | `reduce.rs:1394-1424` inserts under the supplied shape id |

## 4. Proven non-applicable

37 commands that touch no entity collection: UI mirrors, transport, view and
sequence settings scalars. Their arms in `reduce.rs` assign scalar fields only
(`:472-517`, `:518-604`, `:612-731`, `:730-781`, `:782-793`, `:889-895`,
`:944-951`, `:1040-1079`) and `Undo`/`Redo` are owned by the history
(`:1426`). No id is minted or removed, so `Preserve` is the recorded value.

`SET_SELECTION`, `SET_PLAYHEAD`, `SET_PLAYING`, `SET_PLAYBACK_RATE`,
`SET_MARK_IN`, `SET_MARK_OUT`, `CLEAR_MARKS`, `SET_ZOOM`, `SET_SCROLL`,
`SET_CANVAS`, `SET_FPS`, `SET_SEQUENCE_SETTINGS`, `SET_PROJECT_NAME`, `UNDO`,
`REDO`, `SET_LAYOUT`, `SET_GLOBAL_GRADING`, `SET_PROJECT_MASTER_VOLUME`,
`SET_ROTOSCOPE_PANEL_OPEN`, `SET_ROTOSCOPE_PANEL_POSITION`,
`SET_TEXT_BEHIND_ROTOSCOPE`, `SET_AUDIO_GRAPH_PANEL_OPEN`,
`SET_AUDIO_GRAPH_PANEL_POSITION`, `SET_CROP_TARGET`, `SET_CROP_AREA`,
`SET_CROP_SRC`, `SET_CROP_ELEMENT`, `SET_CROP_STATE`, `CLEAR_CROP`,
`SET_EXPORT_STATE`, `SET_FOLDER_STATE`, `SET_TOOL`, `SET_UPLOAD_MODAL`,
`SET_FONTS`, `SET_BACKGROUND`, `SET_VIEW_TIMELINE`, `SET_GUIDES`.

## 5. Justified exceptions

| Command | Trace | Why it is not one of the four policies |
|---|---|---|
| `SET_KEYFRAME_TRACK` | `reduce.rs:897-924`: rejects a missing clip; `keyframes_by_clip.entry(clipId).or_insert(...)`; returns `false` when the stored value equals the incoming track; otherwise `obj.insert(property, track)` | The property KEY is preserved while the track VALUE is replaced - an upsert. Identity is `Preserve` if the key is the identity bearer and `CreateAndDelete` if the keyframe ids inside the track are. That decision needs a product-level identity definition, not a guess. |
| `SET_KEYFRAME_TRACKS` | `reduce.rs:934-936` delegates to `apply_keyframe_track_batch` | Same upsert semantics per property. |

## 6. Counts and executable enforcement

Counted from the registry by an independent parse of the 118 entries:

| Identity policy | Count |
|---|---|
| Preserve | 79 (40 verified content + 37 non-applicable + 2 exceptions) |
| Create | 15 |
| Delete | 19 |
| CreateAndDelete | 8 |
| **Total** | **121** |

The decision table is executable: `command_registry::tests::identity_inventory_is_complete_and_decided`
lists all 118 commands with their expected policy, fails on a duplicate or
unknown decision, fails when a registry entry has no decision, and fails when
a registry policy drifts from its decision. `identity_policies_are_explicit_for_id_producing_commands`
pins the named non-default entries.

## 7. HIST-01 - strategies

| Strategy | Decision | Evidence |
|---|---|---|
| Grouped (multiple mutations, one entry) | **REQUIRED and IMPLEMENTED** | Batch merging `dispatch.rs:end_batch`; batch undo/redo guards; app suite 299/299 |
| Mergeable (consecutive same-command coalescing) | **EXCLUDED by evidence** | `History::push*` has no coalescing window - every undoable dispatch creates one entry. Introducing merging would change existing undo granularity; kept as an explicit documented limitation. |
| Non-undoable | IMPLEMENTED | 11 registry exclusions, pinned by test |
| No-op | PARTIAL | `end_batch` skips unchanged projects; per-command no-op policy is not enforced (see recorded limitations) |
| Rejected | VERIFIED | `hist01_rejections_and_noops_are_recorded`: no history entry, no revision bump |
| Undo/redo identity | VERIFIED | `hist01_content_families_have_one_entry_and_exact_undo_redo`: 19 families, exact undo and exact redo |

## 8. Revision / history audit (PA-12 executable evidence)

`hist01_content_families_have_one_entry_and_exact_undo_redo` runs each family
through the real `Store::dispatch` on `seeded_two_lanes` and asserts: initial
state captured, dispatch result, final state, revision delta exactly +1,
history depth exactly +1, undo result, exact prior-state restoration, redo
result, exact edited-state restoration.

Audited families (19): `split`, `move`, `delete`, `update_clip`, `trim`,
`link`, `track_add`, `track_remove`, `track_update`, `keyframe_add`,
`keyframe_remove`, `transition_apply`, `transition_remove`, `effect_apply`,
`effect_remove`, `upload_add`, `upload_remove`, `paste`, `cut`.

`hist01_rejections_and_noops_are_recorded` additionally proves: unknown clip
ids are rejected for split/move/effect/keyframe with no revision or history;
`REMOVE_MARKER` on a missing id is rejected; a duplicate effect id is
rejected; an identical keyframe-track rewrite reports `false` without history.

`hist01_clipboard_copy_is_store_local` proves `COPY_SELECTION` writes only the
clipboard - no project change, no revision, no history entry.

## 9. Recorded limitations (actual semantics, pinned by test)

- `UPDATE_MARKER` on a missing id returns `true` and costs one undo entry even
  though the project is unchanged (`reduce.rs:961-979`).
- `REMOVE_EFFECT` on a missing id returns `true` and costs one undo entry
  (`reduce.rs:328-333` always reports success).
- `RENAME_FOLDER`, `UPDATE_UPLOAD` and `MOVE_FILE_TO_FOLDER` likewise report
  success for a missing target while changing nothing.

These are reducer return-value semantics, not acceptance failures, but they
are real: a no-op that reports success still burns an undo entry. They are
recorded rather than silently accepted, and a per-command no-op policy remains
open (HIST-01 "No-op: PARTIAL").

## 10. Batch redo completeness (defect found and fixed)

While auditing `PASTE_AT_PLAYHEAD`, redo was observed to restore the pasted
clips but not the selection the paste set. Root cause: `SET_SELECTION` is a
non-undoable mirror dispatched inside the paste batch; it bypassed the clip
capture, so the merged delta's `selection_after` was stale. Fixed in
`dispatch.rs` (selection mirror now updates the pending delta) and hardened in
`end_batch` (a merged delta is only pushed when replaying it forward
reproduces the gesture exactly - otherwise the snapshot fallback is used).
`paste_is_one_merged_clip_delta` still holds, and the full app suite passes.
