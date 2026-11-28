# 14 — Phase 3 Slice 4: duration-domain correction (2026-11-28)

## 1. Duration semantics audit (before code changes)

| Calculation | Domain before | Verdict |
|---|---|---|
| `PipelineInput.audio_duration_s = mapping.audio_duration_seconds()` | full source-media duration | Correct — ASR sees the whole file; unchanged |
| `segment::build_chunk_plan` / `build_ranges` | full source-media duration | Correct; unchanged (`_ranges` is discarded anyway) |
| `sentence_to_chunk`, `build_atomic_segments` | absolute source-media times (offsets from 0, not chunk-relative) | Correct; unchanged; now covered by tests |
| `AtomicSegment::duration_s()`, `features.rs` | source-media interval length | Correct; unchanged |
| `ClipCandidate.duration = (e.end - h.start).max(1.0)` | **source-media span including dropped gaps** | Correct as data; wrong when consumed as clip length |
| `candidates.rs::apply_duration_penalty(score, duration)` | consumed **source span** | **Domain error** — penalty describes output clip length |
| `ranking.rs` 15–90 s hard constraints | consumed **source span** | **Domain error** — gate describes output clip length |
| `ranking_stage` density (`words / duration`) and retention bands | consumed **source span** | **Domain error** — both describe the output clip |
| `ranking.rs` tie-break duration comparison | consumed **source span** | Same domain error; unchanged weights/thresholds |
| `render.rs` ffmpeg concat of three ranges | rendered clip = sum of ranges | Correct; unchanged |
| `ClipCandidate::rendered_duration_s()` | rendered clip (gaps dropped) | Correct; unchanged, now used explicitly |
| `clipping_dto.rs` `duration_ms`, `v101.rs`, worker/import timeline placement | rendered clip | Correct; unchanged |
| SourceMapping trim vs display | visible source window vs timeline display | Correct; unchanged; `visible_duration_ms()` added for clarity |

**Demonstrated error:** a candidate with hook 0–2 s, body 22–24 s and ending 44–46 s has a **46 s source span** but ffmpeg emits a **6 s clip**. Before this slice it passed the 15–90 s gate and received the 60–90 s duration penalty band. Every duration consumer that describes the viewer's clip must use the rendered domain.

## 2. Old vs corrected semantics

- **Old:** `ClipCandidate.duration` (source span, gaps included) fed the generator penalty and all ranking duration logic. `Ranked`'s own doc comment incorrectly claimed the value was the sum of the three ranges.
- **Corrected:** `ClipCandidate.duration` remains the persisted **source span** (backward compatible), exposed explicitly as `source_span_s()`. All presentation-domain consumers use `rendered_duration_s()` (sum of the three concatenated ranges). `RankEvidence` now carries both `duration_span_s` and an additive `rendered_duration_s`; `Ranked`'s comment was corrected to match the new behavior.
- No weights, thresholds, MMR logic or selection algorithms changed. Only the domain of the value passed to them changed.

### Documented deviation from Python parity

The recovered port deliberately passed the source span into ranking to match Trimora production (noted in audit report 10 and in the previous `tests/ranking.rs` parity test). **Slice 4 intentionally deviates from that behavior** because it is the demonstrated domain error this slice exists to correct. The old parity test was rewritten as `ranking_uses_rendered_duration_not_source_span` with this rationale recorded in the test and here. Gap-free inputs are unaffected: span == rendered duration, so scores, order and evidence are identical.

## 3. Exact files changed

**Engine (`octavius-clipping`)**
- `src/types.rs` — explicit domain docs on `duration`; new `source_span_s()`; `RankEvidence.rendered_duration_s` (`#[serde(default)]`); `ClippingError`/`Result` moved to `errors.rs` and re-exported (line limit).
- `src/errors.rs` (new) — typed failures and result alias, verbatim.
- `src/candidates.rs` — duration penalty now consumes rendered duration; source span still persisted.
- `src/ranking.rs` — hard constraints use `rendered_duration_s()`; `RankEvidence` records both domains; corrected `Ranked` doc comment.
- `src/elimination.rs` — doc comments for `DurationTooShort`/`DurationTooLong` updated to rendered domain.
- `src/timebase.rs` — `visible_duration_ms()` accessor on `SourceMapping`.
- `src/lib.rs` — `errors` module registration.

**Tests**
- `tests/duration_domains.rs` (new) — 8 boundary tests.
- `tests/ranking.rs` — parity test replaced with the documented corrected-domain test.

