# Octavius Studio VCS — Phase 3, Item 13 (Markers): Independent Audit

**Date:** 2026-11-09 · **Auditor:** independent (did NOT implement Item 13) · **Scope:** Phase 3, Item 13 (`MarkerAdapter`, `markers` subsystem) only; Items 14+ explicitly out of scope.
**Git state at audit:** HEAD `189f806e`; nothing staged, committed, or pushed. 97 changed/untracked paths in the working tree are the pre-existing, uncommitted Phase 3 (Items 3–13) work; this audit created exactly one file (this document) and modified nothing under `rust/`.
**Verdict:** **PASS WITH ADVISORIES** — no CRITICAL or HIGH findings. Acceptance remains the user's decision; this is not acceptance.

---

## 1. Method & independence

- Source read end-to-end for: `adapter/markers.rs`, `merge/markers.rs`, `schema/markers_schema.rs`, `merge/presence.rs`, `merge/entity.rs`, `merge/mod.rs`, `merge/resolve_scope.rs`, `adapter/registry.rs`, `adapter/mod.rs`, `adapter/project.rs`, `adapter/clip.rs`, `adapter/types.rs`, `operations/mod.rs`, `operations/save.rs`, `operations/combine.rs`, `relationships/validation.rs`, `relationships/projection.rs`, `relationships/edge.rs`, `schema/project_schema.rs`, `schema/manifest.rs`, `octavius-core/src/model.rs`, `octavius-core/src/fixtures.rs`, `octavius-core/src/reducer/reduce.rs`.
- TS reference compared: `apps/editor-ui/src/features/editor/engine/engine-core/types.ts` (`TimelineMarker` L328 region; `MarkerColor` L362).
- Test corpus read: `tests/marker_adapter_test.rs`, `tests/durability_item13_test.rs`, `tests/merge/media_marker.rs`, `tests/merge/presence_matrix.rs`, `tests/merge/accumulation.rs`, `tests/merge/resolution.rs`, `tests/media_merge_test.rs`, `tests/marker_adapter_test.rs` (+all adapter test count pins).
- Measured fresh (not taken from the implementation report): full suite, line-limit checker, `cargo check --all-targets`, HEAD↔worktree line counts for the 9 warning files, reducer/`.markers` greps, TS greps.
- No production code was read as "documentation" for behavior claims; every claim below is traced to source or to a measured command.

**Baseline context (must be explicit):** HEAD `189f806e` predates ALL of Phase 3; the Items 3–13 implementation and Item 13 land as one uncommitted working-tree change. Per-item attribution of shared machinery (registry.rs, save.rs, merge/mod.rs, lib.rs) is therefore not mechanically separable. Item-13-specific artifacts (markers adapter/schema/merge/tests) are entirely new files and were audited line by line; shared files were audited only for the claims made about them.

---

## 2. Verification matrix

