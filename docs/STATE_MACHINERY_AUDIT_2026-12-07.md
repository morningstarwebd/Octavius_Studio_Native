# State-Machinery Audit — Octavius Studio

| Field | Value |
|---|---|
| Date | 2026-12-07 |
| Scope | Whole working tree (`D:\Octavius_Studio_Native`) |
| Focus | State ownership, state transitions, persistence, recovery, undo/redo, merge/publication |
| Method | Source inspection only; documentation was not trusted as evidence |
| Working tree | Mid-fix for RS-5 / RS-9 (merge + publication gate) |
| Build status | `cargo check -p octavius-vcs` compiles; one warning: unused `Track` import at `merge/entity.rs:3` |

**Scope note:** no single code file was attached to the request, so this audit covers the
state-machinery surface of the whole tree rather than guessing at one file.

**Severity legend**

- **Critical** — user data can be silently lost, or a committed state can be misreported.
- **High** — state can diverge, or a workflow can wedge.
- **Medium** — wrong/no-op state transitions, performance or audit gaps.
- **Low** — hygiene and edge cases.

---

## 0. Systemic problems behind most findings

### S1. Every important property has multiple owners (Critical, architectural)

The project violates the "exactly one owner per persistent property" rule in at least
seven places:

| Property | Owners |
|---|---|
| Frame rate | `Sequence.fps`, `Sequence.timebase` (timebase wins in `timebase()`, fps wins in UI/legacy), `ui.export_*` |
| Track membership | `Sequence.track_ids`, `Project.tracks` map, `Track.clip_ids`, `Clip.track_id` |
| Keyframes | `Project.keyframes` registry, `Project.keyframes_by_clip`, `Clip.keyframe_ids`, TS module-level `_keyframesByClip` |
| Effects | `Project.effects`, `Clip.applied_effects`, `Clip.effect_ids`, `Track.applied_effects` |
| Markers | `Project.markers`, `Project.timeline_markers` |
| Media | `Project.assets`, `Project.media_assets`, `Project.uploads`, `ui.folder_videos` |
| Sequence duration | `Sequence.duration` vs. max clip end |

Concrete consequences:

- `SetFps` writes `fps` while `timebase()` keeps using the stale `timebase`
  (`rust/engine/crates/octavius-core/src/reducer/reduce.rs:485-490`).
- `ClearAll` clears both marker stores while normal marker commands only touch
  `timeline_markers` (`reduce.rs:172-188` vs `828-865`).
- `changed_slices` over-reports markers precisely because the registry is stale
  (`rust/engine/crates/octavius-app/src/changed_slices.rs:76-80`).

### S2. Transient UI state lives inside the authoritative project (Critical, architectural)

`UiState` (`rust/engine/crates/octavius-core/src/model.rs:527-642`) persists selection,
playhead, zoom/scroll, panel visibility, active menu/tool, crop modal, export
progress/stage, folder browser results and guides into `Project`. View churn therefore
becomes a project mutation: it enters undo history, VCS snapshots, merge and saved files.
Export progress and crop-modal state are written into every version saved mid-export.
This is the root cause of the view-state-in-history findings below.

### S3. Two undo authorities and two live state copies (Critical)

The TS `EngineStore` (`apps/editor-ui/src/features/editor/engine/engine-core/store.ts`)
and Rust `Store` (`rust/engine/crates/octavius-app/src/dispatch.rs`) each hold the whole
project and its own history, with different depths (10 vs 120) and different entry models
(object snapshots vs. bounded deltas). The facade
(`apps/editor-ui/src/features/editor/bridge/dispatch-facade.ts:203-275`) applies locally
first, then mirrors asynchronously; on a native decline it re-hydrates from Rust
(`reconcileNativeDecline`), silently discarding the optimistic local edit. There is no
single writer, only reconciliation.

### S4. Live state is mutated without the candidate-project rule (Critical)

`Store::dispatch` (`dispatch.rs:101-227`) applies commands directly to `self.project`
and never validates the result. `replace_project` (`dispatch.rs:590-600`) also accepts
anything. The publication gate only runs at VCS save time, so invalid in-memory states
(NaN geometry, dangling track ids, negative trims) are reachable and only sometimes
caught much later.

### S5. Derived state is persisted and then never recomputed (High)

- `Sequence.duration` is only max-extended on add (`reduce.rs:121-123`) and recomputed on
  delete (`reducer/clips.rs:265`); trim/slip/slide/move/split leave it stale.
- `Clip.effect_ids` is a projection of `applied_effects` but is separately persisted and
  cloned into both split halves.
- `Track.clip_ids` order is appended-to after a split instead of preserving timeline
  order (`clips.rs:431-435`).

---

## 1. Native store, reducer and history (`octavius-core` / `octavius-app`)

### N1. View-only commands are undoable, and each costs a full project snapshot (High)

`is_undoable` (`reducer/helpers.rs:123-144`) excludes only selection, playhead, export,
playing, rate, undo/redo. `SetZoom`, `SetScroll`, `SetTool`, `SetLayout`, `SetGuides`,
`SetMarkIn/Out`, crop and panel-position commands all push history. `capture_clip_edit`
returns `None` for them, so `Store::dispatch` clones the whole project
(`dispatch.rs:187`) and `History::push` serializes it (`history.rs:630-633`). A zoom or
guide drag can fill the 120-entry / 64 MiB history with view states and evict real edits.

### N2. Many reducer arms return "applied" without changing anything (High)

Examples (all in `reducer/reduce.rs` unless noted):

