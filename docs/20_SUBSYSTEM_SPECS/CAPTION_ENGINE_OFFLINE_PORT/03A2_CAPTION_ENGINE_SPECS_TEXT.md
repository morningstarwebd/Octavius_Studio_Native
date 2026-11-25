# 03A2 — File-by-File Spec: Text Logic, Scoring, Validation

Source folder: `power-word-detection/caption_engine/`

---

## `caption_engine/lang_detector.py`

**Role:** detect language from tokens using Unicode blocks and ratios.

**Exact behavior to preserve:**
- `is_english(token)` → `all(ord(c) < 128 for c in token)`. Note: Roman-script Hindi (Hinglish) counts as English; empty token returns `True`.
- `is_hindi(token)` → any char in Devanagari `0x0900–0x097F`.
- `is_bengali(token)` → any char in Bengali `0x0980–0x09FF`.
- `detect_language(tokens)`:
  - counts `en`, `hi`, `bn`;
  - returns `"hinglish"` iff `en>0 && hi>0 && en/len>0.1 && hi/len>0.1`;
  - else `max([('english',en),('hindi',hi),('bengali',bn)], key=count)` — on ties the first entry in the list wins (english > hindi > bengali priority).
  - empty token list → `'english'`.
- `detect_language_majority(list_of_token_lists)` → votes, `Counter.most_common(1)[0][0]`; empty → `'english'`.

**Rust target:** `src/language.rs` — pure functions, `Language` enum with `AsRef<str>` mapping to the exact strings above.
**Tests:** `lang_ascii`, `lang_devanagari`, `lang_bengali`, `lang_hinglish_ratio`, `lang_tie_priority`, `lang_empty`, `lang_majority`.

---

## `caption_engine/preprocessor.py`

**Role:** remove conversational fillers.

**Exact behavior to preserve:** 10 case-insensitive regex substitutions, in order:
`\bum\b`, `\buh\b`, `\ber\b`, `\bah\b`, `\bআঃ\b`, `\bউম্ম\b`, `\bমানে\b`, `\btum\b`, `\bha\b`.
Then `' '.join(result.split())` collapses all whitespace.

**Note:** the source comment says 10 patterns; the literal list has 9 entries. Preserve the literal list exactly (9), not the comment.

**Rust target:** `src/text/filler.rs` — precompiled `regex::RegexSet` or ordered `Regex` list; Unicode-aware `\b`.
**Tests:** `filler_english`, `filler_bengali`, `filler_hindi`, `filler_case_insensitive`, `filler_whitespace_collapse`, `filler_word_boundary`.

---

## `caption_engine/llm_judge.py`

**Role:** grammar/spelling fix + Hinglish transliteration (the only LLM-backed step that remains).

**Exact behavior to preserve:**
- `PROMPTS`:
  - `normal`: `"You are a helpful AI that strictly fixes grammar, spelling, and translation errors in a raw transcription chunk. DO NOT rewrite completely. Fix broken Hinglish."`
  - `critical`: `"You are an expert caption reviewer. Fix all grammar strictly without changing word count significantly."`
  - `consistency`: exact text in source (DO NOT rewrite/rephrase; DO NOT add/remove words; only consistent spelling of proper nouns; return text exactly as given with spelling consistency fixes).
- `HINGLISH_INSTRUCTION`: full block — Roman/Latin script only, convert all Devanagari to Romanized Hindi, examples `मैं आज क्या कर रहा हूं → main aaj kya kar raha hoon`, `यह बहुत अच्छा है → yeh bahut accha hai`, keep English words, use common Hinglish spellings, no Devanagari in output.
- `refine_transcript(text, detected_lang="en", mode="normal", target_lang=None)`:
  - `sys_prompt = PROMPTS[LLM_MODE if mode != "consistency" else mode]` with fallback to `normal`;
  - append `f" The detected language is {detected_lang}."`;
  - if `target_lang == "hinglish"` append Hinglish instruction;
  - Groq call: `model="llama-3.3-70b-versatile"`, `temperature=0.1`, system+user messages; `.strip()`; retry 1.