| # | Requirement (brief) | Code path | Test evidence | Measured result |
|---|---|---|---|---|
| 1 | 15 adapters in canonical factory | `adapter/mod.rs:76-99` (`create_core_subsystem_registry`, markers at `:93`) | `marker_adapter_test.rs:20-36` asserts 15 + global path uniqueness; same pin in 9 other adapter tests | Factory registers 15; duplicate-path rejection at `registry.rs:80-90` (fail-closed `DuplicateSchemaPath`) |
| 2 | MarkerAdapter owns `project.timeline_markers` + 7 scalar paths; `project.markers` NOT owned | `adapter/markers.rs:21-32, 54, 144-154` (write touches only `candidate.timeline_markers`); `schema/markers_schema.rs:33-130` | `marker_adapter_test.rs:30-45` (8 paths, `project.markers` forbidden) | marker paths owned: collection + label/time_ms/end_time_ms/color/type/clip_id/notes |
| 3 | `clip_id` owned BY DESIGN; ClipAdapter untouched for clip fields; no clip path owned by markers | `adapter/markers.rs:7-12, 175-183`; `adapter/clip.rs` (diff = `write_order 0` only); markers own no `clip.*` path | ClipAdapter marker-free (grep, 0 matches); `marker_adapter_test.rs:39-45` forbids `clip.asset_id`, `clip.details` | Clip-linked markers owned by markers; clip records stay ClipAdapter territory |
| 4 | No adapter writes markers except MarkerAdapter | grep across src: only `adapter/markers.rs:152` assigns `candidate.timeline_markers` (adapter layer). The central engine writes `merged.timeline_markers` (`merge/mod.rs:175-177`) and the resolution arm writes resolved markers (`merge/resolve_scope.rs:179-184`) — engine, not adapters | — | **Confirmed at adapter granularity.** Engine/resolver writes noted (see F-6) |
| 5 | Membership-presence on `id`; per-field `merge_scalar`; typed conflicts at `timeline_marker.<field>` | `merge/markers.rs:16-69`; `merge/presence.rs:12-140`; `merge/entity.rs:7-53` | merge_marker_field logic close-read: **all 7 fields flow through `merge_scalar`** (lines 60-66); `media_marker.rs:97-113` green; `marker_adapter_test.rs:112-160` | Field-level presence semantics verified in source; 6/7 conflict paths match schema paths; `type` field conflicts at `timeline_marker.marker_type` (see F-3) |
| 6 | delete-vs-modify → `ModifiedDeleted`, contested entity omitted | `merge/presence.rs:76-101` (no insert on the conflict arm) — symmetric both directions | Ours-delete/theirs-modify pinned: `media_marker.rs:77-94`, `marker_adapter_test.rs:163-176`, `merge/accumulation.rs:84-111`, kernel-level omission pinned at `presence_matrix.rs:95` | **Both directions implemented in code; only one direction is test-asserted (F-4).** Publication blocked (F-10) |
| 7 | Output sorted `(time_ms, id)` | `merge/markers.rs:37-42`, `adapter/markers.rs:58-64` (read) and `:146-151` (write) | `marker_adapter_test.rs:145-160` (id tiebreak at equal time_ms), `media_marker.rs:97-113`, measured suite green | Deterministic total order verified |
| 8 | `MARKER_ID_EMPTY` / `MARKER_ID_DUPLICATE` / `MARKER_TIME_INVALID` / `MARKER_REFERENCE_DANGLING` — all Error, gate blocks | `adapter/markers.rs:156-186` (4 Error rules, all `ViolationSeverity::Error`); gate blocks Error+Fatal (`operations/mod.rs:107-114`) | Gate blocks DUPLICATE + DANGLING: `marker_adapter_test.rs:65-107`; candidate rejection w/ persisted-state: `marker_adapter_test.rs:181-196`, `durability_item13_test.rs:107-128`; NaN/negative/range: `marker_adapter_test.rs:80-93` | 4 rules / 4×Error. Gate-blocking verified per-rule except MARKER_ID_EMPTY has no explicit test (F-5) |
| 9 | MARKER_REFERENCE_DANGLING is the principal integrity property — deleted clip + lingering clip-linked marker fails the gate; no arm swallows | relationships arm 7 fires FIRST: `relationships/validation.rs:144-154` (`DanglingMarkerClip`); gate returns at `operations/mod.rs:103-104` before adapters. Adapter arm fires second (defense-in-depth, unreachable in the gate for this property). Merge step-10 converts dangling to `project.relationships` DanglingReference conflict: `merge/mod.rs:205-217` | `marker_adapter_test.rs:96-100` (`adapter.validate` → DANGLING Error; `validate_publication_gate(...).is_err()` — **passes via relationships arm, not the adapter arm**, F-5) | **No silent path for marker→clip dangling.** Both arms fail closed; gate test does not isolate the adapter arm (F-5) |
| 10 | Merge-time dangling: merged project with marker→missing clip can't publish | clean-merge step 10: `merge/mod.rs:205-217` → `MergeResult::Conflicted` → `operations/combine.rs:108-138` → `CombineResult::Conflict`, `save_merge_commit` never called → branch HEAD/working state preserved | Engine-wide conflict-blocked-publication behavior pinned for media/captions/grading; no marker-specific end-to-end pin (F-4) | Publication blocked by construction; conflicts preserve state |
| 11 | `dependencies()` — `Custom("clip")` per clip-linked marker, ClipAdapter pattern | `adapter/markers.rs:188-201` vs `adapter/clip.rs:302-315` (same shape: id, kind, path_or_uri `clips/<id>`, required: true) | `marker_adapter_test.rs` does not assert dependencies() directly (F-4); code-traced | Confirmed by source |
| 12 | `plan_restore` contract-only, no production caller (F-4 preserved) | `registry.rs:168-177` is the only caller of adapter `plan_restore` in src; `registry.plan_restore` has zero callers in src | `marker_adapter_test.rs:199-207` (contract tested) | F-4 holds for Item 13 |
| 13 | Fresh-process reopen byte-identity; lifecycle notes×color disjoint merge clean; rejected candidate preserves persisted state; restore byte-identity | `tests/durability_item13_test.rs:20-25, 27-43` (current_exe + `--exact` + `OCTAVIUS_ITEM13_REPO`); `:46` byte-identity; `:58` lifecycle notes×color; `:107` rejected candidate; `:99-103` restore byte-identity | Suite measured green (see §3) | All four behaviors pass, measured fresh |
| 14 | marker serde/TS parity incl. renames | `model.rs:446-463`: `rename_all="camelCase"` (`time_ms→timeMs`, `end_time_ms→endTimeMs`, `clip_id→clipId`), `#[serde(rename="type")] marker_type:String`; `MarkerColor` enum color1..color10 (`model.rs:419-444`) matches TS `MarkerColor` (`types.ts:362`). TS `type:"sequence"\|"clip"` deliberately NOT enforced natively (documented: `markers_schema.rs:23-25`) | Fixture marker `{id:"marker-intro", type:"comment", clip_id:None, time_ms:1000.0, label:"Intro start"}` passes gate (`marker_adapter_test.rs:66-70`, measured green); `test_read_surfaces_fixture_marker` green | Native ↔ TS field parity confirmed incl. `type` (free-form native, deliberate). No invented enum; `MarkerColor` matches TS union exactly |
| 15 | `marker.type` free-form (no invented enum) | `markers_schema.rs:22-25` (doc), schema value_type String (`markers_schema.rs:94-105`), `model.rs:457-458` | — | Confirmed deliberate, documented |
| 16 | `.markers` reads: none anywhere | grep src + apps + octavius-format: only (a) opaque merge `merge/mod.rs:200`, (b) resolution arm `merge/resolve_scope.rs:103`, (c) manifest-lite entry `schema/project_schema.rs:230`, (d) reducer clear `reduce.rs:135`, (e) docs/tests. Zero reads for behavior | — | `project.markers` = dead legacy map, preserved via opaque fail-closed path |
| 17 | Since_schema consistency | `markers_schema.rs` all eight entries `since_schema: 2` (lines 44,56,68,80,92,104,116,128) — consistent with all Phase 3 adapter schemas (media/transition/effect/caption/audio/text/color_grading/keyframe/mask/clip_transform are all 2) | — | Confirmed |
| 18 | Registry count bump 14→15; Item 12+ files touched only as needed; Items 14+ untouched | 9 adapter tests pin `len()==15`; no Item 14+ artifacts anywhere (grep `Item 14` = docs-only references; fonts Item 14, Library Item 15 untouched) | Suite green with 15-pin | Item 14/15 untouched |
| 19 | HEAD/manifest-lite annotation present; no ClipAdapter changes | `schema/project_schema.rs:60-61` annotation comment present (marker entries otherwise byte-identical to HEAD); clip.rs diff = `write_order 0` only | — | Annotation present; manifest-lite field-level drift found (F-1) |
| 20 | Items 14+ / F-4 / F-12 / F-13 preserved | F-4: plan_restore uncalled in production (§2.12). F-12: relationship-scope conflicts still fail closed; resolver returns `UnsupportedResolutionScope` for unmatched arms (`merge/mod.rs:260-266`, `resolve_scope.rs:199`). F-13/A3: within-tier ordering remains semantically irrelevant; no tier-10 peer is read by `MarkerAdapter::write` (`markers.rs:144-154` reads only its own state; clips arrive from tier 0) | — | Preserved, with F-13 doc-membership staleness noted (F-8) |

