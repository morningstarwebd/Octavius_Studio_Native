# Code Cleanup & Production-Readiness Implementation Plan

> **Status:** ACTIVE BACKLOG — implementation authorized, to be executed phase-by-phase.
> **Created:** 2026-11-27.
> **Provenance:** the read-only static analysis delivered in chat on 2026-11-27 (five parallel deep-read passes over `apps/editor-ui`, `apps/desktop/src-tauri/src`, `rust/engine/crates`, `verify/`, and repo config/CI, with direct spot-checks of the highest-severity findings).
> **Nature of the findings:** static observations with exact source evidence. **None has been confirmed by a failing regression test or a runtime reproduction yet.** Treat every item as a high-confidence investigation target, not as proof that a failure occurs in every packaged build. Proving the defect is step one of every work item.

---

## 0. How to use this document

This is the implementation backlog and the operating contract for the coding agent. It is deliberately written as a phase program, **not** as a single giant cleanup operation.

**Initial assignment:** complete Phase 0, then implement P0-2 through P0-8 in small, independently verified changes. Keep P0-1 as a separate documentation/instruction-safety change. Do not proceed to P1 until the P0 set is verified.

**Definition of done for any item:**

1. A regression test (or an explicit before/after capture for UI-only work) exists and **fails against current behavior**.
2. The smallest safe correction is applied; no unrelated refactor is bundled with it.
3. The same test now passes, plus the surrounding focused suite.
4. Negative cases for security items are included (wrong path, traversal, wrong token, corrupt metadata).
5. Prior behavior and UI are demonstrably unchanged outside the defect — screenshots/DOM snapshots for UI, dispatch counts for editor state, verbatim test tails for everything.
6. The completion report (§7) is updated with evidence, not claims.

---

## 1. Non-negotiable rules

| # | Rule | Consequence of violation |
|---|---|---|
| R1 | **Protect the working tree.** Do not reset, stash, clean, restore, overwrite, commit, push, or check out existing work. There are staged deletions, modified files, and untracked additions that belong to in-flight feature work. Phase 0 exists to identify them. | Unrecoverable loss of user work. |
| R2 | **No broad refactors during bug fixes.** One defect per change. Do not bundle a security fix with an architectural rewrite. | A regression cannot be attributed to a specific change. |
| R3 | **Prove each defect before fixing it.** Failing regression test first, smallest correction second. | A "fix" that never reproduced the defect cannot be shown to help. |
| R4 | **Preserve behavior and UI.** No feature removal, visual redesign, or deletion of legacy modules merely because static analysis finds no importers. Archive or isolate only after dependency verification. | Damage to features/DOM the user explicitly forbade. |
| R5 | **Require evidence, not just a green build.** Verbatim test tails, negative security cases, before/after captures, and real desktop-shell checks where necessary. A green suite alone is not proof of production integration. | False confidence. |
| R6 | **Never weaken a gate to make it pass.** Every bridge-wiring allowlist entry must cite a real contract test that quotes the exact key. | The gate stops detecting the drift it was built to detect. |
| R7 | **No destructive Git or repository operations.** No `git clean`, `git reset --hard`, `git checkout --`, force-push, or deletion of the donor repository or any feature work without explicit authorization. Version-control actions are out of scope for this program. | Hard-to-reverse damage. |

**Additional stance:** treat the analysis IDs below as *investigation targets*. If a targeted test shows an item does not reproduce on the current tree, record that as evidence and close the item as "not reproduced" — do not invent a fix for a nonexistent defect.

---

## 2. Finding index and phase map

| ID | Finding (short) | Severity | Phase |
|---|---|---|---|
| P0-1 | `docs/AGENTS.md` is a live prompt-injection / instruction-confusion vector | Critical | 1 (separate doc change) |
| P0-2 | Arbitrary file + recursive directory deletion via VCS recovery IPC | Critical | 1 |
| P0-3 | Recovery scan deletes directories that still contain a snapshot | Critical | 1 |
| P0-4 | Six VCS success paths report success despite failed disk writes | Critical | 1 |
| P0-5 | Schema version truncated `u64 → u32` before TooNew check | Critical | 1 |
| P0-6 | Export runtime accepts unauthenticated WebSocket commands | Critical | 1 |
| P0-7 | Unsanitized IPC paths → arbitrary write / read / exfiltration | Critical | 1 |
| P0-8 | Permissive WebView CSP + broad asset scope | Critical | 1 |
| P0-9 | Bridge-wiring gate red (57 failures) on every push/PR | High | 6 |
| P1-1 … P1-10 | React state/bridge correctness and lifecycle | High | 4 |
| P1-11 … P1-20 | Rust engine persistence / integrity | High | 2 |
| P1-21 … P1-28 | Tauri runtime, locking, subprocess, resources | High | 3 |
| P2-1 … P2-20 | Mock UI, duplicates, dead code, perf, oversized files | Medium | 5 |
| P3-1 … P3-14 | Docs, build, CI, release, hygiene drift | Low–Medium | 6 |

Full evidence for each ID is in the chat analysis; the essential evidence is repeated inline in the relevant phase below so this file can be used standalone.

---

## 3. Phase 0 — Working-tree protection and baseline

**Objective:** establish a documented, non-mutating baseline and identify exactly what belongs to the in-flight feature work. No source changes in this phase.

**Steps**

1. Capture and save (outside the repo, e.g. `%TEMP%`) the complete `git status --short`, `git diff --stat`, and `git diff --cached --stat`. Record the HEAD hash and date.
2. Classify every working-tree item as: *staged deletion*, *unstaged modification*, or *untracked addition*. Explicitly list the staged deletions of `apps/editor-ui/src/features/editor/data/caption-templates-motion-*` and `docs/motion-caption-presets/**`, the `MM` files (`caption-templates.ts`, `caption_templates_registry.rs`, `CAPTION_TEMPLATE_INVENTORY.json`, `extract-caption-template-inventory.cjs`), and the untracked `menu-adoption/`, `clip-context-adoption.ts`, `useClipAdoptionActions.tsx`, `encoder-capability-contract.test.ts`, `fixtures/`, `menu-adoption.test.ts`, `snapshot-keyframe-ids.test.ts`, plus the new `rust/export` crates and docs. **Treat all of it as user-owned.**
3. If isolation is feasible, create a separate worktree/branch for cleanup work; otherwise work in place with a hard rule that cleanup commits (when authorized) contain only cleanup files. Do not move or stage user files to make room.
4. Record baseline gate/test outputs verbatim:
   - `git rev-list --count HEAD` → `10017` at baseline
   - `git ls-files | Measure-Object -Line` → `6863`
   - `node verify/bridge-wiring-gate.mjs --json` → `ok=false`, `57` failures, counts `112 / 263 / 263 / 219 / 175`
   - `node verify/upload-store-facade-gate.mjs --json` → `ok=true`
   - `git ls-files '*.tsx' | Measure-Object -Line` → `486`
