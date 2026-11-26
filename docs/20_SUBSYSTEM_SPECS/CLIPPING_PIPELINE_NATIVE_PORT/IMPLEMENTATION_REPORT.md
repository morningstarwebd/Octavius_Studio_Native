# Offline Clipping Pipeline — Native Rust Port (implementation report)

Date: 2026-11-26 · Scope: replace Trimora's Python/FastAPI clipping pipeline with a native Rust subsystem wired into the React editor through Tauri.

## 1. What changed, why, and where

| Area | Change | Files |
|---|---|---|
| Engine | New `octavius-clipping` crate: typed contracts, constants, segment/feature/candidate/ranking stages, deterministic offline embeddings, deterministic story composer, story/blueprint stages, V10.1 artifact stages, ffmpeg renderer, durable app-data store, stage orchestration | `rust/engine/crates/octavius-clipping/**`, `rust/engine/Cargo.toml` |
| Shell | New clipping job queue in `AppState`, worker thread (audio extraction → whisper.cpp → pipeline → render → persist), 6 Tauri commands, 2 push events, timeline import in one undo batch with stale guard | `apps/desktop/src-tauri/src/commands/clipping*.rs`, `state/core.rs`, `commands/mod.rs`, `app.rs`, `Cargo.toml`, `tauri.conf.json` |
| Editor | Typed IPC client, "Clip this video" context-menu row, progress+results dialog with selectable video cards and import/delete actions | `bridge/native-clipping-client.ts`, `timeline/clip-this-video-panel.tsx`, `clip-context-menu.tsx`, `timeline-context-menu-manager.tsx` |
| Gates | New contract test + allow-list entries for all 8 new bridge surfaces | `apps/editor-ui/tests/native-clipping-contract.test.ts`, `verify/bridge-wiring-allowlist.json` |

Why: the web app is gone; the pipeline must be offline, native, and owned by the editor. No Python runtime, HTTP server, webhook, API key or paid inference remains in the new path.

## 2. Pipeline fidelity — what was preserved

