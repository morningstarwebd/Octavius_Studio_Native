# 11 — Phase 3 Slice 1: typed ranking evidence (2026-11-28)

## 1. Scope and decision

Phase 3 was split into five controlled slices. **This document covers Slice 1 only: typed ranking evidence.** Slice 2 (typed elimination reasons) and every later slice were **not started**.

The recovered Phase 1/2 workspace is the source of truth. No ranking weights, hard gates, penalties, blend factors or MMR behaviour were changed. The only behaviour change is that ranking scores which were previously computed and discarded are now **preserved and exposed** through persistence, DTO, bridge and UI.

Guiding constraints honoured:
- Additive-only DTO/serde changes with defaults — old persisted `ClipSet` JSON still deserializes.
- No ranking metadata silently discarded.
- No arbitrary weights introduced (the weight table is unchanged; the test merely verifies the preserved values reproduce the documented blend).
- No branch switch, reset, clean, checkout, unrelated cleanup or commit.

## 2. What changed

### Engine (`octavius-clipping`)
| File | Change |
|---|---|
| `src/types.rs` | New `RankEvidence` struct (candidate id, rank, span duration, raw score, six `(score, confidence)` pairs, final score, overall confidence). `ClipSet.ranking_evidence: Vec<RankEvidence>` added with `#[serde(default, skip_serializing_if = "Vec::is_empty")]`. |
| `src/lib.rs` | Re-export `RankEvidence`. |
| `src/ranking.rs` | `RankingResult` now derives `Serialize, Deserialize` and gains `ranking_evidence` (defaulted). `impl From<&Ranked> for RankEvidence`. `rank()` builds the evidence vector from `Ranked` before flattening to `ClipCandidate`. |
| `src/pipeline.rs` | Persists `ranking.ranking_evidence` into the `ClipSet`. |
| `src/store.rs` | Test fixture updated with `ranking_evidence: Vec::new()`. |

### Native shell (`octavius-tauri-shell`)
| File | Change |
|---|---|
| `src/commands/clipping_dto.rs` | New `RankEvidenceDto` + `From<&RankEvidence>`; `ClipSetDto.ranking_evidence` populated additively. |

### Frontend (`editor-ui`)
| File | Change |
|---|---|
| `src/features/editor/bridge/native-clipping-client.ts` | New `ClippingRankEvidence` interface; `ClipSetDto.ranking_evidence`. |
| `src/features/editor/timeline/clip-this-video-panel.tsx` | Looks up evidence by candidate id and shows `final <score> · rank #<N>` alongside the existing pre-ranking `total_score`. |

### Tests / fixtures (new)
| File | Purpose |
|---|---|
| `tests/fixtures/ranking_fixture.json` | Deterministic Phase 3 ranking baseline: known stage scores, overlapping segments, a silence gap, and expected rejection reasons. Hand-authored inputs, not quality targets or measured media. |
| `tests/ranking_evidence.rs` | 4 regression tests (reasons, full stage evidence + reproducible blend, deterministic serde, backward-compatible old `ClipSet`). |
| `apps/editor-ui/tests/native-clipping-contract.test.ts` | Added "typed ranking evidence crosses the native bridge" assertion (now 12 clipping+caption contract tests). |

### Restored lost benchmark examples (not Slice 1 logic)
Both benchmark examples were untracked before the earlier reset and were absent from the recovery branch. They were restored from the session so the `--examples` gate is meaningful again:
- `rust/engine/crates/octavius-clipping/examples/analysis_bench.rs`
- `rust/engine/crates/octavius-captions/examples/text_pipeline_bench.rs`

## 3. Verification evidence (all commands re-run this session)

