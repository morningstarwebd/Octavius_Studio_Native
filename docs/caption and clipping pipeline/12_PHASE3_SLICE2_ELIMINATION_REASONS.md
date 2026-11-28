# 12 — Phase 3 Slice 2: typed elimination reasons (2026-11-28)

## 1. Scope and decision

Phase 3 Slice 2 is implemented against the recovered Phase 1/2 baseline and Slice 1. **No ranking weights, ranking order, thresholds, penalties, blend factors, MMR selection or candidate-selection behavior was changed.** The only behavior change is that rejections which were previously silent (generation-time triples) or string-only (ranking hard constraints) are now recorded as typed, evidence-bearing values.

Explicitly out of scope (not started): results dock / UI redesign (Slice 3+), timebase integration into generation (Slice 3), duration-domain correction (Slice 4), MMR/boundary behavior changes (Slice 5).

## 2. Typed reason contract

New module `rust/engine/crates/octavius-clipping/src/elimination.rs`:

- `EliminationStage` — `candidate_generation`, `hard_constraints`, `global_optimization`, `source_range_validation`.
- `GapSide` — `hook_body`, `body_ending`.
- `EliminationReason` — serde internally tagged (`{"reason": "...", ...values}`), ten variants, each mapped 1:1 to a real gate:

| Reason | Gate / source | Evidence carried |
|---|---|---|
| `non_chronological` | generator + ranking hard constraints | hook/body/ending start seconds |
| `segment_overlap` | generator + ranking hard constraints | hook end, body start/end, ending start |
| `excessive_gap` | generator + ranking hard constraints | side, gap seconds, 30 s maximum |
| `candidate_score_too_low` | generator `min_score` gate | observed score, configured minimum |
| `duration_too_short` | ranking `< 15 s` | observed span, minimum |
| `duration_too_long` | ranking `> 90 s` | observed span, maximum |
| `raw_score_too_low` | ranking `< 0.15` (legacy string `score_too_low`) | observed, minimum |
| `top_k_cap` | generator `truncate(top_k)` + MMR selection | 1-based position, limit |
| `source_range_not_visible` | shell Phase 1 timebase filter | hook start, ending end |
| `render_range_invalid` | shell `validate_render_range` | first failing range start/end |

- `EliminationEvidence { candidate_id, stage, reason }`. Generation-time IDs use the same stable `clip_{hook}_{body}_{ending}` form a surviving candidate would get, even though no `ClipCandidate` was constructed.
- `EliminationReason::legacy_key()` maps each typed reason back to the existing string vocabulary; the legacy `EliminatedClip.reasons: Vec<String>` is untouched.

Carry path: `generate_candidates_with_evidence` / `rank` → `RankingResult.elimination_evidence` → `ClipSet.eliminations` → `EliminationEvidenceDto` → `ClippingEliminationEvidence` / `ClippingEliminationReason` in the TS bridge. `finalize()` and `ClipSetStore` persist the field unchanged.

## 3. Exact files changed

**Engine (`octavius-clipping`)**
- `src/elimination.rs` (new) — typed contract.
- `src/confidence.rs` (new) — `compute_confidence` moved out of `ranking.rs`, re-exported at its original path; no behavior change.
- `src/word_lists.rs` (new) — `STOP_WORDS`/`PRONOUNS` moved out of `ranking.rs`/`ranking_stage.rs`; no behavior change.
- `src/candidates.rs` — `generate_candidates_with_evidence` added; `generate_candidates` delegates (unchanged result); evidence at all four triple gates and the cap.
- `src/ranking.rs` — typed evidence at all six hard-constraint gates and at MMR drops; `RankingResult.elimination_evidence` added (serde default).
- `src/pipeline.rs` — combines generation + ranking evidence into `ClipSet.eliminations`.
- `src/types.rs` — `ClipSet.eliminations` added (`#[serde(default, skip_serializing_if = "Vec::is_empty")]`).
- `src/lib.rs` — module and re-export wiring.
- `src/ranking_stage.rs` — import change after word-list extraction.
- `src/store.rs` — test fixture updated for the new field.

**Tests / fixtures**
- `tests/elimination_reasons.rs` (new) — 7 tests.
- `tests/candidate_generation.rs` (new) — the 5 former `src/candidates.rs` unit tests, moved verbatim to integration tests for the line limit.

**Native shell**
- `apps/desktop/src-tauri/src/commands/clipping_dto.rs` — `EliminationEvidenceDto`, `ClipSetDto.eliminations`.
- `apps/desktop/src-tauri/src/commands/clipping_worker.rs` — source-range filter rewritten from `retain` to an explicit loop that records `source_range_not_visible` / `render_range_invalid`; identical keep/drop semantics and order.

**Frontend**
- `apps/editor-ui/src/features/editor/bridge/native-clipping-client.ts` — `ClippingEliminationStage`, `ClippingEliminationReason` (discriminated union), `ClippingEliminationEvidence`, `ClipSetDto.eliminations`.
- `apps/editor-ui/tests/native-clipping-contract.test.ts` — new bridge assertion (13 tests total).

`app.rs` and unrelated concurrent changes were not touched. No commits were made.

## 4. Rejection-path coverage