---

## 3. Measured suite & line limits (fresh)

### 3.1 `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-vcs -p octavius-core -p octavius-format`

Unfiltered run: **exit 0; 617 passed; 0 failed** (58 test-binary result lines).

Per crate (summed from `Running target/debug/deps/…` sections): **octavius-vcs = 386, octavius-core = 219, octavius-format = 12; total 617.** Matches the implementation report exactly (vcs 386 / core 219 / format 12).

Item-13-relevant binaries (measured individually in output):
- `marker_adapter_test.rs`: **10 passed; 0 failed**
- `durability_item13_test.rs`: **4 passed; 0 failed** (`item13_subprocess_reopen_worker`, `test_markers_byte_identical_across_fresh_process_reopen`, `test_markers_lifecycle_branch_merge_restore_reopen`, `test_rejected_invalid_marker_candidate_preserves_persisted_state`)
- `merge/media_marker.rs` (pre-13 continuity): **4 passed** (incl. `test_timeline_marker_modification_vs_deletion`, `test_timeline_markers_merged_and_sorted_by_time`)

Transparency note: a first filtered invocation of the same command piped through `Select-String`/`ForEach-Object` returned shell exit code 1; the unfiltered rerun exits 0 with all 58 suites `ok` and 0 failures. The 1 was a pipe-chain artifact of the filtered invocation, not a failing test — no test output line shows a failure; counts identical between the two runs (617/0 both).

