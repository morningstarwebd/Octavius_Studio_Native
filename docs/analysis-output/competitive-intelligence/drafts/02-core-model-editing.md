# 02 — Core Project Model & Editing Engine

Evidence-first reverse-engineering report. Source is the only evidence; docs/README claims
are ignored unless a test or code path corroborates them. Every claim carries
`path:line`. Status vocabulary: fully-implemented-and-reachable /
implemented-incompletely-integrated / implemented-unused / partial /
placeholder-mock / duplicated / legacy / broken-inconsistent / unverified.

Snapshot: working tree at `D:\Octavius_Studio_Native`, 2026-12-22. No repository file was
modified; the only write is this document.

---

## 1. Scope & coverage ledger

### 1.1 Corpus size

| Area | Files | Lines | Bytes |
|---|---:|---:|---:|
| `rust/engine/crates/octavius-core/src` (all `.rs`) | 158 | 61,710 | 2,458,059 |
| `rust/engine/crates/octavius-format/src` (all `.rs`) | 4 | 1,702 | ~55 KB |

### 1.2 Read fully (63 files in octavius-core + 4 in octavius-format)

Priority/engine files (all read end-to-end):

- `model.rs` (1,798), `commands.rs` (1,983), `command_registry.rs` (502), `history.rs` (2,125)
- `keyframes.rs` (1,450), `timeline_ops.rs` (834), `timeline_ops_tests.rs` (581)
- `transitions.rs` (586), `effects.rs` (400), `lumetri.rs` (490), `lumetri_registry.rs` (28)
- `masks.rs` (859), `masks_matte.rs` (224), `mask_assets.rs` (609), `text.rs` (410)
- `time.rs` (512), `time_convert.rs` (649), `timebase.rs` (84), `wire_time.rs` (147),
  `time_context.rs` (25), `temporal.rs` (204)
- `selectors.rs` (656), `scopes.rs` (210), `audio.rs` (319),
  `caption_templates.rs` (261), `caption_templates_registry.rs` (121), `fonts.rs` (270)
- `settings_validation.rs` (88), `silence_types.rs` (227), `curves.rs` (29),
  `source_edit.rs` (330), `ripple_delete.rs` (32)
- `fonts_registry/{mod,types,helpers,default_and_categories}.rs`,
  `fonts_registry/{rows,definitions,families}/mod.rs`
- `effects_registry/mod.rs` and `effects_registry/macros.rs`
- `reducer/{mod,reduce,clips,trim,transitions,transition_retarget,keyframes,text,tracks,helpers,locks}.rs`
- `ripple_delete/{types,scope,state,intervals,transitions,planner}.rs`
- `octavius-format`: `lib.rs` (918), `atomic.rs` (207), `load_repair.rs` (296), `recovery.rs` (466)

### 1.3 Read partially (exact unread ranges recorded)

| File | Read | Unread | Why |
|---|---|---|---|
| `transitions_registry.rs` (3,467) | 1–120, 3,189–3,268, 3,455–3,467 | 121–3,188, 3,269–3,454 | generated data tables; structure, full index list and adopted tail verified |
| `audio_registry.rs` (407 lines, 84 KB) | 1–60 | 61–407 | generated data table; counts/IDs checked by its own tests (`audio.rs:164-215`) |
| `text_animations_registry.rs` (273) | 1–80 | 81–273 | generated data table; counts checked at `text.rs:394-400` |
| `fixtures.rs` (462) | 1–120 | 121–462 | one long fixture builder `create_test_project` (`fixtures.rs:19`) |

### 1.4 Inspected only via metadata / counts / test names (not read line-by-line)

- Font data tables `fonts_registry/{rows,families,definitions}/*` (data only; totals verified:
  991 rows, 187 families, 124 definitions, see §7.4).
- `effects_registry/{adjust,blur,distort,film_impact,generate,keying,lights,stylize,transform,utility}.rs`
  and `effects_registry/color/*` (generated `VideoEffectDef` data; counts/categories/disabled
  flags verified by grep: 120 definitions, 17 disabled).
- `reducer/tests/*.rs` and `ripple_delete/tests.rs` (test names enumerated, counts recorded in §9).
- Nothing else: every other file in scope is in §1.2.

No long builds or full test runs were performed. Test counts are static `#[test]` occurrences,
not execution results.

---

## 2. Architecture

### 2.1 Crate role

`octavius-core` is the pure state/document crate: "this crate owns state mutation + query
only" (`lib.rs:1-7`). It has no I/O, no UI. Its public surface is `History`, the model types,
`reduce`/`is_undoable` and the timebase types (`lib.rs:44-47`).

`octavius-format` is the persistence crate on top of it: envelope/bare-JSON decode, schema
gating, load repair, atomic writes and crash recovery (`octavius-format/src/lib.rs:1-20`).

### 2.2 Project document model (`model.rs`)

The project is a flat, id-keyed document:

- `Project` (`model.rs:1170-1223`): `root_sequence_id` + maps `sequences`, `tracks`, `clips`,
  `transitions` (typed), plus opaque maps `assets`, `effects`, `captions`, `keyframes`,
  `markers`; `ui`, `uploads`, `folders`, `media_assets`, `fonts`, `keyframes_by_clip`,
  `background`, `timeline_markers`, `source_markers`, `global_grading`, `master_volume`.
- `Sequence` (`model.rs:286-301`): owns ordered `track_ids` and the frame rate in two forms:
  legacy float `fps` plus exact rational `timebase` (`SequenceTimebase`), and optional
  `pixel_aspect`.
- `Track` (`model.rs:251-279`): ordered `clip_ids` (authoritative membership), `locked`,
  `muted`, `hidden`, `solo`, `paired_track_id`, audio `format`, track-level `applied_effects`.
- `Clip` (`model.rs:113-176`): timeline interval `display {from,to}` plus source window
  `trim {from,to}` (milliseconds, f64), `transform`, open `details` JSON, `applied_effects`,
  `link_group_id`, rotoscope fields, merge fields (`merged_clip_data: Option<Vec<Clip>>`,
  recursive), `source_fps`, `source_duration`, `insertion_in/out`.
- `Transition` is a top-level record (`model.rs:396-411`), not a clip field, with
  `placement` IN/OUT/BETWEEN, `alignment`, `easing`, `params`, `reverse`, `handles`.

Only `transitions` (and marker/upload/folder/media/font records) are typed. `details`,
effect `params`, masks, text properties, metadata and the `assets/effects/captions/keyframes/
markers` maps are untyped `serde_json::Value` (`model.rs:141, 1183-1193`). This is deliberate
TS-JSON parity, but it means the "model" validates almost nothing inside those bags.

