# 01 — Architecture and data flow

## 0. The map (where everything lives)

| Layer | Caption generation | Clipping |
|---|---|---|
| Parent repository (reference only) | `power-word-detection/` — Python `caption_engine/*.py` + FastAPI `backend/` + Next.js `frontend/` | `Trimora_v2/` — Python `backend/` (DAG, ranking, services) + `frontend/` |
| Native engine (the real implementation) | `rust/engine/crates/octavius-captions/` | `rust/engine/crates/octavius-clipping/` |
| Native shell / bridge | `apps/desktop/src-tauri/src/commands/captions.rs`, `captions_dto.rs` | `apps/desktop/src-tauri/src/commands/clipping.rs`, `clipping_dto.rs`, `clipping_import.rs`, `clipping_worker.rs` |
| TypeScript bridge | `apps/editor-ui/src/features/editor/bridge/native-captions-client.ts` | `apps/editor-ui/src/features/editor/bridge/native-clipping-client.ts` |
| Editor UI | `timeline/header.tsx`, `timeline/auto-caption-modal.tsx`, `captions/model-setup-dialog.tsx`, inline progress overlay | `timeline/clip-this-video-panel.tsx`, `timeline/clip-context-menu.tsx`, `timeline-context-menu-manager.tsx` |
| Persistence | none for *results*; generated captions become timeline clips | `app-data/clipping/sets/<clip_id>/` — JSON + rendered MP4s |
| Specs / history | `docs/20_SUBSYSTEM_SPECS/CAPTION_ENGINE_OFFLINE_PORT/` | `docs/20_SUBSYSTEM_SPECS/CLIPPING_PIPELINE_NATIVE_PORT/` |

The parent Python repos are **not invoked** by the editor's generation paths. They remain on disk as reference material. One stale Python call site still exists in `menu-item/captions.tsx:335-357` (`/api/transcribe`) but its layout route is effectively unreachable today.

---

## 1. Caption engine — stage by stage

Entry point: `rust/engine/crates/octavius-captions/src/pipeline.rs:32-39`
`run_pipeline(audio_path, options, engines, cfg, progress, cancel) -> Result<PipelineResult, CaptionError>`.

The desktop shell enables `backend-whisper` and `model-download` (`apps/desktop/src-tauri/Cargo.toml:106`); the crate's default features are empty (`Cargo.toml:22-34`).

| # | Stage | Progress | Code | What it actually does |
|---|---|---|---|---|
| 1 | Decode | 5% Init | `pipeline.rs:63-67`, `audio.rs:19-46` | `hound` reads the WAV. Strict contract: mono, 16-bit int, 16 kHz; samples normalized to `f32`. Bad headers fail closed. |
| 2 | Quality measurement | 10% | `pipeline.rs:69-72`, `quality.rs:21-126` | rustfft-based SNR/onset approximation → speech rate. Adaptive thresholds (`quality.rs:110-126`). Errors silently become `{snr 20, rate 2.5}` fallback (`quality.rs:13,104-107`). |
| 3 | Chunking | 15% | `pipeline.rs:74-76`, `audio.rs:71-89` | In-memory overlapping chunks: 30 s / 2 s normally, 15 s / 3 s when `snr_db < 10` (literal at `pipeline.rs:72`; config fields exist but are unused). |
| 4 | Per-chunk loop | 15→65% | `pipeline.rs:78-149` | 50 ms fade; transcribe through the `Transcriber` trait; trim; language detect; filler removal; refine; hallucination guard; dual score/confidence gate; collect `Chunk`. Cancellation checked per chunk. |
| 5 | Merge | 70% | `pipeline.rs:151-152`, `merge.rs:11-45` | Sort by chunk index; remove ≤10-word suffix/prefix overlaps case-insensitively. |
| 6 | Sentence split | 70% | `pipeline.rs:154-174`, `sentences.rs:10-31` | Regex `[.!?।॥]+`, max 10 words (8 strict); segment time divided evenly among sentences. `pauses` is always empty, so `split_at_pauses` is a no-op. |
| 7 | Alignment | 80% | `pipeline.rs:176-183`, `alignment/engine.rs:11-31`, `drift.rs:5-21` | **Linear interpolation** of words inside each sentence window with `score = 1.0`. Whisper token timestamps are not used. Drift clamp enforces monotonic times. |
| 8 | Validate | 85% | `pipeline.rs:185-186`, `validate.rs:7-21` | Average score / low-score-ratio check. Result is **discarded** (warning only), and with all scores = 1.0 it can never fail. |
| 9 | Power words | 92% | `pipeline.rs:188-189`, `power/detect.rs:69-105` | Deterministic heuristic marks `is_power` (→ bold in the editor). LLM power path deliberately dropped. |
| 10 | Complete | 100% | `pipeline.rs:191-195` | `PipelineResult::success(segments, metrics, duration)`. **No `logger.end_run()` on success** — duration metric stays 0 and JSONL logging never runs for successful jobs. |

### The three pluggable engines (`src/inference/mod.rs`)

