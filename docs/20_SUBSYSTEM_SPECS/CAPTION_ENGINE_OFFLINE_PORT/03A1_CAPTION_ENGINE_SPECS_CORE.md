# 03A1 — File-by-File Spec: Pipeline Core, Audio, Inference Engines

Source folder: `power-word-detection/caption_engine/`
Target crate: `rust/engine/crates/octavius-captions/`

Each entry lists: **role**, **exact behavior to preserve**, **dependencies**, **edge cases**, **Rust target**, **tests**.

> **Scope delta (D-11/D-12):** the source takes a **video** and emits **SRT/VTT**. The target takes **timeline audio (PCM WAV)** and emits **segments only**. Steps involving video extraction and subtitle rendering are marked `DROPPED` below. ffmpeg is not a crate dependency.

---

## `caption_engine/main.py` — pipeline orchestrator

**Role:** the 16-step pipeline. This is the most important file in the system.

**Exact behavior to preserve:**

1. `PipelineLogger(basename(video_path))`, `start_run()`.
2. ~~`audio_path = video_path stem + "_temp.wav"`; `extract_audio(...)`~~ → **DROPPED (D-12)**: caller supplies the timeline audio path directly.
3. Progress 5% `"Initializing via Audio Analyzer"` (kept for UI parity).
4. `measure_audio_quality(audio_path)` → `metrics`; `adaptive_thresholds(metrics["snr_db"], metrics["speech_rate"])`.
5. Progress 10% `"Estimating Audio Quality"`.
6. `is_strict = metrics["snr_db"] < 10.0`.
7. `overlap_chunk(audio_path, mode="strict" if is_strict else "normal")` → `chunks`.
8. Progress 15% `"Chunking Audio"`.
9. For each chunk `i`: progress `15 + int(i / total_chunks * 50)` with `"Processing Chunk i+1/total"`.
10. `apply_fade(chunk.audio_path)`.
11. `raw_text = transcribe_chunk_with_retry(chunk.audio_path)`; if blank → append chunk and `continue` (no logging — B-13).
12. `detected_lang = detect_language(raw_text.split())`.
13. Override: `"hinglish"`→hinglish, `"hi"`→hindi, `"en"`→english. `"bn"` is **not** overridden.
14. `clean_text = remove_fillers(raw_text)`.
15. `llm_mode = "critical" if is_strict else "normal"`; `refined_text = refine_transcript(clean_text, detected_lang, mode, target_lang=user_target_lang)`.
16. If `user_target_lang == "hinglish"` → skip hallucination guard; else if `check_hallucination(clean_text, refined_text)` is false → `refined_text = clean_text`.
17. If hinglish → `score = 1.0`, `final_text = refined_text` (no dual scoring).
18. Else: `lm_score = lightweight_lm_check(refined_text, detected_lang)`; `confidence_threshold = determine_confidence_threshold(refined_text, adaptive)`; if `lm_score > 0.9` → `score = lm_score`, else `score = compute_dual_score(clean_text, refined_text)`.
19. Gate: `score >= threshold` → refined; `>= MIN_SCORE_FALLBACK (0.60)` → clean (warning log); else `""` (discard).
20. `pipeline_logger.log_chunk(index, lang, raw=clean_text, refined, final, score)`.
21. `merge_chunks(processed_chunks)` → `(merged_text, merged_segments)`.
22. Progress 70% `"Merging Timelines"`.
23. For each merged segment: `split_sentences_v2(seg["text"], strict=is_strict)`; distribute segment duration evenly among sentences; round start/end to **3 decimals**; build `prompt_segments_with_time`.
24. Progress 80% `"Splitting Sentences"`.
25. Alignment model: `MODEL_ALIGN_HI` if `user_target_lang in ["hi","bn"]` else `MODEL_ALIGN_EN`. Note: Hinglish uses the **English** model.
26. `aligned_segments = align_text(prompt_segments_with_time, audio_path, align_model)`; any exception is fatal.
27. Per segment with `words`: `clamp_alignment_drift(words)`.
28. Progress 85% `"Word-Level Alignment"`.
29. `validate_alignment(clamped, adaptive)` → bool; failure is a **warning only**, never fatal.
30. Progress 90% `"Validating Alignments"`.
31. `enhanced_segments = detect_power_words(clamped_segments, intensity=intensity)`.
32. Progress 92% `"Analyzing Power Words"`.
33. ~~`generate_srt` / `generate_vtt`~~ → **DROPPED (D-11)**; renderer is not ported.
34. ~~Progress 95% `"Generating Formats"`~~ → **DROPPED** (no format step). Progress sequence for the target ends: 92% (power) → 100% (completed).
35. No temp audio files are created in the target (in-memory chunks) → **no cleanup step**.
36. Progress 100% `"Completed"`; `end_run()`; return `{status, segments, metrics}`.
37. On any exception: progress `("Failed", -1, str(e))`, `end_run(error=...)`, return `{status:"error", message:...}`.