Serialization intent: byte-identical TS project JSON. Optional fields use
`skip_serializing_if` to mimic `JSON.stringify` dropping `undefined` (`model.rs:118-131`,
tests `model.rs:1412-1502`). `create_empty_project` mirrors the TS cold-open state: 1080×1920
canvas, "Main", 30 fps, paired V1/A1 tracks, transparent background, version 2
(`model.rs:1236-1331`).

### 2.3 Command pipeline

```
EditorCommand (wire)            commands.rs
   │  {type, payload} adjacent tagging          commands.rs:88-93
   ▼
Store::dispatch                  octavius-app/src/dispatch.rs (outside this scope)
   │  store-local intercept     dispatch.rs:115-117
   │  is_undoable?              dispatch.rs:119 / helpers.rs:117
   │  capture pre-state         history.rs:936 (capture_clip_edit)
   ▼
reduce(&mut Project, cmd)        reducer/reduce.rs:25-31
   │  lock guard                 reduce.rs:33-40 / locks.rs:33
   │  per-variant arm            reduce.rs:41-1427
   │  grow-only duration         reduce.rs:27-29 / helpers.rs:211
   ▼
finish_clip_edit → History push history.rs:1162 / 639
```

- 118 wire variants, all serde-renamed to SCREAMING_SNAKE and all covered by
  `command_wire_name` (`commands.rs:93-718`; `command_registry.rs:327-448`). Verified
  mechanically: 118 serde renames = 118 registry wire names, no duplicates.
- The registry is a *declared* capability manifest, not an executor: each variant has a
  `CommandCapability` with operation class, reachability and evidence strings
  (`command_registry.rs:46-60, 192-324`).
- 121 public functions in `commands.rs`, mostly TS-named factory constructors (e.g.
  `add_clip`, `move_clip`, `set_volume` percent 0–200 at `commands.rs:809-814`), plus
  `is_edit_mutation_command` (`commands.rs:1443-1491`).

### 2.4 Reducer boundary and lock guard

`reduce` is the authoritative mutation boundary. Before any arm runs, a central lock guard
rejects the whole command when it would touch a locked track (`reduce.rs:33-40`;
`locks.rs:33-158`). Deliberately unguarded: `UPDATE_TRACK` (must be able to unlock),
selection/transport/view/marker/upload/folder/font commands, `CLEAR_ALL`, segment-cache
bookkeeping, and `RIPPLE_DELETE` (its own scope honours locks) (`locks.rs:14-23`).

After every successful command the persisted root duration grows to content end but never
shrinks (`reduce.rs:25-31`; `helpers.rs:207-219`).

### 2.5 Keyframe representations (three coexist)

1. `Project.keyframes: HashMap<String, Value>` (`model.rs:1191`) — legacy/dead map. The
   reducer only clears it on `CLEAR_ALL` (`reduce.rs:201-206`); VCS treats it as a legacy
   field. No editor command writes it.
2. `Project.keyframes_by_clip: HashMap<String, Value>` (`model.rs:1207`) — the authoritative
   per-clip bag (`{property: KeyframeTrack JSON}`), manipulated by reducer helpers
   (`reducer/helpers.rs:57-92`) and partitioned on split/overwrite/merge/ripple.
3. `Clip.keyframe_ids: Vec<String>` (`model.rs:147`) — legacy projection, explicitly described
   as such and maintained only after partitions (`timeline_ops.rs:120-122, 390-405`).

Typed view: `KeyframeTrack { property, keyframes, default_value, value_type_name }`
(`keyframes.rs:136-146`), `Keyframe` with time/value/interpolation/handles/preset
(`keyframes.rs:112-132`). 19 builtin properties are declared (`keyframes.rs:187-340`).

### 2.6 Time model

Layered, with multiple authorities:

- `Tick` exact integer ticks at 254,016,000,000/s and rational `FrameRate`
  (`time.rs:10-12, 114-306`).
- Semantic newtypes `SequenceTick`, `ClipLocalTime`, `CompositionTick`, `SourceTick`,
  `FrameIndex`, `AudioSampleIndex` (`temporal.rs:32-54`).
- Exact conversions and wire uncertainty (`temporal.rs:120-158`; `wire_time.rs:56-88`).
- Rational display↔source mapping with speed/reverse (`time_convert.rs:249-348, 442-461`).
- Sequence rate authority `TimeContext` (`time_context.rs:15-24`).

### 2.7 Persistence format

- Envelope `{format, schema_version, generator, project}` or bare Project JSON or legacy
  envelope; newer schema rejected, older migration registry is empty
  (`octavius-format/lib.rs:31-38, 158-257`).
- Decode-time repair for sequence settings (canvas pair, fps↔timebase, pixel aspect) with a
  repair ledger; contradictory or both-invalid pairs refuse the load by name
  (`load_repair.rs:11-28, 29-296`).
- Probe validation/normalization, legacy transition placement migration, duration
  normalization (`lib.rs:259-459`).
- Atomic durable writes with Windows rename retry (`atomic.rs:37-102`); crash-recovery
  sessions with OS file locks and debounced snapshots (`recovery.rs:1-389`).

---

## 3. Command inventory (118 variants)

All 118 are matched exhaustively in `reduce_inner` (`reduce.rs:41-1427`) and in
`command_wire_name` (`command_registry.rs:327-448`). "Real arm" = mutates state.
"No-op arm" = returns false by design. "Store-local" = `Store::dispatch` handles it before the
reducer (`dispatch.rs:115-117, dispatch_store_local`).

