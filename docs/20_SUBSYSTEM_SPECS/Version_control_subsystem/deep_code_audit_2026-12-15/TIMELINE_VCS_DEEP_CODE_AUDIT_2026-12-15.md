# Octavius Timeline VCS — Deep Low-Level Code Audit

**Date:** 2026-12-15
**Type:** Read-only source audit (no code changed)
**Base commit:** `a6a608e7a` — **working tree**, not HEAD. `octavius-vcs` alone has 17 uncommitted files at audit time; re-verify `git status` before acting on any finding.
**Method:** Every file under `rust/engine/crates/octavius-vcs/src` read by cluster (storage/transactions, operations, merge/relationships, adapters/schema/diff, core/format/bridge/UI); load-bearing claims re-verified directly by grep/read; full crate test suite executed. Documentation was **not** trusted — several doc claims are stale (see §14).
**Companion evidence:** `cargo test -p octavius-vcs` → 81 binaries, **621 passed, 0 failed** (run twice, identical).

> **One-line summary:** A complete, heavily tested VCS engine exists in source and is **switched off in production**. The engine core (publication gate, journalled transactions, crash recovery, presence-based three-way merge) is strong; the failures are at the seams — kill-switches, four adapter merge stubs, unresolvable conflict classes, silent-ours corners, and a UI layer that fabricates what DTOs don't carry.

---

## 0. HEADLINE — The VCS is switched OFF in production

| Layer | Evidence |
|---|---|
| TypeScript bridge | `apps/editor-ui/src/features/editor/bridge/native-vcs-client.ts:29` `const VCS_ENABLED = false`; `invokeVcs()` (`:37`) returns `null` for **every** VCS command without calling native |
| Rust shell | `apps/desktop/src-tauri/src/state/core.rs:44-46` `VCS_ENABLED=false` except `#[cfg(all(test,feature="vcs-test"))]`; `ensure_vcs_engine()` (`state/core.rs:561-564`) errors `"Octavius built-in VCS is disabled in this build."` |
| Consequence | `getCurrentState()→null` ⇒ navbar Save-Version/History buttons never render (`navbar.tsx:398-458` gated on `vcsState`); Ctrl+S silently no-ops; recovery snapshot poller no-ops; **no `.octavius-vcs` repo is ever created in prod** |

---

## 1. Architecture map

```
Editor UI (TS) ──invoke──► native-vcs-client.ts ──Tauri IPC──► commands/vcs.rs (DTOs, persist+hydrate)
                                                                      │
Rust engine:  VcsEngine (octavius-vcs/src/lib.rs:115)
  ├─ operations/   save · save_candidate · branch/switch · combine · restore · rollback · revert/cherry-pick · render-manifest
  ├─ merge/        three_way_merge · presence · ordering/cycles · resolve_scope
  ├─ relationships/ validation (closure) · dual projections · keyframe tracks · edges
  ├─ adapter/      17 subsystem adapters + registry (132 owned schema paths)
  ├─ schema/       property schemas (authoritative per-adapter + advisory manifest universe)
  ├─ diff/         semantic diff engine (bypasses adapters)
  ├─ repository/   refs.json manifest+CAS · objects · reader · reflog · milestones · safety · secure_path
  ├─ transaction/  intent · journal (JSONL) · fold · staging/swap · recovery+compensation · conflict · OS lock
  ├─ maintenance/  GC · integrity · leases
  └─ migration/    v1→v2 runner + crash recovery
Domain model: octavius-core::Project   File format: octavius-format   Undo (separate!): octavius-core::history
```

Three different "histories" exist and must not be conflated:

| History | Where | Durable? |
|---|---|---|
| VCS commits | `.octavius-vcs/objects`, content-addressed | Yes (when enabled) |
| In-memory undo | `octavius-core/src/history.rs` (MAX_DEPTH=120, 64MiB cap) | No |
| TS autosave | localStorage `acs_project_v1` | Yes — **this is what actually persists work today** |

### Scale of the audited surface

- `octavius-vcs/src`: 122 files / 27,653 lines
- `octavius-vcs/tests`: 103 files / 21,019 lines

---

## 2. Domain model that gets versioned (`octavius-core/src/model.rs`)

`Project` (`:1126-1179`): `id, name, version:u32=2, rootSequenceId, sequences/tracks/clips:HashMap<String,_>, assets/effects/captions/keyframes/markers:HashMap<String,Value>` (**opaque JSON**), `transitions:HashMap<String,Transition>` (typed), `ui:UiState`, `uploads/folders/mediaAssets/fonts/timelineMarkers/sourceMarkers:Vec<_>`, `keyframesByClip:HashMap<String,Value>` (opaque at project level), `background, viewTimeline, globalGrading{enabled,params:Value}, masterVolume:f32`.

- `Clip` (`:113-176`): `display/trim:TimeRange{from,to:f64}`, `transform{f64×7, flipX/Y, anchorX/Y}`, `details:Value` (open bag: volume, fades, text, masks…), `appliedEffects:Vec<AppliedEffect>`, `effectIds/keyframeIds` (derived ID lists), rotoscope fields, recursive `mergedClipData`.
- `Track` (`:251-279`): `clipIds` is **authoritative membership**; `Clip.trackId` is a derived projection. Plus `pairedTrackId`, `track_type/group/format/solo`, track-level `appliedEffects`.
- `Sequence` (`:286-301`): `duration:f64(ms), fps:f64, canvas, trackIds (authoritative), background, timebase:Option<{num,den:u32}>, pixelAspect`.

### Time — three co-existing systems (critical)

1. **Persisted canonical = `f64` milliseconds** for all clip ranges, markers, keyframe times, durations, playhead. No ticks stored anywhere in the model. (So: timebase + tick math are rational/exact; clip ranges and keyframe times are **not**.)
2. **Rational frame rate**: `SequenceTimebase{u32,u32}` (`timebase.rs:7-10`, gcd-canonicalised) persisted beside `fps:f64`; rational wins when present. `Sequence::timebase()` derives from fps only via a 12-entry preset table (`timebase.rs:62-75`, tolerance 0.0005), else **fails closed** (`LegacyAmbiguousRate`). But legacy `FrameRate::from_f64` (`time.rs:140-159`) silently falls back to 24/1 — two divergent policies. Runtime `FrameRate{i64,i64}` defaults to 23.976 while `SequenceTimebase` factory default is 30/1.
3. **Exact ticks** (`Tick(i64)`, `TICKS_PER_SECOND=254_016_000_000`, `time.rs:26-293`): ceil-tick/floor-frame pairing so `frame_at(tick_of(f))==f`; internal conversion only.

Keyframe times are clip-local ms from `display.from`, never rewritten by trim/speed/reverse (`keyframes.rs:78-81`); values are `serde_json::Value` coerced lossily in the sampler (`number_value`: string-parse/bool→1/0, else 0; `sample_number` drops preset params — pinned by test `phase0_core_sampler_drops_preset_params`). Canonical snapshot conversion expands `scale→scaleX/scaleY`, percent props ×0.01, aliases `positionX→x` etc. (`keyframes.rs:730-857`).

Editor command wire (`commands.rs`): `#[serde(tag="type",content="payload")]`, byte-compatible with TS. Only `SET_SEQUENCE_SETTINGS{fpsNum,fpsDen,parNum,parDen}` writes rational timebase/PAR; `SET_FPS{fps:f64}` is the legacy float path.

---

## 3. On-disk repository (`.octavius-vcs/` next to the project file)

```
repository.json  refs.json  HEAD  lock  migration.active
objects/snapshots/<2>/<62>.snap        objects/commits/<2>/<62>.json
objects/chunks/<2>/<62>.chunk          objects/snapshot-manifests/<64>.json
objects/dag-index.json                 metadata/summaries/<2>/<62>.json
refs/heads/<id>[.meta.json]  refs/milestones/…  refs/safety/…
reflog/heads/<id>  reflog/HEAD  reflog/safety/<id>
transactions/<uuid>.json  transactions/<uuid>.events.jsonl
tmp/txn/<uuid>/{project.json, project.before.bin}
leases/lease_<uuid>_<ms>.json  thumbnails/<64hex>.jpg
migrations/schema/v1_to_v2.json        recovery/before_<txn>.octavius (see §14.8 — never written)
<project_dir>/<project_id>.octavius     ← working file (plain pretty Project JSON)
```