- `global_consistency_pass(full_transcript, target_lang)` → calls refine with `mode="consistency"`. **Not used by main.py** — port for API completeness and test it.

**Rust target:** `src/llm/prompts.rs` (exact prompt constants, as `include_str!` text files if long) + `src/llm/refine.rs` (llama.cpp call, constrained to plain text).
**Tests:** `prompt_normal_exact`, `prompt_critical_exact`, `prompt_consistency_exact`, `hinglish_instruction_exact`, `refine_appends_language`, `refine_appends_hinglish_only_for_target`, `refine_temperature_0_1`, `global_consistency_delegates`.

---

## `caption_engine/lm_check.py`

**Role:** fast pre-check scoring 0–1.

**Exact behavior to preserve:**
- module-level `spell = SpellChecker(language='en')`.
- empty/whitespace → `0.0`; no words → `0.0`.
- if `lang_hint == 'english'`: `correct = count(w where spell.correction(w) == w)`, `score = correct/len(words)`.
- else: `alnum_chars = count(c if c.isalnum() or c.isspace())`, `ratio = alnum_chars/len(text)`; if `text.replace(" ","").isdigit()` → `0.2`; else `ratio`.

**Rust target:** `src/scoring/lm_check.rs`. Decision O-04: bundled English word list + Levenshtein-1 correction approximation, or rely on LLM. Must keep the exact branch structure so parity tests pass.
**Tests:** `lm_empty`, `lm_english_all_correct`, `lm_english_misspelled`, `lm_non_english_ratio`, `lm_pure_digits`.

---

## `caption_engine/dual_scorer.py`

**Role:** combine semantic similarity (0.60) and keyword retention (0.40).

**Exact behavior to preserve:**
- Module import tries `sentence_transformers.SentenceTransformer('paraphrase-multilingual-MiniLM-L12-v2')`; on **any** exception sets `embed_model = None` and logs fallback. The `warnings.simplefilter("ignore")` is a no-op (B-08).
- `EMBED_CACHE` keyed by `md5(text.encode('utf-8')).hexdigest()`.
- `get_embedding(text)` → cached tensor or `None`.
- `semantic_similarity(raw, corrected)` → cosine, clamped `max(0.0, value)`; returns `1.0` if either embedding is `None`.
- `keyword_retention(raw, corrected)` → Jaccard on `set(text.split())`; empty either side → `0.0`.
- `compute_dual_score(raw, corrected)` → normalize both via `normalize_for_scoring`, empty → `0.0`, then `0.60*semantic + 0.40*keyword`.
- `batch_encode` exists but is unused by main.py.

**Rust target:** `src/scoring/dual.rs` with explicit `ScoringMode::{KeywordOnly, LocalEmbedding}` — no silent fallback. Keyword-only is the default offline mode; local embeddings are an optional future feature.
**Tests:** `jaccard_identical`, `jaccard_disjoint`, `jaccard_empty`, `dual_keyword_only_expected`, `dual_empty_input`, `dual_mode_is_explicit`.

---

## `caption_engine/normalizer.py`

**Role:** text normalization for scoring.

**Exact behavior to preserve:**
- `NUMERAL_MAP` 0→zero … 9→nine.
- `normalize_numerals(text)`: `re.sub(r'\b(\d)\b', map)` — only **single digits** with word boundaries; `42` unchanged.
- `normalize_text(text)`: empty → `""`; lowercase; `re.sub(r'[^\w\s]', ' ', t)`; collapse whitespace.
- `normalize_for_scoring(text)`: numerals then text normalization.

**Rust target:** `src/text/normalize.rs` (Unicode-aware `\w`; document any divergence from Python semantics for non-ASCII digits).
**Tests:** `normalize_single_digit`, `normalize_multi_digit_unchanged`, `normalize_punctuation`, `normalize_unicode_word_chars`, `normalize_empty`.

---

## `caption_engine/confidence.py`

**Role:** language-aware confidence threshold.

