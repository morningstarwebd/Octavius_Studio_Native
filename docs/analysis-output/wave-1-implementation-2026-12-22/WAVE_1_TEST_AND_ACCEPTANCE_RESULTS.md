# Wave 1 - Test and Acceptance Results

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
Labels: **EXECUTED** (ran in this session) · **REPORTED** (claimed by another programme) · **BLOCKED** (environment or ownership).

## 1. Executed suites (this session, final)

| Command | Result | Label |
|---|---|---|
| `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --lib -- --test-threads=1` | **1,357 passed; 1 failed; 2 ignored** (exit 101) - final run after all fixes | EXECUTED |
| The single remaining failure | `media_providers::tests::slot_tests::a_two_video_cross_dissolve_blends_both_decoded_sources_through_the_cache` - residual 17.468 vs `< 2.0` | EXECUTED |
| Baseline before this programme | 8 failed (same suite) | EXECUTED earlier in this pass |
| `cargo test -p octavius-core --lib` | 341 passed, 0 failed | EXECUTED |
| `cargo test -p octavius-app --lib` | 294 passed, 0 failed, 1 ignored | EXECUTED |
| `cargo test -p octavius-vcs --test three_representation_test` | 4 passed, 0 failed | EXECUTED |
| `cargo test -p octavius-playback --test track_chain_test -- --test-threads=1` | 6 passed, 0 failed | EXECUTED |
| `cargo test -p octavius-core wire_time` | 6 passed, 0 failed | EXECUTED |
| `cargo test -p octavius-core selectors --lib` | 11 passed, 0 failed | EXECUTED |
| `node --import tsx --test tests/null-envelope-contract.test.ts` | 2 passed, 0 failed | EXECUTED |
| `npx tsc --noEmit` (editor-ui) | exit 0 | EXECUTED |

## 2. Reported only

| Suite | Reported result |
|---|---|
| Full editor TS suite | 4,153/4,153 |
| Timeline parity | 144/144 across 8 rates |
| `ner-evaluation --lib` | 436/436 |
| `ner-audio --lib` | 125/125 |
| `ner-runtime` | 60 lib + 89 integration |
| Preview admission tests | 1/1 |
| GPU parallel timing | 2 flakes parallel; 9/9 serialized |

These were not re-run here; they remain REPORTED.

## 3. Required acceptance tests - status

| Acceptance test | Status |
|---|---|
| Command/identity: split → receipt → reconcile → select → move → delete → undo → redo → save → hydrate | **BLOCKED** - needs fenced-dispatch internals owned by the concurrent programme and a long-running integration harness |
| Atomicity: batch → force validation failure → state/revision/history unchanged | **NOT RUN** - primitives exist (`dispatch_fenced.rs:341 rollback_batch`), integration test not written |
| Idempotency: same command identity → original receipt, no duplicate edit | **PARTIAL** - Rust receipt replay implemented and unit-tested by the external programme; end-to-end retry not executed |
| Time: eight-rate matrix, VFR, reverse, speed, ramps, split/trim, wire uncertainty, drift, preview/export agreement | **PARTIAL** - `wire_time` 6/6 and selectors 11/11 EXECUTED; `d07-rational-time-golden.test.ts` exists (REPORTED); preview/export agreement UNVERIFIED |
| Undo/redo: for every mutating command, apply → undo → compare → redo → compare | **PARTIAL** - core history suite passes (341/341 crate); exhaustive per-command inverse audit not run |
| Frontend parity: full command suite and all fields | **REPORTED** - 144/144; command count alone is not acceptance, and the comparator historically dropped fields |

## 4. Regressions

One regression was introduced and corrected within this pass: `preview_diagnostics_name_blob_sourced_clips` failed after the content-duration change because its fixture inserted an orphan clip with no root track. The track was added to the root sequence (valid project state); the test now passes. No other regression was observed in the final run.

## 5. Hashes (current working-tree files changed by this programme)

| File | SHA-256 (first 16) |
|---|---|
| `rust/engine/crates/octavius-core/src/wire_time.rs` | `045ddef851773534` |
| `rust/engine/crates/octavius-core/src/lib.rs` | `b9891646f9534c5d` |
| `apps/editor-ui/src/features/editor/bridge/native-content-driver.ts` | `7a96e71fc00a6721` |
| `apps/editor-ui/tests/null-envelope-contract.test.ts` | `ff846525d843332f` |
| `apps/desktop/src-tauri/src/commands/playback.rs` | `4bb936f1496865e9` |
| `apps/desktop/src-tauri/src/tests/project_io_capability_tests.rs` | `980b15a653d2f56e` |
| `apps/desktop/src-tauri/src/tests/decoder_instrumentation_tests.rs` | `8a89e65fec623136` |
| `apps/desktop/src-tauri/src/preview_pipeline/tests.rs` | `aa9e2d94cf4318dd` |
| `apps/desktop/src-tauri/src/tests/worker_clock_tests.rs` | `7699824ddc32a595` |

Any unexpected change to these hashes means another owner modified the file - stop and reconcile.

## 6. Acceptance verdict

Wave 0 is **complete except cross-dissolve**: 7 of 8 baseline failures resolved with established causes, 1 remaining defect candidate investigated but not fixed. Wave 1 is **not complete** (see the three Wave 1 reports). Final shell suite: 1,357/1,358 passing.