- **Objects** (`objects.rs:50-61,137-193`): snapshot envelope `{format:"octavius.snapshot", schema_version:2, compression, uncompressed_bytes, content_sha256, payload}`; payload = gzip of canonical bytes, serialised as JSON number array (~4× bloat in `.snap`). Commit stored form = **canonical payload bytes only** (`{format:"octavius.commit", parents, snapshot_id, created_at, message?, author?, project_schema_version, application_version}`); `id = SHA256(sorted-compact(payload))` — branch/sequence/self-id **excluded from identity by design**. Seq/branch rehydrated from summary at read (`reader.rs:221-265`).
- **Canonical identity** (`canonical.rs:68-79`): `to_value → strip_transient_ui_state → recursive key-sort → compact → SHA256`. Stripped (24 keys): playheadTime=0, isPlaying=false, playbackRate=1, zoom=1.0, scroll=0, selection=[], activeTrackId=null, export/drawer fields zeroed. **Kept**: work-area marks, guides, workspace/crop. A second, integer-only encoder (`canonical_json_encode:98-147`, floats ⇒ `InvalidData`) is used only for refs-manifest evidence hashing — two hash domains sharing `sha256_hex`; cross-use would silently mismatch.
- **Chunked snapshots** (`objects_chunked.rs`): one gzip chunk per top-level project key, keys sorted, chunk hash = sha256 of per-key JSON; manifest written last (crash before manifest = invisible). Read verifies per-chunk + total hash; `compressed_bytes` never verified; synthetic returned object hardcodes `project_schema_version=1`. Caps: manifest 4MiB, chunk 64MiB (both compressed and decompressed — stricter than the 256MiB elsewhere).
- **Reader** (`repository/reader.rs`): 64MiB compressed / 256MiB decompressed caps, non-following opens on all platforms (Win `FILE_FLAG_OPEN_REPARSE_POINT`, Linux `O_NOFOLLOW`), hash verified on snapshot read. Commit read has a **legacy fallback**: file-hash mismatch but parses with embedded `id==hash` ⇒ accepted with no payload-hash check (`reader.rs:254`). `MAX_RECURSION_DEPTH=128` is declared but never enforced.
- **Refs** (`repository/refs_manifest.rs`): `refs.json` is the sole authority (`format:"octavius.refs",schema_version=1,generation,head{Branches,detached},branches,branch_meta,milestones,milestone_meta,safety,updated_by_txn`). Publication = strictly monotonic generation + CAS on (generation, canonical hash) under a process-local guard. Directory projections (`HEAD`, `refs/heads/<id>`, `<id>.meta.json`) are derived and re-synced after the durable point; projection failure ⇒ typed `RefsProjectionSyncLost` error, **never compensated**. Stale head projection files are never cleaned (milestones/safety cleanup loops only). Branch/milestone/safety IDs validated (≤255 bytes, rejects empty/`.`/`..`/`/ \ :`/trailing dot/space/control chars/Windows reserved stems). `validate()` checks head exclusivity + id shapes but **not** `format`/`schema_version` values or commit-id formats.
- **Milestones** (`repository/milestones.rs`): guarded wrappers (RepoLock + recovery check + transaction + evidence) vs free functions (untracked, no lock). Protected milestones refuse deletion (`Invariant I16`). `get_branch().created_from_commit_id` is **always `None`**.
- **Safety refs** (`repository/safety.rs`): rollback pins with `kind/scope_branch/expires_at`. Expiry is enforced **only** by `authorizes_rollback`; GC ignores expiry — pins are indefinite roots. Guarded wrappers abuse tx types (`CreateMilestone`/`DeleteMilestone`) — audit trail mislabels safety ops. Existence check is `is_file()` on a path built from a length-only-validated id.
- **Lock** (`transaction/lock.rs`): OS kernel lock — Windows `share_mode(0)`, Unix `flock(LOCK_EX|LOCK_NB)`. No stale-breaking, non-reentrant. Cross-process + forced-termination tested.
- **Atomic write** (`octavius-format/src/atomic.rs:45-74`): same-dir temp `.{stem}.{pid}-{n}.tmp` → `sync_all` → rename (Windows: 6 tries on os-error 5/32) → dir-sync. **Dir-sync is a no-op on Windows** — no directory-entry durability on the primary platform, anywhere. Several callers additionally ignore dir-sync errors (`let _`).
- **Reflogs** (`repository/reflog.rs`): JSONL, caps 16MiB/50k entries/64KiB-line on **read**; append has no cap enforcement and follows symlinks after verify ⇒ appends can brick later reads.
- **Init guard** (`repository/mod.rs:81-195`): `open_or_init` refuses (fail-closed, `DataLossPrecondition`/`MissingRefsManifest`) when metadata is missing/symlink/dir over a populated store — proven by N1/N1H test suites incl. subprocess fresh-process. But `init()` itself is public+unguarded (doc admits it overwrites), and `open()` follows symlinks for `repository.json`. Thumbnails: write uncapped; read unbounded + symlink-following.

---

## 4. Publication protocol (transactions, journal, recovery) — the strongest part

Every mutation funnels through:

```
RepoLock → check_recovery_required → validate_publication_gate → begin
  (intent write_once → Pending seq1 → RefsBeforeEvidence journaled → before-image staged+hash-verified)
→ write objects → stage_target (fsync+hash, WorkingFileStaged)
→ publish refs via funnel → materialize_target (swap working file, verify hash)
→ TransactionManager::commit
```

Failures route through `compensation_error` (`operations/mod.rs:52-158`): post-publication error classes (`RefsProjectionSyncLost`, `RefsPublishedBreadcrumbLost`, `RefsPublishedCommitLost`) are **never compensated** (the publish is durable) and instead journal `RecoveryRequired` with a runbook message.

- **Intent** (`transaction/intent.rs`): 16 fields, immutable, write-once (exists-check TOCTOU, mitigated by lock+begin guard), 16MiB secure-bounded load. Caveat: `refs_target` is a clone of *before* — stale by construction; recovery must use journaled evidence, not intent.
- **Journal** (`event.rs`/`view.rs`): append-only JSONL, 16 event kinds, `sync_data` per append, dir-sync only on creation (no-op on Windows). Status is **never stored** — `fold()` derives it (sole authority): txn-mismatch and seq regression ⇒ `InvalidData`; equal seq allowed; gaps/start≠1 not rejected. Legal-transition matrix enforced; terminal states immutable. Caps: 16MiB / 64KiB-line / 100k events. Torn/corrupt line ⇒ fail-closed everywhere. Wart: `RefsTransitionPrepared` advances diagnostic `publication_stage` to `RefsPublished` before anything is published.
- **Refs funnel** (`refs_publication.rs:211`, "M-5"): before-evidence hash check → journal `RefsTransitionPrepared` (target hash/generation/transitions) → CAS `save_verified` → `RefsPublished` + per-transition `RefsTransitionApplied`. Failure after CAS ⇒ `RefsPublishedBreadcrumbLost` (must never compensate). `classify_refs_publication` recomputes from evidence value + current manifest only — breadcrumbs never consulted. Append helpers re-read the journal per append (O(n²)).
- **Manager** (`manager.rs:230-352`): `begin` requires a named HEAD branch (detached HEAD ⇒ begin fails); reads working file **unbounded** via `fs::read`; policy `CompleteTarget` iff a working hash exists else `Rollback`; order write_once → Pending → evidence → before-staging (staging failure leaves a Pending+evidence orphan that blocks future begins until recovery classifies it). `commit` remaps **all** read/fold/append failures to `RefsPublishedCommitLost` and does not verify publication happened. `scan_inventory` order is OS `read_dir` order (recovery order nondeterministic across entries).
- **Recovery** (`recovery.rs`, 911 lines): evidence-only classification (working hash × manifest generation × Published/NotPublished/Inconsistent). Cases: A rollback-in-place; B complete (sync projections + Committed); working==target but not Published ⇒ `RecoveryRequired`; C (gen==target ∧ Published ∧ working==before): `CompleteTarget` ⇒ verify staging (hash+decode+relationship closure) → swap → `Committed`, bad staging ⇒ **`Conflict`**; `Rollback` policy ⇒ compensation. Compensating rollback (`recover_via_compensation`/`run_compensation`) is idempotent via a classification matrix: restores whole before-manifest at gen+1 through the funnel, restores working file from hash-verified `project.before.bin`, converges under repeated crashes. `Conflict`/`RecoveryRequired` are **never auto-resolved** — they block mutations and GC until an operator acts.
- **Conflict resolution** (`conflict.rs`): `abandon_conflict` restores published refs+working bytes (but see §14.8 — it reads a path nothing writes); `resolve_conflict` installs an operator-supplied project through the **full publication gate** ⇒ `Resolved` (folds to Committed). Arbitrary user project accepted by design (target-match recorded in note only, not gated).
- **Working-file swap** (`staging.rs:328-470`): POSIX = rename + best-effort syncs (errors ignored). Windows = copy-to-backup (**unfsynced**) → remove dest → rename temp; crash/power-loss in the gap leaves dest missing, backup sidecar unknown to recovery. Fault-injection tests cover rename-fail / restore-fail / restore-corrupt for in-place restore.
- **Proven by**: real subprocess crash tests B1–B5 + B6–B11 (`tests/subprocess_crash_test.rs`, `subprocess_crash_post_publication.rs`), compensation crash matrix cw1–cw10, recovery matrix (`tests/crash/recovery_matrix.rs`), journal integrity/folding, M5 batch-A witness tests (breadcrumb loss, CAS single-winner ×2, corrupt-sibling fail-closed). These prove **process-crash** safety, **not** power-loss (no dir fsync on Windows) — do not conflate.

---

## 5. Operations (`VcsEngine`, `lib.rs:115-437`; all errors are `io::Error` + string markers, no error enum)

### Publication gate (`operations/mod.rs:374-393`) — order is load-bearing

1. `finite_gate::validate_finite` — first non-finite float only (project, sequences, clips incl. recursive merged, transitions, uploads, media, markers, ui spheres). Finiteness only; negative finite values pass this layer.
2. `validate_project_relationships` (relationship closure).
3. Fresh `create_core_subsystem_registry().validate_all`; first `Error|Fatal` blocks. `Warning` passes (there is **no `Info` severity** — the comment claiming otherwise is stale).

Gate runs **before** any transaction opens or snapshot/commit bytes hit disk on save/merge/delta/switch/restore/rollback.

### Operation-by-operation

