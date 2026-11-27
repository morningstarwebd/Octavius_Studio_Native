# 06 — Findings, risks, and next steps

Severity reflects **user-visible impact**, not code elegance. "Verified" means I read the cited source myself; "Audit" means a fresh-context read-only audit reported it with evidence that I cross-checked where practical.

---

## 1. Critical — blocks the advertised clipping flow

### C-01 — Clipping looks for the model in the wrong directory
- **Severity:** Critical (feature-blocking)
- **Evidence (verified):** `apps/desktop/src-tauri/src/commands/clipping.rs:55-60` sets the store root to `<app-data>/clipping`; `clipping_worker.rs:60` calls `EngineBundle::installed(Profile::Lite, &root.join("models"), lang)` → `<app-data>/clipping/models`. Caption setup installs to `<app-data>/models`: `captions.rs:34-36,118-126` and `models/manager.rs:65-71` (`models_dir = data_dir.join("models")`). The worker also hard-codes `Profile::Lite` (`clipping_worker.rs:39`).
- **Impact:** every clipping job fails closed with `ModelMissing` unless a verified Lite GGUF is manually copied into the clipping directory. The documented handoff ("install via caption model setup", `HANDOFF.md:9`, `IMPLEMENTATION_REPORT.md:69`) cannot work.
- **Fix:** pass the same `data_dir` used by caption setup into the worker (or resolve `<app-data>/models` directly), and choose the profile explicitly instead of silently forcing Lite. Add a shell-level test that installs a model via the caption command and then starts a clipping job.

---

## 2. High

### H-01 — Captions auto-commit; there is no results/accept/reject stage
- Evidence: `header.tsx:241-257,327-389`; `ai/utils/transcribe.ts:133-200`.
- Impact: generation immediately mutates the authoritative timeline; an unwanted batch cannot be reviewed or rejected. Directly conflicts with the UX you described.
- Fix: introduce a caption result store + results command + accept-selected path; make generation produce results only.

### H-02 — Caption quality gate is inert
- Evidence (verified): `inference/mod.rs:72-79` (`IdentityRefiner`), `dual.rs:19-31` (semantic similarity always 1.0), `pipeline.rs:108-137`.
- Impact: `refined == clean`, score is effectively 1.0, no chunk is ever rejected or downgraded. Four stages (refine, hallucination trigger, dual score, confidence fallback) cannot influence output. Quality vs the parent's Groq Llama 3.3 70B is unmeasured.
- Fix: either wire a real local refiner behind an explicit tier, or remove/rename the inert stages so the UI does not imply quality gating that does not happen. Do not silently claim LLM refinement.

### H-03 — Word timings are interpolated, not acoustically aligned
- Evidence (verified): `alignment/engine.rs:21-26` (`score = 1.0`, even distribution); `whisper.rs:62-72` discards token timestamps; `validate.rs:17-21` result discarded at `pipeline.rs:186`.
- Impact: captions appear at plausible times but are not word-accurate; alignment validation can never fail. Parent uses WhisperX wav2vec2 with real scores.
- Fix: consume whisper.cpp token timestamps (single-segment `token_timestamps`) when available; otherwise label the output explicitly as interpolated.

### H-04 — Success path never records duration or writes logs
- Evidence (verified): `pipeline.rs:43` starts the logger, `:56` ends it only in `fail!`, `:191-195` success path calls `summary()` without `end_run()`. Compile warning at `observability.rs:22` is a related symptom.
- Impact: `PipelineMetrics.duration_s` is always 0 for successful runs; the `jsonl-logs` feature produces nothing in normal operation. Progress telemetry and any performance UI are blind.
- Fix: call `logger.end_run(None)` before `summary()` on success; add a test asserting `duration_s > 0` and a JSONL file exists after a successful pipeline run.

### H-05 — Clipping's semantic/story/V10.1 intelligence is approximated and mostly discarded
- Evidence: `semantic.rs:86-226` (keyword heuristics), `composer.rs:22-108` (divergent temporal penalty/quality gate), `v101.rs:15-176` (stub strategies/objectives), `pipeline.rs:191` (`let _ = (blocks, portfolio, blueprints.len())`), `candidates.rs:176` (`story_name: None` never assigned).
- Impact: the mechanical clip selection is faithful, but the "AI selection" promise is not reproduced; story labels in the results UI are always empty; evaluations/blueprints never persist.
- Fix: decide explicitly whether these artifacts are product requirements. If yes, make results feed ranking and persist them; if no, remove the dead computation and stop advertising parity.