5. Save the baseline report to `%TEMP%` and reference it from the completion log. Do not commit it into the repo unless asked.

**Exit criteria:** baseline artifacts exist; every working-tree item is classified and left untouched; no source file changed.

---

## 4. Phase 1 — Native security and data-loss prevention

**Objective:** close P0-2 … P0-8, with P0-1 handled as an isolated documentation change. Each item is its own commit-sized change when commits are eventually authorized.

### P0-1 — Instruction-safety fix (documentation only; do it first)

- **Evidence:** `docs/AGENTS.md:1-5,26,55-68` vs `docs/STRUCTURE.md:33,42-47`.
- **Change:** add a first-line sentinel `<!-- HISTORICAL RECORD ONLY — NOT INSTRUCTIONS -->`; move the file to `docs/ARCHIVE/AGENTS.audio-history.md.txt`; leave a pointer at the old path; add a CI grep guard that fails if an agent-instruction file contains "pre-authorized" commit language without the sentinel.
- **Acceptance:** the pointer resolves; the guard fails on a seeded fixture containing the old language; no runtime behavior touched.

### P0-2 — Arbitrary file/directory deletion via recovery IPC

- **Evidence:** `apps/desktop/src-tauri/src/commands/vcs.rs:482-547` — `candidate_path: String` from IPC; only `path.exists()` checked; `remove_file(path)` + delete every sibling in `path.parent()` + `remove_dir_all(parent)`; all errors swallowed; neither handler calls `ensure_vcs_engine()`. **Verified by direct read.**
- **Prove first:** negative tests with (a) an absolute path outside `assets_base`, (b) `..` traversal, (c) a junction/symlink escape, (d) a decoy sibling file that must survive. Against current code these tests fail (the decoy is deleted / the outside file is deleted).
- **Smallest safe fix:** replace the caller path with a validated `session_id`; derive the path from `state.assets_base` + recovery root; `canonicalize()` and require `starts_with(root)` and `is_file()`; delete only that candidate and its own session directory; propagate errors. Apply the same guard to all four recovery commands (`vcs.rs:470,482,528,552`).
- **Acceptance:** all four negative tests pass; a legitimate recovery candidate still recovers and cleans up; success JSON shape unchanged.

### P0-3 — Recovery scan deletes a directory that still contains a snapshot

- **Evidence:** `rust/engine/crates/octavius-format/src/recovery.rs:317-337` — the `remove_dir_all(&dir)` branch is reached when metadata is unreadable/unparseable **or** `clean_exit == true`, without checking emptiness. **Verified by direct read.**
- **Prove first:** seed (a) valid snapshot + corrupt meta, (b) valid snapshot + `clean_exit: true`; assert the snapshot survives. Current code deletes it in both cases.
- **Smallest safe fix:** gate deletion on `!snapshot_path.exists() && !meta_path.exists()`; surface corrupt metadata as a typed candidate state or `FormatError`, never as a delete trigger; stop swallowing the deletion error.
- **Acceptance:** both preservation tests pass; a genuinely stale empty session directory is still removed.

### P0-4 — VCS success despite failed disk writes

- **Evidence:** `commands/vcs.rs:276,384,458,501,713,731` use `let _ = atomic_write(...)`; only `:131` propagates with `?`. Each still mutates the store, advances `saved_revision`, and emits `octavius://vcs-changed`.
- **Prove first:** fault-injection test with an unwritable destination; assert `saved_revision` unchanged and no event emitted.
- **Smallest safe fix:** convert each site to `?` **before** mutating state or emitting. Success JSON unchanged.
- **Acceptance:** the fault test passes for all six paths; one real restore/combine operation still succeeds end-to-end in the desktop shell.

### P0-5 — Schema-version truncation

- **Evidence:** `rust/engine/crates/octavius-format/src/lib.rs:145-153` — `let found = found_version as u32;` then TooNew check. **Verified by direct read.**
- **Prove first:** boundary tests with `1 << 32` and `u64::MAX` expect `FormatError::TooNew`; current code accepts them as schema 1.
- **Smallest safe fix:** `u32::try_from(found_version).map_err(|_| FormatError::TooNew { found: u32::MAX, supported: CURRENT_SCHEMA_VERSION })?` (or a dedicated `InvalidSchemaVersion`).
- **Acceptance:** boundary tests pass; schema 1–current files still load.

### P0-6 — Unauthenticated export WebSocket

- **Evidence:** `rust/export/crates/runtime/src/session.rs:55-58` (Hello ignores token); `runtime/src/server.rs:49-99` defines `is_allowed_origin` but `handle_connection` names it `_allowed_origins` and accepts unconditionally.
- **Prove first:** connect without token / with wrong origin and submit a job; assert rejection and no output file. Current code accepts.
- **Smallest safe fix:** token in `Hello`, constant-time comparison, call origin validation server-side before `accept_async`, bind token to connection state, remove LocalTrusted from release builds.
- **Acceptance:** wrong-token and wrong-origin tests rejected; legitimate local export job still completes.

### P0-7 — Unsanitized IPC paths (write and read)

- **Evidence:** `commands/system.rs:81-105` (`file_name` → `dir.join(name)` → `fs::write`; safe helper at `preview_perf.rs:268-269`); `commands/media.rs:666-692` (`out_dir` + `asset_id`); `commands/export.rs:195,355-389,408-414` (`output_path`/`asset_dir`); `commands/media.rs:701-717` (caller-named local file becomes an asset).
- **Prove first:** for each, a test with `..`, an absolute Windows path, and a UNC path showing escape outside the intended root.
- **Smallest safe fix:** one shared `pub(crate) sanitise_file_name`; derive roots from `state.assets_base` + project id; canonicalize + containment check; native file dialog for external imports; user-chosen export destinations through `octavius_export_save`.
- **Acceptance:** all negative tests pass; existing UI flows still produce files in the expected locations (verify in the desktop shell).

### P0-8 — WebView CSP and asset scope

- **Evidence:** `apps/desktop/src-tauri/tauri.conf.json:23` (`'unsafe-eval'`, `'unsafe-inline'`, broad `https:`/`wss:`), `:24-35` (`$HOME/Videos|Pictures|Music|Downloads/**`).
- **Prove first:** record current CSP and the exact hosts the app actually uses (from bundle URLs and dev config). Static comparison is acceptable here because this is config, not runtime behavior.
- **Smallest safe fix:** document/remove `'unsafe-eval'`; enumerate exact `connect-src` hosts; dev websocket in a dev-only config; narrow scope to `$APPDATA/projects/**` + paired export temp; add `frame-ancestors 'none'`, `referrer-policy`, `permissions-policy`.
- **Acceptance:** shell smoke test confirms editor, AI streaming, media search, and browser runtime still load; a config test asserts no `'unsafe-eval'` in release config.

**Phase 1 exit criteria:** every P0 item has a passing regression test including negative cases; verbatim test tails recorded; no feature behavior changed outside the defect; P0-1 landed separately.

