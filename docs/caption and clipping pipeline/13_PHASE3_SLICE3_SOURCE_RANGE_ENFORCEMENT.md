# 13 — Phase 3 Slice 3: source-range enforcement (2026-11-28)

## 1. Audit of existing enforcement points (before any code change)

| Boundary | Existing Phase 1/2 implementation | Gap found |
|---|---|---|
| Candidate generation | `candidates.rs` enforced chronology, non-overlap, ≤30 s gaps, score and duration span only. | No check that a hook/body/ending interval is finite, non-negative, positive-length or inside probed media duration. NaN/negative times could be generated and later fail the whole render batch. |
| Source-media duration | `SourceMapping::new` (`timebase.rs`) rejects zero/negative duration and trim past media; shell probes the file. | Engine preflight only checked `audio_duration_s > 0`; generated candidates were never checked against the duration it already had. Non-finite duration was not rejected. |
| Visible source window | `SourceMapping::candidate_is_visible` / `validate_render_range`, applied by `clipping_worker.rs` **after** analysis. | The engine's accepted `ClipSet` could contain out-of-window candidates; validation was a downstream filter, not an engine invariant. |
| Render ranges | `render::validate_ranges` before ffmpeg; shell rechecked via `validate_render_range`. | No evidence captured at engine acceptance; render failure aborted the whole batch. |
| Final import | `clipping_import.rs` revalidated each range with `range_inside_window` against the current project trim. | Revalidation was correct and is preserved, but emitted only a string error — no typed evidence for the rejected candidate. |

**Decision:** extend the Phase 1 primitives — `timebase::range_inside_window`, `timebase::SourceMapping`, `render::validate_ranges` — into one shared gate. Nothing in `timebase.rs` or `render.rs` was rewritten.

## 2. The invariant

> Every accepted candidate's three source intervals must be finite, non-negative, positive-length, inside the probed media duration, inside the permitted visible source window (when one is supplied), and valid for rendering.

`SourceRangeGate::interval_fault` checks in a fixed order (`NonFinite` → `NegativeStart` → `EmptyInterval` → `ExceedsMediaDuration` → `OutsideVisibleWindow`), so output is deterministic. First fault wins.

## 3. Exact files changed

**Engine (`octavius-clipping`)**
- `src/source_range.rs` (new) — `SourceRangeFault`, `SourceRangeGate`, `filter_accepted_candidates`, 3 unit tests. Reuses `range_inside_window` and `validate_ranges`.
- `src/candidates.rs` — `generate_candidates_with_source_range` validates all three intervals before accepting a triple; `generate_candidates_with_evidence` delegates with an unbounded gate so legacy behavior is unchanged.
- `src/pipeline.rs` — new `run_with_mapping` accepts the Phase 1 `SourceMapping`, derives the gate, rejects non-finite duration / duration mismatch, applies the gate at generation and at the accepted-set boundary, fails closed when nothing survives. `run` delegates with `None`.
- `src/elimination.rs` — 4 additive `EliminationReason` variants: `source_range_non_finite`, `source_range_negative`, `source_range_empty`, `source_range_exceeds_media`.
- `src/timestamp.rs` (new) — `now_rfc3339`/`civil_from_days` moved verbatim out of `pipeline.rs` for the line limit; re-exported from `pipeline`.
- `src/lib.rs` — module/re-export wiring.

**Native shell**
- `clipping_worker.rs` — passes `Some(mapping)` into `run_with_mapping`; its existing source-range filter remains as the shell boundary recheck.
- `clipping_import.rs` — revalidation now uses `SourceRangeGate::for_window` against the **current** project trim; each rejected candidate gets a typed `EliminationEvidence` record.
- `clipping_dto.rs` — `ClippingImportResult.rejections: Vec<EliminationEvidence>` (additive).

**Frontend**
- `native-clipping-client.ts` — 4 new reason variants in `ClippingEliminationReason`; `ClippingImportDto.rejections`.
- `native-clipping-contract.test.ts` — new invariant-contract assertion (14 tests total).

**New test**
- `tests/source_range.rs` — 8 boundary-focused integration tests.

`app.rs`, `timebase.rs`, `render.rs`, Phase 1/2 contracts and unrelated concurrent changes were not modified. No commits were made.

## 4. Rejection-path accounting

| Path | Reason / stage | Where | Covered by |
|---|---|---|---|
| Non-finite interval | `source_range_non_finite`, generation or accepted-set | gate | `t503`, unit test |
| Negative start | `source_range_negative`, generation | gate | `t503`, unit test |
| Zero-length / reversed interval | `source_range_empty`, generation/accepted-set | gate | `t503`, `t505` |
| Past media duration | `source_range_exceeds_media`, generation | gate | `t503` |
| Outside visible window (analysis) | `source_range_not_visible`, `source_range_validation` | generation + engine filter | `t504`, unit test |
| Outside visible window (shell) | `source_range_not_visible`, `source_range_validation` | worker recheck | Slice 2 contract test |
| Invalid render range | `render_range_invalid`, `source_range_validation` | worker; `render::validate_ranges` preserved | `t505`, existing render test |
| Outside current trim (import) | typed reason + `rejections`, `source_range_validation` | import revalidation | `t506`, contract test |
| Zero/negative/non-finite media duration | `InvalidInput` / `NoCandidates`, no result published | preflight | `t508` |
| All candidates rejected | `NoCandidates` (fail closed) | engine | `t508` + design |

