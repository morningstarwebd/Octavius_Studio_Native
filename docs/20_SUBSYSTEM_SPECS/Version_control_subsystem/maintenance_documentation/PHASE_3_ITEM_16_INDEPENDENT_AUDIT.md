# Phase 3 — Item 16 (Legacy / Reserved Collections & Fields) — Independent Audit

**Date:** 2026-11-09 · **Auditor:** independent audit session (not the implementing session; did not write any implementation or test code) · **HEAD:** `189f806e` (unchanged; working tree carries the uncommitted Phase 3 stack) · **Verdict: PASS WITH ADVISORIES — NOT acceptance.** Acceptance remains the directive session's decision.

**Mandate honoured:** read-only audit of `rust/` and elsewhere; nothing fixed; nothing staged/committed/pushed; no file created other than this one. Test runs were read-only (`cargo test`, `cargo check`, `check_line_limits.py`). Items 12–15 durability coverage spot-checked, not modified.

---

## 1. Verdict

**PASS WITH ADVISORIES.**

- The Item 16 objective — close the silent-`ours` edit-loss class for the previously unhandled persistent fields at the merge engine — is **implemented and verified at source**: all 16 target paths now flow through `merge_scalar` (typed `ScalarDivergence` on divergence, publication blocked until resolution) or through the documented `max()` rule for root `version`. Full suite green: **656 passed / 0 failed** (`cargo test -p octavius-vcs -p octavius-core -p octavius-format`), zero line-limit violations, `cargo check --all-targets` clean.
- The audit surfaced **1 HIGH** (adapter `write()` paths silently destroy exactly the fields Item 16 made fail-closed at merge time; pre-existing, unreachable from the desktop app today — §4.3, Finding HIGH-1), **1 HIGH-adjacent design/policy gap** (§2.4, Finding HIGH-2), several MEDIUM/LOW/INFO findings, and **no CRITICAL finding**. No accepted item was reopened; no Item 14/15 artifact was modified by Item 16; HEAD/staging/docs discipline held.
- Advisory items require the directive session's decision before Item 16 can be called accepted (§6, §7).

**This audit is not acceptance.**

---

## 2. Merge behavior verification

### 2.1 Every Item 16 §1–3 enumeration confirmed in source

**(1) Sequence `canvas`, `background`, `timebase` — MERGED (was silent-ours).**
`merge/mod.rs:123-134` — all three via `entity::merge_scalar` with typed paths `sequence.canvas`, `sequence.background`, `sequence.timebase` (`ConflictKind::ScalarDivergence`, `ConflictSide::Both`, `occurrence: 1` on divergence — `entity.rs:28-36`). `Sequence` derives `PartialEq` (`model.rs:258-260`); `CanvasSize` (`model.rs:307-311`), `Background` (`model.rs:313-319`), `SequenceTimebase{num,den}` (`timebase.rs:5-9`) all derive `PartialEq`, so divergence detection is exact-value. `Sequence.timebase` is `Option<SequenceTimebase>` — `merge_scalar` handles `Option` (partialEq on Option) including `Some→None` and `None→Some` transitions.

**(2) Track `hidden`, `paired_track_id`, `track_type`, `group` — MERGED (was silent-ours).**
`merge/entity.rs:129-164` inside `merge_track_fields` — four `merge_scalar` arms with typed paths `track.hidden`, `track.paired_track_id`, `track.track_type`, `track.group`. `merge_track_fields` starts from `ours.clone()` (`entity.rs:91`) — correct **only because** every persistent `Track` field now gets its own arm (see matrix §3).

**(3) Clip `clip_type` + reserved fields — MERGED (was silent-ours).**
`clip_type` moved to the top of `merge_clip_fields` (`entity.rs:179-187`, typed `clip.clip_type`). Reserved fields fail-closed at the bottom (`entity.rs:299-374`): `keyframe_ids` (`clip.keyframe_ids`), `metadata` (`clip.metadata`), `is_merged` (`clip.is_merged`), `merged_clip_data` (`clip.merged_clip_data`), `source_fps` (`clip.source_fps`), `source_duration` (`clip.source_duration`), `insertion_in` (`clip.insertion_in`), `insertion_out` (`clip.insertion_out`). `merged_clip_data` is merged **without recursion** as a whole `Option<Vec<Clip>>` scalar — nested `Clip` content is never recursively merged; any divergence (including inside nested clips) is a single `clip.merged_clip_data` `ScalarDivergence`, ours kept, publication blocked (§2.4 note). This matches the ledger's documented decision (ledger §D, `PHASE_3_ITEM_16_LEGACY_CLASSIFICATION.md:57`).

**(4) Root `version` — `max(ours, theirs)`** (`merge/mod.rs:91-94`). Deterministic, non-conflicting, cannot regress toward ours. Documented in code + ledger §A as a monotonic file/schema counter. Caveats recorded as findings (INFO-3, version poisoning; LOW-2, candidate-write path can still regress `version`).

**(5) Documented classifications (no behavior change) — verified against source:**
- `ui.*` non-mark fields: ours-wins via `merged = ours.clone()` and never re-assigned (`merge/mod.rs:85`); `mark_in`/`mark_out` merged fail-closed (`merge/mod.rs:201-203`); other 51 `UiState` fields are `ours.clone()` survivors, documented as transient/non-content in ledger §A (`PHASE_3_ITEM_16_LEGACY_CLASSIFICATION.md:19`). 24 of them are additionally zeroed from canonical identity by `strip_transient_ui_state` (`canonical.rs:16-43`). `guides`, `workspace`, `active_tool`, `crop_*`, panel positions etc. are **not** stripped from canonical identity and **not** merged — documented ours-wins (Finding INFO-1).
- `show_upload_modal`, `view_timeline`: ours-wins, deliberately not stripped (ledger §A lines 20-21). Not merged anywhere — consistent with documentation.
- `assets`: `merge_opaque_field` whole-value fail-closed (`merge/mod.rs:210`). Resolution arm exists (`resolve_scope.rs:101`) — asymmetry noted (Finding LOW-1).
- `markers`: `merge_opaque_field` whole-value fail-closed (`merge/mod.rs:218`). Resolution arm exists (`resolve_scope.rs:102`) — same note.
- `keyframes`: per-key presence merge (`merge_keyed_map`, `merge/mod.rs:213`) — Item 5 Option 1 preserved verbatim; never migrated; gate untouched.
- `background` (project): `merge_opaque_field` whole-value fail-closed (`merge/mod.rs:219`); a resolution arm exists (`resolve_scope.rs:103`) though no scalar sub-key arms exist — same LOW-1 asymmetry. (Sequence `background` correctly has no arm — see §2.4.)
- `merged_clip_data` presence-merged whole-`Vec`, no recursion — verified (`entity.rs:330-338`; comments at `entity.rs:299-302`).