- Stage order from `ProductionPipeline.run`: preflight → chunk plan → transcription → merge/dedup → atomic sentence segments (interpolated times, hook/body/ending regex kinds, <1.2 s merge) → text features (production's text-only path) → semantic annotations → deterministic story composition → story verify/repair/validate/coverage → blueprints → V10.1 strategies/dedup/objectives/narrative/portfolio/evaluation → candidate generation → full ranking stage chain → preview manifest → render.
- Exact constants: `MIN_CANDIDATE_SCORE=0.35`, `PREVIEW_TOP_K=20`, pruning 15/40/10 at 0.2, score weights 0.35/0.25/0.20/0.20, duration multipliers, gaps ≤30 s, hard constraints 15–90 s, all ranking weights/penalties/bands, MMR 0.7/0.3, tie-break order, composer beam/gates/dedup, story quality weights and rejection thresholds.
- Reuse of the same source line across many clips (Cartesian hook×body×ending; novelty and duplication only penalise, never delete). Verified by a dedicated test.
- `ClipCandidate` field names from `models/clip.py`; result DTO adds only explicit render paths and line arrays.
- Render recipe: three `-ss/-to` inputs + `concat=n=3:v=1:a=1`, `libx264`/`aac` (byte-level ffmpeg argument test).
- Artifact-only branches (story/blueprint, V10.1) remain artifact-only metadata; they still do not feed the preview or the MP4, exactly as in the Python pipeline.

## 3. Deliberate, documented substitutions (not logic deletions)

1. **LLM summary + Pass 1 annotations → local deterministic statistics** (`semantic.rs`). The old `provider.complete` path used Groq/Gemini; with no keys it returned empty annotations. The replacement produces the same typed shapes (all fields) from transcript tokens and ported features, so every downstream gate still runs. Output text is not identical to an LLM's — this is the only semantic difference from the original pipeline.
2. **Whisper → existing `octavius-captions` whisper.cpp engine** with `Profile::Lite` (the "not heavy" local choice). `EngineBundle::installed` fails closed when the GGUF model is missing; the clipping job never downloads a model. Word-level timings are carried through `TimedSentence`/`TimedWord` for transcript lines; cut times still come from the original interpolation algorithm to preserve pipeline behavior.
3. **Embeddings → byte-exact port of Python's offline fallback** (`embedding_service.py:89-100`): lowercase whitespace tokens, MD5 bucket, +1 count, L2 normalised, 384 dims. No sentence-transformers download. The `md-5` dependency exists solely for this byte fidelity.
4. **Storage → atomic typed JSON in app-data** keyed by source clip id, persisted until explicit delete; no job-tree JSON, no HTTP state polling.
5. **Rendering count → all candidates** are rendered up front (up to 20 MP4s) because the results window must show the videos. Trimora rendered only `clips[0]`; this is an intentional product change requested by the user, not an algorithm change.

## 4. Verification matrix (requirement → code path → test → result)

| Requirement | Code path | Test | Result |
|---|---|---|---|
| Chunk plan / ranges match Python | `segment::build_chunk_plan`, `build_ranges` | `tests/segment.rs` (2) | PASS |
| Sentence split + hook/ending detection + small merge | `segment::*` | `tests/segment.rs` (5) | PASS |
| Features preserve production text-only path | `features::compute_features` | unit (3) | PASS |
| Candidate triples, chronology, gaps, reuse, top-K | `candidates::generate_candidates` | unit (5) | PASS |
| Ranking gates, determinism, novelty non-elimination, MMR | `ranking::rank` + `ranking_stage` | `tests/ranking.rs` (4) | PASS |
| Offline embeddings deterministic | `embed::embed_corpus` | unit (3) | PASS |
| Full stage chain + cancel + fail-closed | `pipeline::run` | unit (4) | PASS |
| Durable set save/load/delete, traversal + corruption | `store::ClipSetStore` | unit (3) | PASS |
| V10.1 stage order/gates | `v101::*` | unit (3) | PASS |
| Real ffmpeg concat output | `render::render_one` | `tests/render_ffmpeg.rs` (1, real MP4 + ffprobe ~3 s) | PASS |
| Bridge + shell wiring | `native-clipping-client.ts`, `commands/clipping*.rs` | `native-clipping-contract.test.ts` (4) | PASS |
| Editor typecheck | all new TS/TSX | `pnpm --dir apps/editor-ui typecheck` | PASS |
| Shell compiles | all new Rust | `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml` | PASS (env caveat below) |
| Bridge-wiring gate | allow-list | `node verify/bridge-wiring-gate.mjs` | No clipping-related failures; gate has pre-existing unrelated failures |

Engine suite totals: **38 passed, 0 failed** (25 unit + 5 ranking + 7 segment + 1 ffmpeg). Frontend clipping contract: **4 passed, 0 failed**. An independent audit was run after implementation; see `INDEPENDENT_AUDIT.md` in this folder.

## 5. Eight-state status

- **Implemented**: engine crate, Tauri commands/events/queue, editor bridge/menu/panel, allow-list entries, config scope for local video preview.
- **Unit-tested**: engine stages, store, render command builder, V10.1.
- **Contract-tested**: bridge client ↔ shell command names/events; editor menu wiring; no-HTTP assertion.
- **Integration-tested**: full `pipeline::run` with synthetic transcript; store atomicity; real ffmpeg render.
- **E2E-tested**: only the render leg with real ffmpeg/ffprobe. Full UI→ASR→results→import E2E is **Deferred** (no installed Whisper model in this environment).
- **Independently audited**: **Done (fresh-context auditor)** — returned FAIL on first pass; critical/high findings remediated by the implementing session. A second independent re-audit of the fixes has **not** been run.
- **Deferred**: caption clips with per-word timing inserted into timeline; per-candidate preview proxy; cancellation mid-ffmpeg (checked between stages/clips only); snapshot/evaluation JSON files written to disk (records are in memory in the result set); GPUI menu parity.
- **Not implemented**: no Python/FastAPI/webhook path exists in the new subsystem by design.

## 6. Known limitations / traps

1. `LIBCLANG_PATH` and `CMAKE` must be set to build the Tauri shell here (`whisper-rs-sys` bindgen + cmake). This is pre-existing and not caused by the clipping code.
2. `bridge-wiring-gate.mjs` reports many pre-existing failures unrelated to clipping (matte, scopes, audio entries); no new clipping surface appears in its failure list.
3. Whisper model must be installed once via the existing caption model setup (explicit, verified download or local import). The clipping job itself is offline.
4. Timeline import uses the rendered MP4 for each candidate, so the cuts are baked into the media; the transcript lines and source ranges are persisted in the clip set and DTO, not as editable caption clips yet.
5. `ClipCandidate.duration` means the span including dropped gaps (Trimora semantics); ranking also uses that span, matching `production_pipeline.py:811` (the audit found and corrected an earlier deviation).
6. Working tree contained substantial pre-existing modifications; this task added new files and made only narrow edits to existing files. Nothing was committed.
