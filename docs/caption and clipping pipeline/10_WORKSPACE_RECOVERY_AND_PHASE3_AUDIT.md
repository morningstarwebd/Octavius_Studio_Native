# 10 — Workspace recovery and Phase 3 audit-only pass (2026-11-27)

## 1. Incident

At the start of this session the working tree was **clean at `d38586847` (branch `GPUI_conversion`)**. None of the uncommitted Phase 1 or Phase 2 files existed: model resolver, typed timebase, word provenance, quality validator, evidence tests, or the entire `docs/caption and clipping pipeline/` folder.

**Frozen immediately:** no `git clean`, `reset`, `checkout`, `rebase`, or branch switch was performed before the investigation.

## 2. Recovery investigation (in the requested order)

| Order | Source | Result |
|---|---|---|
| 1 | IDE local history (`%APPDATA%\Code\User\History`) | Only unrelated `docs/missing-pieces/07_INDEPENDENT_AUDIT_AND_REMEDIATION.md` snapshots. No match. |
| 2 | Git worktrees / branches / stashes | **Found.** Branch `work/captions-clipping` contains the Phase 1/2 files, including `models/resolver.rs`, `clipping/src/timebase.rs`, `word.rs`, `quality_validate.rs`, `alignment/evidence.rs`, `tests/evidence_and_quality.rs`, and both phase reports. Stashes: none. Other worktree (`node-editor`) had no relevant files. |
| 3 | Windows Previous Versions / File History | No FileHistory store present; not needed after step 2. |
| 4 | Agent session history / temp snapshots | OpenCode shell output files and test logs survived; used as corroborating evidence only. |
| 5 | Terminal logs | Phase 1/2 test outputs corroborated the recorded counts. |

**Recovery decision:** original files were recoverable, so no reconstruction was needed.

**Restore method:** `git restore --source=work/captions-clipping --worktree -- <explicit file list>` — file-level only, no branch switch, no reset/clean. Three edits present in the conversation but absent from the branch (`state/core.rs` `caption_jobs` field + init, AI tool/capability descriptions, legacy menu route removal) were re-applied manually. `app.rs` was left untouched.

## 3. Fresh verification (counts earned after recovery, not carried forward)

| Check | Result |
|---|---|
| `cargo test -p octavius-captions -p octavius-clipping` | **223 passed, 0 failed, 1 ignored**, exit 0 (149 + 12 + 11 + 9 caption; 29 + 5 + 1 + 7 clipping) |
| `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml --lib` | exit 0 |
| `cargo check ... --examples` | exit 0 |
| `pnpm --dir apps/editor-ui typecheck` | exit 0 |
| Frontend contract tests | **11 passed, 0 failed**, exit 0 |
| Bridge-wiring gate | **57 pre-existing problems**, none caption/clipping; the earlier 374-problem regression disappeared because `app.rs` was also back to baseline |
| Real-speech E2E | Not run — no GGUF model installed |

Phase 1 and Phase 2 contracts are intact. Baseline restored and verified.

## 4. Phase 3 — audit-only pass (no ranking code changed)

Two independent read-only audits were performed against this baseline: one on ranking/explainability, one on candidate generation/segmentation/artifacts. The findings below are source observations with line evidence; no implementation decision has been applied.

### 4.1 Ranking chain (`src/ranking.rs`, `src/ranking_stage.rs`)

- `rank()` executes: hard constraints → narrative → context → hook quality → density → retention → novelty → confidence-weighted blend → tie-break → MMR (`ranking.rs:227-248`). `rank_default` is a thin wrapper with no caller (`:271-275`).
- All stage weights (`config.rs:33-39`), blend `0.7/0.3` (`:74-76`), hard gates (`:26-31`) and penalties (`ranking_stage.rs:100-104,145-149`) are compile-time constants.
- `Ranked` carries six `(score, confidence)` pairs, raw/final scores and a rank, but is `pub(crate)`, non-serializable, and its evidence is discarded at `ranking.rs:242` (`ranked = candidates.map(|r| r.clip)`). `RankingResult` has only `Clone, Debug` (`:46`).
- Elimination reasons exist only as `Vec<String>` on `EliminatedClip` (`ranking.rs:36-43`), are collected at `:66-92`, and never reach `ClipSet`, the DTO or the UI. The worker reads only `outcome.clip_set` (`clipping_worker.rs:153,190`).
- The UI displays `candidate.total_score` (`clipping_dto.rs:133`), which is the **pre-ranking** generator score, not `raw_score` after penalties nor `final_score` (`ranking.rs:153`).
- MMR is effectively dead: generation caps at 20 (`candidates.rs:182-184`) and `rank` is called with `top_k=20` (`pipeline.rs:173`), so `global_optimization` early-returns (`ranking.rs:186-191`). The only MMR test (`tests/ranking.rs:83-89`) uses 25 identical embeddings and never checks diversity or membership.
- `compute_confidence` (`ranking.rs:250-269`) has no callers; real transcription confidence (`pipeline.rs:140-142`) never influences ranking.
- Tie-break uses pairwise swaps with a 0.001 score window and EPSILON sub-windows (`ranking.rs:159-182`), which is not a strict weak ordering and has no ID fallback.
- Novelty only penalises (`ranking_stage.rs:276-317`); it breaks at the first semantic match (`:296`) and only novel candidates enter `seen` (`:313`). `DUPLICATE_*` constants (`config.rs:102-103`) are unused.
- Test gaps: duration boundaries (15/90), gap=30, score=0.15, similarity=0.75, overlapping/non-chronological candidates, empty ranking input, exact ties, penalty/tie-break formulas, distinct-text MMR, and all diagnostic fields are untested (`tests/ranking.rs:31-89`).