---

## 5. Phase 2 — Persistence and state correctness

**Objective:** close P1-11 … P1-20. Keep native state authority intact.

**Dependency to resolve first:** the shared *view-only / undo predicate*. P1-11 (transport mirrors in undo history) and P1-18 (VCS canonical stripper omitting marks) must derive from **one** predicate. Define that predicate and its contract tests before changing either caller; otherwise the two classifiers will drift again.

| ID | Prove-first test | Smallest safe correction | Acceptance |
|---|---|---|---|
| P1-11 | Dispatch each of the 7 mirror variants (`changed_slices.rs:284-295`) and assert unchanged revision/history depth | Make `is_undoable` derive from the shared predicate instead of a second hand-maintained `matches!` (`reducer/helpers.rs:123-143`, `dispatch.rs:95-102,150-158`) | All 7 variants pixel-neutral and undo-free; real edits still undoable |
| P1-12 | Corrupt HEAD commit, assert `save_version` returns `Err` and refs unchanged | Distinguish NotFound from hash/I/O errors in `operations/save.rs:72-85` | Dedupe still works for genuine duplicates |
| P1-13 | Inject dir-sync failure, assert write returns `Err` | `sync_dir` → `io::Result<()>` on POSIX; propagate through `atomic.rs:72,104-113`, `staging.rs:207-211,319-321,481-489`, `preview-cache/store.rs:374-376` | Success path unchanged |
| P1-14 | Same-length/different-bytes destination is rejected | Hash destination before accepting the cache hit (`asset_store.rs:237-248`); propagate metadata errors | Identical-byte hits still fast |
| P1-15 | Malformed patch returns no revision bump | Return `false`/typed error on deserialization failure (`reduce.rs:670-679,791-809`) | Valid patches still apply |
| P1-16 | Serialization failure never stores `""` | `Result<_, HistoryError>` in `history.rs:70,95,129`; skip/report on error | Undo of normal edits unchanged |
| P1-17 | Huge/NaN duration cannot allocate billions of chunks | Cap `total_frames` with typed error; stream chunks; fix no-op truncate (`export_chain.rs:257-269`) | Normal dry-runs identical |
| P1-18 | `canonicalize_project` invariant to mark moves | Add `markIn`/`markOut` to `canonical.rs:16-42` via the shared predicate | No false commit on mark moves |
| P1-19 | Pause boundary changes produce a split — or the API stops claiming it | Implement `sentences.rs:5-8` behind typed config, **or** remove the `pauses` parameter | Choose one, document the decision |
| P1-20 | Lease release failure propagates; unparseable lease not pinned forever | Propagate errors in `lease.rs:27,53-58`; `gc.rs:235-244`; checked TTL arithmetic | Normal lease lifecycle unchanged |

**Phase 2 exit criteria:** focused Rust suites green with verbatim output; one full debug suite + acceptance cycle after the batch (one-cycle rule); native state authority preserved.

---

## 6. Phase 3 — Tauri runtime and performance safety

**Objective:** close P1-21 … P1-28. Measure before optimizing (R4/R5).

| ID | Evidence | Prove first | Safe fix |
|---|---|---|---|
| P1-21 | Lock 4 rule `cache.rs:131-133` violated at `dispatch.rs:220-226`, `mask_intel.rs:62-65,195-198` | Static test: fail if `media.snapshot(` appears in a block holding `store.lock()` | Clone project in its own statement so the guard drops before `snapshot()` |
| P1-22 | Heavy sync work in `async` commands: `mask_intel.rs:39,94,190,263-340`; `audio.rs:56-64,714-727`; `preview_stream.rs:55-77`; `system.rs:49-51` | `ping` latency while a long analysis is in flight | Wrap CPU bodies in `spawn_blocking`; copy `preview.rs:550-563` |
| P1-23 | `media.rs:707-710,814-860`: ffmpeg wait unbounded, cancel checked after return | Stub ffmpeg that never exits; assert cancellation bound | Bounded `try_wait()` loop + kill; guaranteed tmp cleanup |
| P1-24 | `media.rs:465-485,497-525,564-605`: unbounded uploads, lock across I/O, leaked staged file | Fail ingest and assert temp file gone | Cap uploads; clone path under lock, write outside; drop guard; `tracing::debug!` |
| P1-25 | `project.rs:96-115,148-162`: swap before fallible asset/matte sync | Inject `sync_project_assets` error, assert old store/path survive | Validate candidate first, then commit all fields together |
| P1-26 | `mask_intel.rs:220,263,284,286,340,362-368`: cancel entries leak on error | Force `stager.append` error, assert map empty | Drop guard cleanup + propagate `finish`/`sync` |
| P1-27 | `frame_stream.rs:194-218`: `debug_assert` only; release ships mismatched geometry | Short/long buffer rejected while stream stays attached | Runtime typed `StreamSend::InvalidPayload` |
| P1-28 | `preview_pipeline/scheduler.rs:20,29-37,50-52`: size ignored; `u64::MAX` sentinel vs legal index | Publish same index with two sizes, assert second is current | Store full key; `Option<u64>` |

**Phase 3 exit criteria:** responsiveness test passes; no unbounded wait or stale cancel entry; desktop-shell smoke test for preview, import, mask tracking, and upload.

---

## 7. Phase 4 — React correctness and lifecycle

**Objective:** close P1-1 … P1-10. **Characterize existing behavior before changing hooks** (undo depth, dispatch counts, screenshot/DOM).

| ID | Evidence | Prove first | Safe fix |
|---|---|---|---|
| P1-1 | `engine-provider.tsx:107` defaults `skipPlayhead` to `true`; readers in `editing-toolbar.tsx:68,79,87`, `object-selection-overlay.tsx:40,90`, `effects-tab/part_02.tsx:322`, `audio-graph-panel.tsx:70` don't opt out | Dispatch only `SET_PLAYHEAD`, assert split time / `timeMs` reflects new value | Add `useEnginePlayhead()` wrapper or opt out at each site + lint gate |
| P1-2 | `reducer.ts:869-872` mutates live `clip.details` and the history snapshot | Immutability + undo test with legacy `details.appliedEffects` | Copy before `delete` |
| P1-3 | `store.ts:356-414` `param_diff` ignores clip fields and `enabled` | Batch `UPDATE_EFFECT + MOVE_CLIP`; batch toggle+param; no-op batch | Require shallow equality of other fields before collapsing |
| P1-4 | `upload-store.ts:637` promises `skipHistory`; `:661-672` omits it | History depth unchanged after duration-extending insert | Pass `{ skipHistory: true }` |
| P1-5 | `agent-tasks.ts:99-103` subscribe has no `skipPlayhead` | Complete task, dispatch only `SET_PLAYHEAD`, assert redo still works | Add `{ skipPlayhead: true }` + optional teardown |
| P1-6 | `atomic-commands.ts:14-39`, `audio-range-ops.ts:73-109` bypass facade authority rule | Assert local history depth does not grow under authority | Use `dispatchEditorCommands`, or minimum `skipHistory: isNativeAuthority()` + `reconcileDecline` |
| P1-7 | `native-history-actions.ts:22-47` unserialized undo/redo | Delayed undo/getProject, assert newest revision wins | Serialize via router `enqueue` pattern or monotonic token |
| P1-8 | `use-pointer-drag.ts:37-42,53-61` stale callbacks; `use-raf-throttle.ts:18-40` no auto cleanup | Swap `onMove` mid-drag; unmount with pending frame | Read ref inside handlers; add unmount cleanup to hook |
| P1-9 | `engine-provider.tsx:86-94,127-135` `{} as Project` + swallowed selector errors | Throwing selector with no provider yields controlled fallback | Real empty project + dev warning |
| P1-10 | `audio-param-sync.ts:13-15` `seq` never compared | Out-of-order injected transport | Implement `lastAppliedSeq` or remove false claim/field |