**Native shell / frontend**
- `apps/desktop/src-tauri/src/commands/clipping_dto.rs` — `RankEvidenceDto.rendered_duration_s`.
- `apps/editor-ui/src/features/editor/bridge/native-clipping-client.ts` — `rendered_duration_s` in `ClippingRankEvidence`.
- `apps/editor-ui/tests/native-clipping-contract.test.ts` — duration-domain bridge assertion (15 tests total).

`app.rs`, caption timing, subtitle behavior, ranking weights, MMR and unrelated concurrent changes were not touched. No commits were made.

## 4. Verification evidence

| Gate | Command | Result |
|---|---|---|
| Targeted | `cargo test --quiet --manifest-path rust/engine/Cargo.toml -p octavius-clipping --test duration_domains --test ranking --test ranking_evidence --test source_range --lib` | **52 passed**, exit 0 (8 + 5 + 4 + 8 + 27) |
| Full engine suite | `cargo test --quiet --manifest-path rust/engine/Cargo.toml -p octavius-captions -p octavius-clipping` | **253 passed, 0 failed, 1 ignored**, exit 0. Slice 3 baseline was 245 + 1 ignored; +8 are Slice 4 tests. |
| Tauri shell check | `cargo check --quiet --manifest-path apps/desktop/src-tauri/Cargo.toml --lib` with reduced-memory flags | **exit 0** |
| Examples | `cargo check --quiet --manifest-path rust/engine/Cargo.toml -p octavius-captions -p octavius-clipping --examples` | **exit 0** |
| TypeScript | `pnpm --dir apps/editor-ui typecheck` | **exit 0** |
| Frontend contract tests | `node --import tsx --test tests/native-captions-contract.test.ts tests/native-clipping-contract.test.ts` | **15 passed, 0 failed**, exit 0 |
| Bridge-wiring gate | `node verify/bridge-wiring-gate.mjs` | **57 pre-existing problems — unchanged**, none caption/clipping/duration-related |
| Line limits | manual count of touched engine files | types 312, ranking 317, candidates 312, elimination 153, timebase 257, source_range 227, errors 26 — all ≤320 |

## 5. Test coverage of the requested domains

- **Full source vs trimmed source**: `t701` (60 s media, 10–40 s visible window, 100 ms display).
- **Non-zero offsets / chunk- vs media-relative**: `t702` (sentences at 10 s and 40 s produce media-relative segments).
- **Candidate span vs rendered duration**: `t703`, `t704` (46 s span vs 6 s rendered; 70 s span vs 14 s rendered).
- **Duration-based generation penalty**: `t704` asserts the score equals the penalty for 14 s, not 70 s.
- **Ranking gate boundaries**: `t705` (15 s and 90 s accepted; 14.999 s and 90.001 s rejected) and the rewritten ranking test.
- **Zero duration**: `t706` (rendered 0 fails gate and ranking).
- **Serialization / bridge**: `t707` (old `RankEvidence` and old `ClipSet` JSON deserialize; new field serializes) plus the contract test.
- **Unchanged selection for unaffected inputs**: `t708` (gap-free candidates keep IDs, order and evidence), `t704` contiguous case, `t703` equality of domains.

## 6. Unresolved ambiguity / limitations

- **Python parity is intentionally broken for gappy candidates** (§2). If strict Trimora fidelity is later required, this slice must be reverted or made configurable; no switch was added here.
- `RankEvidence` from Slice 1 that lacks `rendered_duration_s` deserializes to `0.0` (serde default), not an inferred value. This is additive-only; the UI must treat `0.0` as "unavailable" for old evidence.
- V10.1 artifact scores already used rendered duration and were left untouched; they remain metadata only.
- Real-speech E2E remains **unverified** (no GGUF model); no real ffmpeg output duration was measured against the computed value.
- `story_name` remains `None`; unchanged and out of scope.

## 7. Eight-state status

| State | Status |
|---|---|
| Implemented | Yes — explicit domains, corrected presentation consumers |
| Unit-tested | Yes — 8 new boundary tests; full engine suite green |
| Contract-tested | Yes — duration-domain bridge assertion; 15/15 frontend contract tests |
| Integration-tested | Yes — generation, ranking, persistence and DTO carry both domains |
| E2E-tested | No — no GGUF model; rendered output duration not measured from real media |
| Independently audited | Yes — pre-change domain audit in §1; post-change consumer sweep in §2 |
| Deferred | Slice 5 (MMR/boundary behavior tests) |
| Not implemented | Results-dock UI; real-speech WER/CER and timing accuracy |

## 8. Boundary statement

Slice 4 is complete and verified. **Slice 5 was not started.** No commit was made.
