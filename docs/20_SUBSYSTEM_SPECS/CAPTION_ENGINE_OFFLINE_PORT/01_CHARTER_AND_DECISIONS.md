# 01 — Charter and Locked Decisions

## 1. Charter

### 1.1 Problem

The `power-word-detection` project is a standalone Python service that turns a video into **word-level, timed captions with "power words" bolded**. It currently depends on:

- a cloud API key (Groq) for transcription and two LLM passes,
- PyTorch-based local models (WhisperX / sentence-transformers),
- a Python FastAPI server with a SQLite job queue and a separate Next.js frontend.

That shape cannot be shipped inside a distributed offline video editor.

### 1.2 Goal

Produce an **in-process Rust library** (`octavius-captions`) that:

- takes an **audio file exported from the editor timeline** and returns **typed caption segments** (per-word timings + `is_power` flags) for the editor to place as caption layers,
- runs **entirely locally** after a one-time, user-triggered model install,
- uses **C/C++ inference engines with Rust bindings** (`whisper.cpp`/`whisper-rs`, `llama.cpp`/`llama-cpp-rs`),
- preserves the source system's behavior **exactly where behavior is correct**, and fixes documented bugs only behind explicit parity flags,
- exposes typed data the editor can consume as caption clips,
- is maintainable, updatable and releasable as a production component.

### 1.3 Non-goals

- Rebuilding the frontend UI (Next.js or GPUI) — explicitly out of scope.
- Matching a 70B cloud model on the hardest Hinglish transliteration cases — see `09_RISKS_AND_OPEN_ITEMS.md`.
- **SRT/VTT generation, subtitle burn-in, and caption export** — the editor already has an export system; the crate emits data only.
- Video input, upload handling, job queues, and HTTP/WebSocket transports.
- Visual placement of caption layers on the timeline (editor adapter responsibility).
- Any runtime network call for inference.

### 1.4 Hard constraints

| Constraint | Source |
|---|---|
| No Python implementation service | Repo engineering rules §2 |
| No paid inference dependency | Repo §2; user decision |
| Fail closed on invalid state; no silent data loss | Repo §5 |
| Typed models over untyped JSON | Repo §4 |
| Each module ≤320 lines (hard limit 400) | Repo §3 |
| Verifiable test strategy at unit/contract/integration/E2E levels | Repo §11 |
| Deterministic serialization and ordering | Repo §6 |
| Backward-compatible data schema evolution | Repo §9 |
| One owner per persistent property | Repo §4 |

---

## 2. Decisions (locked)

Decisions are also stored machine-readably in `02_DATASETS/decisions.json`. IDs here match that file.

### D-01 — Full Rust rewrite
**Decision:** Replace the entire Python backend/caption engine with a Rust library. No Python runtime, pip, virtualenv or Python model libraries ship with the editor.
**Rationale:** user decision; repo forbids Python implementation services.
**Consequence:** every Python module needs an explicit port/replace/drop decision (`file-inventory.json`).

### D-02 — Embedded library, no transport layer
**Decision:** No FastAPI, no uvicorn, no REST, no WebSocket, no SQLite job table. The editor calls the crate directly in-process.
**Rationale:** user decision — "the back end will be directly the part of the entire video editor".
**Consequence:** progress is a callback/`EventSink`; cancellation is cooperative. Job IDs, upload dirs and the `jobs` table disappear.

### D-03 — Offline inference + one-time user-triggered model install
**Decision:** Inference never touches the network. A Rust **Model Manager** downloads GGUF files from a controlled URL when the user clicks, verifies SHA-256, stores them in the app data dir, and supports importing a local file for air-gapped installs.
**Rationale:** reconciles "completely offline" with "for everybody" and a small installer.
**Consequence:** installer can be small; accurate product claim is *"no cloud AI, no API key, no usage limits — fully offline after a one-time model download"*.

### D-04 — whisper.cpp for transcription and word timestamps
**Decision:** Use `whisper.cpp` C/C++ via `whisper-rs`; default model `whisper-large-v3` GGUF Q5 (~1.2 GB).
**Rationale:** Groq used `whisper-large-v3`; same weights ⇒ no transcription-quality loss. whisper.cpp also yields word-level timestamps, replacing WhisperX wav2vec2.
**Consequence:** `aligner.py`, `alignment_models.py` are replaced by one engine + validation; timestamp parity must be measured.