**Phase 4 exit criteria:** the 280-file test suite green with verbatim tail; undo/dispatch-count characterization unchanged outside defects; UI screenshots for toolbar, caption, and audio panels.

---

## 8. Phase 5 — UI honesty and code consolidation

**Objective:** separate real functionality from mock UI, consolidate duplicates, clean up legacy modules safely, fix hot-path allocations. **Keep the existing visual design.**

- **Archive, never delete on suspicion** (R4): the ten unimported color modules (P2-6), mock keyframe dock (P2-2), and viewer components (P2-3) move to `archive/` or behind a clearly named flag only after a final deep-import/dynamic-registry sweep. Keep `// legacy — not mounted` headers.
- **Wire tab state additively** (P2-1, P2-5, P2-7): add optional `activeTool`/`activeTab` props and render the matching card, with "show all" retained as the default so current behavior is preserved.
- **Badge, don't fabricate** (P2-4): keep synthetic scope data for layout stability but add the amber "no frame" badge already used by compare, or draw an empty graticule.
- **Consolidate with characterization** (P2-9 … P2-13): duplicate `EditorCommand` union, `PropertyRow`, four scope capture stacks, Pexels hooks, legacy `useEngineState`. Capture dispatch counts and screenshots first; migrate one file at a time.
- **Lifecycle hygiene** (P2-14 … P2-16): `finally` for caption listener + tracked timers; revoke blob URLs; stable list keys.
- **Perf only when measured** (P2-19, P1-10): benchmark 2000 clips × 1000 `SET_PLAYHEAD` dispatches before memoizing; gate telemetry allocations behind `perfProbeEnabled()`.
- **Oversized files** (P2-20): split `audio-effect-graph.tsx` (1748) etc. along existing seams only, never merely to satisfy a line-count rule.

**Phase 5 exit criteria:** every moved file verified unreferenced; before/after screenshots for every changed panel; no visual redesign; dispatch counts unchanged for untouched paths.

---

## 9. Phase 6 — Build, CI, documentation and release readiness

**Objective:** close P0-9 and P3-1 … P3-14.

- **P0-9 bridge gate:** add an allowlist entry with `reason` + `ledger` + a real `*.test.*` file quoting the exact key for each of the 38 invokes and 3 events; remove the 8 stale `octavius_audio_*` entries only after confirming no UI reference; re-run to zero. **No blanket entries, no weakening the gate (R6).** Update the README count from 56 to the measured value.
- **P3-1/P3-2 metrics:** regenerate README badge/facts and React-file counts from a single script; add a CI step that fails on drift; keep the historical baseline clearly dated.
- **P3-3 stale comments:** docs-only rewrite of retired tokens (`_tick`, `PlayheadProvider`, `SET_PLAYER_REF`, `playerRef`, `octavius://preview-frame`, `preview_sink.rs`); add doc-drift gate tests.
- **P3-4/P3-5 release:** `build-release.ps1` must use `--manifest-path .../src-tauri/Cargo.toml --bin octavius-tauri-shell`; WiX must harvest `browser/` (mind ICE30 manifest collisions) or be retired for `tauri build`; fix the Slint description. Verify the actual desktop packaging path, not just the script.
- **P3-6…P3-8 CI:** identical push/PR filters with directory globs; pin actions to commit SHAs; add `permissions` and `timeout-minutes`; structured `deny.toml` ignores with expiry and a real advisories job.
- **P3-9…P3-14 hygiene:** move `verify/` evidence to `docs/…/evidence/`; narrow the upload-store facade gate or expand its targets; fix `apps/desktop/package.json` stale `../video-editor`; comment the empty root `Cargo.toml`; document both toolchain pins; convert debug prints to `tracing`.

**Phase 6 exit criteria:** bridge gate green with 0 failures and real contract tests; release script produces a staged exe; MSI/installer contains the browser runtime; CI filters match push and PR; all docs numbers reproducible from commands.

---

## 10. Deliberate non-goals / avoid list

- Do **not** delete the ten legacy color modules just because static import analysis finds no importers — dynamic imports, route registration, or runtime references may exist.
- Do **not** remove the mock keyframe dock or viewer components until their replacement paths are verified.
- Do **not** split the five oversized React files simply to satisfy a line-count rule — split along real architectural boundaries.
- Do **not** change native IPC contracts unnecessarily — strengthen validation while preserving existing frontend contracts wherever possible.
- Do **not** optimize rendering based on assumptions — measure allocations, lock contention, latency, and memory first.
- Do **not** weaken security gates to make CI pass.
- Do **not** commit, push, or delete the donor repository or any existing feature work without explicit authorization.
- Do **not** mix P0/P1 fixes with P2/P3 cleanup in the same change.

---

## 11. Verification protocol

1. **Suspiciously clean numbers get root-caused.** A max delta of exactly 0, a pass on an empty window, or an unexpectedly low gate count is a defect until explained.
2. **Every new guard gets mutation-checked:** break the guard, confirm the test reddens, restore, confirm green.
3. **Every test asserts a discriminating invariant.** A test that can pass on nothing is itself a defect.
4. **Verify before destroy.** Never kill a running process without a verified stale-binary or verified-hang reason. Killed runs are void in both directions.
5. **The gate suite is untouchable while running.** Queue source edits; apply them after it reports.
6. **No green claims without verbatim output.** Report actual test tails. Killed/incomplete runs report as "no result."
7. **One-cycle rule:** batch related edits, then one full verification cycle (debug full suite + release acceptance).
8. **Label everything:** measured vs unmeasured, debug vs release, Defender-scanned vs clean. This machine's Defender is active and exclusions are not permitted, so I/O-heavy benchmark numbers must be labeled as scanned.
9. **Microsecond-scale benchmarks:** n ≥ 5, report p50/p95.
10. **No estimates.** Execute, report status.

---

## 12. Completion report template

Each phase ends with a report in this form (append to this file or a dated sibling in the `Code cleanup/` folder):