Segment-level pruning and story/V10.1 rejection remain out of scope (different domain, no `ClipCandidate`), as recorded in report 12.

## 5. Behavior preservation and compatibility

- `t501`: `run()` and `run_with_mapping()` with a full-window mapping produce **identical** candidates and ranking evidence, with zero eliminations — valid inputs keep their existing selection.
- `t507`: a legacy serialized `ClipSet` without `eliminations` still deserializes; all its candidates pass the gate.
- `t502`: exact source start/end, 1 ms offsets and chunk boundaries inside the window are accepted.
- `generate_candidates` / `generate_candidates_with_evidence` still return the same values as before Slice 3 (unbounded gate).
- Import failures for range violations now return `Ok(success: false, rejections: [...])` instead of `Err(String)`; the user-visible message is unchanged (`CLIPPING_RANGE_OUTSIDE_SOURCE: ...`) and the UI already handles `success: false`.
- `now_rfc3339` logic was verified byte-for-byte against the pre-extraction source.

## 6. Verification evidence (re-run this session)

| Gate | Command | Result |
|---|---|---|
| Targeted | `cargo test --quiet --manifest-path rust/engine/Cargo.toml -p octavius-clipping --test source_range --test elimination_reasons --test ranking_evidence --test ranking --test candidate_generation --lib` | **56 passed**, exit 0 (8 + 7 + 4 + 5 + 5 + 27) |
| Full engine suite | `cargo test --quiet --manifest-path rust/engine/Cargo.toml -p octavius-captions -p octavius-clipping` | **245 passed, 0 failed, 1 ignored**, exit 0. Baseline Slice 2 was 234 passed + 1 ignored; +11 are Slice 3 tests. |
| Tauri shell check | `cargo check --quiet --manifest-path apps/desktop/src-tauri/Cargo.toml --lib` with `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=1`, `RUSTFLAGS='-C debuginfo=0'` | **exit 0** |
| Examples | `cargo check --quiet --manifest-path rust/engine/Cargo.toml -p octavius-captions -p octavius-clipping --examples` | **exit 0** |
| TypeScript | `pnpm --dir apps/editor-ui typecheck` | **exit 0** |
| Frontend contract tests | `node --import tsx --test tests/native-captions-contract.test.ts tests/native-clipping-contract.test.ts` | **14 passed, 0 failed**, exit 0 |
| Bridge-wiring gate | `node verify/bridge-wiring-gate.mjs` | **57 problems — unchanged baseline**, none caption/clipping/source-range-related |
| Line limits | manual count of touched engine files | pipeline 305, candidates 305, source_range 227, elimination 153, timestamp 37, timebase 250 — all ≤320 |

Two environmental notes, neither a source error:
- An unrelated concurrent edit added `EditorCommand` variants to `octavius-core` before its reducer arms existed, temporarily blocking the workspace build. It was **not touched**; it was resolved by its owner and all Rust gates were re-run afterwards.
- `cargo check` on the shell needed reduced-memory flags because the machine had very little free memory; with those flags it exits 0.

## 7. Limitations

- Real-speech E2E remains **unverified** (no GGUF model installed); no end-to-end media run exercised the import path.
- Import-time evidence is returned in `ClippingImportResult.rejections` on the `success: false` path; the command still performs no timeline mutation when a range is invalid.
- Media duration at import is not re-probed; the visible window was already validated against it by Phase 1, and `expected_revision` guards stale project state.
- `SourceRangeGate::unbounded()` is only used by the legacy pure generator, never by a production job.

## 8. Eight-state status

| State | Status |
|---|---|
| Implemented | Yes — one gate reused at generation, engine acceptance, shell and import |
| Unit-tested | Yes — 3 gate unit tests + 8 integration tests |
| Contract-tested | Yes — 14/14 frontend contract tests incl. boundary contract |
| Integration-tested | Yes — valid-input equivalence, accepted-set filtering, import revalidation |
| E2E-tested | No — no GGUF model; no real media import exercised |
| Independently audited | Yes — pre-change audit recorded in §1; source-level post-change accounting in §4 |
| Deferred | Slice 4 (duration-domain correction), Slice 5 (MMR/boundary behavior) |
| Not implemented | Results-dock UI; real-speech WER/CER and timing accuracy |

## 9. Boundary statement

Slice 3 is complete and verified. **Slice 4 was not started.** No commit was made.
