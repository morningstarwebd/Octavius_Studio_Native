# Octavius Studio — Architecture, Data-Flow & Pipeline Forensics

**Investigation ID:** ARCH-FORENSICS-2026-12-23
**Repository:** `D:\Octavius_Studio_Native`
**Branch:** `production-readiness` · **HEAD at investigation:** `344eaf756` · 15,158 commits
**Date:** 2026-12-23
**Type:** Independent, read-only, source-code-first engineering investigation. No code was modified. No test suite was executed.

**Evidence base**

| Source | What it provided |
|---|---|
| `graft` wiring graph (v0.18.0) | 3,291 files · 38,555 symbols · 69,518 edges · `graft check`: OK (in sync) |
| `tools/analyze_repo.py` (Python 3.12.10, stdlib only) | 9,157 files scanned · 3,067,530 code lines · production-readiness scoring, crate/TS graphs, Tauri surface, parity benchmark |
| Direct source reads | Every file:line claim below |

**Documentation as evidence: none.** All architectural claims come from production `.rs` / `.ts` / `.tsx` source, the graft graph, or the analyzer. Documentation files were not used as proof.

**Classification legend:** **S** = SOURCE-CONFIRMED (read directly in code) · **T** = TEST-CONFIRMED (asserted by an existing test; tests not executed) · **I** = INFERRED (consequence of confirmed code, not executed) · **U** = UNKNOWN.

---

## 0. Investigation record

| Checkpoint | Scope | Status in this document |
|---|---|---|
| CP1 | graft graph + repository inventory | Complete (§1, §7) |
| CP2 | UI, project and state ownership | Core traced (§2); frontend admission gate not traced |
| CP3 | Media ingestion → timeline lineage | Complete (§3.2) |
| CP4 | Playback and frame lifecycle | Complete (§3.1) |
| CP5 | Audio, text, effects, animation | Complete (§3.4) |
| CP6 | Caches, resource ownership, P-3 bake | Inventory + bake lifecycle (§4); budget details per cache partially traced |
| CP7 | Export and codecs | Complete (§3.3) |
| CP8 | Latency and redundancy register | Evidence-backed register (§5); no instrumented timings |
| CP9 | Integration dossier | This document |

---

## 1. Repository inventory

### 1.1 Scale

Source-language line counts (tracked `.rs/.ts/.tsx/.js/.mjs/.cjs/.css`, exact byte-level line count):

| Area | Files | Lines |
|---|---:|---:|
| `rust/engine` (15 crates) | 893 | 306,311 |
| `apps/editor-ui` | 1,330 | 275,181 |
| `rust/export` (19 crates) | 558 | 244,171 |
| `apps/desktop` (Tauri shell) | 276 | 117,763 |
| `(other)` (native, specs, docs scripts…) | 147 | 24,400 |
| `verify` | 67 | 6,549 |
| `connector` | 57 | 4,755 |
| `tools` | 14 | 3,201 |
| `scripts` | 3 | 550 |

Whole-repository analyzer totals: **9,157 files** (6,299 line-scanned, 2,633 binary-hashed) · **3,312,020 text lines** · **3,067,530 code-ish lines** · 122,859 comment lines · 121,631 blank lines.

### 1.2 Workspaces and manifests

- **47 Cargo manifests**, **2 real workspace roots**: `rust/engine/Cargo.toml` (15 members) and `rust/export/Cargo.toml` (19 members).
- `apps/desktop/src-tauri` is its own crate (`octavius-tauri-shell`).
- Root `Cargo.toml` is **0 bytes** (empty tracked manifest) — analyzer P1: *dead manifest at repo root*.
- 59 path-dependency edges, **zero crate cycles**.
- TypeScript: 3,152 resolved import edges, 74 unresolved relative imports, **12 import-cycle groups**.

### 1.3 Production entry points

| Entry | Evidence |
|---|---|
| Desktop binary | `apps/desktop/src-tauri/src/main.rs:4-6` → `octavius_tauri_shell::run()` |
| Tauri command registration | `apps/desktop/src-tauri/src/app.rs:13-…` (macro `octavius_registered_commands!` → `generate_handler!`) |
| Next.js routes | `apps/editor-ui/src/app/{layout.tsx,page.tsx,edit/page.tsx,edit/[...id]/page.tsx,export/page.tsx}` |
| Export pipeline | `rust/export/crates/runtime/src/pipeline.rs` (`run_export_job`, L189-1120) |
| Engine dispatch | `rust/engine/crates/octavius-app/src/dispatch.rs` (`Store::dispatch`) |

### 1.4 IPC surface

**274 `octavius_*` commands** counted in `generate_handler!` (`app.rs`), grouped by family: browser 38 · audio 36 · vcs 34 · preview 26 · ai 12 · source 11 · playback 10 · captions 7 · mask 7 · project 7 · export 6 · clipping 6 · matte 5 · cache 5 · ingest 4 · keyframe 4 · resource 4 · media 4 · snap 3 · track 3 · effect 3 · clipboard 3 · batch 3 · evaluate 2 · clock 2 · get 2 · dispatch 2 · undo 2 · others 1 each.

> Count caveat (analyzer): static parsers disagree on this surface. The analyzer reports defined 254 · registered 321 · called 118, while the live bridge-wiring gate reports **261 defined = 261 registered**. Registration is parsed from the `generate_handler!` macro, which `cfg` attributes and macros make hard to count. The gate's 261/261 is the trusted parity figure (analyzer §6 human evaluation).

Events used across the boundary: `octavius://project-changed`, `octavius://playback-tick`, `octavius://playback-anchor`, `octavius://playback-ended`, `octavius://preview-frame`, `octavius://preview-surface-state`, `octavius://export-done`.

---

## 2. State and ownership

### 2.1 The two stores

| Store | Location | Role |
|---|---|---|
| `UI:engine-core` (TS) | `apps/editor-ui/src/features/editor/engine/engine-core/store.ts` | Optimistic preview store with reducer + snapshot/param-diff history (`MAX_HISTORY`) |
| `APP:Store` (Rust) | `rust/engine/crates/octavius-app/src/dispatch.rs:32-70` | **Authoritative** project + `History` + clipboard + effect clipboard + batch state + `revision` + `last_changed` + `epoch` + `lineage_revision` + receipts + pending approvals |

`AppState` (`apps/desktop/src-tauri/src/state/core.rs:53-70`) owns `Mutex<Store>`, `Mutex<PlaybackEngine>`, `transport_gate`, `PreviewConfig`, `PreviewAudioSink`, and more. The shell states the native store is the authoritative editor state for the desktop path (`commands/dispatch.rs:159-163`).

**Mirroring contract ("Lock 3"):** every content mutation bumps `revision` and publishes `octavius://project-changed` carrying over-approximated changed slices derived from the command variant (`octavius_app::changed_slices`). Transport mirrors (`SetPlayhead`, `SetPlaying`, `SetPlaybackRate`) are excluded: they never bump revision and never publish (`commands/dispatch.rs:185-197`). React subscribes to revisions and schedules a debounced (120 ms) on-demand preview refresh for render-relevant changes while paused (`player/native-preview-revision.ts:30-45`).

**Reducer symmetry (SOURCE-CONFIRMED by direct comparison):** both reducers implement the same semantics. Example `SET_SEQUENCE_SETTINGS`: TS (`engine-core/reducer.ts:1791-1816`) and Rust (`octavius-core/src/reducer/reduce.rs:564-599`) both validate first (`settings_validation::validate_sequence_settings`), gcd-canonicalize fps and pixel aspect, then write `canvas.width/height`, `fps`, `timebase`, `pixelAspect` on the root sequence. This is deliberate mirroring, not accidental duplication.

### 2.2 Project persistence

- Format: versioned JSON envelope `{format, schema_version, generator, project}` with schema migrations on decode; accepts versioned envelopes, legacy envelopes and bare TS-compatible JSON (`rust/engine/crates/octavius-format/src/lib.rs:131-199`).
- Save: `octavius_project_save` consumes a single-use dialog capability token (`commands/project.rs:126-135`), clones `(project, revision)` from the store under lock, serializes and writes in `spawn_blocking` via `persistence_ops::save_project_to_file` (`:169-186`), retains the path, clears the recovery dirty marker, marks the `RecoverySession` clean, and drops the cached VCS engine (`:194-201`).
- **Redundant work at save:** after the file is written, the shell serializes the entire project a second time (`serde_json::to_string`) only to compute a byte count (`commands/project.rs:179-183`) (F-30).
- Load: capability token → `persistence_ops::load_project_from_file` → `VcsOperations::validate_publication_gate` (fail closed) → materialize → allow linked video sources → swap into store and drop old history (`commands/project.rs:215-…`).
- Recovery: `octavius_format::RecoverySession` stored in `AppState.recovery_session`, started on project load (`commands/project.rs:244-255`), marked clean on save, taken on shutdown (`app.rs:769`).
- Autosave: the UI also persists to localStorage `acs_project_v1` (`apps/editor-ui/src/features/editor/layout/editor-storage.ts:15,119,248,350`) in addition to the native project file (F-03/F-04 in §5).

### 2.3 VCS availability

- `octavius-vcs` (228 files, 103 test files, 40,219 code lines) provides content-addressed snapshots, DAG, branch lines, semantic diff, three-way merge, milestones, transaction journal and maintenance.
- **`VCS_ENABLED = false`** at `apps/desktop/src-tauri/src/state/core.rs:44`; `ensure_vcs_engine` returns `Err("Octavius built-in VCS is disabled in this build.")` (`:629-631`). The test file states release builds keep it `false` (`tests/vcs_command_path_tests.rs:5-7`).
- Consequence: 34 registered VCS commands error out in this build (analyzer P0), and the candidate-project publication pipeline (`write_candidate` / `save_candidate_version`) has no shell callers (analyzer P0).

---

## 3. Subsystem investigations

### 3.1 Video playback and frame lifecycle

**Component IDs**

| ID | Component | Location | Role |
|---|---|---|---|
| SHELL:playback_clock | Playback clock thread | `apps/desktop/src-tauri/src/playback_clock.rs` | Samples transport at 8 ms, publishes desired frame, A/V drift policy, preroll gate |
| SHELL:transport_commands | Tauri transport commands | `apps/desktop/src-tauri/src/commands/playback.rs` | play/pause/stop/seek/step/rate/loop/tick/sync |
| SHELL:transport_state | Transport bodies on `AppState` | `apps/desktop/src-tauri/src/state/transport.rs` | Gate, engine mutation, Store mirror, audio coupling, generation bump |
| SHELL:preview_pipeline | Scheduler/ring/snapshot/render | `apps/desktop/src-tauri/src/preview_pipeline/{scheduler,ring,snapshot,render}.rs` | Newest-wins targeting, bounded delivery ring, immutable render input |
| SHELL:preview_loop | Render + delivery workers | `apps/desktop/src-tauri/src/preview_loop/{render,delivery}.rs` | Renders desired frame; selects/presents newest frame |
| SHELL:frame_stream | Frontend channel + in-flight budget | `apps/desktop/src-tauri/src/frame_stream.rs` | Tauri channel delivery, ack accounting |
| SHELL:monitor_presentation | Presentation identity/deadline/sidecar | `apps/desktop/src-tauri/src/monitor_presentation/` | Present/Drop/Hold decision, composition identity |
| SHELL:preview_surface | Native swapchain presenter | `apps/desktop/src-tauri/src/preview_surface/` | GPU→GPU native presentation |
| SHELL:preview_render | Baked-segment reader + persistent cache service | `apps/desktop/src-tauri/src/preview_render/` | Channel-A cached frames into the same ring |
| ENGINE:octavius-playback | `PlaybackEngine`, `FrameCache`, audio session | `rust/engine/crates/octavius-playback/src/{engine,frame_cache,audio_session}.rs` | Monotonic anchor transport; raster cache |
| ENGINE:octavius-preview-cache | Persistent baked preview artifacts | `rust/engine/crates/octavius-preview-cache/src/` | Content-addressed segment cache used by preview_render |
| EXPORT:decoder | FFmpeg/GStreamer frame providers | `rust/export/crates/decoder/src/` | Media decode, live windows, admission limits |
| EXPORT:renderer | Render pipeline | `rust/export/crates/renderer/src/pipeline.rs` | Evaluate → graph → GPU/CPU |
| EXPORT:gpu | wgpu executor | `rust/export/crates/gpu/src/executor/{core,passes}.rs` | Node passes, textures, optional readback |
| EXPORT:runtime | Export provider map | `rust/export/crates/runtime/src/provider_map.rs` | Per-cursor-slot decoder instances |

**Step-by-step frame lifecycle (S)**

**1. Play command.** `octavius_playback_play` (`commands/playback.rs:150`) delegates to `AppState::transport_play_checked` (`state/transport.rs:89`). Under `transport_gate` it refuses an empty timeline (`play_refusal_reason`, `transport.rs:31`), treats redundant play as a clock read (`transport.rs:107-117`), then either takes the synchronous prepared path `transport_play_prepared` (`transport.rs:208`) or arms `PlaybackPreroll` (`transport.rs:183-189`) and notifies the waker. Prepared play calls `PlaybackEngine::play` (`transport.rs:215`), dispatches `SetPlaying`/`SetPlayhead`, starts the audio session, and bumps the preview generation (`transport.rs:243`).

**2. Clock ownership.** `spawn_playback_clock` (`playback_clock.rs:332`) is started from `app.rs:639`. The loop ticks every 8 ms while playing (`playback_clock.rs:365-372`); while paused it parks on `PreviewWaker` (`run_parked_playback_clock`, `playback_clock.rs:283-305`). The clock is owned by the shell thread, but the time authority is `PlaybackEngine::TransportState`'s anchor (`rust/engine/crates/octavius-playback/src/engine.rs:54-70`): `current_playhead_ms = anchor_playhead + elapsed × rate` (`engine.rs:336-347`). Audio may temporarily become master only inside the drift policy: ±250 ms trim, ±1000 ms reseek, rate-limited recovery (`playback_clock.rs:108-167`, applied at `:497-544`).

**3. Preroll.** `run_playback_preroll` (`playback_clock.rs:169-229`) re-publishes the start frame, retargets on generation/revision moves, promotes when `preview_pipeline::preroll_frame_ready` (`ring.rs:705-719`) finds a ring frame matching generation, revision and frame window, or force-starts after `PREROLL_MAX_WAIT` (500 ms).

**4. Desired-frame publication.** Each tick samples `(playing, current_playhead, hit_end)` (`playback_clock.rs:556-571`) and calls `publish_desired_preview_frame` (`playback_clock.rs:33-54`): one lock for `PreviewConfig`, then `FrameScheduler::publish` stores only the frame index in one `AtomicU64` (`preview_pipeline/scheduler.rs:16-52`) plus a queue-delay stamp. There is no desired-frame queue: latest wins by construction. Pause-at-end flips the engine, pauses audio, bumps generation and emits `octavius://playback-ended` (`playback_clock.rs:684-708`).

**5. Render worker.** `render_worker_main` (`preview_loop/render.rs:93`) runs at the sequence-FPS deadline. It samples the scheduler (`render.rs:394-420`), computes target = desired + latency lead (`render.rs:609-643`; lead collapses after underruns), probes `FrameCache` (`render.rs:685-707`), serves the `SnapshotCache` snapshot stale-while-revalidate (`render.rs:888-940`; cache in `preview_pipeline/snapshot.rs:171-302`), tries `render_frame_fast` (`render.rs:1057`), else `render_frame_cancellable` (`render.rs:1166`).

