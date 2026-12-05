# Undo/redo inverse inventory

**Scope:** every undoable `EditorCommand` in `octavius-core/src/commands.rs`.
**Purpose:** specify the reversible-change model before implementing it, so the
history redesign is a sequence of reviewed inverses rather than a blanket
"replace snapshots with small diffs".

---

## 1. Method

`reducer::is_undoable` excludes exactly seven commands, so the undoable surface
is **85 of 92** variants:

```
excluded (7): SetSelection SetPlayhead SetExportState SetPlaying
              SetPlaybackRate Undo Redo
```

For each undoable command this document records:

| Column | Meaning |
| --- | --- |
| **Mutates** | The project collections the reducer actually writes |
| **Inverse** | What must be restored to reverse it exactly |
| **Class** | `A` clip, `B` track, `C` effect, `D` transition, `E` keyframe, `F` marker, `G` library, `H` settings, `I` panel/crop, `J` cache |
| **Status** | `delta` (implemented), `snapshot` (bounded fallback today) |

`Status: snapshot` is not a defect on its own — it is the correct-but-expensive
representation, and it is capped. It becomes a defect only where a *frequent*
structural edit pays whole-project cost. Those are ranked in §6.

---

## 2. Why the model is command-specific

The existing `ParamDiff` entry is ~200 B because an effect's parameters are a
small JSON object. That size is a property of *that command*, not a general law.
It does not generalise:

- `DeleteClip` must retain the whole clip payload plus its track slot, keyframe
  bag and any transitions that die with it. That is not 200 B.
- `SplitClip` produces two new clips and rewrites a linked group's ids.
- `MergeClips` destroys N clips and creates one compound clip whose
  `merged_clip_data` holds all of them.
- `RemoveTrack` deletes a track *and every clip on it*, plus sequence membership.

So the contract is per command: **an inverse is whatever set of entities the
forward command destroyed or changed**, captured before the mutation and
replayed on undo. A command with no reviewed inverse keeps the snapshot.

---

## 3. Entity classes

| Class | Collections touched |
| --- | --- |
| A clip | `clips`, `tracks[*].clip_ids`, `ui.selection`, `sequences[root].duration`, `transitions`, `keyframes_by_clip` |
| B track | `tracks`, `sequences[*].track_ids`, and every clip on the track |
| C effect | `clips[*].applied_effects`, `tracks[*].applied_effects` |
| D transition | `transitions`, `clips[*].details.transition` |
| E keyframe | `keyframes_by_clip`, `clips[*].keyframe_ids` |
| F marker | `timeline_markers`, `markers` |
| G library | `media_assets`, `uploads`, `folders`, `fonts`, `show_upload_modal` |
| H settings | `sequences[*]` fields, `ui.*`, `background`, `global_grading`, `master_volume` |
| I panel/crop | `ui.*` panel and crop fields |
| J cache | `clips[*].details.segmentCache` |

---

## 4. Inventory

### Class A — clip lifecycle

| Command | Mutates | Inverse | Status |
| --- | --- | --- | --- |
| `AddClip` | `clips`, `tracks[].clip_ids` (append), `sequences[root].duration` | remove the clip by id; restore track index, selection, duration | **delta** |
| `DeleteClip` | `clips`, all `tracks[].clip_ids`, `ui.selection`, `transitions`, `keyframes_by_clip`, `sequences[root].duration` | re-insert each doomed clip at its recorded index with keyframe bag + transitions; restore selection and duration | **delta** |
| `MoveClip` | `clips[id].track_id/display`, source + target `clip_ids` | restore source track/index, target track/index, display range | **`Patch`** |
| `UpdateClip` | `clips[id]` (details/transform/display/trim/name/effects) | restore the previous clip value wholesale | **`Patch`** |
| `TrimClip` | `clips[id].display/trim` | restore both ranges | **`Patch`** |
| `TrimClipEdge` | `clips[id].display/trim`, possibly neighbours | restore every touched clip | **`Patch`** |
| `SplitClip` | `clips` (+2 halves), linked siblings, `clip_ids`, `keyframes_by_clip`, `ui.selection`, `transitions` | remove both halves, restore the original clip + all siblings + keyframe partition + retargeted transitions | **`SplitDelta`** |
| `CloneClip` | `clips` (+1), `clip_ids`, keyframes, selection | remove the clone | snapshot |
| `CloneClipToNewLane` | `tracks` (+1), `sequences.track_ids`, `clips` (+1), keyframes | remove the new track and the clone | snapshot |
| `MergeClips` | `clips` (−N, +1 compound), `clip_ids`, keyframes, transitions, selection | remove compound, re-insert N children with their keyframes | snapshot |
| `UnmergeClip` | inverse of merge | remove compound, re-insert children | snapshot |
| `LinkClips` | `clips[*].link_group_id` | restore previous `link_group_id` per clip | snapshot |
| `UnlinkClips` | `clips[*].link_group_id` | restore previous group ids | snapshot |
| `OverwriteClip` | `clips` (+1, −0..N trimmed/split), `clip_ids`, duration | restore overwritten neighbours + remove inserted clip | snapshot |
| `ResolveOverwrite` | neighbours of moved clips | restore neighbours | snapshot |
| `RollClip` | two clips' `display`/`trim` | restore both | snapshot |
| `SlipClip` | `clips[id].trim` | restore trim | snapshot |
| `SlideClip` | `clips[id].display` + both neighbours | restore three clips | snapshot |
| `RippleDelete` | `clips`, `clip_ids`, downstream `display` shifts | re-insert deleted + shift back | snapshot |
| `ClearAll` | `clips`, `tracks`, `sequences`, `transitions`, `keyframes_by_clip`, `markers`, `timeline_markers`, `ui.selection`, `ui.playhead_time`, `ui.is_playing` | restore the entire project | snapshot (**required** — it is a whole-project operation by definition) |
| `SetClipLabel` | `clips[id].label` | restore previous label | snapshot |
| `SetClipRotoscopeFlags` | `clips[id].rotoscope_*` | restore previous flags | snapshot |