| Family | Wire names (`commands.rs` line) | Reducer evidence | Status |
|---|---|---|---|
| Project lifecycle | `LOAD_PROJECT` (94) | no-op `reduce.rs:42` ("handled by loader") | fully-implemented-and-reachable via loader |
| Track | `ADD_TRACK` (96), `REMOVE_TRACK` (109), `UPDATE_TRACK` (111), `INSERT_TRACK_ABOVE` (129), `INSERT_TRACK_BELOW` (131) | `reduce.rs:43-126`; `tracks.rs:47-85` | fully-implemented-and-reachable |
| Clip edit | `CLONE_CLIP_TO_NEW_LANE` (133), `ADD_CLIP` (135), `OVERWRITE_CLIP` (141), `RESOLVE_OVERWRITE` (147), `ROLL_CLIP` (149), `SLIP_CLIP` (155), `SLIDE_CLIP` (160), `DELETE_CLIP` (165), `CLEAR_ALL` (167), `SPLIT_CLIP` (169), `CLONE_CLIP` (176), `LINK_CLIPS` (178), `UNLINK_CLIPS` (180), `MERGE_CLIPS` (182), `UNMERGE_CLIP` (184), `MOVE_CLIP` (186), `UPDATE_CLIP` (193), `TRIM_CLIP` (213), `TRIM_CLIP_EDGE` (220) | `reduce.rs:127-317`; `clips.rs`; `trim.rs`; `timeline_ops.rs` | mixed: 15 Reachable, `OVERWRITE_CLIP`/`ROLL_CLIP`/`SLIP_CLIP`/`SLIDE_CLIP` TestOnly (`command_registry.rs:214-218`) |
| Effects | `APPLY_EFFECT` (229), `REMOVE_EFFECT` (234), `UPDATE_EFFECT` (236), `TOGGLE_EFFECT` (242), `SET_TRACK_EFFECTS` (470) | `reduce.rs:318-366, 110-120` | fully-implemented-and-reachable |
| Transitions | `APPLY_TRANSITION` (248), `REMOVE_TRANSITION` (284), `UPDATE_TRANSITION` (286) | `reduce.rs:367-471`; `transitions.rs:27-226` | fully-implemented-and-reachable |
| Transport / selection | `SET_SELECTION` (291), `SET_PLAYHEAD` (293), `SET_PLAYING` (295), `SET_PLAYBACK_RATE` (297), `UNDO` (333), `REDO` (335) | `reduce.rs:472-487, 1426`; Undo/Redo are no-ops (Store owns them) | fully-implemented-and-reachable |
| Marks / zoom / scroll | `SET_MARK_IN` (299), `SET_MARK_OUT` (301), `CLEAR_MARKS` (303), `SET_ZOOM` (305), `SET_SCROLL` (307) | `reduce.rs:488-513` | fully-implemented-and-reachable |
| Sequence / settings | `SET_CANVAS` (314), `SET_FPS` (316), `SET_SEQUENCE_SETTINGS` (318), `SET_PROJECT_NAME` (331), `SET_GLOBAL_GRADING` (344), `SET_PROJECT_MASTER_VOLUME` (354), `SET_BACKGROUND` (496) | `reduce.rs:518-631, 616-627, 628-631, 944-947`; `settings_validation.rs` | fully-implemented-and-reachable |
| Clip metadata | `SET_CLIP_LABEL` (337), `SET_TEXT_BEHIND_ROTOSCOPE` (360), `SET_CLIP_ROTOSCOPE_FLAGS` (362) | `reduce.rs:605-611, 640-671` | fully-implemented-and-reachable |
| UI / layout / crop / export / folder state / tool | `SET_LAYOUT` (342), `SET_ROTOSCOPE_PANEL_OPEN` (356), `SET_ROTOSCOPE_PANEL_POSITION` (358), `SET_AUDIO_GRAPH_PANEL_OPEN` (376), `SET_AUDIO_GRAPH_PANEL_POSITION` (378), `SET_CROP_TARGET` (380), `SET_CROP_AREA` (382), `SET_CROP_SRC` (384), `SET_CROP_ELEMENT` (386), `SET_CROP_STATE` (388), `CLEAR_CROP` (399), `SET_EXPORT_STATE` (401), `SET_FOLDER_STATE` (428), `SET_TOOL` (435), `SET_UPLOAD_MODAL` (466), `SET_VIEW_TIMELINE` (498), `SET_GUIDES` (524) | `reduce.rs:612-615, 632-679, 680-729, 730-793, 514-517, 889-892, 948-951, 1040-1079` | fully-implemented-and-reachable |
| Uploads / folders / assets / fonts | `ADD_UPLOAD` (437), `UPDATE_UPLOAD` (439), `REMOVE_UPLOAD` (441), `CLEAR_UPLOADS` (443), `ADD_FOLDER` (445), `REMOVE_FOLDER` (447), `RENAME_FOLDER` (449), `MOVE_FILE_TO_FOLDER` (451), `ADD_MEDIA_ASSET` (456), `UPDATE_MEDIA_ASSET_SOURCE_REVIEW` (461), `SET_FONTS` (468) | `reduce.rs:794-896` | fully-implemented-and-reachable |
| Keyframes | `SET_KEYFRAME_TRACK` (475), `REMOVE_KEYFRAME_TRACK` (481), `SET_KEYFRAME_TRACKS` (487), `REMOVE_KEYFRAME_TRACKS` (489), `CLEAR_KEYFRAMES_FOR_CLIP` (494), `KEYFRAME_ADD` (581), `KEYFRAME_UPDATE` (595), `KEYFRAME_REMOVE` (606), `KEYFRAME_MOVE` (613) | `reduce.rs:897-943, 1107-1210`; `reducer/keyframes.rs` | fully-implemented-and-reachable |
| Masks | `MASK_ADD` (622), `MASK_UPDATE` (630), `MASK_REMOVE` (638), `MASK_ASSET_CREATE` (647), `MASK_ASSET_UPDATE` (656), `MASK_ASSET_DELETE` (664), `MASK_ASSET_DUPLICATE` (672), `MASK_ASSET_LINK` (681), `MASK_ASSET_UNLINK` (689) | `reduce.rs:1211-1393`; `masks.rs`, `mask_assets.rs` | `MASK_*` reachable (tauri_internal), `MASK_ASSET_*` TestOnly (`command_registry.rs:311-319`) |
| Markers | `ADD_MARKER` (500), `REMOVE_MARKER` (502), `UPDATE_MARKER` (504), `MOVE_MARKER` (506), `CLEAR_MARKERS` (508), `ADD_SOURCE_MARKER` (510), `UPDATE_SOURCE_MARKER` (512), `REMOVE_SOURCE_MARKER` (514) | `reduce.rs:952-1017` | fully-implemented-and-reachable |
| Segment cache | `APPLY_SEGMENT_CACHE` (516), `INVALIDATE_SEGMENT_CACHE` (522) | `reduce.rs:1018-1039` | fully-implemented-and-reachable |
| Ripple delete | `RIPPLE_DELETE` (537) | `reduce.rs:1080-1091`; `ripple_delete` | fully-implemented-and-reachable |
| Clipboard | `COPY_SELECTION` (560), `PASTE_AT_PLAYHEAD` (569), `CUT_SELECTION` (575), `EFFECT_COPY` (697), `EFFECT_COPY_ALL` (703), `EFFECT_PASTE` (707) | reducer no-ops `reduce.rs:1101-1106`; Store-local (`dispatch.rs` `dispatch_store_local`) | fully-implemented-and-reachable through Store |
| Shape | `SHAPE_ADD` (712) | `reduce.rs:1394-1425` | fully-implemented-and-reachable |

