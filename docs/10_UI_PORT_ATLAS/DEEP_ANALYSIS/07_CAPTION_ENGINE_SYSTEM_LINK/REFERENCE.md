# Caption engine in the whole system — walkthrough

This is the "link the entire system" answer. It connects the caption-engine offline-port document
set to the editor maps already built in `docs/10_UI_PORT_ATLAS/DEEP_ANALYSIS/`.

## 1. The chain as it exists today (web editor)

```
User clicks "Generate Captions"
  in timeline/header.tsx:272  OR  hooks/use-auto-caption.ts:54  OR  ai/utils/transcribe.ts:116
        │
        ▼ ensureBackendRunning()  (utils/caption-backend.ts:16)
POST /api/caption-backend  (Next.js route)
        │  ping :8000 → locate power-word-detection/ → create venv
        │  pip install -r requirements.txt → spawn uvicorn backend.main:app --port 8000
        ▼
FastAPI service  (power-word-detection/backend/main.py)
        │  POST /api/jobs  → SQLite jobs row → daemon thread
        │  caption_engine.main.run_pipeline(video_path, target_lang, progress, intensity)
        │     16 steps: ffmpeg → librosa → pydub chunks → Groq Whisper → lang detect
        │     → fillers → Groq Llama refine → hallucination guard → lm_check+dual score
        │     → confidence gate → merge → sentence split → WhisperX align → drift clamp
        │     → validate → power words (Groq, 1.5s sleep) → SRT/VTT
        │  poll GET /api/jobs/{id}; GET /api/jobs/{id}/segments
        ▼
React dispatchEditorCommands(createCmds) + setSelection  (header.tsx)
        ▼
Engine Store: caption Clip state (clip_type:"caption", per-word timings in details)
        ▼
Existing export system (render/**, octavius_export_start) owns final deliverables
```

Evidence: `constants/api.ts:22` (`BASE_URL http://localhost:8000`),
`utils/caption-backend.ts:27`, `app/api/caption-backend/route.ts:19,135-149`,
`CAPTION_ENGINE_OFFLINE_PORT/02_CURRENT_SYSTEM_ANALYSIS.md:7-28`.

## 2. The chain as targeted

```
Editor adapter (timeline audio: 16kHz mono PCM WAV)
        ▼
octavius-captions in-process crate  (rust/engine/crates/octavius-captions/)
  M-21 Model Manager → GGUF paths (whisper-large-v3, Qwen3-8B)
  M-03 pipeline → M-04 audio → M-06/M-07 whisper.cpp → M-20 llama.cpp
  → M-19 deterministic power words → PipelineResult { segments, metrics }
        ▼
M-26 editor adapter → caption Clip state (clip_type:"caption", bold = is_power)
        ▼
Existing export system (unchanged)
```

Three things disappear: the HTTP/WebSocket/SQLite transport, the Python runtime, and ffmpeg.
Two things are explicitly *not* produced: SRT/VTT files and any caption export — both stay with
the editor's existing export system (D-11). Evidence:
`CAPTION_ENGINE_OFFLINE_PORT/05_TARGET_ARCHITECTURE.md:1-10,36,150-156`.

## 3. Where the native editor stands today

| Surface | State | Evidence |
|---|---|---|
| GPUI "Generate Captions" (timeline CC button) | **stub** — `SetSelection { clipIds: Vec::new() }` | `timeline_view.rs:288` |
| GPUI Captions rail / Auto Caption Generator | **stub** — no handler | `menu_rails.rs:206-231` |
| GPUI subtitle tab (30 presets, 13 animations) | display only | `subtitle_preset_model.rs`, `subtitle_catalog.rs` |
| GPUI `caption://demo` fixture | verification-only | `shell.rs:518-548` |
| Tauri caption command | **none exists** | grep of `apps/desktop/src-tauri/src/commands` = 0 |
| Native caption generation from audio | **not implemented** | — |

So the native target has the *presentation* of captions but none of the *generation*, and the web
editor has generation only through a spawned Python process. The `octavius-captions` crate is the
planned node that connects both.

## 4. The two streams use the same discipline

This is the deepest link between the parallel analyses:

| Discipline | UI/code-port work | Caption-engine work |
|---|---|---|
| Read everything, catalogue every behavior | `DEEP_ANALYSIS/00_FILE_MANIFEST.json` 7,423 files | `file-inventory.json` 68 files, `logic-inventory.json` 120 items |
| Preserve quirks | 16px seams, Rotoscope off-viewport, ~50 stubs | B-01..B-15 (confidence bug, dead code, unused constants) |
| Machine-readable contracts | `01_SCHEMA/analysis.schema.json` | 11 schemas in `01_SCHEMA/` |
| Mutation-checked verification | 12 detectors in `05_VERIFICATION_SYSTEM/detection-rules.json` | 156 tests in `test-cases.json`, parity golden fixtures |
| Eight-state labels | `08_PROGRESS_STATE.json`, ledger | `04_LOGIC_PRESERVATION_LEDGER.md` §8 |
| No green claim without evidence | verbatim test tails | WP gates G-01..G-08 |
| Docs before code | this analysis folder | D-10 "documentation complete only" |

Both streams are at the same phase: **analysis complete, implementation not started**.

## 5. Honest boundaries

- The caption document set is a **contract**, not implemented state. `octavius-captions` does not
  exist yet; all its nodes are labelled `deferred`.
- The current web generation path depends on a running Python service on port 8000 — that is real,
  verified source behaviour, not an assumption.
- The GPUI side has caption *presentation* stubs only; no native generation exists today.
- No Tauri caption IPC command exists; D-02 deliberately avoids adding one (in-process crate).
- Hinglish transliteration quality and whisper.cpp word-timestamp parity are open risks (section 1
  of `09_RISKS_AND_OPEN_ITEMS.md`) — they are not resolved by this linkage.
- Model download URLs/revisions (O-01) are unresolved; the linkage does not claim they exist.

## 6. Files in this folder

- `caption-system-map.json` — 22 schema-conformant entries covering current path, target crate,
  GPUI stubs, decisions, quirks, ledger, export owner
- `system-linkage.json` — 8 traversable edges connecting UI → spawner → jobs → segments → clips →
  export, plus the target replacement and shared-discipline edges
- `README.md` — folder orientation and relation to the existing maps