| Op | Behaviour | Guards / gaps |
|---|---|---|
| `save_version` (`save.rs:22-219`) | lock → recovery → optional branch-identity → gate → canonicalize → dedup → txn → chunked write (legacy `SnapshotObject` fallback, error to `eprintln` only) → parent diff → commit+summary → thumbnail (`let _`, error discarded) → `stage_target` → before-evidence required → publish → materialize → commit. Dedup: head snapshot==hash ⇒ `Ok(is_new=false)`, **but any read error silently falls through to a fresh duplicate commit** (`save.rs:74,76`) | No expected-head on the public path (`expected_branch=None`). Commit constants hardcoded `version=1, Gzip` on fallback paths |
| `save_candidate_version` (`lib.rs:179-193`) | `registry.write_candidate` (clone→apply→validate) **unlocked, pre-gate**, on caller-supplied base; then full `save_version` | TOCTOU vs locked save; no expected-head/dirty check; returns locally-built candidate even on dedup |
| `save_merge_commit` / `save_delta_commit` (private) | Same skeleton as save; gate first, branch re-read under caller-held lock | No dedup; author always `None`; no expected-head recheck (lock-held mitigates) |
| `create_branch` (`branch.rs:12-55`) | lock → trim/non-empty → 64-lower-hex base validation → `read_commit` existence → repo layer | — |
| `switch_branch` (`branch.rs:60-165`) | dirty guard (working-file hash vs HEAD snapshot; **only if file exists and head exists**) → decode → gate → txn → stage+publish+materialize | Guard **and** staging skipped entirely if working file absent or branch empty (`branch.rs:135,149`) — HEAD moves with no staging |
| `combine_branches` (`combine.rs:35-165`) | lock → optional expected-head (`WouldBlock` stale; `None` disables) → source==head ⇒ no-op Success (no gate) → `find_unique_merge_base` (Ambiguous/Unrelated ⇒ refuse, no tie-break) → decode 3 projects → `three_way_merge` → clean⇒publish merge commit; conflict+resolutions⇒`resolve_merge_conflicts`+publish (resolution failure ⇒ `InvalidData`, nothing published); conflict-only⇒`Ok(Conflict{partial})`, no txn begun | **No dirty-tree guard** — materialize overwrites working file. No fast-forward case (descendant still gets 2-parent merge commit), no dedup |
| `restore_version` (`history.rs:21-95`) | Common: lock+recovery+decode. Forward (`true`): capture branch under lock, drop lock, `save_version_expected_branch` (identity mismatch ⇒ refuse before gate/staging), returns decoded project (dedup still reports success). In-place (`false`): gate → canonicalize → txn → stage → materialize → **postcondition verify** (missing working file ⇒ `NotFound`, hash mismatch ⇒ `InvalidData`); **no refs/HEAD move, no new commit** — working file now differs from HEAD by construction | **No selective restore in operations** (adapter `plan_restore` exists; only tests call it — §7) |
| `rollback_branch` (`history.rs:107-284`) | target must be ancestor of current head **or** covered by unexpired, branch-scoped safety pin (pin ancestors extended; invalid pins skipped, pin-ancestor errors ignored); dirty guard; single funnel publication creates rollback safety pin + moves branch head; reflog after publish; materialize | Empty branch (`""` sentinel) **vacuously authorizes any target** (`history.rs:141`) |
| `revert_commit` / `cherry_pick_commit` (`delta_apply.rs`) | First-parent only (`-m 1`); root commit ⇒ refuse; reachability (revert) / duplicate (cherry-pick) checks via `all_ancestors`; three-way merge with swapped base/theirs; conflict handling identical to combine | No dirty guard, no empty-delta/dedup check, no `is_64_hex` on source |
| `list_versions` / `history_page` / graph (`lib.rs:196-250`) | First-parent walk / dag-index page / lane-assigned `generate_graph_view` | Merge side-lines invisible in `list_versions`; missing summary ⇒ synthesized `DiffSummary::default()`; no cycle bound. Graph lanes never reused; lane 0 forced for active branch **and** `"main"` |
| `load_active_project` (`lib.rs:147-165`) | recovery check → head decode; no head + working file ⇒ decode file; **no head + no file ⇒ silent `create_empty_project`** | Empty-project default hides missing state |
| `preview_version` (`lib.rs:299-303`) | Direct read/decode | **No recovery check, no gate** (unlike `load_active_project`) |
| `materialize_target` (`operations/mod.rs:250-281`) | staging-missing ⇒ `NotFound` refuse; swap+hash-verify | **`!working_file.exists()` ⇒ verified no-op Ok** — save/combine/delta/rollback report success with no file written (only in-place restore post-checks) |

**Delete branch: does not exist** anywhere in operations or facade. **Selective restore: no production entry point** (engine/Tauri/UI) — see §7.

### Expected-head / staleness matrix

| Op | Guard |
|---|---|
| combine, revert, cherry-pick | Optional `expected_head_commit_id`; `Some` mismatch ⇒ `WouldBlock`; `None` = unchecked |
| forward restore → save | Internal captured-branch identity (`BranchIdentityMismatch`) |
| save, save_candidate, switch, create, restore-in-place, rollback | None (lock serializes writers only) |

### Clock hazard
All save paths use `SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()` ⇒ timestamp `0` on clock error (affects `created_at`, safety-pin expiry, reflog).