**6. Rendering.** Shell `preview_pipeline::render_frame_cancellable` reaches `RenderPipeline::render_frame_timed` (`rust/export/crates/renderer/src/pipeline.rs:1143`). It builds a `RenderGraph` (`pipeline.rs:1263`, builder at `:1086`), then `gpu.execute_with_textures(..., readback_enabled)` (`pipeline.rs:1462`). Executor: `execute_to_textures` (`rust/export/crates/gpu/src/executor/core.rs:205-330`) validates, topologically orders nodes (`:273`), and runs `execute_node` per node (`:309-311`); render passes/blits live in `executor/passes.rs` (`run_fullscreen_pass` `:465`, `over_blend_composite` `:699`, `readback_rgba8_delivery` `:886-895`). CPU readback happens only in `readback_output_rgba8`/`readback_output_working` (`core.rs:661-699`) and `execute` (`core.rs:723-737`), through the bounded `ReadbackRing` (capacity 4, `gpu/src/readback_ring.rs:36`). It is avoided by `execute_to_texture(s)` (`core.rs:205, 621`) when `readback=false` (`core.rs:712-719`): the live render worker sets readback off while `preview_surface::active_for` is true (`preview_loop/render.rs:138, 227-230`), so the frame stays a GPU texture for native presentation. The WebGPU-canvas path requires CPU pixels and therefore pays readback.

**7. Publish to ring.** After the render, the worker checks `render_output_is_current(generation, revision)` (`render.rs:1449-1469`), constructs `FrameControl {sequence, timestamp_us, generation, revision}` (`preview_pipeline/ring.rs:40-45`; `render.rs:1587-1595`) and calls `PreviewRing::publish` (`render.rs:1602`; `ring.rs:367`).

**8. Delivery.** `delivery_worker_main` (`preview_loop/delivery.rs:198`) takes the newest ready frame (`delivery.rs:215`, `PreviewRing::take_latest` at `ring.rs:576-597`, coalescing older ones). It revalidates generation+revision against the current domain (`delivery.rs:287-325`), computes frame age from `descriptor.received_at` (`delivery.rs:330`), builds the composition identity and runs the deadline decision `decide` (`delivery.rs:350-352`; `monitor_presentation/deadline.rs:25-96`). Drop/Hold releases the slot and keeps the previous image (`delivery.rs:361-386`). Otherwise: tap copy (`delivery.rs:407`), optional native presentation `preview_surface::present` (`delivery.rs:421-474`), else `frame_stream.send_frame_with_composition` (`delivery.rs:477-479`).

**9. Frontend stream.** `octavius_preview_attach_stream` (`commands/preview_stream.rs:29-92`) fences the presentation domain, returns a `PreviewStreamBinding` (generation, revision, timebase), and kicks one still. `send_rgba_inner` (`frame_stream.rs:490`) admits against the in-flight budget (`frame_stream.rs:387`), registers the frame in the presentation sidecar, and sends the Tauri channel message. The frontend fetches, uploads via WebGPU, then calls `octavius_preview_fetched` (`preview_stream.rs:132`) and `octavius_preview_ack` (`preview_stream.rs:147`) → `acknowledge_on_state` (`preview_stream.rs:172`) → `note_ack` (`frame_stream.rs:289`).

**10. Seek/step/pause.** `octavius_playback_seek` (`commands/playback.rs:178`) → `transport_seek_with_origin` (`state/transport.rs:395`): `PlaybackEngine::seek` pauses and clamps (`engine.rs:238-246`), optionally re-plays at the landed position (`transport.rs:409-414`), mirrors the Store, re-cursors audio, clears the armed preroll (`transport.rs:461`), then `bump_preview_generation` (`transport.rs:462` → `state/core.rs:754`, `:809`). That cancels the live token, fences the sidecar, cancels obsolete still jobs (`core.rs:775-791`) and wakes workers. `octavius_playback_tick` (`commands/playback.rs:230`) and `octavius_playback_sync_from_store` (`:238`) are the manual alternatives to the clock thread; both mirror into the Store (`transport.rs:611-669`).

**11. Still / scrub path.** `octavius_render_frame` (`commands/preview.rs:545-618`) allocates identity via `begin_still_request` (`:563`), submits to `render_scheduler` (`:573`), and runs `render_frame_with_cancel` (`state/render.rs:289`) under a 45 s IPC budget (`preview.rs:600`). `octavius_evaluate_scene` / `_at_playhead` (`preview.rs:246-262`) are pure evaluation commands, not render paths.

**Can old frames arrive after a seek?**

*Cannot become the newest presentation frame (S):*
- Ring publish rejects `StaleGeneration` and same-era `StaleRevision` at the final publication gate (`preview_pipeline/ring.rs:464-510`).
- Delivery drops frames whose generation or revision no longer matches before any sink (`preview_loop/delivery.rs:294-325`).
- The live render worker discards a completed render when the era moved (`preview_loop/render.rs:1449`); the cache-hit path checks `FrameScheduler::is_current` (`render.rs:709`; `scheduler.rs:50-52`).
- The baked-segment reader stamps generation at decode time and refuses to publish under a newer identity (`preview_render/reader.rs:260-263`, `:323-352`).
- In-flight live work is cooperatively cancelled at stage boundaries when the generation bumps (`state/core.rs:775-791`).

*Can still be in transit / must be filtered later:*
- A frame already sitting in the ring before the seek is not purged; `take_latest` serves it, and only the delivery identity check rejects it. If it is the only ready frame, it is consumed and dropped, never presented.
- A frame already sent over the Tauri channel can still be in the WebView queue. Native rejects it on ack (`preview_stream.rs:172-213`), and the frontend ORPV v2 admission gate is named as the final defence (`delivery.rs:283-286`). The React-side gate was not traced → **U**.
- Decoder-internal buffered frames from before a seek are discarded by the streaming provider's drop-late loop (`streaming/windows.rs:381-400`) and by window repositioning; this is per-cursor, not global.

**Queue bounds and backpressure (S)**

| Bound | Value | Location |
|---|---|---|
| Preview ring slots | 4 default, hard max 8 | `preview_pipeline/ring.rs:12-15` |
| Delivery in-flight gate | 4 MiB; single-frame absolute 64 MiB | `preview_loop/delivery.rs:10-12` |
| FrameStream soft / hard in-flight | 64 MiB / 256 MiB; 64 MiB forgiveness | `frame_stream.rs:75-89` |
| Presentation sidecar | 12 entries, 3 s TTL, 32 ack history | `monitor_presentation/sidecar.rs:10-12` |
| Raster `FrameCache` | 60 frames and 128 MiB | `octavius-playback/src/frame_cache.rs:273-290` |
| Readback ring | 4 slots | `gpu/src/readback_ring.rs:36` |
| Decoder prefetch per window | 8 frames | `decoder/src/streaming/types.rs:14` |
| Live windows per provider | adaptive 1–4 | `streaming/types.rs:494-534` |
| Global live windows | 16 / 8 / 4 by pressure tier | `streaming/types.rs:549-558` |
| Preview snapshot budget | 8 s | `preview_pipeline/snapshot.rs:11` |
| Render IPC budget | 45 s | `commands/preview.rs:600` |

Backpressure is newest-wins at the ring, in-flight-byte gating at delivery and at the FrameStream, and typed `CAPACITY_EXHAUSTED` deferral at the decoder instead of cursor eviction (`streaming/windows.rs:675-700`, `streaming/process.rs:225-243`).

**Duplicate decode/upload paths proven from code**

1. **Live preview decode** via `MediaProviderCache` providers (`apps/desktop/src-tauri/src/media_providers.rs`) using `ner_decoder::StreamingVideoProvider`.
2. **Baked-segment preview decode** via `SegmentSequentialReader`, explicitly "its own ffmpeg child" (`preview_render/reader.rs:1-43`, `:113-118`), publishing into the same ring.
3. **Export decode** via `runtime/src/provider_map.rs:129-140`: one provider instance per cursor slot from `AssetStore::open_provider`, independent of preview's provider cache. Preview and export decode the same media independently; concurrent operation is **I**, separate instances are **S**.
4. **Upload round trip when streaming to the canvas**: GPU texture → CPU readback (`gpu/executor/core.rs:661-699`) → Tauri channel → JS WebGPU upload. The native surface path avoids it (`delivery.rs:421-474`).

**Classification summary:** all file:line claims above are **S**; anchor continuity/pause/loop and admission tests are **T** (`octavius-playback/src/engine.rs:369-876`; `preview_loop/delivery.rs:584-602`; `decoder/src/streaming/tests.rs:6-16`; `frame_cache.rs:750-768`); concurrent preview+export decoding and perceptual audio-master effect are **I**; the frontend ORPV v2 gate and end-to-end dropped-frame counts are **U**.

### 3.2 Media ingestion and Media-Panel → Timeline lineage

**Component IDs**

| ID | Component | Location |
|---|---|---|
| SHELL:probe_media | `octavius_probe_media` | `apps/desktop/src-tauri/src/commands/media.rs:141` |
| SHELL:pick_media | `octavius_pick_media` | `commands/media.rs:220` |
| SHELL:assets_init | `octavius_assets_init` | `commands/media.rs:241` |
| SHELL:import_media | `octavius_import_media` | `commands/media.rs:640` |
| SHELL:ingest_blob | start/chunk/abort/finish | `commands/media.rs:742,794,817,879` |
| SHELL:extract_audio | `octavius_extract_audio` | `commands/media.rs:1007` |
| SHELL:drop_media | `octavius_drop_media` | `commands/media.rs:1307` |
| SHELL:dispatch | `octavius_dispatch` | `commands/dispatch.rs:164` |
| SHELL:state | `AppState` (store, slots, caches) | `state/core.rs` |
| SHELL:provider_cache | `MediaProviderCache` | `media_providers/cache.rs:80` |
| ENGINE:asset_store | `asset_store` | `rust/engine/crates/octavius-app/src/asset_store.rs` |
| ENGINE:media_ops | `media_ops` | `rust/engine/crates/octavius-app/src/media_ops.rs` |
| ENGINE:timeline_ops | `commit_external_drop` | `rust/engine/crates/octavius-app/src/timeline_ops/drop.rs:395` |
| CORE:media_probe | `probe_file`, `probe_to_record_with_metadata` | `rust/engine/crates/octavius-media/src/media_probe.rs:69,447` |
| CORE:reducer | `Store::dispatch` / core reducer | `rust/engine/crates/octavius-app/src/dispatch.rs:116`, `octavius-core/src/reducer/reduce.rs` |
| UI:upload-store | upload/timeline helpers | `apps/editor-ui/src/store/upload-store.ts` |
| UI:project-panel | Media Panel | `apps/editor-ui/src/features/editor/panels/project-panel.tsx` |
| UI:timeline | drop target | `apps/editor-ui/src/features/editor/timeline/timeline.tsx` |
| UI:drag-contract | drag payload schema | `apps/editor-ui/src/components/shared/media-drop-contract.ts` |
| UI:dispatch-facade | local + native dispatch | `apps/editor-ui/src/features/editor/bridge/dispatch-facade.ts` |
| UI:media-client | IPC client | `.../bridge/native-media-client.ts` |
| UI:native-ingest | chunked upload | `.../bridge/native-ingest.ts` |
| UI:waveform | waveform rendering | `.../timeline/items/audio-waveform.tsx` |

All commands are registered in `apps/desktop/src-tauri/src/app.rs:76-108` (S).

**Stage 1 — Import commands and engine call chains (S)**

| Command | Signature (input → output) | Direct callees |
|---|---|---|
| `octavius_probe_media` | `path: String` → `ProbeResult` | `spawn_blocking(probe_media_blocking)` → `octavius_media::media_hash::sha256_of_file` + `octavius_media::media_probe::probe_file` (`media.rs:164-209`) |
| `octavius_pick_media` | `()` → `Option<String>` | `rfd::FileDialog` filtered from `ner_decoder::formats` (`media.rs:220-232`) |
| `octavius_import_media` | `(path: String)` → `Result<ImportResult, String>` | `lock_media_slot` → `is_large_video`? `prepare_linked_video_import` : `project_ingest_source_timed` → `import_stored_media_as_timed` (`media.rs:640-697`) |
| `octavius_ingest_blob_start` | `file_name: String` → `Result<String, String>` (upload id) | `blob_upload_start` stages `<uuid>.part` under OS temp `octavius-uploads` (`media.rs:719-744`) |
| `octavius_ingest_blob_chunk` | `(upload_id, chunk_base64)` → `Result<u64, String>` | base64 decode → `blob_upload_chunk` appends under the `blob_uploads` mutex; 2 GiB cap (`media.rs:751-803`, cap `models.rs:140`) |
| `octavius_ingest_blob_abort` | `upload_id` → `Result<bool, String>` | removes staging file (`media.rs:806-819`) |
| `octavius_ingest_blob_finish` | `upload_id` → `Result<ImportResult, String>` | `blob_upload_finish` (`ingest_media_file_as`) then `import_stored_media_as` (`media.rs:879-923`) |
| `octavius_extract_audio` | `(path, in_ms: Option<f64>, out_ms)` → `Result<ImportResult, String>` | fingerprint dedupe against `Project.media_assets`; `ner_decoder::find_ffmpeg` → ffmpeg `pcm_s16le/48k/2ch` WAV staging; `publish_staged_file_timed`; `import_stored_media_as_with_cancel`; writes `probe.extracted_from` (`media.rs:1007-1293`) |
| `octavius_drop_media` | `intent: serde_json::Value` → `Result<DropMediaResult, String>` | `DropIntent` → `octavius_app::timeline_ops::commit_external_drop` under store lock → `invalidate_render_caches` → `emit_project_changed` (`media.rs:1307-1342`) |

**Managed import chain (S):** `project_ingest_source_timed` (`media.rs:348`) → `ingest_media_file_as_timed(base, project_id, project_name, source, file_name)` → `(StoredAsset { path, hash, size_bytes, source_name }, IngestTiming)` (`asset_store.rs:281-387`). Ingest is a single streaming pass that copies and SHA-256-hashes simultaneously (`asset_store.rs:188-232`), publishes to `<base>/project-<id>/assets/<hash16>.<ext>` (`asset_store.rs:126-160`), and dedupes/restages after integrity-checking the destination. Then `prepare_import_with_provenance_timed` (`media_ops.rs:246`) → `prepare_media_import` (`media_ops.rs:268`) → `octavius_media::media_probe::probe_to_record_with_metadata` with the precomputed hash (`media_ops.rs:313`) → `PreparedMediaImport` (id, name, kind, duration_ms, width/height/fps, vfr, `StoredMediaProbeV1`, hash, size, path, `StorageMode`). `register_prepared_media` (`media.rs:471`) holds the store lock only for `commit_import_as` (`media_ops.rs:161`), which dispatches `add_media_asset` through the Rust reducer, invalidates render caches, and calls `sync_project_assets()` (`media.rs:485-543`).

Large video (≥ 2 GiB, video extension) is **linked** instead of copied: `prepare_linked_video_import` sets `StorageMode::Linked`, no hash, and the shell grants the asset-protocol scope for that file (`media.rs:665-683`; constants `models.rs:140-150`).