### Class B — track lifecycle

| Command | Mutates | Inverse | Status |
| --- | --- | --- | --- |
| `AddTrack` | `tracks`, `sequences[root].track_ids` | remove track + sequence membership | snapshot |
| `RemoveTrack` | `tracks`, `sequences.track_ids`, `clips` (every clip on it), `clip_ids` | re-insert track at its sequence index + all its clips with keyframes | snapshot |
| `InsertTrackAbove` | as `AddTrack`, at an index | remove + restore index | snapshot |
| `InsertTrackBelow` | as `AddTrack`, at an index | remove + restore index | snapshot |
| `UpdateTrack` | `tracks[id]` | restore previous track value | snapshot |
| `SetTrackEffects` | `tracks[id].applied_effects` | restore previous effect chain | snapshot |

### Class C — effects

| Command | Mutates | Inverse | Status |
| --- | --- | --- | --- |
| `ApplyEffect` | `clips[id].applied_effects` (append) | remove by effect id | snapshot |
| `RemoveEffect` | `clips[id].applied_effects` | re-insert at index | snapshot |
| `UpdateEffect` | `clips[id].applied_effects[k].params` | restore params | **`ParamDiff`** |
| `ToggleEffect` | `clips[id].applied_effects[k].enabled` | restore enabled flag | snapshot |

### Class D — transitions

| Command | Mutates | Inverse | Status |
| --- | --- | --- | --- |
| `ApplyTransition` | `transitions` (+1), `clips[].details.transition` | remove transition, restore clip details | snapshot |
| `RemoveTransition` | `transitions`, `clips[].details.transition` | re-insert transition, restore details | snapshot |
| `UpdateTransition` | `transitions[id]` | restore previous transition value | snapshot |

### Class E — keyframes

| Command | Mutates | Inverse | Status |
| --- | --- | --- | --- |
| `SetKeyframeTrack` | `keyframes_by_clip[clip][prop]` | restore previous bag for that property | snapshot |
| `SetKeyframeTracks` | `keyframes_by_clip[clip]` (whole bag) | restore previous bag | snapshot |
| `RemoveKeyframeTrack` | `keyframes_by_clip[clip][prop]` | restore that property | snapshot |
| `RemoveKeyframeTracks` | `keyframes_by_clip[clip]` (subset) | restore removed properties | snapshot |
| `ClearKeyframesForClip` | `keyframes_by_clip[clip]` | restore whole bag | snapshot |

### Class F — markers

| Command | Mutates | Inverse | Status |
| --- | --- | --- | --- |
| `AddMarker` | `timeline_markers` (+1) | remove by id | snapshot |
| `RemoveMarker` | `timeline_markers` | re-insert at index | snapshot |
| `UpdateMarker` | `timeline_markers[i]` | restore previous marker | snapshot |
| `MoveMarker` | `timeline_markers[i].time_ms` | restore time | snapshot |
| `ClearMarkers` | `timeline_markers` | restore the array | snapshot |

### Class G — library / uploads / folders