### 3.2 `python rust/engine/crates/octavius-vcs/scripts/check_line_limits.py rust/engine/crates/octavius-vcs`

**180 scanned / 171 compliant / 9 warnings / 0 violations** — matches the implementation report's numbers exactly. Item-13 files are all comfortably inside limits (`adapter/markers.rs` 215, `merge/markers.rs` 69, `schema/markers_schema.rs` 130, `tests/marker_adapter_test.rs` 208, `tests/durability_item13_test.rs` 128 — all OK).

**However, the report's characterization ("9 warnings (unchanged grandfathered set)") is inaccurate** — see F-2. Against HEAD (`git show HEAD:<path>`, same counting rules):
| Warning file | HEAD → worktree | Delta |
|---|---|---|
| `src/dag.rs` | 382 → 382 | 0 (already ≥ warn band at HEAD) |
| `src/adapter/track.rs` | 320 → 323 | +3 (crossed into warn band: 320 not >320 at HEAD) |
| `src/merge/mod.rs` | 318 → 328 | +10 (crossed) |
| `src/adapter/registry.rs` | 315 → 340 | +25 (crossed; all growth is the Phase 3 D-boundary `write_order` sort + fail-fast id check, `registry.rs:213-253`) |
| `src/adapter/clip_transform.rs` | new file (absent at HEAD) | 325 |
| `src/adapter/effect.rs` | new file | 344 |
| `src/adapter/mask.rs` | new file | 323 |
| `tests/merge_publication_validation_test.rs` | new file | 332 |
| `tests/resolution_scope_test.rs` | new file | 366 |

No Item-13-authored file is in the warning band. No file exceeds 400. Violations = 0 regardless.

### 3.3 `cargo check --manifest-path rust/engine/Cargo.toml -p octavius-vcs --all-targets`

**exit 0.** Warnings are exactly 4, none Item-13-owned:
1. `tests/transition_adapter_test.rs:202` — unused variable `state`
2. `tests/durability_item68_test.rs:116` — variable does not need to be mutable
3. `tests/color_grading_adapter_test.rs:8` — unused import `MergeOutcome`
4. `tests/mask_adapter_test.rs:16` — dead code `fixture_view`

**Item-13-owned files (marker_adapter_test.rs, durability_item13_test.rs, adapter/markers.rs, merge/markers.rs, markers_schema.rs) emit zero warnings.** (The brief anticipated an unused `MergeOutcome`/`SubsystemState` in the marker test — no such unused import exists; `SubsystemState` is not imported there, `MergeOutcome` is not imported at all. The actual unused `MergeOutcome` is in `color_grading_adapter_test.rs`.)

---

## 4. Findings (numbered, with severity)

**F-1 (ADVISORY — manifest-lite drift).** `schema/project_schema.rs:60-61` annotates the marker entries "PartiallySupported … Manifest-lite is descriptive", but the marker entries' `support_level` fields remain `SupportLevel::FullySupported` (`project_schema.rs:69, 81, 93, 109` — `project.timeline_markers`, `timeline_marker.id`, `.label`, `.time_ms`). The half-annotation matches Item 12's media_assets precedent exactly (same comment style, same un-flipped field), and manifest-lite is explicitly non-authoritative (`schema/manifest.rs:3-9` — "Declared-unsupported values here are historical, not enforced … adapter schemas win"). No enforcement path consults this registry for writes or gate decisions (`registry.rs` / `operations/mod.rs` resolve ownership via adapter schemas only). **No functional impact.** Residual: cosmetic consistency decision for the user (flip fields to `PartiallySupported` like `project.global_grading` did at `project_schema.rs:262`, or record that manifest-lite support levels are frozen).