```markdown
## Phase N completion — YYYY-MM-DD

### Scope
- IDs closed:
- IDs not reproduced (with evidence):
- IDs deferred (with reason):

### Evidence
- Verbatim test/gate tails:
- Negative security cases:
- Before/after captures (paths):
- Desktop-shell checks performed:

### Behavior and UI preservation
- Dispatch counts / undo depth before → after:
- Screenshots compared:
- Contracts intentionally unchanged:

### Risks and follow-ups
- Open items:
- Decisions recorded:
```

---

## 13. Risks and unresolved items

- **Static-only analysis:** no runtime reproduction yet; items may not reproduce in the packaged shell. Prove first (R3).
- **Exploitability:** path/WS/CSP findings are source-level; actual reachability from the shipped WebView was not exercised.
- **Working tree:** the staged/uncommitted feature work is the largest process risk. Phase 0 must be completed before any source edit.
- **Unresolved count:** a quick regex found 88 TS `EditorCommand` variants vs the documented 89 — likely an undercount, reported as unresolved rather than a defect.
- **Dependency ordering:** the shared view-only/undo predicate (Phase 2) must precede both P1-11 and P1-18.
- **Defender:** active on this machine; benchmark numbers must carry the label.

---

## 13b. Execution log — Phase 0 and Phase 1 (2026-11-27)

### Phase 0 — complete
- Baseline saved outside the repo at `%TEMP%\opencode\octavius-cleanup-phase0-baseline.md`.
- Re-derived: HEAD `d3858684…` (2026-11-26), commits `10017`, tracked files `6863`, bridge gate `ok=false / 57 failures / 112-263-263-219-175`, upload-store gate `ok=true`.
- Working tree classified and left untouched: 597 staged files (227,986 deletions), 69 unstaged files, untracked additions. No stash/reset/clean/commit/push.

### Phase 1 — status by item

| ID | Status | Evidence |
|---|---|---|
| P0-1 | **Closed** | First-line `NOT INSTRUCTIONS` sentinel added to `docs/AGENTS.md`; no content removed. |
| P0-2 | **Closed (source-verified)** | New `commands/recovery_paths.rs` derives the legal root from `AppState::assets_base`; 6 negative tests pass against the real source in an isolated harness (`cargo_exit=0`). Both recovery commands now delete only the validated session directory. Shell crate could not be compiled here (libclang prerequisite missing), so verification is parse + isolated execution, not a full shell build. |
| P0-3 | **Closed** | Prove-first red observed (`3 failed`, snapshots deleted), then fixed. Final: `cargo test -p octavius-format` → `14 passed` lib, `3 passed` integration, `0 failed`, `cargo_exit=0`. Tests moved to `tests/recovery_snapshot_preservation.rs` so source file length stayed at its original 429 lines. |
| P0-4 | **Closed (source-verified)** | All six `let _ = atomic_write(...)` sites now propagate errors, and the durable write happens before live-state hydration / `saved_revision` / event emission. `rustfmt` parse exit 0 on all changed shell files. Fault-injection execution blocked by shell build prerequisite. |
| P0-5 | **Closed** | Prove-first red observed (`TooOld { found: 0 }` for `1<<32`), then fixed with `u32::try_from` + `InvalidSchemaVersion`. Full crate green (17 tests). Existing schema 1/current and legacy envelope tests still pass. |
| P0-6 | **Closed** | `ClientMessage::Hello { token }` is wire-compatible (`{"type":"hello"}` still parses). Server-side origin validation at handshake, token from `NER_RUNTIME_TOKEN`/`runtime.toml`, non-Hello messages rejected pre-auth. Prove-first red from source comment + dead `_allowed_origins`; after fix `cargo test -p ner-runtime -p ner-protocol -j 1` → **52 lib + 22 bin passed, 0 failed**, `cargo_exit=0`. |
| P0-7 | **Partial** | New shared `commands/path_guard.rs` with 4 isolation-harness tests green (`cargo_exit=0`); telemetry export file names sanitised; thumbnail output directory containment-checked against `assets_base`. Deferred: `export.rs` `output_path`/`asset_dir` and `media.rs` external-file ingest — these are legitimate user-chosen paths today; constraining them needs a native-dialog consent design and a runtime check, not a blind guard. |
| P0-8 | **Deferred** | CSP and asset scope cannot be tightened safely without launching the packaged shell: `'unsafe-eval'` may be required by the webpack dev server, and `$HOME/...` asset-scope entries serve real user media. Exact proposed change is recorded in §4 P0-8; validate dev and packaged modes before applying. |

### Behavior and UI preservation
- No feature, DOM, IPC parameter name, or success JSON shape was changed. Tauri injects `State`, so adding `state` to `octavius_vcs_discard_recovery_candidate` does not alter the renderer call.
- `Hello` remained backward compatible on the wire; legacy clients are covered by a passing test.
- No working-tree user file was deleted, staged, or modified.

### Verification limitations (honest)
1. The Tauri shell crate could not be built: `whisper-rs-sys` build script panics because `libclang.dll` is absent, and parallel `rustc` processes also OOM'd on this machine. Shell-side P0-2/P0-4/P0-7 changes are verified by source reading, `rustfmt` parse, and isolated execution of the new pure helpers — **not** by a full shell compile or desktop-shell run.
2. An unrelated `phase1_` gate suite (`octavius-vcs/core/app`) and a golden-parity test were running in the environment; they were left untouched.
3. P0-7 partial coverage is intentional, not an oversight (see reason above).
4. Defender is active on this machine; no benchmark numbers are claimed.

### Remaining work for the next session
- Install/point `LIBCLANG_PATH` to a valid `libclang.dll`, then compile the shell crate and run its test suite; add a fault-injection test for the six VCS write paths.
- Complete P0-7 for export output paths via a native-dialog consent flow; complete P0-8 with a packaged-shell CSP smoke test.
- Then proceed to Phase 2 (shared view-only/undo predicate before P1-11 and P1-18).

---

## 13c. Execution log — Phase 1 completion attempt (2026-11-27, second pass)

### Task 1 — real shell build blocker RESOLVED
- `LIBCLANG_PATH` pointed at a **non-existent** directory (`...libclang-18.1.1.data\platlib\clang\native`).
- A compatible `libclang.dll` exists at `C:\Users\jishu\AppData\Local\Temp\octavius-tools\libclang\clang\native` (84 MB, LLVM 18).
- With that path set **for the build process only**, `CARGO_INCREMENTAL=0` and `-j 1`: `cargo check --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --lib` → **`cargo_exit=0`**. The real Tauri crate compiles; only 3 pre-existing private-interface warnings.
- Machine: 7.8 GB RAM, 0.3–2.0 GB free, 8 logical CPUs. Single-job builds are mandatory.
- `cargo test` / `cargo check --tests` still crash inside `rustc` (`0xc0000409 STATUS_STACK_BUFFER_OVERRUN` / allocation failure) compiling transitive dev dependency `windows 0.62.2`. `RUST_MIN_STACK=64MB` and debuginfo disabled did not help. **Shell integration tests could not be executed.**