- `Transcriber` — `UnavailableTranscriber` (honest error), `SuppliedTranscriber` (test/editor-supplied text), `WhisperTranscriber` (real whisper.cpp, `whisper.rs:14-74`, loaded from a local GGUF, no network).
- `WordAligner` — `DeterministicAligner` only (even distribution).
- `TextRefiner` — `IdentityRefiner` only (trim). The LLM prompt constants are ported (`llm/prompts.rs:3-33`) and assembled (`llm/refine.rs:10-25`) but the result is discarded.

### Data that comes out

`Word { word, start, end, score, is_power }` → `Segment { text, start, end, words }` → `PipelineResult { segments, metrics, audio_duration_s }` (`types.rs:12-82`).
The Tauri adapter converts seconds→milliseconds, maps `is_power → bold`, and returns `GenerateResult` with `layers`, `audio_duration_s`, and four metrics (`captions_dto.rs:57-75`, `captions.rs:221-235`).

### Simplified flow diagram

```
16 kHz mono WAV
   → quality + chunk plan
   → [whisper.cpp local GGUF] → text per chunk
   → clean / split / merge text
   → evenly interpolated word times (score always 1.0)
   → power-word flags
   → caption layers (text, ms timings, bold words)
   → editor groups words and writes caption clips onto the subtitle track
```

---

## 2. Clipping engine — stage by stage

Entry point: `rust/engine/crates/octavius-clipping/src/pipeline.rs:102-201`
`run(input: PipelineInput, job_id, progress, cancelled) -> Result<ClippingOutcome>`.

The crate is pure computation (no ffmpeg, no network, no model) — `src/lib.rs:1-7`. Media work happens in `clipping_worker.rs`.

### 2.1 Shell-side preparation (`clipping.rs:86-199`, `clipping_worker.rs:30-194`)

1. Right-click a video clip → `octavius_clipping_start` resolves the media, computes `duration_ms` from the **timeline display range**, rejects duplicate jobs, spawns a worker thread.
2. Worker extracts one 16 kHz mono WAV via ffmpeg (`clipping_worker.rs:44-58`).
3. Worker builds `EngineBundle::installed(Profile::Lite, <app-data>/clipping/models, lang)` — **this is the broken path** — and runs the caption pipeline to get sentences (`clipping_worker.rs:60-118`).
4. Worker maps caption segments to `TimedSentence`/`TimedWord`, computes a SHA-256 fingerprint, and calls `pipeline::run` (`clipping_worker.rs:96-135`).
5. Worker renders **all** ranked candidates (≤20) into job-private staging MP4s, publishes with job-unique names, saves metadata last (`clipping_worker.rs:137-194`).

### 2.2 Analysis stages (`pipeline.rs:102-201`)

| # | Stage | % | Code | Notes |
|---|---|---|---|---|
| 1 | Preflight | 1 | `pipeline.rs:119-125` | Rejects empty sentences / non-positive duration. |
| 2 | Chunking | 10 | `pipeline.rs:127-133`, `segment.rs:27-45` | Builds a chunk plan and ranges — **both discarded** (`_plan`, `_ranges`). No actual audio chunking or worker pool. |
| 3 | Transcribing (input mapping) | 20 | `pipeline.rs:135-143` | Sentences → transcript chunks; mean word confidence; default 0.5 when no words. |
| 4 | Merging | 45 | `pipeline.rs:146-147`, `segment.rs:105-117` | Dedup text case-insensitively — **result discarded** (`_merged_text`). |
| 5 | Segmenting | 58 | `pipeline.rs:149-150`, `segment.rs:154-254` | Punctuation split, interpolated times, hook/body/ending detection, merge segments <1.2 s. High fidelity to parent. |
| 6 | Features | 70 | `pipeline.rs:152-153`, `features.rs:14-94` | Text-only intensity, density, structure, uniqueness. Matches parent's production text-only path. |
| 7 | Semantic | 74 | `pipeline.rs:156-159`, `semantic.rs:86-226` | Keyword-frequency summary, heuristic annotations, adjacent-topic blocks. LLM replaced. **Blocks discarded later.** |
| 8 | Stories | 80 | `pipeline.rs:161-163`, `composer.rs:227-281`, `story.rs:187-319` | Deterministic beam search + verify/repair/validate/coverage/blueprints. Artifact-only. |
| 9 | Candidates | 82 | `pipeline.rs:166-170`, `candidates.rs:96-185` | Hook×body×ending triples; chronology, non-overlap, ≤30 s gaps, score gate 0.35, sort, **cap 20**. |
| 10 | Ranking | 85 | `pipeline.rs:172-173`, `ranking.rs:227-248` | Hard constraints (15–90 s, ≥0.15), narrative, context, hook quality, density, retention, novelty, confidence blend, tie-break, MMR. |
| 11 | V10.1 artifacts | — | `pipeline.rs:175-176`, `v101.rs:168-176` | Strategies/dedup/objectives/narrative/portfolio/evaluation computed; **portfolio discarded**, evaluations only in memory. |
| 12 | ClipSet | 100 | `pipeline.rs:178-190`, `types.rs:169-192` | Ranked candidates + fingerprint + summary + story summaries. |
| 13 | Render | outside crate | `render.rs:27-55,111-132` | ffmpeg: three `-ss`/`-to` inputs + `concat=n=3:v=1:a=1`, `libx264 -preset fast`, `aac 128k`. Cancellation only between clips. |

