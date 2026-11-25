# 03C — File-by-File Spec: Support Files, Tests, Frontend, Runtime Data

---

## `requirements.txt` (22 dependencies)

**Role:** Python dependency manifest. **Action:** DROP, replaced by Rust `Cargo.toml` + bundled binaries/models.

| Dependency | Used by | Replacement |
|---|---|---|
| `numpy>=1.26.4,<2.2.0` | quality, aligner | `ndarray` |
| `torch>=2.4.0`, `torchaudio>=2.4.0` | aligner, alignment_models, dual_scorer | none (whisper.cpp / llama.cpp) |
| `whisperx>=3.1.2` | aligner | `whisper-rs` |
| `faster-whisper>=1.0.3` | (transitive/unused directly) | `whisper-rs` |
| `groq>=0.11.0` | transcriber, llm_judge, power_detector | none (offline) |
| `sentence-transformers>=3.1.1` | dual_scorer | keyword Jaccard (default); optional local embedding |
| `pyspellchecker>=0.8.1` | lm_check | bundled dictionary + edit distance (O-04) |
| `librosa>=0.10.2` | quality, aligner | `rustfft` + `ndarray` |
| `soundfile>=0.12.1` | (audio decode) | pure-Rust WAV decode (`hound`), editor handles other formats |
| `langdetect>=1.0.9` | declared but unused (`lang_detector.py` is custom) | drop |
| `pydub>=0.25.1` | audio.py | in-memory sample slicing + fade (no ffmpeg, D-12) |
| `fastapi`, `uvicorn[standard]`, `aiosqlite`, `python-multipart`, `aiofiles`, `python-dotenv`, `websockets` | backend/** | dropped (D-02) |

Rust dependencies to introduce (with justification, repo §2): `whisper-rs` (C whisper.cpp binding — required for offline transcription), `llama-cpp-rs` (C llama.cpp binding — required for offline LLM), `hound` (PCM WAV decode — no external binary), `rustfft`/`ndarray` (audio DSP), `regex`, `serde`/`serde_json`, `thiserror`/`anyhow`, `tracing`, `reqwest` or `ureq` (model download only), `sha2` (model integrity), `tokio` only if the adapter needs it. Reuse `serde_json = "1"` already present in the workspace. **No ffmpeg crate / binary dependency in the core crate.**

---

## `README.md` (415 lines)

**Role:** source documentation of the pipeline and setup. **Action:** superseded by this document set; not copied.

**Important content to carry forward:**
- Pipeline flow steps 1–10 and word-level output format (used as the basis of `02_CURRENT_SYSTEM_ANALYSIS.md`).
- Models/APIs table (basis of the dependency map).
- Supported languages: English, Hindi (Devanagari), Bengali, Hinglish (Roman).
- Key design decisions: text-only transcription + separate alignment; overlapping chunks; LLM refinement; quality gating; hallucination guard; relative paths; no build step for UI.
- Output example `{segments:[{text,start,end,words:[{word,start,end,score}]}]}` → basis of the `Segment`/`Word` definitions in `caption-result.schema.json`. The SRT example in that README is **not** part of the target (D-11).

**Known drift (B-15):** describes `web_ui/` but repo has `frontend/`; says "No Node.js required" while `start.bat` runs `npm install`. Do not propagate.

---

## `.env.template` (17 lines)

**Role:** environment template. **Action:** DROP.

Keys: `GROQ_API_KEY` (remove — no API key), `FFMPEG_PATH` (keep as editor setting), `WHISPER_MODEL` (becomes ModelManager profile), `HOST`, `PORT` (drop — no server).

---

## `start.bat` (99 lines)

**Role:** dev launcher: Python check → Node check → FFmpeg check → venv → pip install requirements → npm install frontend → start uvicorn (`--reload`) + Next.js dev server on port 3000.

**Action:** DROP. Replaced by normal editor build/run; no separate backend process.

---

## `.gitignore`

**Role:** standard ignores. No logic. Leave untouched.

---

## `caption_engine/__init__.py`, `backend/__init__.py`, `backend/api/__init__.py`, `tests/__init__.py`

**Action:** DROP (empty/marker files).

---

## `tests/test_power_detector.py` (185 lines, 20 tests)

**Role:** the only automated test suite in the source system. **Action:** PORT ALL 20 to Rust (IDs in `test-cases.json`).

| Class | Tests |
|---|---|
| `TestFillers` | `test_english_fillers`, `test_hindi_fillers`, `test_power_words_not_in_fillers` |
| `TestIntensity` | `test_light`, `test_medium`, `test_aggressive` |
| `TestHeuristicPick` | `test_picks_non_filler`, `test_picks_longest`, `test_multiple`, `test_all_filler`, `test_empty` |
| `TestFinalGuarantee` | `test_adds_power`, `test_skips_existing`, `test_handles_empty` |
| `TestDetectNoLLM` | `test_every_line_gets_power`, `test_is_power_flag_present`, `test_empty_segment`, `test_invalid_intensity`, `test_medium_max_2` |

**Quirk to preserve in test harness:** `TestFinalGuarantee` calls `_final_guarantee(segs, 2)` with an **integer** where production passes an intensity string. Python's `.get(2, 3)` silently uses divisor 3. Rust must accept a typed divisor (test helper maps `2 → Light-equivalent` only in the test fixture), not an untyped value.

**Fixture data:** the 13 Hinglish lines in `test_every_line_gets_power` are copied verbatim into `parity-golden-fixtures.json` as the primary power-word golden set.

---

## `frontend/**` (26 files) — OUT OF SCOPE

Structured inventory (full per-file list in `file-inventory.json`), all marked **DROP**:

| Area | Files | Notes |
|---|---|---|
| App shell | `src/app/{layout.tsx,page.tsx,globals.css}` | Next.js app router, Tailwind — replaced by editor UI |
| Components | `UploadScreen`, `ProcessingScreen`, `ResultsScreen`, `VerticalPreviewPage`, `preview/{VerticalPreviewFrame,TemplateGallery,PreviewHeader,PlaybackController,CaptionRenderer}` | UI concepts only; no caption-engine logic |
| State/lib | `src/store/previewStore.ts`, `src/lib/{api.ts,types.ts,templates.ts,template-utils.ts,utils.ts}` | `api.ts` is the HTTP client for the dropped REST API |
| Config | `package.json`, `package-lock.json`, `next.config.js`, `next-env.d.ts`, `tsconfig.json`, `tsconfig.tsbuildinfo`, `tailwind.config.ts`, `postcss.config.js` | Build config for dropped UI |

**Concepts worth remembering for the editor adapter (not implemented here):** vertical preview rendering, per-word caption styling, template gallery. These are editor-UI concerns and belong to the shell adapter phase, not the core crate.

---

## `data/**` — runtime directories

| Path | Source role | Rust equivalent |
|---|---|---|
| `data/uploads/` | uploaded videos | editor's own media storage |
| `data/logs/` | JSONL pipeline logs | optional `data_dir/logs` in editor app data (O-05) |
| `data/database.sqlite` | job table | none (D-02) |
| `data/cache/`, `data/outputs/` | declared in config, unused | none (O-02) |

**Rule:** the Rust crate must never write to the source project folder; all runtime paths come from the editor's app-data directory and are validated (no path traversal — repo §13).
