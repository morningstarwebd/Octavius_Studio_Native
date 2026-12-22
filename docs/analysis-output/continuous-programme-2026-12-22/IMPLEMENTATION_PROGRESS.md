# Implementation Progress

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Status labels:** Implemented · Source verified · Unit tested · Integration tested · Live runtime tested · Performance qualified · Release qualified · Blocked. They are never collapsed.

## Wave 1

| Item | Status | Evidence |
|---|---|---|
| PA-01 split mappings | Harness executed | Identity scenario: 2 mappings, entity kind clip, temporary ids named |
| PA-02 mapped ids exist | Harness executed | Assertion over every mapping |
| PA-03 invalid delete | Harness executed | Unknown-id delete: `applied=false`, no committed receipt, project unchanged |
| PA-04 / PA-05 undo/redo | Harness executed | Hydrated TS states match Rust |
| PA-06 persistence hydration | **Integration tested (new)** | Real `save_project_atomic` → `load_project_only` round-trip; both authoritative ids present in reloaded clips and tracks |
| PA-07 revisions | Harness executed | `base.revision + 1 == result.revision`; undo fence reported |
| PA-08 field comparison | **Resolved (policy implemented)** | Explicit `FIELD_POLICY` for 8 fields: runtime-only `sceneMoveableRef` proved absent from the Rust source at test time; serialization defaults proven equivalent; negative controls detect meaningful changes |
| PA-09 eight rates | Harness executed | 144 operations × 8 rates, 0 diffs |
| PA-10 outcomes | **Harness executed (W1-B)** | Per-step outcome parity: a committed Rust change must be visible in TS; a declined command must not change TS; undo/redo history direction and `canRedo`/`canUndo` asserted; negative control on the comparator. **Anomaly recorded:** 8 committed steps (`UPDATE_CLIP` at every rate) change no canonical project state |
| PA-11 idempotency | Unit tested | `dispatch_fenced.rs` receipt-replay test |
| PA-12 command universe | **Inventory done; identity classification partial** | `PA12_COMMAND_UNIVERSE.md` (118 Rust / 95 TS / 94 common / 24 Rust-only / 1 TS-only) and `PA12_SEMANTIC_CLASSIFICATION.md` (4 evidence-backed identity policies: delete, split, merge, clone; remaining mutating commands explicitly UNRESOLVED) |
| CMD-01 descriptor | **Consolidated and consumed** | `HistoryPolicy` + `IdentityPolicy` are fields of `CommandCapability` (`command_registry.rs:48+`); `command_semantics` is the single accessor; `dispatch.rs` consumes it at the history check; `is_undoable` delegates (no duplicate policy). Executed: core **343/343** (2 new tests), app **294/294**, parity PASS. Identity explicitly classified for SPLIT (Create) and DELETE (Delete); others are `Preserve` by declared default pending per-command evidence |
| TIME-01 caller migration | **Rust caller migrated; TS shared mapping consumed by matte-time, reducer and speed path** | `timeline_ops::source_at_ms` delegates to `time_convert::source_time_for_display` (core 343/343, app 295/295 executed). TS `engine/keyframe-engine/source-time.ts` is the one display→source formula; `player/mask/matte-time.ts`, `engine-core/reducer.ts` split-boundary math and (for constant speed) `computeSourceTimeAtFrame` are reconciled against it (parity + split partition + display corpus + integration tests: Rust 1/1, TS 4/4, `tsc` exit 0). The cross-runtime display corpus (forward/reverse/preroll/speed-sign) executes in both runtimes. Pinned open semantics: reverse anchors at the exclusive `trim.to`; preroll clamps explicitly |
| HIST-01 policy | **Policy source established and tested** | `CommandSemantics::history` consumed by dispatch; `hist01` test proves one entry + one revision for a commit, exact undo/redo states, and no history/revision on rejection (`octavius-app` **295/295**). Remaining: mergeable/grouped strategy fields |
| KEYFRAME-01 | Not implemented | Three samplers, no corpus |
| Cross-dissolve | Blocked - open defect | Residual 17.468 vs < 2.0; cause not established |

## Executed verification (this session)

```
node --import tsx verify/timeline-parity.mjs  -> PASS (identity + comparator self-test + 144 ops x 8 rates)
octavius-core --lib 341/341 · octavius-app --lib 294/294 (1 ignored)
octavius-vcs three_representation 4/4 · playback track_chain 6/6
octavius-tauri-shell --lib 1,357 passed / 1 failed / 2 ignored
wire_time 6/6 · TS null-envelope 2/2 · tsc --noEmit exit 0
```

## Next (dependency order)

1. PA-12 command-universe inventory and classification.
2. PA-08 removal of remaining blanket normalization where fields are meaningful.
3. PA-10 step-by-step outcome comparison in the state loop.
4. CMD-01 exhaustive descriptor, consumed by the dispatcher.
5. TIME-01 caller migration with shared golden vectors.
6. HIST-01 from CMD-01.
7. KEYFRAME-01 golden corpus.
8. Cross-dissolve captured-frame investigation.

## Professional-capability workstreams

| Item | Status | Evidence |
|---|---|---|
| Proxy workflow (W2B) | **E3/E4 core achieved at the provider level; live GUI playback pending** | Registry in `AppState` (`state/core.rs`, revision-keyed, proxy bindings preserved); selection-aware resolver (`resolution.rs`); preview snapshot path wired: `build_snapshot_with_registry` (`snapshot.rs`) → `snapshot_with_selection` (`cache.rs`) with `SourceSelection::Preview` from the live warmer (`warmer_and_rebuilder.rs`), export callers unchanged on original media; cursor identity now includes the resolved source (`token_source`), so a proxy toggle invalidates the decoder. Executed: `preview_snapshot_decodes_the_active_proxy_while_export_keeps_the_original` (preview provider dimensions (2,2) = proxy file, export provider (4,4) = original file), proxy resolver test, shell **1,359 passed / 1 failed (cross-dissolve) / 2 ignored**. Remaining: live WebView2 playback evidence, proxy generation/persistence/relinking. |

## E5 proxy lifecycle - ownership blocker (recorded, not bypassed)

| Intended change | Blocker | Evidence |
|---|---|---|
| Persist proxy association on `MediaAsset` (model.rs is CLEAN) | Every `MediaAsset` struct literal must gain the new fields - including `persistence_ops.rs` save-time synthesis, which is externally modified | `git status`: `M rust/engine/crates/octavius-app/src/persistence_ops.rs` |
| Register a proxy-job module in `octavius-media` | `octavius-media/src/lib.rs` is externally modified (blob_registry registration) | `git status`: `M rust/engine/crates/octavius-media/src/lib.rs` |

Unblocked meanwhile: PA-12 classifications (registry.rs owned by this programme), R-01 (resolved), TIME-01 Rust side (completed).