### 3.1 Reducer no-op arms (9 of 118)

`LOAD_PROJECT` (`reduce.rs:42`), the six clipboard commands (`reduce.rs:1101-1106`), and
`UNDO`/`REDO` (`reduce.rs:1426`). Each is intentional and documented; none is an unimplemented
stub. No arm is missing (exhaustive match compiles by construction).

### 3.2 Declared reachability classes (`command_registry.rs`)

Derived from the manifest entries (`command_registry.rs:192-324`, counts verified by grep):

| Class | Count | Examples |
|---|---:|---|
| Reachable | 94 | `ADD_CLIP`, `MOVE_CLIP`, `TRIM_CLIP_EDGE`, `RIPPLE_DELETE`, `UNDO`, `REDO` |
| Internal | 14 | `COPY_SELECTION`, `PASTE_AT_PLAYHEAD`, `CUT_SELECTION`, `KEYFRAME_*`, `MASK_ADD/UPDATE/REMOVE`, `EFFECT_COPY*`, `EFFECT_PASTE`, `SHAPE_ADD` |
| TestOnly | 10 | `OVERWRITE_CLIP`, `ROLL_CLIP`, `SLIP_CLIP`, `SLIDE_CLIP`, `MASK_ASSET_CREATE/UPDATE/DELETE/DUPLICATE/LINK/UNLINK` (6) |
| Unsupported | 0 | — |

Operation classes (summed across all 118 manifest entries): Content 83, PersistentUi 20,
TransportMirror 10, NonUndoableContent 4, ProjectLifecycle 1 (`LOAD_PROJECT`).

The TestOnly label is corroborated outside core: `OVERWRITE_CLIP`, `ROLL_CLIP`, `SLIP_CLIP`,
`SLIDE_CLIP` and `MASK_ASSET_*` appear in `octavius-app/src/changed_slices.rs` but have no
production producer in the Rust workspace (grep of `rust/`).

---

## 4. Editing semantics in the reducer (key findings)

### 4.1 Split (`SPLIT_CLIP`)

`split_clip_with_temp_ids` (`reducer/clips.rs:396-535`):

- Guard: split point must be strictly inside the source clip (`clips.rs:416-418`); the whole
  linked group is split at the same timeline point (`clips.rs:419-430`).
- Multi-clip groups get *new* left/right link groups (`clips.rs:431-433`).
- Trim boundaries map timeline delta through `clip_source_rate` (timeRemap% × playbackRate,
  min 0.0625) and mirror when reversed (`clips.rs:156-168, 459-489`).
- Keyframe bags partition at the clip-local delta; names become `(1)`/`(2)`; both pieces are
  appended to the source lane and selected (`clips.rs:514-533`).
- Transitions are planned before mutation and retargeted to entrance/exit pieces; an
  ambiguous plan rejects the whole command (`clips.rs:435-453`; `transition_retarget.rs:68-105`).

### 4.2 Trim edge (`TRIM_CLIP_EDGE`)

`compute_trim_edge` is a pure planner (`reducer/trim.rs:8-296`):

- Soft bounds = insertion in/out or hard bounds; full recovery = master source bounds
  (`trim.rs:23-26`; `clips.rs:115-135`).
- Rate/reverse-aware source↔display mapping, minimum 100 ms display (`trim.rs:33-99`).
- Linked companions follow the head/tail delta with their own rate/direction
  (`trim.rs:109-204`).
- Ripple shifts every downstream clip; if any downstream clip is on a locked track the whole
  ripple is declined atomically (`trim.rs:206-247`).
- Touching transitions are shrunk or removed (`trim.rs:249-295`).

### 4.3 Overwrite (`OVERWRITE_CLIP` / `RESOLVE_OVERWRITE`)

`overwrite_clip` (`timeline_ops.rs:148-418`) and `resolve_overwrite_clips`
(`timeline_ops.rs:446-695`) implement NLE overwrite: full cover deletes, head/tail overlap
trims, inside cover splits into head + new tail, linked companions with identical display
ranges are cut together, keyframe bags are partitioned and rebased, `keyframe_ids` is
re-projected, transitions of deleted clips cascade. Rejected edits (locked track, id reuse,
malformed keyframe track) are fail-closed and leave the project untouched
(`timeline_ops.rs:153-173`; test `timeline_ops_tests.rs:342-357`).

### 4.4 Roll / slip / slide

`roll_edit` (`timeline_ops.rs:699-744`), `slip_edit` (`747-766`), `slide_edit` (`769-830`).
They clamp against 100 ms minimum clips but do not consult source bounds in roll, and slide's
upper bound is `f64::MAX` when there is no next clip (`timeline_ops.rs:799-803`). They report
success to the reducer via `.is_ok()` even when the applied delta is exactly 0
(`reduce.rs:183-194`), which interacts with history (§5).

### 4.5 Ripple delete

A pure plan → apply pipeline (`ripple_delete/planner.rs:37-348, 393-651`):

- Scope resolution honours locked tracks, expands linked tracks when
  `preserveLinkedSync` (`ripple_delete/scope.rs:8-127`).
- Regions are frame-rounded to the sequence fps, sorted and merged
  (`ripple_delete/intervals.rs:46-95`).
- Clips are deleted, trimmed, split or moved; split pieces are re-linked; keyframe tracks are
  partitioned by source offset/duration; transitions planned; markers/playhead/selection
  updated (`planner.rs:81-348, 561-650`).
- Apply re-checks a baseline of clip versions and refuses stale plans (`planner.rs:360-391,
  407-421`).
- 15 dedicated tests (`ripple_delete/tests.rs`), including undo/redo and stale/invalid outcome
  distinction (`tests.rs:606-...`, `d11_...`).

### 4.6 Transitions

`apply_transition` (`reducer/transitions.rs:27-166`) validates visual clip types, same track,
duplicate placement, interval overlap, clamps duration to available handles, rejects
sub-0.5 ms results, adopts a caller-supplied id or mints a UUID, and stores handles/warning.
`clamp_transition_duration` and handle math are in `reducer/transitions.rs:168-226`.
`UPDATE_TRANSITION` shallow-merges JSON, re-deserializes a `Transition`, and re-clamps duration
(`reduce.rs:407-471`).

The registry itself (`transitions.rs:81-340`) provides alias resolution, disabled gate,
typed default params, structural-key filtering, softness band and uniform encoding.