- `UpdateUpload` returns true even when the id is missing or deserialization fails (`716-725`).
- `UpdateMarker` (`837-855`), `MoveMarker` (`856-861`), `RenameFolder` (`750-755`),
  `MoveFileToFolder` (`756-761`), `SetMarkIn/Out` (`447-454`), `SetZoom` (`460-463`),
  `SetScroll` (`464-472`), `SetTool` (`473-476`), `SetLayout` (`530-533`),
  `SetGuides` (`888-927`), `ApplySegmentCache`/`InvalidateSegmentCache` (`866-887`),
  `LinkClips` (`194-205`), `UnlinkClips` (`206-213`).
- `delete_clips_linked` always returns true (`reducer/clips.rs:8-21`).

The store treats that as a real edit and pushes snapshot history; the shell also clears
its frame cache and supersedes the preview for it.

### N3. `History::push` can insert an unusable entry that wedges undo (High)

`serde_json::to_string(project).unwrap_or_default()` (`history.rs:631`) stores an empty
snapshot on serialization failure. `undo` then tries to restore it, fails, returns false
without popping (`history.rs:695-744`); every later undo hits the same broken entry. The
snapshot captures in `undo`/`redo` also use `unwrap_or_default()` (`699-701`, `749-751`),
which can replace a redo entry with an empty snapshot.

### N4. `ClearAll` leaves the project structurally invalid (High)

It clears sequences but never resets `root_sequence_id` (`reduce.rs:172-188`; same in TS
`reducer.ts:472-487`), so the root id dangles. It also leaves assets, uploads, folders,
media assets, fonts and effects behind while deleting everything that referenced them.

### N5. Membership and identity invariants are not enforced

- `AddTrack` appends the id to `sequence.track_ids` even if the track id already exists
  and replaces the map entry (`reduce.rs:26-33`); same in TS (`reducer.ts:173-185`).
- `AddClip` appends to `track.clip_ids` even when the clip id already exists, then
  overwrites the clip (`reduce.rs:106-126`). `history.rs:923-929` explicitly knows this
  and falls back to snapshots for it.
- `LinkClips` reassigns the group of whatever clips exist and returns true even if fewer
  than two matched, leaving the old group half-alive (`reduce.rs:194-205`).
- `RemoveTrack` deletes the track's clips but does not clean `Clip.effect_ids`/
  `keyframe_ids` or transition metadata beyond the cascade it does run
  (`reduce.rs:34-48`).

### N6. Frame-rate state can become non-finite or contradictory (High)

- `SetFps` writes `fps` without touching `timebase` (`reduce.rs:485-490`), so the persisted
  pair disagrees and `timebase()` keeps returning the old rate.
- `SetSequenceSettings` divides `fps_num / fps_den` with no zero guard (`reduce.rs:504`),
  producing `inf`/NaN. The TS reducer guards with `fpsDen > 0` (`reducer.ts:1351`), so the
  two authorities diverge on the same command.
- Pixel aspect `den` is stored unvalidated in both (`reduce.rs:509-512`,
  `reducer.ts:1353`), and `Sequence::timebase()` only checks the timebase denominator,
  never the pixel aspect (`model.rs:311-327`).

### N7. Clip geometry commands can create dangling or non-finite state (High)

`move_clip` accepts a non-existent target track: validation is skipped, `clip.track_id`
is set to it, and the membership update is skipped (`reducer/clips.rs:591-636`).
`new_start` is not checked for NaN or negatives, so `display` can become NaN/negative.
TS `MOVE_CLIP` has the same hole (`reducer.ts:821-861`).

### N8. Split/merge/unmerge lose or duplicate attached state (High)

- Split clones `applied_effects` and `keyframe_ids` into **both** halves
  (`clips.rs:391-418`, `..original.clone()`), so two clips claim the same effect ids and
  keyframe ids; the keyframe bag is partitioned but the clip-level refs are not.
- Split appends both pieces to the end of `track.clip_ids` instead of the original index
  (`clips.rs:431-435`), destroying lane ordering.
- Merge forces `applied_effects: []`, `effect_ids: []`, `keyframe_ids: []` and
  `label: "merged"` (`clips.rs:524-557`), silently dropping effects on
  text/overlay/shape clips and the original label.
- Unmerge partitions keyframes and retargets transitions, but the merged clip's own
  keyframes are only repartitioned heuristically and child-level `keyframe_ids` are not
  rebuilt (`clips.rs:23-97`).

### N9. `clamp_trim_value` can return an out-of-bounds or negative range (Medium)

`clips.rs:127-134`: when `hi < MIN_CLIP_MS`, `to` is clamped to `hi`, then `from` is
clamped to `to - MIN` (negative if `to < MIN`), and the final `to.max(from + MIN)` pushes
`to` back above `hi`. Verified by hand: `hi=50`, `lo=0`, `MIN=100` yields
`from=-50`, `to=50`.

### N10. `source_duration` unit is ambiguous (Medium)

`hard_bounds_ms` (`clips.rs:105-113`) computes `(trim.to - trim.from)/1000.0` (seconds)
then multiplies `source_duration` by 1000. The persistence test stores
`source_duration: Some(10000.0)` for a 10-second clip
(`octavius-app/src/persistence_ops.rs:657`), which is milliseconds. If that is the real
unit, hard bounds become ~2.8 hours and trims are effectively unbounded; if seconds, the
test value is wrong. Either way the two representations disagree.

### N11. JSON-patch updates silently drop data (Medium)

`UpdateUpload` and `UpdateMarker` round-trip the entity through `serde_json`
(`reduce.rs:716-725`, `837-855`); unknown/future fields are dropped on every update.
`UpdateTransition` does the same (`reduce.rs:366-430`). All three also return true when
the patch failed to deserialize, so the UI believes the update applied.
`SetClipRotoscopeFlags` (`reduce.rs:562-589`) coerces wrong-typed values: a non-bool
becomes `false`, a non-number version becomes `None` (clearing existing state) instead of
rejecting.

### N12. `Store::paste_effects_from_clipboard` mutates content without bumping the revision (Medium)