`octavius_drop_media` is **not called by the editor UI**. Grep over `apps/editor-ui` finds only a comment (`project-panel.tsx:325`); graft callers of `commit_external_drop` show it is reached from `octavius_drop_media`, `octavius_clipping_import` (`commands/clipping_import.rs:127`) and `octavius_browser_add_to_timeline` (`commands/browser_cmd/research_acquisition.rs:849`). Whether any external client invokes the IPC at runtime is **U**.

**Stage 2 — After import**

- **Identity (S):** `MediaAsset.id` is a fresh `uuid::Uuid::new_v4()` per import (`media_ops.rs:285`); `asset_ref = Some(id)` (`media_ops.rs:417`). The content-addressed file path and `content_hash` identify bytes. `ImportResult.id` becomes `UploadedFile.id` in the UI (`upload-store.ts:1304`, `1324`).
- **Registry (S):** the durable registry is `Project.media_assets: Vec<MediaAsset>` (`octavius-core/src/model.rs:1257`). `octavius_media::AssetRegistry` (`registry.rs:87`) has no indexed callers (graft) and is not used by the import path.
- **Storage (S):** project-owned assets dir under Tauri `app_data_dir()/projects` (`media.rs:241-262`), content-addressed; linked videos stay external. `sync_project_assets` repoints `MediaProviderCache` (`state/core.rs:1112-1127`).
- **Metadata extraction (S):** ffprobe/header parse happens synchronously inside the import worker before registration (`media_ops.rs:313`). The result is written twice into `MediaAsset`: flattened `duration/width/height/fps` and `probe` JSON (`media_ops.rs:396-432`; model fields `model.rs:1118-1145`).
- **Thumbnails (S):** no production caller of `octavius_media::media_thumb::extract_thumbnail` (`media_thumb.rs:19`); no `octavius_extract_thumbnail` command or frontend invoke exists. The panel grid renders a live `<video src={file.objectUrl}>` (`project-panel.tsx:556-559`). The feature is effectively dead code; its intent is **U**.
- **Waveforms (S):** not generated at import. Demand-driven when `AudioWaveform` renders: `octavius_audio_waveform_peaks` (`commands/audio.rs:1116`) decodes a bounded window on `spawn_blocking` (`audio.rs:1181-1207`) and caches a fine envelope in `AppState.waveform_peaks` keyed by canonical path + size + mtime + analysis version (`audio.rs:1097-1106`, `state/core.rs:100-108`). The older `octavius_audio_waveform_bytes` (`audio.rs:1042`) is the base64-WAV fallback.
- **Sync vs background (S):** import/probe/blob-finish/audio-extract run in `spawn_blocking` and are awaited by the caller; the UI's audio-companion extraction is deliberately backgrounded (`upload-store.ts:860`); waveform decode is backgrounded inside an async command.

**Stage 3 — Frontend upload store (S)**

`handleFileUpload(files: File[]) → Promise<UploadReport>` (`upload-store.ts:1251-1423`):

1. If the file has an on-disk path (native picker builds `{path, name} as File`, `project-panel.tsx:804-809`), call `nativeMediaClient.importMedia(directPath)` → `octavius_import_media` (`native-media-client.ts:169-170`).
2. Otherwise stream the `Blob` through `streamFileToNativeStorage` (`native-ingest.ts:45-110`): 1 MiB slices (`NATIVE_INGEST_CHUNK_BYTES`, line 27) base64-encoded, `ingestBlobStart` → loop `ingestBlobChunk` → `ingestBlobFinish`; any failure calls `ingestBlobAbort` and rethrows.
3. Build `UploadedFile` and `MediaAsset` from the returned `NativeImportResult` (`upload-store.ts:1323-1372`), then dispatch `ADD_MEDIA_ASSET` and `ADD_UPLOAD` (`upload-store.ts:1373,1396`).
4. Completion is learned by awaiting the invoke promise; there is no progress event surfaced (`onProgress` is never passed) and no import-complete event. `octavius://project-changed` drives the separate native revision mirror.

`octavius_assets_init` is called at boot after project hydration (`editor.tsx:164-186`).

**Stage 4 — Media Panel → Timeline**

- **Drag initiation (S):** `AssetListItem.handlePointerDown` / `AssetGridItem` build the payload with `buildDragPayload(file)` and call `beginPointerMediaDrag(e, payload, "project")` (`project-panel.tsx:411-414,521-524`). This is pointer-based, not HTML5 `draggable`. Payload: `{id, kind:"media", mediaType, type, src, name, duration, durationMs, sourceInMs, sourceOutMs, width, height, color, nativePath, details, metadata, display}` (`project-panel.tsx:310-383`); schema `MediaDragPayload` (`media-drop-contract.ts:4-33`), MIME `application/x-octavius-media` (line 1).
- **Drop handler (S):** the timeline registers as a pointer target (`timeline.tsx:675-688`); `dispatchPointerMediaEvent` synthesizes a `DragEvent` (`timeline.tsx:625-644`) and calls `handleDrop` (`timeline.tsx:497-524`) → `prepareMediaDrop` (`timeline-media-drop.ts:50-239`, resolves destination, validates type vs lane, builds a `mockUpload`, drop time) → `placeMediaDrop` (`upload-store.ts:1104-1167`).
- **Clip creation (S):** `addFileToTimeline` (`upload-store.ts:368-778`) creates the `Clip` (assetId, display from/to, trim, details.src/nativePath, metadata), chooses/creates the track, dispatches `ADD_TRACK` + `ADD_CLIP` as one ordered native batch (`upload-store.ts:694-706`), then locally extends sequence duration (`upload-store.ts:738-773`).
- **Undo/dirty (S):** every content command goes through `dispatchEditorCommand` → local optimistic reducer (`skipHistory` forced under authority, `dispatch-facade.ts:259-268`) + `octavius_dispatch`; Rust history is the only undo authority, and dirty is `current_revision != saved_revision` (`commands/vcs.rs:114-115`).
- **Preview invalidation (S):** import does a hard `invalidate_render_caches` (`media.rs:528`); timeline dispatch calls `note_preview_content_edit` for render-relevant slices (`commands/dispatch.rs:243-256`); the seek/reveal after placement drives transport (`upload-store.ts:711-725`).
- **Authoritative store (S):** Rust is the sole writer in the packaged app (`bridge/native-authority.ts:20-23`); the TS store is an optimistic preview that React renders from. The Media Panel itself reads the TS `uploads` array (`project-panel.tsx:755,780`), so the panel's displayed truth is the mirror, reconciled from Rust on hydrate/decline.

**Stage 5 — Video vs audio vs image**

- Import is one command for all kinds; `kind` is extension-derived (`media_ops.rs:82-90`), with image probing via the still header path and video/audio via ffprobe (S).
- Placement differs (S): video → `addVideoWithAudioExtraction` (`upload-store.ts:786-1087`) which first places a video clip, mutes it (`volume: 0`, lines 971-974), extracts a companion WAV (native `octavius_extract_audio` preferred, web `extractAudioOnly` fallback), creates an audio track paired by `pairedTrackId`, adds the audio clip, and calls `linkClips([video, audio])` (lines 1029-1078) → **linked clips**, not separate. Audio/image → a single clip via `addFileToTimeline` (`upload-store.ts:1149-1156`).
- Decoding is **not** independently per clip by default: GStreamer frame-provider cursors are allocated per source and shared unless clips can be live simultaneously or a transition joins them (`media_providers/slots.rs:82-112`, `media_providers/cache.rs:90-117`). Audio is decoded separately by the mixer, the ffmpeg extraction, and the waveform path (S).

**Duplication findings (proven)**

1. **Metadata stored twice per asset (S):** flattened `duration/width/height/fps` plus the same values inside `probe: StoredMediaProbeV1` (`media_ops.rs:396-432`).
2. **Two library inventories (S):** `Project.uploads` and `Project.media_assets` (`model.rs:1253,1257`) both hold the same import; TS mirrors both (`uploads`, `mediaAssets`) and both are persisted. The panel lists `uploads`; AI tools read `mediaAssets`/native rows.
3. **Two persistence stores (S):** localStorage autosave `acs_project_v1` (`layout/editor-storage.ts:15,119,248,350`) and the explicit native project file (`commands/project.rs:169-207`). Both serialize uploads and media assets.
4. **Redundant probing on the panel (S):** every upload-set change triggers `findMissingUploads`, which probes each row; `octavius_probe_media` re-runs ffprobe **and re-hashes the whole file** (`project-panel.tsx:957-975`; `media.rs:174-175`) even though `content_hash` already exists and import just probed it. The hash result is discarded by this caller.
5. **Duplicate library rows for identical bytes (S/I):** ingest dedupes the file path, but each import mints a new UUID, and the reducer dedupes only by id (`reduce.rs:858-888`), so importing the same file twice yields two rows sharing one stored file. User-visible duplication is **I**.
6. **Extra native undo entries per import (S chain, I count):** `octavius_import_media` itself dispatches `ADD_MEDIA_ASSET` (`media_ops.rs:434`), then the UI mirrors `ADD_MEDIA_ASSET` and `ADD_UPLOAD` as separate unbatched `octavius_dispatch` calls (`upload-store.ts:1373,1396`); both are undoable (`command_registry.rs:331,340`) and `AddMediaAsset` always returns `true` (`reduce.rs:883-887`), so each pushes history (`dispatch.rs:196-223`).
7. **Audio decoded more than once per A/V import (S):** ffmpeg decodes the source to WAV (`media.rs:1167-1199`), the waveform path decodes that WAV (`audio.rs:1181-1207`), and the mixer decodes it for playback; the web fallback can additionally decode the original in JS (`upload-store.ts:912-959`).
8. **Waveform cached in three layers (S):** Rust fine envelope (`state/core.rs:100-108`), frontend native-peaks LRU of 128 (`audio-waveform.tsx:109-111`), and frontend `AudioData` LRU for the web fallback (`audio-waveform.tsx:71`).
9. **Probe metadata overwritten for extracted audio (S):** `octavius_extract_audio` replaces `MediaAsset.probe` with `{"extracted_from": …}` (`media.rs:1269-1286`), discarding the `StoredMediaProbeV1` written at commit.

**Import → timeline sequence**

1. User picks/drops a file; native picker returns a path (S).
2. `handleFileUpload` → `octavius_import_media` (path) or `octavius_ingest_blob_*` (File) (S).
3. Shell acquires the media slot; copies+hashes into content-addressed project storage (or links a large video) (S).
4. `prepare_import` probes the stored copy with the known hash; `commit_import_as` dispatches `ADD_MEDIA_ASSET` into the Rust store (S).
5. Shell syncs asset storage, invalidates render caches; `ImportResult` returns (S).
6. UI mirrors `ADD_MEDIA_ASSET` + `ADD_UPLOAD` into TS and Rust stores; panel row appears (S).
7. Drag from panel builds a `MediaDragPayload`; pointer session targets the timeline (S).
8. Drop resolves track/time, builds a `mockUpload`, calls `placeMediaDrop` (S).
9. Video: video clip `ADD_TRACK`+`ADD_CLIP` (batched) → background audio extraction → WAV asset registration → paired audio track/clip → `LINK_CLIPS` (S).
10. Rust reducer applies each command, bumps revision, emits `octavius://project-changed`; TS mirror renders the result (S).
11. Subsequent renders open frame providers per source and waveform windows on demand (S).

### 3.3 Export pipeline and codecs

**Path corrections made during investigation:** `rust/export/crates/evaluation/src/evaluator.rs` does not exist (effect evaluation is `evaluation/src/effect_eval/evaluator.rs`); `rust/export/crates/evaluation/src/pipeline.rs` does not exist (`render_text` is `evaluation/src/text_renderer/pipeline.rs`).

**Component IDs**

| ID | Crate / owner | Role |
|---|---|---|
| EXPORT:runtime | `rust/export/crates/runtime` | `run_export_job`, job/service lifecycle, bake |
| EXPORT:snapshot | `snapshot` + `octavius-playback` projections | `ExportSnapshot` / `ProjectState` construction and validation |
| EXPORT:preflight | `preflight` | capability/structure gating, backend analysis |
| EXPORT:evaluation | `evaluation` | clip/effect/keyframe/transition/text evaluation |
| EXPORT:graph | `render-graph` | `RenderGraph` builder + validation |
| EXPORT:renderer | `renderer` | pipeline orchestration, canonical bridge, CPU compositor |
| EXPORT:gpu | `gpu` | wgpu executor, passes, FP16 path, texture pools |
| EXPORT:encoder | `encoder` | legacy Rust RGBA→YUV encoder (not on runtime path) |
| EXPORT:muxer | `muxer` | ffmpeg process, profiles, streaming/muxing |
| EXPORT:audio | `audio` | streaming mix, racks, master limiter |
| EXPORT:pressure | `protocol::resource_pressure` | pressure tiers and admission |
| EXPORT:shell | `apps/desktop/src-tauri/src/commands/export.rs` | Tauri commands, queue, worker, save |
| EXPORT:ui | `apps/editor-ui/src/features/editor/{export-workspace,render}` | export panel and IPC adapters |

**Ordered stages**

| Stage | Input | Output | file:line | Copies / conversions | Queue / wait | Class |
|---|---|---|---|---|---|---|
| UI submit | `ExportConfiguration` + source meta | IPC args | `export-client.ts` L124-164, L183-185; `tauri-export-adapter.ts` L139-155 | config mirrored into flat args | IPC round-trip | S |
| Freeze revision | live `Project` | frozen `Project` clone | `export.rs` L1059-1063; `export_manager.rs` L97-104 | full project clone | waits for store lock | S |
| Queue | frozen project + `ExportRequest` | FIFO `ExportJob` | `export.rs` L1084-1120; `export_manager.rs` L114-129 | request cloned at claim | FIFO behind running job | S |
| Claim + project | frozen `Project` | `ProjectState` + `ExportSnapshot` | `export.rs` L1132-1139, L1163-1164; `projection.rs` L322; `audio_export.rs` L208-282 | **same project projected twice**; transitions dropped in snapshot (`audio_export.rs` L264) | one worker thread (`export.rs` L1127) | S |
| Window resolve | project + marks/range | `(start_frame,end_frame,total)` | `export.rs` L1185-1192, L619-665 | µs→frames rational math | none | S |
| Preflight | snapshot + project | blocking/warning lists | `pipeline.rs` L252-330; `preflight/src/lib.rs` L103-332 | two validators over the same revision | none | S |
| Assets/providers | snapshot + project | `AssetStore`, provider map | `pipeline.rs` L332-344, L658-731; `provider_map.rs` | per-clip cursor, not per-file | decoder open waits | S |
| Audio mix | `ExportSnapshot` | raw f32le temp file | `pipeline.rs` L350-500; `audio/src/lib.rs` L2233-2562 | decode→resample→mix→rack→limiter→LE bytes | window loop; bounded by pressure | S |
| Evaluate | `ProjectState` + `time_ms` | `EvaluatedFrame` | `pipeline.rs` L837-852; `evaluation/src/lib.rs` L146-219, L225-423; `clip_eval.rs` L34-469 | no pixel conversion; ms math | index build once per job | S |
| Build graph | `EvaluatedFrame` | `RenderGraph` | `renderer/src/pipeline.rs` L1263-1294; `render-graph/src/builder.rs` L56-433 | rebuilt every frame | none | S |
| GPU execute | graph | per-node textures | `gpu/src/executor/core.rs` L205-394; `fp16.rs` L1348 | intermediate textures pooled (`core.rs` L353-392) | one batched submit (`core.rs` L267-341) | S |
| Readback / boundary | output texture | RGBA8 bytes | `core.rs` L701-721; `passes.rs` L898-1081; `renderer/src/pipeline.rs` L783-797; `fp16.rs` L91-146 | FP16→sRGB straight only in quality profile | map/poll wait, 10 s cap (`passes.rs` L988-1020) | S |
| Canonical frame | `RenderedFrame` | `CanonicalFrame` + PTS | `renderer/src/frame.rs` L72-86; `pipeline.rs` L911-919 | only if descriptor is not renderer RGBA8 | none | S,T |
| Encode/mux | tight RGBA8 | container/sequence | `muxer/src/lib.rs` L721-797, L813-831; `profiles.rs` L1294-1365 | ffmpeg RGB→YUV + metadata | OS pipe backpressure | S |
| Finish/validate | work file | validated work file | `pipeline.rs` L966-1084; `validate.rs` L78-183, L526 | probe + decode one frame | ffmpeg exit wait | S |
| Save | work file | user destination | `export.rs` L1375-1405, L51-74 | **full second file copy** | native dialog wait | S |