### Panic inventory (non-test)
Byte-slicing on unvalidated ids: `delta_apply.rs:53` (`&id[..min(12)]`), `history.rs:41` (`&commit_id[..8]`), `repository/objects.rs` `split_at(2)`, `safety.rs:27` — non-char-boundary ⇒ panic if a non-ASCII id reaches them (combine/delta/restore don't pre-validate ids). Generation `+1` overflow at `u64::MAX` panics (debug) / wraps (release) in `refs_publication.rs`, `manager.rs`, `recovery.rs`. `CommitObject::create` ⇒ empty id silently on serialize failure (`objects.rs:213`). `refs_manifest.rs:307` `.expect` (theoretical). Dev bins: `vcs_cli.rs` arg indexing, `scale_bench.rs` unwraps.

---

## 6. Merge engine (`merge/`, `relationships/`) — production merge path

`three_way_merge_accumulate` (`merge/mod.rs:81-265`); public `three_way_merge` (`:67-79`) maps empty-conflicts→`Clean`. Candidate starts as **`ours.clone()`** (`:86`); merge order:

1. Root scalars (`version=max(ours,theirs)` never conflicts; `name, root_sequence_id, master_volume, view_timeline` via `merge_scalar`)
2. Sequences presence-merge (7 scalars) + per-sequence `track_ids` ordering
3. Tracks presence-merge (10 scalars + effect stack) + per-track `clip_ids` ordering
4. Clips presence-merge (full field coverage, §6.3)
5. Media assets, timeline markers, source markers (typed presence merges)
6. `detect_relationship_conflicts` appended, then `reconstruct_dual_projections` **unconditionally**
7. UI work-area only: `ui.mark_in`, `ui.mark_out`
8. Opaque/partial subsystems in order: `transitions, folders, uploads, fonts, assets` (whole), `effects` (keyed map), `captions` (keyed map), `keyframes` (keyed map, legacy flat), `keyframes_by_clip` (composite), `markers` (whole), `background` (whole), `global_grading`
9. Closure validation **only if `conflicts.is_empty()`** — first error becomes one `project.relationships` conflict
10. Conflicts sorted deterministically; `order_decisions` computed but **discarded** by the public wrapper and never persisted by combine

Core primitive `merge_scalar` (`entity.rs:7-53`): equal ⇒ ours; one-side-changed ⇒ that side; both-changed-differently (or both-added-differently) ⇒ `ScalarDivergence` conflict + ours kept in candidate.

### 6.1 Merge base

Production: `find_unique_merge_base` (`merge_base.rs:21-58`) — maximal common ancestors (proper-ancestor filtering, O(C²) recomputation); 1 ⇒ `Unique`, >1 ⇒ `AmbiguousMergeBase{candidates}` (sorted), 0 ⇒ `UnrelatedHistories`. **No generation/id tie-break** — criss-cross ⇒ refusal. `combine.rs:83-99` maps both non-unique arms to `InvalidInput`, no fallback. Equal ids ⇒ `Unique` immediately (no existence check; fails later at `read_commit`). `MergeBaseError` type is defined+re-exported but **never constructed**. Legacy `CommitDag::find_lca` (`dag.rs:165-201`) tie-breaks by generation then **largest** id (comment says smallest — wrong) but is unused by merging (only `scale_bench` + unit tests). DAG loader (`dag.rs:77`) walks commit files with **unbounded `fs::read`, silently skips unreadable commits, never verifies filename↔hash**; `generate_graph_view` sorts over HashMap values (tie-nondeterministic).

### 6.2 Presence table (`presence.rs:12-140`)

Ids = union of all three key sets (`BTreeSet`, deterministic). Per id: clean add (either side) ⇒ clone; both-added-different ⇒ field merge; delete-vs-unmodified ⇒ deleted; both-deleted ⇒ deleted; delete-vs-modify ⇒ `ModifiedDeleted` (side=deleter) + conflict. **Entity presence omits the contested entity from the candidate** (`:76-101`); the re-implementations in `json_object`, `merge_keyed_map`, effect stacks, mask bags, and keyframe tracks **keep the modifier** — a documented behavioural split. Duplicate identity keys in Vec→HashMap conversion (`collect()`) collapse **last-wins, no conflict**. Conflict `*_value` fields are never populated by any emitter (conflicts carry path/entity/kind/side/occurrence/message only).

### 6.3 Per-domain merges

- **Clips** (`entity.rs:85-302`): scalars `clip_type,name,asset_id,label,link_group_id`, `display/trim` via from/to sub-scalars, rotoscope×5, `transform` 10 independent scalars (`transform.rs:46-95`: position.x/y, scale.x/y, rotation, opacity, flip_x/y, anchor_x/y — paths `clip.transform.*`), `applied_effects` identity-keyed ordered stack, `effect_ids` **reconstructed** from merged stack, `details` recursive JSON-object merge (with mask special-casing, below), and Item-16 fail-closed whole-value scalars: `keyframe_ids` (whole Vec, **not** order-merged), `metadata`, `is_merged`, `merged_clip_data` (whole recursive Vec — nested clips unmerged), `source_fps/duration, insertion_in/out`. `track_id` ours-cloned then authoritatively rewritten by projection (§6.5).
- **Effect stacks** (`effects.rs:97-230`): duplicate id in one side ⇒ `ScalarDivergence` per extra; per-effect `kind/enabled` scalars + recursive `params` merge; delete-vs-modify keeps modifier; order reconstruction (one-side-changed ⇒ that side; base-subsequence ⇒ compatible splice, both-added-same-id keeps ours placement **silently**; else `OrderConflict` + ours order + theirs extras appended). Track-level stacks are stamped `entity_type:"clip"` with clip_id=track id — resolution dispatch misroutes them (§6.6).
- **`Project.effects` map**: `merge_keyed_map` whole-`Value` per key.
- **Masks** (`masks.rs`, invoked only for `clip.details` keys `masks`/`maskAssets`): per-item presence by string `id`; both-added-different ⇒ whole-item `ScalarDivergence` (ours kept); present-all ⇒ recursive merge but `points[]`/handles are opaque leaves (both-changed ⇒ conflict at `points`, no per-point merge); id-less items dropped silently; **sibling keys of the bag revert to base** (final bag = base siblings + replaced array) — sibling edits by either side silently lost. `merge_rotoscope_json` + `effect_mask_scope_deferred` are dead code (no caller).
- **Sequences** (`mod.rs:118-151`): `name,duration,fps,canvas,background,timebase,pixel_aspect` whole-scalars at `sequence.<field>`.
- **Tracks** (`track.rs:12-119`): `name,order,locked,muted,hidden,paired_track_id,track_type,group,format,solo` + effect stack; `clip_ids` by ordering.
- **Media** (`media.rs:22-146`): presence by `id`; 14 scalars incl. `storage_mode` (divergent managed/linked conflicts, never coerced); `probe/provenance/source_review` via optional-JSON-bag merge + re-deserialize (failure ⇒ `ScalarDivergence` + ours; serialize failure ⇒ `.ok()`→`None` silent absence).
- **Markers**: timeline by `id` (7 fields, sort `(time_ms,id)`, NaN sorts equal); source by `id` (7 fields, sort `(asset_id,position_ms,id)`).
- **Captions**: per-key whole-`Value` — **no field-level merge inside a caption** (disjoint in-object edits still whole-conflict).
- **Fonts**: by `post_script_name` (name/url/category/preview).
- **Grading**: `enabled` scalar + recursive `params` JSON merge; type divergence ⇒ conflict, ours kept.
- **Library**: folders by `id` (name/created_at); uploads by `id` (18 fields; `probe` whole-scalar here, not bag-merged).
- **Transitions**: per-key whole-object via `Value` map (no per-field merge); deserialize failure ⇒ conflict + entry **dropped** from candidate.
- **Legacy `Project.keyframes`**: per-key whole-`Value`.
- **`keyframes_by_clip`** (`relationships/keyframes.rs`): composite `(clip_id, canonical_property_path)`; per-track whole-`Value` presence (no per-keyframe merge inside a track); delete-vs-modify keeps modifier, `side:Both`; tracks for non-surviving clips **pruned silently**; non-object per-clip values ⇒ entry dropped silently.
- **Opaque whole-value**: `project.assets`, `project.markers`, `project.background` — independent key adds on both sides still whole-conflict (contrast per-key effects/captions).

### 6.4 Ordering (`merge_sequence`) + cycles (`ordering.rs`, `cycles.rs`)

Fast paths verbatim (no filtering/dedup): base==ours ⇒ theirs; base==theirs or ours==theirs ⇒ ours. Slow path: survivors = ids in **all three** lists; adjacent-pair edges unioned into a DAG; Tarjan SCC cycle detection; Kahn topological sort with deterministic `(base_idx, ours_idx, theirs_idx, id)` tie-break (missing=`usize::MAX`). Cycle members + downstream-blocked are **omitted from the emitted order entirely** (proved by test `merge/ordering.rs`). Additions anchored to (prev-survivor,next-survivor); both-added-same-id different slots ⇒ `OrderAmbiguous` + omitted; same-anchor ⇒ ours items then theirs + `OrderDecision{same_anchor_insertion}` + origin `SynthesisedConvention`; leftover slots appended at tail in BTreeMap order. `DuplicateOrderEntry` (`conflict.rs:20`) is **never emitted**. Tarjan/`dfs_reachable` recursion unbounded (stack risk on deep lists). **No cycle detection for paired tracks** anywhere in `relationships/`; `extract_project_edges` can describe cycles but merge never calls it.

### 6.5 Relationships (`relationships/`)

Authoritative: `Sequence.track_ids`, `Track.clip_ids`, `Track.paired_track_id`. Derived: `Clip.track_id`, `Clip.effect_ids` (`edge.rs`).

- `reconstruct_dual_projections` (`projection.rs:9-25`): sets `clip.track_id` per track list (duplicate membership ⇒ **HashMap-iteration winner — nondeterministic**; unlisted clips keep stored value; dangling entries ignored); `effect_ids := applied_effects.ids` **only if stack non-empty** — empty stack leaves stale `effect_ids` (presence fast-path clones bypass the clip-merge rebuild).
- `detect_relationship_conflicts` (`projection.rs:28-128`): concurrent clip move (both sides moved vs base, different locations) ⇒ `DanglingReference`; track-deleted-vs-clip-modified (both orientations) ⇒ `ModifiedDeleted`, one conflict **per modified clip** (≥2 clips ⇒ duplicate conflict ids ⇒ later `DuplicateResolution`). Nothing else detected (asset refs, pairing, markers, transitions unchecked here).
- `validate_project_relationships` (`validation.rs:45-170`): first-error-only (which error surfaces is HashMap-order nondeterministic), never mutates. Checks in fixed sequence: root sequence (only when sequences non-empty), track refs, paired-track existence (self-pair/asymmetry pass), clip refs, duplicate membership (incl. twice-in-same-track), orphaned clips, dual-projection mismatch, keyframe-clip, transition-clip (out+in), marker-clip, folder refs. **Silent-pass gaps**: `Clip.asset_id` dangling (deliberate — pinned by `validation_boundaries.rs:115-123`), `keyframe_ids` targets, rotoscope source track/matte fields, `SourceMarker.asset_id`, duplicate ids in `track_ids`/any Vec, tracks unreferenced by any sequence, `effect_ids`↔stack agreement, root-sequence dangling when `sequences` empty.
- `extract_project_edges` (`edge.rs:59-165`): 9 edge kinds, no dedup/filtering, no root-sequence edge, no source-marker edges. Unused by merge.

### 6.6 Conflicts & resolution — the public-API dead end

`ConflictKind` (8): `ScalarDivergence, ModifiedDeleted, OrderConflict, OrderAmbiguous, DanglingReference, DuplicateOrderEntry, UnsupportedSubsystem, TemporalKindMismatch`. Emitted: all except the last three (`schema/validation.rs` temporal helper has no caller). Deterministic sort by subsystem rank (most real entity types rank 99) → entity → path → kind → occurrence (always 1). Id format: `"{entity_type}:{entity_id}:{path}:{kind:?}:1"`.

`Resolution` validator supports `KeepOurs/KeepTheirs/TakeValue/Order/AcceptDeletion/Resurrect`, but the **public `ConflictResolutionMap` carries only `Ours/Theirs`** ⇒ `TakeValue/Order/AcceptDeletion/Resurrect` unreachable; any `OrderConflict/OrderAmbiguous` fails completeness with `IllegalResolution` before scoping. Clean merge ignores even unknown choice ids. Scope (`resolve_scope.rs`) supports: whole-entity arms for most domains; nested JSON paths only under `project.global_grading.params.*`; listed scalar arms for project/sequence(clip fields)/track(clip subset)/clip (name/asset/label/link/track/display/trim + 10 transform + 5 rotoscope) — explicitly **refused**: track `hidden/paired/track_type/group/format/solo`, sequence `canvas/background/timebase/pixel_aspect`, clip `clip_type/keyframe_ids/metadata/is_merged/merged_clip_data/source_*/insertion_*`, `project.master_volume/view_timeline`, and **all** of `source_marker`, `keyframe_track`, `mask`/`clip.details.*`/`clip.applied_effects.*`, `ordered_sequence`, `project.relationships`. Scope failure ⇒ **nothing published** (HEAD + persisted bytes unchanged — proven by `resolution_scope_test.rs`).

**Silent-ours (no conflict possible)** because candidate starts as `ours.clone()` and these are never assigned: **all of `UiState` except `mark_in/mark_out`** (selection, playhead, zoom, scroll, layout, crop, export, guides…), **`Project.id`**, **`show_upload_modal`**. Theirs-only edits lost without trace.

---

## 7. Adapters / schema / registry / diff (`adapter/`, `schema/`, `diff/`)

Trait (`traits.rs:100-188`), object-safe `Send+Sync+Debug`. Required: `id()`, `capabilities()`, `schema()`, `read()`. Defaulted methods (`diff/merge/plan_restore/write/validate/dependencies`) return `AdapterError::UnsupportedCapability` — correct fail-closed; `write_order()` defaults 100. Capabilities (`CapabilitySet` bitflags READ|DIFF|MERGE|RESTORE_PLAN|WRITE|VALIDATE|DEPENDENCIES) are **declared, never inferred** — the root of the advertised-vs-actual divergence below. `schema_version` is never read (all reads hardcode `2`); no method checks `state.subsystem_id` matches the adapter. Five `AdapterError` variants (`UnsupportedSchema, UnknownTimebase, TemporalOverflow, InexactConversion, SubsystemConflict`) are never constructed.

Registry (`registry.rs:50-340`): `register()` rejects duplicate IDs and (atomically, pre-validated) duplicate schema paths. Weaknesses: canonicalisation = trim + trailing-dot strip only (no case-fold, no parent/child overlap detection — exact-string match); **intra-adapter duplicate paths undetected**. Dispatch is capability-checked against declarations. `coverage_report()` derives tier solely from declared caps ⇒ reports 17/17 FullySupported regardless of implementation. `write_candidate` (`:220-259`): fail-fast id check → clone → writes sorted by `write_order` (stable, caller-order tiebreak; Clip=0 materialises before clip-patchers at 10, which hard-fail `InvalidReference` on missing clip) → whole-candidate `validate_all` (any Error/Fatal ⇒ discard, `InvariantViolation`); active project never mutated. `plan_restore` registry dispatch exists (`registry.rs:168`) but **production callers: none** (grep: only tests call `adapter.plan_restore`).

### Production factory — 17 adapters, 132 authoritative paths (`adapter/mod.rs:81-106`)

Every adapter declares `CapabilitySet::all()` (tier Full) and overrides all 11 methods (none inherits an `UnsupportedCapability` default). Substantive deviations flagged ‡:

| # | Adapter | ID | write_order | Paths | Merge / write reality |
|---|---|---|---|---|---|
| 1 | Project (`project.rs`) | `project` | 0 | 6 | Real, but diff/merge/plan iterate only `[name,version,root_sequence_id,background,view_timeline]` — **`id` invisible** (write applies it). `dependencies()→[]` |
| 2 | Sequence (`sequence.rs`) | `sequence` | 0 | 7 | Whole-entity merge (disjoint-field edits conflict, keep ours). `read` emits **unowned `canvas`**. `dependencies()→[]` |
| 3 | Track (`track.rs`) | `track` | 0 | 7 | Genuine per-field merge + `merge_sequence`. `dependencies()→[]` |
| 4 | Clip (`clip.rs`) | `clip` | 0 | 9 | Merge covers only `[name,track_id,asset_id,display,trim]` — `clip_type`/`details` divergence silently keeps ours. **`read`/`write` carry whole `clip.details`** (operational overlap, §7.1). Real `dependencies()` with fabricated `assets/{id}` URIs |
| 5 | ClipTransform (`clip_transform.rs`) | `clip-transform` | 10 | 15 | Scalar-level merge (10 transform + speed/volume/muted + label/link_group). Absent details scalars normalised to defaults (delete-vs-default lost). `dependencies()→[]` |
| 6 | Effect (`effect.rs`) | `effect` | 10 | 3 | `effect_ids` rebuilt only in both-present arm; single-side adds copy stale `effect_ids`. Unparseable stacks default to `[]` silently. `dependencies()→[]` |
| 7 | Keyframe (`keyframe.rs`) | `keyframe` | 10 | 3 | ‡ `clip.keyframe_ids` merge = **ours-wins verbatim, never conflicts**. `dependencies()→[]` |
| 8 | Mask (`mask.rs`) | `mask` | 10 | 7 | Absent clips normalised to empty bags and merged-empty clips skipped — deletion indistinguishable from empty; write never clears. `dependencies()→[]` |
| 9 | Transition (`transition.rs`) | `transition` | 10 | 2 | ‡ `diff`/`plan_restore` ignore legacy `details.transition`; `write` insert-only (never deletes stale transitions or legacy keys). `dependencies()→[]` |
| 10 | Audio (`audio.rs`) | `audio` | 10 | 2 | ‡ Write-deletion gap: absent key/clip = no-op (only explicit `null` removes); `read` omits absent keys ⇒ restoring pre-fade state cannot remove fades. `dependencies()→[]` |
| 11 | Caption (`caption.rs`) | `caption` | 10 | 1 | ‡ `write` insert-only, never deletes (though `plan_restore` promises `EntityRemoved`). `dependencies()→[]` |
| 12 | Text (`text.rs`) | `text` | 10 | 3 | ‡ Same write-deletion gap as Audio. `dependencies()→[]` despite real font-resolution dependency (validate does resolve fonts) |
| 13 | ColorGrading (`color_grading.rs`) | `color-grading` | 10 | 2 | Clean presence/scalar merge via central `merge::grading`. `dependencies()→[]` |
| 14 | Media (`media.rs`) | `media` | 10 | 18 | ‡‡ **`merge()` stub**: `Ok(Merged(ours.clone()))` (`media.rs:110-114`), ignores base/theirs. `dependencies()→[]` despite owning external resources. Unparseable entries silently dropped (`filter_map(ok)`) |
| 15 | Markers (`markers.rs`) | `markers` | 10 | 16 | ‡‡ **`merge()` stub** (`markers.rs:172-175`). Real `dependencies()`. Silent-drop parse |
| 16 | Fonts (`fonts.rs`) | `fonts` | 10 | 6 | ‡‡ **`merge()` stub** (`fonts.rs:105-108`). Real `dependencies()`. Silent-drop parse |
| 17 | Library (`library.rs`) | `library` | 10 | 25 | ‡‡ **`merge()` stub** (`library.rs:129-132`). Real `dependencies()`. Silent-drop parse |

The four stubs are commented "Contract-only. Production merge is the central engine" — true today (`registry.merge` has zero production callers; central `merge/mod.rs:203-240` merges these domains with real presence semantics). But the adapter contract lies: `registry.merge(id,…)` for these four returns `Merged(ours)` with no conflicts, silently discarding theirs. Their proving tests exercise the central engine only — **no test calls those adapters' `merge()`**, so the stubs would fail the very scenarios the suites pass centrally.

### 7.1 Ownership overlaps & unowned fields

- **Operational overlap (schema-clean, payload-dirty):** `ClipAdapter` schema declares no `clip.details.*` path, yet reads the **whole details object** and **replaces `clip.details` wholesale** on write. ClipTransform/Mask/Audio/Text/Transition-legacy (all order 10) patch subkeys of the same bag. Correctness depends on write_order **and** on the caller supplying all adapters' states; a Clip-only `write_candidate` with a stale details snapshot silently clobbers other subsystems' keys.
- **Unowned `Project` fields:** `assets` (manifest-Opaque only), legacy `markers` (explicitly unowned), `ui` (no adapter; central merge handles marks only), `show_upload_modal`, **`master_volume`** (no adapter/schema anywhere; only finite-gate + central merge). Collection paths `project.sequences/tracks/clips` claimed by no adapter (prefix convention only).
- **Unowned nested:** `Sequence.canvas/background/pixel_aspect` (write defaults them for new sequences); `Track.track_type/group/paired_track_id/format/solo/applied_effects` (write defaults Video/Video/None/None/false/[] — note **track-level `applied_effects` has no owner**); `Clip.clip_type` (create-only), `metadata/is_merged/merged_clip_data/source_fps/source_duration/insertion_in/out` (no owner); most of the `details` bag (fontSize/color/weight/box/alignment/animations/runs/`audioEffects`…) rides ClipAdapter whole-bag + central presence merge with **no schema ownership and no adapter validation**.
- **Two schema universes:** authoritative per-adapter schemas (132 paths) vs advisory `schema/manifest.rs` `all_properties()` (57 entries from core/project/clip schemas only — **none of the 13 Phase-3 adapter schemas appear**), with contradictory metadata (e.g. `project.view_timeline` Unsupported/transient in manifest vs FullySupported owned; `ui.markIn/Out` FullySupported vs `project.ui` Unsupported). Temporal schema semantics (`schema/validation.rs`) are enforced by **nothing at runtime** (no production caller). `since_schema` gates nothing.

### 7.2 Diff — two independent systems

**(a) Adapter diff** (`Vec<Change>`): hand-rolled per adapter over normalised state; whole-entity vs per-property vs per-scalar granularity varies; path formats inconsistent. Gaps: Transition legacy residue, Project `id`, typed adapters silently drop unparseable entities (corruption masquerades as deletion), Effect defaults unparseable stacks to empty.

**(b) Semantic diff engine** (`diff/mod.rs:14-52` `diff_projects`): operates directly on `Project` structs, **bypassing adapters/registry**. Gaps vs model/adapters:

- Clip **name-only change invisible** (`name` never checked); likewise `clip_type, metadata, label, is_merged, merged_clip_data, source_fps/duration, insertion_*`, rotoscope subject/source-track unchecked
- Transform check **omits `anchor_x/y`**
- `AudioEffectsModified` **fabricated**: any `details.audioEffects` difference ⇒ `added:["audio_effect_filter"]`
- `KeyframeCurvesModified.properties` lists only target keys (deletions invisible)
- Track diff checks `name/order/muted/locked/hidden` only — **`clip_ids` membership changes produce no track diff**
- Captions: time read from legacy keys `from|startTime`/`to|endTime` while canonical CaptionAdapter keys are `startMs/endMs` ⇒ canonical captions report `None`
- Dependencies emitted for **target only** (not a diff); link_group dependencies always `"resolved"`
- **No coverage**: sequences, source markers, fonts, folders/uploads, project fields except name, `project.effects`, legacy keyframes/markers, `ui`, `assets`, `master_volume`

### 7.3 Validation severity

`ViolationSeverity::{Warning,Error,Fatal}` — Error ≡ Fatal (both block), Warning passes. `Fatal` used only by the five Phase-2 core adapters (Project/Sequence/Track/Clip/ClipTransform). Warnings cover legacy/advisory conditions (stale `effect_ids` mirror, legacy keyframe projections, duplicate keyframe times, fade>duration, transition handle telemetry, caption word outside cue, empty caption language). `SupportLevel` (schema declaration axis) is entirely separate from runtime severity.

---

## 8. Maintenance & migration

- **GC** (`maintenance/gc.rs`): `RepoLock` → roots (dag-index ancestors of branch/detached heads, milestones, manifest safety refs, safety projection files, live leases, active-transaction before/target heads + target snapshot) → every reachable snapshot's chunks must read or abort **before any deletion** → sweep manifests→snapshots→commits→chunks with grace period. **Report dishonesty**: counters increment before `remove_file` whose result is discarded — report can overclaim deletions. Dry-run increments `pruned_*` (would-prune semantics, list capped 128). **Never swept:** summaries, reflogs, thumbnails, staging temps, journals/intents, dag-index. No post-delete dir fsync.
- **Integrity** (`maintenance/integrity.rs`): verifies commit files (filename reconstruction + id match) + legacy snapshot checksums; chunked manifests counted **in addition** to legacy (double-count same snapshot); dangling checks for branch heads + milestones only — **not** detached HEAD, safety refs, commit parents/snapshot_ids, summaries, chunks, transactions. Any `read_dir` error aborts whole verify.
- **Leases** (`maintenance/lease.rs`): `acquire_lease` = atomic pretty-JSON write, no lock/existence/recovery check, error on `create_dir_all` ignored; `release_lease` joins id raw — `../` deletes arbitrary `*.json` (error ignored).
- **DAG index** (`dag_index.rs`): persisted derived index (`octavius.dag-index`, schema 1, 64MiB cap checked **after** whole-file `fs::read`). Validation: format/schema/count/file-count/parents-present/refs-present/sortedness — **never compares entries against actual commit files**; any failure ⇒ silent rebuild. `history_page` first-parent walk: parent cycle ⇒ infinite loop (no visited set).
- **Migration v1→v2** (`migration/v1_to_v2.rs`): `schema>=2` ⇒ immediate success (even future v3). Backup dir `<project>/.octavius-vcs.bak-<now_ms>` (ms-collision possible); `migration.active` marker **before** backup; repo `open()` refuses while marker present. Per commit: decode → derive timebase (ambiguous ⇒ reported list) → canonicalize → v2 snapshot → new commit id (seq/branch preserved) → summary with **`DiffSummary::default()` (original diff lost)**. **Unreadable commits silently skipped** (refs keep old ids). Refs rewrite only if any ref points into the remap, through the funnel with fixed tx id `migration_v1_to_v2`. Reflog rewrite **non-atomic** (remove file, re-append one-by-one — crash ⇒ truncated reflog). Ledger written with `success=false`, then schema publish, marker removed last. Failure: if refs already published ⇒ `RecoveryRequired` journaled, marker retained, repo blocked; else wipe + copy-backup + remove marker with **all errors ignored** (copy failure ⇒ repo exists only in `.bak-` dir).
  - **Crash recovery** (`migration/recovery.rs`): no marker ⇒ nothing; schema==target ⇒ clear marker; else restore-safe iff no before-evidence journaled (regardless of current manifest!) ⇒ wipe (except `lock`) + copy backup; incomplete backup ⇒ just remove marker+backup (assumes source untouched). Journal read failure ⇒ append `RecoveryRequired`, marker retained.
  - **Production backdoor:** `check_migration_crash_point` (`recovery.rs:59`) matches env var `OCTAVIUS_MIGRATION_CRASH_POINT` ⇒ `process::exit(99)` at 11 points — **compiled into production, no `cfg(test)` gate**. (Subprocess crash tests B1–B11 depend on it.)
- **Dev bins:** `vcs_cli.rs` hardcodes project dir + project id, opens/initialises a repo on every run, `gc` runs real GC with grace 0, unknown commands exit 0, missing args panic (direct indexing). `scale_bench.rs` manual-only ("NOT a performance acceptance test" per its doc), `unwrap()` panics on NaN samples/missing fixtures, `walk_dir` follows symlinked dirs (cycle risk).

---

## 9. File format layer (`octavius-format`)

- Disk project file = **bare pretty `Project` JSON**, no envelope (`lib.rs:113-116` `encode_project_file`). `Project.version=2` is the in-band marker.
- `decode()` (`lib.rs:143-223`) accepts 3 shapes: versioned envelope `{format,schema_version,…}` (IDs `octavius.project/.snapshot/.commit/.recovery`, `CURRENT_SCHEMA_VERSION=1`, `MIGRATIONS=&[]` — migration loop is dead code; `found>1⇒TooNew`, `<1⇒TooOld`), legacy envelope `{schemaVersion,…}`, bare Project JSON + `migrate_legacy_transition_placement` (missing placement ⇒ `BETWEEN` if incoming clip else `OUT`). `encode_enveloped` exists but has **no shell caller** — desktop always writes bare pretty.
- `atomic_write` (§3): temp+fsync+rename-with-Windows-retry; dir-sync no-op off-Unix.
- **Autosave rotation** (`autosave.rs`): `Auto-Save/<stem>-<timestamp>.octavius` beside project + rotation — **library-only, zero shell uses**.
- **Recovery sessions** (`recovery.rs`): `<assets_base>/Recovery/<unixms-pid>/{snapshot.octavius,session.json,session.lock}`, OS-exclusive lock, scan skips live-locked sessions, discard validates containment. Implemented but **unreachable in prod** (sole TS caller gated by §0; nothing calls `mark_clean`/shutdown in shell).
- Three schema-version namespaces: `Project.version=2` vs format envelope `=1` vs VCS objects `=2` vs legacy envelope `schemaVersion=1`. A VCS `octavius.snapshot` envelope routed through format `decode()` would reject as TooNew — it isn't routed there (VCS has its own reader), but the naming collision is a trap.

### Undo history (`octavius-core/src/history.rs`) — distinct from VCS

In-memory only. `MAX_DEPTH=120` (TS mirror uses 10 — intentional divergence), `MAX_HISTORY_BYTES=64MiB` across both stacks, newest entry never evicted. Entry kinds: full `Snapshot(String)`, `ParamDiff`, `Clips(ClipDelta)`, `Patch(ClipPatch)`, `Split(SplitDelta)`. Exact deltas only for Add(non-duplicate)/Delete/Split/Update/Trim/Move/TrimEdge; everything else falls back to Snapshot. Undo/redo transactional (failed apply leaves stacks untouched). Native `replace_project` drops native undo — TS hydrate also calls `resetHistory()`.

---

## 10. Tauri bridge (`commands/vcs.rs`, `historical_preview.rs`, registered `app.rs:17-70`)

All return `Result<T,String>` (`format!("{e:#}")`) except the Phase-4 async set (`VcsCommandError{category,message}`).

### Core sync commands

| Command | Args | Notes |
|---|---|---|
| `octavius_vcs_current_state` | — | `is_dirty = current_revision != saved_revision` |
| `octavius_vcs_save_version` | `message?,description?,thumbnailBase64?` | Engine commit **before** file persist; persist-fail ⇒ Err ("saved to history, but…"), `saved_revision` NOT advanced. Bad base64 silently → `None` |
| `octavius_vcs_get_graph` / `list_versions` / `compare_versions` | compare: `baseCommitId?,targetCommitId` (`base=None` ⇒ diff vs in-memory current) | list = first-parent walk |
| `octavius_vcs_switch_branch` | `targetBranchId` | Fail-closed on dirty revision. **Engine HEAD moves before file persist** — persist-fail ⇒ partial state (store still old branch, HEAD new; comment acknowledges reopen-to-recover) |
| `octavius_vcs_create_branch` | `name,fromCommitId?,color?` | — |
| `octavius_vcs_restore_version` | `commitId,createNewVersion` | Persist-before-hydrate |
| `octavius_vcs_preview_version` | `commitId` | Read-only decode + closure validation |
| `octavius_vcs_historical_export` | `commitId,outputPath,assetDir,fps,width,height,…` | Snapshot's own timebase used (`fps` pair passed `None,None`); relative output resolved vs project dir |
| `octavius_vcs_combine_branches` | `sourceCommitId,resolutions?,expectedHeadCommitId?` | Tagged `Success{commit_id,project} \| Conflict{conflicts,partial_project}` |
| `octavius_vcs_create_milestone` / `delete_milestone` / `rollback_branch` | — | — |
| `octavius_vcs_scan_recovery` / `recover_candidate` / `discard_recovery_candidate` / `trigger_recovery_snapshot` | — | **Not engine-gated** (scan/recover don't call `ensure_vcs_engine`); recover deliberately does NOT advance `saved_revision` (recovered work stays dirty); session-dir delete after hydrate — delete-fail ⇒ Err despite successful recovery. Trigger: 5s debounce / 30s max-wait, only if revisions differ |

### Phase-4 async commands (backend-only — TS wraps only `cherryPick`)

`revert_commit`, `cherry_pick` → `Published{commit_id,message,project} | Conflict{…}`; `list_milestones`, `update_milestone`, `unprotect_milestone`, `render_dependency_manifest`, `verify_render_dependencies`, `history_page`, `verify_integrity`, `garbage_collect{gracePeriodSecs?,dryRun}`, `list_blocking_transactions`, `abandon_conflict`, `resolve_conflict`. Error taxonomy (`map_vcs_err`) string-matches markers: `WouldBlock→stale_head`, `NotFound→not_found`, `InvalidData+"Resolution failed"→conflict_rejected`, `+"RefsManifestCasMismatch"→concurrent_cas`, `+"WorkingTreeDirty"→working_tree_dirty`, `+"BranchIdentityMismatch"→branch_mismatch`, `PermissionDenied→permission_denied`, `"RecoveryRequired"/"AbandonRefused"→recovery_required`, `"Conflict:"→conflict_blocking`, else `invalid_operation`/`internal`.

### Shared choke points & risks

- `persist_project_file` (`vcs.rs:84-94`): writes file **only if** `current_project_path` is `Some`; untitled projects silently no-op Ok ⇒ every persist-before-hydrate guarantee evaporates for new/unsaved projects.
- `hydrate_and_broadcast` (`:55-74`): `replace_project` → invalidate caches → `sync_project_assets()?` → `sync_preview_matte()?` → emit. Mid-hydrate failure ⇒ store already replaced + file persisted, but event never fires and caller gets Err ⇒ TS mirror diverges until next poll.
- Events: mutations emit `octavius://vcs-changed`; TS re-dispatches DOM event and also locally after success ⇒ modal refreshes twice (idempotent).

### Historical preview session (`historical_preview.rs`)

`preview_begin{project:Value,commit_id}` → binding `{version,context_kind,context_id,generation,revision,timebase_num,den}`; `preview_frame{time_ms,width,height}` → ack (spawn_blocking); `preview_end()`. Owns private `Arc<Project>` snapshot + media cache; freezes live transport at entry, restores anchor on end; publish-lock + cancel flags prevent late frames; replacement cancels previous session. **Design-isolated: never hydrates the live store** (test asserts live id/revision/generation unchanged). Residual risks:

1. TS `endHistoricalPreview` expects boolean (`===true`); Rust returns unit ⇒ always `false` (caller ignores — latent).
2. If `end()` rejects, exception propagates: context exit + audio restore never run ⇒ preview stuck; callers `await exitHistoricalPreview()` unguarded before restore/switch/rollback/cherry-pick/combine ⇒ those actions abort.
3. Re-entrant preview: previous session's frozen-transport record dropped; new session captured `was_playing=false` (already frozen) ⇒ native doesn't resume live transport on exit (TS audio may — split-brain).
4. Frame errors swallowed (`void deps.frame(...)`); hard fetch-failure returns Err to a void caller.
5. Preview project bypasses publication gate (serde parse + render budget only). Media resolves against **current** project's assets dir — historical paths from another identity hit drift policy ⇒ plausibly missing-media frames.

### Render dependency manifest (`operations/render_manifest.rs`)

`build_render_manifest` (infallible): media assets (required, integrity=provenance sha), uploads (required even when path `None`), fonts (**synthetic default path `fonts/{post_script_name}`** — contradicts the "NEVER substitutes defaults" doc claim), mask entry **always** emitted (required iff rotoscope/mask details present), ABI entry (`export-snapshot:2`). `manifest_sha256` hashes **entries only**. `verify_render_manifest`: engine entries (`render_abi`, `mask_segmentation_runtime`) auto-verified with **no check**; http/ftp URLs ⇒ `skipped_non_file` (does not affect `ok`); existence-only when no integrity hash (uploads/fonts); **never recomputes `manifest_sha256`**, schema version, or duplicates. `ok = missing_required.is_empty() && integrity_failed.is_empty()`.

---

## 11. Editor UI (`apps/editor-ui/src/features/editor/history/`)

Mounts: `HistoryWorkspaceModal` + `SaveVersionDialog` in navbar (only when `vcsState`, i.e. never in prod per §0); `RecoveryDialog` + `HistoricalPreviewBanner` in editor.

### Actually wired to native (source-level)

- **Save version** — dialog + Ctrl+S path; thumbnail captured from first canvas (JPEG 0.7), silent `null` on failure. Rust writes `thumbnails/<commit>.jpg` but **no read command/DTO field exists ⇒ thumbnails are write-only**; inspector always shows static "No thumbnail".
- **Restore** — always `createNewVersion=true`, no confirm dialog. Compare-tab Restore same.
- **Switch branch** — dropdown → hydrate. Empty-branch switch returns native `None` ⇒ UI falsely reports "unavailable outside the desktop app".
- **Rollback** — `window.confirm` then native. **Cherry-pick** — Published ⇒ refresh; Conflict ⇒ count-only notice, `partial_project` + resolutions **discarded** (no resolution UI — dead end, unlike Combine).
- **Create branch** — name clean = trim/spaces→`-`/lowercase; invalid ⇒ silently does nothing, dialog hangs open.
- **Combine** — Conflict ⇒ per-conflict ours/theirs (default **ours**), re-call with resolutions; Success ⇒ hydrate (double hydrate: native already broadcast). **[Fabricated]** branch HEAD = first graph node seen for that branch (not necessarily the head); `created_from=null, archived=false` invented. Null outcome (disabled) ⇒ silent.
- **Milestones tab** — **[Fabricated]** every graph-derived milestone gets a hardcoded `PROTECTED` badge; `GraphNode.milestones` carries names only (no id/protection flag), list loses milestone id/created_at.
- **Compare tab** — clips+tracks only; transitions section declared but absent; errors only `console.error` (blank body); initial base id from mount-time prop (stale on async load).
- **Historical preview** — `HISTORICAL_PREVIEW_AVAILABLE=true` hardcoded despite §0 ⇒ Preview button enabled, then fails; modal closes anyway after failure.
- **Recovery dialog** — scan on mount + on change event; discard handler ignores returned `ok` and announces success regardless.

### Dead / orphaned / static

- `history-versions-tab.tsx`, `history-graph-tab.tsx` — **zero importers** (modal re-implements inline). Their Export uses client defaults `fps=30, 1920×1080, assetDir=""` — wrong aspect for the default 1080×1920 sequence; Rust ignores the fps pair but width/height pass verbatim. Versions-tab `filterMilestonesOnly` state never used in filter.
- Inspector fabrications: author hardcoded `"You"`; Audio/Masks/Media badges literal `—`; Clips badge sums added+modified (excludes removed); lane legend hardcodes "Main"/"Director Cut"; DAG maps all non-zero lanes to one y (branches >2 overlap); version-row `…` button only re-selects; branch-delete trash permanently `disabled` (honest title).
- Copy bug: empty-state says "press Ctrl+S to create your first permanent milestone" — Ctrl+S creates a version (and in prod silently does nothing).

### TS hydrate (`bridge/native-authority-hydrate.ts:43-64`)

Restore-class flows: `fenceProjectSwitch` → `LOAD_PROJECT{skipHistory}` → `resetHistory()` (TS undo destroyed — correct under native authority, destructive otherwise) → keyframes from `keyframesByClip` **only** (legacy `Project.keyframes` never read) → clock sync → `refreshNativeHistoryState` (native undo dropped by `replace_project`) → matte staging fire-and-forget with silent `.catch`. No confirmation snapshots: restore/switch/cherry-pick execute immediately; only rollback confirms.

---

## 12. What actually persists work today

1. **TS localStorage autosave — only cross-launch persistence** (decided B7.1): key `acs_project_v1`, compact JSON; unreadable data preserved under `acs_project_v1_recovery`, autosave refuses to overwrite if preservation failed. 800ms debounce / 5s max-wait, idle-flush, `pagehide` flush folds in live playhead; `SET_PLAYHEAD` alone never schedules.
2. **Boot:** storage (with legacy migrations) → `LOAD_PROJECT{skipHistory}` → native hydrate (does not set `current_project_path`, does not touch `saved_revision` ⇒ post-boot `is_dirty` compares bumped revision vs stale counter).
3. **Explicit file save:** dialog-token-only destination; bare pretty JSON; **deliberately does not advance `saved_revision`** (file save ≠ version); sets `current_project_path`, clears VCS engine cache.
4. **Native recovery journal:** implemented, unreachable in prod (§9).
5. **VCS repo:** never created in prod (§0).
6. `saved_revision` advances only on VCS writes and new/load — not on file save, boot hydrate, or recovery. With VCS off it's write-only bookkeeping.

Untitled-project durability depends entirely on localStorage reacting to `LOAD_PROJECT` within the 800ms debounce window.

---

## 13. Evidence — what the test suite proves (and doesn't)

```
cargo test --manifest-path rust/engine/Cargo.toml -p octavius-vcs
→ 81 test binaries, 621 passed, 0 failed, exit 0   (run twice)
```

**Proves:** publication-gate fail-closed byte-preservation (`merge_publication_validation_test`, `resolution_scope_test`); CAS/generation invariants; journal folding + corruption refusal (torn line fails closed at every best-effort stage); subprocess crash recovery B1–B11 + compensation matrix cw1–cw10 + recovery matrix; merge presence/ordering/resolution-scope (incl. failed resolution leaving HEAD **and persisted bytes** unchanged after reopen); per-adapter read/write/diff/plan contracts + `write_candidate` rollback; GC safety (reachable survives, dry-run observational, idempotent); migration crash B1–B11 + idempotence + ambiguous-rate reporting; N1 data-loss-precondition + N1H symlink hardening (incl. fresh-process); cross-process lock rejection; durability items 9–15/68 save→branch→merge→restore→reopen lifecycles.

**Does not prove:** the 4 stub adapter merges (untested — suites exercise the central engine); Audio/Text/Transition/Caption write-deletion; Project `id` diff/merge; semantic-diff coverage of name-only edits / track membership / source markers / fonts; temporal schema validation in production paths; power-loss durability; anything about the disabled production wiring or UI behavior.

---

## 14. Risk register (ranked; silent-edit-loss first)

1. **Disabled in prod** (§0) — users have no version history at all; Ctrl+S is a silent no-op with no notice.
2. **Adapter merge stubs ×4** (§7) — any future caller of `registry.merge(media|markers|fonts|library)` silently discards theirs. Declared Full tier; coverage report lies; no test catches it.
3. **Central merge silent-ours** — entire `UiState` except marks, `Project.id`, `show_upload_modal`; stale `effect_ids` on empty-stack presence fast-paths; duplicate-id Vec→HashMap last-wins collapse; mask-bag sibling keys revert to base.
4. **Unresolvable conflict classes** via public Ours/Theirs API (order, keyframe-track, mask/details, source-marker, relationships-closure, and refused scalar arms §6.6) — fail-closed, but a user-facing deadlock: combine/revert/cherry-pick can reach states the UI cannot resolve.
5. **No dirty guard on combine/revert/cherry-pick** — materialize overwrites unsaved working-file edits. `save_candidate_version` unlocked TOCTOU. `materialize_target` absent-file success no-op (repo claims saved; file missing).
6. **Windows durability ceiling** — no dir fsync anywhere; working-file swap remove+rename gap; backup never fsynced. Process-crash ≠ power-loss.
7. **Integrity bypasses (legacy paths)** — commit-read fallback accepts by embedded id alone; DAG loader skips unreadable commits, never verifies filename↔hash; object writes accept pre-poisoned files (`exists()`⇒Ok, write hash unvalidated, `split_at(2)` panic risk); dag-index validates counts, never contents; chunked read skips `validate_object_hash` before manifest path join.
8. **`abandon_conflict` gap** — reads `recovery/before_<txn>.octavius`, a path **no code writes** (`begin` writes `tmp/txn/<id>/project.before.bin` instead), via `fs::write`+swap **without hash verification**; absent file ⇒ working file unrestored yet transaction still marked `Abandoned`.
9. **Zstd label = Gzip bytes** on both encode and decode (`objects.rs:29`, `reader.rs:195`) — codec field lies; real Zstd payloads fail, and "Zstd" data is gzip.
10. **Migration hazards** — prod env-var `exit(99)` backdoor; unreadable commits silently skipped; non-atomic reflog rewrite; original diff summaries destroyed; failure-restore errors all ignored.
11. **Residual path risks** — write-path object joins (unvalidated hash), chunked-manifest path, `release_lease` deletion, staging txn-id joins, thumbnail unbounded symlink read, reflog/journal append symlink-follow with no append-side caps (appends can brick later reads), safety-ref existence via `is_file()` on unvalidated id.
12. **GC overclaim + coverage holes** — counters before deletion, results discarded; summaries/reflogs/thumbnails/journals/staging never swept; integrity check misses detached HEAD/safety/parents/chunks/transactions.
13. **Panic inventory** — char-boundary slicing on unvalidated ids in delta/history paths; generation overflow at `u64::MAX`; `CommitObject::create` empty-id on serialize failure; dev-bin arg indexing/unwraps.
14. **Stale-documentation corrections** (older skill/doc claims vs this tree): combine **now** uses `find_unique_merge_base` (no `unwrap_or(ours)`); flip/anchor **are** owned (`ClipTransformAdapter`, 15 paths); preview **no longer** hydrates the live store (isolated session); branch-switch dirty guard exists but is file-hash-based and skippable when the file is absent; selective restore **still** has no production path; `Info` severity does not exist.

Additional smaller honesty items: `get_branch().created_from_commit_id` always `None`; `sync_projections` never cleans stale head files; `list_branches` tie-order nondeterministic (HashMap + sort by `created_at` only); `RefsTransitionPrepared` mislabels diagnostic stage; safety-op audit trail mislabelled as milestone tx types; `UiState::default()` (hand-written: zoom 1.0, crop 1920×1080) diverges from serde defaults (zoom 0.1, crop 0×0) — which you get depends on deserialization path; render-manifest "NEVER substitutes defaults" doc contradicted by synthetic font path; semantic-diff fabrications (§7.2).

---

## 15. Eight-state classification (per Octavius engineering standards §16)

| Feature | State |
|---|---|
| Engine core: save/branch/switch/combine/restore/rollback/revert/cherry-pick, transactions, journal recovery, GC, integrity, migration | Implemented · Unit/Contract/Integration/E2E-tested (in-crate) · Audited (this report) — **not production-integrated (disabled)** |
| Selective restore (`plan_restore` → candidate pipeline) | Adapter plans Implemented + unit-tested · **production path Not implemented** |
| Adapter-level merge for media/markers/fonts/library | **Not implemented** (stub); merge exists only in central engine |
| Branch delete | **Not implemented** |
| Render-manifest verify | Implemented partially (`manifest_sha256` never recomputed) |
| History UI | Partially wired, **disabled in prod**; thumbnail read / milestone-protection display / cherry-pick conflict UI: Not implemented or fabricated |
| Power-loss durability | Not implemented on Windows; **process-crash**: implemented + subprocess-tested |
| Autosave folder rotation | Implemented in library, unused by shell (Deferred) |

---

## 16. Further work — enablement checklist (do in this order)

Do **not** flip `VCS_ENABLED` (either switch) until at least items 1–5 are resolved; flipping converts a safely-off system into a silently-lossy one.

- [ ] **1. Merge-stub honesty:** either implement Media/Markers/Fonts/Library adapter `merge()` delegating to central semantics, or drop `MERGE` from their declared capabilities (and make `coverage_report` reflect reality). Add tests that call `registry.merge` for these four.
- [ ] **2. Dirty guards:** add working-tree dirty checks (same pattern as `switch_branch`) to combine/revert/cherry-pick before materialize; re-read base project under lock in `save_candidate_version` or pass expected-head/revision through save paths.
- [ ] **3. Unresolvable-conflict decision:** expose `TakeValue`/`Order` resolutions through the public map + Tauri DTO + UI, or explicitly product-decide that order/keyframe/mask conflicts block combine for involved entities (and surface that in UI instead of a dead-end dialog).
- [ ] **4. `abandon_conflict` repair:** make it restore from `tmp/txn/<id>/project.before.bin` (hash-verified) or have `begin` also write the recovery copy it reads; add a test that abandon actually restores working bytes.
- [ ] **5. Silent-ours decisions:** merge or explicitly document-as-transient: `UiState` beyond marks, `Project.id`, `show_upload_modal`, stale `effect_ids` on empty stacks, mask-bag sibling keys, duplicate-id Vec collapse.
- [ ] **6. Windows durability:** decide acceptable ceiling and document it (dir-fsync is impossible via current abstraction on Windows; consider flushing via parent-handle `FlushFileBuffers` equivalents or accept + document process-crash-only guarantee). Fsync the swap backup before removing dest.
- [ ] **7. Integrity hardening:** verify-on-write for pre-existing object files; validate hash before all path joins (objects, chunked manifests, safety, staging, leases); remove or hash-gate the legacy commit-read fallback; make GC report count only successful deletions.
- [ ] **8. Migration backdoor:** gate `OCTAVIUS_MIGRATION_CRASH_POINT` behind `#[cfg(test)]` (move crash tests to a test-only binary/feature) before any release build enables migration.
- [ ] **9. Zstd honesty:** either implement real Zstd or rename/reject the codec label so stored data matches its declaration.
- [ ] **10. Selective restore production path:** wire `plan_restore` → candidate → gate → save behind an engine+Tauri+UI entry point (adapter layer already exists and is tested).
- [ ] **11. Branch delete** (or remove the UI trash affordance permanently).
- [ ] **12. UI truthfulness:** milestone protection from real DTO fields, author from commit author, thumbnail read command (or remove capture), combine-dialog branch heads from `current_state`/refs (not graph-node guessing), cherry-pick conflict surface, preview availability tied to actual enablement, remove or wire the two orphaned tabs.
- [ ] **13. Semantic-diff gaps:** clip name, track `clip_ids`, anchor_x/y, canonical caption keys, fabricated `audio_effect_filter` detail.
- [ ] **14. Enablement drill:** flip both switches in a test build; run create→save→branch→independent edits→merge→conflict→restore→reopen-in-fresh-process E2E through the **UI** (not just crate tests); verify no `.octavius-vcs` surprises for untitled projects.
- [ ] **15. Doc hygiene:** update stale claims (severity `Info`, "NEVER substitutes defaults", preview hydration, combine merge-base history) in `VCS_MASTER_IMPLEMENTATION_CHECKLIST.md` / `INDEX_AND_HANDOVER.md` when their owning items close.

---

## Appendix A — Key file map (where to look first)

| Concern | Files |
|---|---|
| Facade/API | `octavius-vcs/src/lib.rs` (`VcsEngine`) |
| Gate + shared op plumbing | `src/operations/mod.rs`, `src/operations/finite_gate.rs` |
| Save paths | `src/operations/save.rs`, `src/adapter/registry.rs` (`write_candidate`) |
| Combine / delta | `src/operations/combine.rs`, `src/operations/delta_apply.rs` |
| Branch / switch / restore / rollback | `src/operations/branch.rs`, `src/operations/history.rs` |
| Merge core | `src/merge/mod.rs`, `presence.rs`, `entity.rs`, `ordering.rs`, `cycles.rs`, `resolve_scope.rs` |
| Relationships | `src/relationships/{validation,projection,keyframes,edge}.rs` |
| Adapters (17) | `src/adapter/*.rs`; schemas `src/schema/*_schema.rs` |
| Diff | `src/diff/{mod,types,clips,subsystems}.rs` |
| Refs/CAS | `src/repository/refs_manifest.rs` |
| Journal/recovery | `src/transaction/{manager,event,view,staging,recovery,conflict,refs_publication}.rs` |
| Objects/chunks/canonical | `src/{objects,objects_chunked,canonical}.rs`, `src/repository/{objects,reader}.rs` |
| GC/integrity/lease | `src/maintenance/{gc,gc_roots,integrity,lease}.rs` |
| Migration | `src/migration/{v1_to_v2,recovery}.rs` |
| Dag/index | `src/{dag,dag_index}.rs` |
| Format/atomic/recovery | `octavius-format/src/{lib,atomic,autosave,recovery}.rs` |
| Model/time/keyframes/undo | `octavius-core/src/{model,time,timebase,keyframes,history,commands}.rs` |
| Tauri DTOs | `apps/desktop/src-tauri/src/commands/vcs.rs`, `src/historical_preview.rs`, `src/state/core.rs` |
| TS bridge/UI | `apps/editor-ui/src/features/editor/bridge/native-vcs-client.ts`, `.../history/*`, `.../layout/editor-storage.ts` |

## Appendix B — Proving tests by area (all passing at audit time)

| Area | Test files |
|---|---|
| Crash/process recovery | `tests/subprocess_crash_test.rs`, `tests/subprocess_crash_post_publication.rs`, `tests/compensation_crash_test.rs`, `tests/crash/recovery_matrix.rs`, `tests/crash/journal_folding.rs`, `tests/crash/staging_publication.rs`, `tests/crash/same_process_failure.rs` |
| Journal/transaction integrity | `tests/journal_integrity_test.rs`, `tests/r2_journal_integrity_correction_test.rs`, `tests/transaction_lifecycle_integrity_test.rs`, `tests/m5_batch_a_witness_test.rs` |
| Refs/CAS/generation | `tests/storage/refs_manifest.rs`, `tests/generation_invariants_test.rs`, `tests/refs_id_security_test.rs` |
| Open/init fail-closed | `tests/n1_remediation_test.rs`, `tests/n1_symlink_hardening_test.rs`, `tests/repository_open_recovery_test.rs` |
| Merge | `tests/merge/{merge_base,presence_matrix,ordering,entity_merge,media_marker,accumulation,opaque_fail_closed,resolution}.rs`, `tests/{effect_merge,mask_merge,clip_transform_merge,keyframe_merge,media_merge}_test.rs`, `tests/resolution_scope_test.rs`, `tests/resolution_inner_test.rs`, `tests/resolution_font_test.rs`, `tests/conflict_isolation_test.rs` |
| Relationships | `tests/relationships/{dual_projections,validation_boundaries,composite_keyframes,keyframe_precision,normative_scenario}.rs`, `tests/relationship_integration_test.rs` |
| Adapters/registry | `tests/adapter_contract_test.rs`, `tests/core_adapters_test.rs`, per-adapter `*_adapter_test.rs` (audio, caption, clip_transform, color_grading, effect, font, keyframe, library, marker, mask, media, text, transition) |
| Publication safety | `tests/merge_publication_validation_test.rs` (failed merge ⇒ repo byte-identical), `tests/δelta_apply_test.rs`, `tests/rs2_gate_coverage_test.rs` |
| Lifecycle/E2E (in-crate) | `tests/e2e_lifecycle_test.rs`, `tests/user_journey_e2e.rs`, `tests/acceptance/nine_step_scenario.rs`, `tests/durability_item{9,10,11,12,13,14,15,68}_test.rs` |
| GC/integrity | `tests/gc_safety_test.rs`, `tests/gc_scale_test.rs` |
| Migration | `tests/migration_runner_test.rs`, `tests/migration_crash_recovery_test.rs` |
| Storage hardening | `tests/input_hardening_test.rs`, `tests/metadata_security_test.rs`, `tests/chunked_snapshot_test.rs`, `tests/canonical_envelope_v2_test.rs`, `tests/dag_index_test.rs` |
| Fault injection (in-src) | `src/operations/m3_fault_injection_tests.rs` (restore swap faults), `src/operations/m4_branch_identity_tests.rs` (branch-identity guard), `src/operations/m5_batch_a_fault_tests.rs` (publication protocol) |

*End of audit. Next step when resuming: §16 checklist, item 1.*