`dispatch.rs:353-377` pushes history but never increments `self.revision` or sets
`last_changed`, so the Lock 3 event never fires and React mirrors keep the old effects.

### N13. `dispatch_transient` has no guard against content commands (Medium)

`dispatch.rs:384-386` reduces with no history and no revision bump. Any caller that
passes a content command gets a silent, un-undoable, unpublishable mutation. Only
convention prevents it.

### N14. `cancel_batch(false)` leaves applied edits with no history entry (Medium)

`dispatch.rs:512-527` resets `batch_depth` to 0 even from nested batches and, without
`restore`, keeps every edit made in the batch while dropping the snapshot that could undo
it. `cancel_batch(true)` restores only the outermost snapshot.

### N15. `end_batch` can push a snapshot for a view-only gesture, and deep-compares the whole project (Medium)

`dispatch.rs:400-507`: `before != self.project` includes playhead/zoom, so a
playhead-only batch becomes an undo entry (a test even asserts this,
`dispatch.rs:849-855`), and the comparison plus possible full serialization is O(project)
per gesture.

### N16. Batched `UpdateEffect` invalidates the delta but keeps mid-batch slice state (Medium)

`dispatch.rs:155-164`: the gesture correctly falls back to the snapshot, but
`last_changed` is set to whole-project mid-batch while revision is unchanged. Combined
with N12/N17, `last_changed` can be overwritten without a revision bump.

### N17. The revision/changed-slice pair is not invariant (Medium)

For non-undoable commands, `dispatch` calls `record_slices` without bumping `revision`
(`dispatch.rs:105-111`, `229-234`). The API documents `(revision, last_changed)` as read
together; a consumer can observe the same revision with different slices, so a
revision-keyed cache maps to the wrong slice set.

### N18. `UiState::default` has two conflicting definitions (Low)

It deserializes `{}` and falls back to a hand-written struct (`model.rs:715-777`). The
serde defaults say `zoom=0.1`, `crop_area=[0,0,0,0]`, `crop_size=0x0`; the fallback says
`zoom=1.0`, `crop_area=[0,0,100,100]`, `crop_size=1920x1080`. Today serde cannot fail, but
adding one field without a default silently switches every value to the fallback set.

### N19. Track locking is inconsistent between authorities and commands (High)

The TS reducer enforces locks in `ADD_CLIP`, `DELETE_CLIP`, `SPLIT_CLIP`, `MOVE_CLIP`,
`TRIM_CLIP`, `TRIM_CLIP_EDGE`, `UPDATE_TRANSITION`
(`reducer.ts:143-154, 404, 429, 494, 827-828, 897, 914, 1201`). The native reducer
enforces it only in `timeline_ops::overwrite_clip`
(`octavius-core/src/timeline_ops.rs:153`). Deleting/splitting/moving/trimming on a locked
track is refused in TS but succeeds in Rust; `UPDATE_CLIP`/effect edits bypass the lock in
both. In native-authority mode the locked track can be edited anyway.

---

## 2. Lock 3 changed-slice under-reporting (`octavius-app/src/changed_slices.rs`)

These are the dangerous direction: a mirror skips a re-read of a slice the reducer really
changed. Each entry below is confirmed from reducer code, not guessed.

- **L1. `DeleteClip` omits `sequences`** (`changed_slices.rs:126-132`).
  `remove_clip_everywhere` recomputes `sequence.duration` (`clips.rs:265`).
- **L2. `RemoveTrack` omits `keyframesByClip`** (`changed_slices.rs:108-117`).
  `reduce` calls `cascade_keyframes_by_clip_delete` (`reduce.rs:42`).
- **L3. `SplitClip` omits `transitions`** (`changed_slices.rs:123-125`).
  Split calls `apply_transition_actions` (`clips.rs:439`).
- **L4. `CloneClip` / `CloneClipToNewLane` omit `keyframesByClip`**
  (`changed_slices.rs:121-122`). Both clone keyframes (`clips.rs:329`).
- **L5. `MergeClips` / `UnmergeClip` omit `keyframesByClip` and `transitions`**
  (`changed_slices.rs:158-160`). Merge removes two bags, inserts a merged bag and
  retargets transitions (`clips.rs:500-517, 521-523, 581-584`); unmerge does the inverse
  (`clips.rs:63-64, 91-94`).

---

## 3. Frontend engine store (`apps/editor-ui`)

### F1. Undo history stores live object references, and the reducer mutates one in place (Critical)

`runDispatch` pushes `before = this.state` by reference (`store.ts:268, 305`).
`UPDATE_CLIP` does:

```ts
const newDetails = details ? { ...clip.details, ...details } : clip.details;
if (newDetails && "appliedEffects" in newDetails) delete newDetails.appliedEffects;
```

(`reducer.ts:869-872`). When `details` is absent, `newDetails` **is** the existing
`clip.details` object, so the delete mutates the clip shared with every history snapshot
and with `batchBefore`. Undo then restores a project whose details were silently
stripped.

### F2. Redo re-executes the command instead of restoring the recorded result (High)

`undo()` stores `entry.before` and queues `entry.command`; `redo()` (`store.ts:515-548`)
runs `reducer(this.state, command)` again. Commands that mint ids (`nanoid` in
`SPLIT_CLIP`/`CLONE_CLIP`/`MERGE_CLIPS`/`APPLY_TRANSITION`) or depend on current state
produce a different result on redo than the original edit. Undo → redo is not identity,
and the redo entry pushed into `past` records the pre-redo state, not the original
post-state.

### F3. Redo can push a history entry even when the reducer declines (High)

`redo()` does not check `next === this.state` before pushing a new `past` entry
(`store.ts:529-544`). If the target clip/effect no longer exists, the user gets an undo
entry that does nothing, and the next undo consumes it silently.