| Command | Mutates | Inverse | Status |
| --- | --- | --- | --- |
| `AddMediaAsset` | `media_assets` (+1) | remove by id | snapshot |
| `AddUpload` | `uploads` (+1) | remove by id | snapshot |
| `UpdateUpload` | `uploads[i]` | restore previous upload | snapshot |
| `RemoveUpload` | `uploads` | re-insert at index | snapshot |
| `ClearUploads` | `uploads` | restore the array | snapshot |
| `AddFolder` | `folders` (+1) | remove by id | snapshot |
| `RemoveFolder` | `folders`, upload/folder membership | re-insert folder + reassign membership | snapshot |
| `RenameFolder` | `folders[i].name` | restore name | snapshot |
| `MoveFileToFolder` | upload/folder membership | restore previous folder id | snapshot |
| `SetFonts` | `fonts` | restore the array | snapshot |
| `SetUploadModal` | `show_upload_modal` | restore flag | snapshot |
| `SetFolderState` | folder UI state | restore state | snapshot |

### Class H — project / sequence settings

| Command | Mutates | Inverse | Status |
| --- | --- | --- | --- |
| `SetCanvas` | `sequences[root].canvas` | restore previous canvas | snapshot |
| `SetFps` | `sequences[*].fps` | restore fps | snapshot |
| `SetSequenceSettings` | `sequences[*]` settings | restore settings | snapshot |
| `SetProjectName` | `name` | restore name | snapshot |
| `SetBackground` | `background` | restore background | snapshot |
| `SetGlobalGrading` | `global_grading` | restore grading | snapshot |
| `SetProjectMasterVolume` | `master_volume` | restore volume | snapshot |
| `SetViewTimeline` | `view_timeline` | restore flag | snapshot |
| `SetGuides` | guide state | restore guides | snapshot |
| `SetLayout` | `ui` layout fields | restore layout | snapshot |
| `SetTool` | `ui.active_tool` | restore tool | snapshot |
| `SetMarkIn` | `ui.mark_in` | restore mark | snapshot |
| `SetMarkOut` | `ui.mark_out` | restore mark | snapshot |
| `ClearMarks` | `ui.mark_in/out` | restore both | snapshot |
| `SetZoom` | `ui.zoom` | restore zoom | snapshot |
| `SetScroll` | `ui.scroll_x/y` | restore scroll | snapshot |

### Class I — panels and crop

| Command | Mutates | Inverse | Status |
| --- | --- | --- | --- |
| `SetRotoscopePanelOpen` | `ui.rotoscope_panel_open` | restore flag | snapshot |
| `SetRotoscopePanelPosition` | `ui.rotoscope_panel_*` | restore position | snapshot |
| `SetTextBehindRotoscope` | `ui.text_behind_rotoscope` | restore flag | snapshot |
| `SetAudioGraphPanelOpen` | `ui.audio_graph_panel_open` | restore flag | snapshot |
| `SetAudioGraphPanelPosition` | `ui.audio_graph_panel_*` | restore position | snapshot |
| `SetCropTarget` | `ui.crop.target` | restore target | snapshot |
| `SetCropArea` | `ui.crop.area` | restore area | snapshot |
| `SetCropSrc` | `ui.crop.src` | restore src | snapshot |
| `SetCropElement` | `ui.crop.element` | restore element | snapshot |
| `SetCropState` | `ui.crop` (whole) | restore crop state | snapshot |
| `ClearCrop` | `ui.crop` | restore crop state | snapshot |

### Class J — cache

| Command | Mutates | Inverse | Status |
| --- | --- | --- | --- |
| `ApplySegmentCache` | `clips[*].details.segmentCache` | restore previous cache entries | snapshot |
| `InvalidateSegmentCache` | `clips[*].details.segmentCache` | restore removed entries | snapshot |

---

## 5. Fallback policy (bounded and visible)

Commands still on `snapshot` are **not** silently unbounded:

1. **Byte budget.** `History` evicts oldest entries until retained payload is
   under `MAX_HISTORY_BYTES` (64 MiB) *and* depth is under `MAX_DEPTH` (120).
   The newest entry is never evicted, so the edit just made is always undoable.
2. **Visibility.** `History::snapshot_entries()` reports how many retained
   entries still require a whole-project snapshot. `History::snapshot_pushes()`
   and `History::delta_pushes()` count every push cumulatively, so entries
   evicted by the 120-entry cap cannot hide an expensive fallback.