**1. Runtime entry, job ownership, snapshot.** `run_export_job` (`pipeline.rs` L189-1120) is one sequential async loop, not a worker pool. A job owns: `PipelineInput` (snapshot, `ProjectState`, settings, optional config, assets dir, output path, matte provider) L44-60; per-job evaluation engine and index revision L512-515; font store built on `spawn_blocking` L537-549; `RenderPipeline` L602-619; provider map L666; muxer/streams L738-813. Cancellation is a `CancellationToken` checked at frame boundaries (L817), in the audio callback (L417), and after audio (L498). `FrameContext.cancellation` is freshly created and never linked to the job token (`pipeline.rs` L846) — mid-frame evaluation cancellation is therefore **I**, not wired. `JobManager` (`job.rs` L22-99) owns at most one `(job_id, token)`; `ExportService` (`service.rs` L55, L98-134, L139-165, L170-178) owns a jobs map and is single-flight; Tauri uses neither, but `ExportManager` (`octavius-app/src/export_manager.rs`) plus `run_export_job` directly (`export.rs` L1265). `job.rs` is compiled only for tests in the library (`runtime/src/lib.rs` L45-50) and in the legacy binary (`main.rs` L11).

Snapshotting: Tauri freezes one `Project` clone, then builds **two** representations: `project_to_state` (`projection.rs` L322-601) for rendering and `project_to_audio_snapshot` (`audio_export.rs` L208-282) for audio/preflight, the latter with `transitions: Vec::new()` (L264). The snapshot crate's alternative `ProjectState::from_snapshot` (`project_state.rs` L211-372) is used only by bake (`bake_job.rs` L229); `process_snapshot` (`snapshot/src/lib.rs` L14-16) and `normalize_snapshot` (`normalize.rs` L3-27) have no callers. Bake (`bake_job.rs` L22-73, L206-317) is a parallel export loop: pruned snapshot → `EvaluationEngine::evaluate` → `RenderPipeline::render_frame` → ProRes 4444 stream (L255-263); it has no cancellation token and duplicates the promotion logic (L80-99).

**2. Evaluation: time → frame.** For output frame `i`, `time_ms = (start_frame + i) * fps_den * 1000 / fps_num` (`pipeline.rs` L135-139, L837). `evaluate_indexed` uses a revision-keyed interval index (`evaluation/src/lib.rs` L146-219) returning a candidate superset; each candidate still goes through `evaluate_clip` (`clip_eval.rs` L34-469), so indexed and full-scan paths share the same evaluator. Clip selection: in-range or transition presentation window (`clip_eval.rs` L41-89), hidden visual tracks dropped (L152-156), then transform/compositing/crop/typography/masks. Keyframe time is display-relative, deliberately without `trim.from` (`clip_eval.rs` L160-179). Effect evaluation filters enabled `VideoPixel` effects and calls `evaluate_effect_timed` (`clip_eval.rs` L244-269; `effect_eval/evaluator.rs` L34-243). Keyframe sampling and source-time integration are in `keyframe_eval.rs` (`sample_track` L69-80; source-time L339-365, L420-446). Transitions are applied afterwards by `evaluate_transitions` (`transition_eval.rs` L492-762). Text is rasterized by `render_text` (`text_renderer/pipeline.rs` L25-731): Skia backend by default, legacy painter as fallback (L106-127).

**3. Rendering / GPU.** `RenderPipeline::render_frame_timed` (`renderer/src/pipeline.rs` L1143-1659) builds a graph per frame, then executes on GPU (L1242-1561) or falls back to the CPU compositor (L1626-1658). The FP16 quality profile has no CPU fallback (L1226-1238, L1615-1624). The executor (`gpu/src/executor/core.rs` L205-394) topologically sorts nodes, executes into an `outputs` map, and recycles textures into a pooled allocator. Passes are recorded into one encoder and submitted once per frame (`core.rs` L267-341); readback flushes that batch first (`passes.rs` L919-921). Working formats: RGBA8 sRGB for fast, linear premultiplied RGBA16F for quality (`render-graph/src/types.rs` L21-47). Readback points: executor readback (`core.rs` L701-721), FP16 delivery boundary (`renderer/src/pipeline.rs` L783-797), plus forensic-only readbacks per Transform/Composite node (`core.rs` L1167-1183, L1241-1249).

**4. Encoding / muxing / audio.** The runtime encoder boundary is **tight RGBA8** (sRGB, straight alpha, full range, Rec.709): `rendered_frame_into_canonical_at` (`frame.rs` L72-86) attaches PTS, then `write_frame` enforces exact length (`muxer/src/lib.rs` L813-831). The muxer spawns ffmpeg with `-f rawvideo -pix_fmt rgba` (L742-753) and pipes frames to stdin. Color conversion to YUV happens inside ffmpeg (`profiles.rs` L1307-1318: `-pix_fmt` per codec, `-sws_flags area`), with metadata from config (`rate_control.rs` L224-239) and `-color_range pc` (`profiles.rs` L1355-1361). `ner_encoder`'s Rust YUV conversion (`encoder/src/convert.rs` L97-184) and buffering encoder (`encoder/src/lib.rs` L28-107) are used only by the legacy `octavius-playback` export chain, which has no non-test callers. Audio: `render_audio_streaming` builds per-clip voices, per-track racks, sums tracks deterministically and runs the master true-peak limiter (`audio/src/lib.rs` L2233-2562; limiter L2437-2443), writing interleaved f32 windows to a caller-owned raw file (`pipeline.rs` L401-427). The muxer adds it as a second ffmpeg input (`muxer/src/lib.rs` L702-719, `AudioSource` L97-107). Whole-timeline `render_audio` (L1747) is now test-only.

**5. Resource pressure.** Tiers are `Normal/Elevated/Critical` (`resource_pressure.rs` L139-144), latched from accounting and machine headroom (`current_pressure_tier` L713-715; admission L771-824). Export consumes them at: audio window size (`pipeline.rs` L414-416; `audio` L384-393), GPU texture-pool budget (`gpu/executor/core.rs` L357-362, L399-404; `types.rs` L457-472), held-media budget (`media.rs` L672-677), renderer frame cache (`renderer/src/types.rs` L526-540), and decoder live-window limits (`decoder/src/streaming/windows.rs` L110-119; `video_provider.rs` L571).

**6. Preflight.** `PreflightChecker` runs `check_snapshot` (structural validation + effect/blend/mask/typography capabilities, `preflight/src/lib.rs` L103-272) and `check_project` (effects and transitions, L274-332). Blocking issues abort before rendering (`pipeline.rs` L288-290), warnings are logged. A separate transition gate runs next (`pipeline.rs` L302-329), then the backend analyzer chooses GPU/hybrid/CPU (L559-599), and missing in-range media blocks after provider construction (L701-731).

**7. Tauri commands and UI.** Registered commands: `octavius_export_start/_capabilities/_status/_cancel/_clear/_save` (`app.rs` L279-284). `octavius_export_start` (L819-858) delegates to `queue_native_export` (L860-1122): parse/validate format, canonical config wins (L986-1002), freeze project (L1063), enqueue (L1107-1113), spawn worker if idle (L1114-1120). The worker (L1126-1324) claims FIFO, builds both projections, watches cancellation via the progress callback (WorkerSink, L743-811), runs the pipeline under `block_on` (L1265-1267) and emits exactly one `octavius://export-done` (L1317-1322). The UI has **two live adapters** to this command: `export-workspace/export-client.ts` L183-185 (used by `use-export-workspace.ts` L247-272) and `render/tauri-export-adapter.ts` L139-155 (used by `use-download-state.ts` L78). Save is `octavius_export_save` (`export.rs` L1375-1405), invoked from `download-progress-modal.tsx` L52-58.

**Proven redundancies**

1. **Two full export loops**: `pipeline.rs` L189-1120 (production) and `job.rs` L205-1601 (legacy; test-only in the library via `lib.rs` L45-50, legacy binary via `main.rs` L11; parity harness drives both).
2. **Two projections of one frozen project per job**: `project_to_state` and `project_to_audio_snapshot` (`export.rs` L1163-1164), with the snapshot deliberately lacking transitions (`audio_export.rs` L264).
3. **Two job managers**: `ExportManager` (Tauri, used) vs `ExportService` (`service.rs` L55-178; callers only tests) and `JobManager` (`job.rs` L22-99).
4. **Duplicated snapshot validators**: `snapshot/src/validate.rs` L1-60+ and `preflight/src/validator.rs` L1-119 both implement `ValidationError` + `validate_snapshot`; both are compiled and used on different paths.
5. **Duplicated promotion**: `validate::promote_output` (`validate.rs` L526-560) vs `bake_job::promote_bake_output` (`bake_job.rs` L75-99), explicitly documented as a copy.
6. **Duplicated export implementation in bake**: `bake_job.rs` L206-317 repeats eval→render→canonical→pipe from `pipeline.rs` L815-964.
7. **Transition overlap recomputed**: in `evaluate_clip` (`clip_eval.rs` L71), again in `evaluate_transitions` (`transition_eval.rs` L570), and again in `get_adjusted_display_to`/`get_adjusted_trim_from` (L767-803).
8. **Diagnostic double work**: with `export_diag` on, the graph is built once for tracing (`pipeline.rs` L854) and rebuilt for rendering (L1263); forensic capture adds per-node readbacks (`gpu/executor/core.rs` L1167-1183, L1241-1249) and a full CPU reference render of the same frame (`renderer/src/pipeline.rs` L1580-1592).
9. **Two text painters**: Skia and legacy paths in `text_renderer/pipeline.rs` L106-127 (branch, not both per frame).
10. **Two UI IPC adapters** to `octavius_export_start`: `export-client.ts` L184 and `tauri-export-adapter.ts` L139, both imported by live code.
11. **Second full file copy on save**: pipeline promotes temp→work file (`validate.rs` L526), then `promote_export_file` copies work file→destination (`export.rs` L51-74).
12. **Legacy encoder path**: `ner_encoder::VideoEncoder` buffers all frames (`encoder/src/lib.rs` L28-107) while the runtime streams to ffmpeg.

**Ruled out / open**

- **Not** a double color conversion: the FP16 boundary converts once to RGBA8 (`renderer/src/pipeline.rs` L905-910), and the later canonical conversion is skipped because the descriptor is renderer RGBA8 (`pipeline.rs` L928-937). Field-tested by `frame.rs` L194-251.
- **I:** if the incoming transition clip is visited before the outgoing one, `render-graph` builds that clip's source chain twice (guard only skips already-consumed clips, `builder.rs` L92, L183-198; swapped-side case acknowledged at L204).
- **I:** `octavius_export_save` resolves the artifact with an empty path (`.mp4`, `export.rs` L40), while the worker may have produced `.mov/.webm/.mkv` from `req.output_path` (L1148); non-MP4 saves can fail to find the artifact.
- **U:** whether ffmpeg's auto-selected RGB→YUV matrix always matches the config-supplied color tags; no explicit matrix is passed to the scaler.

### 3.4 Audio, text, effects and keyframes

#### A. Audio

| ID | Component | Location |
|---|---|---|
| AUDIO-IPC | `octavius_audio_*`, `octavius_audio_session_*` | `apps/desktop/src-tauri/src/commands/audio.rs`; registered `app.rs:185-222` |
| AUDIO-SESSION | Live `AudioSession`, render worker, ring | `rust/engine/crates/octavius-playback/src/audio_session.rs` |
| AUDIO-MIXER | `ner-audio` (`AudioMixer`, racks, limiter, cache) | `rust/export/crates/audio/src/lib.rs`, `.../master_limiter.rs` |
| AUDIO-EXPORT-REF | Whole-timeline `render_audio` | `rust/export/crates/audio/src/lib.rs:1747` |
| AUDIO-EXPORT-STREAM | `render_audio_streaming` + production export job | `audio/src/lib.rs:2233`, `runtime/src/job.rs:599` |
| AUDIO-LAB | `soundcraft-dsp` chain | `soundcraft-dsp/src/lib.rs`, `octavius-audio-lab-core/src/lib.rs:14-38`, `commands/audio_lab.rs:21` |
| AUDIO-LEGACY-SINK | `CpalSink`/`PreviewAudioSink` | `octavius-playback/src/audio_sink.rs` |

**Ordered data path (live)**
1. `octavius_audio_session_create(state, assets_dir: String, follow_transport: Option<bool>) -> Result<AudioSessionInfo, String>` (`audio.rs:195`).
2. `resolve_project_media(&AppState, &str) -> (Project, PathBuf, Vec<AudioSourceReport>)` (`audio.rs:89`); rewrites each clip `details.src` to a real file.
3. `spawn_blocking` → `AudioSession::create_at(&Project, &Path, priority_ms) -> Result<AudioSession>` (`audio_session.rs:1820`) → `create_impl` (`:1938`) → `project_to_audio_snapshot(&Project) -> ExportSnapshot` (`audio_export.rs:208`) → `create_snapshot_impl` (`:1957`).
4. Per clip, sorted by `display.from,id` (`:1974`): whole clip → `prepare_dry_clip` (`audio lib:3122`) = `decode_audio_range` (`:2722`) → `resample` (`:3191`→`:2961`) → trim (`:3196-3225`) → `apply_effective_rate` (`:3232`, `rack/automation_helpers.rs:99`) → `to_stereo` (`:3244`); then `render_clip` (`audio_session.rs:4314`) = rack (`:4337`), range effects (`:4354`), volume/pan (`:4358-4367`), fades (`:4374`). Cached in `audio_clip_cache_get/put` (`:1728`, `:1739`, process-global at `:1671`).
5. Playback: `render_worker_main` (`:4894`) mixes 128-frame blocks (`mix_block_clip`, `:6058`; live rack `process_block`, `:6151`; fallback slices `:6078-6141`), runs `MasterTruePeakLimiter` (`:4911`, `:5212`), then playback-rate sinc conversion `emit_rate_converted` (`:5759`) into the `PcmRing`. Device callback drains ring (`render_into`, `:3336` → `fill_f32`).