### F4. `cancelBatch` collapses nested batches and can keep edits without history (Medium)

`store.ts:436-444` sets `batchDepth = 0` (not decrement) and only restores if `restore` is
provided. Called without a snapshot, all batch edits stay live with no undo entry.

### F5. Effect commands always produce a new state, even for no-ops (Medium)

`REMOVE_EFFECT` (`reducer.ts:965-980`), `TOGGLE_EFFECT` (`1015-1032`) and `UPDATE_EFFECT`
(`982-1013`) always build a new clips map/array even when the effect id doesn't exist or
params are unchanged. The store's `next === this.state` early return never fires, so
no-op dispatches create undo entries. The native reducer returns false for missing
effects, so the two stores also disagree on the same command.

### F6. Whole-project commands diverge between TS and Rust (High)

- `CLEAR_ALL` (`reducer.ts:472-487`) leaves `keyframesByClip` and `timelineMarkers` intact;
  native clears both (`reduce.rs:172-188`).
- `REMOVE_TRACK` (`reducer.ts:187-205`) does not clean keyframes or transitions; native
  cascades both.
- `SPLIT_CLIP` (`reducer.ts:489-593`) does not retarget transitions; native does.
- `CLONE_CLIP` (`reducer.ts:596-671`) keeps the source `linkGroupId` (the clone joins the
  original's link group) and keeps stale `keyframeIds` even though `cloneClipKeyframes`
  regenerates keyframe ids (`reducer.ts:36-52, 634-643, 668`).
- `MERGE_CLIPS` (`reducer.ts:702-775`) drops effects, never cleans keyframes/transitions
  of the absorbed clips; `UNMERGE_CLIP` (`778-819`) cannot restore them.
- `MERGE_CLIPS` line 715
  (`first.display.to !== first.display.from + (first.display.to - first.display.from)`)
  is a tautology, so that guard is dead.

### F7. Undo depth depends on which authority is active (Medium)

TS `MAX_HISTORY` is 10 (`store.ts:36-39`); native is 120 (`history.rs:45`). The same user
action has different undo reach depending on whether history lives in Rust or TS, and
`resetHistory` (`store.ts:487-491`) is the manual bridge that drops TS entries whenever
native wins.

### F8. Autosave swallows failure, and the two load paths disagree (High)

`saveProjectToStorage` catches everything, including quota exceeded
(`editor-storage.ts:34-40`), so the editor can believe it autosaved when it did not.
`loadProjectFromStorage` (`editor-storage.ts:42-189`) performs ad-hoc repair and silently
deletes data: clips with blob sources and no native path, uploads without `objectUrl`,
all `adjustment`/`colormatte` clips and uploads, and invalid display/trim ranges are
rewritten. The native load path (`apps/desktop/src-tauri/src/commands/project.rs:184-230`)
instead validates and keeps everything. The two paths produce different projects from the
same file, and the boot path then pushes the pruned TS project into Rust via hydrate.

### F9. `LOAD_PROJECT` through the single dispatch boundary is self-defeating (High)

`native-command-scope.ts` marks only `SET_SCENE_MOVEABLE_REF` as UI-only (`68-76`), so
`LOAD_PROJECT` is mirrored to Rust. The Rust reducer deliberately declines it
(`reduce.rs:25`), and the facade treats a decline of a render-affecting command as
divergence, reports it and re-hydrates from Rust (`dispatch-facade.ts:247-275`). So a
caller using `dispatchEditorCommand(loadProject(...))` applies the load locally and then
has it reverted by reconciliation. `legacy-state-adapter.ts:457-466` documents that it
bypasses the facade for exactly this reason, but any other caller is trapped.

### F10. Batch fallback stores the post-batch project inside a history command (Medium)

`endBatch` pushes
`{ before, command: { type: "LOAD_PROJECT", payload: { project: this.state } } }`
(`store.ts:416-422`). Redo replays that payload object; combined with F1, later in-place
mutations can alter what redo restores. It also retains a second full project object per
batch entry, doubling memory alongside `before`.

### F11. Listener/state hygiene (Low)

`subscribe` is keyed by function identity: subscribing the same function twice then
unsubscribing kills both (`store.ts:229-241`). Listener exceptions are caught and logged,
leaving that subscriber stale but the store running (`store.ts:333-345`) — acceptable,
but silent to the UI.

---

## 4. Keyframe singleton (`use-keyframe-store.ts`)

### K1. One keyframe edit writes the native store twice, producing two undo entries (High)

`syncToEngine` dispatches the whole `SET_KEYFRAME_TRACK` through the facade
(`use-keyframe-store.ts:277-294`), and then `mirrorKeyframeOp` calls the per-key endpoint
(`239-274`). The per-key endpoint (`octavius_keyframe_add/move/update/remove`) goes through
`dispatch_content` → `Store::dispatch` → history
(`apps/desktop/src-tauri/src/commands/dispatch.rs:476-498, 561-649`). So a single
add/move/update/remove is two Rust history entries (or two members of a batch). During an
unbatched drag it is one entry per tick.

### K2. The per-key add wipes bezier handle state (High)

`add_keyframe` replaces any key at the same time with a fresh `Keyframe` (new uuid,
`handles: None`, `preset_ref: None`) (`octavius-core/src/keyframes.rs:331-356`). The
reducer then forces the original id back (`reduce.rs:974-988`), but the handles/preset
written by the preceding whole-track sync are gone. A keyframe with curved handles loses
them every time it is added through this path.

### K3. The singleton is a second owner of keyframe state with a heuristic sync (Medium)

`_keyframesByClip` is module-global (`use-keyframe-store.ts:121-125`); the engine's
`keyframesByClip` is the persistence layer. Hydration is skipped based on a `WeakSet` of
"references we produced" (`127-189`). `markOurs` is applied to whatever the engine holds
after dispatch, even if the reducer declined and produced no new object (`287-288`), so an
external in-place change to that object would never re-hydrate. It is a correct-enough
heuristic, not an ownership boundary.

### K4. Multi-track removals are not batched (Medium)

`removeEffectParamTracks` dispatches one `REMOVE_KEYFRAME_TRACK` per property
(`use-keyframe-store.ts:466-482`); `disableProperty` and `removeClip` dispatch per call
(`726-752`). The atomic `REMOVE_KEYFRAME_TRACKS` command exists but is not used here, so
one user action becomes N undo entries unless the caller happens to be in a batch.

### K5. `enableProperty` persists an empty track (Low)

It creates `{ keyframes: [] }` and syncs it (`use-keyframe-store.ts:699-715`). Empty tracks
then survive into the project and VCS; `SET_KEYFRAME_TRACKS` rejects empty batches but
`SET_KEYFRAME_TRACK` accepts empty tracks.

---

## 5. Persistence, format and crash recovery

### P1. The decoder accepts structurally invalid projects and silently drops future fields (High)

`octavius_format::decode` (`octavius-format/src/lib.rs:143-223`) deserializes straight into
`Project` with no relationship/schema validation, no size cap, and no version detection
for bare project JSON (the primary format). Unknown top-level fields from a newer editor
are silently discarded, then the next save rewrites the file without them. VCS snapshot
decode validates relationships, but the ordinary File Open path does not.

### P2. The ordinary save path has no finite-number gate, while the VCS save does (Critical)

`save_project_to_file` (`octavius-app/src/persistence_ops.rs:55-66`) and
`save_project_to_path_async` (`commands/project.rs:148-161`) serialize directly.
`serde_json` writes NaN/±inf as `null`, and the typed decoder then rejects the file
forever. The new `finite_gate` (`octavius-vcs/src/operations/finite_gate.rs`) runs only
inside `validate_publication_gate` (`operations/mod.rs:374-393`). So the app can still save
a project it will refuse to open, via the plain save/autosave path. File Open validates
(`project.rs:196-201`); boot hydrate does not (`project.rs:248-279`).

### P3. Recovery sessions are never cleared or shut down (Critical)

`recovery_session` is only touched by the autosave trigger
(`apps/desktop/src-tauri/src/commands/vcs.rs:627-645`). New project
(`project.rs:29`), save (`project.rs:170`), open (`project.rs:213`) and hydrate reset only
`recovery_first_dirty`. Consequences:

- After opening project B, autosave keeps writing B into project A's `RecoverySession`
  (old `project_id`, `project_name`, `project_path` in `session.json`); on crash, a
  candidate is presented as A but contains B.
- `RecoverySession::shutdown` is never called on app exit, and `scan_recovery_candidates`
  treats any leftover directory with `clean_exit=false` as a crash
  (`octavius-format/src/recovery.rs:286-347`). A clean exit after an autosave leaves a
  bogus "recovered crashed session" prompt next launch.
- `last_recovery_save` is not reset on project switch, delaying the first snapshot for the
  new project.

### P4. `should_snapshot` does not implement a trailing debounce (Medium)

`octavius-format/src/recovery.rs:206-232`: `dirty_since` is set only on the first dirty
change and never refreshed, and the debounce condition uses time since the *last
snapshot*, not since the last edit. During continuous editing it fires as soon as the
interval since the last snapshot elapses, regardless of ongoing activity. The max-wait
condition is fine; the debounce is misimplemented.

### P5. Clean shutdown is not persisted (Medium)

`RecoverySession::shutdown` sets `meta.clean_exit = true` in memory and then best-effort
deletes the directory without writing the updated meta
(`octavius-format/src/recovery.rs:274-281`). On Windows the open lock handle can make
deletion fail; the directory then survives with `clean_exit=false`. Also,
`scan_recovery_candidates` never removes clean-exit directories with metadata, so they
accumulate (`recovery.rs:336-341`).

### P6. `discard_candidate` is a public path-traversal footgun (Medium)

`octavius-format/src/recovery.rs:350-356` joins an unvalidated `session_id` onto
`recovery_root` and calls `remove_dir_all`. `../..` would delete outside the recovery
root. The desktop caller validates the path first (`vcs.rs:583-586`), but the library API
itself is unsafe.

### P7. Autosave naming can collide and rotation is best-effort (Medium)

Names are second-granular (`octavius-format/src/autosave.rs:84-90, 133-146`): two writes
in the same second overwrite each other, and two projects with the same sanitized stem
share a rotation ring (`file_stem` maps different names to the same stem). `rotate` keeps
at least one file even for `max=0` (`autosave.rs:121-130`), and `write_auto_save` ignores
rotation errors (`autosave.rs:144`), so old autosaves can accumulate unbounded on delete
failure.

### P8. `atomic_write`'s durability claim exceeds its Windows behavior (Medium)

The doc says crash-safe/durable (`octavius-format/src/atomic.rs:37-44`), but directory
fsync is a documented no-op on Windows (`atomic.rs:104-114`), and post-rename file syncs
elsewhere are best-effort (`transaction/staging.rs:482-489`). A power loss can lose the
rename. The code documents the limitation; the module-level claim is stronger than the
guarantee.

### P9. Temp-file collision can fail a write unnecessarily (Low)

`temp_path` uses pid + per-process counter (`atomic.rs:19-28`) with `create_new(true)`
(`atomic.rs:52-59`). A stale temp from a previous process with a reused pid/counter makes
the open fail with `AlreadyExists`; there is no retry with a fresh name even though
`cleanup_stale_temp_files` exists.

### P10. Dirty tracking is a monotonic counter comparison, not content identity (High)

`is_dirty = current_revision != saved_revision` (`commands/vcs.rs:113-115`). Revision only
increases, so after undo/redo back to the saved content the project still reports dirty
forever until a new version is saved. It also reports dirty for no-op commands that bump
the revision (N2). Conversely, `saved_revision` is advanced by non-VCS paths in a few
places, so the flag's meaning drifts.

### P11. Plain-save and VCS-save can race on the same project file (High)

`save_project_to_path_async` clones the project and writes it on a blocking thread
(`commands/project.rs:148-161`); VCS save writes the captured project synchronously later
(`commands/vcs.rs:183-190`). There is no per-path serialization, so the older capture can
finish last and overwrite newer bytes on disk. The in-memory store still has the newer
state, but a crash before the next autosave loses it.

### P12. Load and save are asymmetric about validation (High)

File Open runs the full publication gate (adapter + relationships + finite) but boot
hydrate does not, and plain save runs none. A project can be hydrated, edited, saved to
disk, and then refused on the next File Open.

---

## 6. VCS repository, refs and transaction state machine

### Refs and repository

#### V1. Public untracked ref mutations bypass the repository lock (High)

`set_head_branch` (`octavius-vcs/src/repository/mod.rs:266-295`) and
`update_branch_head` (`repository/mod.rs:376-424`) publish refs through `"untracked_*"`
transaction ids. `publish_refs_transitions` only calls `check_recovery_required` for
untracked ids (`transaction/refs_publication.rs:219-226`) — it does not acquire
`RepoLock`. They can therefore mutate `refs.json`, its projections and the reflog while
another process holds the lock and is mid-transaction. The generation CAS prevents two
simultaneous writes with the same before-image from both succeeding, but the loser may
have already appended a reflog entry, and the whole transaction protocol assumes
exclusion.

#### V2. `update_branch_head` can create a ghost branch (High)

It inserts into `branches` without checking that the branch exists
(`repository/mod.rs:403-409`). `list_branches` iterates `branch_meta` only
(`repository/mod.rs:356-374`), so the ghost is invisible to the UI, while `get_branch`
errors on the missing meta. `RefsManifest::load` validates only HEAD, not
branch/meta/milestone consistency (`repository/refs_manifest.rs:274-299`).

#### V3. Projection sync writes to attacker-chosen paths from persisted ids (Critical)

`sync_projections` joins branch ids, milestone ids and safety ids directly into
filesystem paths (`repository/refs_manifest.rs:430-489`) with no charset validation.
`refs.json` is persisted data and must be treated as adversarial input; an id like
`../../x` makes `atomic_write` create directories and write outside the repository.
`RefsManifest::load` (`refs_manifest.rs:239-261`) never validates ids.

#### V4. `write_thumbnail` / `read_thumbnail` path traversal (Medium)

`repository/mod.rs:597-605` interpolates an unvalidated `commit_id` into
`thumbnails/{id}.jpg`. The save path passes a generated hash, but both methods are public.

#### V5. Initialization can brick a repository directory (High)

`init` writes `repository.json` before `refs.json` (`repository/mod.rs:178-217`). A crash
between them leaves metadata without the manifest; `open_or_init` then refuses forever via
`require_refs_manifest` (`repository/mod.rs:63-87, 151-167`) and never self-heals. `init`
also runs unlocked and can race another process.

#### V6. CAS in `save_verified` is only process-local (Medium)

The mutex (`repository/refs_manifest.rs:11-17, 345-346`) serializes threads in one
process; cross-process exclusion depends entirely on callers holding `RepoLock`.
`save(expected_generation=None)` (`refs_manifest.rs:373-407`) skips CAS altogether and can
overwrite an intervening publication. Both are APIs whose safety depends on unenforced
caller discipline.

#### V7. Reflog grows without bound but reads are capped (Medium)

`append_reflog` never rotates (`repository/reflog.rs:60-75`), while `read_reflog_file`
refuses more than 16 MiB / 50k entries (`reflog.rs:9-11, 23-58`). Once the cap is crossed,
every history operation that reads the reflog fails permanently. Appends also use a
multi-syscall `writeln!` without a lock, so concurrent writers can interleave.

### Journal and transaction lifecycle

#### V8. Journal reads silently truncate above 16 MiB (Critical)

`read_journal` takes `MAX_JOURNAL_BYTES + 1` from the file (`transaction/event.rs:147-156`)
and stops at EOF of that limited reader. If the journal is longer and the cut lands on a
line boundary, later events (including `Committed` or `RolledBack`) are silently ignored;
the fold reports `Pending`, and recovery may roll back a transaction that actually
committed. It should error when the cap is hit. (Reflog has the same silent-truncation
shape, lower impact.)

#### V9. Journal append does not fsync the transactions directory (Medium)

First append creates the file and syncs its data (`transaction/event.rs:107-117`) but never
syncs the parent directory. After a crash the file entry itself may be lost even though
the bytes were synced, breaking the "journal is sole authority" claim.

#### V10. `commit` and `rollback` do not check the transaction's current state (Medium)

`transaction/manager.rs:270-349` will append `Committed` after `RolledBack` (or vice
versa). The fold later rejects the illegal transition (`transaction/view.rs:15-27`), which
turns the journal into a corrupt one and blocks mutations. A guard at append time would
preserve the state machine instead of poisoning it.

#### V11. One corrupt transaction blocks the whole recovery inventory (Medium)

`scan_all_views` fails on the first unreadable/fold-failing transaction
(`transaction/manager.rs:62-104`). That is fail-closed by design, but it also means a
single corrupt JSON file prevents recovery of every healthy pending transaction and
blocks GC root pinning until manual repair.

#### V12. Pending transactions do not block new mutations (Medium)

`scan_active_views` includes `Pending` (`transaction/manager.rs:120-126`), but
`check_recovery_required` only errors on `Conflict`/`RecoveryRequired`
(`manager.rs:130-141`). A crashed transaction that published refs but never journaled its
terminal event can coexist with a new transaction; both derive
`refs_generation_target = current + 1` from the same manifest. Recovery of the older one
later can then misinterpret the newer generation.

### Recovery

#### V13. Recovery's "complete target" path skips the full publication gate (High)

`transaction/recovery.rs:308-333` decodes staging and checks only
`validate_project_relationships`. It does not run adapter validation or the finite gate
that `validate_publication_gate` performs. A staged project that the normal save path
would reject can be committed by recovery. `resolve_post_publication_failure`
(`recovery.rs:760-886`) is worse: it materializes and swaps staging by hash alone, with no
decode or validation at all.

#### V14. Compensation can "succeed" while the working file still diverges from the restored refs (High)

When the original working file did not exist, `before_hash` is empty and
`run_compensation` deliberately leaves whatever working file is there
(`transaction/recovery.rs:702-735`; Case A has the same `|| before_hash.is_empty()`
acceptance at `recovery.rs:208-232`). The compensation is then journaled `Committed` and
the original `RolledBack`, while a half-written target file remains on disk. The next open
can read that file as the project while refs point to the old commit.

#### V15. The Windows swap has an unrecoverable crash window (High)

`atomic_swap_working_file` on Windows copies the destination to a backup, **removes** the
destination, then renames the temp (`transaction/staging.rs:339-473`). A process crash
between remove and rename leaves no working file. Recovery only looks at the working file
hash and the staging/before images; it never restores from `.swpbackup` or the adjacent
temp. The transaction can land in `Conflict` despite both valid files existing on disk.
On POSIX this window does not exist.

#### V16. Publication can be misclassified when evidence is duplicated or partial (Medium)

`read_before_evidence` and `read_prepared_payload` take the **last** matching event
(`transaction/refs_publication.rs:79-143`) instead of rejecting duplicates or
disagreement. The declared `transitions` list is journaled but never verified against
what `apply` actually changed, so the audit trail can claim one transition while the
manifest changed another.

### Operations

#### V17. Branch switch can discard an unborn-branch working file and can wedge recovery (High)

`operations/branch.rs:60-165`:

- The dirty guard only runs when the current branch has a HEAD commit (`64-83`). Switching
  away from an unborn branch silently overwrites an unsaved working file (or leaves it
  stale).
- The guard compares the on-disk file to VCS HEAD, not to the editor's in-memory state, so
  unsaved editor changes are invisible (the known R2 class).
- It computes `target_hash` and passes it to `TransactionManager::begin` (`106-118`) even
  on the path where no working file exists and nothing is staged (`149-157`). If a crash
  happens after HEAD publication and before commit, recovery sees a non-empty target with
  no staging and can only produce `Conflict` (`transaction/recovery.rs:300-351`), even
  though the refs publication was the entire deliverable.
- When the target branch has no commits, HEAD moves but the working file is left
  containing the old branch's project (`88-96, 149-157`).

#### V18. In-place `restore_version` never moves refs and can silently discard unsaved work (Critical)

`operations/history.rs:21-95`: with `create_new_version = false`, it stages and swaps the
historical project into the working file, then commits a transaction claiming
`head_commit_after = Some(commit_id)` even though HEAD was never moved. The working tree is
now intentionally dirty relative to HEAD, and the next `switch_branch`/`rollback_branch`
refuses it as dirty. There is also no dirty guard before overwriting the working file,
unlike switch and rollback, so unsaved edits are destroyed without warning.

#### V19. `rollback_branch` can overwrite the working file with a non-active branch (High)

`operations/history.rs:107-284` never checks that `branch_id` is the HEAD branch. It moves
that branch's pointer and materializes its target into the working file, while the active
HEAD may point elsewhere. The dirty guard compares the working file to the *active* HEAD,
but the write installs a different branch's snapshot. The safety-pin id uses `now` at
millisecond resolution (`history.rs:185`), so two rollbacks within the same millisecond
collide and the second overwrites the first redo pin.

#### V20. Restore-as-new-version has a TOCTOU between releasing and reacquiring the lock (Medium)

`operations/history.rs:36-43` captures only the branch id, drops the lock, and re-saves.
The expected-branch guard catches a branch switch but not a new commit on the same branch,
so the restore can create a version on top of a moved HEAD.

#### V21. Save-version dedup silently proceeds on a read failure (Low)

`operations/save.rs:72-85`: if the HEAD commit cannot be read, dedup is skipped and a
duplicate commit is created (or the later parent read fails and compensation runs). The
error is swallowed rather than surfaced.

#### V22. `materialize_target` reports success without a working file (Medium)

`operations/mod.rs:250-281` returns `Ok(())` when the working file does not exist, so
save/merge/rollback can publish refs and commit while no working file was ever written.
That is documented as "the desktop app owns creation", but it makes the transaction's
`target_project_hash` a claim about a file that was never installed.

---

## 7. Merge engine (including the uncommitted RS-5 work)

### M1. `ui.*` is still silently "ours" except marks (High)

`merge/mod.rs:86` starts from `ours.clone()`, and only `ui.mark_in`/`ui.mark_out` are
merged (`merge/mod.rs:217-218`). Every other `UiState` field (selection, playhead, zoom,
panels, crop, export, guides, workspace, project id) passes through with no conflict.
`show_upload_modal` (`model.rs:1100`) is also unmerged. This is the same class RS-5 just
fixed for `master_volume`, `view_timeline` and `sequence.pixel_aspect`
(`merge/mod.rs:104-112, 145-149`) but the sweep stopped at the `ui` boundary.

### M2. Relationship validation only runs when there are no conflicts (Medium)

`merge/mod.rs:237-250`: a conflicted merge returns a `partial_project` that may violate
relationship closure. Callers currently don't publish the partial (combine/delta return it
to the UI for resolution), and `resolve_merge_conflicts` re-validates
(`merge/mod.rs:302-308`), so this is contained — but the partial object is not a valid
project and is labeled only by convention.