### Task 2 — P0-1 CLOSED
- `docs/AGENTS.md` moved to `docs/ARCHIVE/AGENTS.audio-history.md.txt`; SHA-256 before and after `B55EE6987C145F616F101FD14B20B96FCAF898CF659661D28F2862811E1745DC` (content identical).
- New pointer at `docs/AGENTS.md`; historical material not deleted.
- New `verify/historical-instruction-guard.mjs` + `.test.mjs`, wired into `.github/workflows/bridge-wiring-gate.yml`.
- Evidence: `checks=7 exit=0`; real-repo guard scans three active instruction files → `ok=true`.

### Task 3 — P0-2 shell IPC verification BLOCKED (logic verified in isolation)
- New negative tests: absolute path outside root, parent traversal, non-snapshot file, nested child, missing candidate, **Windows junction escape**, valid candidate and empty-directory control.
- Isolation harness against the real source file: **7 passed, 0 failed**, `cargo_exit=0` (junction test executed on Windows).
- Command handlers use the validator and delete only the validated session directory; verified by `cargo check --lib`.
- Not executed through actual Tauri IPC: test binary cannot be built (Task 1 limitation).

### Task 4 — P0-4 fault injection BLOCKED
- All six VCS write sites were already converted to propagate errors before state mutation; `cargo check --lib` passes.
- No executable fault-injection test: constructing `tauri::State` and emitting events requires the shell test binary. Design recorded: inject failing `atomic_write`, assert store/revision/events unchanged and command returns `Err`.

### Task 5 — P0-6 CLOSED (all executable checks pass)
- Added fail-closed release policy (`enforce_token_policy`): LocalTrusted is development-only; release without a token refuses to serve.
- Added origin-validation tests, per-connection auth binding test, release-policy tests.
- Evidence: `cargo test -p ner-runtime --bin native-export-runtime` → **29 passed, 0 failed**; full `-p ner-runtime -p ner-protocol` earlier → 52 lib + 22 bin passed.
- Expiry is not part of the existing protocol; recorded as unsupported, not invented.

### Task 6 — P0-7 PARTIAL
- Inventory of renderer-controlled path parameters completed: guarded (recovery path, telemetry name, thumbnail dir); user-selected/external (project save/load, import media, extract audio, export output/asset dir, audio `assets_dir`); native-owned internal (assets base, recovery root, report dirs).
- Added UNC rejection to sanitizer test; harnesses re-run: recovery **7/7**, path guard **4/4**.
- Deferred with reason: external import/export paths require native-dialog consent flow changes plus packaged-shell verification.

### Task 7 — P0-8 PREPARED, NOT PACKAGED-VERIFIED
- Source scan: no `eval(`/`new Function` in editor-ui; three inline `<style dangerouslySetInnerHTML>` usages need `style-src 'unsafe-inline'`; Pexels is the only browser-side remote API; AI providers are called from Rust.
- Development policy unchanged in `tauri.conf.json`; new opt-in `apps/desktop/src-tauri/tauri.prod.conf.json` uses `script-src 'self'`, no `unsafe-eval`, `frame-src 'self'`, no wildcard `https:`/`wss:`, preserving IPC/asset/local-media origins.
- `verify/production-csp-gate.mjs` + `.test.mjs`: **5 checks passed, 0 failed**.
- **Not verified in a packaged WebView** — no built `out/`; CSP must not be declared complete until that smoke test runs.

### Task 8 — CLOSED
- Renamed to `docs/Code cleanup/IMPLEMENTATION_PROGRESS.md` (355 lines, SHA-256 `4ACB0AE9643FCEA4184FFC9C7FA580AC745CF9D5934591EE16B8AD3A73B88458`); pointer updated. Not staged or force-added.

### Final status table (Phase 1)

| Finding ID | Implementation status | Regression test | Shell integration status | Remaining risk | Evidence |
|---|---|---|---|---|---|
| P0-1 | Closed | Guard positive+negative (7 checks) | CI step added; guard run on real repo | Historical file still readable by archive-scanning tools | `checks=7 exit=0`; guard `ok=true` |
| P0-2 | Logic closed, IPC unverified | 7 isolation tests incl. junction | `cargo check --lib` passes; test binary blocked | Real Tauri command path not exercised | recovery harness `7 passed`, `cargo_exit=0` |
| P0-3 | Closed | 3 integration tests | Engine crate fully verified | None material | `14 lib + 3 integration passed` |
| P0-4 | Source closed, fault injection unverified | Design recorded, not executable | `cargo check --lib` passes; test binary blocked | Six write paths not fault-injected at runtime | zero `let _ = atomic_write`; rustfmt parse 0 |
| P0-5 | Closed | Boundary overflow test | Engine crate fully verified | None material | `17 tests passed` |
| P0-6 | Closed | 6 auth + 3 origin + 3 policy + 1 binding test | Export binary fully verified | WS shim is legacy; in-process path uses no WS | `29 passed, 0 failed` |
| P0-7 | Partial | 7 recovery + 4 path-guard isolation tests | `cargo check --lib` passes | External import/export paths still renderer-influenced | harness `7/7` and `4/4` |
| P0-8 | Prepared, not adopted | CSP gate 5 checks | Packaged WebView NOT tested | Next.js inline-script requirement unknown without a build | gate `5 checks exit=0` |
| P0-9 | Untouched | — | Gate remains red (57) | Must not be weakened | baseline `--json` failure count 57 |

**Phase 1 verdict: NOT COMPLETE.** P0-1, P0-3, P0-5, P0-6 and Task 8 are genuinely verified. P0-2/P0-4 lack shell integration evidence, P0-7 is partial, and P0-8 lacks packaged-WebView verification. No Phase 2 work was started.

---

## 13d. Phase 1 continuation — Task 1 and Task 5 investigation (2026-11-27)