### D-05 — llama.cpp for the LLM refinement pass
**Decision:** Use `llama.cpp` C/C++ via `llama-cpp-rs`. Quality profile: Qwen3-8B Q4_K_M (~5 GB). Lite profile: Qwen3-1.7B Q4 (~1 GB). Thinking mode off by default.
**Rationale:** best-supported local LLM runtime with a Rust API; 8B is the practical cross-platform quality/size point.
**Consequence:** only `llm_judge.py` has an LLM replacement; grammar/Hinglish quality is the main residual gap.

### D-06 — Power words are deterministic
**Decision:** No LLM for power-word picking. Port `config.py` word lists + `_heuristic_pick` + `_final_guarantee` + number regex + 7-tier weights.
**Rationale:** the task is ranking ≤10 words; the source already has a proven no-API heuristic and 20 tests. A 14 MB or any thinking model adds latency/risk without quality gain.
**Consequence:** `power_detector.py` loses its Groq path; `time.sleep(1.5)` per segment disappears; power-word output becomes fully deterministic.

### D-07 — Quality-first with explicit Lite option
**Decision:** Default install is the Quality profile. Lite is opt-in. The app must never silently substitute a smaller model.
**Rationale:** user: "I can't compromise over quality"; also "we are making it for everybody".
**Consequence:** model manager surfaces profile choice, disk/RAM checks, and explicit errors when requirements are unmet.

### D-08 — Crate first, adapters later
**Decision:** Build `rust/engine/crates/octavius-captions/` first with a stable typed API; add Tauri shell adapter, then GPUI adapter, after crate stabilization.
**Rationale:** user choice; keeps core UI-agnostic.

### D-09 — Parity-gated conversion
**Decision:** Each work package closes only when golden-sample parity thresholds pass; bugs are preserved by default and fixed only via explicit flag + recorded decision.
**Rationale:** repo §9 (backward compatibility) and §11 (verifiable tests).

### D-10 — Documentation before code
**Decision:** This document set is produced first and contains no implementation code.
**Rationale:** user request.

### D-11 — Timeline audio in, caption-layer data out; no export
**Decision:** The crate's input is the audio file produced from the editor timeline, not an uploaded video. Its output is typed `Segment`/`Word` data with `is_power` flags for the editor to place as caption layers. **Do not implement SRT/VTT rendering, subtitle burn-in, or any caption export.**
**Rationale:** user clarification — "we just have to generate the captions using the audio file that will come from the timeline ... we have the exporting system ready".
**Consequence:** `renderer.py` is dropped, `api/jobs.py`'s ffmpeg burn-in fragment is dropped, and `PipelineResult` contains no srt/vtt fields.

### D-12 — No ffmpeg in the core crate
**Decision:** The core crate decodes audio in Rust. The editor adapter supplies a **16 kHz mono PCM WAV** path (or an in-memory sample buffer) via a typed contract. Chunking and fade are performed on sample buffers, not temp files. Compressed formats are handled by the editor's existing media crates before the call.
**Rationale:** removes an external binary from a cross-platform offline distribution; keeps the crate pure and testable.
**Consequence:** `audio.extract_audio` is dropped; `overlap_chunk`/`apply_fade` are reimplemented in memory; `aligner`'s duration comes from decoded samples.

---

## 3. Decisions still open (not locked)

| ID | Question | Owner | Needed by |
|---|---|---|---|
| O-01 | Which exact GGUF repo/revision to host for Qwen3-8B and whisper-large-v3 | Release eng | Phase 3 |
| O-02 | Whether to keep `ContentCache` (unused in source) as an optional Rust feature | Caption eng | Phase 2 |
| O-03 | Whether to fix the confidence-language bug (preserve vs correct) | Product | Phase 2 |
| O-04 | Whether `lm_check` spellcheck is ported as a bundled dictionary or replaced by the LLM pass | Caption eng | Phase 2 |
| O-05 | Whether to keep writing JSONL pipeline logs in the Rust crate | Product | Phase 6 |
| O-06 | Which shell adapter is first (Tauri vs GPUI) — currently Tauri assumed | Product | Phase 7 |

These are tracked in `09_RISKS_AND_OPEN_ITEMS.md` and `02_DATASETS/decisions.json`.