### M3. Time ranges merge `from` and `to` independently (Medium)

`merge/entity.rs:55-83`: one branch changing `from` and another changing `to` can produce
`to < from` with no conflict. The publication gate catches it at save, but the merge
reports "clean" for an impossible range, and the user has no conflict entry to resolve.

### M4. Compound clip data is merged as one scalar (Medium)

`merged_clip_data` (`merge/entity.rs:246-254`) goes through `merge_scalar`: concurrent
edits to different children conflict and default to ours. It is fail-closed, but any
concurrent edit inside a compound clip is unmergeable at child granularity.

### M5. Track merge is now complete, but the split left an unused import (Low)

`merge/track.rs:12-119` covers every `Track` field except `id` and `clip_ids` (membership
is merged separately at `merge/mod.rs:179-191`). `merge/entity.rs:3` still imports
`Track`, producing the only compiler warning in the crate.

### M6. `version` uses `max` by policy (Low)

`merge/mod.rs:95`: documented as a monotonic schema counter, not content. It is a
deliberate exception to the one-owner rule, but it means a merge can claim a version the
merged content was never validated against.

---

## 8. Shell/UI state stores (smaller, but real)

### U1. WebGPU preview has three independently writable status fields with no invariant (Medium)

`apps/editor-ui/src/features/editor/player/webgpu-preview-state.ts`:

- `expireLiveness` sets status `waiting` but leaves `monitorPresentation = "displaying"`
  and validity true (`72-82`).
- `noteMonitorFailed` sets presentation failed but leaves status (`161-168`).
- `setWebGPUPreviewStatus("failed")` leaves presentation untouched (`96-103`).
- `applyNativePresentationVerdict` can set `displaying` while status is `waiting`/`failed`
  (`107-121`).
- `noteFramePresented` invents `validForCurrentAsset/Request = true` (`123-137`) despite
  the comment that the frontend never invents its own validity claim.
- The liveness timer is never cleared on teardown, and the snapshot is a process-wide
  singleton shared by every preview surface.

### U2. `use-store.ts` duplicates scroll state (Low)

`scroll` is local React state (`store/use-store.ts:52, 61-63`) while the project also owns
`ui.scrollX/Y`; the local copy is never hydrated from the engine, so the hook and the
project can disagree.

### U3. `LegacyStateAdapter` can overwrite live state from partial legacy payloads (High)

`apps/editor-ui/src/features/editor/engine/legacy-state-adapter.ts`:

- `buildProjectFromLegacyPayload` (`59-168`) replaces the entire `tracks` and `clips`
  maps from whatever the legacy payload contains; anything not represented is dropped,
  while `...current` keeps keyframes, transitions and selection that may now reference
  removed clips.