### Task 1 — dependency/crash investigation
- Toolchain: `rustc 1.97.1 (8bab26f4f 2026-07-14)`, `cargo 1.97.1`, host `x86_64-pc-windows-msvc`, LLVM 22.1.6, toolchain override from `rust-toolchain.toml`. No `RUSTFLAGS` / `CARGO_BUILD_JOBS` overrides were set globally.
- `windows 0.62.2` provenance (from `apps/desktop/src-tauri/Cargo.lock`, no manifest edits): `sysinfo 0.40.3` (line 6619) and `transit-audio-wasapi 0.7.2` (line 7472); `iana-time-zone 0.1.65` uses `windows-core 0.62.2` (line 2759). These are normal dependencies, not dev-only.
- `--locked` now refuses to build because the user-modified manifests require a lock refresh; the lock was snapshotted to `%TEMP%` and restored byte-for-byte after every build (`lock_restored=True` each time).
- Reproduction: `cargo test --offline --manifest-path apps/desktop/src-tauri/Cargo.toml --lib --no-run -j 1` with a valid `LIBCLANG_PATH`.
  - One run completed successfully: `Finished test profile`, executable `octavius_tauri_shell-5eb2904d166b750f.exe`; shell tests then ran (`recovery_paths 7/7`, `path_guard 4/4`).
  - Later runs crashed in `rustc` with `0xc0000409 STATUS_STACK_BUFFER_OVERRUN` on the final shell lib-test crate, whose rustc invocation contains hundreds of `-L native` paths from `whisper-rs-sys` plus a very large `--check-cfg` list.
  - The temp LLVM copy was removed by environment cleanup mid-session (path no longer exists); a stable copy remains at `C:\Users\jishu\AppData\Roaming\Python\Python312\site-packages\clang\native\libclang.dll`.
  - Machine memory: 7.8 GB total, 0.3–1.0 GB free; `-j 1`, `CARGO_INCREMENTAL=0`, `-Zthreads=1`, `debuginfo=0` were all tried. An external `cargo test --manifest-path rust/export/Cargo.toml` process was running and was left untouched.
- Conclusion: **environment/compiler robustness issue**, not an application-feature or test-logic defect. It is intermittent: the same command produced a working test binary once. No dependency was downgraded, no feature disabled, no test suppressed. A background rebuild is in progress to re-obtain the test binary after source changes.

### Task 5 — packaged WebView prerequisites
- `node v24.12.0`, `pnpm 10.30.2`, `browser-runtime/` and `ffmpeg-9.0.2-essentials_build/` are present.
- `apps/editor-ui/out` does **not** exist — the production frontend has not been built, so no packaged WebView can be launched yet. The required sequence is `pnpm --dir apps/editor-ui build:tauri` then `pnpm --dir apps/desktop tauri build --config src-tauri/tauri.prod.conf.json`.
- A config gate is not a substitute for this smoke test; P0-8 remains BLOCKED until a packaged build is actually launched and CSP violations inspected.

---

## 13e. Phase 1 continuation — final verification and status (2026-11-27)

### Task 1 — shell test-build blocker: RESOLVED (environment, not dependency)

- Exact diagnostic build command (run repeatedly):
  `LIBCLANG_PATH=C:\Users\jishu\AppData\Roaming\Python\Python312\site-packages\clang\native CARGO_INCREMENTAL=0 RUSTC_BOOTSTRAP=1 RUSTFLAGS="-Zthreads=1 -C debuginfo=0" cargo test --offline --manifest-path apps/desktop/src-tauri/Cargo.toml --lib --no-run -j 1`
- Toolchain: `rustc 1.97.1 (8bab26f4f 2026-07-14)`, `cargo 1.97.1`, host `x86_64-pc-windows-msvc`, LLVM 22.1.6.
- `windows 0.62.2` provenance: `sysinfo 0.40.3`, `transit-audio-wasapi 0.7.2` (and `windows-core 0.62.2` via `iana-time-zone 0.1.65`). No manifest, dependency version or feature was changed.
- Crash phase: final shell lib-test crate compile/link, `rustc.exe 0xc0000409 STATUS_STACK_BUFFER_OVERRUN`; the command line carries hundreds of `-L native` paths from `whisper-rs-sys` plus a large `--check-cfg` list. Not during test execution.
- Peak-memory context: 7.8 GB total, 0.3–1.0 GB free; external `cargo` processes from `rust/export` and `rust/engine` were running and were left untouched.
- Stabilization: `-j 1` alone did not stop it; adding `-Zthreads=1 -C debuginfo=0` produced **three consecutive successful builds** (exit 0), including the final one: `Finished test profile in 1m 57s`, executable `D:\octavius-tauri-target\debug\deps\octavius_tauri_shell-65ec7a1dc7d1a3d1.exe`.
- Lockfile: snapshotted before every cargo invocation and restored byte-for-byte whenever cargo touched it (`lock_restored=True` on the earlier attempts; unchanged on the final three). One later cargo invocation added an `image` dependency line to the shell lock; the final tree was restored from the session-start snapshot (SHA-256 `7CA31B92382595BD4F932FE3763826C82334ACE6F9D2B7601ACA158D970F4B5A`), leaving the pre-existing user diff at `34 0` lines.
- **Conclusion:** compiler/memory robustness issue on this host, *not* a dependency defect. No dependency downgrade, feature disable, test removal or failure suppression.

### Task 2 — P0-2 (path containment)

