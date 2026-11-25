# 03A3 — File-by-File Spec: Config, Power Words, Rendering

---

## `caption_engine/config.py` — all tuning constants and word lists

**Role:** single source of truth for thresholds, chunking, retries, models, and power-word dictionaries.

**Exact behavior to preserve:** every constant is catalogued with its exact value in `02_DATASETS/pipeline-config.json` (schema `01_SCHEMA/pipeline-config.schema.json`). Highlights that MUST NOT drift:

| Group | Key values |
|---|---|
| Backend | `SERVER_HOST 127.0.0.1`, `PORT 8000`, `DATA_DIR data`, `MAX_UPLOAD_SIZE_MB 500` (all dropped with server; keep only in legacy record) |
| Profiles | `PROFILE balanced` |
| Thresholds | `DUAL_SCORE_THRESHOLD 0.80`, `ALIGN_AVG_THRESHOLD 0.65`, `CONFIDENCE_REPROCESS 0.50`, `CONFIDENCE_DIM 0.60`, `CONFIDENCE_MICRO_REALIGN 0.40` |
| Adaptive | `NOISY_SNR_THRESHOLD 10`, `NOISY_DUAL_DELTA -0.05`, `NOISY_ALIGN_DELTA -0.05`, `FAST_SPEECH_THRESHOLD 3.5`, `FAST_SPEECH_ALIGN_DELTA -0.03` |
| Scoring | `SEMANTIC_WEIGHT 0.60`, `KEYWORD_WEIGHT 0.40`, `ALIGN_LOW_RATIO_MAX 0.30`, `ALIGN_WORD_THRESHOLD 0.50` |
| Chunking | `CHUNK_SIZE_NORMAL 30`, `CHUNK_OVERLAP_NORMAL 2`, `CHUNK_SIZE_STRICT 15`, `CHUNK_OVERLAP_STRICT 3` |
| Sentences | `SENTENCE_MAX_WORDS 10`, `SENTENCE_MAX_WORDS_STRICT 8`, `PROSODY_PAUSE_THRESHOLD 0.4` |
| Retry | `RETRY_GROQ 2`, `RETRY_LLM 1`, `RETRY_ALIGN 2` |
| Alignment | `OVERLAP_TOLERANCE 0.10`, `DRIFT_MIN_GAP 0.02`, `MICRO_REALIGN_WINDOW 1.0` |
| Embedding | `EMBED_BATCH_SIZE 16` (unused in offline keyword mode) |
| LM check | `LM_CHECK_MIN_SCORE 0.50` (declared but not used by code) |
| Models | `MODEL_ALIGN_EN 'WAV2VEC2_ASR_BASE_960H'`, `MODEL_ALIGN_HI 'theainerd/Wav2Vec2-large-xlsr-hindi'` |
| Fallback | `MIN_SCORE_FALLBACK 0.60` |
| Confidence | `CONFIDENCE_HINDI 0.70`, `CONFIDENCE_ENGLISH 0.78`, `CONFIDENCE_HINGLISH 0.72` |
| Hallucination | `MAX_WORD_DIFF_RATIO 0.40` |
| Logging | `LOG_STRUCTURED True`, `LOG_DIR data/logs` |
| Power words | `POWER_WORD_MODEL llama-3.3-70b-versatile`, `POWER_WORD_TEMPERATURE 0.1`, `POWER_WORD_MAX_TOKENS 800` (unused — B-11), `POWER_WORD_BATCH_SIZE 50` (unused) |
| Intensity | `light{max_per_segment:1,prompt_strength:subtle}`, `medium{2,moderate}`, `aggressive{3,strong}`; `DEFAULT_INTENSITY medium`; `SHORT_SEGMENT_THRESHOLD 4` |
| Priority weights | number 100, contrast 95, problem 90, adjective 85, cta_verb 80, business_noun 75, urgency 70, other 1 |
| Word lists | 6 categories × EN/HI/Hinglish (`POWER_WORDS_EN/HI/HINGLISH`), exactly as in source |

**Rust target:**
- `src/config.rs` — typed `PipelineConfig` with `serde` and defaults, versioned (`schema_version`).
- `assets/power_words.json` — embedded word lists and priority weights (schema `01_SCHEMA/power-word-rules.schema.json`), loaded via `include_str!`. This makes word-list updates a data change, not a code change (repo §"easy for updation").
- Never scatter magic numbers; all thresholds come from the typed config.

**Tests:** `config_defaults_match_source`, `config_roundtrip`, `config_version_present`, `word_lists_counts`, `priority_weights_order`.

---

## `caption_engine/power_detector.py` — power-word detection

**Role:** mark words that deserve bold highlighting. This is the feature the whole project is named after.

