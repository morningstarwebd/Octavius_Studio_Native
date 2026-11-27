# 02 — Parity with the parent repositories, and missing logic

## 1. What "ported" means here

The native ports are **not translations line-by-line**. They preserve the parent's *deterministic, clip-producing/scoring logic* and typed shapes, while deliberately replacing external services (Groq LLM, sentence-transformers, FastAPI, YAML config, DAG orchestrator) with local equivalents. Some branches were ported for structural fidelity but then discarded because the parent branch was artifact-only.

Status vocabulary used below:

| Status | Meaning |
|---|---|
| **Implemented** | Parent logic is present and actually used in production code. |
| **Approximated** | Same typed shape and purpose, different algorithm; downstream gates still run. |
| **Stub** | Function exists but does nothing meaningful (e.g. returns a constant). |
| **Inert** | Computed in production but the result is discarded, so it cannot affect output. |
| **Dropped** | Explicit decision to remove (server, SRT/VTT, Python path, LLM calls). |
| **Missing** | Parent capability with no equivalent at all. |
| **Divergent** | Behavior materially differs from the parent. |

---

## 2. Caption engine vs `power-word-detection/`

### 2.1 Parity table

| Parent module / logic | Native state | Evidence |
|---|---|---|
| `main.py::run_pipeline` orchestration | Implemented (reduced step sequence, no render/extract steps) | `pipeline.rs:32-196` |
| Progress sequence 5/10/15/…/92/100, −1 on failure | Implemented; 95% "Generating Formats" dropped by design; `details` always empty | `pipeline.rs:45-61`, `integration.rs:45-58` |
| `audio.py::extract_audio` (ffmpeg) | Dropped in core; moved to Tauri adapter | `captions.rs:183-200` |
| `audio.py::overlap_chunk` 30/2 and 15/3 | Implemented (literals) | `audio.rs:70-89`, `pipeline.rs:72` |
| `audio.py::apply_fade` 50 ms | Implemented, fail-closed (parent swallowed errors) | `audio.rs:91-105` |
| `quality_estimator.py` SNR/rate/fallback/adaptive thresholds | Approximated (rustfft proxy for librosa HPSS); arithmetic parity for adaptive thresholds | `quality.rs:21-126` |
| `transcriber.py` Groq Whisper + retry | Replaced by local whisper.cpp; **retry utility exists but is never wired** | `whisper.rs:14-74`, `retry.rs:14-41`, `pipeline.rs:87-90` |
| `lang_detector.py` | Implemented; production uses only `detect_language` | `language.rs:5-62` |
| `preprocessor.py` 9 filler patterns | Implemented, identical set/order | `filler.rs:5-18` |
| `llm_judge.py` prompt constants + assembly | Implemented but output discarded | `llm/prompts.rs:3-33`, `llm/refine.rs:10-25` |
| `llm_judge.py::refine_transcript` | **Stub / Divergent** — `IdentityRefiner`, no LLM | `inference/mod.rs:72-79`, wiring decision `12_…:11-16` |
| `llm_judge.py::global_consistency_pass` | Ported but unused (parent also skipped it) | `llm/refine.rs:40-47` |
| `lm_check.py` spellcheck | Approximated (embedded word list + edit distance 1) | `lm_check.rs:5-67` |
| `dual_scorer.py` Jaccard/weights/normalization | Implemented | `dual.rs:7-31`, `normalize.rs:5-32` |
| `dual_scorer.py` semantic embeddings | **Stub** — always 1.0, so `ScoringMode::Embedding` behaves exactly like `KeywordOnly` | `dual.rs:19-31` |
| `dual_scorer.py::EMBED_CACHE` | Missing (different, feature-gated, unwired `ContentCache`) | `cache.rs:8-35` |
| `confidence.py` language bug + thresholds | Implemented; bug preserved by default | `confidence.rs:16-34`, `config.rs:117-127` |
| `chunk_merger.py` | Implemented | `merge.rs:11-45` |
| `sentence_splitter.py` | Implemented; pause split is a no-op and unreachable | `sentences.rs:5-31`, `pipeline.rs:161` |
| `aligner.py` WhisperX forced alignment | **Divergent** — linear interpolation, `score = 1.0`, whisper token timestamps discarded | `alignment/engine.rs:11-31`, `whisper.rs:62-72` |
| `aligner.py` retry (`RETRY_ALIGN=2`) | Missing (utility unwired) | `retry.rs:14-41` |
| `alignment_models.py` cache + English fallback | Dropped; manifest installs only Transcription role; no silent downgrade | `manifest.rs:37-42`, `inference/mod.rs:104-136` |
| `alignment_validator.py` | Implemented but warning only, and effectively always passes | `validate.rs:7-21`, `pipeline.rs:186` |
| `drift_clamp.py` | Implemented | `drift.rs:5-21` |
| `hallucination_guard.py` word-count check | Implemented | `hallucination.rs:5-12,24-26` |
| `hallucination_guard.py::repeat_ngram_check` | Ported but never called (bug B-03 preserved) | `hallucination.rs:14-22` |
| `power_detector.py` heuristic + guarantee + fillers | Implemented deterministically | `power/detect.rs:17-105`, `assets/power_words.json:14-71` |
| `power_detector.py` per-segment LLM calls + sleeps | Dropped (decision D-06) | `power/detect.rs:1-2,68` |
| 7-tier priority ranking | Data present, off by default, and "number" category missing | `config.rs:113-115,126`, `power/detect.rs:81-98` |
| `cache.py` | Deferred/unwired; hash algorithm changed (md5 → `DefaultHasher`) | `cache.rs:20-35`, parent `cache.py:17-38` |
| `logger.py` PipelineLogger | Implemented but **success path never calls `end_run()`** | `observability.rs:29-81`, `pipeline.rs:43,56,192` |
| `renderer.py` SRT/VTT + bold | Dropped; bold maps to layer flag | `caption_layer.rs:32-38` |
| `backend/**` REST/WS/SQLite | Dropped entirely | `00_MASTER_INDEX.md:106` |
| Frontend preview renderer | Dropped; editor UI replaces it | `09_RISKS_AND_OPEN_ITEMS.md:48` |

