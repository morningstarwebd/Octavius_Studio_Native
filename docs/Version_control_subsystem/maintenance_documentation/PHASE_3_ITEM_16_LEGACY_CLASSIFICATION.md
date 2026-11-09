# Octavius Studio VCS — Phase 3, Item 16: Legacy / Reserved Collections & Fields — Classification Ledger

**Date:** 2026-11-09 · Derived by reading `octavius-core/src/model.rs` (native `Project`/`UiState`/`Sequence`/`Track`/`Clip`/`GlobalGradingState`), `canonical.rs` (transient strip), and every adapter schema + `merge/`. Every serialized field is accounted for below. No field is invented; no field discarded. HEAD `189f806e`; uncommitted.

## Legend
1 = Canonically owned/supported (adapter or merge arm, deterministic) · 2 = Legacy intentionally preserved (verbatim or fail-closed, no migration) · 3 = Reserved for future use · 4 = Derived projection (reconstructed, never merged) · 5 = External-resource reference · 6 = Unknown/unsupported (fail closed)

## A. Project root (serialized, post-strip)

| Field | Class | Owner / merge behavior |
|---|---|---|
| `id` | 4 (identity, ours) | ProjectAdapter holds identity; merge keeps ours (unchanged immutable project identity) |
| `name` | 1 | ProjectAdapter scope; engine `merge_scalar` |
| `version` | 1 (special) | monotonic file/schema counter (Rust & TS both persist). Merged as **max(ours, theirs)** — documented explicit decision; cannot regress; never user content |
| `root_sequence_id` | 1 | ProjectAdapter scope; engine `merge_scalar` |
| `sequences` | 1 | SequenceAdapter + presence merge; all SEQUENCE scalars incl. `canvas`/`background`/`timebase` merged fail-closed as of Item 16 |
| `tracks` | 1 | TrackAdapter + presence merge; all TRACK scalars incl. `hidden`/`paired_track_id`/`track_type`/`group` merged fail-closed as of Item 16 |
| `clips` | 1 | ClipAdapter + presence merge; ALL remaining persistent CLIP scalars (`clip_type`, `keyframe_ids`, `metadata`, `is_merged`, `merged_clip_data`, `source_fps`, `source_duration`, `insertion_in`, `insertion_out`) now merged fail-closed as of Item 16 |
| `assets` | 2 | Legacy reserved map (`HashMap<String, Value>`). Never read by any native code or TS reducer ("markers-like" superseded collection). Merged **fail-closed whole-value** (`merge_opaque_field`): divergence => typed conflict, publication blocked, nothing discarded |
| `effects` | 1 | EffectAdapter + `merge/effects` |
| `transitions` | 1 | TransitionAdapter |
| `captions` | 1 | CaptionAdapter |
| `keyframes` | 2 | Legacy map; KeyframeAdapter decision (Item 5) — preserved **verbatim**, never migrated; whole-value fail-closed merge; gate untouched |
| `markers` | 2 | Dead legacy map (reducer clears on marker-clear, never writes, nothing reads). Fail-closed merge; un-owned; Item 16 preserves, does not migrate |
| `ui` | 3 (transient exception) | `markIn`/`markOut` persist as editing state and are engine-merged fail-closed. **All other UiState fields are non-editing transient UI** (playhead/zoom/scroll/selection/export progress/drawers/modals/crops/project_id…); most are zeroed by `strip_transient_ui_state` from canonical identity. Persisted bytes ride `merged = ours.clone()` (ours-wins). Documented: these never represent user text or editing content; merging them is meaningless across branches |
| `show_upload_modal` | 3 | Transient modal-open flag (serialized in both editors). Ours-wins, documented. NOT stripped from canonical identity (historically persisted); changing the strip set would alter snapshot identity — deliberately NOT changed (git/canonical-history safety) |
| `view_timeline` | 3 | Timeline visibility toggle (persistent UI preference). Ours-wins, documented (same rationale) |
| `uploads` | 1 | LibraryAdapter (Item 15) |
| `folders` | 1 | LibraryAdapter (Item 15) |
| `media_assets` | 1 | MediaAdapter (Item 12) |
| `fonts` | 1 | FontAdapter (Item 14) |
| `keyframes_by_clip` | 1 | KeyframeAdapter (Option 1 — composite-identity whole-track presence merge) |
| `background` | 1 | Opaqu backdrop `Background { type, value }` merged **fail-closed whole-value** (`merge_opaque_field`); not owned by a dedicated adapter; supported by fail-closed merge, documented |
| `timeline_markers` | 1 | MarkerAdapter (Item 13) |
| `global_grading` | 1 | ColorGradingAdapter (Item 11) |