- `updateState` (`380-468`) dispatches selection/scroll/zoom/playhead as separate commands
  (scroll and zoom are undoable), then dispatches `LOAD_PROJECT` **directly to the TS
  store only** (`463-466`), bypassing the facade and native store. TS and Rust therefore
  diverge after every legacy state push, by design.
- Fallbacks mix a stale `state` captured at function entry (`406-454`) with fresh
  `engineStore.getState()` inside the builder (`60`), so a concurrent update can be
  half-adopted.
- `subscribeFactory` (`296-329`) makes the proxy claim (`371-376`) that **any**
  `subscribeTo*` method exists; unknown ones receive a whole snapshot object instead of
  the specific value they asked for. Unsupported subscriptions are masked rather than
  failing.
- Every subscriber recomputes `self.getState()` on every engine change (`302-303`), so
  notification cost is O(listeners × project mapping).
- Listener exceptions are swallowed with empty `catch` blocks (`255-260, 307-317`),
  violating the explicit-degradation rule.

### U4. `audio-editor-store` always notifies, even for identical values (Low)

`set()` (`panels/audio-workspace/audio-editor-store.ts:118-122`) replaces state and wakes
every listener unconditionally; drag-tick setters cause render churn. Favorites
persistence is best-effort and swallowed (`94-102`), acceptable for UI-only data but
silent.