**F-2 (ADVISORY — line-limit reconciliation in report).** See §3.2. Counts match the report (180/171/9/0); the "unchanged grandfathered set" characterization does not: 3 files crossed into the warning band in the working tree (registry.rs +25, merge/mod.rs +10, track.rs +3) and 5 warnings are new Phase 3 files. **Not a line-limit violation; a reconciliation inaccuracy in the implementation report.** No action required unless the user wants the 320-band files remediated (all previously ruled out of scope in the 9/10/11 acceptance record — `resolution_scope_test.rs` was explicitly ruled "do not split for the counter").

**F-3 (LOW — conflict-path inconsistency for the `type` field).** The merge engine raises the `marker_type` field's conflicts at `timeline_marker.marker_type` (`merge/markers.rs:64`), which does **not** match (a) the owned schema path `timeline_marker.type` (`markers_schema.rs:95`), nor (b) the adapter diff path `timeline_marker.type` (`adapter/markers.rs:32, 90-96`), nor (c) `resolve_scope.rs`, which recognizes only whole-entity + `.label` + `.time_ms`. Consequence: a user resolving a divergent-`type` merge conflict through the resolutions map gets `UnsupportedResolutionScope` — fail-closed, nothing published, HEAD preserved — instead of a resolution arm. This mirrors the documented nested-field-unsupported class (F-12-adjacent; implementation report §5.3 says nested marker fields are "not separately resolvable — same class as media nested paths, by decision"). **No silent path exists** — the failure mode is refusal, not corruption. Residual for the user: accept as-is (consistent with the documented decision) or request a follow-up to align merge paths with schema paths.

**F-4 (LOW — test coverage asymmetries, all fail-closed in code).**
- (a) Reverse delete-vs-modify direction for markers (theirs deletes / ours modifies) is **not test-asserted** anywhere. Code is symmetric (`merge/presence.rs:89-101`) and the shared kernel is exercised in the reverse direction only by sibling domains (e.g. `media_merge_test.rs:112`). Marker-specific assertions cover ours-delete/theirs-modify only (`media_marker.rs:77`, `marker_adapter_test.rs:163`, `accumulation.rs:84-111`).
- (b) No test pins that the contested marker is **omitted from the partial candidate** (kernel-level omission is pinned at `presence_matrix.rs:95`; marker tests assert only conflict kind/entity).
- (c) No end-to-end pin that a marker ModifiedDeleted conflict through `combine_branches` yields `CombineResult::Conflict` with zero publication for markers (code path traced: `operations/combine.rs:108-138` — `save_merge_commit` is reached only for `Clean` or successfully-resolved outcomes; gate re-runs inside `save_merge_commit` at `combine.rs:151`).
- (d) `marker.dependencies()` (the new `Custom("clip")` emission) has no direct test.
- All four are consistent with fail-closed behavior; none indicates a defect. They are honest coverage gaps, not verification failures of *behavior* — the behavior was verified by source trace.

**F-5 (LOW — gate arm attribution & unpinned rules).**
- `MARKER_REFERENCE_DANGLING` via the production gate is **unreachable through the adapter arm**: the relationships arm (`validation.rs:144-154`, `DanglingMarkerClip`) fires first and the gate returns before `registry.validate_all` runs (`operations/mod.rs:103-104`). The adapter's arm exists and is exercised directly (`marker_adapter_test.rs:96-99` — `adapter.validate(&p)` asserts the DANGLING Error violation). The test's `validate_publication_gate(&p).is_err()` passes via the relationships arm; the test cannot distinguish. **Both arms block; neither is silent; but the gate test does not isolate the adapter arm.**
- `MARKER_ID_EMPTY` has no explicit test at any level (rule is trace-verified at `adapter/markers.rs:161-163`; severity Error; the gate blocks all Error severities structurally).
- `MARKER_ID_DUPLICATE` and `MARKER_TIME_INVALID` have both direct (`marker_adapter_test.rs:72-93`) and gate-level (`:78, :100, :188-196`; `durability_item13_test.rs:117-128` asserts rejection evidence contains `MARKER_TIME_INVALID` — which does pass through the adapter arm, since the relationships arm is blind to it).

