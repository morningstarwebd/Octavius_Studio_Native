# 03 - Detailed Implementation Plan

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Status:** planning only. No work item is authorised for implementation.

Work items are dependency-ordered. Exact code contracts are in `04_TARGET_ARCHITECTURE_AND_CODE_CONTRACTS.md`; test details in `06_TEST_STRATEGY_AND_RELEASE_GATES.md`.

---

## CMD-01 - Canonical command semantics

- **Objective:** one command descriptor governs ordinary and fenced dispatch, history, receipts and projection.
- **Current implementation:** `octavius-app/src/dispatch.rs` (`Store`) and `dispatch_fenced.rs:193`; TS mirror `engine-core/reducer.ts:426`.
- **Verified defect or gap:** SOURCE-VERIFIED - two entry paths exist; the TS mirror implements 95 command arms against 118 Rust registry strings and the comparator drops tested fields. Ordinary/fenced classification divergence is PARTIALLY-VERIFIED (earlier research; not re-proven at this HEAD).
- **Target behaviour:** every command has exactly one `CommandSemantics { history, atomicity, projection, execution }`; no permissive default; no clipboard no-op; unknown-id delete declines.
- **Proposed architecture:** `octavius-core` command catalogue owns the descriptor; the shell exposes one `dispatch` entry with an optional fence; the TS mirror consumes the receipt.
- **Proposed code:** `04` §17.1 (descriptor, envelope, receipt, error model).
- **File changes:** `octavius-core/src/{command_registry, reducer/*}.rs`; `octavius-app/src/{dispatch, dispatch_fenced}.rs`; `dispatch-facade.ts`, `native-content-driver.ts`, `engine-core/reducer.ts`.
- **Call-site migration:** all Tauri command handlers that dispatch; the facade's ordinary and batch paths.
- **Compatibility:** command names unchanged; receipt gains fields behind `#[serde(default)]`.
- **Tests:** every command has one policy; no ordinary/fenced disagreement; clipboard cannot no-op; duplicate handling; stale revision; failed transaction unchanged; split id reconciliation.
- **Dependencies:** none (Wave 1).
- **Parallelisation:** may run beside TIME-01 on disjoint files.
- **Risks:** central editing semantics - mitigate with per-command tests and the parity replay.
- **Rollback:** revert by file; receipt extension is additive.
- **Acceptance:** split → mapping → select → move → delete → undo → redo → save → hydrate passes.
- **Completion evidence:** parity replay (`144/144` or more, zero diffs) + reduction tests + the integration workflow.

## CMD-02 - Identity and receipts

- **Objective:** temporary ids correlate deterministically with authoritative ids; retries are idempotent.
- **Current:** receipt types in `dispatch_fenced.rs` (REPORTED with `IdMapping`).
- **Gap:** end-to-end integration not executed; earlier source had boolean-only acknowledgement.
- **Target:** `IdMapping { temporary_id, authoritative_id, entity_kind }` in the receipt; client reuses the transaction id on retry; Rust returns the stored receipt.
- **Code:** `04` §17.1.
- **Tests:** split → subsequent command on the mapped id; repeated idempotency key → same response, no duplicate edit.
- **Dependencies:** CMD-01.

## TIME-01 - Typed time domains and canonical mapping

- **Objective:** one mapping from timeline time to source time for editing, preview and export.
- **Current:** `temporal.rs` tick domains (SOURCE-VERIFIED `:119-158`), `time_convert.rs` (exists), `wire_time.rs` (this programme, 6/6), `timeline_ops.rs:30-39` `source_at_ms` (SOURCE-VERIFIED).
- **Gap:** `source_at_ms` uses `.max(0.0)`, `trim.to - rel` (exclusive end), f64 speed; no single `SourceTimeMap` used by all consumers.
- **Target:** `SourceFrameMap` (media-anchored PTS), `TimelineSourceMap` (segments with speed and reverse), audio sample grid separate, `FrameResult` uncertainty preserved.
- **Code:** `04` §17.2.
- **Files:** `octavius-core/src/{time_convert, temporal, timeline_ops, reducer/*}.rs`; playback transport; export evaluation.
- **Tests:** 8 rates, reverse, speed, VFR, split/trim, round-trip, preview/export agreement (`06` Level 1-2).
- **Dependencies:** none; feeds CMD-01 tests.

## TIME-02 - Content versus visible duration

- **Objective:** an empty timeline has zero playable content while the UI may show a default working area.
- **Current:** `content_upper_ms` = `select_duration(project)` (`commands/playback.rs:118`) returns 10,000 ms for an empty project (SOURCE-VERIFIED via the failing tests).
- **Target:** `TimelineExtent { content_duration, visible_duration }`; transport refuses when content is zero; diagnostics report both.
- **Tests:** the three worker-clock tests, with the contract decided explicitly.
- **Dependencies:** none.

## HIST-01 - Deliberate undo model

- **Objective:** predictable undo/redo with a per-command strategy.
- **Current:** five entry forms in `history.rs`; exact inverse capture limited `[package]`.
- **Target:** `HistoryStrategy { SemanticInverse, Delta, SnapshotFallback, NonUndoable }` per command; no-op creates no entry; compound edits are one entry; id mappings stable across undo.
- **Tests:** every mutating command apply → undo → equals before → redo → equals after; memory eviction.

## MEDIA-01 - One media registry

