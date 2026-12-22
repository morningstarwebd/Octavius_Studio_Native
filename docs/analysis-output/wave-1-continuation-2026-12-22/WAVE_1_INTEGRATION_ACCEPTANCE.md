# Wave 1 - Integration Acceptance

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
Labels: **EXECUTED** (ran in this session) · **REPORTED** (another programme's claim) · **BLOCKED**.

## 1. Executed suites

| Command | Result | Label |
|---|---|---|
| `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --lib -- --test-threads=1` | **1,357 passed; 1 failed; 2 ignored** | EXECUTED |
| remaining shell failure | `a_two_video_cross_dissolve_blends_both_decoded_sources_through_the_cache` - mean residual **17.468** vs tolerance `< 2.0` | EXECUTED |
| `cargo test -p octavius-core --lib` | 341 passed, 0 failed | EXECUTED |
| `cargo test -p octavius-app --lib` | 294 passed, 0 failed, 1 ignored | EXECUTED |
| `cargo test -p octavius-vcs --test three_representation_test` | 4 passed, 0 failed | EXECUTED |
| `cargo test -p octavius-playback --test track_chain_test -- --test-threads=1` | 6 passed, 0 failed | EXECUTED |
| `cargo test -p octavius-core wire_time` | 6 passed, 0 failed | EXECUTED |
| `cargo test -p octavius-core selectors --lib` | 11 passed, 0 failed | EXECUTED |
| `node --import tsx --test tests/null-envelope-contract.test.ts` | 2 passed, 0 failed | EXECUTED |
| `npx tsc --noEmit` (editor-ui) | exit 0 | EXECUTED |

## 2. Reported only

Full editor TS suite 4,153/4,153 · timeline parity 144/144 · `ner-evaluation` 436/436 · `ner-audio` 125/125 · `ner-runtime` 60 + 89 · preview admission 1/1 · GPU 9/9 serialized. Not re-run here.

## 3. Required integration workflows

| Workflow | Status | Exact blocker / needed evidence |
|---|---|---|
| Split → receipt → reconcile → select → move → delete → undo → redo → save → hydrate | **BLOCKED** | `dispatch_fenced.rs` owned by another programme (+160/-21, still changing); no executable Rust↔TS integration harness exists in the repository |
| Atomicity: forced validation failure leaves state/revision/history unchanged | **NOT RUN** | Primitives exist (`rollback_batch`); the forced-failure test is not written |
| Idempotency: repeated command identity returns the original receipt | **PARTIAL** | Rust unit test exists (implementation programme); end-to-end retry not executed |
| Time acceptance matrix | **PARTIAL** | `wire_time` 6/6, selectors 11/11, `d07-rational-time-golden.test.ts` exists (REPORTED); preview/export agreement not run |
| Undo/redo for every mutating command | **PARTIAL** | Core history suite green; exhaustive per-command inverse audit not run |
| Frontend parity, all commands and fields | **REPORTED** | 144/144 claimed; comparator historically dropped fields |
| Keyframe golden corpus | **NOT RUN** | Corpus does not exist |
| Cross-dissolve reference equation | **NOT ESTABLISHED** | Frames not yet captured; failure preserved at 17.468 |

## 4. Acceptance verdict

**NOT MET.** The execution evidence available this session is green in the independently run suites except cross-dissolve, but the Wave 1 integration workflows have not executed. Per the completion rule, Wave 1 cannot be declared complete.