### 2.2 The three caption divergences that matter most

1. **The quality gate is inert.** `IdentityRefiner::refine` trims and returns the input; `clean == refined`. `semantic_similarity` returns 1.0 unconditionally. Jaccard of identical text is 1.0. Therefore the dual score is 1.0 and the threshold fallback can never reject or downgrade a chunk. The parent's LLM could actually change the text, making the gate meaningful. (`inference/mod.rs:72-79`, `dual.rs:19-31`, `pipeline.rs:108-137`, verified by source read.)
2. **Word timings are invented, not measured.** Words are evenly spread across each sentence window with `score = 1.0` (`alignment/engine.rs:21-26`). Whisper's per-token timestamps are discarded (`whisper.rs:62-72`). The validator checks average score and low-score ratio, but all scores are 1.0 and the result is discarded anyway. Practical effect: captions appear at plausible times but are not acoustically aligned; the "power word" bolding is deterministic but the word highlight timing is approximate.
3. **Logging/metrics on success are broken.** `start_run()` is called at `pipeline.rs:43`, `end_run()` only inside the `fail!` macro at `:56`. The success path at `:191-195` calls `logger.summary()` without ending the run, so `duration_s` is always 0 and JSONL logs are never written for successful generations. Tests call `end_run()` manually and therefore miss this. (Verified by source read.)

### 2.3 Other caption findings