**Global consistency pass is deliberately NOT called** (comment: passing whole text through LLM destroys chunk-level temporal boundaries). Preserve that omission.

**Rust target:** `src/pipeline.rs` (≤320 lines; split progress/cleanup helpers into `pipeline_support.rs` if needed).
**Tests:** `e2e_pipeline_stubbed_engines`, `pipeline_progress_sequence`, `pipeline_empty_chunk_skips_log`, `pipeline_hinglish_bypass`, `pipeline_fatal_alignment_error`, `pipeline_cleanup_temp_files`, `pipeline_error_result_shape`.

---

## `caption_engine/audio.py` — media extraction and chunking

**Role:** overlapping chunk creation and fade. **Video extraction is dropped (D-12).**

**Exact behavior to preserve (chunking math is unchanged):**

- `Chunk` fields: `index`, `samples` (in-memory PCM slice), `start_time`, `end_time`, `raw_text`, `final_text`, `language`. `audio_path` disappears in the target; other source-only fields (`llm_text`, `tokens`, `alignment`) are not carried.
- ~~`extract_audio(video, output)`~~ → **DROPPED**: no video input, no ffmpeg. Caller supplies 16 kHz mono PCM WAV.
- `overlap_chunk(audio, mode)`:
  - normal: size 30 s, overlap 2 s; strict: size 15 s, overlap 3 s (config constants).
  - loop `while start < duration`; `end = min(start+size, duration)`.
  - slice **samples** `[start*sr .. end*sr]` instead of milliseconds (same boundaries).
  - chunk path/temp `.mp3` export → **DROPPED**; produce an in-memory `Chunk` with sample slice.
  - break when `end == duration`; else `start += size - overlap`; `index += 1`.
- `apply_fade(chunk, fade_ms=50)`: apply linear fade-in/fade-out to the sample buffer in place. Source swallowed all exceptions; target should return a typed error instead (repo §5 fail-closed) — record as an intentional deviation.

**Edge cases:** zero-duration audio → no chunks; last chunk shorter than size; overlap producing an empty final slice; unsupported input format → caller converts to PCM WAV.

**Rust target:** `src/audio.rs` — `decode_wav`, `overlap_chunk`, `apply_fade`, `Chunk`. WAV decode via `hound` (or `symphonia` behind a feature for other formats). No subprocess, no temp files; cancellation checked between chunks.

**Tests:** `chunk_boundaries_normal`, `chunk_boundaries_strict`, `chunk_last_short`, `chunk_zero_duration`, `chunk_sample_counts`, `fade_linear_envelope`, `decode_wav_16k_mono`, `decode_rejects_bad_header`, `cancel_between_chunks`.

---

## `caption_engine/quality_estimator.py` — audio metrics

**Role:** estimates SNR and speech rate; derives adaptive thresholds.

**Exact behavior to preserve:**

- `librosa.load(audio_path, sr=16000)`.
- `volume_rms = mean(librosa.feature.rms(y))` (float).
- SNR: `S = abs(librosa.stft(y))`; `y_harmonic, y_percussive = librosa.decompose.hpss(S)`; `signal = mean(y_harmonic**2)`; `noise = mean(y_percussive**2) + 1e-10`; `snr_db = 10*log10(signal/noise)`.
- Speech rate: `onsets = librosa.onset.onset_detect(y, sr, units='time')`; `rate = len(onsets)/duration` (0 if duration 0).
- Round: `snr_db` 2 decimals, `speech_rate` 2, `volume_rms` 4.
- **Fallback on any exception:** `{'snr_db':20.0, 'speech_rate':2.5, 'volume_rms':0.05}`.
- `adaptive_thresholds(snr, rate)`:
  - base `{dual_score:0.80, align_avg:0.65, confidence:0.50}`.
  - if `snr < 10`: `dual_score -= 0.05`, `align_avg -= 0.05`.
  - if `rate > 3.5`: `align_avg -= 0.03`.
  - clamp `dual_score >= 0.60`, `align_avg >= 0.50`, round 2.
  - returns dict; note B-02: key is `confidence`, never read as `confidence_delta`.