3. **Measured.** `project_scale_bench` prints `hist_MB` (accounted bytes),
   `snapshot_entries`, and the cumulative snapshot/delta push counts.
   `--mode splitcompare` measures the same split gesture through the compact
   `HistoryEntry::Split` and through the batched snapshot fallback, reporting
   retained bytes, dispatch/undo/redo percentiles and full-project equality.

The fallback is correct by construction: it restores the whole project, so it
cannot lose a reference or an ordering. Its only fault is cost, and cost is
capped.

---

## 6. Rollout order (by user-visible value ÷ risk)

| # | Command(s) | Why here | Inverse shape |
| --- | --- | --- | --- |
| 1 | `AddClip`, `DeleteClip` | **Done.** The dominant operation when building a timeline; the source of the O(n²) build and 120× amplification. | clip payload + track index + keyframe bag + transitions + selection + duration |
| 2 | `MoveClip`, `TrimClip`, `TrimClipEdge`, `UpdateClip` | **Done.** Dragging and trimming are the next most frequent structural edits. Inverse is a *clip value pair* — cheap and exact. | `(clip_id, before, after)` per touched clip |
| 3 | `ApplyEffect`, `RemoveEffect`, `ToggleEffect` | Frequent, and the inverse is one effect slot, not the project. | `(clip_id, index, before, after)` |
| 4 | `AddTrack`, `RemoveTrack`, `InsertTrackAbove/Below` | `RemoveTrack` destroys clips; needs the clip inverse from #1 plus sequence membership. | track + sequence index + its clips |
| 5 | `SplitClip` | **Done.** Multi-entity: source clips, fresh pieces, keyframe partition, transition retarget, selection and duration are captured by value. Mixed batches containing a split still fall back to the snapshot. | `SplitDelta` (originals + pieces + transition before/after) |
| 5b | `MergeClips`, `UnmergeClip` | Same risk class as split, not yet converted; needs a compound inverse and its own reviewed test set. | compound inverse |
| 6 | Keyframes, markers, transitions, library, settings, panels | Low frequency or trivially small; snapshot cost is acceptable. Revisit only if measured. | value pair |

**Not planned:** `ClearAll` stays snapshot-only. It is a whole-project operation
by definition, and a diff for it would be a project copy under another name.

---

## 7. Acceptance tests for each slice

Every command promoted from `snapshot` to `delta` must pass all of:

1. **Byte-exact round trip** — `serde_json::to_string(project)` identical after
   `undo` and after `undo → redo → undo`.
2. **Ordering** — track `clip_ids` order restored, not appended.
3. **Dependents** — keyframes, transitions, selection and sequence duration
   restored.
4. **Batch** — a gesture of N such commands is one entry and undoes as a unit.
5. **No snapshot fallback** — `history.snapshot_entries() == 0` after the slice.
6. **Size independence** — one edit's history bytes identical for a 10-clip and
   a 2,000-clip project.

Tests 1–6 are implemented for slice #1 in
`octavius-core/src/history.rs` (`clip_*` tests) and
`octavius-app/src/dispatch.rs` (`structural_clip_edits_never_push_snapshots`,
`add_clip_undo_restores_track_order_and_duration`,
`delete_clip_undo_restores_clip_and_selection`,
`paste_is_one_merged_clip_delta`,
`clip_delta_history_does_not_scale_with_project_size`).

Slice #2 (`Patch`) is covered by `trim_clip_undo_is_byte_exact`,
`trim_clip_edge_undo_is_byte_exact`,
`update_clip_undo_redo_is_byte_exact`,
`move_clip_undo_restores_track_membership`.

Slice #5 (`SplitDelta`) is covered by
`split_clip_uses_compact_delta_and_round_trips`,
`split_clip_undo_restores_keyframes_transitions_and_duration`,
`split_linked_group_across_tracks_round_trips`,
`sequential_splits_on_multiple_tracks_undo_in_order`,
`split_history_does_not_scale_with_project_size`,
`failed_split_is_a_noop_and_creates_no_history`,
`failed_split_undo_leaves_stacks_and_project_untouched`,
`failed_split_redo_leaves_stacks_and_project_untouched`,
`split_entry_is_reported_and_retained_under_a_tiny_budget`.

---

## 8. What this inventory deliberately does not claim

- It does not claim every command can be reduced to a few hundred bytes. Several
  cannot, and §6 says so.
- It does not claim the remaining commands are *fixed*. They are bounded, not
  optimised.
- It does not claim multi-track / effects / keyframe scale is production-qualified.
  `--mode multitrack` now exercises 10 video + 10 audio tracks with effects,
  keyframes, transitions and linked pairs, but it is a synthetic fixture and the
  recorded run is a debug-profile measurement, not a release qualification.