- **Panic path:** `octavius_captions_import` accepts any role string the parser knows, including `"llm"` (`captions_dto.rs:85-87`); the manifest has only Transcription (`manifest.rs:37-42`) and `manifest::entry` panics for a missing role (`manifest.rs:120-126`). Result: a user-supplied role can panic a Tokio blocking worker.
- **Retry is dead code:** `retry.rs:14-41` is referenced only by tests. A transient Whisper error aborts the whole run.
- **Config is not authoritative:** several active literals bypass declared config fields — SNR threshold (`pipeline.rs:72`), chunk sizes (`audio.rs:72`), hallucination ratio (`hallucination.rs:11`), pause threshold (`sentences.rs:17`), 10-word merge overlap (`merge.rs:26-27`). The implementation report's "every threshold comes from pipeline-config.json" claim is false.
- **Temp directory leak:** the Tauri `generate` command creates a UUID temp dir (`captions.rs:184-185`) and returns early on pipeline error (`captions.rs:212-219`) before `remove_dir_all` at `:220`.
- **Global cancel statics** (`captions.rs:23-24`) mean concurrent requests share cancellation state.
- **Progress `details` is always empty**, and the `Failed` event drops the error string (`pipeline.rs:47,55`; `captions_dto.rs:41-45`), unlike the parent's `{status, percent, details}`.
- **`words_per_line` is now behavior-changing** (`captions.rs:203-205`), reversing the source's deliberate B-05 "ignored" behavior.
- **Documentation drift:** `11_IMPLEMENTATION_REPORT.md:71,76,84-85` says model hashes are placeholders and no real ASR is linked; `manifest.rs:86,100`, `README.md:57-58` and `12_WIRING_DECISION_AND_REPORT.md:26-28` say hashes are pinned and whisper.cpp is linked. The latter matches the source and is the current state.

### 2.4 What the parent does that the native engine deliberately does not

Groq cloud transcription (`transcriber.py:1-17`), Groq Llama refinement (`llm_judge.py:42-55`), per-segment LLM power-word calls with rate-limit sleeps (`power_detector.py:74-133,252-282`), automatic sentence-transformers downloads (`dual_scorer.py:14-18`), FastAPI/WebSocket/SQLite backend, and SRT/VTT rendering. Removing these is intentional and makes the native path genuinely offline; it also removes the parent's only mechanism for semantic text improvement.

---

## 3. Clipping engine vs `Trimora_v2/`

### 3.1 Parity table