---

## 5. Undo model

### 5.1 Representation (`history.rs`)

Five entry kinds (`history.rs:483-495`):

| Entry | Payload | Size profile |
|---|---|---|
| `Snapshot(String)` | whole serialized Project | O(project) |
| `ParamDiff` | clip id + effect id + before/after params | ~200 B |
| `Clips(ClipDelta)` | inserted/deleted clips, track index, keyframe bag, transitions, selection, root duration | O(touched) |
| `Patch(ClipPatch)` | changed clips/transitions + membership ops + selection + duration | O(touched) |
| `Split(SplitDelta)` | originals, pieces, transition before/after, selection, duration | O(touched) |

Bounds: `MAX_DEPTH = 120` entries on the past stack (`history.rs:45`; a documented divergence
from TS `MAX_HISTORY = 10`, `history.rs:3-9`) and `MAX_HISTORY_BYTES = 64 MiB` across past +
future (`history.rs:52, 651-681`). The newest entry is always retained even if oversized
(`history.rs:656-660, 864-875`).

### 5.2 What is captured

- Exact-inverse capture exists for only 7 command variants: `AddClip`, `DeleteClip`,
  `SplitClip`, `UpdateClip`, `TrimClip`, `MoveClip`, `TrimClipEdge`
  (`history.rs:936-1156`; comment at `927-935` explicitly says `RemoveTrack`, `MergeClips`,
  transition/effect commands keep the snapshot fallback).
- `UPDATE_EFFECT` gets a `ParamDiff` from the Store (`octavius-app/src/dispatch.rs:127-181`).
- Everything else undoable falls back to a whole-project `Snapshot`
  (`dispatch.rs:203-207`; `history.rs:572-577`).

### 5.3 Granularity

One entry per command by default. Batches collapse to one entry per gesture
(`dispatch.rs` batch comments 110-114, 211-242). Multi-channel mask writes are one command
`SET_KEYFRAME_TRACKS` by design (`commands.rs:483-488`).

### 5.4 Semantics and correctness properties

- Transactional undo/redo: an entry leaves its stack only after successful application;
  failed entries are quarantined so they cannot wedge the stack (`history.rs:693-754,
  756-810, 732-740`; tests `1924-2018`).
- Snapshot undo captures the current project as the redo entry before restore
  (`history.rs:700-707, 746-749`).
- Redo future is cleared on any new push (`history.rs:646-647`).
- Byte budget is enforced after pushes *and* transfers between stacks (`history.rs:651-681`).

### 5.5 Correctness risks

1. **Undo-depth collapse on large projects.** Most commands (effects apply/remove/toggle,
   keyframe edits, mask edits, transitions, track removal, merge/unmerge, ripple delete)
   store whole-project snapshots (`history.rs:927-935`). At 64 MiB, a 1 MB project holds
   ~64 snapshots, a 10 MB project ~6.
2. **No-op commands create undo entries.** `ROLL_CLIP`/`SLIP_CLIP`/`SLIDE_CLIP` return
   `Ok(0.0)` yet the reducer reports success (`timeline_ops.rs:727-729, 752-765, 806-808`;
   `reduce.rs:183-194`), so the snapshot path pushes an entry (`dispatch.rs:203-207`).
   `UNLINK_CLIPS` on unlinked ids, `SetScroll` with no fields, `SetLayout` with unknown keys
   and `UpdateTrack` with no changes likewise always return true (`reduce.rs:245-252,
  505-513, 612-615, 73-109`).
3. **Classification mismatch between dispatch paths.** `is_undoable` excludes only
   selection/playhead/export/transport/review/undo-redo (`helpers.rs:117-146`), so
   `SET_MARK_IN`, `SET_ZOOM`, `SET_TOOL`, `SET_LAYOUT`, `SET_CROP_*`, `SET_GUIDES` etc. push
   history on the `dispatch.rs` path, while `command_registry` classes them PersistentUi
   ("no timeline undo") and `dispatch_fenced.rs:254-258` skips history for that class.
4. **Split undo can be lost.** In `dispatch.rs:188-202`, if the reducer applies a split but
   `finish_clip_edit` later returns `None` (e.g. piece-count/track mismatch,
   `history.rs:1264-1284`), no entry is pushed and the revision is not bumped.
5. **Quarantine silently drops a history step** (by design D-06, but user-visible undo depth
   shrinks; `history.rs:732-740`).

---

## 6. Effects / transitions / registries inventory

### 6.1 Video effects (`effects_registry/`, lookup in `effects.rs`)

120 `VideoEffectDef` entries in `VIDEO_EFFECTS` (`effects_registry/mod.rs:35-156`), verified by
counting 120 `static DEF_` definitions. The module header says this is 120 of 122 source
entries: `posterize-time` and `echo` are excluded as temporal (`effects_registry/mod.rs:1-6`).
414 controls total, 254 marked `animatable: true`.

| Category | Count | Disabled (`disabled_category: true`) |
|---|---:|---:|
| adjust | 4 | 0 |
| blur-sharpen | 10 | 0 |
| channel | 1 | 0 |
| color-correction | 9 | 0 |
| distort | 9 | 0 |
| generate | 8 | 0 |
| image-control | 8 | 0 |
| keying | 5 | 0 |
| kinetic | 1 | 0 |
| lights | 9 | 0 |
| luminous | 9 | 0 |
| noise-grain | 1 | 0 |
| perspective | 3 | 0 |
| regal-essentials | 7 | 0 |
| stylize | 15 | 0 |
| transform | 13 | 0 |
| utility | 8 | 0 |
| **Total** | **120** | **17** |

All 17 disabled effects are FilmImpact entries (`effects_registry/film_impact.rs`, e.g.
`ocx-fx-alpha-regal:35`, `ocx-fx-velvet-blur:71`, `ocx-fx-tempest-shake:907`). Lookup/gates/
defaults/clamping APIs: `effects.rs:78-191`. The registry is data; pixel evaluation is in
`ner-evaluation`/`ner-renderer` (outside this scope) and was not verified here.

### 6.2 Transitions (`transitions_registry.rs`, API in `transitions.rs`)

70 definitions total: 67 in `VIDEO_TRANSITIONS` (`transitions_registry.rs:3189-3257`) + 3
adopted (`ADOPTED_VIDEO_TRANSITIONS` at `3466-3467`: Linear Wipe, Soft Wipe, Neon Wipe). 15 are
disabled (`disabled: true`), leaving 52 enabled (asserted `transitions.rs:560`).

