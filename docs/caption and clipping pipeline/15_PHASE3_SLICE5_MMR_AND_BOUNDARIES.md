# 15 — Phase 3 Slice 5: MMR and boundary verification (2026-11-28)

## 1. MMR audit (before tests)

| Question | Finding |
|---|---|
| Candidate representation used for similarity | `ranking.rs:242-246` builds `format!("{hook_text} {body_text} {ending_text}")`. `embed.rs` lowercases whitespace tokens, hashes each with MD5 into one of 384 buckets, counts occurrences (+1) and L2-normalises. This is the offline Trimora fallback; `transcript_snippet`, `segment_ids`, scores and timings are **not** embedded. |
| Selection rule | `mmr = MMR_QUALITY * final_score - MMR_DIVERSITY * max_sim` over already-selected candidates, strict `>` comparison, first maximum wins. `MMR_QUALITY = 0.7`, `MMR_DIVERSITY = 0.3` unchanged. |
| Does source-span duration influence MMR? | **No.** After Slice 4, `final_score` derives density/retention from `rendered_duration_s()`, and tie-break uses rendered duration. The persisted `duration` (source span) appears only in `source_span_s()` / `RankEvidence.duration_span_s`. Verified by `t804`. |
| Does rendered duration influence MMR? | Yes, indirectly through `final_score` (density/retention) and tie-break; the diversity term is text-only. This is the intended corrected semantics. |
| Duplicate / near-duplicate handling | `novelty` penalises semantic duplicates at cosine ≥ 0.75 and timestamp duplicates within 2 s / 5 s; MMR diversity only applies when the pool exceeds `top_k`. `DUPLICATE_*` constants remain unused (no duplicate *elimination* gate exists). |
| When MMR actually runs | Only when `candidates.len() > top_k`. Production generates at most 20 and calls `rank(..., 20)`, so MMR **early-returns in production**. It is exercised in tests with pools of 21–25. |
| Determinism | Embeddings are corpus-independent; `finish_ranking` sorts by `final_score.total_cmp`, then applies the original pairwise tie-break. Selection iterates indices in ascending order with strict `>`. Repeated runs are byte-identical (`t808`). The pairwise tie-break is not a strict weak ordering — a known property of the ported algorithm, left unchanged. |

**No MMR code, weight, threshold or ranking rule was changed in this slice.**

## 2. Boundary tests added

New file `rust/engine/crates/octavius-clipping/tests/mmr_boundaries.rs` — 10 tests:

| Test | Coverage |
|---|---|
| `t801` | Similarity on concatenated hook/body/ending text; identical = 1.0, near-duplicate > unrelated, unrelated below 0.75 |
| `t802` | MMR activates only above `top_k`; 20/20 produces no MMR evidence; 25/20 produces 5 `top_k_cap` records; weights still 0.7/0.3 |
| `t803` | An identical duplicate loses to a diverse candidate |
| `t804` | Large dropped gaps: 46 s span vs 6 s rendered; rejected before MMR with `duration_too_short`; every surviving record has rendered duration in 15–90 s |
| `t805` | Candidates rejected by source-range validation never enter the MMR pool; ranking evidence stays aligned |
| `t806` | Empty pool, single candidate, and `top_k = 0` (all dropped by `top_k_cap`) |
| `t807` | Overlapping source ranges are penalised by novelty, not eliminated by a hard gate |
| `t808` | Deterministic ranked IDs, evidence, eliminations and counts across repeated runs |
| `t809` | Rendered-duration boundaries 15 s and 90 s survive the gate; MMR may still drop either — no duration-gate error |
| `t810` | Historical evidence default is assessed (see §3) |

Contract test added: "MMR keeps its existing representation and weights" (16 frontend contract tests total).

## 3. Compatibility assessment: `rendered_duration_s = 0.0` default

- Slice 1 `RankEvidence` JSON has no `rendered_duration_s`; serde inserts `0.0` via `#[serde(default)]`.
- **Assessment:** this is a sentinel, not a measurement. A genuine zero-length rendered clip cannot pass the Slice 3/4 gates and be ranked, so `0.0` in persisted ranking evidence can only mean "field absent in a historical record".
- **No silent reinterpretation:** the value is *not* copied from `duration_span_s`, and no consumer infers a rendered duration for old records. `t810` asserts `old.rendered_duration_s == 0.0`, `old.duration_span_s` unchanged and the two differ.
- Downstream consumers (DTO → TS `ClippingRankEvidence`) receive a typed `number`; the existing UI reads `final_score`/`rank` only and does not present `rendered_duration_s`. If a future UI renders it, `0.0` must be treated as "unavailable for historical records" rather than a real duration.

## 4. Verification evidence

| Gate | Command | Result |
|---|---|---|
| MMR tests | `cargo test --quiet --manifest-path rust/engine/Cargo.toml -p octavius-clipping --test mmr_boundaries` | **10 passed**, exit 0 |
| Full engine suite | `cargo test --quiet --manifest-path rust/engine/Cargo.toml -p octavius-captions -p octavius-clipping` | **263 passed, 0 failed, 1 ignored**, exit 0. Slice 4 baseline was 253 + 1 ignored; +10 are Slice 5 tests. |
| Tauri shell check | `cargo check --quiet --manifest-path apps/desktop/src-tauri/Cargo.toml --lib` with reduced-memory flags | **exit 0** |
| Examples | `cargo check --quiet --manifest-path rust/engine/Cargo.toml -p octavius-captions -p octavius-clipping --examples` | **exit 0** |
| TypeScript | `pnpm --dir apps/editor-ui typecheck` | **exit 0** |
| Frontend contract tests | `node --import tsx --test tests/native-captions-contract.test.ts tests/native-clipping-contract.test.ts` | **16 passed, 0 failed**, exit 0 |
| Bridge-wiring gate | `node verify/bridge-wiring-gate.mjs` | **57 pre-existing problems — unchanged**, none caption/clipping/MMR-related |
| Behavior preservation | no engine or shell source file was modified in Slice 5; only test files and one contract assertion | selection behavior provably unchanged |

## 5. Unresolved ambiguity / limitations

- **MMR is dead in the production path** (pool capped at 20, `top_k = 20`). This slice verifies it under test-sized pools but does not enable it in production — enabling it would be a selection redesign and was explicitly excluded.
- **Tie-break is not a strict weak ordering** (pairwise swaps); it is deterministic for a given input but order-dependent. Left unchanged as part of the ported algorithm.
- **No duplicate-candidate elimination gate exists**; near-duplicates are penalised only. No reason category was invented.
- **No GGUF model installed** → real-speech E2E and measured output diversity remain unverified.
- `story_name` remains `None`; unchanged and out of scope.

## 6. Eight-state status

| State | Status |
|---|---|
| Implemented | No production code change — this is a verification slice; tests and contract assertion implemented |
| Unit-tested | Yes — 10 MMR/boundary tests |
| Contract-tested | Yes — MMR representation/weights assertion; 16/16 frontend contract tests |
| Integration-tested | Yes — MMR with source-range filtering and rendered-duration gates |
| E2E-tested | No — no GGUF model |
| Independently audited | Yes — source-level MMR audit recorded in §1 |
| Deferred | Any MMR activation in production, tie-break redesign, results-dock UI |
| Not implemented | Results dock; real-speech WER/CER and output-diversity measurement |

## 7. Boundary statement

Slice 5 is complete and verified. The approved Phase 3 plan contained five slices; no Slice 6 was defined in it. **Nothing beyond Slice 5 was started**, and any further work requires an explicit scope decision. No commit was made.