- **Objective:** one asset/blob/reference authority; UI views only.
- **Current:** `model.rs` collections `[package]`; `MediaAsset` struct in `persistence_ops.rs:140-159`; save-time synthesis `:76-77,102-162` (SOURCE-VERIFIED).
- **Target:** `AssetRecord`/`BlobRecord`/`MediaReference`; `upload-store` a view; removal command; GC with leases.
- **Code:** `04` §17.3.
- **Tests:** import → reference → save → reopen; shared blob; remove one reference; last reference; lease vs GC; crash during reclaim; missing source; relink.

## MEDIA-02 - Lease and GC protocol

- **Objective:** physical deletion cannot race a reader or a new reference.
- **Target:** states `Live → Reclaiming → Gone`, durable marker, quarantine, startup reconciliation with hash verification, lease RAII.
- **Tests:** concurrent readers + GC + import; simulated crash states.

## LIFE-01 - Project lifecycle state machine

- **Objective:** explicit states instead of scattered booleans.
- **Current:** `commands/project.rs`, `AppState`, `native-persistence-client.ts`.
- **Target:** `Closed → Opening → Hydrating → ReadyClean/ReadyDirty → Saving → Recovering → Closing → Closed` with a failure state.
- **Reported issues to revalidate:** boot hydration revision 1 vs saved 0; Open ignoring recovery startup failure; New Project not resetting native identity; duplicated recovery scheduling; clean classification when directory deletion fails; project-switch recovery close.

## LIFE-02 - Save, revisions and dirty state

- **Target:** `ProjectRevisionState { current, saved }`; save updates saved revision only after durable success; a save of revision n never marks n+1 clean.
- **Tests:** edit during save; interrupted save; hydration not dirty.

## LIFE-03 - Recovery contract

- **Target:** session identity, sequence, checksum, replay rules, duplicate prevention, rejection, switching, clean shutdown.
- **Tests:** the 12 recovery scenarios in `05`.

## RENDER-01 - Shared evaluation and render plan

- **Target:** immutable snapshot → evaluation → canonical plan consumed by preview and export.
- **Current:** shared evaluation exists; separate consumers (`delivery.rs`, `pipeline.rs:173`).

## RENDER-02 - Capability schema

- **Target:** one descriptor: preview/export, CPU/GPU, parameter schema, alpha, masks, keyframes, colour restrictions, fallback, version.
- **Verification:** executor tuple comparison + overstatement meta-test.
- **Current:** `preflight/src/validator.rs` (SOURCE-VERIFIED modified).

## RENDER-03 - CPU/GPU oracle

- **Target:** golden corpus across transitions, blend modes, alpha, opacity, merged, masks, text, keyframes, effects, rates, colour.
- **Tolerance:** per pixel format and operation, measured - never loosened to pass.

## RENDER-04 - Cross-dissolve investigation

- **Defect candidate:** mean residual `17.539` vs the asserted two-layer law `< 2.0`.
- **Plan:** capture A/B/output frames, alpha, pixel format, colour context; derive the intended equation; fix the side that violates it.
- **Do not:** change tolerance first.

## COLOR-01 - Colour pipeline

- **Target:** typed `ColorContext` at every boundary; input transform → working space → effects → display/export transform → signalling; SDR correctness first, HDR separately gated.

## EXPORT-01 - Delivery correctness

- **Target:** container/extension agreement, streaming sequences, codec/audio metadata, mandatory decoded-content validation against the render specification.
- **Fixture:** representative multi-clip timeline (split, transition, mask, animated text, effects, audio automation, speed clip).

## AUDIO-01 - Shared audio primitives

- **Target:** one processing order and parameter semantics for preview and export; state survives block boundaries; seek policy; explicit channel layout; real-time-safe callback.

## AUDIO-02 - Adoption and limiter justification

- **Target:** replace or justify the 150 ms Lane B settle drain with an explicit adoption acknowledgement; establish the true-peak ceiling from the limiter design and measured output, not fixtures.

## UI-01 - Frontend projection and workflows

- **Target:** mirror reconciles receipts (including ids); shortcut registry drives execution/help/conflicts; context menus share semantics; drag/drop validates and reports failure; capability surfaces honest.

## AGENT-01 - Agent parity

- **Target:** agent operations use the same command envelope; a UI edit and an equivalent agent edit produce identical authoritative state and history.

## PERF-01 - Measurement-based performance work

- **Target:** no optimization from historical figures. Measure: startup reconcile, audio prep, main-thread IPC, base64 readback, export buffering, audio allocations, ONNX placement. Accept only measured wins that do not reduce quality.

## QUAL-01 - Live runtime qualification

- **Blocked here:** WebView2 window creation on this host. Needs a suitable Windows environment and an automation/manual harness.

## QUAL-02 - Installation qualification

- **Blocked here:** no VM hypervisor, stale MSI. Release qualification later.

---

## Dependency summary

```
CMD-01 ─► CMD-02
TIME-01 ─► TIME-02
HIST-01 ─► CMD-01
MEDIA-01 ─► MEDIA-02
LIFE-01 ─► LIFE-02 ─► LIFE-03
RENDER-01 ─► RENDER-02 ─► RENDER-03 ─► RENDER-04
COLOR-01 ─► RENDER-03
AUDIO-01 ─► AUDIO-02
UI-01 ─► AGENT-01
PERF-01 independent, after measurement
QUAL-01/02 after all correctness work
```