**Ordered data path (export)**
- Production: `run_export_pipeline` → `render_audio_streaming(&ExportSnapshot, &Path, export_range, window_frames, cancel, on_window: &mut dyn FnMut(&[f32]) -> Result<()>) -> Result<StreamingAudioStats>` (`job.rs:599`). `DryGen`/`RateStage` stream source decode with persistent rubato state (`audio lib:784-946`), per-track racks (`:2465`), master limiter (`:2438`), windows written to a temp raw file.
- Reference/legacy: `render_audio(&ExportSnapshot, &Path) -> Result<MixedAudio>` (`:1747`), still used by `audio_sink.rs:176` and `render_project_audio` (`audio_chain.rs:295`, tests/example only).

**Determinations**
- **Decode once or repeatedly?** Live: each whole clip decoded once at create, then reused across parameter updates and sessions via the reuse cache [S, `audio_session.rs:9-25`, `:2039`]. Long clips (>16 MiB, `:166`) are windowed: each 5 s window range-decodes with 250 ms padding on both sides (`:162`, `:4270-4271`), so ~500 ms per boundary is decoded again; seeks re-prepare windows (`:152-155`) [S]. Export reference: `decode_audio_file` per clip (`:1832`), deduped by a process-wide 128 MB LRU (`:164`, `:2572-2599`) [S]. Export streaming: `SourceReader`/`DryGen` reads each clip once with bounded chunks (`:789-946`) [S].
- **Whole-file buffering?** `render_audio` accumulates the entire timeline in `all_l/all_r` (`:1753-1754`) and limits the whole buffer (`:2172`) [S]. Live keeps whole-clip PCM unless windowed; streaming export is O(window) [S].
- **Resampling points:** (a) source rate→48 kHz at prep (`:2961`; streaming `:805`); (b) effective `(timeRemap/100)*playbackRate` baked into clip PCM offline (`automation_helpers.rs:99`); (c) live-only output-side windowed-sinc rate conversion per block *after* the limiter (`audio_session.rs:5759`, `:5795`). Export bakes rate before the rack; live applies it after the limiter [S].
- **Mixing/limiting:** additive, no per-sample soft clip (`audio lib:3030-3031`); track insert chain post-mix (`:2063-2120`); master volume then true-peak limiter (`:2156-2177`). Live uses the same limiter but its ceiling tracks master volume (`audio_session.rs:5151-5152`, `:5636-5637`); parity asserted by `master_true_peak_limiter_preview_and_export_parity` (`:11161`) [T].
- **Live vs export:** export does one rack pass per clip plus track racks; live does an offline rack pass at create *and* a streaming rack pass for live-safe clips during playback, falling back after seeks (`:41-57`, `:6151`) [S].
- **soundcraft-dsp** is not used by `AudioSession` or `ner-audio`; only by the Audio Lab (`octavius-audio-lab-core`), which resamples to/from 48 kHz (`octavius-audio-lab-core/src/process.rs:159,168`) [S].

#### B. Text / subtitles

| ID | Component | Location |
|---|---|---|
| TEXT-ENGINE | Caption orchestration and quality | `octavius-captions/src/pipeline.rs`, `quality.rs`, `quality_validate.rs` |
| TEXT-IPC | Caption Tauri commands | `apps/desktop/src-tauri/src/commands/captions.rs` |
| TEXT-IR | `TextRenderIR` | `evaluation/src/text_render_ir/builder.rs:415` |
| TEXT-LAYOUT | Typography layout + shaping | `.../typography_eval/layout.rs`, `.../text_renderer/font_store.rs` |
| TEXT-RASTER | `render_text`, Skia backend | `.../text_renderer/pipeline.rs:25`, `.../skia_paint.rs` |
| TEXT-COMPOSE | Text clip compositing | `renderer/src/timeline/clips.rs:368` |
| TEXT-UI | Caption editor components | `caption-preview.tsx`, `caption-words.tsx`, `caption-layout.ts`, `native-captions-client.ts` |

**Ordered data path**
1. `octavius_captions_generate(app, state, source_path, language, intensity, profile, words_per_line, job_id) -> Result<GenerateResult, String>` (`captions.rs:219`). FFmpeg converts source to 16 kHz mono WAV (`:251-261`), then `run_pipeline` (`:295`).
2. `run_pipeline(audio_path: &Path, options: &CaptionOptions, engines: &EngineBundle, cfg: &PipelineConfig, progress: impl FnMut(ProgressEvent), cancel: impl Fn() -> bool) -> Result<PipelineResult, CaptionError>` (`pipeline.rs:36`): `decode_wav` whole file (`:67`) → `measure_audio_quality_safe` (`:74`; `quality.rs:105`) → `adaptive_thresholds` (`quality.rs:110`) → `overlap_chunk` (`:79`) → per chunk transcribe (`:94`) → word evidence (`:100`) → language detect (`:114`) → filler removal (`:125`) → LLM refine (`:127`) → hallucination check (`:132`) → `validate_chunk` (`:138`; `quality_validate.rs:102`) → score/threshold (`:148-168`) → `merge_chunks` (`:184`) → sentence split (`:192`) → alignment (`:209-218`) → drift clamp (`:220`) → validation (`:224`) → power words (`:227`).
3. `segments_to_caption_layers(&PipelineResult) -> Vec<CaptionLayer>` (`caption_layer.rs:48`), `validate_layers` (`:53`), mapped to `GenerateResult` DTO (`captions.rs:303-319`); TS `native-captions-client.ts` invokes the commands (`:99-154`) and creates caption clips.
4. Render: project → `ProjectState` → `evaluate_typography` (`clip_eval/typography.rs:5`; IR at `:26`, style at `:55`) → `layout_caption_with_style` (`layout.rs:58`) using `measure_styled` (`layout.rs:337,388` → `font_store.rs:440`, rustybuzz shaping `:384`) → `TimelineRenderer::render_frame` → `render_text_clip` (`clips.rs:368`) → `render_text` (`pipeline.rs:25`) → Skia branch (`:106-126`) → `render_words_skia` (`skia_paint.rs:345`), `TextBlob` per word (`:225`), raster surface cache (`:17`).

**Determinations**
- **Preview and export share one text implementation: yes.** Preview: `octavius-playback/src/scene/rendering.rs:60-62` → `TimelineRenderer::render_frame`. Export: `runtime/src/job.rs:1170` → `pipeline.render_frame`. Both reach the same `render_text` [S].
- **Repeated shaping/rasterisation when only transform changes: yes.** Layout re-shapes every word every frame (`layout.rs:337,388`; no shaped-run cache), and Skia rebuilds a `TextBlob` and redraws glyphs per call (`skia_paint.rs:225`, `:345`). The only cross-frame caches are the typeface cache (`:20`) and raster surface cache (`:17`); a search of `text_renderer`/`typography_eval` found no content-keyed run or glyph-mask cache. For a clip-level transform, `render_text_clip` rasterises the block then inverse-maps it (`clips.rs:404-417`) [S structure; I cost].
- **Two caption layout implementations exist:** the editor panel preview lays out with DOM/CSS (`caption-preview.tsx`, `caption-layout.ts` whose header says the semantic evaluator moved to Rust), while the program monitor/export use Rust layout [S existence; I intentional].

#### C. Effects / keyframes / animation

| ID | Component | Location |
|---|---|---|
| FX-STORE | Project keyframe state + reducer | `octavius-core/src/model.rs:1263`, `src/reducer/reduce.rs:1161` |
| FX-IPC | `octavius_keyframe_*` | `commands/dispatch.rs:561,587,611,631` |
| FX-EVAL | Keyframe sampling | `evaluation/src/keyframe_eval.rs:69` |
| FX-CURVES | Easing/curve authority | `curves/src/lib.rs`, `easing.rs:22`, `sampler.rs` |
| FX-EFFECT | Effect evaluation + kernels | `effect_eval/evaluator.rs:11`, `effects/src/lib.rs` |
| FX-UI | TS keyframe engine, curve editor, panel | `engine/keyframe-engine/`, `curves/`, `panels/keyframe-panel.tsx` |

**Ordered data path**
1. Storage: `Project.keyframes_by_clip: HashMap<String, serde_json::Value>` (`model.rs:1263`). Mutations arrive as `EditorCommand::KeyframeAdd/Update/Remove/Move` (`dispatch.rs:561-645`) applied by the reducer (`reduce.rs:1161`, `crate::keyframes::add_keyframe` at `:1180`).
2. Projection: `scene/projection.rs:488-489` converts the JSON bag into typed `HashMap<String, HashMap<String, KeyframeTrack>>` for the snapshot.
3. Evaluation (Rust): `evaluate_effect` (`effect_eval/evaluator.rs:11`) → `prepare_effect_params` → `keyframe_eval::sample_track(&KeyframeTrack, f64) -> f64` (also `bridges.rs:226,272`; `clip_eval/transform.rs:9,21`, `mask_anim.rs:39,43,121`) → `sample_scalar_track` (`keyframe_eval.rs:23`) or `sample_typed_track` (`:57`) → `segment_progress_snapshot` (`:84`) → `ner_curves::segment_progress` (`:103`; `curves/src/sampler.rs`).
4. `EffectParams::from_browser` canonicalises parameters, then the renderer applies kernels from `rust/export/crates/effects` (`blur`, `color_matrix` only, `effects/src/lib.rs:1-6`).
5. TS editor: `sampleKeyValue` (`keyframe-engine/part_01.ts:245`), `segmentProgress` (`:171`); easing formulas delegate to WASM compiled from `rust/export/crates/curves` (`part_01.ts:8-10`, `curves/easing-wasm.ts` header), catalog order locked against `curves-wasm`. TS sampling is consumed by the curve graph (`graph/track-view.tsx:115`), mask-tracking UI (`player/mask-tracking.ts:124`) and the keyframe store (`store/use-keyframe-store.ts:208,769`).

**Determinations**
- Keyframes are stored in project state as untyped JSON (`model.rs:1263`) and typed only at snapshot projection (`projection.rs:488`) [S].
- Rust evaluation is single-path: `clip_eval/transform.rs:44-54` documents that its private `interpolate_keyframes_structured` was deleted in favour of `sample_track`; `ner_curves` is the easing authority [S].
- Evaluation is duplicated in structure between TS and Rust: the TS sampler independently does segment selection, per-channel colour interpolation and value interpolation (`part_01.ts:245-310`), while Rust does the same (`keyframe_eval.rs:23-63`). The easing *formula* is not duplicated: TS calls the Rust-compiled WASM (`part_01.ts:8-10`, `bezier-core.ts:11`). The native renderer never calls the TS sampler [S].

**Proven duplication / unnecessary work**

1. **Live rack processes the same clip twice.** Offline rack pass at create (`audio_session.rs:2122`) plus streaming `process_block` for live-eligible clips (`:6151`); the header states the fallback render is kept deliberately (`:9-25`, `:41-57`).
2. **Window-boundary re-decode.** Each window decodes ±250 ms padding (`:162`, `:4270-4271`), so adjacent windows decode overlapping source.
3. **Decoded-PCM double copy.** Cache lookup deep-clones (`audio lib:86-93`), then `render_audio` clones again (`:1842`).
4. **Two full mix implementations.** `render_audio` (`:1747`) and `render_audio_streaming` (`:2233`) duplicate the stage order; parity is test-locked (`streaming_export_matches_offline_master_limiter_across_chunk_sizes`, `:4231`) [T].
5. **Legacy sink coexists with the session.** `AppState.audio: Mutex<PreviewAudioSink>` (`state/core.rs:70`) is still locked/paused by transport (`state/transport.rs:57,308`; `playback_clock.rs:690`) although the TS client declares the legacy leg gone (`native-audio-transport.ts:5-14`).
6. **Two caption layout engines.** TS DOM/CSS (`caption-preview.tsx`, `caption-layout.ts`) vs Rust (`typography_eval/layout.rs`) for the same caption content.
7. **Per-frame text reshape/re-raster.** No shaped-run or glyph-mask cache; only typeface/surface caches (`skia_paint.rs:17,20`), while layout and blob building repeat (`layout.rs:337,388`, `skia_paint.rs:225,345`) [S structure; I that this is unnecessary for transform-only changes].
8. **Two keyframe samplers.** TS `sampleKeyValue` (`part_01.ts:245`) and Rust `sample_track` (`keyframe_eval.rs:69`) implement the same sampling semantics separately; easing is shared via WASM.

**U:** measured CPU cost of per-frame text reuse, and whether any remaining production caller still needs the legacy `PreviewAudioSink` outside transport bookkeeping.

---

## 4. Caches, pools and resource ownership

### 4.1 Cache inventory (14 `*Cache` structs found by graft)

| Cache | Location | Layer |
|---|---|---|
| `FrameCache` | `rust/engine/crates/octavius-playback/src/frame_cache.rs:294` | playback raster (60 frames / 128 MiB) |
| `AudioClipReuseCache` | `octavius-playback/src/audio_session.rs:1658` | audio PCM, process-global |
| `MediaProviderCache` | `apps/desktop/src-tauri/src/media_providers/cache.rs:80` | decoder sessions |
| `SnapshotCache` | `preview_pipeline/snapshot.rs:171` | immutable render input |
| `FastPathCache` | `preview_pipeline/render.rs:263` | fast render |
| `PreviewRing` | `preview_pipeline/ring.rs:240` | delivery ring (4–8) |
| Preview segment store/table/queue | `octavius-preview-cache/src/{store,table,queue}.rs` | persistent baked segments |
| `ShaderCache` | `rust/export/crates/gpu/src/shader_cache.rs:4` | GPU shaders |
| `MatteCache` | `mask-intel/src/cache.rs:58` | matte frames (`Arc<MatteFrame>`) |
| `TemporalFrameCache` | `renderer/src/types.rs:444` | renderer temporal |
| `WaveformCache` | `apps/desktop/src-tauri/src/commands/audio.rs:826` | waveform envelopes |
| `ContentCache` | `octavius-captions/src/cache.rs:9` | caption content |
| `DecodedAudioCache` | `rust/export/crates/audio/src/lib.rs:60` | export decoded audio (128 MB LRU) |
| `ModelCache` | `apps/desktop/src-tauri/src/browser/perception/cache.rs:27` | browser AI models |

### 4.2 Pools and rings (11 structs found by graft)

`HandlerPool` (`browser/host/imp/windows_imp/ui_thread.rs:9`) · `RankedPool` (`browser/research_scoring.rs:177`) · `EventRing` (`preview_diag.rs:164`) · `PreviewRing` (`preview_pipeline/ring.rs:240`) · `NfRing` (`craft-audio/src/opus/encoder/silk/mod.rs:135`) · `FilePool` (`craft-media/src/file.rs:75`) · `PcmRing` (`octavius-playback/src/pcm_ring.rs:41`) · `ReadbackRing` (`gpu/src/readback_ring.rs:54`, 4 slots) · `DecodeRing` (`protocol/src/perf_decoder.rs:147`) · `ImportRing` (`protocol/src/perf_import.rs:113`) · `PerfRing` (`protocol/src/perf.rs:708`).

Additional bounded structures: GPU texture pool (pressure-tier budget, `gpu/executor/core.rs:353-392`), decoder prefetch (8 frames/window), preview ring (4–8), presentation sidecar (12 entries / 3 s TTL / 32 acks), FrameStream budgets (64/256 MiB).

### 4.3 Resource ownership