- Command-handler tests: `D:\octavius-tauri-target\debug\deps\octavius_tauri_shell-65ec7a1dc7d1a3d1.exe recovery_ipc_tests` → **7 passed, 0 failed**. Covers traversal, absolute outside-root, app-owned path, invalid session id, junction escape, sibling preservation and missing-candidate error. These invoke the real `#[tauri::command]` `octavius_vcs_discard_recovery_candidate` with a `tauri::State<AppState>` built from an `AppState` reference (test-only bridge; tauri's `test` feature was NOT enabled).
- Isolation regressions: `recovery_paths::tests` → **7/7**; `path_guard::tests` → **4/4**.
- Boundary of evidence — **command-handler behaviour: tested. Tauri command registration: source-confirmed only (`app.rs generate_handler!`), not runtime-tested. IPC argument deserialization/invocation: NOT tested. Frontend-to-backend authorization: NOT tested** (no packaged shell). Status: **PARTIALLY VERIFIED**.

### Task 3 — P0-4 (write-failure propagation)

- Six duplicated durable writes consolidated into `persist_project_file` in `apps/desktop/src-tauri/src/commands/vcs.rs`; it encodes + writes before store hydration, `saved_revision` advance or event emission.
- `vcs_write_failure_tests` → **4 passed, 0 failed**: caller-visible error; revision/saved_revision unchanged; existing valid file preserved; no temp artifact left; subsequent write recovers.
- `atomic_write` audit: same-directory temp, `sync_all()`, rename with retries, temp removed on failure. Directory fsync is best-effort/no-op on Windows (pre-existing limitation). Full VCS command paths cannot run because `VCS_ENABLED = false` is compile-time; evidence is helper-level. Status: **PARTIALLY VERIFIED**.

### Task 4 — P0-7 (external filesystem paths)

- Design first: `docs/Code cleanup/P0-7-capability-design.md` — complete operation inventory + token design + non-goals.
- Implemented:
  - Export staging: renderer-supplied path ignored; worker writes `NativeDirs::output_for(job_id)`.
  - Export final save: renderer supplies **job id**, not a path; `export_artifact_for_job` requires `ExportStatus::Done` and derives the artifact from Rust's work root; `promote_export_file` copies to a sibling temp in the destination directory and renames (atomic on one filesystem), cleaning up on failure.
  - Project save/load: native dialog issues an opaque single-use token from `ProjectIoCapabilities` (uuid v4 CSPRNG, 5-min TTL, operation-bound, consumed before I/O); renderer cannot supply a path. Repeat-save uses Rust's retained path via `octavius_project_save_current`.
  - Frontend call sites and contract tests updated; wiring allowlist updated (new commands added, stale picker removed).
- Tests: `project_io_caps::tests` **5/5**, `project_io_capability_tests` **4/4**, `export::path_tests` **5/5**, persistence contract **9/9**, export-driver contract **9/9**, `pnpm --dir apps/editor-ui typecheck` exit 0.
- One test failure was found and fixed during this run: an expired token was reported as "invalid" because `consume()` swept before removal; it now reports expiry and still invalidates.
- Remaining limits: native dialogs cannot be driven in unit tests, so **cancellation and the interactive consent moment are not exercised end-to-end**; there is no packaged WebView for IPC-boundary verification. Status: **PARTIALLY VERIFIED** (not VERIFIED CLOSED).

### Task 5 — P0-8 (packaged CSP)

- `node verify/production-csp-gate.test.mjs` → **5 checks, exit 0**; `tauri.prod.conf.json` prepared.
- `apps/editor-ui/out` still does not exist. No `build:tauri`, no `tauri build`, no packaged launch were attempted this session (per explicit decision to protect verification under 1–2 GB free memory).
- Missing evidence: Next.js static export, successful Rust release build, packaged launch, packaged-WebView CSP smoke test. Status: **BLOCKED**.

### Full verification set (exact commands and results)

| Command | Result |
|---|---|
| shell test binary, 7 suites (`project_io_caps`, `project_io_capability`, `export::path_tests`, `recovery_ipc`, `vcs_write_failure`, `recovery_paths`, `path_guard`) | 5+4+5+7+4+7+4 = **36 passed, 0 failed**, all exit 0 |
| `cargo test --offline --manifest-path rust/engine/Cargo.toml -p octavius-format -j 1` | 14 lib + 3 integration + 0 doc tests passed, exit 0 |
| `cargo test --offline --manifest-path rust/export/Cargo.toml -p ner-runtime -p ner-protocol -j 1` | 21 + 53 + 29 + 0 + 0 passed, exit 0 (see flake note) |
| `node verify/historical-instruction-guard.test.mjs` | `checks=7 exit=0` |
| `node verify/production-csp-gate.test.mjs` | `checks=5 exit=0` |
| `node --import tsx --test apps/editor-ui/tests/native-persistence-contract.test.ts` | 9 passed, 0 failed, exit 0 |
| `node --import tsx --test apps/editor-ui/tests/native-export-driver-contract.test.ts` | 9 passed, 0 failed, exit 0 |
| `pnpm --dir apps/editor-ui typecheck` | exit 0 |

- **Flake note (honest):** the first full `ner-runtime`/`ner-protocol` run reported `transport_parity::parity_media_video_audio_is_exact` FAILED (`media: frame 28 differs`, 5329/16384 bytes) while external cargo processes were running. The isolated re-run of that single test passed (exit 0), and a second full run passed 103/103. No `rust/export` source was changed in this work. Recorded as load-related flakiness, not a regression from these changes.

### Final P0 status summary

| Item | Status | Basis |
|---|---|---|
| P0-1 | **VERIFIED CLOSED** | Archive SHA-256 unchanged; guard `checks=7 exit=0` |
| P0-2 | **PARTIALLY VERIFIED** | Handler + isolation tests pass; IPC/authorization boundary not proven |
| P0-3 | **VERIFIED CLOSED** | Snapshot-preserving scan; 14 lib + 3 integration tests pass |
| P0-4 | **PARTIALLY VERIFIED** | Helper fault-injection 4/4; full VCS command paths compile-disabled |
| P0-5 | **VERIFIED CLOSED** | `u32::try_from` + overflow boundary test pass |
| P0-6 | **VERIFIED CLOSED** | 29 runtime tests pass; origin/auth/release policy verified |
| P0-7 | **PARTIALLY VERIFIED** | All 3 gaps implemented + unit/handler tests pass; dialog/IPC boundary unproven |
| P0-8 | **BLOCKED** | Config gate only; no packaged WebView smoke test |
| P0-9 | **UNTOUCHED** | 57 pre-existing failures; separate gate, not weakened or mixed in |

**Phase 1 verdict: PARTIAL / NOT CLOSED.** P0-1, P0-3, P0-5 and P0-6 are VERIFIED CLOSED; P0-2, P0-4 and P0-7 are PARTIALLY VERIFIED; P0-8 is BLOCKED. Phase 2 was not started. The two previously documented unrelated `octavius-core` failures were not touched.

---

## 13f. Gate B — six VCS durable-write command paths (2026-11-27)

- **Status: PARTIALLY VERIFIED.** All six production command paths now execute in tests; see `docs/Code cleanup/GATE_B_VCS_PERSISTENCE_CLOSURE_DESIGN.md` §8 for full evidence.
- Test-only activation: `[features] vcs-test = []`; `VCS_ENABLED` is `true` only under `#[cfg(all(test, feature = "vcs-test"))]`. `cargo check --lib --features vcs-test` (no `test` cfg) exits 0 and keeps the gate `false` — release behaviour unchanged.
- Fixed the deferred false negative in `vcs_write_failure_tests.rs`: temp artifacts are now detected by `.tmp` suffix, not by the substring `"octavius"`.
- New `vcs_command_path_tests.rs` (8 tests) exercises restore, combine, rollback, recover, revert and cherry-pick with real `VcsEngine` + real headless `AppHandle<Wry>`; fault injection targets a real directory so production `atomic_write` fails naturally. The module is registered behind `#[cfg(feature = "vcs-test")]`; default test builds stay green with VCS disabled.
- Exact results: `vcs_command_path_tests` **8/8**; `vcs_write_failure_tests` **4/4**; `recovery_ipc_tests` **7/7**; `project_io_capability_tests` **4/4**; `export::path_tests` **5/5**; `recovery_paths::tests` **7/7**; `path_guard::tests` **4/4**; `project_io_caps::tests` **5/5**; `ipc_boundary_tests` **17/17** — all exit 0.
- One build attempt hit the known intermittent `rustc` allocator/stack-buffer failure under external memory pressure; the successful build used `-Zthreads=1 -C debuginfo=0 -C codegen-units=1` and `-j 1`. Cargo.lock restored to session-start bytes after every invocation.
- Honest limitation: repository refs can advance before shell persistence fails (recorded by the tests); recovery-after-interrupt is demonstrated for the recovery command and inferred from the shared helper for the other five. Directory fsync is still best-effort on Windows.
- Gates C, P0-9 and Phase 2 were not touched. No commit or staging occurred.

---

## 14. Document history

| Date | Change |
|---|---|
| 2026-11-27 | Created from the read-only analysis and the remediation brief. Phase 0 and P0-2…P0-8 are the active assignment; P0-1 is a separate documentation change. |