| Category | Count |
|---|---:|
| dissolve | 6 |
| iris | 4 |
| slide | 5 |
| wipe | 13 |
| zoom | 1 |
| animation-looks | 8 |
| distortion-looks | 5 |
| essential-looks | 6 |
| immersive-video | 5 |
| ocx-page-peel | 2 |
| smart-looks | 3 |
| transformer-looks | 12 |
| **Total** | **70** |

Disabled kinds (15): `ocx-motion-camera`, `ocx-motion-tween`, `ocx-shape-flow`, `ocx-3d-roll`,
`ocx-3d-spin`, `ocx-film-roll`, `ocx-louver`, `ocx-mirror-impact`, `ocx-page-peel-impact`,
`ocx-panel-wipe`, `ocx-plateau-wipe`, `ocx-slice`, `ocx-split-impact`, `ocx-stretch-wipe`,
`ocx-wave-impact` (from `disabled: true` entries at `transitions_registry.rs:1119-1913`).

189 control entries across the definitions. Parameter support is real: typed defaults,
select-index encoding, toggle 0/1, colour channels 0..1, softness band
(`transitions.rs:139-305`). Keyframe support for transition params was not found in this
crate (no `KeyframeTrack` path for transitions); queued as an open question.

### 6.3 Audio effects (`audio_registry.rs`, API in `audio.rs`)

29 `AudioEffectDef` entries (`audio.rs:167`, inventory test `audio.rs:164-215`), 8 categories.
14 kinds are removed from the add menu, 5 hidden; the menu exposes 15 kinds
(`audio.rs:98-104, 275-294`). 6 rack presets (`audio.rs:245-262`). DSP is `ner-audio`, not
this crate. Statuses are strings (`production`, `analysis`, …) and drive
`is_audio_effect_live`/`chainable` (`audio.rs:53-66`).

### 6.4 Masks (`masks.rs`, `masks_matte.rs`, `mask_assets.rs`)

- Four mask types: oval, rectangle, custom (bezier-flattened, 32 segments/curve), matte
  (`masks.rs:18-21, 28, 65-89, 112-346`).
- Canonicalization to element-local fractions with expansion, feather, opacity, invert,
  combine mode, matte contract keys, shared-asset pointers
  (`masks.rs:112-346`; `masks_matte.rs:17-76`).
- Bag operations for MASK_ADD/UPDATE/REMOVE with duplicate-id and missing-id guards
  (`masks.rs:449-526`).
- Shared mask assets: a clip-scoped registry `details.maskAssets.assets[]`, bindings carrying
  materialized canonical copies + revision, create/update/delete(force)/duplicate/link/unlink
  (`mask_assets.rs:1-444`). Seven dedicated tests (`mask_assets.rs:446-609`).
- Legacy `cdlMasks` migrates into `effectMasks` (`masks.rs:372-418`).

### 6.5 Text / captions / fonts

- Text: default details, text-clip creation choosing the text track with the greatest end and
  placing the clip after it, nested `effects` merge, animation gallery patches, font detail
  writes, caption clip factory (`text.rs:24-278`). 12 gallery animations and 61 legacy preset
  names (`text_animations_registry.rs:10-24`; test `text.rs:394-400`).
- Caption templates: 31 templates, 8 categories, 12 animation entries, 12 word-behaviour
  modes, 31 legacy id aliases (`caption_templates_registry.rs:10-87`;
  `caption_templates.rs:27-62, 88-199`). `template_details_patch` is a field-by-field port
  (`caption_templates.rs:88-199`).
- Fonts: 991 rows, 187 families (991 faces), 124 definitions, 15 categories, default
  `Roboto-Bold` (`fonts_registry/{rows,families,definitions}/mod.rs`;
  `fonts_registry/default_and_categories.rs:5-77`). Weight/style inference is name-based
  (`fonts.rs:103-142`); `canonical_family_name` is `#[allow(dead_code)]` (`fonts.rs:151`).

### 6.6 Lumetri

7 modules, 10 input LUTs, 11 creative looks, 5 colour spaces, 39 clamp bounds
(`lumetri_registry.rs:8-28`). Path translation, deep get/set, flatten, clamp, module reset,
rgba curve helpers and generated numeric/bool controls (`lumetri.rs:42-356`). Renderer is
`ner-renderer::lumetri` (outside scope).

---

## 7. Time-base evidence

- Exact rational clock: `Tick` at 254,016,000,000/s (`time.rs:10-12`), frame boundaries via
  ceiling `tick_of` paired with floor `frame_at` (`time.rs:216-242`); 11 tests including
  broadcast-rate round trips and 2-hour drift (`time.rs:349-512`).
- Wire uncertainty is explicit: ambiguous timestamps return a candidate range instead of a
  frame (`wire_time.rs:1-88`; tests `96-146`).
- Rational source mapping with speed/reverse and VFR PTS tables
  (`time_convert.rs:145-348`); golden matrix for 8 broadcast rates (`time_convert.rs:479-494`).
- Sequence rate authority prefers persisted rational `timebase`, derives from legacy float,
  refuses ambiguous rates (`model.rs:329-358`; `timebase.rs:60-84`;
  `time_context.rs:15-24`).
- Two fps preset tables exist: `FrameRate::from_f64` (`time.rs:140-159`) and
  `derive_timebase_from_fps` (`timebase.rs:61-84`), with slightly different preset sets
  (the latter adds 25.5 and 23.98). Duplicated authority.

---

## 8. Defects, stubs, dead code, inconsistencies

Each item: evidence, classification.

1. **`SPLIT_CLIP.temporaryIds` is validated and then ignored.** Payload declared
   `commands.rs:169-175`; validation `reducer/clips.rs:402-411`; the pieces actually get fresh
   UUIDs (`clips.rs:438-441`, inserted `512-513`). A caller that pre-planned ids cannot address
   the pieces. → *broken-inconsistent*.
2. **Three different speed models for display→source.** Overwrite uses `details.speed`
   (`timeline_ops.rs:29-39`); split/trim use `timeRemap% × playbackRate`
   (`reducer/clips.rs:156-168`); time_convert uses explicit `speed`/`reverse`
   (`time_convert.rs:442-461`); the evaluation crate has its own `resolve_source_time`
   (referenced at `reducer/clips.rs:152-155`). → *duplicated / broken-inconsistent* (no single
   authority).
3. **No-op commands report success.** `roll_edit`/`slide_edit`/`slip_edit` return `Ok` with a
   zero applied delta (`timeline_ops.rs:727-729, 752-765, 806-808`), and the reducer maps that
   to `true` (`reduce.rs:183-194`), creating undo entries. `UNLINK_CLIPS`/`SET_SCROLL`/
   `SET_LAYOUT`/`UPDATE_TRACK` always report true (`reduce.rs:245-252, 505-513, 612-615,
   73-109`). → *broken-inconsistent* (history pollution).