### 4.2 Candidate generation / segmentation / artifacts

- **Hook/body/ending** are detected by substring patterns on lowercased text, only on the first/last sentence of a chunk (`segment.rs:146-183`): `"how"` matches `"somehow"`, `"so"` matches `"person"`. In production each chunk is one sentence (`clipping_worker.rs:63-64`), so hook wins over ending by pattern order.
- Chunk times are uniformly interpolated (`segment.rs:203-215`), not word-timed; the word timings are carried but deliberately unused (`segment.rs:5-8`).
- Small-segment merge keeps the previous `kind`, silently absorbing a short hook/ending role (`segment.rs:235-247`). Overlap dedup (`merge_transcript_text`, `:105-117`) is computed then discarded (`pipeline.rs:147`).
- Candidate triples require chronology, non-overlap and ≤30 s gaps (`candidates.rs:112-125`); span duration includes dropped gaps (`:127`), and the soft duration penalty uses that span (`:71-83`).
- `flow_score` is purely gap-based (`candidates.rs:87-92`); "semantic" similarity is MD5-bucketed term frequency (`embed.rs:17-49`), not meaning. `audio_intensity = text.len()/200` (`features.rs:19`).
- **Dead computations on every job**: chunk plan and merged text (`pipeline.rs:127-133,147`), topic blocks (`:159,191`), V10.1 portfolio/dedup/narrative/MMR (`:175-176,191`), story blueprints/coverage (`:163,191`), ranking diagnostics (`ranking.rs:47-53` unused by worker), evaluations, `SegmentFeature.transcription_confidence` (`features.rs:79`).
- `story_name` is initialized `None` (`candidates.rs:176`) and never assigned; the results UI's story label is therefore always empty (`clip-this-video-panel.tsx:287`).
- Insufficient source: `NoCandidates` is checked only before ranking (`pipeline.rs:168-170`); if ranking eliminates everything, an empty set is finalized and saved (`:172-173,204-213`). NaN times can survive comparisons in `hard_constraints` (`ranking.rs:67-85`) then fail the whole render batch (`render.rs:13-23`).
- DTO duration semantics are mixed: `source_in/out_ms` are span endpoints while `duration_ms` is rendered sum (`clipping_dto.rs:130-132`).

### 4.3 Prioritized Phase 3 findings (for the implementation decision)

| Sev | Finding | Evidence |
|---|---|---|
| **High** | Ranking evidence and elimination reasons are discarded at every boundary; UI shows an unrelated pre-ranking score. | `ranking.rs:12-53,242`; `clipping_dto.rs:133`; `clip-this-video-panel.tsx:285-294` |
| **High** | Phase 1 source-range/timebase contract is **not present in the clipping crate**: `SourceMapping` is only in preview code; clipping still uses `display.to - from`, transcribes the whole file, and has no visible-range filter. | `clipping.rs:96-121`; `clipping_worker.rs:47-55,96-117`; `pipeline.rs:127-133,191`; `render.rs:13-23` |
| **High** | Duration validity is applied to gap-inclusive span, so a 6 s clip with 40 s silence passes as 46 s. | `ranking.rs:61-71`; `types.rs:111,143-148`; `tests/ranking.rs:45-57` |
| **Medium-High** | MMR diversity unreachable in production; duplicates only receive a 10 % soft penalty. | `candidates.rs:182-184`; `ranking.rs:186-191`; `ranking_stage.rs:299-315` |
| **Medium-High** | Fourteen heavy artifact stages are computed then discarded; no "story" or semantic quality reaches a delivered clip. | `pipeline.rs:156-176,191,194-200`; `clipping_worker.rs:153` |
| **Medium** | All-ranked-out results are silently saved as an empty set instead of failing closed. | `pipeline.rs:168-173,204-213`; `clipping_worker.rs:189-192` |
| **Medium** | Hook/ending substring false positives and role loss in small-segment merge. | `segment.rs:154-183,235-247` |
| **Medium** | Unused real transcription confidence; mislabelled heuristic scores. | `ranking.rs:250-269`; `features.rs:19,79` |
| **Low** | NaN/inverted ASR times can fail the whole render batch; no frame-aligned boundaries; stale fingerprint unused. | `segment.rs:203`; `render.rs:13-23`; `clipping.rs:223-234` |

## 5. Status

- Workspace recovery: **done and independently verified**.
- Phase 1/2 contracts: **intact**; fresh verification counts recorded above.
- Phase 3: **audit-only complete**. No ranking, segmentation or candidate-generation code was changed in this session.
- Next decision required: approve the Phase 3 implementation slice (typed ranking evidence + elimination reasons, source-range enforcement, duration-domain fix, MMR ordering, targeted tests), or narrow it further.