| Gate | Command | Result |
|---|---|---|
| Targeted Slice 1 tests | `cargo test --quiet --manifest-path rust/engine/Cargo.toml -p octavius-clipping --test ranking_evidence` | **4 passed, 0 failed, 0 ignored**, exit 0 |
| Full engine suite | `cargo test --quiet --manifest-path rust/engine/Cargo.toml -p octavius-captions -p octavius-clipping` | **227 passed, 0 failed, 1 ignored**, exit 0 (149 + 12 + 11 + 9 caption; 29 + 5 + 4 + 1 + 7 clipping; doc-tests 0) |
| Tauri shell check | `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml --lib` | `Finished dev profile` — compiles; only 2 pre-existing `StillQuality` visibility warnings |
| Examples check | `cargo check --quiet --manifest-path rust/engine/Cargo.toml -p octavius-captions -p octavius-clipping --examples` | **exit 0**, both examples recognized (no "no targets matched" warning) |
| TypeScript typecheck | `pnpm --dir apps/editor-ui typecheck` | **exit 0** (`tsc --noEmit`) |
| Frontend contract tests | `node --import tsx --test tests/native-captions-contract.test.ts tests/native-clipping-contract.test.ts` (in `apps/editor-ui`) | **12 passed, 0 failed**, exit 0 — includes the new evidence test |
| Bridge-wiring gate | `node verify/bridge-wiring-gate.mjs` | **57 problems — identical to baseline**; all pre-existing allow-list issues (audio/analysis/matte/export/scopes). **None** caption-, clipping-, ranking- or evidence-related |

Note on PowerShell: cargo reports some gates as "Exited with code 1" when native tools write warnings to stderr; the authoritative `$LASTEXITCODE` values above are from redirected-output runs and are all `0` except the bridge gate, whose `1` is the expected pre-existing FAIL.

## 4. Eight-state status

| State | Status for Slice 1 |
|---|---|
| Implemented | **Yes** — evidence preserved end to end |
| Unit-tested | **Yes** — 4 new engine tests; full unit suite green |
| Contract-tested | **Yes** — cross-bridge evidence assertion; 12/12 frontend contract tests |
| Integration-tested | **Yes** — evidence flows `rank() → ClipSet → DTO → TS client → UI` |
| E2E-tested | **No** — no GGUF model installed (see limitations) |
| Independently audited | **Yes** — acceptance criteria taken from the audit-only findings in report 10, verified against the new code |
| Deferred | Slices 2–5 (elimination reasons, source-range enforcement, duration-domain correction, MMR/boundary tests) |
| Not implemented | Real-speech WER/CER and timing-accuracy measurement |

## 5. Limitations / honest status

- **No real-speech E2E.** No `.gguf` model is installed anywhere on this machine, so WER/CER, acoustic alignment accuracy and a true UI→ASR→timeline E2E remain **unverified**. All evidence tests use hand-authored transcripts and deterministic inputs.
- `total_score` shown in the UI is still the **pre-ranking** generator score; Slice 1 adds `final`/`rank` from evidence but does not replace `total_score`. Deciding which to emphasise is a UI/UX call outside this slice.
- `story_name` remains always `None` — a later-slice/artifact finding, out of Slice 1 scope.
- `RankingResult.ranking_evidence` is defaulted in serde, so older serialized results with no evidence deserialize as an empty vector; the UI hides the `final`/`rank` suffix in that case.
- The weight constants (0.25/0.20/0.15/0.15/0.15/0.10; blend 0.7/0.3) are **unchanged**. The regression test asserts they reproduce the documented formula; it does not justify or re-tune them.
- The 57 bridge-gate problems are preserved intentionally; `app.rs` and unrelated files were not touched to reduce them.

## 6. Acceptance criteria from the audit (report 10) — Slice 1 resolution

| Audit finding | Resolution |
|---|---|
| `Ranked` evidence discarded at `rank()` flatten | **Addressed** — `RankEvidence` built before flattening and returned on `RankingResult` |
| `Ranked` is `pub(crate)`, non-serializable | **Addressed** — serializable `RankEvidence` is the public carrier; `RankingResult` now serializable |
| UI shows pre-ranking `total_score`, not `final_score` | **Addressed (additively)** — `final`/`rank` shown alongside; `total_score` retained |
| Diagnostics untested | **Addressed** — 4 new tests incl. reproducible-blend and serde round-trip |
| Elimination reasons only in `Vec<String>`, never reach DTO/UI | **Deferred to Slice 2** |
| Source-range not enforced in clipping | **Deferred to Slice 3** |
| Span duration includes gaps | **Deferred to Slice 4** |
| MMR effectively dead / boundary tests missing | **Deferred to Slice 5** |

## 7. Boundary / execution statement

Slice 1 is complete and verified. **Slice 2 was not started.** The next step requires explicit approval before any typed-elimination-reasons work begins.