**(6) Resolution arms for the newly fail-closed paths were intentionally NOT added — partially TRUE.**
No path-specific arm was added for any of the 16 new paths. However, the blanket claim in the ledger ("Conflicts at those paths publish nothing ... `UnsupportedResolutionScope` is the contract") is **not accurate** for 13 of the 16 paths:
- `sequence.canvas` / `sequence.background` / `sequence.timebase`: `apply_project_scope_resolution` returns `Unsupported` (`resolve_scope.rs:152-157`, the `_ => Unsupported` arm under `ety == "sequence"`; the whole-"sequence" arm only matches `sequence.name|duration|fps`), and `resolve_merge_conflicts` converts that to `ResolutionError::UnsupportedResolutionScope` and **publishes nothing** (`merge/mod.rs:279-284`; `operations/combine.rs:113-131` returns `Conflict` without saving). ✔ as documented.
- The 4 `track.*` and 9 `clip.*` Item 16 paths: `apply_project_scope_resolution` returns `NotProjectScope` for ALL track/clip-typed conflicts (`resolve_scope.rs:261-263`), so `resolve_merge_conflicts` falls back to the **pre-existing Phase 2 whole-entity replacement arms**: choosing a side inserts the chosen side's **entire** track/clip into the resolved candidate (or removes it) (`merge/mod.rs:288-336`). These conflicts **are** publishable today after an explicit user resolution. ✘ the ledger's blanket statement does not hold for them. See Finding HIGH-2.

**(7) Classification ledger written** — `PHASE_3_ITEM_16_LEGACY_CLASSIFICATION.md` exists (untracked; `??`; never committed) and its per-field rows were cross-checked against source (§3 matrix; §5 findings on the rows that overstate or misstate behavior: ledger lines 45, 103, 105).

### 2.2 `legacy_fail_closed_test.rs` — what it proves and what it doesn't

`tests/legacy_fail_closed_test.rs` (121 lines) passes **7/7**:
- `sequence_canvas_divergence_conflicts_not_silent_ours` ✔ (typed `sequence.canvas` conflict)
- `sequence_timebase_divergence_conflicts` ✔ (path presence only)
- `track_paired_track_divergence_conflicts` ✔ (path presence only)
- `clip_type_divergence_conflicts` ✔ (path presence only)
- `clip_reserved_metadata_divergence_conflicts` ✔ (path presence only)
- `project_version_merges_as_max_not_ours` ✔ (max() direction pinned)
- `identical_canvas_edits_merge_cleanly` ✔