**F-6 (INFORMATIONAL — resolver scope is fail-closed-narrow).** `resolve_scope.rs:179-200` supports only `timeline_marker` (whole entity) and `timeline_marker.label` / `timeline_marker.time_ms` for the resolutions map. `end_time_ms`, `color`, `marker_type` (F-3), `clip_id`, `notes` divergent-field conflicts cannot be resolved through `combine_branches(resolutions=…)` — the resolver returns `UnsupportedResolutionScope`, and `combine.rs:127-137` maps that to `CombineResult::Conflict` with nothing published. This is the documented fail-closed class (implementation report §5.3, F-12 policy). Users must resolve out-of-band (snapshot restore / manual edit + re-save). Also noted: the resolver's whole-entity arm and the vec-backed resolution path write `resolved.timeline_markers` directly (`resolve_scope.rs:180-198`) — engine territory, not an adapter, and it bypasses neither the gate nor publication validation (`save_merge_commit` re-gates at `combine.rs:151`).

**F-7 (LOW — silent drop of unparseable markers in adapter reads/writes).** `adapter/markers.rs:40-44` (`to_vec`), used by `write`/`diff`/`plan_restore`/`read`: `arr.iter().filter_map(|m| serde_json::from_value(m.clone()).ok()).collect()` — a marker that fails typed deserialization is **silently dropped** from the outgoing candidate vector instead of raising an error. `MarkerAdapter::write` (`:144-152`) would therefore persist a candidate with the bad marker missing rather than refuse. This is the same pattern as `media.rs:45` (Item 12 precedent) and is unreachable through JSON serde in practice (non-finite f64 → `null` → parse failure → dropped entry) — but it contradicts the module's own "deletion can never silently orphan a clip-linked marker / never silently discard user data" posture at the margin. Recorded for the user; no Item-13 defect class asserted.