## B. Sequence (`Sequence`)

| Field | Class | Owner / merge |
|---|---|---|
| `id` | 4 | identity ours |
| `name` | 1 | SequenceAdapter; `sequence.name` |
| `duration` | 1 | SequenceAdapter; `sequence.duration` |
| `fps` | 1 | SequenceAdapter; `sequence.fps` |
| `canvas` | 1 (as of 16) | engine merge fail-closed; not owned by an adapter (sequence adapter scope governs only `name/duration/fps/track_ids` paths) — engine scalar with typed conflict `sequence.canvas` |
| `track_ids` | 1 | engine ordered merge (`merge_sequence`); projection consistency reconstructed |
| `background` | 1 (as of 16) | engine merge fail-closed (`sequence.background`) |
| `timebase` | 1 (as of 16) | engine merge fail-closed (`sequence.timebase`); rational `SequenceTimebase{num,den}`; `fps` stays the display-rate scalar (unchanged merge arm) |

## C. Track (`Track`)

| Field | Class | Owner |
|---|---|---|
| `id` | 4 | identity ours |
| `track_type` | 1 (as of 16) | engine merge fail-closed (`track.track_type`) |
| `group` | 1 (as of 16) | engine merge fail-closed (`track.group`) |
| `name` / `order` / `locked` / `muted` | 1 | TrackAdapter |
| `hidden` | 1 (as of 16) | engine merge fail-closed (`track.hidden`) |
| `clip_ids` | 1 | engine ordered merge; authoritative for clip↔track membership (derived projection reconstructed on `Clip.track_id`) |
| `paired_track_id` | 1 (as of 16) | engine merge fail-closed (`track.paired_track_id`) |

## D. Clip (`Clip`) — complete

| Field | Class | Owner |
|---|---|---|
| `id` | 4 | identity ours |
| `type` | 1 (as of 16) | engine merge fail-closed (`clip.clip_type`); was silently ours |
| `track_id` | 4 | derived projection — reconstructed explicitly from authoritative `Track.clip_ids` (§7.5); never independently merged |
| `asset_id` | 1 | ClipAdapter scalar |
| `name` | 1 | ClipAdapter scope |
| `display` (from/to) | 1 | ClipAdapter scope; `display.from`/`display.to` |
| `trim` | 1 | ClipAdapter scope |
| `transform` | 1 | ClipTransformAdapter (10 fields) |
| `details` | 1 | per-key presence merge (`json_object::merge_details_json`); all detail keys merged (TextAdapter owns 3 keys; Audio keys; mask/caption/etc. ride presence) |
| `applied_effects` | 1 | EffectAdapter (identity-keyed ordered stack merge) |
| `effect_ids` | 4 | derived projection — rebuilt from `applied_effects`; never merged |
| `keyframe_ids` | 1 (as of 16) | engine merge fail-closed (`clip.keyframe_ids`) |
| `metadata` | 3 (reserved) | presence opaque serde_json presence merge as of Item 16: `clip.metadata` scalar merge — conflict blocks publication (previously silently ours) |
| `link_group_id` | 1 | ClipTransformAdapter overlay |
| `is_rotoscope_subject` / `rotoscope_*` (4) | 1 | ClipTransform/MaskAdapters; engine-merged fail-closed pre-16 |
| `label` | 1 | engine merge (transform overlay) |
| `is_merged` | 1 (as of 16) | engine merge fail-closed (`clip.is_merged`) |
| `merged_clip_data` | 3 (reserved) | engine merge fail-closed (`clip.merged_clip_data`) — nested `Vec<Clip>`; divergence blocks publication; no merge recursion performed (safe) |
| `source_fps` / `source_duration` | 3 (reserved) | engine merge fail-closed |
| `insertion_in` / `insertion_out` | 3 (reserved) | engine merge fail-closed |