| Resource | Owner | Retention / bound |
|---|---|---|
| Project + history | `APP:Store` in `AppState` | history capped (`MAX_HISTORY`); revision counter |
| Playback raster frames | `PB:FrameCache` | 60 frames / 128 MiB |
| Preview ring | `SHELL:preview_pipeline` | 4 default, max 8 |
| Delivery in-flight | `SHELL:preview_loop` | 4 MiB soft; 64 MiB single-frame cap |
| FrameStream in-flight | `SHELL:frame_stream` | 64 MiB soft / 256 MiB hard |
| Present sidecar | `SHELL:monitor_presentation` | 12 entries, 3 s TTL, 32 acks |
| GPU readback | `GPU:ReadbackRing` | 4 slots |
| GPU textures | `GPU` executor pool | pressure-tier budget |
| Decoder live windows | `DEC` | per-provider adaptive 1–4; global 16/8/4 by tier |
| Audio clip PCM | `PB:AudioSession` reuse cache | whole clips unless >16 MiB (windowed) |
| Export decoded audio | `AUD` LRU | 128 MB |
| Preview artifacts | `PCACHE` store | disk, index-authoritative, startup reconciliation |
| Media child processes | `SHELL:process_lifecycle` | Windows job object kill-on-close + staging sweep |

Windows job-object containment: a hard-killed shell cannot leave ffmpeg children running, and boot sweeps orphaned `.ingest-*` staging files only when the embedded pid is gone (`process_lifecycle.rs:1-27`).

### 4.4 P-3 bake lifecycle

The persistent preview system (`SHELL:preview_render` + `PCACHE`):

- **One queue serves every producer** (explicit Render In-to-Out, future auto render-ahead, playback-discovered misses); the queue owns scheduling, cancellation, progress and job lifecycle, no pixel work (`octavius-preview-cache/src/queue.rs:1-8`).
- **Isolation boundary:** the bake reads the same evaluation input as the live path through a cloned, isolated snapshot; cancelling a bake never blanks the monitor and governor step-down cannot reach it (`preview_render/isolate.rs:1-16`, `:125-135`).
- **Worker:** render → encode → validate → commit; if the content key moved mid-bake (an edit landed), the artifact is discarded (`preview_render/worker.rs:1-34`).
- **Correctness by content identity:** `expected_segment_key` hashes the canonical chunk-scoped projection of the evaluation input + profile + renderer version; an edit invalidates only the chunks it touches and an UNDO restores the old key and reuses the old artifact (`octavius-preview-cache/src/lib.rs:24-33`).
- **Store authority:** the index is authoritative; artifact rename and index swap are two operations (stated honestly and recovered from); startup reconciliation removes unreferenced artifacts; playback reads an immutable `Arc<IndexSnapshot>` under a read lock, never the disk (`store.rs:1-31`).
- **Delivery:** baked segments are decoded by `SegmentSequentialReader` (its own ffmpeg child) and published into the same `PreviewRing` as live frames, so there is one sink (`preview_render/reader.rs:1-43`; `octavius-preview-cache/src/lib.rs:12-22`).
- **Status table:** an immutable `ChunkStatusTable` snapshot is published by the reader/status worker; the hot path does one `RwLock` read + `Arc` clone + hash lookup (`table.rs:1-9`).

### 4.5 Resource-pressure consumers (single authority)

`PROTO:resource_pressure` tiers Normal/Elevated/Critical are consumed by: decoder live windows (16/8/4 global), GPU texture-pool budget, export audio window size, renderer frame-cache budget, held-media budget. The governor samples the machine every 500 ms (`resource_governor.rs:58`), re-enforces reclamation at most every 4 s while elevated (`:65`), and only acts when the effective tier changes. Telemetry is opt-in (`OCTAVIUS_RESOURCE_TELEMETRY`) into a 2,048-sample ring (~17 min at 500 ms) (`resource_telemetry.rs:14-16`).

### 4.6 Memory-leak position

**No leak is claimed.** Nothing in this pass measured retained-memory growth: no true leak, GPU allocation retention, file-handle leak or subscription leak was demonstrated. What the evidence supports is duplicate buffering and duplicate caches (§5), which are distinct from leaks:

| Concept | Evidence in this pass |
|---|---|
| True retained-memory leak | Not demonstrated |
| Unbounded cache growth | Not demonstrated (every inspected cache has a bound except where noted) |
| Expected cache residency | Confirmed (many bounded caches) |
| Duplicate buffering / duplicate caches | Confirmed (upload+media_assets, 3 waveform layers, dual snapshots, dual export projections) |

---

## 5. Findings register

### 5.1 Full-format findings

**F-01 · VCS shell integration disabled**
- **Category:** Persistence / Architecture · **Severity:** Critical · **Classification:** SOURCE-CONFIRMED
- **User operation:** any version-control action (save version, branch, restore, merge)
- **Source path:** `apps/desktop/src-tauri/src/state/core.rs:44,629`; commands in `apps/desktop/src-tauri/src/commands/vcs.rs`
- **Actual execution path:** 34 registered VCS commands → `ensure_vcs_engine` → early `Err("Octavius built-in VCS is disabled in this build.")`
- **Input data:** VCS request · **Output:** error string; no repository is opened
- **Queue/cache behaviour:** the cached engine slot is never populated
- **Problem:** the VCS library (228 files, 103 test files) is not reachable from the product build; the candidate-project publication path has no shell callers
- **Evidence:** const and gate read at source; analyzer P0 ×2; `vcs_command_path_tests.rs:5-7` states release builds keep `false`
- **Impact:** data-integrity features (history, recovery, merge) presented by the architecture are inert
- **Recommendation:** decide whether the switch is enabled for release; if not, stop presenting VCS-backed guarantees

**F-02 · Metadata stored twice per asset**
- **Category:** Data / Memory · **Severity:** Medium · **Classification:** SOURCE-CONFIRMED
- **Source path:** `rust/engine/crates/octavius-app/src/media_ops.rs:396-432`; model `octavius-core/src/model.rs:1118-1145`
- **Processing:** probe result flattened into `duration/width/height/fps` and written again inside `probe: StoredMediaProbeV1`
- **Problem:** duplicated representation of the same facts with no single owner
- **Impact:** serialization size, divergence risk on update
- **Recommendation:** one canonical field with derived accessors

**F-03 · Two media library inventories**
- **Category:** State / Architecture · **Severity:** High · **Classification:** SOURCE-CONFIRMED
- **Source path:** `octavius-core/src/model.rs:1253,1257`; TS mirrors in `upload-store.ts`
- **Processing:** every import creates both an `UploadedFile` and a `MediaAsset`
- **Problem:** two persisted lists of the same media; the panel reads `uploads`, AI tools read `mediaAssets`
- **Impact:** double serialization, reconciliation risk
- **Recommendation:** designate one canonical inventory with a view for the other

**F-04 · Export job holds two projections of one project**
- **Category:** Architecture · **Severity:** Medium · **Classification:** SOURCE-CONFIRMED
- **Source path:** `commands/export.rs:1163-1164`; `evaluation/src/projection.rs:322`; `audio_export.rs:208-282`
- **Processing:** `project_to_state` (render) and `project_to_audio_snapshot` (audio/preflight) built from the same frozen clone; the audio snapshot deliberately drops transitions (`audio_export.rs:264`)
- **Problem:** duplicated conversion work and a lossy second representation
- **Impact:** CPU at job start, divergence risk
- **Recommendation:** one projection with explicit consumers

**F-05 · Mid-frame evaluation cancellation not wired**
- **Category:** Scheduling · **Severity:** Medium · **Classification:** INFERRED
- **Source path:** `rust/export/crates/runtime/src/pipeline.rs:846`
- **Processing:** `FrameContext.cancellation` is freshly created and not linked to the job `CancellationToken`; cancellation is checked at frame boundaries (`:817`)
- **Problem:** a long frame cannot be aborted mid-evaluation
- **Impact:** cancel latency up to one frame/effect stack
- **Recommendation:** link the tokens

**F-06 · Preview and export decode the same media independently**
- **Category:** Decoder / Resource · **Severity:** Medium · **Classification:** SOURCE-CONFIRMED (separate instances); INFERRED (concurrent use)
- **Source path:** `media_providers/cache.rs:80`; `preview_render/reader.rs:1-43`; `runtime/src/provider_map.rs:129-140`
- **Problem:** at least three decode paths (live preview, baked-segment reader, export) with separate ffmpeg children
- **Impact:** duplicated CPU/GPU and I/O when preview and export overlap
- **Recommendation:** shared decode service or explicit admission between them

### 5.2 Compact register

| ID | Finding | Category | Severity | Class |
|---|---|---|---|---|
| F-07 | Redundant full-file re-hash + ffprobe on every Media Panel sync (`project-panel.tsx:957-975`; `media.rs:174-175`) | Performance | High | S |
| F-08 | New UUID per import → duplicate rows for identical bytes (`media_ops.rs:285`; `reduce.rs:858-888`) | Data | Medium | S/I |
| F-09 | Unbatched import dispatches create extra native undo entries (`upload-store.ts:1373,1396`) | State | Low | S chain / I count |
| F-10 | A/V import decodes audio several times (extraction, waveform, mixer) | CPU | Medium | S |
| F-11 | Extracted-audio probe metadata overwritten with `extracted_from` (`media.rs:1269-1286`) | Data | Low | S |
| F-12 | Thumbnail extraction has no production caller (`media_thumb.rs:19`) | Dead code | Info | S |
| F-13 | Live audio rack processes the same clip twice (offline + streaming) | CPU | Medium | S |
| F-14 | ±250 ms window-boundary re-decode | CPU | Low | S |
| F-15 | Decoded PCM double copy (cache clone + render clone) | Memory | Low | S |
| F-16 | Legacy `PreviewAudioSink` still locked by transport | Architecture | Low | S |
| F-17 | Two caption layout engines (TS DOM vs Rust) | Architecture | Medium | S |
| F-18 | Per-frame text reshape + TextBlob rebuild; no shaped-run/glyph cache | Performance | High | S structure / I cost |
| F-19 | Two keyframe samplers (TS + Rust) | Architecture | Low | S |
| F-20 | Legacy export loop `job.rs` coexists | Architecture | Medium | S |
| F-21 | Two job managers unused in production | Architecture | Low | S |
| F-22 | Duplicated snapshot validators | Architecture | Low | S |
| F-23 | Duplicated promotion logic (documented copy) | Architecture | Low | S |
| F-24 | Bake duplicates eval→render→promote | Architecture | Medium | S |
| F-25 | Transition overlap recomputed 3× | CPU | Low | S |
| F-26 | Diagnostic mode double-builds graph + CPU reference render + per-node readbacks | Performance | Low (diag) | S |
| F-27 | Two live UI adapters call `octavius_export_start` | Architecture | Low | S |
| F-28 | Second full file copy on export save (`export.rs:51-74`) | I/O | Medium | S |
| F-29 | Buffering legacy encoder (test-only) | Dead code | Info | S |
| F-30 | Redundant full project serialization after save just for byte count (`commands/project.rs:179-183`) | CPU | Low | S |
| F-31 | Mirrored double store TS/Rust (intentional, tested) | Architecture | Info | S |
| F-32 | GPU→CPU→JS→GPU upload round trip on canvas path; avoided on native surface | Performance | High (canvas) | S |
| F-33 | 12 TS import-cycle groups | Architecture | Medium | S (analyzer) |
| F-34 | 619 own-source files over the 400-line project limit (max `audio_session.rs` 11,467) | Maintainability | High | S |
| F-35 | 13 `todo!/unimplemented!` in non-test source | Correctness | Medium | S |
| F-36 | GATE 2 native-preview parity proof not recorded (`PROOF_RECORDED=false`) | Correctness | High | S |
| F-37 | 683 orphan-candidate TS files (no inbound import) | Hygiene | Low | S (analyzer) |
| F-38 | Empty root `Cargo.toml` | Build | Low | S |
| F-39 | `unwrap_or(ours/head)` merge-base fallback (14 non-test refs) | Correctness | High | S |
| F-40 | 991 `console.log` in production TS | Quality | Low | S |

### 5.3 Positive findings (unified and healthy)

- **P-01** One resource-pressure authority (`PROTO:resource_pressure`), consumed by decoders, GPU pool, audio, renderer, export and preview. No competing second manager was found.
- **P-02** One preview pixel authority: `PCACHE` owns no pixel logic; frames come from the existing renderer (`octavius-preview-cache/src/lib.rs:12-22`).
- **P-03** One playback ring and sink; newest-wins scheduling with generation/revision gates that prevent stale presentation (see §3.1).
- **P-04** Zero Rust crate cycles across 47 manifests.
- **P-05** Windows child-process containment via job objects and staging-file sweep.
- **P-06** Bounded queues and explicit backpressure on the playback path (ring, delivery, FrameStream, decoder admission).
- **P-07** Preview artifact correctness by content identity, with an authoritative index and honest non-transactional recovery.

### 5.4 Explicit non-claims

- No memory leak, GPU leak, file-handle leak or event-listener leak is claimed.
- No latency number is claimed: no instrumented run was performed in this investigation.
- No codec support claim is made from FFmpeg's capability list alone; only configured paths observed in source are reported.

---

## 6. Architecture diagrams

Component IDs are consistent across all diagrams: `UI:*` (editor-ui), `SHELL:*` (Tauri shell), `APP/CORE/FMT/VCS/MEDIA/PB/PCACHE/CAP/DSP` (engine crates), `RT/SNAP/EVAL/RG/REND/GPU/DEC/MUX/AUD/PRE/PROTO/MASK/CURVES/COLOR/ENC` (export crates).

### Diagram 1 — High-level master architecture

```mermaid
flowchart TB
  subgraph UIPLANE["UI · editor-ui (Next.js + React)"]
    UI_EDITOR["UI:editor · panels, timeline, preview"]
    UI_TSSTORE["UI:engine-core · TS EngineStore"]
    UI_BRIDGE["UI:bridge · dispatch-facade + native-event-bridge"]
    UI_CANVAS["UI:preview canvas · WebGPU"]
  end
  subgraph SHELL["SHELL · Tauri (274 octavius_* commands)"]
    SH_CMDS["SHELL:commands · project, media, dispatch, playback, preview, audio, vcs, export, source"]
    SH_STATE["SHELL:AppState · Store, PlaybackEngine, PreviewConfig, AudioSink, VcsEngine"]
    SH_CLOCK["SHELL:playback_clock · 8 ms"]
    SH_PIPE["SHELL:preview_pipeline · scheduler, ring, snapshot"]
    SH_LOOP["SHELL:preview_loop · render + delivery"]
    SH_BAKE["SHELL:preview_render · P-3 bake"]
    SH_GOV["SHELL:resource_governor · 500 ms"]
  end
  subgraph ENG["ENGINE · rust/engine (15 crates)"]
    E_APP["APP · octavius-app"]
    E_CORE["CORE · octavius-core"]
    E_FMT["FMT · octavius-format"]
    E_VCS["VCS · octavius-vcs"]
    E_MEDIA["MEDIA · octavius-media"]
    E_PB["PB · octavius-playback"]
    E_PC["PCACHE · octavius-preview-cache"]
    E_CAP["CAP · octavius-captions"]
  end
  subgraph EXP["EXPORT · rust/export (19 crates)"]
    X_RT["RT · runtime"]
    X_SNAP["SNAP · snapshot"]
    X_EVAL["EVAL · evaluation"]
    X_RG["RG · render-graph"]
    X_REND["REND · renderer"]
    X_GPU["GPU · gpu executor"]
    X_DEC["DEC · decoder"]
    X_MUX["MUX · muxer"]
    X_AUD["AUD · audio"]
    X_PRE["PRE · preflight"]
    X_PROTO["PROTO · pressure"]
    X_MASK["MASK · mask-intel"]
  end
  DISK[("media · project dir · VCS objects · preview cache")]
  UI_BRIDGE <-->|"invoke + Channel events"| SH_CMDS
  SH_CMDS --> SH_STATE
  SH_STATE <--> E_APP
  E_APP <--> E_CORE
  E_APP --> E_FMT
  SH_STATE --> E_VCS
  SH_CMDS --> E_MEDIA
  SH_CLOCK --> E_PB
  SH_PIPE --> E_PB
  SH_LOOP --> X_REND
  SH_BAKE --> E_PC
  SH_BAKE --> X_REND
  SH_GOV --> X_PROTO
  X_RT --> X_SNAP --> X_EVAL --> X_RG --> X_REND --> X_GPU
  X_DEC --> X_EVAL
  X_MASK --> X_EVAL
  X_GPU --> X_MUX
  X_AUD --> X_MUX
  X_PRE --> X_RT
  E_PB --> X_DEC
  E_PB --> E_CORE
  E_PB --> E_CAP
  SH_LOOP --> UI_CANVAS
  SH_LOOP -->|"project-changed"| UI_TSSTORE
  DISK --- E_MEDIA
  DISK --- X_DEC
  DISK --- E_PC
  DISK --- E_FMT
  DISK --- E_VCS
```