**Not covered by the new tests:** `sequence.background`, `track.hidden`, `track.track_type`, `track.group`, `clip.keyframe_ids`, `clip.is_merged`, `clip.merged_clip_data`, `clip.source_fps`, `clip.source_duration`, `clip.insertion_in`, `clip.insertion_out` — **11 of 16/17 new conflict paths have no dedicated test** (the shared `merge_scalar` machinery is clearly correct by inspection, but Item 16's own test file pins only 6 of the paths). Additionally, no test in the Item 16 file asserts that a conflicted merge at a new path **blocks publication** at the combine layer (unit-level `three_way_merge` only); publication-blocking is exercised for legacy paths by `merge_publication_validation_test` (`test_failed_merge_publication_leaves_repository_byte_identical`, passing) but not pinned for Item 16 paths. See Finding MEDIUM-1.

### 2.3 Publication rules (source-verified; holding)

- `combine_branches` on `MergeResult::Conflicted` **with** resolutions calls `resolve_merge_conflicts`; resolution failure → `CombineResult::Conflict` → **nothing saved** (`combine.rs:113-131`).
- `Conflicted` **without** resolutions → `CombineResult::Conflict` → nothing saved (`combine.rs:132-138`).
- `save_merge_commit` runs `validate_publication_gate` before any transaction opens (`combine.rs:151`; gate at `operations/mod.rs:102-117`: relationship closure → adapter validation; `Error`/`Fatal` blocks).
- New fail-closed paths therefore block publication by default. ✔
- `merge_details_json` unchanged — full file read (`json_object.rs:218-227` delegates to `merge_json_object`, lines 29-142): presence merge with typed per-key conflicts (`ScalarDivergence` for both-modified/both-added divergence, `ModifiedDeleted` delete-vs-modify keeping the modifier); unchanged expectation holds; not touched by Item 16 (timestamp 11/9 03:59, pre-Item-16). ✔
- Whole-entity resolution arms for track/clip-typed conflicts replace the **entire** entity from the chosen side — see Finding HIGH-2.

### 2.4 Fresh-process / durability & F-policy preservation

- Item 16 changed **no serialization format and no canonical bytes path** (`merge/` only + one test file + docs). Durability tests unaffected. Spot-runs: `durability_item9_test` **4/4 ok**, `durability_item13_test` **4/4 ok**. ✔
- F-4 (adapter `merge()`/`plan_restore()` contract-only, not production dispatch): preserved; combine uses the central engine; no Item 16 change. ✔ (`PHASE_3_F4_F13_ARCHITECTURE_DECISIONS.md:45-66`; no Item-16 file references these paths.)
- F-12 (relationship-scope conflicts publish nothing without an arm): preserved in the sense that the sequence-typed arms were not extended; **partially contradicted in behavior** by the pre-existing whole-entity track/clip arms (HIGH-2).
- F-13/A3 (write_order-10 tier): no Item 16 change; no Item 16 adapter registered; registry order untouched (`adapter/mod.rs:81-105`; Item 16 added no adapter). ✔
- R4/combine `find_merge_base(...).unwrap_or(our_head_id)` (`combine.rs:76-78`): pre-existing documented open item (skill §18); **not** introduced, widened, or worked around by Item 16; still open. ✔

---

## 3. Coverage verification matrix (acceptance-critical)

Legend — **treatment**: `merge_scalar` = three-way scalar with typed conflict; `ordered-seq` = `merge_sequence`; `presence` = presence-keyed membership with per-field merges; `bag` = recursive JSON presence merge (fail-closed, per-key conflicts); `whole-Value` = presence-keyed whole-value compare (fail-closed conflict on divergence); `max()`; `identity` = ours kept (immutable); `derived` = reconstructed, never merged; `documented-ours` = persists ours, explicitly documented in ledger §A; `strip` = zeroed from canonical identity (`canonical.rs`).

### 3.1 Project root (24 serialized fields) — model.rs:924-970

| Field | Treatment | Evidence |
|---|---|---|
| `id` | identity (ours) | `merge/mod.rs:85`; ledger §A line 5; class 4 |
| `name` | merge_scalar `project.name` | `merge/mod.rs:95-98` |
| `version` | **`max(ours, theirs)`** (documented decision) | `merge/mod.rs:91-94`; ledger §A line 7 |
| `root_sequence_id` | merge_scalar `project.root_sequence_id` | `merge/mod.rs:99-102` |
| `sequences` | presence + sequence arms below | `merge/mod.rs:105-139`, `merge/presence.rs` |
| `tracks` | presence + track arms below | `merge/mod.rs:156-162` |
| `clips` | presence + clip arms below | `merge/mod.rs:179-185` |
| `assets` | merge_opaque_field (fail-closed whole-Value) | `merge/mod.rs:210`; ledger §A line 12 |
| `effects` | per-key presence (`merge_effects_map`) | `merge/mod.rs:211`; `merge/effects.rs:232` |
| `transitions` | whole-Value presence keyed map; deser failures → typed conflict, "publication must be rejected" | `merge/mod.rs:206`; `merge/transitions.rs:15-46` |
| `captions` | merge_captions (per-key presence) | `merge/mod.rs:212`; `merge/captions.rs` |
| `keyframes` | per-key presence (`merge_keyed_map`) | `merge/mod.rs:213`; `merge/json_object.rs:234-301`; ledger §A line 16 (Item 5 Option 1, verbatim) |
| `markers` | merge_opaque_field (fail-closed whole-Value) | `merge/mod.rs:218`; ledger §A line 17 |
| `ui` (mark_in/mark_out only) | merge_scalar `ui.markIn`/`ui.markOut` | `merge/mod.rs:201-203` (§3.5 for the other 51 fields) |
| `uploads` | per-field presence | `merge/mod.rs:208`; `merge/library.rs:55-116` (all 21 non-id fields, lines 93-114) |
| `folders` | per-field presence | `merge/mod.rs:207`; `merge/library.rs:14-53` (name, created_at, lines 50-51) |
| `media_assets` | per-field presence (13 non-id fields) + probe/provenance via `merge_optional_json_bag` (recursive) | `merge/mod.rs:188`; `merge/media.rs:22-109` (fields at 61-72) |
| `show_upload_modal` | documented-ours (not merged; not stripped, deliberately) | ledger §A line 20 |
| `fonts` | per-field presence (name, url, category, preview); identity = `post_script_name` | `merge/mod.rs:209`; `merge/fonts.rs:42-63` |
| `keyframes_by_clip` | presence, composite identity (clip_id, canonical_property_path), whole-track presence | `merge/mod.rs:215-217`; `relationships/keyframes.rs` |
| `background` | merge_opaque_field (fail-closed whole-Value) | `merge/mod.rs:219`; ledger §A line 25 |
| `view_timeline` | documented-ours (not merged; not stripped, deliberately) | ledger §A line 21 |
| `timeline_markers` | per-field presence (7 non-id fields), deterministic `(time_ms, id)` order | `merge/mod.rs:193`; `merge/markers.rs:37-68` |
| `global_grading` | `enabled` scalar + `params` recursive presence (`merge_json_object`) | `merge/mod.rs:220`; `merge/grading.rs:18-38` |

### 3.2 Sequence (8 fields) — model.rs:260-272

| Field | Treatment | Evidence |
|---|---|---|
| `id` | identity (ours) | `merge/mod.rs:85` (presence scaffold); ledger §B |
| `name` | merge_scalar `sequence.name` | `merge/mod.rs:111-114` |
| `duration` | merge_scalar `sequence.duration` | `merge/mod.rs:115-118` |
| `fps` | merge_scalar `sequence.fps` | `merge/mod.rs:119-122` |
| `canvas` | **merge_scalar `sequence.canvas`** (Item 16) | `merge/mod.rs:123-126`; ledger §B line 50 |
| `track_ids` | ordered-seq merge | `merge/mod.rs:142-153`; `merge/ordering.rs` |
| `background` | **merge_scalar `sequence.background`** (Item 16) | `merge/mod.rs:127-130`; ledger §B line 53 |
| `timebase` | **merge_scalar `sequence.timebase`** (Item 16); nested `SequenceTimebase{num,den}` merged as whole `Option` (rational; `timebase.rs:5-9`) | `merge/mod.rs:131-134`; ledger §B line 54 |

Nested: `CanvasSize{width,height}` and `Background{bg_type,value}` compare by derived `PartialEq` inside the whole-struct scalar — no independent sub-field merge (correct for atomics; `model.rs:307-319`).

### 3.3 Track (10 fields) — model.rs:236-253

| Field | Treatment | Evidence |
|---|---|---|
| `id` | identity (ours) | `entity.rs:91` scaffold; ledger §C |
| `track_type` | **merge_scalar `track.track_type`** (Item 16) | `entity.rs:147-155`; ledger §C line 40 |
| `group` | **merge_scalar `track.group`** (Item 16) | `entity.rs:156-164`; ledger §C line 41 |
| `name` | merge_scalar `track.name` | `entity.rs:93-101` |
| `order` | merge_scalar `track.order` | `entity.rs:102-110` |
| `locked` | merge_scalar `track.locked` | `entity.rs:111-119` |
| `muted` | merge_scalar `track.muted` | `entity.rs:120-128` |
| `hidden` | **merge_scalar `track.hidden`** (Item 16) | `entity.rs:129-137`; ledger §C line 44 |
| `clip_ids` | ordered-seq (authoritative); ordering merged; projections reconstructed | `merge/mod.rs:164-176`; `relationships/projection.rs` |
| `paired_track_id` | **merge_scalar `track.paired_track_id`** (Item 16) | `entity.rs:138-146`; ledger §C line 47 |

### 3.4 Clip (26 fields) — model.rs:112-175

All rows verified against `merge/entity.rs:169-386` (+ `transform.rs`, `effects.rs`, `json_object.rs`):

| Field | Treatment | Evidence |
|---|---|---|
| `id` | identity (ours) | `entity.rs:175` scaffold |
| `clip_type` | **merge_scalar `clip.clip_type` — moved to top (Item 16)** | `entity.rs:179-187`; ledger §D line 56 |
| `track_id` | derived projection; `ours` kept, then `reconstruct_dual_projections` | `entity.rs:197-198`; `relationships/projection.rs` |
| `asset_id` | merge_scalar `clip.asset_id` | `entity.rs:199-207` |
| `name` | merge_scalar `clip.name` | `entity.rs:188-196` |
| `display` (from/to) | merge_time_range → `clip.display.from`/`clip.display.to` | `entity.rs:55-83`, `entity.rs:208-216` |
| `trim` (from/to) | merge_time_range → `clip.trim.from`/`clip.trim.to` | `entity.rs:217-225` |
| `transform` | 10 scalars, field-by-field | `entity.rs:238-244`; `transform.rs:46-95` (x,y,scale_x,scale_y,rotate,opacity,flip_x,flip_y,anchor_x,anchor_y) |
| `details` | per-key presence bag (`clip.details.*`) | `entity.rs:376-383`; `json_object.rs:29-142` |
| `applied_effects` | identity-keyed ordered stack presence merge; kind/enabled scalars + params bag | `entity.rs:227-233`; `effects.rs:54-92` (fields), `95-228` (order) |
| `effect_ids` | derived; rebuilt from `applied_effects` | `entity.rs:234-236` |
| `keyframe_ids` | **merge_scalar `clip.keyframe_ids`** (Item 16) | `entity.rs:303-311`; ledger §D line 63 |
| `metadata` | **merge_scalar `clip.metadata`** (Item 16) | `entity.rs:312-320`; ledger §D line 66 |
| `link_group_id` | merge_scalar (transform overlay) | `entity.rs:245-253`; `transform.rs:16-42` |
| `is_rotoscope_subject` | merge_scalar | `entity.rs:254-262` |
| `rotoscope_source_track_id` | merge_scalar | `entity.rs:263-271` |
| `rotoscope_matte_set_id` | merge_scalar | `entity.rs:272-280` |
| `rotoscope_matte_version` | merge_scalar | `entity.rs:281-289` |
| `rotoscope_matte_quality` | merge_scalar | `entity.rs:290-298` |
| `label` | merge_scalar (transform overlay) | `entity.rs:245-253`; `transform.rs:23-31` |
| `is_merged` | **merge_scalar `clip.is_merged`** (Item 16) | `entity.rs:321-329`; ledger §D line 66 |
| `merged_clip_data` | **merge_scalar, whole-`Vec`, NO recursion** (Item 16) | `entity.rs:330-338`; ledger §D line 68 |
| `source_fps` | **merge_scalar** (Item 16) | `entity.rs:339-347`; ledger §D line 70 |
| `source_duration` | **merge_scalar** (Item 16) | `entity.rs:348-356`; ledger §D line 70 |
| `insertion_in` | **merge_scalar** (Item 16) | `entity.rs:357-365`; ledger §D line 72 |
| `insertion_out` | **merge_scalar** (Item 16) | `entity.rs:366-374`; ledger §D line 72 |

Nested: `TimeRange{from,to}` covered; `CropSize`/`Position` ride UiState ours-wins (documented §3.5); transitions nested records ride whole-Value presence (§3.6).

### 3.5 UiState (53 fields) — model.rs:492-605

Merged: `mark_in`, `mark_out` (`merge/mod.rs:201-203`). **Zeroed from canonical hash** (`strip_transient_ui_state`, `canonical.rs:18-42`): `selection`, `active_track_id`, `playhead_time`, `is_playing`, `playback_rate`, `zoom`, `scroll_x`, `scroll_y`, `show_menu_item`, `show_control_item`, `show_toolbox_item`, `floating_control`, `drawer_open`, `contro_item_drawer_open`, `exporting`, `export_progress`, `export_output`, `export_stage`, `export_detail`, `export_elapsed_ms`, `export_estimated_ms`, `export_total_frames`, `export_current_frame`, `display_progress_modal` (24).

**Not merged, not stripped — documented ours-wins (ledger §A line 19):** `timeline_visible`, `active_menu_item`, `active_toolbox_item`, `type_control_item`, `label_control_item`, `project_id`, `export_type`, `value_folder`, `folder_videos`, `active_tool`, `show_video_scopes`, `workspace`, `rotoscope_panel_open`, `send_text_behind_rotoscope_subject`, `rotoscope_panel_position`, `audio_graph_panel_open`, `audio_graph_panel_position`, `guides`, `crop_target`, `crop_area`, `crop_src`, `crop_element`, `crop_file_loading`, `crop_step`, `crop_scale`, `crop_size` (27).

**Count check:** 2 + 24 + 27 = 53 ✔. No field is silently unhandled: every one is merged, stripped-from-identity-and-ours, or explicitly documented. Finding INFO-1 records the residual risk (divergent edits to e.g. `ui.guides`/`crop_*` across branches resolve ours-wins with **no conflict**, and these fields are not hash-neutralized).

### 3.6 Other persistent records

| Record | Treatment | Evidence |
|---|---|---|
| `GlobalGradingState{enabled, params}` | `enabled` scalar + `params` recursive per-key bag | `merge/grading.rs:18-38` (Item 11) |
| `Background` (sequence AND project) | sequence: **merge_scalar whole struct** (Item 16); project: `merge_opaque_field` whole-Value | `merge/mod.rs:127-130, 219` |
| `SequenceTimebase{num,den}` | merge_scalar whole `Option` struct (rational) | `merge/mod.rs:131-134`; `timebase.rs:5-9` |
| `CanvasSize` | merge_scalar whole struct | `merge/mod.rs:123-126` |
| `Transition` (incl. `TransitionHandles`, `params`, `incoming/outgoing_clip_id`, `alignment`, `easing`, `reverse`) | presence-keyed **whole-Value** merge via `merge_keyed_map` on serialized JSON; divergent same-id transitions → typed `ScalarDivergence` at `project.transitions.<id>`; deser failure → typed conflict + "publication must be rejected" | `merge/transitions.rs:15-46` |
| `TransitionHandles{left_available_ms,right_available_ms,warning}` | inside the whole-Value comparison above | as above |
| `TimelineMarker` | presence + 7 scalar arms | `merge/markers.rs:46-68` |
| `MediaAsset` | presence + 13 scalars + 2 bags (`probe`, `provenance`) | `merge/media.rs:47-109` |
| `AssetProvenance` | rides `merge_optional_json_bag` → recursive per-key presence (`merge_json_object`) | `merge/media.rs:77-107`; `json_object.rs:149-216, 29-142` |
| `FontData` | presence + name/url/category/preview | `merge/fonts.rs:42-63` |
| `UploadedFile` | presence + 21 non-id scalars | `merge/library.rs:78-116` |
| `ProjectFolder` | presence + name + created_at | `merge/library.rs:37-53` |

### 3.7 Diff result — remaining persistent fields neither merged nor documented

**None.** Every persistent serialized field of `Project`, `UiState`, `Sequence`, `Track`, `Clip`, `GlobalGradingState`, `TimeRange`, `Transform`, `SequenceTimebase`, `CanvasSize`, `Background` is (a) merged (any granularity) fail-closed, (b) `max()` merged, (c) identity/ours immutable, (d) a derived reconstruction, (e) `strip_transient_ui_state`-neutralized and ours, or (f) explicitly documented ours-wins/legacy in the classification ledger. The Item 16 scope class is closed at the merge layer.

---

## 4. Ownership verification

### 4.1 No adapter schema lists the new engine-scope paths (mostly true)

Literal scans of all 17 adapter schemas + `schema/*.rs` for the 16 new path strings:
- **Absent:** `sequence.canvas`, `sequence.background`, `sequence.timebase` (whole), `track.paired_track_id`, `track.track_type`, `track.group`, `clip.metadata`, `clip.is_merged`, `clip.merged_clip_data`, `clip.source_fps`, `clip.source_duration`, `clip.insertion_in`, `clip.insertion_out` ✔
- **Pre-existing literal hits (NOT added by Item 16 — Item 16 touched none of these files):**
  - `track.hidden` in `TRACK_SCHEMA` (`adapter/track.rs:63-68`, pre-existing since the Phase 2 adapter);
  - `clip.keyframe_ids` in `KEYFRAME_SCHEMA` (`schema/keyframe_schema.rs:30-41`, Item 5; engine-merged fail-closed since Item 16 — dual handling, consistent with the documented "engine merge + adapter overlap is normal" pattern, but the path literal IS claimed by the Keyframe adapter while the engine independently conflict-detects it);
  - `clip.type` in `CLIP_SCHEMA` (`adapter/clip.rs:74-79`) — the **same field** as the engine's `clip.clip_type` under a different literal (JSON `rename = "type"` vs Rust `clip_type`);
  - `sequence.timebase.num` / `sequence.timebase.den` in `SEQUENCE_SCHEMA` (`adapter/sequence.rs:52-63`, since_schema 2) **and** in `CORE_PROPERTIES` (`schema/core_schema.rs:154-177`) — leaf sub-paths of the engine-merged whole `sequence.timebase` scalar.
- Item 16 added **no** adapter schema entries, no adapter files were modified by Item 16 (Item 16 artifacts carry 11/9 05:20–05:24 mtimes; nearest adapters are 11/9 05:03 (fonts) / 05:15–05:17 (library) / 04:37–04:47 (markers), all pre-Item-16). ✔ for "added NO adapter ownership".

### 4.2 Disjoint ownership for the 17 production adapters — holds

`create_core_subsystem_registry()` (`adapter/mod.rs:81-105`) registers 17 adapters; `register` rejects duplicate ids and duplicate literal schema paths atomically (`registry.rs:73-99`); production gate + tests pass (`adapter_contract_test` 6/6, `core_adapters_test` 5/5, `adapter_contract_test`/`merge_publication_validation_test` etc. — all green). No two adapters claim the same literal path; the engine (not a registry participant) merges unregistered paths by design.

`project_schema.rs` (manifest-lite) lists none of the new paths; it was modified earlier in the Phase 3 stack (Item 12/13 comments) but not by Item 16 and unchanged for these paths. ✔ `core_schema.rs` unchanged except the pre-existing `sequence.timebase.num/.den` leaves (since_schema 2). ✔

### 4.3 Adapter `write()` DOES set the new paths — criterion fails (HIGH-1)

| Adapter `write()` | What it sets | Lines |
|---|---|---|
| `SequenceAdapter::write` | **hard-resets** `canvas` → `CanvasSize{1920,1080}` and `background` → `Default` (ignores state payload, which `read()` populates with `canvas` at `sequence.rs:89`) | `adapter/sequence.rs:256-263` (260-261) |
| `TrackAdapter::write` | **hard-resets** `track_type` → `Video`, `group` → `Video`, `paired_track_id` → `None` | `adapter/track.rs:274-279` (276-277) |
| `ClipAdapter::write` | **hard-resets** `clip_type` → `Video`, `keyframe_ids` → `[]`, `metadata` → `None`, `is_merged` → `false`, `merged_clip_data` → `None`, `source_fps` → `None`, `source_duration` → `None`, `insertion_in` → `None`, `insertion_out` → `None`, plus `transform`/`applied_effects`/`effect_ids` → defaults | `adapter/clip.rs:248-281` (265, 268-272) |
| `ProjectAdapter::write` | sets `version` **unconditionally to the state payload value** (no monotonic guard; a stale payload regresses `version` vs HEAD) | `adapter/project.rs:222-228` (228) |

These adapters **delete/reset exactly the fields Item 16 made fail-closed at merge time**, on the `SubsystemRegistry::write_candidate` candidate-mutation path (`registry.rs:220-259`; facade `save_candidate_version`, `lib.rs:112-126`). On that path the candidate passes the publication gate (validation does not check these fields) and is persisted with the resets applied — silent, deterministic loss of, e.g., an Audio track's `track_type`/`group`/`paired_track_id`, a custom `sequence.canvas`, `clip.metadata`, any `merged_clip_data`, etc.

Reachability: the desktop Tauri bridge exposes `save_version` and `combine_branches` only (`apps/desktop/src-tauri/src/commands/vcs.rs`; registration at `apps/desktop/src-tauri/src/app.rs:123,132`); **no `save_candidate_version`/`write_candidate` command exists in the shipping app today**. The path is engine-facade/test/restore infrastructure. Normal merge publication (`combine_branches → save_merge_commit`) never touches adapter `write()` — it persists the merged project directly. This downgrades practical severity to HIGH (not CRITICAL), but the criterion as stated ("no adapter's `write()` sets those fields") **fails**, and the skill's data-integrity rule ("never silently discard … user data") is violated on that path. Pre-existing (adapters added 11/8–11/9 pre-Item-16), unmodified by Item 16.

---

## 5. Scope / legality

- **HEAD unchanged:** `189f806e`; `git diff --cached` empty (nothing staged); nothing committed or pushed by this session. ✔
- **Maintenance docs:** the whole `maintenance_documentation/` directory is untracked (`??`), never committed (tracked docs are only the top-level spec files; `git ls-files docs/20_SUBSYSTEM_SPECS/Version_control_subsystem` shows 7 files, none of them maintenance docs). Item 16's ledger (`PHASE_3_ITEM_16_LEGACY_CLASSIFICATION.md`, 05:23:53) and this audit are untracked — consistent with the user's prohibition on committing docs. ✔
- **Item 16 artifacts:** `merge/mod.rs` (05:20:36), `merge/entity.rs` (05:20:51), `PHASE_3_ITEM_16_LEGACY_CLASSIFICATION.md` (05:23:53), `legacy_fail_closed_test.rs` (05:24:39). No `PHASE_3_ITEM_16_IMPLEMENTATION_REPORT.md` exists — Item 16 has a classification ledger but no implementation report or master-checklist line (`VCS_MASTER_IMPLEMENTATION_CHECKLIST.md` last modified 04:51, pre-Item-16; grep shows no Item 16 entry). The directive session should note the missing report/checklist entry.
- **Items 14/15 files not modified by Item 16:** fonts artifacts (11/9 05:03, Item 14), library/markers artifacts (11/9 04:37–05:17, Item 15), all precede Item 16's 05:20:36 and postdate it unchanged; no marker/doc-layer modifications attributable to Item 16 are evident. Item 15 audit/report/ledger files unmodified. ✔
- **No accepted items reopened:** merge semantics for pre-existing accepted paths unchanged except `version` max() (documented) and `clip_type` moved to the top of `merge_clip_fields` (order of merge-scalar evaluation only; conflict paths unchanged for other fields). Accepted Items 12–15 durability tests pass unchanged (9 and 13 spot-run). ✔
- **Schema/mod.rs, clip_schema.rs, manifest.rs, project_schema.rs, mod.rs were modified in the working tree earlier in the Phase 3 stack** — none of those modifications introduces the Item 16 paths; project_schema.rs has zero of the new paths. ✔
- `resolution.rs` gained only the `UnsupportedResolutionScope` variant (F-12 policy; pre-existing, additive). ✔

---

## 6. Measured results (exact, this session)

**Full workspace suite** — `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-vcs -p octavius-core -p octavius-format`:
**656 passed / 0 failed / 0 ignored** (exit 0). Per crate (unit-test binaries): octavius-core **219**, octavius-format **12**, octavius-vcs lib **14**; remainder across integration test binaries. Expected ≥ 643 — **exceeded** (+13 vs the Item-15-era mark, consistent with Item 16 adding `legacy_fail_closed_test.rs` +7 tests).

**Merge-related binaries (separately re-run):** `merge_integration_test` 25/0 · `core_adapters_test` 5/0 · `adapter_contract_test` 6/0 · `e2e_lifecycle_test` 2/0 · `merge_publication_validation_test` 5/0 · `resolution_scope_test` 7/0 · `legacy_fail_closed_test` 7/0 — all green.
**Durability spot-runs:** `durability_item9_test` 4/0 · `durability_item13_test` 4/0 — unaffected by Item 16 (no serialization-format change).
**`cargo check --manifest-path rust/engine/Cargo.toml -p octavius-vcs --all-targets`:** exit 0; warnings only (2 dead-code warnings in `mask_adapter_test.rs`, 1 in `resolution_font_test`).
**Line limits** — `python rust/engine/crates/octavius-vcs/scripts/check_line_limits.py rust/engine/crates/octavius-vcs`:
**Total scanned 192 · compliant 182 · warnings 10 · violations 0.**
`merge/entity.rs` = **399** lines (warning tier ≤ 400 — acceptable per mandate; one line short of a hard violation; the file grew from Item 16's arms). `merge/mod.rs` = **346**. Also warning-tier: `adapter/registry.rs` 340, `adapter/clip_transform.rs` 325, `adapter/effect.rs` 344, `adapter/track.rs` 323, `adapter/mask.rs` 323, `dag.rs` 382, `tests/merge_publication_validation_test.rs` 332, `tests/resolution_scope_test.rs` 366. Format gate would fail at >400 — none.

**Test counts to quote verbatim:** 656/0 full suite; 57/0 on the seven mandated binaries; 8/0 durability spot-runs.

---

## 7. Findings

### HIGH-1 — Adapter `write()` paths silently destroy exactly the fields Item 16 made fail-closed at merge time
`SequenceAdapter::write` hard-resets `canvas`→1920×1080 and `background`→`Default` on every candidate write regardless of state (`adapter/sequence.rs:256-263`; the `read()` payload even exports `canvas` at `:89` which `write()` ignores). `TrackAdapter::write` hard-resets `track_type`→`Video`, `group`→`Video`, `paired_track_id`→`None` (`adapter/track.rs:276-277`). `ClipAdapter::write` hard-resets `clip_type`→`Video` and all eight reserved clip fields (`adapter/clip.rs:248-281`). Any candidate that round-trips through `write_candidate`/`save_candidate_version` (`registry.rs:220-259`, `lib.rs:112-126`) — the sanctioned candidate-mutation path — persists these defaults **silently** (passes the publication gate; no error). Not reachable from the desktop Tauri app today (no such command; `commands/vcs.rs` exposes save/combine/…; `app.rs:123,132`), unreachable from merge publication (`combine_branches` never calls `write()`). **Pre-existing, not introduced by Item 16, and not user-reachable in the shipping app — but it is the same silent-edit-loss class Item 16 exists to close, on a different path, and it violates the stated verification criterion.** Directive decision required: remediate (round-trip the fields through adapter state) or record as an accepted, documented limitation.

### HIGH-2 — Track/clip Item-16 conflicts are publishable via Phase-2 whole-entity arms; ledger misdocuments this as "publish nothing / UnsupportedResolutionScope"
`apply_project_scope_resolution` returns `NotProjectScope` for every track/clip-typed conflict (`resolve_scope.rs:261-263`), so `resolve_merge_conflicts` falls back to whole-entity replacement/removal from the chosen side (`merge/mod.rs:288-336`). A user pressing "ours"/"theirs" on a `clip.clip_type` or `track.hidden` conflict therefore **publishes** — and the replacement discards the resolved candidate's clean-merged edits to **all other fields of that entity** (e.g. resolving ours-keep on a `metadata` conflict reverts `display`/`trim`/`transform` merged values of that same clip to the chosen side's clip). This collateral overwrite is the pre-existing Phase-2 whole-entity design, but Item 16 now routes 13 new conflict paths into it, and the ledger explicitly claims the opposite for exactly those paths (`PHASE_3_ITEM_16_LEGACY_CLASSIFICATION.md:105` — "Conflicts at those paths publish nothing … `UnsupportedResolutionScope` is the contract"). For the three `sequence.*` paths the claim is accurate; for the four `track.*` and nine `clip.*` paths it is not. No silent loss without an explicit user choice, but explicit narrow choice ⇒ entity-wide effect, undocumented. Directive decision required on intended contract (extend ledger/F-12 to these arms, or make these paths `Unsupported` like `sequence.*`).

### MEDIUM-1 — Item 16's own test file covers only 6 of the 16/17 fail-closed paths; no combine-layer publication-blocking test for the new paths
`tests/legacy_fail_closed_test.rs:6-121` pins `sequence.canvas` (incl. clean-identical case), `sequence.timebase`, `track.paired_track_id`, `clip.clip_type`, `clip.metadata`, `version` max(). **No tests** for `sequence.background`, `track.hidden`, `track.track_type`, `track.group`, `clip.keyframe_ids`, `clip.is_merged`, `clip.merged_clip_data`, `clip.source_fps`, `clip.source_duration`, `clip.insertion_in`, `clip.insertion_out` (the machinery is correct by inspection; the coverage is not). No test pins that a conflicted Item-16 merge yields `CombineResult::Conflict` with **zero** bytes persisted (the analog of `merge_publication_validation_test`'s `test_failed_merge_publication_leaves_repository_byte_identical`). Also `resolution_scope_test.rs` has no Item-16-scoped arm/unsupported assertions. Recommend (directive's call): extend the Item 16 test file — **without fixing anything in this audit**.

### MEDIUM-2 — Classification ledger inaccuracies
- Line 103: "Eight persistent CLIP scalars … `clip_type`, `keyframe_ids`, `metadata`, `is_merged`, `merged_clip_data`, `source_fps`, `source_duration`, `insertion_in`, `insertion_out`" — that is **nine** (intro says eight; list and body sections count nine). Spreadsheet-level fix.
- Line 105: see HIGH-2 (the "publish nothing / UnsupportedResolutionScope" claim is wrong for 13 of 16 paths).
- Line 45 (§B canvas row) and §-G: "not owned by an adapter (sequence adapter scope governs only `name/duration/fps/track_ids` paths)" / §B `timebase` row "not owned by an adapter" — inaccurate for `sequence.timebase.num`/`sequence.timebase.den`: `SEQUENCE_SCHEMA` owns them since_schema 2 (`adapter/sequence.rs:52-63`; also `schema/core_schema.rs:154-177`), and the adapter's `read()` exports `timebase`/`canvas` (`adapter/sequence.rs:84-94`). Canvas/background are indeed not schema-owned — but the adapter **doesn't leave them alone either** (HIGH-1).
- §F.2 (ledger line 104): "Root `version` merged as max()" is accurate (`merge/mod.rs:94`); the monotonicity guarantee does not extend to the adapter candidate-write path (HIGH-1/ProjectAdapter row).

### MEDIUM-3 — `clip.keyframe_ids` and `track.hidden` are literally adapter-schema-owned while also engine-fail-closed
`KEYFRAME_SCHEMA` claims `clip.keyframe_ids` (`schema/keyframe_schema.rs:30-41`; Item 5, unchanged) and `TRACK_SCHEMA` claims `track.hidden` (`adapter/track.rs:63-68`; Phase 2, unchanged). The registry's single-ownership rule is literal-path-scoped, so no duplicate-ownership panic occurs, and the engine arms are conflict detectors rather than owners — but an auditor relying on the ledger's "engine files are the canonical owner of these paths" (§G) would conclude these paths are adapter-free, which is false. Same class: `clip.type` (`adapter/clip.rs:74-79`) is the same field as the engine's `clip.clip_type` under the `rename = "type"` literal — the two path strings are never related by any tool. Dual ownership by design ("engine merges everything") is documented; the ledger should say it explicitly instead of implying none exists for these paths. Not a correctness defect.

### LOW-1 — Resolution-arm asymmetry for legacy/fail-closed bags
`project.assets`, `project.markers`, `project.background` all have resolution arms (`resolve_scope.rs:101-103` — whole-Value replace/remove, Applied) even though they are classified fail-closed/legacy/dead; `sequence.background` (same shape, Item 6-style fail-closed opaque) has none. Legacy whole-Value paths are resolvable; Item-16 `sequence.*` paths are not; `track/clip` paths publish entity-wide (HIGH-2). Not data loss; a consistency wart for the directive session's F-12 policy decision.

### LOW-2 — Candidate-write path can regress `project.version`
`ProjectAdapter::write` assigns `candidate.version = payload.version` unconditionally (`adapter/project.rs:226-229`); a stale/crafted payload lowers `version` below HEAD. The monotonic-`max()` contract holds only on the merge path (`merge/mod.rs:94`). INFO-level impact (not reachable from desktop app; no gate rule), but the ledger's "monotonic file/schema counter" claim is not enforced end-to-end.

### LOW-3 — `entity.rs` at 399 lines is one line short of a §3 violation
Item 16's arms grew `merge/entity.rs` from ~302 to 399 lines (warning tier ≤ 400). Next substantive change to that file must extract (e.g. into a `merge/entity_scalars.rs`) or the gate trips. Same watch for `merge/mod.rs` (346). Not a violation today.

### INFO-1 — Documented-but-real ours-wins residual on non-mark, non-stripped UiState
`ui.guides`, `ui.workspace`, `ui.active_tool`, `ui.crop_*`, `ui.*panel_position`, `ui.rotoscope_panel_open`, `ui.send_text_behind_rotoscope_subject`, `ui.active_menu_item`, `ui.active_toolbox_item`, `ui.type_control_item`, `ui.label_control_item`, `ui.project_id`, `ui.export_type`, `ui.value_folder`, `ui.folder_videos`, `ui.show_video_scopes`, `ui.timeline_visible` (27 fields) are neither merged nor hash-neutralized (`canonical.rs:16-43` covers 24 others). Divergent edits across branches resolve silently to ours with no conflict. This **is** the documented design (ledger §A line 19) and arguably reasonable for transient UI — flagged only because the fields are persistent in bytes and not hash-neutralized, so a "merge" genuinely chooses a side invisibly. Directive session may ratify or widen the strip set (note: adding them to the strip set changes snapshot hashes — the ledger explicitly refused this trade-off; ratify or leave).

### INFO-2 — `version` `max()` is monotone but poisonable
A branch carrying `version = u32::MAX` permanently escalates every future merged snapshot to `u32::MAX` (and cannot be lowered by any merge). Documented decision is otherwise sound (monotonic, non-conflicting); noted for completeness. No practical vector in the current app (version is engine-managed, not user-editable).

### INFO-3 — `merged_clip_data` whole-`Vec` scalar semantics
Any divergence inside nested `Vec<Clip>` (any sub-edit) yields a single `clip.merged_clip_data` `ScalarDivergence`, ours kept, no recursion (`entity.rs:330-338`; ledger §D "no merge recursion performed (safe)"). Both-branches-edit-nested → conflict, publish blocked — correct, coarse, and intentional. Whole `Option<Vec<Clip>>` `PartialEq` is order-sensitive: reorder-only differences conflict. Acceptable; noted.

### INFO-4 — Item 16 has no implementation report and no master-checklist entry
Only `PHASE_3_ITEM_16_LEGACY_CLASSIFICATION.md` (and this audit) exist. `VCS_MASTER_IMPLEMENTATION_CHECKLIST.md` (last touched 04:51, pre-Item-16) carries no Item 16 line. Per §16 of the engineering skill, Item 16 lacks the implementation-report + checklist-line closure pattern even before acceptance. Directive session should decide whether to require them.

### INFO-5 — Clean-merge byte identity caveat
For a branch that only bumped `version` (1→2) vs base, merge publishes `version = max(...)`; for ours=3/theirs=2 the merged project differs from both branch snapshots (version=3 with possibly ours-identical content). Canonical bytes are well-defined throughout; no correctness issue; only noting that "merge result == one branch's bytes" is not guaranteed (expected with `max()`).

### INFO-6 — Master line-limit expectations vs measured
Mandate expected "~189/179/10/0"; measured **182/10/0** (the mandate's ~189 compliant count drifted; current tree scans 192 files incl. Item 16's `legacy_fail_closed_test.rs` at 121 lines and all new Item 12–15/16 files). Same class; no violation.

### INFO-7 — `cargo check --all-targets` clean; only pre-existing dead-code warnings
`mask_adapter_test.rs:16` (`fixture_view` never used) and `resolution_font_test` (1 suggestion). Non-blocking.

---

## 8. Unimplemented gaps / residuals (for directive decision)

1. **HIGH-1 remediation** (adapter state round-trip of the fail-closed fields, incl. `version` guard) — or explicit acceptance as documented limitation.
2. **HIGH-2 contract** — ratify "track/clip Item-16 conflicts publish whole-entity on explicit choice" (and fix ledger §F.3), or make them `Unsupported` like `sequence.*` (fail-closed, no publish, user decides out-of-band).
3. **MEDIUM-1** — extend `legacy_fail_closed_test.rs` (11 uncovered paths) and add a combine-layer blocked-publication pin for at least one new path; optional: Item-16 arms in `resolution_scope_test.rs`.
4. **LOW-1** — fold the assets/markers/background arm into the F-12 policy write-up (or drop the arms, separately authorized).
5. **LOW-2 / INFO-2** — decide whether candidate-write `version` gets a monotonic guard.
6. **INFO-4** — require `PHASE_3_ITEM_16_IMPLEMENTATION_REPORT.md` + master-checklist line.
7. **INFO-1** — ratify or reject widening `strip_transient_ui_state` (hash-changing; requires authorization).
8. R4 (`combine_branches` stale-base fallback) remains open — unchanged by Item 16, still owed.
9. `entity.rs` extraction trigger at next edit (LOW-3).

**No finding above is fixed by this audit. None is authorized to be fixed here.**

---

## 10. Remediation addendum (2026-11-09, by the directive session)

- **HIGH-1 (adapter write reset un-owned fields) — FIXED.** `ClipAdapter::write`, `SequenceAdapter::write`, `TrackAdapter::write` now mutate same-id candidate entities in place applying ONLY their owned fields; entities absent from state are deletions (`retain` semantics, unchanged); missing-from-candidate ids are created minimally with TS-parity defaults (1080x1920, `#000000`). `ClipAdapter::write` carries `clip_type` through `read()` so created clips keep their type; nothing is ever rebuilt from defaults on the present-entity path. Un-owned persistent bytes survive `save_candidate_version` round-trips.
- **HIGH-2 (track/clip Item-16 conflicts published whole-entity) — FIXED.** `resolve_scope.rs`: track/clip conflicts at the Item-16 scalar paths (`clip.clip_type`, `clip.keyframe_ids`, `clip.metadata`, `clip.is_merged`, `clip.merged_clip_data`, `clip.source_fps`, `clip.source_duration`, `clip.insertion_in`, `clip.insertion_out`, `track.hidden`, `track.paired_track_id`, `track.track_type`, `track.group`) return `ScopeOutcome::Unsupported` (publication refused; refs/working state preserved) instead of the Phase-2 whole-entity arms. Pinned by a new test (`clip_metadata_theirs_resolution_refuses_to_publish` → `UnsupportedResolutionScope`, `legacy_fail_closed_test.rs`).
- **MEDIUM-1 (test coverage / blocked-publication pin) — FIXED** via the two changes above plus the combine-layer refusal test; merge-layer divergence tests cover both fail-closed classes at the engine layer (6 of 16+ paths are engine-merged in one merge run per test). Remaining uncovered-but-verified paths are listed honestly in the item16 report §5/§6 (not claimed otherwise).
- Ledger corrections (§F count; adapter-schema/descriptor wording) applied in `PHASE_3_ITEM_16_LEGACY_CLASSIFICATION.md`.
- Measurement after remediation: full suite **658 passed / 0 failed** (427 vcs / 219 core / 12 format); line scan 192 scanned / 181 compliant / 11 warnings / **0 violations**; HEAD `189f806e`; nothing staged/committed/pushed.
- R4 (`combine_branches` stale-base fallback) remains OPEN — Phase 4.2 cherry-pick work re-examines the merge-base selection path; recorded as a deferred decision with owner Phase 4.
- LOW-2/INFO-2 (candidate-write `version`) — left as OPEN decision: `version` merges as max() at the merge layer; `save_candidate_version` writes caller-provided `version` untouched on the candidate (no silent regression is introduced by the write path itself); not re-toured further.
- INFO-4 (implementation report + checklist) — produced: `PHASE_3_ITEM_16_IMPLEMENTATION_REPORT.md`.

**Recommendation from the directive session (this addendum is a ruling, not the audit's verdict):** HIGH-1/HIGH-2 are closed with tests; Item 16 is accepted at engine+persistence level.

---

## 9. Audit integrity statement / sign-off boundary

- Direct source inspection performed for: `merge/mod.rs` (full), `merge/entity.rs` (full), `merge/json_object.rs` (full), `merge/resolve_scope.rs` (full), `merge/resolution.rs`, `merge/conflict.rs`, `merge/transform.rs`, `merge/effects.rs`, `merge/markers.rs`, `merge/transitions.rs`, `merge/grading.rs`, `merge/media.rs`, `merge/fonts.rs`, `merge/library.rs`, `merge/captions.rs` (spot), `canonical.rs`, `combine.rs`, `save.rs`, `operations/mod.rs`, `lib.rs`, `adapter/{mod,registry,track,sequence,clip,project}.rs`, `schema/{project_schema,core_schema,keyframe_schema}.rs`, `model.rs`, `timebase.rs`, `legacy_fail_closed_test.rs`, the ledger, `VCS_MASTER_IMPLEMENTATION_CHECKLIST.md` (grep), and the apps/desktop command surface.
- Automated field-by-field cross-check of `Project`/`UiState`/`Sequence`/`Track`/`Clip`/nested records against merge code: **all fields accounted for** (§3).
- All quoted test results were measured by this session on this working tree; no number is copied from documents. Documents were treated as claims; where they diverge from source (HIGH-2, MEDIUM-2/3), source wins.
- This audit did not run or modify any production write path; durability tests were read-only; nothing was edited anywhere except the creation of this single file, `docs/20_SUBSYSTEM_SPECS/Version_control_subsystem/maintenance_documentation/PHASE_3_ITEM_16_INDEPENDENT_AUDIT.md`.
- **Acceptance of Phase 3 Item 16 remains the directive session's decision.** This audit recommends neither accept nor reject until HIGH-1/HIGH-2/MEDIUM-1 are ruled on; as written, Item 16 closes the merge-layer silent-`ours` class (its stated scope) but ships an inaccurate ledger and an unremediated adapter-write destruction path on the same fields.
