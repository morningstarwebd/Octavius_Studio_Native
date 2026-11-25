# OCTAVIUS STUDIO VCS — Code-Reversed Architecture Report

**Date:** 2026-11-11
**Type:** Independent architecture discovery, implementation audit & capability mapping (investigation only — no implementation or refactoring performed)
**Working tree at time of investigation:** branch `typescript-cleanup`, HEAD `184ce970`, clean tree, nothing staged, nothing untracked. Zero git mutations, no files created/edited during investigation, no tests executed, no GC or migrations run.
**Method:** direct source inspection across `rust/engine/crates/octavius-vcs` (+ `octavius-core`, `octavius-format`), `apps/desktop/src-tauri`, `apps/editor-ui`, plus `docs/20_SUBSYSTEM_SPECS/Version_control_subsystem` as secondary evidence only. Every finding cites file paths and symbols; unverifiable claims are marked **UNVERIFIED**.

---

## 0. Scope, method, and headline

**Physical boundary of the VCS** (not just a `vcs` directory):
- `rust\engine\crates\octavius-vcs` — the engine (~100 source files).
- `rust\engine\crates\octavius-core` — project model + exact time (`Tick` i64, 254,016,000,000 ticks/s; `FrameRate{num,den}` rational, checked i128 math; `SequenceTimebase` u32 rational).
- `rust\engine\crates\octavius-format` — `.octavius` persistence, atomic writes, autosave, recovery sessions, v1→v2 migration markers.
- `apps\desktop\src-tauri` — Tauri shell; `commands\vcs.rs` (23 commands), `app.rs` (invoke_handler), `state\core.rs` (engine host).
- `apps\editor-ui` — Next.js editor; `features/editor/history/*`, `bridge/native-vcs-client.ts`, navbar/editor.
- Supporting: VCS object store formats live in octavius-vcs; recovery candidates in `octavius-format\src\recovery.rs`; docs in `docs\Version_control_subsystem\` (secondary evidence only).

**Headline verdict**: the engine is largely implemented and quite rigorously *implemented*, but the production surface is much narrower than the codebase suggests. Adapters are load-bearing **only** for the publication gate. The UI is connected for a subset of operations and contains significant mock chrome. R-1 (rejected-rollback corruption) is present in source. MF-1 (milestone target validation) is present. Crash tests test the *recovery engine*, not the *operations*. Nothing is verified end-to-end from UI → engine and back.

**Doc baseline vs reality**: docs claim Phases 0–5 accepted, "694/0 tests". Static count today: 454 integration + 14 unit = **468**. Docs logs on disk only cover `octavius-playback`. The VCS test baseline is **UNVERIFIED at HEAD**; nothing was re-run.

---

## Document 1 — Executive Architecture Report

**What exists**: a content-addressed snapshot store + DAG + branch refs (`refs.json` authoritative, HEAD/projections derived) + journaled transaction protocol + fail-closed three-way merge + publication gate (relationship closure + adapter `validate_all`) + chunked snapshots + GC + v1→v2 migration + native commands + a partially wired Next.js UI.

**Layers actually present** (mapped, not assumed):
Presentation (editor-ui) → bridge (`native-invoke.ts` hand-rolled Tauri bridge; no `@tauri-apps/api`) → IPC (Tauri commands, flat snake_case args, `hydrate_and_broadcast`) → native service (`VcsEngine` facade, lazy `Mutex<Option<VcsEngine>>`) → operations (`save/combine/delta_apply/history/branch`) → merge engine (`merge::*`, unique-MCA base) → repository/objects (chunks, commits, refs) → transactions (intent/events/view, `RecoveryEngine`) → maintenance (GC, integrity, leases). Not present as separate layers: no separate "editor integration layer" module (hydration is ad-hoc in `commands\vcs.rs`), no portability import/export beyond render-manifest tooling, no branch delete/rename, no detached-HEAD creation path, no milestone/milestone-delete UI.

**Maturity**: engine + persistence ≈ strong (fail-closed, tested), integration ≈ partial and fragile, UI ≈ partial with mocks, production acceptance ≈ not reached (docs agree Phase 6/7 unauthorized).

**Confirmed capabilities (production-wired)**: save_version (locked, gated, chunks, journal, refs, reflog), switch_branch (dirty-tree protected, staged swap, journaled), restore_version (in-place or new version), combine_branches (unique merge-base fail-closed, conflict or publish), revert_commit / cherry_pick (first-parent, reachability guards, journaled), rollback_branch (journaled, safety-pinned — **ordering defect R-1**), get_graph_view, list_versions, history_page (derived DAG index), compare_versions (model-level diff), preview_version, milestones create/update/unprotect/delete/list (no validation, journal-free), verify_integrity, GC (dry-run observational, real GC with fail-closed preflight), migration v1→v2, render/verify dependency manifests (backend only).

**Major limitations**: see Documents 5–10.

---

## Document 2 — Module & Dependency Catalogue

| Module | File(s) | Responsibility | Production status |
|---|---|---|---|
| engine facade | `octavius-vcs\src\lib.rs` | `VcsEngine` open/load/save/graph/etc. | Production (desktop) |
| adapters | `adapter\*.rs` (17 + registry) | Candidate-project rule, validation gate | Gate only (§D5) |
| canonical | `canonical.rs` | UI-state strip + sorted-key hash | Production |
| dag / dag_index | `dag.rs`, `dag_index.rs` | Ancestors, graph view, derived page index | graph view prod; pagination/GC in-memory |
| diff | `diff\*.rs` | Model-level semantic diff (UI compare) | Production (compare cmd) |
| merge | `merge\*.rs` | 3-way engine | Production (combine/revert/cherry-pick) |
| operations | `operations\*.rs` | High-level ops | Production |
| repository | `repository\*.rs` | Refs manifest, projections, reflog, safety, milestones, secure path, reader | Production |
| objects (+chunked) | `objects*.rs` | Snapshots/chunks/commits | Production (chunk fallback legacy observed) |
| transaction | `transaction\*.rs` | Journal protocol, recovery, staged publication | Production (partial protocol) |
| maintenance | `maintenance\*.rs` | GC, integrity, leases | Production (GC real + dry-run) |
| migration | `migration\*.rs` | v1→v2 | Implemented; not auto-run |
| relationships | `relationships\*.rs` | Dual projections, closure validation, composite keyframes | Production (inside merge + gate) |
| bin | `vcs_cli.rs`, `scale_bench.rs` | Dev CLI (hardcoded path `apps\desktop\src-tauri`, id `197ed709-…`), bench (not acceptance) | Not public API |
| schema | `schema\*.rs` | Advisory property manifests; `validation.rs` unused | Tests only |

Dependents: desktop `commands\vcs.rs`, `state\core.rs`; `octavius-app` does **not** reference octavius-vcs; editor-ui talks only via IPC strings.

---

## Document 3 — Data Model & Storage

**Repository layout** (`<project_dir>\.octavius-vcs\`):
`repository.json` (authoritative metadata, `repo_schema_version`), `refs.json` (**authoritative** refs: head, branches, milestone map, safety map, monotonic `generation`, I15 invariant: head is exactly one of branch/detached), `HEAD`, `refs/heads/*` (+`.meta.json`), `refs/milestones/*`, `refs/safety/*` — all **derived projections**, deleted-and-rewritten by `RefsManifest::save`/`sync_projections`. `objects/commits/<2hex>/<62hex>.json` (canonical CommitPayload bytes; id = SHA-256 of them), `objects/snapshots/<2hex>/<hash>.snap` (legacy; read fallback does NOT re-verify payload hash), `objects/snapshot-manifests/<snapshot_hash>.json` + `objects/chunks/<2hex>/<62hex>.chunk` (chunk per **top-level JSON key**, gzip, SHA-256 addressed, dedup across snapshots, manifest→chunks reverified on read; identity = content hash, not CDC/fixed-size), `objects/dag-index.json` (derived cache; never trusted; rebuilt on any inconsistency; dry-run builds in-memory only), `metadata/summaries/*`, `thumbnails/*` (unsanitized, unverified), `transactions/<id>.json` + `<id>.events.jsonl` (journal), `leases/<id>.json`, `migrations/schema/v1_to_v2.json`, `lock` (OS lock, diagnostic JSON, no timeout, no stale-break). Backup for migration goes **outside** the root: `.octavius-vcs.bak-<ts>`.

**Key structures**: `CommitObject{id, parents, snapshot_id, created_at, message, author, project_schema_version,…}` (identity includes `created_at` → identical content different time = different id), `CommitPayload` canonicalization (sort keys, compact), `SnapshotObject` (uncompressed-content SHA-256 identity; legacy path skips `format`/`schema_version` check), `SnapshotManifest{entries strictly key-sorted, format "octavius.snapshot-manifest" v1}`, `CommitSummary`, `BranchRef`, `MilestoneRef{protected}`, `SafetyRef{expires_at — never enforced}`, `ReflogEntry` (JSONL, not hash-chained, not a GC root), `TransactionIntent` (immutable, **no status**), `TransactionEvent{seq, kind}` (append-only, `sync_data` per event), `TransactionView` (fold: terminal = Committed/RolledBack; Conflict/RecoveryRequired block mutations), `RefsManifest` with `generation` (monotonicity enforced only when caller passes `expected_generation`).

**Identity**: commit id = SHA-256(canonical CommitPayload bytes); snapshot id = SHA-256(uncompressed canonical Project JSON). Both depend on f64 serde formatting of millisecond fields — no rational-time canonicalization of project content. **Zstd is declared but fake** (enum maps to gzip both ways; no `zstd` in Cargo.lock).

**Time**: `Sequence.timebase` rational (exact equality merge only); `TimeRange`, fps, durations, markers, keyframe spacing are **f64 milliseconds/fps**; `Tick` exists in octavius-core but is **never used by merge**; ordering decisions use IDs, not time. One-frame edits are representable (f64 ms) but snapshot identity is float-formatted, and per-keyframe merge granularity doesn't exist (whole track JSON merges as one unit).

**Media**: **no media bytes in the VCS store.** Only `asset_id`, `native_path`, `source_url`, `provenance.sha256` references, and advisory render manifests. Snapshots are project structure only.

**Verification on read**: commits (primary path hash-verified; **legacy fallback accepts matching `.id` without payload re-hash**), snapshots (full re-hash), chunked snapshots (per-chunk SHA-256 + sizes + totals + end-to-end reassembly hash), summaries (id only), thumbnails (none).

---

## Document 4 — Operation & API Reference (selected, real signatures)

Entry points (`octavius_vcs::{VcsEngine, VcsOperations, …}`):
- `VcsEngine::open_or_init(project_dir, project_id) -> io::Result<Self>` — calls `Repository::open_or_init` then **swallows** recovery failure (`let _ = …`, lib.rs:80).
- `save_version(&self, project, message, author, thumbnail_bytes) -> io::Result<SaveVersionResult>` — lock → `check_recovery_required` → `validate_publication_gate` → canonicalize → **exact HEAD-snapshot dedup only** → `TransactionManager::begin(SaveVersion)` → chunked write (silent fallback to legacy) → commit/summary → `update_branch_head` (refs gen+1, reflog) → direct `atomic_write` of working file → `Committed` event. **No dedup vs other branches; no empty-commit suppression; failures after begin leave Pending journal.**
- `save_candidate_version` — production code, **no in-repo production caller** (desktop never calls it).
- `switch_branch(&self, target_branch_id) -> io::Result<Option<Project>>` — lock, dirty-tree refusal (hash vs snapshot id), pre-validate target, journaled staging swap.
- `rollback_branch(&self, branch_id, target_commit_id) -> io::Result<Project>` — **ordering defect** (see R-1).
- `combine_branches(&self, source_commit_id, resolutions: Option<&ConflictResolutionMap>, expected_head_commit_id: Option<&str>)` — fail-closed unique merge-base; stale guard → `WouldBlock`; `Conflict` = nothing published; resolutions → `resolve_merge_conflicts` (internal re-merge; **no gate, no staleness check inside**) → else `save_merge_commit`.
- `revert_commit` / `cherry_pick` — first-parent semantics; revert requires reachable source, cherry-pick refuses incorporated source; same stale guard; single-parent delta commits.
- `restore_version(commit_id, create_new_version)` — `false`: direct `atomic_write`, **no transaction**, canonicalize failure swallowed; `true`: delegates to `save_version`.
- `preview_version`, `compare_versions`, `get_graph_view`, `list_versions`, `history_page(anchor, offset, limit)` (derived index, validated against refs), milestones CRUD, `create_milestone` (**no commit validation**), `rollback_branch`, `verify_integrity`, `migrate_v1_to_v2`.
- `VcsOperations::validate_publication_gate(project) -> io::Result<()>` (pub but not re-exported at crate root) — relationships closure + `registry.validate_all`, blocks on `Error|Fatal`. Called by save/combine/delta only.

Desktop command surface (23 commands, all registered in `app.rs:122-144`): full table in §8. Error channels split: plain `String` errors for commands 1–18, typed `{category, message}` `VcsCommandError` (`stale_head|conflict_rejected|invalid_operation|not_found|permission_denied|internal`) for commands 19–23.

**Correct call sequences** (current reality, not aspiration):
- Save: `engine.save_version(&project, Some(msg), None, thumb)` → desktop wraps, syncs `saved_revision`, emits `octavius://vcs-changed`.
- Merge: `engine.combine_branches(src, Some(&map), Some(&expected))`. Map keys are conflict ids; values `"ours"|"theirs"`. **Scope limits apply** (see §6). On `Conflict` UI shows ours/theirs chooser; partial project is dropped by the TS client.
- Recover: `VcsEngine::open_or_init` → `recover_interrupted_transactions`; `check_recovery_required` fails closed for Conflict/RecoveryRequired; explicit `abandon_conflict`/`resolve_conflict` paths exist but are not exposed as Tauri commands.

---

## Document 5 — Adapter & Property Ownership Catalogue

17 adapters registered by `create_core_subsystem_registry()` (mod.rs:81); all declare `CapabilitySet::all()`. Registry enforces single schema-path ownership atomically at registration (120 paths).

The critical audit result — **production connectivity**:

| Adapter | Owned paths (count) | Merge policy | Deletion in `write()` | Prod role |
|---|---|---|---|---|
| project | project.id/name/version/root_sequence_id/background/view_timeline (6) | 3-way scalar | impossible (no clear) | gate only |
| sequence | sequence.* (7) | presence keyed-map; **ours-delete vs theirs-modify ⇒ modifier dropped** | retain-prune honored | gate only |
| track | track.* (7) | presence + `merge_sequence` clip_ids; same asymmetry | retain-prune honored | gate only |
| clip | clip.* (9, schema lies: `clip.source.*` vs model `trim`) | presence 3-way; details untouched | retain-prune honored | gate only |
| clip-transform | 15 (transform/details speed·volume·muted/label/link) | scalar + presence-aware modifier-kept | keys undeletable (null unsupported) | gate only |
| effect | applied_effects/effect_ids/project.effects (3) | `merge_effect_stack`/`merge_effects_map`; ids rebuilt | replacement honored; corrupt `project_effects` → `{}` **silently wipes definitions** | gate only |
| keyframe | keyframes_by_clip/keyframe_ids/project.keyframes (3) | whole-track presence; keyframe_ids ours-verbatim (opaque) | whole-map replacement | gate only |
| mask | masks/maskAssets/rotoscope (7) | `merge_mask_bag`/rotoscope; modifier kept | insert-only detail keys (no mask deletion) | gate only |
| transition | project.transitions + clip.details.transition (2) | keyed-map | **insert-only — deletions unwritable** | gate only |
| audio | fadeInMs/fadeOutMs (2) | JSON presence | null removes key | gate only |
| caption | project.captions (1) | keyed-map | **insert-only — deletions unwritable** | gate only |
| text | text/fontFamily/fontUrl (3) | JSON presence | null removes key | gate only |
| color-grading | enabled/params (2) | presence leaf | params unchecked at write | gate only |
| media | media_assets + 13 (14) | **contract-only stub: `ours.clone()`, no conflict ever** | whole-list replacement; silent drop of unparseable entries | gate only |
| markers | timeline_markers + 7 (8) | **stub** | whole-list replacement | gate only |
| fonts | project.fonts + 5 (6) | **stub** | whole-list replacement | gate only |
| library | folders/uploads + 23 (25) | **stub** | wholesale replacement | gate only |

**Production wiring**: *only* `SubsystemAdapter::validate` is consumed — by `validate_publication_gate` (via `registry.validate_all`) and inside `write_candidate`. Registry `merge`/`plan_restore`/`read`/`diff`/`dependencies` have **zero production callers**; adapter `merge()` is duplicated/divergent from the central engine and unused. `write_candidate`/`save_candidate_version` is production code with no in-repo caller. The central engine (`merge::*`) is authoritative and does not call adapters at all.

Other audit findings: two parallel change taxonomies (`ChangeKind` vs `ChangeType`); `diff::diff_projects` (used by compare command) is fully separate from adapters; silent entry-drops in `to_vec`-style parsers (media/markers/fonts/library/effect `unwrap_or_default`s); `schema::validation` + `schema::manifest` are advisory-only and never called; `PropertySchema::temporal` is decorative; many "unsupported" conflict scopes are unreachable-by-design; `SubsystemId::MARKER` ("marker") vs `MARKERS` ("markers") dead const; `ValueType::String` misdeclaration for media_assets; unknown typed-struct fields dropped on round-trip (Transition/MediaAsset/TimelineMarker/FontData/ProjectFolder/UploadedFile); persist-nowhere fields (`canvas`, `project.markers`) ignored; ColorGrading merge silently defaults absent enabled→false/params→`{}`.

---

## Document 6 — Merge & Conflict Engine Specification

**Merge-base (production)**: `merge::merge_base::find_unique_merge_base` — intersection of inclusive ancestor sets, MCA filter, lexicographic order; **1 MCA ⇒ Unique; >1 ⇒ `AmbiguousMergeBase` ⇒ combine aborts with `InvalidInput` before any read; 0 ⇒ `UnrelatedHistories` ⇒ abort. No recursive MCA, no tie-break.** (The other implementation, `dag.rs::find_lca`, tie-breaks by generation/id but is used only by `find_merge_base`, which has no production caller; `scale_bench` uses it.)

**Conflict kinds (8)**: `ScalarDivergence, ModifiedDeleted, OrderConflict, OrderAmbiguous, DanglingReference, DuplicateOrderEntry, UnsupportedSubsystem, TemporalKindMismatch`.
Producers in production code: ScalarDivergence ✔ pervasive; ModifiedDeleted ✔ (presence.rs, json_object, keyed maps, effects, projection.rs, keyframes); OrderConflict ✔ (ordering cycles, effect-stack double-reorder); OrderAmbiguous ✔ (anchor-slot collision); DanglingReference ✔ (projection concurrent moves; clean-merge closure failure); **DuplicateOrderEntry — never produced**; **UnsupportedSubsystem — never produced**; **TemporalKindMismatch — produced only inside `schema::validation::check_temporal_merge_conflict`, which has zero callers** (test-only).

**Resolution scope** (`resolve_scope.rs`): applyable arms exist for `project.*` (captions/effects/keyframes flat-keyed set/remove, transitions typed, name, root_sequence_id, assets/markers/background whole-bag, global_grading enabled/params[/dotted subkey] via `json_path`), `sequence.{whole,name,duration,fps}`, `folder.{whole,name}`, `upload.{whole,file_name}`, `font.{whole,name}`, `media_asset.{whole,name}`, `timeline_marker.{whole,label,time_ms}`, `ui.markIn/markOut`, 13 explicit Item-16 refusals (clip_type|keyframe_ids|metadata|is_merged|merged_clip_data|source_fps|source_duration|insertion_in|insertion_out, track.hidden|paired_track_id|track_type|group → **always Unsupported**, even for whole clip/track fallback). Everything else → `UnsupportedResolutionScope` → combine errors **before publication** (nothing published, refs unchanged).

**Legality** (`resolution.rs`): `ConflictResolutionMap` can only express ours/theirs ⇒ `Order`, `TakeValue`, `AcceptDeletion`, `Resurrect` are unreachable; any user resolution of `OrderConflict`/`OrderAmbiguous` is `IllegalResolution`. `is_legal_resolution` has no rule for `DuplicateOrderEntry` (harmless—unproduced).

**Publication blocking**: three layers — combine refuses Conflicted output without full resolution map; resolution failure ⇒ `InvalidData`, refs untouched; `save_merge_commit`/`save_delta_commit` re-check `validate_publication_gate`. Missing/insufficient resolutions publish nothing, by design.

**Accumulation**: all conflicts land in one vector (no early return), sorted by `conflict_order_key` (rank, entity_type, entity_id, path, kind, occurrence). **Latent defect (code-verified)**: `MergeConflict.id` excludes `path` and `occurrence` is hard-coded 1 ⇒ two divergent scalar keys on the same entity produce **identical ids** ⇒ `validate_resolution_completeness` trips `DuplicateResolution` (mis-named check) ⇒ multi-scalar divergence on one clip/bag is **unresolvable** (fail-closed, no exit). No test covers this; UNVERIFIED at runtime.

**Time**: rational timebase merged only by equality; fps↔timebase not coerced; all other merges f64; `Tick` unused; ordering decisions are ID-anchored and `order_decisions`/`order_origin` are **dropped** at `three_way_merge` (never reach commits).

**Video-editing scenario matrix** (production path): different clips ✔; same clip/different props ✔ (per-key, caveat: identical-id multi-scalar bug); clip move + effects edit ✔ (disjoint domains; no single combined test — UNVERIFIED); same clip moved by both ✔ detection (`DanglingReference` clip.track_id), resolution fragile/untested; delete-vs-modify ✔ detection (entity omitted from merged map; modifier kept at bag level); effect stack both-add ✔ (ours-first ties; OrderConflict on double-reorder — unresolvable); transitions/captions/keyframes ✔ divergent-conflict; masks vs transform ✔ (different domains; no single combined test); media/marker/font/list merges work in engine but adapters are stubs; captions records opaque (whole-record unit); **per-keyframe granularity does not exist**.

---

## Document 7 — Transaction, Recovery & Integrity Specification

**Protocol as implemented** (diverges from the idealized §10.8 in the plan):
- `TransactionIntent` written once via `atomic_write` (fails if exists); **no status field**; `TransactionEvent` JSONL append with `sync_data`; **journal is the sole status authority**; leases pin objects (not journaled).
- `TransactionManager::begin` (production path; `begin_full` is dead code) creates **degenerate intents**: empty `target_project_hash`, `refs_target = refs_before`, `refs_generation_target = gen+1` ⇒ recovery Cases B/C (target completion) **can never fire**; recovery is effectively compensating-rollback-only.
- Windows `atomic_swap_working_file` is **remove-then-rename (non-atomic)**; the direct working-file writes used by save/combine/delta/rollback bypass staging entirely; POSIX rename atomic; dir fsync POSIX-only, failures swallowed everywhere.
- `check_recovery_required` blocks mutations for Conflict/RecoveryRequired but **not Pending**; `recover_interrupted_transactions` errors swallowed at open.
- Generation is bumped **twice** in rollback_branch (+2) while intent says gen+1 ⇒ crash ⇒ falls into "unexpected generation discrepancy ⇒ Conflict" path, not Case C.
- `TransactionStatus`: Pending, Committed, RolledBack, Conflict, RecoveryRequired. `Resolved`/`Abandoned` fold to Committed/RolledBack. `Conflict|RecoveryRequired` block mutations via `check_recovery_required`.

**Crash-safety matrix (evidence summary, not a claim of safety):**

| Phase | save/combine/delta | switch_branch | rollback_branch |
|---|---|---|---|
| before staging | journal Pending; objects written first (recoverable by Case A) | staging path | as above |
| during staging | n/a (direct atomic_write) | write_staging verifies SHA-256, retains on Conflict | n/a |
| step-8/9 boundary | refs bumped before Committed event; working file atomic_write last | set_head_branch → swap | refs bumped (+2), then validation |
| on Conflict | staging retained, mutations locked out | same | stuck Pending; never compensated |
| process kill tests | subprocess b1–b11 **synthetic intents only** | subprocess b6–b11 cover boundaries | **none** — no test kills rollback_branch |
| physical power loss | NOT CLAIMED anywhere; Windows swap makes it unsound | same | same |

**R-1 (verified in source)**: `operations\history.rs:50–118` — `begin` (journal) at :62–69 → safety ref registered + `manifest.save` gen+1 at :79–93 → `update_branch_head` gen+2 + reflog at :96 → **only then** `read_commit(target)` at :98 and `decode_project` at :100. Bogus target ⇒ dangling branch pointer + reflog entry + safety pin of old head, transaction left Pending, working file untouched, no compensation. `update_branch_head` performs no existence check anywhere (used by all ops). **Not remediated; C-2 (safety-ref erasure) and C-1 (chunk-GC 62/64-hex sweep) were remediated and are source-verified only.** Stage 4R requires an independent re-audit that has not happened.

**MF-1 (verified)**: `create_milestone_with_tags` (`repository\milestones.rs:20–58`) never validates `commit_id` (no hex shape, no existence, no object check); contrast `create_safety_ref` which does check existence. Consequence: dangling milestones; GC roots abort with "unreadable" or milestones pin nothing; milestone immutability/GC tests pass with a fabricated fake commit id (`storage\reference_lifecycle.rs`).

**GC root set**: branch heads, detached HEAD, milestones, safety refs (magnitude: `refs.json::safety` + projections; **`expires_at` never enforced**), unexpired leases, active transactions (`intent.before/target.head_commit` + `target_project_hash`), plus commit→snapshot pinning with fail-closed abort on unreadable reachable commit; manifests of surviving snapshots unreadable ⇒ abort before deletion. Dry-run = observational (in-memory index, no deletes, no lease pruning); real GC may write `dag-index.json`. Chunks protected only via reachable manifests; **comment-vs-code gap** (module doc claims full-manifest protection; code honors grace-period on unreachable manifests but deletes their chunks) — UNVERIFIED at runtime. Sweep deletes are `let _ =`-swallowed; ordering/lock are the safety model; no rollback of deletions.

**Threat model notes**: no schema-version gate on commit fallback read; no `format` checks on `.snap` reads; legacy commit fallback skips payload re-hash; `MAX_RECURSION_DEPTH` declared, never used; thumbnails unsanitized/unverified; `snapshot_path`/`commit_path` join unvalidated strings (internal callers pass hex); write_thumbnail bypasses all protection; milestone/branch `create` accept unvalidated ids; `vcs_cli.rs` has hardcoded absolute path + id and panics on missing args; `scale_bench.rs` unwraps on empty fixtures; no symlink escape on the read paths (secure_path covers reads; writes only via `atomic_write` with parent-dir creation — write-side containment is NOT enforced for thumbnails/snapshots).

---

## Document 8 — Editor, Native Runtime & UI Integration Map

**23 commands** (`commands\vcs.rs`), registered unconditionally in `app.rs`; DTOs flat (snake_case args); errors: 1–18 `String`, 19–23 typed `VcsCommandError`.

**UI-to-backend matrix (actual)**:

| UI feature | Component | Invoke | Verdict |
|---|---|---|---|
| Save (Ctrl+S / button / dialog) | navbar.tsx, save-version-dialog.tsx | `octavius_vcs_save_version` (+canvas JPEG thumb) | Connected; per-process `saved_revision` tracking only |
| History workspace modal | history-workspace-modal.tsx | get_graph, list_versions, get_current_state | Connected; **mock chrome** (hardcoded "CAPTION MEIN", badge fallbacks `|| 3`, date "Mar 23, 2026", "Director Cut", "cartesia_audio_2026-03-23", "PROTECTED" always) |
| History graph | inline 2-lane SVG (alternative `history-graph-tab.tsx` fully built but **dead code, zero imports**) | get_graph | Connected (degraded UI); DAG >2 lanes broken |
| Compare | history-compare-tab.tsx | `octavius_vcs_compare_versions` | Connected; renders clips+tracks only; transition/caption/keyframe/marker/dependency diffs types exist but **not rendered**; errors swallowed (console only) |
| Restore | modal buttons | `octavius_vcs_restore_version` | Connected; **no confirmation**; mislabeled "Revert" |
| Preview past version | modal | `octavius_vcs_preview_version` | Connected (hydrates live editor — no guard) |
| Switch branch | modal branches tab | `octavius_vcs_switch_branch` | Connected; null-result path is silent |
| Create branch | create-branch-dialog.tsx | `octavius_vcs_create_branch` | Connected |
| Rollback | modal "Rollback" + confirm | `octavius_vcs_rollback_branch` | Connected |
| Combine | combine-dialog.tsx | `octavius_vcs_combine_branches` | Connected; **renders nonexistent `c.description` (Rust field is `message`)** ⇒ conflict rows show empty line; `partial_project` dropped; DTO mismatch (TS `description`/`detail`/`our_value` vs Rust `path`/`kind`/`side`/`ours_value`) |
| Milestones | modal milestones tab + create prompt | `octavius_vcs_create_milestone` | Connected (name-only list from graph `nodes[].milestones: string[]`; **always "PROTECTED"**); **delete milestone: backend command + client method exist, no UI call site**; `list_milestones` Phase-4 command unused |
| Recovery | recovery-dialog.tsx (mounted by editor.tsx ×3) | scan/recover/discard | Connected (Recover removes file from disk) |
| Autosave | navbar 5-s poll | trigger_recovery_snapshot | Connected; in-memory + local file only (`<assets_base>/Recovery/...`), not a VCS artifact |
| Historical export | — | `octavius_vcs_historical_export` | Backend+client exist; **only referenced by two dead tabs** ⇒ effectively unavailable |
| Revert-commit | — | `octavius_vcs_revert_commit` | **Backend only** (Phase-4 typed taxonomy; no TS client method) |
| Cherry-pick | button fires notice-only placeholder | `octavius_vcs_cherry_pick` | **Backend only** |
| render/verify manifests | — | `octavius_vcs_render_dependency_manifest` / `verify_render_dependencies` | **Backend only**; zero UI; not used by export pipeline either |
| delete_milestone / list_milestones / delta responses | — | — | No UI |

`native-vcs-contract.test.ts` covers only off-shell safe defaults with **mocked transport**. No test anywhere invokes a real `octavius_vcs_*` command from TS or Rust (two src-tauri unit tests cover only `map_vcs_err` classification). Hand-maintained TS interfaces diverge from Rust DTOs (MergeConflict proven; VcsStateReport etc. match).

**Hydration path** (all VCS gestures): command → `hydrate_and_broadcast` → `store.replace_project` → `invalidate_render_caches` → `sync_project_assets` → emit `octavius://vcs-changed` → TS `listenNativeEvent` re-dispatches DOM `octavius-vcs-changed` → `native-authority-hydrate.ts::hydrateFromNativeProject` → `LOAD_PROJECT` + engine-store reset + clock sync. **Two sources of truth coexist** (native snapshot vs TS store); the TS side is a projection.

---

## Document 9 — Test Coverage & Verification

- 88 test files under `tests\`; **454 `#[test]` + 14 inline = 468 static count**; zero `#[ignore]`; no benches, proptest, or fuzz; only dev-dep `tempfile`. Crash/subprocess tests exist (pre-publication b1–b5, post b6–b11, migration b1–b11) but **exercise the recovery engine with synthetic intents — no real operation (save/combine/rollback/restore) is ever killed mid-flight**, and no test asserts rollback_branch target-validation-before-ref-writes.
- Strong areas: publication gate (clean/resolved/fail-closed), delete-vs-modify across all adapters, chunked snapshot tamper/missing-chunk fail-closed, DAG-index corruption rebuild, dry-run GC observational, GC protection (milestones/safety/detached/active-txn/merge-parents), journal integrity, input hardening, adapter batteries (round-trip + gate), migration crash matrix.
- Missing/flagged: rejected-rollback integrity (**zero tests**), milestone target validation (MF-1), safety-ref `expires_at` enforcement (untested **and unimplemented** in GC roots), combine ambiguous-base refusal at engine level (Phase-4 audit open item), resolution-scope coverage beyond caption/grading/font, corrupt-manifest dry-run behavior (Stage 4R open), cross-process stress (one race test), no Svelte/playwright/IPC end-to-end VCS journey, no CI wiring (`bridge-wiring-gate.yml`, `canonical-parity.yml` reference no `-p octavius-vcs`).
- **Nothing proves the suite passes at HEAD `184ce970`**; the only log files on disk cover `octavius-playback` (mixed pass/fail). Doc "694/0" and "699" are UNVERIFIED historical claims.

---

## Document 10 — Defect & Capability Ledger

**Critical/High (confirmed in current source)**
1. **R-1** — rejected `rollback_branch` corrupts refs/reflog/manifest generation before erroring (ordering: journal → safety+manifest → ref move → **then** target read). Data-integrity/UX-blocking. No compensation. **Fix = reorder or pre-validate; requires authorization.**
2. **Rejected/unsafe working-file protocol** — save/combine/delta/rollback write the live working file via bare `atomic_write` *after* publication, with failures swallowed; on Windows `atomic_swap_working_file` is remove-then-rename (data-loss window).
3. **Duplicate conflict-id defect** — multi-scalar divergence on one entity is unresolvable ⇒ publication dead-end (fail-closed but no exit; Order* resolutions unreachable via production map).
4. **ConflictResolutionMap is ours/theirs only** — `OrderConflict`, `OrderAmbiguous`, `AcceptDeletion`, `Resurrect`, `TakeValue` are unexpressible ⇒ known unresolvable classes (effect-stack double-move, same-anchor concurrent inserts, track-move-vs-delete).

**Medium**
5. **MF-1** — `create_milestone` accepts any commit_id (verified; docs classify Low, deferred).
6. **Safety-ref `expires_at` never enforced** (store-only; rollback pins forever; `delete_safety_ref` unguarded).
7. **Legacy commit-read fallback** skips payload verification; **`.snap` read** checks no format/schema_version; thumbnails unverified/traversable.
8. **Zstd codec is fake** (gzip under both labels; docs claim zstd).
9. **GC sweep vs unreachable-but-grace-kept manifests can orphan their chunks** (comment/code divergence; UNVERIFIED at runtime).
10. **Adapter merge/restore/dependency dispatchers have zero production callers**; Media/Markers/Fonts/Library adapters are ours-wins stubs; production depends on `validate_all` only.
11. **Docs claim vs reality** (694/699 tests; GC "protects all live data" claim invalidated by C-1/C-2 REOPENING; Stage 4R remediation not independently re-audited).
12. **Silent swallows in production paths** (`recover … let _ =`, `sync_data`/dir-sync ignored, `update_branch_head` unvalidated target, `begin_full` dead code, `RestoreVersion|CreateBranch|CreateMilestone|DeleteMilestone` journal types unreachable).

**Low/Informational**: `MAX_RECURSION_DEPTH` dead; manifest `value_type: String` on media_assets; `MARKER` unused id; mojibake; `vcs_cli` hardcoded path; `scale_bench` panics; `diff` unwrap on duplicated effect ids; two change taxonomies; `ExtractProjectEdges` exported-unused; `order_decisions` computed-then-dropped; `graph view` node lanes >2 broken in UI; milestone masks `CommitSummary.author` hardcoded "You".

**Capability matrix (selected — full classification)**

| Capability | Backend | Storage | Native | UI | Tests | Overall |
|---|---|---|---|---|---|---|
| save version | ✅ | ✅ | ✅ | ✅ | ✅ | Implemented + production-connected |
| switch branch | ✅ | ✅ | ✅ | ✅ | ✅ | Connected (dirty-tree safe) |
| restore (in-place) | ✅ | ✅ | ✅ | ✅ (no confirm) | ✅ | Connected |
| restore (new version) | ✅ | ✅ | ✅ | ✅ | ✅ | Connected |
| combine/merge | ✅ (fail-closed) | ✅ | ✅ | ✅ (DTO bug) | ✅ | Connected (resolution-limited) |
| revert commit | ✅ | ✅ | ✅ | ❌ | ✅ | Implemented, **not production-connected (UI)** |
| cherry-pick | ✅ | ✅ | ✅ | ❌ (placeholder) | ✅ | Not production-connected |
| rollback branch | ⚠️ R-1 | ✅ | ✅ | ✅ | ⚠️ (no rollback crash test) | Connected with confirmed defect |
| milestones create/protected | ⚠️ MF-1 | ✅ | ✅ | ✅ | ✅ | Partial (no target validation) |
| milestone delete | ✅ | ✅ | ✅ | ❌ | ✅ | Not production-connected |
| GC dry-run | ✅ | ✅ | ✅ (via VcsMaintenance, no Tauri cmd!) | ❌ | ✅ | Engine-only, observational |
| GC real | ✅ | ⚠️ C-1 class fixed (src) | same (no command) | ❌ | ✅ | Engine-only; runtime UNVERIFIED |
| migration v1→v2 | ✅ | ✅ | ❌ (no command; open() refuses) | ❌ | ✅ (crash matrix) | Partial |
| verify integrity | ✅ | ✅ | ❌ (no Tauri cmd) | ❌ | ✅ | Engine-only |
| render/verify manifests | ✅ | n/a | ✅ | ❌ | ✅ | Backend only |
| recovery scan/recover | ✅ (format) | ✅ | ✅ | ✅ | ⚠️ | Connected |
| detached HEAD | model only | ✅ | ❌ | ❌ | ✅ | Storage-only |
| branch delete/rename | ❌ | ❌ | ❌ | ❌ | — | Not implemented |
| history pagination UI | ✅ engine | ✅ | ✅ (`history_page`) | ❌ | ✅ | Not connected |
| adapter diff/merge/restore APIs | ✅ | — | ❌ | ❌ | ✅ | Implemented, **not production-connected** |
| multi-keyframe merge | ❌ (whole-track only) | — | — | — | ✅ | Partially implemented |

---

## Document 11 — Future Development Readiness

**S1 Integrity blockers** (must precede acceptance): R-1 ordering; crash tests that kill real `rollback_branch`/`save_version` mid-flight; gate + `expected_head` enforcement inside `resolve_merge_conflicts`; working-file protocol (staged writes, no silent swallow); MF-1 validation; safety-ref expiry semantics (or remove `expires_at`); legacy read fallbacks re-verified (hash or refuse).

**S2 Architectural blockers**: dual merge implementations unified; path-inclusive conflict ids + `occurrence` counters; `ConflictResolutionMap` extended (Order/AcceptDeletion/Resurrect/TakeValue) or resolution scopes closed honestly; migration marker vs journal unified; `TransactionIntent` degeneracy fixed (real target hashes); GC grace-vs-manifest policy made coherent; adapter dispatchers either wired into production merge or retired in favor of the central engine (fundamental design decision outstanding); `zstd` real or removed.

**S3 Integration gaps**: wire revert/cherry-pick/milestone-delete/list_milestones/render-manifest/verify-manifest/historical-export into UI and Tauri (they exist!); verify command-layer behavior (only 2 src-tauri tests exist); TS/Rust DTO parity check (MergeConflict proven broken); frontend VCS contract tests against real backend; `getGraph`/DAG >2 lanes; `CommitSummary.author` real identity.

**S4 Missing user-facing capabilities**: commit deletion/branch delete/rename, proper compare (transitions/captions/keyframes/markers/dependencies not rendered), milestone delete, restore/preview confirmations, progress/diagnostics, viewport-safe hydration notices, off-shell behavior docs.

**S5 Scale**: benchmark suite re-validation after storage changes (docs flag invalidation); `CommitDag::load_from_repo` O(N) per merge vs dag_index; full-file reads in GC/index rebuild; 5,000-clip behavior exists only in `scale_bench.rs` (not acceptance).

**S6 Operational maturity**: GC/verify/migrate/lease visibility (no Tauri commands at all); repo doctor command; telemetry/diagnostic export; backup/restore UX for `.octavius-vcs.bak-*`; recovery UX clarity.

**S7 Production acceptance evidence still required**: re-run VCS suite at a pinned commit and publish the log; independent re-audit of Stage 4R (R-1 remains open by that audit's own admission); cross-process/power-loss evidence or explicit limitation statement; UI E2E (playwright) with real engine; signing/CI gating; user-facing runbook.

---

## Document 12 — Diagrams (as implemented today)

```mermaid
flowchart TB
  UI[editor-ui HistoryWorkspaceModal / Navbar / RecoveryDialog<br/>native-vcs-client.ts] -->|invokeNative, 60s timeout| IPC[Tauri commands<br/>apps/desktop/src-tauri/src/commands/vcs.rs]
  IPC -->|ensure_vcs_engine| State[AppState Mutex of Option of VcsEngine<br/>state/core.rs]
  IPC -->|hydrate_and_broadcast| Store[editor store replace_project]
  State --> Engine[VcsEngine lib.rs]
  Engine --> Ops[operations: save / branch / combine / delta_apply / history]
  Ops --> Tx[TransactionManager + RecoveryEngine<br/>transaction/]
  Ops --> Merge[merge::* three_way_merge<br/>find_unique_merge_base]
  Merge --> Rel[relationships: projections + closure validation]
  Ops --> Repo[repository/ refs.json + projections]
  Repo --> Obj[objects / objects_chunked]
  Obj --> FS[(.octavius-vcs on disk)]
  Engine -.gate.-> Reg[adapter registry validate_all]
  IPC -->|emit octavius://vcs-changed| UI
```

```mermaid
sequenceDiagram
  participant U as User
  participant UI as HistoryWorkspaceModal
  participant TS as native-vcs-client
  participant Tauri as Tauri command
  participant Eng as VcsEngine
  participant FS as .octavius-vcs
  U->>UI: Save Version
  UI->>TS: saveVersion({message, thumbnailBase64})
  TS->>Tauri: octavius_vcs_save_version
  Tauri->>Tauri: atomic_write .octavius + decode thumb
  Tauri->>Eng: save_version(&project, msg, author, thumb)
  Eng->>Eng: RepoLock and check_recovery_required and validate_publication_gate
  Eng->>Eng: canonicalize (UI-state strip + sort) and sha256
  Eng->>Eng: HEAD-dedup check
  Eng->>FS: begin txn (intent + Pending event)
  Eng->>FS: write chunks (manifest last) then commit then summary
  Eng->>FS: update_branch_head (refs.json gen+1, projections, reflog)
  Eng->>FS: atomic_write working file
  Eng->>FS: Committed event
  Eng-->>Tauri: SaveVersionResult
  Tauri->>Tauri: saved_revision=rev and emit octavius://vcs-changed
  Tauri-->>TS: {commit_id, is_new, summary}
  TS-->>UI: refreshData()
```

```mermaid
flowchart LR
  subgraph Repo[.octavius-vcs]
    refs[refs.json AUTHORITATIVE<br/>head / branches / milestones / safety / generation] -->|sync_projections| head[HEAD + refs/heads/* + *.meta.json]
    head -.derived.-> refs
    commits[objects/commits/xx/62hex.json] --> mani[objects/snapshot-manifests/*.json]
    mani --> chunks[objects/chunks/xx/62hex.chunk gzip]
    snaps[objects/snapshots/*.snap legacy]
    idx[objects/dag-index.json DERIVED never trusted]
    tx[transactions/*.json + *.events.jsonl]
    leases[leases/*.json]
    reflog[reflog/heads/* JSONL no chaining]
  end
```

```mermaid
stateDiagram-v2
  [*] --> Pending : intent + Pending event (sync_data)
  Pending --> Committed : Committed event (after refs move)
  Pending --> RolledBack : RecoveryEngine pre-step-8 / compensation
  Pending --> Conflict : step8-to-9 missing/invalid staging or gen discrepancy
  Pending --> RecoveryRequired : post-publication failure not compensable
  Conflict --> Committed : resolve_conflict (validated project)
  Conflict --> RolledBack : abandon_conflict (refs_before restore, gen+1)
  RecoveryRequired --> [*] : blocks all mutations
  Committed --> [*]
  RolledBack --> [*]
```

```mermaid
flowchart TB
  A[combine_branches] --> B[lock + recovery check + expected_head stale guard]
  B --> C[CommitDag::load_from_repo full scan]
  C --> D[find_unique_merge_base common ancestors MCA filter]
  D -->|1 MCA| E[three_way_merge]
  D -->|>1 MCA or none| X[abort InvalidInput before any read]
  E --> F[accumulate conflicts, zero early-return]
  F -->|clean| G[validate_project_relationships and conflict if violated]
  G --> H[save_merge_commit: gate then txn then 2-parent commit]
  F -->|conflicted plus map| R[resolve_merge_conflicts: completeness and legality and scope]
  R -->|ok| H
  R -->|fail| Y[Err - nothing published]
  F -->|conflicted without map| Z[CombineResult::Conflict - nothing published]
```

```mermaid
flowchart TB
  subgraph Editor
    M[Editor mutation] --> S[editor store LOAD_PROJECT]
    S --> H[Save gesture and save_version]
  end
  H --> V[canonical snapshot and commit in .octavius-vcs]
  V --> P[preview_version / restore_version / switch_branch]
  P --> Hyd[hydrate_and_broadcast: replace_project and caches invalidated and emit vcs-changed]
  Hyd --> S
```

---

## What is unknown / not proven
- Whether the full VCS suite passes at `184ce970` (no logs).
- Physical power-loss behavior (never implemented/claimed).
- Runtime manifestation of the duplicate-conflict-id defect and the GC unreachable-manifest/chunk gap (source-verified only).
- Whether any production system consumes `save_candidate_version`, adapter merges, `begin_full`, `extract_project_edges`, or the render-manifest verifier (no in-repo caller).
- Detached-HEAD creation path in production (data model + GC only).
- The "R-1" defect label's origin; the ordering defect itself is source-verified.
- Whether any user repositories exist that ran the reopened C-1/C-2.

## Closing statement
We built a real, fail-closed, transaction-journaled snapshot-DAG engine with a gated publication boundary and a genuinely careful storage layer — and then connected only a fraction of it to the product. The adapters are scaffolding behind one gate; half the merge conflict classes cannot be resolved by the UI's resolution map; rollback can corrupt a repository before it errors; milestones accept anything; the recovery protocol's target-completion path is dead code because `begin()` writes empty target hashes; the UI is half-wired with mock chrome; and not one end-to-end path from a click in the editor to a committed snapshot has been verified. The engine deserves acceptance only after S1 blockers close and an independent re-audit happens; until then, production use should be limited to explicitly acknowledged save/restore flows with backups.

**Acceptance checklist (investigation terms)**
- [x] Complete VCS source boundary discovered
- [x] Dependent crates and packages identified
- [x] All registered adapters inspected
- [x] All major data structures inspected
- [x] Public VCS operations catalogued
- [x] Production call paths distinguished from test-only paths
- [x] Merge and conflict logic reconstructed
- [x] Storage and chunking reconstructed
- [x] Transaction and recovery logic reconstructed
- [x] GC and reference lifecycle reconstructed
- [x] Editor model integration traced
- [x] Native command integration traced
- [x] Frontend and UI integration traced
- [x] Known defects checked against current source (R-1 open, MF-1 open, C-1/C-2 source-fixed)
- [x] Implemented / partial / unwired / missing capabilities separated
- [ ] Test suite green at HEAD (not run)
- [ ] Independent re-audit of Stage 4R fixes (not performed)
- [ ] Physical power-loss evidence (does not exist)