**Exact behavior to preserve (including B-01/B-02):**
- `lang = detect_language(text)`.
- compares to `"hi"`/`"bn"`/`"en"` — never matches detector output ⇒ always else ⇒ `base_threshold = CONFIDENCE_HINGLISH (0.72)`.
- `final = max(0.4, base + adaptive.get('confidence_delta', 0.0))` — delta absent ⇒ 0.0.
- logs threshold and language.

**Rust target:** `src/scoring/confidence.rs`. Implement with a `confidence_language_bug_compat: bool` config flag (default `true` for parity). When false, map detector outputs to the intended 0.70/0.78/0.72 values and honor `confidence_delta`.
**Tests:** `confidence_compat_all_languages_0_72`, `confidence_fixed_english_0_78`, `confidence_fixed_hindi_0_70`, `confidence_floor_0_4`.

---

## `caption_engine/chunk_merger.py`

**Role:** order-safe merge with overlap dedup.

**Exact behavior to preserve:**
- Empty input → `""` (note: returns a bare string, while non-empty returns a tuple — B-09; Rust always returns the typed struct).
- Sort chunks by `index`.
- For each chunk with non-blank `final_text`:
  - take last 10 words of accumulated full text and first 10 words of new text;
  - for `i` from `len(start_words)` down to 1: compare `' '.join(start_words[:i]).lower()` with `' '.join(end_words[-i:]).lower()`;
  - on match, strip first `i` words from new text and stop (longest match wins).
  - append segment `{text, start: chunk.start_time, end: chunk.end_time}`;
  - append text to `full_text` with a leading space if needed.
- Returns `(full_text, merged_segments)`.

**Rust target:** `src/text/merge.rs` → `MergedOutput { full_text: String, segments: Vec<TimedText> }`.
**Tests:** `merge_order_by_index`, `merge_overlap_10_words`, `merge_case_insensitive`, `merge_empty_text_skipped`, `merge_no_overlap`, `merge_empty_input`.

---

## `caption_engine/sentence_splitter.py`

**Role:** split captions into sentence-sized lines.

**Exact behavior to preserve:**
- `split_at_pauses(sentences, pauses, min_pause=0.4)` → returns input unchanged (B-06 stub).
- `split_sentences_v2(text, pauses=None, strict=False)`:
  - `max_words = 8 if strict else 10`;
  - `re.split(r'[.\!?।॥]+', text)` (punctuation includes Bengali danda U+0964/U+0965);
  - discard blank, strip whitespace;
  - if `pauses` provided call the stub;
  - for each sentence: if `len(words) <= max_words` keep it, else chunk into consecutive groups of `max_words` via `range(0, len, max_words)`.

**Rust target:** `src/text/sentences.rs`.
**Tests:** `split_punctuation`, `split_danda`, `split_max_words`, `split_strict_8`, `split_empty`, `split_pauses_stub_noop`, `split_time_distribution_rounding` (in pipeline tests).

---

## `caption_engine/drift_clamp.py`

**Role:** enforce minimum gap between word timestamps.

**Exact behavior to preserve:**
- Empty words → return as-is.
- Copy first word unchanged.
- For each subsequent word `i`: if `start < prev.end + DRIFT_MIN_GAP (0.02)` → set `start = prev.end + 0.02`; if new `start >= end` → `end = start + 0.1`.
- Returns copies; never mutates the input objects.

**Rust target:** `src/alignment/drift.rs` — `&[Word] -> Vec<Word>`.
**Tests:** `drift_no_change`, `drift_overlap_shift`, `drift_end_pushed`, `drift_first_unchanged`, `drift_empty`.

---

## `caption_engine/alignment_validator.py`

**Role:** quality gate for alignment (warning only).

**Exact behavior to preserve:**
- Empty segments → `false`.
- Collect all `word.score` (default 0.0); empty → `false`.
- `avg = sum/len`; `low = count(score < ALIGN_WORD_THRESHOLD 0.50)`; `low_ratio = low/len`.
- Valid iff `avg >= adaptive['align_avg']` **and** `low_ratio <= ALIGN_LOW_RATIO_MAX 0.30`.
- `check_hallucination(raw, final)` → `word_count_diff_check` only (B-03).