### Diagram 2 — Low-level system architecture (workspaces and boundaries)

```mermaid
flowchart LR
  subgraph APPS["apps/desktop · octavius-tauri-shell"]
    TAURI["Tauri builder · app.rs generate_handler"]
    STATE["AppState · state/core.rs"]
    WORKERS["preview_loop · preview_render · playback_clock · resource_governor"]
    BROWSER["browser/ · embedded Chromium host"]
  end
  subgraph UIW["apps/editor-ui"]
    NEXT["Next.js app router · app/"]
    FEAT["features/editor · engine, bridge, panels, timeline, render"]
  end
  subgraph ENG["rust/engine workspace · 15 members"]
    E1["octavius-app"]
    E2["octavius-core"]
    E3["octavius-playback"]
    E4["octavius-preview-cache"]
    E5["octavius-vcs"]
    E6["octavius-media · craft-media · craft-audio · craft-xml"]
    E7["octavius-format · octavius-captions · soundcraft-dsp · rnnoise · audio-lab-core"]
  end
  subgraph EXP["rust/export workspace · 19 members"]
    X1["runtime · snapshot · evaluation"]
    X2["renderer · render-graph · gpu"]
    X3["decoder · muxer · encoder · audio · color"]
    X4["protocol · preflight · mask-intel · curves · effects · forensic"]
  end
  NEXT --> FEAT
  FEAT -->|"invoke"| TAURI
  TAURI --> STATE
  TAURI --> WORKERS
  STATE --> E1
  STATE --> E3
  STATE --> E5
  E1 --> E2
  E1 --> E6
  E3 --> E2
  E4 --> E3
  E4 --> E2
  WORKERS --> E4
  WORKERS --> X2
  E3 --> X3
  X1 --> X2
  X2 --> X4
  X3 --> X4
  BROWSER -.->|"CDP research only"| FEAT
```

### Diagram 3 — Project and state lifecycle

```mermaid
flowchart LR
  NEW["octavius_new_project"] --> STORE
  LOAD["octavius_project_load · capability token"] --> GATE["VCS validate_publication_gate"]
  GATE --> STORE
  STORE["APP:Store · project + History + clipboard + revision + receipts"]
  STORE -->|"revision + changed slices"| EVT["octavius://project-changed"]
  EVT --> TS["UI:engine-core optimistic mirror"]
  USER["User edit"] --> TS
  TS --> FACADE["UI:dispatch-facade"]
  FACADE --> IPC["octavius_dispatch / fenced"]
  IPC --> STORE
  STORE --> UNDO["octavius_undo / redo · Rust history authority"]
  STORE --> SAVE["octavius_project_save"]
  SAVE --> SER["FMT envelope JSON + schema migrations"]
  SER --> FILE[("project.octavius")]
  STORE --> REC["FMT:RecoverySession"]
  REC --> RJ[("recovery journal")]
  STORE --> VCSW["VCS save_version / DAG / merge"]
  VCSW --> VDIR[(".octavius-vcs")]
  VCSW -.->|"disabled · VCS_ENABLED=false"| STORE
```

### Diagram 4 — Media ingestion and asset lifecycle

```mermaid
flowchart LR
  IMPORT["UI:project-panel Import"] --> HUF["UI:upload-store handleFileUpload"]
  HUF -->|"path"| IMP["SHELL:octavius_import_media"]
  HUF -->|"File blob · 1 MiB chunks"| BLOB["SHELL:octavius_ingest_blob_start / chunk / abort / finish"]
  IMP --> SLOT["lock_media_slot"]
  SLOT --> ING["APP:asset_store ingest · copy + SHA-256 one pass"]
  ING --> STORED[("project-N/assets/hash16.ext")]
  ING --> DEDUPE{"destination exists?"}
  DEDUPE -->|"yes"| REUSE["integrity check + restage"]
  DEDUPE -->|"no"| PUBLISH["publish staged"]
  SLOT --> PROBE["MEDIA:probe_to_record_with_metadata"]
  PROBE --> PREP["PreparedMediaImport · id uuid, kind, probe"]
  PREP --> COMMIT["APP:media_ops commit_import_as"]
  COMMIT --> ADD["reducer ADD_MEDIA_ASSET"]
  ADD --> RSTORE["Rust Store · revision++"]
  RSTORE --> RESULT["ImportResult"]
  RESULT --> MIRROR["UI: ADD_MEDIA_ASSET + ADD_UPLOAD"]
  MIRROR --> PANEL["UI:project-panel · video objectUrl grid"]
  RSTORE --> SYNC["sync_project_assets → MediaProviderCache"]
  LINKED["large video ≥ 2 GiB · linked"] --> SLOT
```

### Diagram 5 — Media Panel → Timeline

```mermaid
flowchart LR
  DRAG["UI:project-panel pointer drag"] --> PAY["MediaDragPayload · id, kind, src, nativePath, durationMs, in/out"]
  PAY --> TLT["UI:timeline pointer target"]
  TLT --> SYN["synthesize DragEvent"]
  SYN --> DROP["timeline handleDrop"]
  DROP --> PREP["timeline-media-drop prepareMediaDrop"]
  PREP --> PLACE["upload-store placeMediaDrop"]
  PLACE --> AFT["addFileToTimeline"]
  AFT --> KIND{"kind"}
  KIND -->|"video"| AV["addVideoWithAudioExtraction"]
  KIND -->|"audio / image"| SINGLE["single clip path"]
  AV --> VBATCH["ADD_TRACK + ADD_CLIP batch"]
  AV --> EXTA["SHELL:octavius_extract_audio"]
  EXTA --> WAV[("staged WAV")]
  WAV --> REG["import_stored_media_as_with_cancel"]
  REG --> ACLIP["paired audio track + clip"]
  ACLIP --> LINK["LINK_CLIPS video+audio"]
  VBATCH --> DISP["dispatchEditorCommand"]
  LINK --> DISP
  SINGLE --> DISP
  DISP --> TSR["TS reducer optimistic"]
  DISP --> NATIVE["octavius_dispatch"]
  NATIVE --> RSTORE["APP:Store"]
  RSTORE --> REV["revision++ · project-changed"]
  REV --> REFRESH["preview refresh + transport seek"]
```

### Diagram 6 — Source Monitor architecture

```mermaid
flowchart LR
  UI["UI source monitor panel"] --> CMDS["SHELL:octavius_source_open / close / play / pause / seek / step_frame / status"]
  CMDS --> SM["SHELL:SourceMonitorState · source_monitor.rs"]
  SM --> STREAM["octavius_source_attach_stream / detach_stream"]
  STREAM --> CHAN["FrameStream · source_frame_stream"]
  CMDS --> PB["PB playback primitives"]
  PB --> DEC["DEC decoder"]
  DEC --> CHAN
  CHAN --> UI
  UI --> ACK["octavius_source_ack / fetched"]
  ACK --> SM
  SM --> EDIT["insert / overwrite to timeline"]
```

*Command surface is SOURCE-CONFIRMED (registered in `app.rs`; state in `source_monitor.rs`). Internal wiring beyond this is UNTRACED in this pass.*

### Diagram 7 — Timeline and editing operations

```mermaid
flowchart LR
  TOOL["UI tool handler · select, move, trim, ripple, roll, slip, slide, blade, snap"]
  TOOL --> LOGIC["engine helpers · trim-logic, snap-time, transition-overlap, ripple-delete plan/apply"]
  LOGIC --> CMD["EditorCommand builder · commands/part_0x.ts"]
  CMD --> FACADE["dispatch-facade"]
  FACADE --> TS["TS reducer · optimistic, skipHistory under native authority"]
  FACADE --> IPC["octavius_dispatch / batch_begin / batch_end"]
  IPC --> RSTORE["APP:Store dispatch"]
  RSTORE --> RED["CORE reducer · reduce.rs"]
  RED --> REV["revision + changed slices"]
  REV --> EVT["octavius://project-changed"]
  EVT --> MIRROR["TS revision mirror"]
  REV --> PREVIEW["note_preview_content_edit"]
  REV --> DIRTY["dirty = current_revision != saved_revision"]
  DIRTY --> SAVE["project save"]
```

### Diagram 8 — Video frame lifecycle

```mermaid
sequenceDiagram
  participant U as User
  participant T as SHELL transport
  participant CL as SHELL playback_clock 8ms
  participant EN as PB PlaybackEngine
  participant SC as SHELL scheduler
  participant RW as SHELL render worker
  participant RP as REND RenderPipeline
  participant G as GPU executor
  participant DW as SHELL delivery
  participant PS as SHELL preview_surface
  participant FS as SHELL FrameStream
  participant UI as UI canvas
  U->>T: play
  T->>EN: play · anchor set
  T->>T: dispatch SetPlaying/SetPlayhead + bump generation
  CL->>EN: sample playhead
  CL->>SC: publish desired frame · AtomicU64 newest-wins
  RW->>SC: sample desired + latency lead
  RW->>RW: FrameCache probe 60f/128MiB
  RW->>RW: SnapshotCache stale-while-revalidate
  RW->>RP: render_frame_timed
  RP->>G: execute_to_textures · one submit
  G-->>RP: output texture
  RW->>RW: generation + revision check
  RW->>DW: PreviewRing publish 4-8 slots
  DW->>DW: identity revalidate + deadline decide
  alt native surface
    DW->>PS: present GPU texture
  else web canvas
    DW->>FS: readback RGBA8 + channel send
    FS->>UI: frame + composition
    UI->>T: ack / fetched
  end
  U->>T: seek
  T->>T: generation bump · cancel stills · fence sidecar
```

### Diagram 9 — Audio processing

```mermaid
flowchart LR
  subgraph LIVE["Live · PB AudioSession"]
    L1["octavius_audio_session_create"] --> L2["project_to_audio_snapshot"]
    L2 --> L3["per clip · decode → resample 48k → trim → rate → stereo → rack → volume/pan/fades"]
    L3 --> L4["AudioClipReuseCache · process-global"]
    L4 --> L5["128-frame block mix"]
    L5 --> L6["live rack pass · live-safe clips"]
    L6 --> L7["MasterTruePeakLimiter"]
    L7 --> L8["windowed-sinc rate conversion"]
    L8 --> L9["PcmRing"]
    L9 --> L10["cpal callback"]
  end
  subgraph EXPORT["Export · AUD"]
    X1["render_audio_streaming"] --> X2["SourceReader bounded windows · rubato state"]
    X2 --> X3["per-track racks"]
    X3 --> X4["master limiter"]
    X4 --> X5[("raw f32 windows")]
    X5 --> X6["MUX second ffmpeg input"]
  end
  subgraph REF["Legacy · test-only"]
    R1["render_audio · whole timeline buffered"]
  end
  subgraph LAB["Audio Lab"]
    D1["octavius-audio-lab-core"] --> D2["soundcraft-dsp chain"]
  end
```

### Diagram 10 — Text and subtitle processing

```mermaid
flowchart LR
  SRC["media source"] --> FF["ffmpeg → 16 kHz mono WAV"]
  FF --> PIPE["CAP run_pipeline"]
  PIPE --> Q["quality measure + adaptive thresholds"]
  Q --> CHUNK["overlap_chunk → transcribe → word evidence"]
  CHUNK --> LANG["language detect → filler removal → LLM refine"]
  LANG --> HALL["hallucination check → validate_chunk → score"]
  HALL --> MERGE["merge chunks → sentence split → alignment → drift clamp"]
  MERGE --> PW["power words → PipelineResult"]
  PW --> LAYERS["CaptionLayer → caption clips"]
  LAYERS --> STORE["project keyframes/text data"]
  STORE --> EVAL["EVAL evaluate_typography · TextRenderIR"]
  EVAL --> LAYOUT["layout · rustybuzz shaping · measure_styled"]
  LAYOUT --> RT["render_text · Skia backend"]
  RT --> BLOB["TextBlob per word → raster surface"]
  BLOB --> COMP["renderer composite → GPU"]
  PREVIEW_UI["TS caption preview · DOM/CSS layout"] -.->|"second layout engine"| LAYERS
```

### Diagram 11 — Effects, masks and compositing

```mermaid
flowchart LR
  KF["KeyframeAdd/Update/Remove/Move"] --> STORE["Store.keyframes_by_clip · untyped JSON"]
  STORE --> PROJ["snapshot projection → typed KeyframeTrack"]
  EFF["clip effects AppliedEffect"] --> EVAL["EVAL evaluate_effect"]
  PROJ --> SAMPLE["keyframe_eval sample_track"]
  SAMPLE --> CURVES["CURVES segment_progress · easing authority"]
  CURVES --> EVAL
  MASK["MASK mask-intel · MatteCache"] --> EVAL
  EVAL --> PARAMS["EffectParams::from_browser canonical"]
  PARAMS --> KERN["effects kernels · blur, color_matrix"]
  KERN --> NODE["render-graph node"]
  NODE --> PASS["GPU pass · fullscreen / composite / blend"]
  PASS --> TEX[("pooled intermediate texture")]
  TEX --> OUT["output texture → readback or present"]
  TRANS["transition_eval"] --> OUT
  TS_KE["TS keyframe sampler · WASM easing"] -.->|"same curve crate via WASM"| CURVES
```

### Diagram 12 — Caching and resource management