**Source behavior (LLM path — to be REPLACED, D-06):**
- `_get_client()`: Groq client only if `GROQ_API_KEY` set and not placeholder.
- `_call_llm(client, prompt, max_retries=3)`: model from config, temperature 0.1, **hardcoded max_tokens 200** (B-11); strips markdown fences; regex `\[[\d\s,]+\]`; `json.loads`; keeps numeric entries; on 429/rate-limit sleeps 5/10/15 s; other errors return None.
- `_SIMPLE_PROMPT` / `_CONTEXT_PROMPT`: exact prompts in source; ask for exactly `max_count` indices; enumerate power categories and NEVER-pick fillers.
- Per segment: builds `word_list = "word(0), word(1), ..."`, context from previous/next segment text, one LLM call, then `time.sleep(1.5)`.
- Applies valid indices truncated to `effective_max`.

**Source behavior (deterministic path — to be PORTED):**
- `_FILLERS`: exact set of ~80 English + Roman-Hindi function words (catalogued in `power-word-rules.json`).
- `_heuristic_pick(words, max_count)`: skip blank/filler words (lowercase, strip `,.!?;:`), collect `(index, len(word))`, sort by length **descending** (Python stable sort keeps index order on ties), return first `max_count` indices. If no candidates → pick longest word by `len(word.strip())`; if no words → `[0]`.
- `_final_guarantee(segments, intensity)`: divisor `light=3, medium=2, aggressive=1` (unknown → 3); for each segment without any `is_power`: `effective_max = max(1, len//divisor)` if `len >= SHORT_SEGMENT_THRESHOLD 4` else 1; apply `_heuristic_pick`; set flags.
- `detect_power_words(segments, intensity)`:
  - validate intensity, default `medium`;
  - initialize every word `is_power = false`;
  - build `seg_texts` from segment `text` or joined words;
  - per segment compute `effective_max` with the divisor rule;
  - LLM result applied if valid, otherwise heuristic; final guarantee always applied;
  - returns segments with flags; logs counts.

**Rust target:** `src/power/detect.rs` + `src/power/heuristic.rs` + `assets/power_words.json`.
- No LLM calls, no sleeps.
- Must produce **byte-identical `is_power` flags** to the no-API path of the source for the golden fixtures.
- Priority weights from config are used for ranking when multiple categories match; number detection uses regex for digits/percent/currency years.
- Deterministic tie-break: lower word index wins (mirrors Python stable sort).

**Tests (port all 20 source tests relevant here, see `test-cases.json`):** `heuristic_picks_non_filler`, `heuristic_picks_longest`, `heuristic_multiple`, `heuristic_all_filler`, `heuristic_empty`, `fillers_english`, `fillers_hindi`, `power_words_not_in_fillers`, `intensity_light/medium/aggressive`, `final_guarantee_adds`, `final_guarantee_skips_existing`, `final_guarantee_empty`, `detect_no_llm_every_line_gets_power`, `detect_is_power_flag_present`, `detect_empty_segment`, `detect_invalid_intensity`, `detect_medium_max_2`.

---

## `caption_engine/renderer.py` — SRT / VTT output — **DROPPED (D-11)**

**Role in source:** produce subtitle files with `<b>` around power words.

**Decision:** **not ported.** The editor places caption layers on the timeline and its existing export system produces any final deliverable. Do not implement a renderer, do not generate SRT/VTT strings, and do not add srt/vtt fields to `PipelineResult`.

**Behavior recorded for reference only** (do not implement; useful if a future text-export feature is requested):
- `format_timestamp(seconds, use_comma=True)`: `timedelta(seconds=seconds)`, hours/minutes/seconds via `divmod`, milliseconds `int(microseconds/1000)`, separator `,` for SRT / `.` for VTT, zero-padding `{:02d}` / `{:03d}`.
  - Note: negative seconds produce Python-specific `timedelta` normalization; Rust must clamp at 0 deterministically and document it.
- `_wrap_power_word(word, is_power)` → `<b>word</b>` if true else `word`.
- `generate_srt(segments, word_level=True)`:
  - word-level: for each word with `start`/`end`, emit index (starting 1), `"start --> end"`, wrapped word, blank line;
  - segment-level fallback: emit segment text;
  - indices increment across all words/segments.
- `generate_vtt(segments, word_level=True)`: `"WEBVTT"` header + blank line, then same cues with `.` separator and **no numeric indices**.

**Rust target:** none. **Tests:** none — do not create renderer tests.

The editor adapter consumes `PipelineResult.segments` and maps each `Word` to caption-layer properties (`word`, `start`, `end`, `is_power`). That mapping is an adapter concern documented in `05_TARGET_ARCHITECTURE.md`, not a crate renderer.

---

## Cross-cutting: data ownership

- `Segment` / `Word` are owned by `src/types.rs`. Only the editor adapter serializes them into caption-layer data (repo §4: one owner per persistent property).
- `is_power` is produced **only** by `src/power/detect.rs`; no other module may set it.
- Timestamps are produced by alignment, adjusted by drift clamp, and never modified afterward.