## E. Other persistent nested records

| Item | Class | Owner |
|---|---|---|
| `GlobalGradingState{enabled, params}` | 1 | ColorGradingAdapter |
| `Background` (sequence & project) | 1 (fail-closed opaque) | project: `merge_opaque_field`; sequence: scalar as of Item 16 (sequence arm); no adapter owns the path — fail-closed is the documented behavior |
| `SequenceTimebase{num,den}` | 1 (as of 16) | Sequence nested field, engine scalar merge |
| `CanvasSize` | 1 (as of 16) | Sequence nested field, engine scalar merge |
| `UiState` mark_in/out | 1 | engine scalar merge |
| `Transition` | 1 | TransitionAdapter |
| `KeyframeTrack`s (`keyframes_by_clip`) | 1 | KeyframeAdapter composite tracks |
| `MediaProbeResult`/`PersistStatus`/`DecodeStrategy` (opaque JSON inside upload/media records) | 1 (opaque presence merge) | LibraryAdapter/MediaAdapter; never parsed |
| Render dependency manifest inputs (Phase 4.3) | 5 | nothing owned yet — all dependency material is identified by the owning adapters (Media/Font/Library/Effect/Transition/Mask); manifest is descriptive, not an owner |

## F. The behaviors changed in Item 16

1. Nine persistent CLIP scalars previously silently ours → typed fail-closed conflicts: `clip_type`, `keyframe_ids`, `metadata`, `is_merged`, `merged_clip_data`, `source_fps`, `source_duration`, `insertion_in`, `insertion_out`, plus `track.hidden`, `track.paired_track_id`, `track.track_type`, `track.group`, `sequence.canvas`, `sequence.background`, `sequence.timebase`.
2. Root `version` merged as max() — monotonic file/schema counter, documented.
3. Resolution arms for the new fail-closed paths intentionally NOT added — publication is refused. Track/clip-typed conflicts at these paths return `UnsupportedResolutionScope` rather than the Phase-2 whole-entity fallback arms, which would overwrite merge-derived state elsewhere on the same entity (track/clip arms are unchanged for pre-existing Phase-2 paths). `sequence.canvas|background|timebase` already fail closed (no arm).
4. Before Item 16, a three-way merge could silently take `ours` for ANY of those fields — a live silent-edit-loss class. That class is now closed at the merge engine level (no adapter wiring required; these fields are engine-scope scalars, consistent with captions/grading precedent).

## G. Deliberately NOT done / decisions preserved

- `assets` / `markers` are not migrated or pruned (Item 16 preserves; a migration is a separate authorized design).
- `keyframes` (legacy) not migrated (Item 5 Option 1 stands).
- `show_upload_modal` / `view_timeline` not stripped from canonical identity — snapshot history integrity takes precedence (would change hashes of existing snapshots).
- UI transient fields not given typed merges (they are not user content; canonical identity already neutralizes them).
- No adapter ownership added: engine-scope scalars (sequence/track/clip remaining) do not justify a 17th adapter; project enforces "one owner" at the path level and engine files are the canonical owner of these paths — same pattern as `project.name`, `sequence.duration`, `clip.asset_id`. Pre-existing adapter-schema descriptors (`sequence.timebase.num/.den` FullySupported in SequenceAdapter since schema 2; `clip.keyframe_ids` FullySupported in CLIP_SCHEMA since schema 1) describe the same values, not a second owner; Item 16's merge arms are the enforcement and routed on the same paths.
- `project.version` max() is a merge-policy decision documented here; it does not create a new adapter owner.