**F-8 (INFORMATIONAL — F-13/A3 tier-10 membership now 11, decision doc un-amended).** `write_order == 10` holders, measured: audio (`audio.rs:100`), caption (`caption.rs:60`), clip-transform (`clip_transform.rs:93`), color-grading (`color_grading.rs:57`), effect (`effect.rs:95`), keyframe (`keyframe.rs:60`), mask (`mask.rs:96`), **markers (`adapter/markers.rs:55`)**, media (`media.rs:58`), text (`text.rs:99`), transition (`transition.rs:80`) — **11 adapters** (tier 0: clip/project/sequence/track). The F-13/A3 decision record (`PHASE_3_F4_F13_ARCHITECTURE_DECISIONS.md:10`) documents 9. The A3 conditional invariant ("within-tier-10 ordering is semantically irrelevant") is **intact**: `MarkerAdapter::write` reads no tier-10 peer output (`markers.rs:144-154` — reads only the passed state's own payload, clips come from tier 0). No re-open trigger fires. The two docs (decision record vs. reality) are stale by 2 entries — transparency note only; per the brief, informational, no trigger fires. (`PHASE_3_ITEMS_9_10_11_ACCEPTANCE_RECORD` already contemplated this growth with media in Item 12.)

**F-9 (INFORMATIONAL — reducer clear semantics).** The brief's shorthand "marker-clear clears markers map" is imprecise vs. source: `ClearMarkers` clears only `project.timeline_markers` (`reduce.rs:778-781`); `project.markers` (the dead legacy map) is cleared only by `ClearAll` (`reduce.rs:134-135`), with a pinned test (`reducer/tests/state_tests.rs:974-981`). Nothing writes or behaviorally reads `project.markers` anywhere in rust or apps; it survives only via the opaque fail-closed merge path (`merge/mod.rs:200`) and resolution arm (`resolve_scope.rs:103`), which preserve it verbatim. No item-13 change touches this. Coherent as documented in `markers_schema.rs:7-10`.

**F-10 (INFORMATIONAL — latent integrity property is enforced twice, by design).** A merge that yields a clip-linked marker whose clip vanished (e.g. clip clean-deleted on both branches, marker modified on one) produces: clean clip delete + clean marker modify + **zero per-domain conflicts**, then merge step-10 relationship validation converts it to `project.relationships` / `DanglingReference` (`merge/mod.rs:205-217`) → `Conflicted` → nothing published. If it were somehow saved anyway, the gate's relationships arm (`validation.rs:144-154`) blocks publication. Two independent fail-closed arms; neither swallows. Combined with `MARKER_ID_DUPLICATE`/`MARKER_ID_EMPTY`/`MARKER_TIME_INVALID` (adapter arm), all four Item 13 rules are able to block publication. **The integrity property holds end-to-end.**

**F-11 (INFORMATIONAL — environment artifact).** `adapter/mod.rs` line 1 carries a U+FEFF BOM (visible as a changed first line in the HEAD↔worktree diff). rustc tolerates it; cosmetic; attribution to a specific Item impossible inside the uncommitted tree. Noted, not itemized as a defect.

**F-12 (INFORMATIONAL — uncommitted monolith).** All of Items 3–13 exist as one uncommitted working tree against HEAD `189f806e`. This audit verified Item 13's artifacts completely and shared Phase 3 machinery only where the brief's claims touch it (registry/gate/save pipeline/factory). Cross-item bleed (e.g. whether Item 13's `step-6` wiring or registry doc comments regressed any earlier item) was checked only via the full-suite result (617/0) and the count pins; a fuller cross-item review belongs to a phase-level audit, which is out of this mandate.

**Severity counts:** CRITICAL 0 · HIGH 0 · MEDIUM 0 · LOW 3 (F-3, F-4, F-5, F-7 — four LOW) · ADVISORY/INFORMATIONAL the remainder.

---

## 5. Reconciliation vs. implementation report (`PHASE_3_ITEM_13_IMPLEMENTATION_REPORT.md`)

| Report claim | Measured | Verdict |
|---|---|---|
| 10 + 4 tests pass (marker + durability) | 10 + 4, 0 failed | ✓ exact |
| 617 passed / 0 failed (vcs 386 / core 219 / format 12) | identical, exit 0 | ✓ exact |
| 180 scanned / 171 compliant / 9 warnings / 0 violations | identical | ✓ counts; ✗ "unchanged grandfathered set" characterization (F-2) |
| 15 adapters, markers 8 paths | verified in factory + tests + schema | ✓ |
| `(time_ms, id)` canonical order, tiebreak tested | verified in source + test green | ✓ |
| All 7 fields presence-merged (pre-13 silent-loss fix) | close read of `merge_marker_fields`: 7/7 through `merge_scalar` | ✓ |
| `project.markers` not owned; legacy map preserved | verified (only opaque paths touch it) | ✓ |
| `clip_id` owned here; MARKER_REFERENCE_DANGLING blocks publication | verified (two independent arms, no swallow) | ✓ |
| `dependencies()` emits Custom("clip") | source-verified | ✓ (untested — F-4d) |
| Nested marker fields not separately resolvable — by decision | verified (`resolve_scope.rs:179-200`) | ✓ consistent with report; see F-3/F-6 |
| "MARKER_TIME_INVALID NaN branch is defense-in-depth … unreachable" | accurate w.r.t. serde boundary (NaN/±∞ → null → parse failure → entry dropped by `to_vec`) — but the failure mode is **silent drop** (F-7), not a rejected gate, on that branch | ✓ for reachability; ⚠ failure-mode nuance (F-7) |
| Manifest-lite "PartiallySupported" annotation | annotation comment only; field remains `FullySupported` | ✓ annotation exists; F-1 nuance |
| HEAD `189f806e`; uncommitted; nothing staged | confirmed | ✓ |
| Marker ordering tiebreak test exists | `marker_adapter_test.rs:145-160` green | ✓ |

---

## 6. What could NOT be verified honestly

1. **Per-item attribution inside the uncommitted Phase 3 tree.** Every Phase 3 file is modified/untracked as one monolith against HEAD `189f806e`. This audit cannot prove which keystroke landed which line inside shared files (`registry.rs`, `merge/mod.rs`, `save.rs`, `lib.rs`, `adapter/mod.rs`). Item-13-specific files (all new) are fully audited; shared files were audited only for the claims made about them. A phase-level cross-item audit is the correct instrument for finer attribution.
2. **The `MARKER_ID_EMPTY` rule firing inside `validate_publication_gate` end-to-end.** The rule was trace-verified (source + severity) but no test drives an empty marker id into the gate; the gate's Error-blocking is structural, not rule-specific.
3. **Marker conflicts through `combine_branches` producing `CombineResult::Conflict` end-to-end.** Verified by code trace and by the engine-wide pattern pinned for other domains; no marker-specific test pins it (F-4c).
4. **Reverse delete-vs-modify for markers.** Implemented symmetrically, never test-asserted (F-4a).
5. **Whether the two independent dangling-arms message each other correctly** in all consumer diagnostics (e.g., does the UI-facing error text leak `DanglingMarkerClip` vs `MARKER_REFERENCE_DANGLING` correctly) — the mapping exists (`operations/mod.rs:110-114`), but the consumer diagnostic UX was not in this mandate's scope to exercise.
6. **Byte-identity of `hash_entities`** — it hashes only `timeline_markers` (`durability_item13_test.rs:11-17`), not the whole snapshot; the claim "markers survive reopen byte-identically" is exactly what's proven, no more.
7. **Time/cost of suite on a clean `target/`** — tests ran against the existing debug `target/` directory (incremental). No clean-build run was attempted.
8. **TS runtime behavior of marker rendering** — TS was compared statically (field names/types/unions); the TS app was not built or run.
9. **Any claim about VCS_MASTER_IMPLEMENTATION_CHECKLIST contents** beyond the lines cited — not in scope, not audited.

---

## 7. Residuals for the user's decision (NOT decided here)

1. **Accept / reject Item 13** — acceptance is solely the user's call; this audit grants it nothing.
2. **F-3** — align merge conflict path for `marker_type` with schema path `timeline_marker.type` (and/or add resolver arms for the remaining marker scalar paths), or ratify the current fail-closed narrowness as the documented design.
3. **F-4** — pin reverse-direction delete-vs-modify, contested-marker omission in the partial candidate, marker `combine → Conflict` end-to-end, and `dependencies()` in a follow-up remediation item.
4. **F-5** — add an empty-id gate test; consider isolating the adapter DANGLING arm from the relationships arm in test assertions (e.g., expect the specific violation code via `adapter.validate`, or assert the error message contents).
5. **F-7** — decide whether `to_vec`'s silent drop should become fail-closed for markers (would match the module's data-preservation posture; diverges from `media.rs:45` precedent) or is acceptable under the "serde boundary makes it unreachable" argument.
6. **F-1 / F-2 / F-8** — manifest-lite `support_level` alignment for marker entries; line-limit report characterization; F-13/A3 decision-record membership amendment (9→11) or explicit acceptance of the stale doc.
7. **F-11** — BOM in `adapter/mod.rs` (cosmetic; harmless to rustc).
8. **Report hygiene** — implementation report's "unchanged grandfathered set" should be corrected or countersigned; the audit stands independently of it.
9. **Marker→clip deletion UX** — deleting a clip whose linked marker persists leaves a dangling project that cannot be saved through VCS (by design; both arms fail closed). Whether the editor should prompt for marker deletion/detachment on clip delete is a product decision outside VCS scope.

---

## 8. Scope & sign-off boundary

- **Audited:** Item 13 (Markers) — ownership, registry, schema, merge, gate, deletion/restore/dependencies, durability, suite, line limits, scope-legality, F-4/F-12/F-13 preservation.
- **NOT audited:** Items 1–12 (prior audits/acceptance records stand as recorded elsewhere), Items 14+ (out of scope; confirmed absent), the editor UI/Tauri integration, the TS runtime, and the Phase 3 monolith as a whole (F-12).
- **Not done by this audit:** no code was fixed or changed; no file other than this one was created; `rust/` untouched; nothing staged/committed/pushed; HEAD remains `189f806e`.
- **Bottom line:** every Item 13 hard requirement passed source review and fresh measurement — registry (15), ownership boundary, per-field presence merge (7/7), deterministic output, the four gate rules (all Error), the dangling-marker integrity property (double-enforced, no silent arm), fresh-process durability (4/4), full suite (617/0), line limits (0 violations), and scope legality. The findings above are LOW/ADVISORY/INFORMATIONAL: fail-closed behaviors and coverage/documentation asymmetries, no CRITICAL/HIGH. **Item 13 passes with advisories; whether to accept it is the user's decision, not this auditor's.**
