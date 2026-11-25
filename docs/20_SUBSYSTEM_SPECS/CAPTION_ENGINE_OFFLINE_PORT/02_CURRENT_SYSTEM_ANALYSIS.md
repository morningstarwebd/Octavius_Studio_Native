# 02 — Current System Analysis (as read from source)

All statements in this file are derived by reading the source files listed in `00_MASTER_INDEX.md`. No runtime execution was performed.

## 1. End-to-end flow

```
Video upload (HTTP multipart)
  → data/uploads/<jobid>_<filename>
  → background Python thread
  → caption_engine.main.run_pipeline(video_path, target_lang, progress_cb, intensity)
      [1]  ffmpeg extract → <stem>_temp.wav
      [2]  librosa quality: SNR + speech rate → adaptive thresholds
      [3]  pydub overlapping chunks (30s/2s normal, 15s/3s strict when SNR<10)
      [4]  per chunk: fade → Groq Whisper → lang detect → filler removal
                    → Groq Llama refine → hallucination guard
                    → LM spellcheck + dual score → confidence gate
      [5]  order-safe merge with 10-word overlap dedup
      [6]  sentence split with time distribution
      [7]  WhisperX wav2vec2 forced alignment → per-word timestamps
      [8]  drift clamp (0.02s min gap)
      [9]  alignment validation (avg score, low-score ratio)
      [10] power words: Groq Llama per segment (1.5s sleep) → heuristic → guarantee
      [11] SRT + VTT render (<b> around power words)
      [12] temp-file cleanup
  → DB status/progress update + WebSocket broadcast
  → GET job / segments / export (ffmpeg subtitle burn-in)
```

## 2. Dependency classification

| Dependency | File(s) | Local? | Rust replacement |
|---|---|---|---|
| Groq Whisper API | `transcriber.py` | ❌ cloud | `whisper-rs` + GGUF large-v3 |
| Groq Llama 3.3 70B | `llm_judge.py`, `power_detector.py` | ❌ cloud | `llama-cpp-rs` (refinement only); deterministic rules (power words) |
| WhisperX / wav2vec2 | `aligner.py`, `alignment_models.py` | ✅ local Python/PyTorch | whisper.cpp word timestamps |
| sentence-transformers MiniLM | `dual_scorer.py` | ✅ local Python/PyTorch | keyword Jaccard (existing fallback) or optional local embedding |
| librosa / numpy | `quality_estimator.py`, `aligner.py` | ✅ local Python | `rustfft` + `ndarray` |
| pydub | `audio.py` | ✅ local Python | ffmpeg subprocess + sample math |
| pyspellchecker | `lm_check.py` | ✅ local Python | bundled dictionary + edit distance (open O-04) |
| FastAPI/uvicorn/aiosqlite/aiofiles/websockets | `backend/**` | local | dropped (D-02) |
| ffmpeg | `audio.py`, `api/jobs.py` | local binary | **dropped from core crate** (D-12); editor handles any format conversion before the call |

## 3. Behavioral observations that must be preserved or explicitly overridden

These are **not style complaints**; they are observable behavior of the shipped system. Each has an entry in `logic-inventory.json`.

### B-01 — Confidence thresholds are effectively one value
`confidence.py` compares `detect_language()` output to `'hi'`, `'bn'`, `'en'`, but `lang_detector.detect_language()` returns `'hindi'`, `'bengali'`, `'english'`, `'hinglish'`. Therefore every language falls into the `else` branch and receives `CONFIDENCE_HINGLISH = 0.72` instead of 0.78 (English) or 0.70 (Hindi/Bengali).
**Action:** preserve by default for parity; provide `fix_confidence_language_bug` flag (open O-03).

### B-02 — Adaptive threshold key mismatch
`quality_estimator.adaptive_thresholds()` returns keys `dual_score`, `align_avg`, `confidence`. `confidence.determine_confidence_threshold()` reads `adaptive_thresholds.get('confidence_delta', 0.0)`, which never exists ⇒ always 0.0.
**Action:** preserve the no-op, but model it explicitly as an absent delta in the Rust config.

### B-03 — `repeat_ngram_check` is dead code
`hallucination_guard.py` implements it; `alignment_validator.check_hallucination()` calls only `word_count_diff_check()`.
**Action:** port both functions (contract tests) but call only the word-count check in the pipeline.

### B-04 — `ContentCache` is never used
`cache.py` defines `global_cache`; `main.py` never imports it. Its hash uses only `len(audio_data)` + model config.
**Action:** deferred/optional (open O-02).

### B-05 — `words_per_line` is accepted but ignored
`api/jobs.py` validates `words_per_line` 1–8, stores it in `video_meta_json`, returns it in responses — but `run_pipeline` never receives it; rendering is always word-level.
**Action:** drop the parameter; record in the migration notes so users are not surprised.

### B-06 — `split_at_pauses` is a stub
`sentence_splitter.split_at_pauses()` returns its input unchanged.
**Action:** port as an explicit no-op with a documented extension point; do not invent prosody splitting.

