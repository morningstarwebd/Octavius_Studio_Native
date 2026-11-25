# 03B — File-by-File Spec: FastAPI Backend (all dropped, logic fragments preserved)

The HTTP/WS server is removed per decision D-02. These files are documented so that **no behavior is accidentally forgotten** — one fragment (intensity validation) is explicitly preserved; the export/burn-in fragment is intentionally dropped per D-11.

---

## `backend/main.py` — app bootstrap

**Source behavior:** FFmpeg PATH setup from `.env` before imports; `load_dotenv`; sys.path append; FastAPI app (`title`, `version 2.0.0`, `redirect_slashes=False`); CORS allow all; include `/api` routers for health and jobs; lifespan calls `init_db()` and warns if `GROQ_API_KEY` missing/placeholder; shutdown log.

**Action:** **DROP.** Replaced by crate initialization in the editor adapter. The FFmpeg path resolution concept survives as `ffmpeg_path` in `PipelineConfig` / model-manager settings. The missing-key warning is obsolete (no API key).

---

## `backend/database.py` — SQLite schema

**Source behavior:** `DB_PATH = data/database.sqlite`; `init_db()` creates `jobs` table with 15 columns:
`id, status, progress, filename, target_lang, created_at, completed_at, error, vtt_content, srt_content, video_meta_json, timeline_json, edited_srt_content, edited_vtt_content, segments_json`. `get_db()` yields a connection with row factory.

**Action:** **DROP.** No job queue in an in-process library. Output lives in memory (`PipelineResult`) and is handed to the editor's own project/VCS layer. If job history is ever needed, it belongs to the editor's existing persistence, not a second SQLite file.

---

## `backend/models.py` — response DTOs

**Source behavior:** Pydantic `JobResponse` (`id,status,progress,filename,target_lang,words_per_line,intensity`) and `JobDetailResponse` (adds `error,vtt_content,srt_content,created_at,completed_at`).

**Action:** **DROP job DTOs.** Replaced by typed `PipelineOptions`, `PipelineResult`, `ProgressEvent`, `CaptionError` in `01_SCHEMA/caption-result.schema.json` and `01_SCHEMA/progress-event.schema.json`. Note B-05: `words_per_line` was never used by the pipeline — do not carry it into the new API.

---

## `backend/progress.py` — WebSocket manager

**Source behavior:** `ConnectionManager` with per-job list of WebSockets, `asyncio.Lock`, `connect`, `disconnect`, `broadcast_progress` sending `{type:'progress', job_id, status, percent, details}`.

**Action:** **DROP transport, preserve the event shape** (minus `job_id`) as `ProgressEvent` delivered through a typed callback/`EventSink`. Progress percentages must remain identical (5/10/15/…/100, `-1` on failure) for UI parity.

---

## `backend/pipeline_runner.py` — async-to-sync bridge

**Source behavior:** `run_pipeline_sync(job_id, video_path, target_lang, intensity)` creates a new event loop per thread, defines `on_progress(status, percent, details)` which (a) writes DB via `update_job_status`, (b) broadcasts WebSocket progress; lazily imports `caption_engine.main.run_pipeline`; maps result `status == "success"` → DB `completed` with srt/vtt/segments; else → `failed`; catches all exceptions → `failed`; closes loop in `finally`.

**Action:** **DROP the bridge.** Preserve the *result mapping* semantics: success → typed result; error → typed `CaptionError`; progress callback invoked synchronously; cancellation cooperative.

---

## `backend/api/health.py`

**Source behavior:** `GET /api/health` and `/api/health/` → `{status:"ok", version:"1.0.0"}`.

**Action:** **DROP.** No health endpoint in an in-process library.

---

## `backend/api/jobs.py` — REST endpoints

**Source behavior (enumerated so nothing is lost):**

1. `POST /api/jobs`: validates `words_per_line` 1–8 (B-05) and `intensity ∈ {light,medium,aggressive}`; saves upload to `data/uploads/<uuid>_<filename>`; inserts job row with `status="processing"` and `video_meta_json={"words_per_line","intensity"}`; starts daemon `Thread(run_pipeline_sync)`; returns `JobResponse`.
2. `GET /api/jobs/`: list 50 most recent, parse settings from `video_meta_json`.
3. `GET /api/jobs/{id}`: detail with srt/vtt content.
4. `GET /api/jobs/{id}/segments`: requires `status == completed`, parses `segments_json`, returns `{segments}`.
5. `GET /api/jobs/{id}/video`: `FileResponse` with `media_type=video/mp4`.
6. `GET /api/jobs/{id}/export`: subtitle burn-in via ffmpeg (exact command recorded in source). **DROPPED (D-11)** — caption export belongs to the editor's existing export system. No fragment is preserved.
7. `WebSocket /api/jobs/{id}/ws`: connect/disconnect via manager; ignores incoming text.

**Action:** validation of `intensity` → `PipelineOptions::validate()`; all HTTP/DB/WS/export code dropped. Do not create an export adapter — the editor already owns export.

---

## `backend/api/__init__.py`, `backend/__init__.py`

**Action:** DROP (empty package markers).

---

## Summary table

| File | Action | Preserved fragment |
|---|---|---|
| `backend/main.py` | DROP | ffmpeg path config concept |
| `backend/database.py` | DROP | — |
| `backend/models.py` | DROP | typed DTO redesign |
| `backend/progress.py` | DROP | event shape + percentages |
| `backend/pipeline_runner.py` | DROP | success/error mapping |
| `backend/api/health.py` | DROP | — |
| `backend/api/jobs.py` | DROP (fragment kept) | intensity validation only (no export fragment — D-11) |
| `backend/api/__init__.py`, `backend/__init__.py` | DROP | — |