**Rust target:** `src/quality.rs` using `rustfft` for STFT, harmonic/percussive decomposition approximation, onset envelope; pure functions so thresholds are unit-testable without audio.
**Tests:** `adaptive_noisy`, `adaptive_fast_speech`, `adaptive_clamps`, `adaptive_rounding`, `quality_fallback_on_decode_error`, `quality_empty_audio`.

---

## `caption_engine/transcriber.py` — cloud transcription

**Role:** one Groq Whisper call per chunk.

**Exact behavior to preserve:** key from `GROQ_API_KEY` (default `"dummy"`); `file=(path, bytes)`; `model="whisper-large-v3"`; `response_format="text"`; `.strip()`; decorated with `with_retry(max_retries=2)`.

**Rust target:** `src/transcription.rs` — wraps a `whisper-rs` context. Input: in-memory 16 kHz PCM chunk (or a WAV buffer fed to whisper.cpp); output: `String`. No chunk files on disk. Must mirror retry semantics (2 attempts, exponential 1s/2s delays) for transient engine failures. Model path supplied by `ModelManager`.

**Tests:** `transcribe_strips_whitespace`, `transcribe_retry_then_success`, `transcribe_retry_exhausted`, `transcribe_missing_model_error`.

---

## `caption_engine/aligner.py` — forced alignment

**Role:** word-level timestamps.

**Exact behavior to preserve:**

- `DEVICE = "cuda" if torch.cuda.is_available() else "cpu"`.
- `align_text(tokens, audio_path, model_id)` with retry 2.
- `duration = librosa.get_duration(filename=audio_path)` → in target: `sample_count / sample_rate` from the decoded PCM buffer (same value, no file I/O).
- If `tokens[0]` is dict → use `t["text"]`, `t["start"]`, `t["end"]` rounded to 3 decimals (precomputed bounds).
- Else → distribute `duration/n` evenly, last end clamped to duration, round 3.
- `audio = whisperx.load_audio(audio_path)`.
- `result = whisperx.align(prompt_segments, model, metadata, audio, DEVICE)` → `result["segments"]`.
- Empty tokens → `[]`.
- Exceptions logged and re-raised (fatal in orchestrator).

**Rust target:** `src/alignment/engine.rs` — whisper.cpp `FullParams` with word timestamps; map upstream segments to `Vec<TimedText>`; produce `Vec<Segment>` with `Vec<Word>`. Device selection becomes config (CUDA/Vulkan/Metal/CPU) with explicit fallback logging.

**Tests:** `align_dict_tokens_preserve_bounds`, `align_plain_tokens_even_distribution`, `align_empty_tokens`, `align_word_scores_present`, `align_engine_error_propagates`.

---

## `caption_engine/alignment_models.py` — model loading/cache/fallback

**Role:** load and cache wav2vec2 alignment models.

**Exact behavior to preserve:**

- `_MODEL_CACHE: dict[model_id] -> (model, metadata)`.
- `whisperx.load_align_model(language_code="en" if "960H" in model_id else "hi", device, model_name=None if "960H" else model_id)`.
- On failure for a non-960H model → log warning, fall back to English 960H model; if that also fails → raise.
- 960H failure → raise directly.

**Rust target:** `src/models/registry.rs` + `ModelManager`. Replace model IDs with GGUF paths. Keep the cache (one loaded engine per profile) and the **explicit fallback only to the English model**; document that whisper.cpp uses one model family so the Hindi-model fallback becomes a profile fallback.

**Tests:** `model_cache_reuse`, `model_fallback_to_english`, `model_fallback_failure_raises`, `model_960h_failure_raises`.

---

## Cross-cutting requirements for this group

- All progress emissions go through a single `ProgressReporter` trait, not ad-hoc calls.
- All subprocess calls (ffmpeg) are cancelable and bounded (no unbounded stderr reads).
- All floats in output are rounded deterministically at the boundary, never in canonical identity (repo §6).
- Module files stay ≤320 lines; split helper modules by responsibility, not arbitrarily.