### H-06 — Clipping duration comes from the trimmed timeline display, not the media
- Evidence (verified): `clipping.rs:119`, `clipping_worker.rs:117` vs `clipping_worker.rs:42-75` (full WAV transcribed).
- Impact: candidates can reference source regions outside the visible clip; a zero/negative display range fails preflight despite valid media.
- Fix: use the source media duration for ASR/candidate timebase and intersect with the clip's visible range explicitly.

### H-07 — No real end-to-end validation
- Evidence: no GGUF model anywhere on this machine; both project reports defer full E2E (`CAPTION_ENGINE_OFFLINE_PORT/12_…:68-75`, `CLIPPING_PIPELINE_NATIVE_PORT/IMPLEMENTATION_REPORT.md:60`, `INDEPENDENT_AUDIT.md:32-35`).
- Impact: ASR→results→timeline→save→fresh-reopen integrity is unverified for both subsystems.
- Fix: after C-01, install a model and run the sequences listed in `04_TESTING_AND_VERIFICATION.md §4`.

### H-08 — Clipping progress event race
- Evidence: `clip-this-video-panel.tsx:89-97` filters on `jobId`, which is set only after `startClipping` resolves (`:135-136`).
- Impact: early progress events are dropped; while `jobId` is null, another job's `done` event can be accepted.
- Fix: subscribe before starting the job, correlate on a client-generated request id returned immediately by the command, and ignore events with unmatched ids.

### H-09 — A legacy Python caption path still exists in source
- Evidence: `menu-item/captions.tsx:335-357` (`/api/transcribe`); `menu-item.tsx:30-32`; the native contract test's call-site list omits it (`native-captions-contract.test.ts:48-52`).
- Impact: if layout state selects that menu item, the editor calls a non-existent Python backend. Stale AI tool descriptions still advertise a "local caption backend started automatically" (`ai-tools.ts:25-27`).
- Fix: remove or convert the panel; extend the contract test to assert no `/api/transcribe` call sites remain.

### H-10 — Clipping progress is not resumable
- Evidence: `clip-this-video-panel.tsx:64-87,119-126`; `clipping.rs:189-220`; `native-clipping-client.ts:105-110`.
- Impact: closing the dialog loses visible progress; `octavius_clipping_status` is never called and completed jobs are removed, so status cannot restore the UI.
- Fix: persist job records after terminal state and have the results dock rehydrate from status/list on mount.

---

## 3. Medium

| ID | Finding | Evidence | Impact / fix |
|---|---|---|---|
| M-01 | Retry utility never wired | `retry.rs:14-41`; only test call sites | Transient ASR/refine/alignment errors abort the run. Either wire it or remove the claim. |
| M-02 | `role: "llm"` can panic caption import | `captions_dto.rs:85-87`, `manifest.rs:37-42,120-126` | Untrusted input panics a Tokio worker. Return a typed error for unknown roles. |
| M-03 | MMR diversity unreachable in production | `candidates.rs:182-184`, `ranking.rs:185-191` | No diversity optimisation for ≤20 candidates. Faithful to parent, but "full ranking chain" is overstated. |
| M-04 | Temp directory leak on caption generation failure | `captions.rs:184-185,212-220` | Disk growth on repeated failures. Use a scope guard. |
| M-05 | No runtime configuration for clipping | `config.rs:1-118` vs parent `settings.py:71-153` | Users cannot tune thresholds; reproducible but inflexible. |
| M-06 | Windows-only import without `cfg` guard | `clipping_worker.rs:46` | Non-Windows builds fail. Wrap in `#[cfg(windows)]` with a non-Windows fallback. |
| M-07 | Active caption thresholds bypass config | `pipeline.rs:72,85`, `audio.rs:72`, `hallucination.rs:11`, `sentences.rs:17` | Claims of config-driven behaviour are false; tuning requires code edits. |
| M-08 | `octavius_clipping_status` unused | `native-clipping-client.ts:105-110`, `clipping.rs:209-220` | Dead surface; see H-10. |
| M-09 | No per-candidate reject; whole-set delete is blocked once imported | `clip-this-video-panel.tsx:155-199`, `clipping.rs:277-292` | Cannot satisfy "unselected results remain until explicitly rejected" without a new typed reject operation. |
| M-10 | All ≤20 MP4s rendered up front | `render.rs:111-132`, `IMPLEMENTATION_REPORT.md:31` | Large cost before selection; benchmark shows analysis is ~2.4 ms but render leg was ~2.87 s for one clip in debug. Consider proxies with explicit approval. |
| M-11 | `story_name` never assigned | `candidates.rs:176`, verified by grep | Results gallery story label always empty. |
| M-12 | Progress can move backwards | `clipping_worker.rs:75-83` vs `pipeline.rs:73-89` | UI bar jumps 40% → 20% → 10%. Normalise in UI or fix phases. |
| M-13 | Full publication gate missing on clip import | `clipping_import.rs:103-109` | Only relationship validation runs; adapter `validate_all` deferred. |
| M-14 | Stale results not detected | `clipping_worker.rs:113-114`, `pipeline.rs:181` | Fingerprint stored but never compared; source edits can silently reuse old candidates. |