**Rust target:** `src/alignment/validate.rs`.
**Tests:** `validate_pass`, `validate_low_avg`, `validate_low_ratio`, `validate_empty`, `validate_no_word_scores`, `validate_hallucination_delegates`.

---

## `caption_engine/hallucination_guard.py`

**Role:** detect Whisper/LLM hallucinations.

**Exact behavior to preserve:**
- `word_count_diff_check(raw, refined)`:
  - raw 0 & refined > 0 → `false` (definite hallucination);
  - raw 0 & refined 0 → `true`;
  - `diff_ratio = abs(raw_words - refined_words)/raw_words`; `> MAX_WORD_DIFF_RATIO 0.40` → `false`; else `true`.
- `repeat_ngram_check(text, n=3, max_repeats=3)` (unused by pipeline, B-03):
  - `len(words) < n*max_repeats` → `true`;
  - for each n-gram, `text.count(ngram) > max_repeats` → `false`; else `true`.

**Rust target:** `src/text/hallucination.rs`.
**Tests:** `halluc_raw_empty_refined_nonempty`, `halluc_both_empty`, `halluc_ratio_pass`, `halluc_ratio_fail`, `halluc_repeat_short`, `halluc_repeat_detected`, `halluc_repeat_none`.

---

## `caption_engine/retry.py`

**Role:** exponential-backoff decorator used by transcriber, LLM, aligner.

**Exact behavior to preserve:**
- `with_retry(max_retries=3, base_delay=1.0, backoff_factor=2.0, exceptions=(Exception,))`.
- Loop: on exception increment retries; if `retries >= max_retries` log error and re-raise; else log warning, sleep `delay`, `delay *= backoff_factor`.
- Calls use `RETRY_GROQ=2`, `RETRY_LLM=1`, `RETRY_ALIGN=2` from config.

**Rust target:** `src/util/retry.rs` — generic async/sync `retry_with_backoff` with injected sleep for deterministic tests. No sleeps in tests.
**Tests:** `retry_success_first`, `retry_success_second`, `retry_exhausted_reraises`, `retry_backoff_sequence`.

---

## `caption_engine/cache.py`

**Role:** hash-based output cache — **never used** by the pipeline (B-04).

**Exact behavior to preserve (if kept):** `ContentCache` with `md5(str(len(audio_data)) + json.dumps(config, sort_keys=True))`, `get`/`set`; singleton `global_cache`.

**Rust target:** `src/cache.rs` behind feature flag `content-cache` (open O-02). Default off.
**Tests:** `cache_hash_stable`, `cache_get_set`, `cache_disabled_by_default`.

---

## `caption_engine/logger.py`

**Role:** structured logging and metrics.

**Exact behavior to preserve:**
- `PipelineLogger`: `start_run()` sets time; `end_run(error)` sets end time and writes JSONL when `LOG_STRUCTURED`; `log_chunk` records `index, lang, raw, refined, final, score`; `get_summary()` → `{total_chunks, accepted, rejected, avg_score (3 dp), duration_s (2 dp), error}`; `_write_log()` → `data/logs/<filename>_<epoch>.jsonl`, one JSON per line, failure logged not fatal.
- `ChunkLogger`: appends `{timestamp, chunk, ...data}` to `data/logs/<job_id>.jsonl`.
- `PipelineMetrics`: `add_chunk(accepted, align_avg, retries, flagged)`, `summary()` → acceptance rate, avg alignment, avg retry rate, flagged count.
- Module singletons `chunk_logger`, `metrics`.

**Rust target:** `src/observability.rs` using `tracing`; `PipelineSummary` typed struct; JSONL writer optional (O-05) to configured data dir. Never let logging failure fail the pipeline.
**Tests:** `summary_counts`, `summary_rounded`, `summary_error_field`, `jsonl_write_best_effort`, `metrics_summary_div_by_zero`.