4. **Undo classification disagrees between registry and `is_undoable`.** PersistentUi means
   "no timeline undo" (`command_registry.rs:23-24`), but `is_undoable` lets `SET_ZOOM`,
   `SET_MARK_IN/OUT`, `SET_TOOL`, `SET_LAYOUT`, `SET_CROP_*`, `SET_GUIDES` into history
   (`helpers.rs:117-146`), and the two dispatch paths use different rules
   (`dispatch.rs:119` vs `dispatch_fenced.rs:254-258`). → *broken-inconsistent*.
5. **Trim removes transitions below 100 ms, though the transition minimum is 0.5 ms.**
   `reducer/trim.rs:287` uses `MIN_CLIP_MS` (`reducer/clips.rs:109` = 100.0) while
   `MIN_TRANSITION_DURATION_MS` is 0.5 (`reducer/transitions.rs:19`). → *broken-inconsistent*.
6. **`transition_interval_ms` ignores its `incoming` argument.** `let _ = incoming;`
   (`model.rs:460`). → *partial / code smell* (may be TS parity, not proven).
7. **Reducer accepts unknown transition kinds.** `apply_transition` never consults
   `transition_by_kind` (`reducer/transitions.rs:27-166`), while the registry exists for
   validation (`transitions.rs:81-113`). → *broken-inconsistent* (validation only at UI/tool
   layer).
8. **Default easing disagreement.** `apply_transition` defaults to `EaseInOut`
   (`reducer/transitions.rs:155`); `TransitionEasing::default()` is `Linear`
   (`model.rs:422-435`). → *broken-inconsistent*.
9. **`REMOVE_TRACK` leaves stale selection ids.** `reduce.rs:51-71` removes clips and
   cascades keyframes/transitions but never prunes `ui.selection` (compare
   `remove_clip_everywhere`, `clips.rs:293-317`). → *broken-inconsistent* (selectors tolerate
   missing ids, but the selection is invalid).
10. **`ADD_CLIP` with a duplicate id overwrites and double-appends.** `reduce.rs:130-149`
    inserts the clip and pushes the id again into `track.clip_ids`; history deliberately
    declines a delta and falls back to a snapshot (`history.rs:943-950`). → *broken-inconsistent*.
11. **`SET_LAYOUT` cannot clear nullable layout fields.** `apply_layout_patch` only acts on
    string/bool values (`helpers.rs:221-260`); TS `??` semantics for `null` are claimed in
    `commands.rs:1162-1165` but not implemented for `activeMenuItem`/`floatingControl`.
    Also uses raw-pointer field aliasing + `unsafe` (`helpers.rs:226-242`). → *partial*.
12. **`UPDATE_TRACK.pairedTrackId` cannot clear a pairing** (`Option<String>` = absent means
    no change; `commands.rs:111-128`; `reduce.rs:99-101`). → *partial*.
13. **Legacy fields remain in the model:** `Project.keyframes` (`model.rs:1191`) is only
    cleared on ClearAll (`reduce.rs:201-206`); `Project.markers` (`model.rs:1193`) is
    described by VCS as a dead/legacy map the reducer clears (`octavius-vcs/src/adapter/
    markers.rs:14`); `Clip.keyframe_ids` is a legacy projection
    (`timeline_ops.rs:120-138`); `ClipType::Transition` is a legacy clip-level transition
    representation that no command creates but consumers must skip
    (`selectors.rs:166`, `octavius-playback/src/scene/projection.rs:155`). → *legacy*.
14. **Duplicated logic:** transition clamp/handle math in `reducer/transitions.rs:168-226`
    vs `ripple_delete/transitions.rs:115-190`; `MIN_CLIP_MS` in `reducer/clips.rs:109` and
    `ripple_delete/types.rs:5`; `get_linked_clip_ids` in `reducer/clips.rs:194-207` and
    `ripple_delete/scope.rs:145-160`; two fps preset tables (§7). → *duplicated*.
15. **Ripple summary `empty_range` ignores moves.**
    `ripple_delete/planner.rs:203` recomputes it from deletes/updates/creates only, while
    moves exist (`planner.rs:85, 109`), so a move-only plan reports `empty_range: true` in
    `summary` (`planner.rs:318-326`). → *broken-inconsistent* (reporting only).
16. **`apply_ripple_delete_plan` returns `Some(state.clone())` for invalid or stale plans**
    (`planner.rs:407-421`), which is indistinguishable from an applied no-op for callers
    that don't use `apply_ripple_delete_outcome` (`planner.rs:350-391`). → *broken-inconsistent*.
17. **Ripple transition planner ignores newly created split clips.** `let _ = new_clips_map;`
    (`ripple_delete/transitions.rs:17`), so transitions bound to split-produced ids are not
    considered; split originals in `deleted_clip_ids` have their transitions removed
    (`ripple_delete/transitions.rs:63-72`). → *partial*.
18. **Audio menu doc/test disagreement.** The doc says "TS ships exactly 10 menu kinds"
    (`audio.rs:95-104`) but the test asserts 15 kinds (`audio.rs:275-294`) and the data has 29
    − 14 removed = 15. → *broken-inconsistent* (stale comment).
19. **Volume clamp doc mismatch.** `volume_percent_to_linear` says values >200 clamp
    (`audio.rs:124-125`) but the code only floors at 0 (`audio.rs:126-128`); 250 → 2.5.
    → *broken-inconsistent*.
20. **Recovery debounce is not trailing.** `mark_dirty` sets `dirty_since` only once
    (`recovery.rs:207-212`), and `should_snapshot` compares `last_snapshot_at` to the
    debounce rather than the last change (`recovery.rs:216-232`), contradicting the module
    doc "trailing debounce" (`recovery.rs:4-5`). → *broken-inconsistent*.
21. **Keyframe ULP equality and legacy decoding are unused.**
    `same_key_time` (`keyframes.rs:48-50`) and `decode_legacy_interpolation`
    (`keyframes.rs:54-69`) have zero callers in the workspace; `add_keyframe` uses exact
    `f64` equality instead (`keyframes.rs:385`). → *implemented-unused*.
22. **Core keyframe sampler is test-only in practice.** `sample_number`
    (`keyframes.rs:531-549`) and `source_time_at_frame` (`keyframes.rs:551-566`) are called
    only from their own tests; production evaluation uses
    `rust/export/crates/evaluation/src/keyframe_eval.rs:324-418`. → *implemented-unused /
    duplicated*.