| Parent capability | Native state | Evidence |
|---|---|---|
| DAG / orchestrator / budgets / artifacts | **Missing / Divergent** — linear `pipeline::run` in a spawned OS thread | `pipeline.rs:102-201`, `clipping.rs:144-192`; parent `core/dag.py`, `core/orchestrator.py` |
| 26-stage production pipeline | **Partial** — 15 collapsed phases; chunk plan/ranges and merged text computed then discarded | `types.rs:194-236`, `pipeline.rs:127-133,146-147` |
| Audio chunk splitting + parallel workers | **Divergent** — one full WAV via ffmpeg, no worker pool; chunk plan decorative | `clipping_worker.rs:44-58`, `pipeline.rs:127-133` |
| Local/cloud transcription | **Implemented (offline variant)** — whisper.cpp Lite, fail closed | `clipping_worker.rs:60-110` |
| Silence/pause detection | Missing (also dead in parent production) | parent `segmentation_service.py:37-58` |
| Atomic segmentation, interpolation, hook/body/ending, <1.2 s merge | **Implemented**, high fidelity | `segment.rs:154-254`, `tests/segment.rs:20-80` |
| Text-only features | **Implemented**, matches parent production path | `features.rs:14-94` |
| LLM summary + Pass-1 annotation | **Approximated** — deterministic keyword statistics, typed shapes preserved | `semantic.rs:1-7,86-208` |
| Embedding-cluster topic blocks | **Divergent + inert** — naive adjacent-topic grouping; result discarded | `semantic.rs:213-226`, `pipeline.rs:159,191` |
| Block synopses / priority ranker | Partial — synopsis helper exists; priority ranker absent | `semantic.rs:228-253`, `composer.rs:203` |
| Deterministic story composer | **Approximated** — beam search present; temporal penalty, quality gate, and dynamic weights diverge materially | `composer.rs:22-108,110-281` vs parent `deterministic_story_composer.py:543-611` |
| Story verify/repair/validate/coverage/blueprints | **Implemented as metadata, inert** — simplified logic, not persisted or surfaced | `story.rs:46-319`, `blueprint.rs:26-68`, `pipeline.rs:191` |
| V10.1 strategies/objectives/narrative/portfolio/evaluation | **Stub + inert** — strategies clone candidates; objectives re-derived from scores; portfolio discarded; evaluations not persisted | `v101.rs:15-176`, `pipeline.rs:175-191` |
| Ranking stage chain (6 signals + blend + tie-break + MMR) | **Implemented** — close port; MMR unreachable in production because candidates are capped at 20 before ranking | `ranking.rs:56-248`, `candidates.rs:182-184` |
| Ranking explanation / stage scores / rank in result | **Missing in DTO** | `clipping_dto.rs:46-58`, `ranking.rs:12-53` |
| Dedup of final clips | Partial/artifact-only — novelty penalises but never eliminates; V10.1 uses hard-coded Jaccard instead of event-ID Jaccard | `ranking_stage.rs:276-317`, `v101.rs:46-62` |
| Preview | **Divergent** — real playable MP4 cards; parent produced a JSON manifest | `clipping_dto.rs:121-143`, `preview_service.py:6-8` |
| Export/render | **Divergent** — all ≤20 candidates rendered; parent rendered only `clips[0]` | `render.rs:111-132`, `production_pipeline.py:847-852` |
| Job status/progress | **Partial** — live Tauri events + in-memory queue; no persisted job record, no retry; jobs removed at terminal state | `clipping.rs:66-82,189-220` vs parent `models/job.py:11-45` |
| Cancellation | Partial — checked at stage boundaries and between clips, never mid-ffmpeg | `pipeline.rs:92-99,125,154,164`, `render.rs:122-129` |
| Persistence | **Implemented, different model** — atomic typed JSON per source clip id; parent used per-job artifact trees | `store.rs:24-185` |
| Analytics / learning / snapshots / evaluation files | **Missing / Deferred** | `pipeline.rs:175-200`, `types.rs:169-188` |
| Stale-result detection | **Deferred** — fingerprint stored but never compared | `clipping_worker.rs:113-114`, `pipeline.rs:181` |
| Timeline import / undo / revision guard | **Implemented** (native, parent has no equivalent) | `clipping_import.rs:17-146` |

### 3.2 The divergences that matter most