### B-07 — `lm_check` spellcheck only applies to English
For `lang_hint == 'english'` it uses `spell.correction(w) == w`; otherwise it returns an alphanumeric ratio, with pure-digit text scored 0.2.
**Action:** preserve branch semantics; Rust implementation choice open (O-04).

### B-08 — `dual_scorer` silently degrades
If `sentence_transformers` fails to import, `embed_model = None`; `semantic_similarity()` then returns `1.0` (assume good). The `warnings.simplefilter` call is inside a `with warnings.catch_warnings():` block but no warning-raising statement follows, so it is effectively a no-op.
**Action:** make the degradation explicit in Rust (typed `ScoringMode` enum), never silent.

### B-09 — `chunk_merger` return annotation is wrong
Declared `-> str`, actually returns `(full_text, merged_segments)`. `main.py` unpacks the tuple correctly.
**Action:** Rust signature returns a typed struct.

### B-10 — `extract_audio` mixes audio flags
Writes a `.wav` path but uses `-q:a 0` (MP3 VBR flag); chunks are exported as `.mp3`. ffmpeg tolerates this.
**Action:** normalize to explicit PCM WAV in Rust, but keep chunk boundaries/times identical.

### B-11 — Groq-specific constants not honored
`config.POWER_WORD_MAX_TOKENS = 800` exists, but `power_detector._call_llm()` hardcodes `max_tokens=200`; `POWER_WORD_BATCH_SIZE = 50` is unused.
**Action:** do not port unused constants as active behavior; keep them in config JSON for reference.

### B-12 — Rate-limit sleeps are part of the output latency, not quality
`power_detector` sleeps 1.5 s per segment and 5/10/15 s on 429s; `retry.py` sleeps 1,2,4… s.
**Action:** remove in the offline design; log the removal as a performance improvement, not a behavior change.

### B-13 — Empty transcript chunks skip all logging
In `main.py`, if `raw_text.strip()` is empty the chunk is appended and the loop continues before `pipeline_logger.log_chunk()`.
**Action:** preserve.

### B-14 — Hinglish bypasses several checks
For `user_target_lang == 'hinglish'`: hallucination guard skipped, score forced to 1.0, semantic scoring skipped; alignment uses the **English** model because output is Latin script.
**Action:** preserve exactly; this is a deliberate design decision in the source.

### B-15 — `README.md` describes `web_ui/`, repo contains `frontend/`
Documentation drift. Also README says "No Node.js required" while `start.bat` runs `npm install`.
**Action:** do not carry this drift into the new docs; the editor UI replaces both.

## 4. Data that crosses boundaries today

| Data | Producer | Consumer | Rust type |
|---|---|---|---|
| `Chunk` (index, audio_path, start/end, raw/final text, score, language) | `audio.py` / `main.py` | merge, sentence split | `Chunk` struct |
| `prompt_segments` `{text,start,end}` | `main.py` | `aligner.py` | `TimedText` struct |
| aligned segment `{text,start,end,words:[{word,start,end,score}]}` | `aligner.py` | clamp, validate, render | `Segment` / `Word` |
| enhanced segment with `is_power` | `power_detector.py` | editor caption-layer adapter (no renderer in target) | `Segment` |
| progress `{type, job_id, status, percent, details}` | `pipeline_runner.py` | WebSocket | `ProgressEvent` (no job_id) |
| job row (15 columns) | `backend/database.py` | REST | dropped |

Schemas: `01_SCHEMA/caption-result.schema.json`, `01_SCHEMA/progress-event.schema.json`.

## 5. What "conversion" actually means per file

- **Port** — reimplement the same logic in Rust with the same inputs/outputs.
- **Replace** — same role, different engine (Groq/WhisperX/PyTorch → whisper.cpp/llama.cpp).
- **Drop** — no equivalent needed in an embedded offline editor.
- **Preserve-fragment** — the file is dropped but a small piece of logic (validation, ffmpeg command) moves into an adapter.

The authoritative per-file mapping is `02_DATASETS/file-inventory.json`; the function-level mapping is `02_DATASETS/logic-inventory.json`.

## 6. Scope delta — source system vs. target (authoritative)

| Aspect | Source Python system | Target Rust crate |
|---|---|---|
| Input | Uploaded **video** file → ffmpeg extracts audio | **Audio file from editor timeline**, supplied as 16 kHz mono PCM WAV (D-11/D-12) |
| Media dependency | ffmpeg required at runtime | **No ffmpeg**; pure-Rust decode/sample handling |
| Chunk files | temp `.mp3` files on disk | in-memory sample slices, no temp files |
| Output | `srt`, `vtt`, `segments`, `metrics` | `segments`, `metrics` only (no SRT/VTT) |
| Downstream | FastAPI serves files; browser burns subtitles | editor places caption layers; **existing export system** handles output |
| Transport | REST + WebSocket | in-process typed API + progress callback |
| Job identity | UUID job id + SQLite row | none |

Everything in sections 1–5 remains a faithful description of the **source**; this table defines what is intentionally *not* carried over.