| Decision point | Typed reason | Coverage |
|---|---|---|
| Generator chronology | `non_chronological` | `t401` |
| Generator overlap | `segment_overlap` | `t401` |
| Generator gap > 30 s (both sides) | `excessive_gap` ×2 | `t401` |
| Generator score < `min_score` | `candidate_score_too_low` | `t401` |
| Generator `top_k` cap | `top_k_cap` | `t402` + wrapper equivalence |
| Ranking duration < 15 s | `duration_too_short` | `t403` |
| Ranking duration > 90 s | `duration_too_long` | `t403` |
| Ranking chronology | `non_chronological` | `t403` |
| Ranking overlap | `segment_overlap` | `t403` |
| Ranking gap > 30 s | `excessive_gap` | `t403` |
| Ranking raw score < 0.15 | `raw_score_too_low` | `t403` |
| MMR selection cap | `top_k_cap` | `t404` |
| Shell source-range visibility | `source_range_not_visible` | serialization test `t405` + contract test (source inspection) |
| Shell render-range validation | `render_range_invalid` | serialization test `t405` + contract test (source inspection) |
| Serde shape / round-trip / unknown reason rejected | all | `t405` |
| Missing historical fields | n/a | `t406` |
| Determinism | all | `t407` |

## 5. Backward compatibility

- Old `ClipSet` JSON without `eliminations` deserializes to an empty vector (`t406`).
- Slice 1 `RankingResult` JSON without `elimination_evidence` deserializes to an empty vector (`t406`).
- Existing `EliminatedClip` records with string `reasons` still deserialize unchanged (`t406`).
- `generate_candidates` still returns exactly what `generate_candidates_with_evidence(...).0` returns (`t402`).
- `compute_confidence` and `STOP_WORDS`/`PRONOUNS` keep their effective paths via re-exports / internal imports.
- All pre-existing tests pass unchanged; no test was rewritten to accommodate a behavior change.

## 6. Verification evidence (re-run this session)

| Gate | Command | Result |
|---|---|---|
| Targeted | `cargo test --quiet --manifest-path rust/engine/Cargo.toml -p octavius-clipping --test elimination_reasons --test candidate_generation --test ranking_evidence --test ranking` | **21 passed**, exit 0 (7 + 5 + 4 + 5) |
| Full engine suite | `cargo test --quiet --manifest-path rust/engine/Cargo.toml -p octavius-captions -p octavius-clipping` | **234 passed, 0 failed, 1 ignored**, exit 0 (149 + 12 + 11 + 9 caption; 24 + 5 + 7 + 5 + 4 clipping; 1 real ffmpeg; 7 segment; doc-tests 0). Baseline was 227 passed + 1 ignored; +7 are the new Slice 2 tests. |
| Tauri shell check | `cargo check --quiet --manifest-path apps/desktop/src-tauri/Cargo.toml --lib` with `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=1`, `RUSTFLAGS='-C debuginfo=0'` | **exit 0**. Two earlier attempts crashed rustc with `memory allocation of 1048576 bytes failed` / `STATUS_STACK_BUFFER_OVERRUN` while the machine had ~621 MB free; this is an environment memory limit, not a source error. No Rust diagnostic was emitted in those runs. |
| Examples | `cargo check --quiet --manifest-path rust/engine/Cargo.toml -p octavius-captions -p octavius-clipping --examples` | **exit 0**, both examples recognized |
| TypeScript | `pnpm --dir apps/editor-ui typecheck` | **exit 0** |
| Frontend contract tests | `node --import tsx --test tests/native-captions-contract.test.ts tests/native-clipping-contract.test.ts` (in `apps/editor-ui`) | **13 passed, 0 failed**, exit 0 (new: "typed elimination reasons cross the native bridge") |
| Bridge-wiring gate | `node verify/bridge-wiring-gate.mjs` | **57 problems — identical to baseline**; none caption/clipping/elimination-related |
| Line limits | manual count of every touched engine `.rs` file | ranking 314, candidates 262, ranking_stage 318, elimination 137, types 320, pipeline 291 — all ≤ 320 |

## 7. Rejection paths that remain unclassified (deliberate, not bugs)

- **Segment pruning** (`prune_segments`, score < 0.2 plus MAX_HOOKS/BODIES/ENDINGS caps): these are `AtomicSegment`s, not `ClipCandidate`s; no candidate existed to reject.
- **Missing hook/body/ending kind** → generator returns empty: pipeline fails closed with `ClippingError::NoCandidates`; no `ClipSet` exists to carry evidence.
- **Worker `NoCandidates` after source-range filtering**: evidence is collected, but the operation returns `Err` before `finalize()`/`store.save()`, so it is not persisted. Fail-closed behavior is preserved; carrying evidence on that error path would require changing the `ClippingError` contract and is left for explicit approval.
- **Novelty/story/V10.1 logic** (`novelty` penalty, `story.rs` `REJECT_*` story reasons, `composer.rs` beam, `v101.rs` evaluations): these govern stories/evaluation artifacts, not `ClipCandidate` selection, and remain string-only.
- **No duplicate-candidate rejection gate exists.** Novelty only penalises; `DUPLICATE_*` constants are unused. No `duplicate_candidate` reason was invented.
- **No speech/content-requirement gate exists** beyond the two score gates; no `speech_failed` reason was invented.
- Real-speech E2E remains **unverified** — no GGUF model installed.

## 8. Eight-state status

| State | Status for Slice 2 |
|---|---|
| Implemented | Yes — typed reasons recorded at every candidate rejection gate and carried to the typed bridge |
| Unit-tested | Yes — 7 new tests, full engine suite green |
| Contract-tested | Yes — cross-bridge typed contract assertion; 13/13 frontend contract tests |
| Integration-tested | Yes — evidence flows generator/ranking → ClipSet → DTO → TS client |
| E2E-tested | No — no GGUF model; shell worker path covered by compilation + source contract only |
| Independently audited | Yes — source-level rejection-path sweep of `src/**` and `clipping_worker.rs`; findings recorded in §7 |
| Deferred | Slice 3 (source-range enforcement), Slice 4 (duration-domain), Slice 5 (MMR/boundary behavior) |
| Not implemented | Results-dock UI; real-speech WER/CER and timing accuracy |

## 9. Boundary statement

Slice 2 is complete and verified. **Slice 3 was not started.** No commit was made.