23. **`integrate_up_to` discards `default_value`** (`keyframes.rs:568-596`, `let _ =` at 594).
    → *code smell* (behaviour not proven wrong).
24. **Possible duplicate JSON keys in normalized legacy probes.**
    `normalize_legacy_media_probe` copies every original key into `extra`
    (`octavius-format/lib.rs:394-397`) while the same keys are also typed fields serialized
    at `lib.rs:399-413`; `#[serde(flatten)] extra` (`model.rs:1038`) can emit a key twice.
    Round-trip test passes because JSON parsers keep the last duplicate
    (`lib.rs:513-546`). → *unverified* (needs an actual serialization check).
25. **Two schema versions:** `Project.version = 2` (`model.rs:1301`) vs
    `CURRENT_SCHEMA_VERSION = 1` (`octavius-format/lib.rs:31`). → *unverified* whether
    intentional (different concepts).
26. **`History::push_cmd` has no production caller** (only tests: `history.rs:1465-1474`,
    `timeline_ops_tests.rs:250`). → *implemented-unused*.
27. **`clone_clip_into_lane` can create duplicate track `order` values** (`±1` without
    renumbering; `reducer/clips.rs:342-359`), and ordering then depends on sequence order
    (`selectors.rs:43-47`). → *partial*.
28. **`fixtures` ships in the production crate.** `pub mod fixtures;` (`lib.rs:16`), used by
    VCS CLI/bench (`octavius-vcs/src/bin/vcs_cli.rs:57`, `scale_bench.rs:44`) as well as tests.
    → *implemented-and-reachable* (intentional but production surface).
29. **Generated transition registry can no longer be regenerated by its named script**:
    header says the extractor "predates the video-transitions directory split and no longer
    runs" (`transitions_registry.rs:9-11`). → *unverified maintenance risk*.
30. **`Clip.display`/`trim` ordering is not validated** anywhere in the model or reducer
    (`model.rs:136-137`; `update_clip` `reducer/clips.rs:236-251`; `TRIM_CLIP`
    `reduce.rs:281-294`). Inverted ranges are accepted; `duration_ms` only floors at 0
    (`model.rs:195-197`). → *partial*.

---

## 9. Test evidence

Static count of `#[test]` attributes: **341 in `octavius-core/src`**, **24 in
`octavius-format/src`**. No ignored tests, no `todo!()`/`unimplemented!()` in either crate
(verified by grep). Tests were not executed in this session.

| File | Tests | File | Tests |
|---|---:|---|---:|
| `history.rs` | 26 | `trim_tests.rs` | 21 |
| `masks.rs` | 21 | `timeline_ops_tests.rs` | 18 |
| `model.rs` | 16 | `ripple_delete/tests.rs` | 15 |
| `keyframes.rs` | 14 | `transitions.rs` | 13 |
| `edit_ops_tests.rs` | 13 | `state_tests.rs` | 12 |
| `time.rs` | 11 | `selectors.rs` | 11 |
| `settings_tests.rs` | 11 | `keyframe_mask_tests.rs` | 11 |
| `transition_retarget_tests.rs` | 10 | `lumetri.rs` | 8 |
| `commands.rs` | 8 | `transition_tests.rs` | 7 |
| `keyframe_batch_tests.rs` | 7 | `masks_matte.rs` | 7 |
| `mask_assets.rs` | 7 | `wire_time.rs` | 6 |
| `text.rs` | 6 | `fonts.rs` | 6 |
| `effects.rs` | 6 | `audio.rs` | 6 |
| `time_convert.rs` | 5 | `scopes.rs` | 5 |
| `source_edit.rs` | 4 | `keyframe_cascade_tests.rs` | 4 |
| `reducer/locks.rs` | 4 | `caption_templates.rs` | 4 |
| `settings_validation.rs` | 3 | `reducer/transition_retarget.rs` | 3 |
| `temporal.rs` | 2 | `silence_types.rs` | 2 |
| `matte_revision_tests.rs` | 2 | `reducer/reduce.rs` | 2 |
| `curves.rs` | 2 | `command_registry.rs` | 2 |
| `octavius-format/lib.rs` | 19 | `octavius-format/recovery.rs` | 3 |
| `octavius-format/atomic.rs` | 2 | | |

Notable coverage: split/merge/unmerge transition retargeting
(`reducer/tests/transition_retarget_tests.rs`), rate/reverse trim and split
(`trim_tests.rs` f01_*), keyframe partition on overwrite (`timeline_ops_tests.rs:147-451`),
D-001 time-domain policy (`timeline_ops_tests.rs:454-581`), undo/redo byte-exactness and
failure quarantine (`history.rs:1478-2124`), command wire shapes (`commands.rs:1719-1982`),
and format load-repair policy (`octavius-format/lib.rs:704-916`).

---

## 10. Open questions

1. Which dispatch path is authoritative in production: `Store::dispatch` with
   `is_undoable`, or `dispatch_fenced` with `OperationClass`? They disagree on marks, zoom,
   tool, layout, crop and guides entering undo history.
2. Is `SPLIT_CLIP.temporaryIds` supposed to become the created piece ids (TS parity), or is
   it only a preflight collision check?
3. Is the 100 ms threshold for dropping transitions during trim intentional, or should it be
   `MIN_TRANSITION_DURATION_MS` (0.5 ms)?
4. Are `Project.keyframes`, `Project.markers`, `Project.assets`, `Clip.keyframe_ids` and
   `ClipType::Transition` kept only for TS/file compatibility? VCS treats markers as dead
   (`octavius-vcs/src/adapter/markers.rs:14`).
5. Should `Project.version = 2` and format `CURRENT_SCHEMA_VERSION = 1` be the same number?
6. Does the normalized legacy media probe actually emit duplicate JSON keys, and is that
   accepted by the TS consumer? (Unverified here; would need a quick serialization check.)
7. Are transition parameters keyframable anywhere outside this crate? No keyframe path for
   `Transition.params` exists here.
8. Is `sample_number` / `source_time_at_frame` in `octavius-core` intended as a public API, or
   should it be removed in favour of the evaluation crate's implementation?
9. Why do the audio menu docs say 10 kinds while the test and data say 15?
10. Are the four TestOnly edit commands (`OVERWRITE_CLIP`, `ROLL_CLIP`, `SLIP_CLIP`,
    `SLIDE_CLIP`) meant to be wired to a UI producer, or are they intentionally internal?