---

## 4. Low / documentation hygiene

| ID | Finding | Evidence |
|---|---|---|
| L-01 | `octavius-captions/README.md:5` says "no ffmpeg" while the adapter spawns it | `captions.rs:183-200` |
| L-02 | Caption implementation report still says hashes are placeholders and no real ASR is linked | `11_IMPLEMENTATION_REPORT.md:71,76,84-85` vs `manifest.rs:86,100`, `12_…:26-28` |
| L-03 | Clipping handoff says 35 engine tests; report and actual run say 38 | `HANDOFF.md:5` vs `IMPLEMENTATION_REPORT.md:52` |
| L-04 | Clipping handoff contradicts the report on `duration` semantics | `HANDOFF.md:20` vs `IMPLEMENTATION_REPORT.md:71`; source and regression test favour the report |
| L-05 | Dead UI components confuse ownership | `CaptionReviewPanel`, `useAutoCaption`, unimported `menu-list*.tsx` |
| L-06 | `<button>` cards contain `<video controls>` | `clip-this-video-panel.tsx:264-277` |
| L-07 | ffmpeg integration test silently skips when ffmpeg is absent | `tests/render_ffmpeg.rs:52-56` |
| L-08 | Cache parity broken (md5 → `DefaultHasher`), feature off | `cache.rs:20-35` vs parent `cache.py:17-38` |
| L-09 | Upstream story-coherence bug faithfully reproduced | `story.rs:138-143` vs `story_validator.py:56-57` |

---

## 5. Recommended order of work

1. **Fix C-01** (model path/profile). Nothing else in clipping can be validated first.
2. **Add the caption results store/commands** and change generation to produce results instead of auto-committing (H-01). This is the core of the "minimum frontend" you described.
3. **Build the shared results dock** with progress, gallery, select/accept/reject, minimize/close-without-delete, and rehydrate-on-open (H-08, H-10, M-09).
4. **Fix H-04** (one-line `end_run` + regression test) and **M-02** (typed role error) — cheap, real defects.
5. **Decide explicitly** on H-02/H-03/H-05: either wire real local intelligence or remove the inert stages and rename the claims. Do not leave silent no-ops advertised as features.
6. **Run the real E2E sequences** in `04_TESTING_AND_VERIFICATION.md §4`, including the import→delete→fresh-reopen integrity check.
7. **Add shell/UI tests** (Tauri commands, DTO paths, React panel behaviour) and a second independent audit of the remediated clipping code.
8. **Then** consider M-10 (proxy rendering) as a performance optimisation, with an explicit product decision.

---

## 6. What is *not* recommended

- Do not reintroduce Python, FastAPI, HTTP, webhooks, API keys, or a second frontend.
- Do not change interpolated cut timings to word timings without an explicit decision (documented in `CLIPPING_PIPELINE_NATIVE_PORT/HANDOFF.md:18`).
- Do not weaken validation or the candidate-project/publication gate to make an operation succeed.
- Do not treat the green 199-test suite as acceptance; it cannot detect H-01 through H-05.