1. **Semantic intelligence is fake (by design).** No LLM summary, no Pass-1 annotation, no embedding clusters. `emotion` is chosen by substrings like `?`, `!`, `problem`, `never`; `standalone_score` by pronoun presence (`semantic.rs:108-208`). All downstream story/blueprint/V10.1 gates run on these synthetic values. Result: the mechanical selection is high-fidelity, but "AI clip selection" is not reproduced.
2. **Artifact branches are computed then thrown away.** `pipeline.rs:191` literally does `let _ = (blocks, portfolio, blueprints.len())`. Story and V10.1 evaluations are not persisted (`types.rs:169-188`) and `ClipCandidate.story_name` is initialized to `None` and never assigned (`candidates.rs:176`), so the story label shown on a result card is always empty.
3. **Composer temporal penalty is inverted.** Rust returns 0.4 for gaps <30 s and 0.0 for ≥300 s and *subtracts* it (`composer.rs:33-45,99-100`); parent returns 0.0 for <30 s, 0.4 for ≥300 s and *multiplies* by `1-penalty` (`deterministic_story_composer.py:543-584,447`). This changes which segments the beam prefers, especially for sparse long-form content.
4. **MMR diversity never runs in production.** Candidates are truncated to 20 before ranking (`candidates.rs:182-184`) and `global_optimization` early-returns when `len <= top_k` (`ranking.rs:185-191`). It is exercised only by an integration test that passes 25 candidates with `top_k=20`.
5. **Upstream bug faithfully reproduced:** `story.rs:138-143` computes `1.0 - topics.len()/topics.len().max(1)`, always 0 when topics exist — identical to parent `story_validator.py:56-57` — so the 0.25 coherence weight can never contribute.
6. **`audio_duration_s` comes from the timeline display length** (`clipping.rs:119`, `clipping_worker.rs:117`) while ASR transcribes the entire source WAV (`clipping_worker.rs:42-75`). A trimmed/sub-clipped source can yield candidates outside the visible portion, and a zero-length display range fails preflight despite valid media.
7. **No runtime configuration.** Parent loads YAML/env (`settings.py:71-153`); Rust hard-codes every threshold at compile time (`config.rs:1-118`). Reproducible, but not tunable by users.
8. **Non-Windows compile break:** `clipping_worker.rs:46` unconditionally imports `std::os::windows::process::CommandExt` (verified by source read). `render.rs:71-84` correctly uses `#[cfg(windows)]`.
9. **Progress can move backwards:** caption events emit 20–40% (`clipping_worker.rs:75-83`) then `pipeline::run` emits `Transcribing` again at 20% and `Chunking` at 10% (`pipeline.rs:73-89`). The UI can show the bar jumping back.
10. **Up-front render cost:** all ≤20 MP4s are rendered before the user selects any (`render.rs:111-132`), acknowledged as an intentional product change in `IMPLEMENTATION_REPORT.md:31`.

### 3.3 Is the clipping "accurate"?

Precisely: **the mechanical cut-selection is high fidelity; the semantic selection is not.**

- Faithful: punctuation splitting, time interpolation, hook/body/ending detection, small-segment merge, text features, hook×body×ending triple generation, gap/duration gates, six ranking signals and their constants, MMR formula, and the three-range ffmpeg concat recipe.
- Not faithful: LLM-based summarisation/annotation, embedding clustering, real story-composer scoring/quality, V10.1 objectives, event-ID dedup, DAG orchestration, persisted job lifecycle, analytics/learning.
- Also note: cut times come from even interpolation across caption sentence spans, not from word timings, even though word timings travel with the sentences. This is deliberate (`HANDOFF.md:18`, `IMPLEMENTATION_REPORT.md:28`) but means the "crisp" cuts are algorithmically placed, not word-accurate.

---

## 4. Cross-cutting "missing" list (things that look implemented but are not effective)

| Item | Why it is ineffective |
|---|---|
| Caption `retry_with_backoff` | No production call site. |
| Caption `semantic_similarity` / `ScoringMode::Embedding` | Always returns 1.0. |
| Caption alignment validator | All word scores are 1.0; result discarded. |
| Caption `global_consistency_pass`, `detect_language_majority`, `align_plain_tokens`, `ContentCache`, `MetricsSummary`, `source_lang_override` | Defined/tested only, never called in production. |
| Clipping chunk plan and merged transcript | Computed then bound to `_`-prefixed variables. |
| Clipping topic blocks, V10.1 portfolio, blueprints | Discarded at `pipeline.rs:191`. |
| Clipping `story_name` on candidates | Never assigned. |
| Clipping MMR | Unreachable with ≤20 candidates in production. |
| Clipping `asset_fingerprint`, `StaleRevision`, `FfmpegUnavailable`, `rank_default`, `compute_confidence` | Declared/exported but unused in production. |
| Clipping `octavius_clipping_status` | UI never calls it; jobs removed on completion. |

This is the core reason a green test suite must not be read as "the pipeline is complete". Most of these are invisible to unit tests because the unit tests exercise the functions in isolation, not the production call path.