---

## 9. Coverage and confidence

**Read for this audit:** the state-machinery surface across the engine, VCS, format and
editor state layers listed at the top, plus the callers needed to confirm each claim
(lock checks, the keyframe double-write, the recovery-session lifecycle).

**Not read:** unrelated rendering, effects, fonts and most UI component code (~800 source
files total). Findings are drawn from source code; conclusions that depend on a caller
were tracked to that caller. Where a claim is a design tradeoff rather than a defect
(e.g. `merge::version::max`), it is labeled as such.

**If a single file was intended by the request:** point at it and the audit can be
re-run at that granularity.

---

## 10. Suggested fix order

Ordered by data-loss risk, not by count:

1. **P3 / recovery session ownership** (cross-project autosave contamination + false
   crash prompts) and **P2** (save without the finite gate while load enforces it).
2. **F1** (reducer in-place mutation corrupting TS undo snapshots) and **V14/V15**
   (compensation reporting success with a divergent/missing working file).
3. **V8** (silent journal truncation can make recovery roll back a committed
   transaction) and **V18** (in-place restore destroys unsaved work and lies about HEAD).
4. **N1/N2 + F5** (no-op and view state flooding both undo stacks) and **V10**
   (terminal-state guard before journaling).
5. **L1-L5** (changed-slice under-reports) and **V3** (projection path traversal from
   persisted ids).
6. **S1/S2** longer term: move transient UI state out of `Project`, and collapse
   `fps`/`timebase`, the marker/keyframe/effect registries, and the dual TS/Rust writers
   to one owner each.