```mermaid
flowchart TB
  GOV["SHELL:resource_governor · 500 ms sample"] --> PRESS["PROTO:resource_pressure · single authority · Normal / Elevated / Critical"]
  PRESS --> WIN["DEC live windows · 16 / 8 / 4 global, 1-4 per provider"]
  PRESS --> POOL["GPU texture pool budget"]
  PRESS --> AW["AUD export audio window"]
  PRESS --> RC["REND frame cache budget"]
  PRESS --> HM["held-media budget"]
  subgraph CACHES["Cache layers"]
    FC["PB FrameCache 60f/128MiB"]
    ACR["PB AudioClipReuse PCM"]
    MPC["MediaProviderCache decoder sessions"]
    SNC["SnapshotCache generation+revision"]
    FPC["FastPathCache"]
    PR["PreviewRing 4-8"]
    PC["PCACHE persistent segment store · index authoritative"]
    SH["ShaderCache"]
    MC["MASK MatteCache"]
    TFC["REND TemporalFrameCache"]
    WF["WaveformCache envelope"]
    CC["CAP ContentCache"]
    DA["AUD decoded audio LRU 128MB"]
  end
  GOV --> TEL["SHELL:resource_telemetry · ring 2048 · opt-in"]
  PC --> PR
  FC --> PR
  SNC --> REND["REND render"]
  REND --> POOL
  DA --> AUDIO["AUD mix"]
  ACR --> AUDIO
```

### Diagram 13 — P-3 bake lifecycle

```mermaid
flowchart LR
  REQ["Bake request · Render In-to-Out or miss discovered"] --> Q["PCACHE queue · one queue all producers"]
  Q --> JOB["job · Queued → Snapshotting → Planning"]
  JOB --> ISO["SHELL:preview_render isolate · isolated snapshot"]
  ISO --> RENDER["render chunk frames · REND pipeline"]
  RENDER --> ENC["encode preview segment"]
  ENC --> VAL["validate probe"]
  VAL --> KEY{"expected_segment_key still current?"}
  KEY -->|"no · edit landed"| DISCARD["discard artifact"]
  KEY -->|"yes"| COMMIT["commit · temp file + index swap"]
  COMMIT --> IDX[("PCACHE index authoritative")]
  IDX --> TABLE["immutable ChunkStatusTable snapshot"]
  TABLE --> READER["SHELL:preview_render reader worker"]
  READER --> SEG["decode segment · own ffmpeg child"]
  SEG --> RING["PreviewRing · same sink as live"]
  RING --> PRESENT["delivery → surface or canvas"]
  MISS["playback miss"] --> Q
  DISCARD --> MISS
```

### Diagram 14 — Export

```mermaid
flowchart TB
  UI["UI export workspace · two adapters"] --> CMD["SHELL:octavius_export_start"]
  CMD --> VALID["parse + validate format · canonical config wins"]
  VALID --> FREEZE["freeze Project clone · store lock"]
  FREEZE --> QUEUE["ExportManager FIFO"]
  QUEUE --> WORKER["single export worker thread"]
  WORKER --> PROJ1["project_to_state · render"]
  WORKER --> PROJ2["project_to_audio_snapshot · audio/preflight · transitions dropped"]
  PROJ1 --> PRE["PRE preflight check_snapshot + check_project + transition gate + backend analysis"]
  PROJ2 --> PRE
  PRE --> PROVIDERS["AssetStore + provider map · per cursor"]
  PROVIDERS --> AUDIO["AUD render_audio_streaming → raw f32"]
  PROJ1 --> LOOP["frame loop"]
  LOOP --> EVAL["EVAL evaluate_indexed → evaluate_clip → effect/keyframe/transition/text"]
  EVAL --> GRAPH["RG RenderGraph per frame"]
  GRAPH --> GPUE["GPU execute · pooled textures · one submit"]
  GPUE --> RB["readback / FP16→RGBA8 boundary"]
  RB --> CANON["CanonicalFrame + PTS"]
  CANON --> MUX["MUX ffmpeg stdin · rgba rawvideo"]
  AUDIO --> MUX
  MUX --> YUV["ffmpeg RGB→YUV + metadata + codec profile"]
  YUV --> WORKFILE[("work file")]
  WORKFILE --> VALIDATE["validate · probe + decode one frame"]
  VALIDATE --> PROMOTE["promote work file"]
  PROMOTE --> SAVE["octavius_export_save · copy to destination"]
  SAVE --> DONE["octavius://export-done"]
  CANCEL["octavius_export_cancel"] -.->|"token at frame boundaries"| LOOP
```

### Diagram 15 — Data and control ownership

```mermaid
flowchart LR
  subgraph AUTHORITY["Authoritative state"]
    A1["APP:Store · project, history, clipboard, revision"]
    A2["PB PlaybackEngine · transport anchor during playback"]
    A3["SHELL playback clock · tick source"]
    A4["PCACHE index · baked artifacts"]
    A5["PROTO resource pressure · tier"]
    A6["VCS repository · committed snapshots (disabled in build)"]
    A7["FMT project file · persisted project"]
  end
  subgraph MIRRORS["Mirrors / derived"]
    M1["UI EngineStore · optimistic preview"]
    M2["UI revision mirror · project-changed"]
    M3["ChunkStatusTable · immutable snapshot"]
    M4["FrameStream budgets"]
    M5["Media Panel uploads list"]
  end
  A1 <-->|"dispatch + revision"| M1
  A1 --> A7
  A1 --> A6
  A2 <-->|"mirror SET_PLAYHEAD"| A1
  A3 --> A2
  A4 --> M3
  A5 --> A1
  A1 --> M2 --> M1
  M1 --> M5
  A1 --> M4
```

---

## 7. Repository analyzer snapshot

Run: `python tools/analyze_repo.py --out-dir <temp>` (115,919-byte REPORT.md; the repo was not modified).

### 7.1 Scorecard

| Dimension | Weight | Score | Grade |
|---|---:|---:|---|
| Build & toolchain integrity | 6% | 70.0 | C |
| Test evidence (static proxy — not coverage) | 10% | 87.6 | B |
| CI/CD & verification gates | 6% | 80.0 | B |
| Code quality & maintainability (320/400-line rule) | 10% | 72.4 | C |
| Architecture & wiring integrity | 9% | 50.9 | D |
| Professional parity vs Resolve/Premiere baseline | 16% | 70.0 | C |
| Mathematical & contract correctness evidence | 10% | 89.6 | B |
| Functional completeness (buttons/options wired) | 8% | 99.7 | A |
| Efficiency, duplication & responsiveness design | 6% | 79.9 | B |
| Data integrity & fail-closed model (VCS/publication) | 10% | 65.0 | C |
| Security & supply-chain hygiene | 4% | 83.1 | B |
| Documentation presence & accuracy | 2% | 72.7 | C |
| Release & packaging readiness | 2% | 50.0 | D |
| Repository hygiene & working-tree state | 1% | 46.1 | D |
| **OVERALL** | 100% | **59.0** | **D** |

Score caps: any P0 caps overall at 59; test-evidence < 40 caps at 69. Weights are documented judgment, not measurement.

### 7.2 Relationships

- Rust crate graph: 47 manifests · 2 workspace roots · 59 path edges · no crate cycles.
- TypeScript: 3,152 resolved edges · 74 unresolved relative imports · 12 cycle groups (engine-core ↔ reducer/store/ripple-delete; effect-controls panel group; editor/layout group; export adapter parts; etc.).
- Most-imported TS files: `engine-core.ts` (209), `commands/index.ts` (113), `lib/utils.ts` (81), `dispatch-facade.ts` (74), `native-event-bridge.ts` (71).
- Tauri command surface: defined 254 · registered 321 · called 118 (parser caveat above). 0 called-but-not-registered; 0 defined-but-not-registered; 67 registered-not-defined-in-tree; 150 registered+defined but never called from TS literals (informational: generic `octavius_dispatch` routes many commands).

### 7.3 Professional parity benchmark (Resolve / Premiere baseline)

Parity **70.0/100** · 22 PRESENT · 2 PARTIAL · 8 ABSENT · critical-absent: `multicam_editing`, `node_grading`, `voice_isolation`, `text_based_editing`, `collaboration_multiuser`, `ai_magic_mask_reframe`.

ABSENT: multicam editing, node grading, voice isolation, text-based editing, collaboration/multiuser, AI magic-mask/reframe, generative AI clips, scripting/plugin API.
PARTIAL: immersive audio (2 hits), hardware panels (1 hit).
PRESENT (selected): nested sequences, markers, snapping, ripple/roll/slip/slide trims, Bézier keyframes, HDR grading, color wheels/warper, LUT pipeline, noise reduction, loudness metering, pro audio mixer, speech-to-text, caption formats, mask tracking, effect presets, proxy workflow, hardware acceleration, pro formats/RAW, EDL/AAF/XML interchange, render queue presets, autosave/recovery.

### 7.4 Blockers (analyzer)

**P0**
1. Built-in VCS is disabled in the shell (`VCS_ENABLED=false`) — 34 registered VCS commands error out; feature is library-only until the switch flips.
2. Candidate-project pipeline (`write_candidate`/`save_candidate_version`) has no shell callers — the Tauri shell never drives the publication gate.

**P1**
- 12 TypeScript import cycle groups.
- Root `Cargo.toml` is empty (0 bytes) — dead manifest.
- GATE 2 native-preview parity proof not recorded (`PROOF_RECORDED=false`).
- `unwrap_or(ours/head)` merge-base fallback still present (14 non-test refs; the architecture forbids arbitrary base selection).
- Professional baseline features absent in measured source: `ai_magic_mask_reframe`, `voice_isolation`, `collaboration_multiuser`, `node_grading`, `multicam_editing`, `text_based_editing`.
- 619 own-source files exceed the 400-line project limit (no exception recorded) — largest: `octavius-playback/src/audio_session.rs` (11,467), `export/audio/src/lib.rs` (4,845), `mask-intel/onnxruntime_c_api.h` (4,717), `decoder/gstreamer_provider.rs` (3,945), `octavius-core/src/transitions_registry.rs` (3,467).
- No code-signing/updater configuration in the Tauri bundle.
- No LICENSE file at repository root.
- 15 secret-like hits in test/redaction contexts (manual triage required; values never stored).
- Subsystems `export:bootstrap` and `export:curves-wasm` have source but zero test files.

**P2**
- 59 direct store dispatch sites outside the intended facade.
- Multiple `rust-toolchain.toml` pins (root + `rust/export`).
- No CI lint/clippy/biome job.
- 13 `todo!/unimplemented!` in non-test source.
- 311/559 relative doc links broken.
- 1 literal no-op click handler (snapshot-capture.ts; comments describing fixed bugs inflate the count).
- 647 MiB duplicated in identical-content files (381 duplicate groups).
- Parity weak/absent: generative clips, scripting API, immersive audio, hardware panels.
- 991 `console.log` in production TS.
- Bundle version 0.1.0 vs editor-ui package 1.0.0.

### 7.5 Human-evaluation notes recorded by the analyzer

- Bridge gate executed live: FAIL with exactly 3 allowlist problems (`octavius_audio_session_prep_stats` at `native-audio-transport.ts:498`, `octavius_preview_fetched` at `webgpu-preview-canvas.tsx:412`, `octavius_record_timeline_metric` at `upload-store.ts:75`); all three are registered in `app.rs` (lines 145/173/235). Gate recounts 261 defined = 261 registered. Verdict: governance drift, not runtime breakage.
- Easing math is formula-identical between TS `applyTransitionEasing` (`transitions/easing.ts:59-81`) and Rust `apply_easing` (`transition_eval.rs:857-874`) for all six easings including spring `1-cos(2.5*pi*t)*exp(-4t)`; one asymmetry: TS clamps t to [0,1] and maps non-finite to 0, Rust does not clamp inside `apply_easing` (divergence risk only for out-of-range t).
- Softness conversion happens once at the snapshot boundary (`SOFTNESS_BAND_SCALE=0.15`, `transition_eval.rs:846-855`) after a documented 666× double-conversion bug.
- Responsiveness is engineered: RAF-throttled pointer/seek paths with synchronous exact commit on press/release (`ruler.tsx:311,335`; `playhead.tsx:291`), timeline viewport virtualization (`timeline-tracks-layer.tsx:122`), trailing debounce for zoom geometry, gesture batching ~60/s.
- TypeScript typecheck executed live on the dirty tree: PASS (`tsc --noEmit`, exit 0).
- Preview policy honest but incomplete: `PREVIEW_DEFAULT=NativeOnly` with `PROOF_RECORDED=false` (`preview_default.rs:86,94`), guarded by a test that fails false authority claims.

### 7.6 Cross-cutting evidence

- Duplicate-content groups: 381 · wasted bytes 679,210,293.
- Secret-like hits: 15 in 7 files (pattern-only).
- Parse failures: 55 (JSON/TOML).
- Broken relative markdown links: 311.

---

## 8. OAMR at code level

The runtime architecture the project calls **OAMR** is not one crate. At code level it is the composition of:

| OAMR concern | Code mechanism |
|---|---|
| Single resource authority | `ner-protocol::resource_pressure` (tiers Normal/Elevated/Critical; admission; system headroom latch) |
| Machine observation | `SHELL:resource_governor` (500 ms, one tick, act-on-change) + `SHELL:resource_telemetry` (opt-in ring) |
| Adaptive admission | decoder live windows (1–4/provider, 16/8/4 global), GPU texture-pool budget, export audio window, renderer frame-cache budget, held-media budget |
| Cache residency | `PB FrameCache`, `AudioClipReuseCache`, `MediaProviderCache`, `SnapshotCache`, `FastPathCache`, `PreviewRing`, `PCACHE` persistent store, `ShaderCache`, `MatteCache`, `TemporalFrameCache`, `WaveformCache`, `ContentCache`, `AUD` LRU |
| Preview/bake pipeline | `preview_pipeline` + `preview_loop` + `preview_render` + `octavius-preview-cache` |
| Accounting/telemetry | `ner-protocol::{perf, perf_decoder, perf_import}` rings |
| Process/resource lifecycle | `SHELL:process_lifecycle` job objects, `WorkerSupervisor`, `ShutdownCoordinator` |

Its principle: **one pressure authority consumed by many subsystems**, not competing managers. Two separate mechanisms read the same tier rather than each measuring the machine.

---

## 9. Coverage, gaps and unverified items

**Traced to file:line:** store/state ownership, save/load/recovery, dispatch and revision events, playback frame lifecycle, decoder admission, preview/bake cache, media import and drag/drop, export pipeline, audio live/export, text pipeline, keyframe evaluation.

**UNKNOWN / UNTRACED in this pass:**
- Source-monitor internals beyond its command surface (11 commands).
- Timeline tool internals per tool (file-level path known, per-tool state machine not reconstructed).
- Frontend ORPV v2 admission gate (React side).
- Exact runtime counts of dropped frames / latencies (no instrumented run was performed; instrumentation points identified: `perf-probe`, `protocol::perf`, `preview_perf`).
- Whether ffmpeg's auto-selected RGB→YUV matrix always matches the supplied color tags.
- External reference research (MCP/Firecrawl) was deferred: internal reconstruction has priority, and the specific external questions are now enumerated for a later pass.

**BLOCKED:** direct benchmark against Premiere Pro / DaVinci Resolve is impossible in this environment (neither installed) — same conclusion the analyzer records (parity EN-06).

**Verification performed:** graft graph freshness (`graft check`: OK), the Python analyzer run (into a temp dir, repo untouched), and direct source reads. **No test suite was executed**, and no code was modified by this investigation.

---

## 10. Provenance

- `graft map` / `graft grep` / `graft check` on the existing graph cache (v0.18.0).
- `python tools/analyze_repo.py --out-dir C:\Users\jishu\AppData\Local\Temp\opencode\octavius-analysis`.
- Direct reads of the files cited throughout.
- Classification legend: **S** SOURCE-CONFIRMED · **T** TEST-CONFIRMED (tests not run) · **I** INFERRED · **U** UNKNOWN.