### Data that comes out

`ClipCandidate` (`types.rs:99-149`) mirrors the parent's `models/clip.py` and adds `segment_ids`, `story_name`, and helpers `ranges()` / `rendered_duration_s()`.
Important semantics: `duration` is the **span from hook start to ending end, including dropped gaps**; ranking uses that span, matching the parent's production quirk. The actual rendered timeline length is `rendered_duration_s()`.

The DTO deliberately exposes only `id, title, source_in_ms, source_out_ms, duration_ms, total_score, transcript_snippet, lines[3], story_name, output_path` (`clipping_dto.rs:46-58`). Stage scores, rank, and elimination reasons are computed internally but not sent to the UI.

### Simplified flow diagram

```
video clip → ffmpeg WAV → local whisper.cpp → timed sentences
   → atomic segments (hook / body / ending)
   → text features → deterministic "semantic" + story artifacts
   → candidate triples (≤20)
   → 6-signal ranking → top ≤20
   → ffmpeg renders 3 ranges per candidate into MP4s
   → persisted set in app-data → results dialog → import selected to timeline
```

---

## 3. How results reach the timeline

### Captions (`timeline/header.tsx:241-389`)
- `generateCaptionsNative` returns layers; only `layers[*].words` are read (`header.tsx:250-257`).
- Words are regrouped by `wordsPerSentence` and styled (`header.tsx:261-325`).
- `selectTracksByGroup("subtitle")` → create caption track S1 if needed → `addClip` commands → one native batch through `dispatchEditorCommands` (`bridge/dispatch-facade.ts:251-349`, `native-content-driver.ts:194-221`).
- **There is no review/accept gate**: generation writes the timeline immediately.

### Clips (`clipping_import.rs:17-146`)
- Rejects during historical preview (`clipping_import.rs:25-27`) and stale revisions (`:53-57`).
- Loads the persisted set, matches selected IDs, verifies MP4s exist (`:28-49`).
- Inserts after the source clip, imports MP4s via `import_media_file_with_provenance`, commits one `DropIntent` batch (`:58-102`).
- Runs `validate_project_relationships` on the candidate before publishing, cancels the batch on failure (`:103-114`).
- Emits `octavius://project-changed` on success and on rolled-back revision changes (`:119-135`).
- The cuts are **baked into the MP4**; transcript lines/source ranges are metadata, not editable caption clips.

---

## 4. Events and commands (the "cable")

| Caption commands (7) | Clipping commands (6) |
|---|---|
| `octavius_captions_probe`, `_status`, `_download`, `_cancel_download`, `_import`, `_generate`, `_cancel_generate` | `octavius_clipping_start`, `_cancel`, `_status`, `_results`, `_import`, `_delete` |
| Events: `octavius://captions-model-event`, `octavius://captions-progress` | Events: `octavius://clipping-progress`, `octavius://clipping-done` |

Registered in `apps/desktop/src-tauri/src/app.rs:266-278`. DTO shapes are consistent between Rust and TypeScript (captions camelCase both sides; clipping snake_case both sides). One issue: `octavius_clipping_status` is defined/registered but never called by the UI, and completed jobs are removed from the queue (`clipping.rs:189-220`), so status cannot support resume.

---

## 5. What is genuinely offline

| Component | Offline? | Evidence |
|---|---|---|
| Caption pure logic (chunking, quality, text, scoring, alignment, power words) | Yes — in-memory | `quality.rs`, `merge.rs`, `sentences.rs`, `alignment/engine.rs`, `power/detect.rs` |
| Whisper.cpp inference | Yes — local GGUF only | `whisper.rs:21-73`; `manager.rs:166-196` verifies SHA-256 locally |
| LLM refinement | N/A — no LLM is invoked | `inference/mod.rs:72-79` (`IdentityRefiner`) |
| GGUF download | **No — explicit network** | `models/download.rs:30-95`, feature-gated `model-download`, user-triggered command only |
| Clipping analysis/ranking | Yes — pure computation | `lib.rs:1-7`, `Cargo.toml:8-17` (no HTTP dep) |
| Clipping media + render | Needs local ffmpeg | `clipping.rs:93-95`, `render.rs:27-55` |
| Parent Python repos | Network-dependent (Groq, sentence-transformers downloads, FastAPI) | `power-word-detection/caption_engine/transcriber.py:1-17`, `llm_judge.py:42-55`, `dual_scorer.py:14-18`; `Trimora_v2/backend/services/llm_provider.py:13-25` |

**Documentation inconsistency:** `octavius-captions/README.md:5` says "no ffmpeg", but the Tauri adapter spawns ffmpeg for media→WAV (`captions.rs:183-200`). The spec only forbids ffmpeg in the core crate, so the architecture is fine — the README wording is wrong.
