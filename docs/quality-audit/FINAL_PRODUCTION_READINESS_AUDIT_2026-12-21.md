# Octavius Studio Native — Final Comprehensive Production-Readiness Audit

**Audit date:** 2026-12-21
**Repository:** `D:\Octavius_Studio_Native`
**Branch:** `production-readiness`
**HEAD:** `e0e39ab8d` (`fix(timeline): align track header and lane scroll viewports`)
**Audit classification:** final deep assessment — read-only, evidence-based
**Working tree at baseline and at close:** 117 dirty entries (76 modified tracked files, ~998 untracked, 0 staged). Nothing was staged, committed, reset, stashed, switched or discarded. All pre-existing changes were preserved.

**Method.** The whole system was mapped first (engineering-control documents, workspace manifests, IPC surface, data flows, source layout), then eight read-only investigators covered the 14 production-readiness areas in parallel (timeline; media; audio; rendering/effects/export; persistence/VCS; performance/native lifecycle; UI/AI captions; security/testing/CI). The lead investigator traced the central frontend→IPC→Rust authority path directly, and independently re-verified the highest-severity claims against source before they were accepted. Documentation was treated as a claim; source code as truth. Percentages are engineering estimates derived from source inspection, never runtime measurements.

**Scale facts (measured in this audit):**

| Fact | Value |
|---|---|
| Rust files / lines | 1,760 / 617,408 |
| Rust files over 400 lines / over 1,000 lines | 509 / 100 |
| TS/TSX source files (excluding `node_modules`, `.next`) | 1,473 |
| TS test files | 384 |
| Rust test attributes (`#[test]`, `#[tokio::test]`) | ~6,638 |
| Cargo manifests | 48 |
| Engine workspace members / export workspace members | 15 / 21 |
| Registered IPC commands | 249+ (Readme claim) — single `generate_handler!` in `app.rs` |
| Command-registry entries | ~117 (94 reachable, 14 internal, 10 test-only) |

---

## 1. Executive assessment

Octavius is **a serious, large, real NLE** whose architecture is stronger than its product integration. The central idea works: one UI write path, a typed Rust command registry, a Rust `Store` as sole writer, revision/epoch fencing with idempotent receipts, and an optimistic TypeScript mirror that reconciles declines.

**Genuinely complete and credible**

- Rust authority architecture and revision fencing (`octavius-app/src/dispatch_fenced.rs`, `apps/desktop/src-tauri/src/commands/dispatch.rs`).
- Command capability registry (118 commands: 94 reachable, 14 internal, 10 test-only) and 1:1 IPC registration.
- CPU/GPU render core with real GTX 1650/Vulkan parity evidence (EO08; 0–1 LSB).
- Basic H.264/AAC MP4 export validated by ffprobe and proven by one real end-to-end fixture (exported pixels match the source at 500 ms; decoded AAC peak > 0.05).
- Audio block pipeline and its tests (window reconstruction < 1e-3 for a gain-only effect; keyframed automation sample-exact against export; all ten cpal sample formats).
- IPC security fundamentals: tokenised project I/O, contained paths, credential redaction via `Zeroizing` + OS keyring, export destination not caller-chosen.

**Implemented but not complete**

- Effects, transitions, colour, masks, captions, AI gateway, media lifecycle, performance management.
- The VCS library: ~85% implemented with 580 tests, but **disabled in production** and unreachable from the shipped UI.

**Broken or silently wrong**

- Compound/merged clips render **fully transparent on the GPU path**; hidden video tracks still render. Both P0.
- Sequence/image export is structurally broken in the Tauri path; the final artifact is always named `.mp4` regardless of container.
- `Ctrl+S` is a silent no-op in production.
- Ripple trim bypasses downstream track locks; undo during a batch corrupts history; ripple apply wipes track solo/effects.
- Native crash recovery and VCS are compiled but unreachable (both kill-switches false).
- Post-export validation cannot detect all-black or wrong content, or short audio.

**Missing**

- Proxy generation end-to-end, media garbage collection, a preview parity oracle, measured caption accuracy, live UI/WebView2 E2E, clean-machine installation verification, and a real release artifact.

**Biggest release blockers:** (1) silent wrong-pixel rendering; (2) timeline data-integrity defects; (3) advertised-but-dead product surfaces (VCS, recovery, sequence export, Ctrl+S); (4) CI running a minority of the suites; (5) GPLv3 FFmpeg redistribution without a source offer.

---

## 2. 14-area scorecard

**Impl** = required functionality exists and is integrated. **Verif** = adequately tested/qualified. **PR** = production readiness (both met).
Class: A complete · B implemented, partly verified · C partial · D implemented but defective/disabled · E missing · F experimental · U unknown.

| # | Area | Impl % | Verif % | PR % | Class | Confidence |
|---|---|---:|---:|---:|---|---|
| 1 | Core editing engine & timeline | 85 | 57 | 48 | B | Medium |
| 2 | Media management & compatibility | 72 | 28 | 20 | C | Medium |
| 3 | Audio engine | 90 | 65 | 58 | B | Medium |
| 4 | Effects, compositing & creative tools | 73 | 42 | 31 | C | Medium |
| 5 | Export & delivery | 80 | 52 | 42 | C | High |
| 6 | Project files, autosave & recovery | 80 | 40 | 32 | C | High |
| 7 | Version control & project history | 40 | 10 | 4 | D | High |
| 8 | Performance & resource management | 85 | 42 | 36 | C | Medium-High |
| 9 | UI & interaction reliability | 80 | 37 | 30 | C | Medium |
| 10 | Captions, transcription & AI | 75 | 42 | 32 | C | Medium |
| 11 | Stability & native integration | 72 | 32 | 23 | D | Medium |
| 12 | Installation, updates & distribution | 70 | 15 | 11 | U | Low |
| 13 | Security, privacy & licensing | 80 | 55 | 44 | C | Medium-High |
| 14 | Testing, CI & release engineering | 60 | 40 | 24 | D | High |

**Sub-scores worth separating**

- VCS **library**: 85 / 55 / 47 (B) vs VCS **product surface**: 40 / 10 / 4 (D).
- Project-file serialization: 90 / 50 (B) vs native autosave/recovery: implemented (~85–95) but unreachable (D).
- Audio: 90 / 65 (B), the strongest large subsystem. Media compatibility verification (28) is the weakest non-dead area.
- Installation/distribution is **U**: configuration exists but has never been exercised on a clean machine.

---

## 3. Per-area findings

### AREA 1 — Core editing engine and timeline

**Execution path (as implemented):** UI factory (`engine/commands`) → `dispatchEditorCommand` (`bridge/dispatch-facade.ts:232-382`) → synchronous local `engineStore.dispatch` (optimistic preview; `skipHistory` forced under native authority) → `isNativelyRoutable` → `CommandMailbox` priority queue → `octavius_dispatch_fenced` (`native-content-driver.ts:397-495`) → `Store::dispatch_fenced` (`dispatch_fenced.rs:219-333`): fence check, `OperationClass`, reducer, history, revision bump. Clipboard endpoints bypass this via `octavius_clipboard_*` → `Store::dispatch`. `project-changed` carries revision + changed slices; full hydration happens at gesture boundaries. Undo/redo: `octavius_undo/redo` → `Store::undo` → `History` → re-read + `LOAD_PROJECT` hydrate. Source of truth is the Rust `Store`; the TS store is an optimistic mirror (and the sole store off-shell).

**Confirmed findings**

- Registry: 118 commands; 94 `Reachable`, 14 `Internal`, 10 `TestOnly` (`OVERWRITE`, `ROLL`, `SLIP`, `SLIDE` + 6 `MASK_ASSET`).
- `ROLL`/`SLIP`/`SLIDE` have Rust reducer arms but no TS command case and no UI producer.
- History: bounded inverses (Clips/Patch/Split) with snapshot fallback, 120 depth, transactional pop-on-success.
- Undo failure wedges history: on `apply == false` the entry stays at `past.back()` forever and every older entry becomes unreachable.
- Undo during an open batch is unguarded; `end_batch` then records the undone state as a batch edit.
- Lock-coverage divergence on ripple trim: TS checks every affected clip; Rust's central guard checks only the primary clip + link group, while `compute_trim_edge` moves every downstream clip on every track with no lock check.
- Three display→source mappings disagree on speed/reverse clips (TS overwrite; Rust overwrite via `source_at_ms`; split/trim via `timeRemap% × playbackRate`).
- `apply_ripple_delete_plan` rebuilds tracks with `solo: false, applied_effects: vec![]` (TS preserves them).
- Stale ripple plan reports success and pushes a snapshot undo entry for no change; `empty_range` ignores `moves`.
- Shift+Delete performs a normal delete *and* opens ripple preview.
- Double-C: second `C` splits the first selected clip; if it is not under the playhead it returns null instead of falling back to the clip beneath; razor click frame-snaps, double-C does not.
- Fenced dispatch never calls `dispatch_store_local` outside a batch.
- `paste_effects_from_clipboard` mutates project/history without bumping revision, so no `project-changed` is emitted.
- `BatchMemberGuard` RAII poisoning has no production caller.
- `delete_clips_linked` returns `true` even when nothing was deleted.

**Deleted-clip-reappearing mechanism:** real by design. A native decline triggers `reconcileNativeDecline` → full hydrate from Rust truth. Any TS/Rust divergence or no-op return can surface it. The specific trigger is **suspected**, not reproduced.

**Test evidence:** Rust reducer tests (13 edit-op, 9 trim, 18 ripple, history round-trips, ~25 dispatch/history/clipboard), shared parity replay (`octavius-app/tests/parity_replay.rs`, 25 actions), bridge/drop wire contracts; TS ripple-delete (24), split/trim source-time, clipboard batch, facade contract, timeline overwrite, native batch, transition-id parity. Not covered: downstream-lock ripple, undo-during-batch, failed-undo recovery, reverse/speed overwrite parity, Shift+Delete, double-C fallback, track flags across ripple, real-device E2E.

**Classification: B** — implemented and unit-verified, not integration-verified.

---

### AREA 2 — Media management, compatibility and storage

**Data flow (as implemented):** picker → `handleFileUpload` (`upload-store.ts:1251`) → `octavius_import_media` or `octavius_ingest_blob_*` → `asset_store::ingest_media_file_as_timed` streams and hashes into staging, then publishes at `<base>/project-<id>/assets/<hash16>.<ext>` → ffprobe record (10 s budget) → `ADD_MEDIA_ASSET` dispatched by Rust (`media_ops.rs:364`), mirrored by the webview together with `ADD_UPLOAD` under the same id → clips carry `details.src` and `details.nativePath` → preview resolves through the project media record into GStreamer (video) or `ImageProvider` (stills); export/audio use FFmpeg (audio tries Symphonia first).

**Physical locations (from code)**

- Project media, extracted WAVs, Audio Lab previews: `%APPDATA%\studio.octavius.editor\projects\project-<id>\assets\`.
- Blob staging: `%TEMP%\octavius-uploads\<uuid>.part` (never swept after a crash).
- Preview segment cache: `%LOCALAPPDATA%\OctaviusStudio\cache\preview-render\v1` (this host: 689 files / 231.6 MB; policy 10 GiB).
- Matte staging: `%TEMP%\octavius-matte-staging`; waveform peaks are RAM-only LRU; thumbnails go to a caller-supplied dir.

**Confirmed findings**

- **Three media inventories with independent writers:** `Project.uploads`, `Project.media_assets`, opaque `Project.assets` (plus `ui.folderVideos`). `REMOVE_UPLOAD` deletes only uploads; **no remove-media-asset command exists in either language**. `ADD_MEDIA_ASSET` is idempotent by id; `ADD_UPLOAD` blindly prepends.
- **Save rewrites the inventory:** `save_project_atomic` prunes track refs and synthesizes missing mediaAssets from clip details; the in-memory store is untouched, so file and memory can disagree. VCS persistence writes the bare project without synthesis.
- **Adoption duplicates records:** every boot, reconcile imports media under a fresh uuid and then dispatches `addMediaAsset` under the upload row id. Its own documentation records historic orphan accumulation (one unreferenced asset per open).
- **Browser/research import adds mediaAssets only** (no upload row).
- **Explaining 11 uploads vs 41 mediaAssets:** the mechanisms above make uploads a strict subset in normal use (deletion, adoption orphans, library-only imports, save synthesis). The exact composition of the observed project is **unverified** without its JSON; a documented analogue exists in the four-panel audit (mediaAssets 35, uploads 5).
- **Extracted audio:** `octavius_extract_audio` overwrites the WAV's real probe with `{"extracted_from":…}`; load normalization moves it under `extra` while dedupe reads the top level, so dedupe cannot match after reopen. The dedupe branch returns `duration_ms: existing.duration` although `MediaAsset.duration` is **seconds**, collapsing the companion trim to duration/1000 ms.
- **Trim/split create no physical copies** (clip records only).
- **No media GC:** `AssetRegistry::unreferenced_assets` has no production caller; deleted uploads leave files and assets forever.
- **Proxy is not implemented end-to-end:** `ProxyBinding`/`attach_proxy`/`effective_playback_path` are used only in `registry.rs` tests.
- **Native relink/offline is library-only:** the shipped relink is TS and trusts the user-picked replacement without SHA-256 verification.
- **Preview cache identity is sound:** keys include renderer build id, profile and asset fingerprints; boot reconcile removes orphans/temp.
- **VFR is probed but unused:** decoders use average fps.
- **Suspected:** GStreamer negotiates `RGBA64_LE` for >8-bit sources but the GPU tail caps `format=RGBA`.
- **`adoption-dialogs.tsx:120`** indexes the mediaAssets array by asset id → always `undefined`.
- **Thumbnail command** has no UI caller.

**Format compatibility:** real fixtures in the repo are two H.264/AAC MP4s, a WAV and a generated PNG. Nothing exercises ProRes, DNxHR, H.265, AV1, MP3, Opus, image sequences, true VFR, mixed rates/resolutions or >8-bit media. The muxer profile matrix declares legal pairings (legality, not encoder availability). Decoder support is entirely host plugin/FFmpeg dependent: preview video is GStreamer `decodebin`, export is FFmpeg with runtime capability probing.

**Classification: C** — import/probe/hash/store core real and well tested; inventory lifecycle, proxy, GC and format verification incomplete.

---

### AREA 3 — Audio engine

**Active pipeline:** `native-audio-driver.ts` → `octavius_audio_session_create` → `resolve_project_media` → `AudioSession::create_at` → snapshot → per-clip `prepare_dry_clip` or `prepare_audio_window` → `render_clip` → `finish_create` → render worker mixes 128-frame blocks through racks into the lock-free `PcmRing` → cpal callback or headless fill.

**Export:** `render_audio_streaming` → `SourceReader` (Symphonia→FFmpeg) → streaming rubato → rate stage → clip rack → track racks → master true-peak limiter. Loudness analysis is measurement only; no normalization is applied by default.

**Legacy:** `audio_sink.rs` `CpalSink` renders the whole project once; gated by `legacy-audio-sink`, not enabled in the desktop build (production preview sink is `NullSink`). Whole-timeline `render_audio` survives only for that sink and tests.

**Confirmed findings**

- **Instrumentation:** `audio_session.rs:2251-2263` prints `prep_us`, `assemble_us`, `finish_us`. Documented evidence: prep 2.37–3.50 s of a 2.38–3.53 s total with `clips=2`, 7.68 MB PCM; the 2.6–34 s range is the same phase.
- **What prep contains:** Symphonia range decode, one-shot rubato `SincFixedIn` (256-tap Blackman-Harris²), trim copy, linear rate conversion, stereo downmix, measurement injection with full L/R clones, and a full rack render. The exact hot-spot split is **unverified** (no profile data in the repo).
- **Full rebuild on edits:** any revision change recreates the session on next play; live parameter edits are incremental via mailbox, structural edits are not.
- **Windowed clips never reuse the cache**, and the reuse key includes display range, details, effects, track effects and keyframes, so moving a clip invalidates decoded PCM.
- **Effects computed twice:** once at prep (`render_clip`) and again per block (`mix_block_clip`).
- **Up to ~8 PCM-sized copies per clip** (decode, deinterleave, rubato internal, re-interleave, trim, rate, planar stereo, measurement clone, render copy).
- **One-shot resampler:** fresh per clip, never flushed, no delay compensation; internal buffer is clip-sized. Tail loss is acknowledged in a test comment.
- **Device-rate fallback** plays a 48 kHz buffer at the device rate; the code itself documents a slight pitch/speed shift.
- **Duplicated cpal output code:** two stream builders and two format-dispatch macros.
- `rust/engine/crates/octavius-audio-session` and `octavius-audio-transit` are **empty directories** with no manifest or source; the real session is `octavius-playback/src/audio_session.rs`.

**Other defects:** 5 s windows restart effect state (stateful effects discontinuous across boundaries and divergent from export); per-block heap allocations on the audio worker; (suspected) keyframed rate above the static rate can truncate the clip tail; (strongly supported by math) Hann analysis + Hann synthesis at 50% overlap yields ≈ +3.5 dB at unity gain in noise reduction; volume heuristic treats (1,100] as percent, so linear gain 2.0 becomes 0.02.

**Test evidence:** 81 tests in `audio_session.rs`, plus sink/export/chain and DSP suites. They prove window reconstruction, keyframed automation parity, live re-render, seek-without-re-render, cpal formats, BS.1770, limiter ceiling and downmix math. Missing: stateful effects across window boundaries, resampler spectral/delay accuracy, multichannel session E2E, preview/export loudness parity, device-rate fallback, low sample rates, golden EQ/noise-reduction response, and a prep-time budget regression test.

**Classification: B** (implementation ~90%, verification ~65%) with bounded medium defects.

---

### AREA 4 — Effects, compositing and creative tools

**Production paths:** preview and export share `EvaluationEngine` + `RenderPipeline` over the same `ProjectState`; only transport/ring/presentation differ. The rendering profile is selectable, so FP16 is not export-only. CPU-only effects (28 kinds, `protocol/effect_backends.rs`) are routed per frame to CPU in RGBA8 and rejected explicitly in FP16; 27 blend modes are implemented; `EffectKind` has 156 variants; `CPU_EFFECT_KINDS` has 128 entries.

**Confirmed findings**

- **23 unreachable transition patterns:** `preflight/src/capability/transitions.rs::TransitionKind::from_str` has 158 literal arms but 135 distinct strings; 23 later arms can never match (e.g. `"ocx-panel-wipe"` matches an earlier arm, so the later `PanelWipe` arm is dead). `as_str`→`from_str` round-trips to the wrong variant for those. The round-trip test covers only 17 safe kinds.
- **Transition allowlist has no current parity evidence:** 155 kinds in `VERIFIED_TRANSITION_KINDS`, 69 in `verify/parity-verified.json` (generated 2026-08-21), 68 static TS entries. The generator and WebGL preview oracle were removed; `verify/promote.mjs` does not exist. Three kinds in the export allowlist (`ocx-linear-wipe`, `ocx-soft-wipe`, `ocx-neon-wipe`) are declared `BROKEN_ENTRY_KINDS` (nondeterministic/divergent) in the parity test.
- **Golden parity is native-GPU self-comparison, not a preview oracle:** manifest entries say `"source": "native-gpu"`, and a missing golden is bootstrapped from GPU output.
- **CPU-only effects are routed, but there are genuine CPU/GPU divergences** (e.g. merged clips below).
- **Dead code:** `RenderGraphCache`, `TransitionCache`, `renderer/src/parallel.rs` (no callers), `ner-capabilities` (no dependent crate).

**Classification: C** (effects/compositing ~73/42; transitions ~70/30; colour ~70/45; text ~85/57; masks ~57/37).

---

### AREA 5 — Export and delivery

**Production path:** `octavius_export_start` → `ExportQueue` → `spawn_export_worker` → `ner_runtime::run_export_job`: preflight + fail-closed transition blockers → streamed audio mix to `.f32le` → evaluation → `RenderPipeline` (GPU first, CPU fallback, per-frame CPU routing) → frames streamed as RGBA8 into ffmpeg → ffprobe validation → backup-swap promotion.

**Legacy/duplicate paths:** `runtime/src/job.rs` (WS-coupled, test-only), `octavius-playback/src/export_chain.rs` (no desktop caller), `bake_job.rs`/`package_job.rs` (not in the production lib), excluded `bootstrap` launcher.

**Confirmed findings**

- **Sequence export is structurally broken in the Tauri path:** output is always `{work_root}/{job_id}.mp4` with no `%` pattern, so `mux_sequence` bails; the UI still offers PNG/EXR/DPX/JPEG/Targa.
- **Final artifact is always `.mp4`-named** regardless of MKV/MOV/WebM/MXF content.
- **Encoder capability registry is never populated** (`snapshot` sets `encoders: Vec::new()`), so the UI disables "Native H.264"; `h264enc`, `h264-backend`, `bitstream` are empty untracked directories and `native-h264` is refused by config validation.
- **Settings accepted then ignored:** `video.accel`, `gpu`, `output.overwrite`. Default colour signalling emits only `-color_range`.
- **Validation accepts wrong content and short audio:** it checks container, dimensions, audio *presence*, duration, frame count, and one mid frame that is only asserted non-empty. All-black or wrong-clip content passes; there is no audio-duration check and short audio passes because container duration follows video.
- **Compound/merged clips render transparent on GPU** (`render-graph/builder.rs:1134-1146` emits alpha-0 `SolidColor` for `ClipType::Merged`; the CPU renderer has `render_merged_clip`; no routing was found). **Verified directly by the lead.**
- **Hidden video tracks still render** (`hidden` is copied into the snapshot but never read by evaluation/renderer; audio does honour mute/solo). **Verified directly by the lead.**
- **P2/P3:** ffmpeg stderr not drained in buffered mux paths (pipe-fill deadlock risk); SAM2 checkpoints absent and a hardcoded `D:/Octavius_Studio_Native/checkpoints` path is probed, with a production `println!` in tracking; `promote_output` is two renames (a crash can leave the final path missing while `.bak` exists); frame-count validation silently skips when ffprobe lacks `nb_frames`; cancellation is not checked during `finish()` or ffprobe validation.

**What the MP4 actually proves:** correct container/codec/dimensions, plausible duration and frame count, one decodable non-empty mid frame; and in the e2e fixture only, source-matching pixels and audible audio. It does not prove effects/transitions/masks/captions/keyframes/grading preservation, preview parity, audio duration/sync or determinism.

**Classification: C** (export ~80/52; confidence high).

---

### AREA 6 — Project files, autosave and recovery

**Five separate mechanisms exist**

1. **LocalStorage autosave** (800 ms debounce, guarded) — the only live cross-launch persistence; its own comment says so.
2. **Plain project file** — bare `Project` JSON, no envelope (`encode_project_file` → `serde_json::to_vec_pretty(project)`).
3. **Native recovery journal** (`RecoverySession`) exposed through VCS commands.
4. **VCS versions** (content-addressed DAG).
5. **Undo/redo history** in the native Store.

**Confirmed findings**

- **Atomic write is correct for the common case:** same-directory PID+counter temp, `sync_all`, Windows rename retry, temp removed on failure. Directory fsync is a documented no-op on Windows.
- **The primary project file has no schema version:** `CURRENT_SCHEMA_VERSION = 1` and `MIGRATIONS` is empty, but the file actually written is bare JSON; `TooNew/TooOld/InvalidSchemaVersion` apply only to enveloped payloads. `Project` has no `deny_unknown_fields`, so a future bare file loads with unknown fields dropped and is re-saved lossily.
- **Native autosave ring is dead code:** no callers outside tests.
- **Recovery session lifecycle is incomplete:** `shutdown`/`mark_clean` have no production callers; the session is never cleared on new/open/save/hydrate; a clean exit can leave `clean_exit=false` plus a snapshot, and the OS lock persists across project switches until process exit.
- **Crash recovery is unreachable in production:** the dialog calls `scanRecovery()`, which returns `[]` under the TS kill-switch; the navbar 5 s poll never writes a snapshot. The four recovery commands are exempt from the *Rust* switch but blocked by the *TS* switch.
- **Ctrl+S silently does nothing:** bound to `nativeVcsClient.saveVersion()` (verified at `apps/editor-ui/src/features/editor/navbar.tsx:126`), which returns null; `preventDefault()` suppresses any fallback. File > Save still works.
- **No cross-process lock** on the user project file: last writer wins.
- **Save Copy** keeps the same project id and asset directory, so copies are not self-contained.
- **`octavius_project_load` sets `saved_revision = revision`**, so a freshly opened unversioned file is treated as VCS-clean.
- **`octavius_project_hydrate` skips the publication gate** and leaves the boot project marked dirty.

**Test evidence:** `octavius-format` has 32 tests (round-trips, v1 preservation, TooNew, u64 overflow, repairs, atomic replace/original preservation, autosave rotation, recovery debounce, scan/discard) plus recovery preservation and candidate-security integration tests. They do not prove ENOSPC, power loss, cross-process saves or the end-to-end recovery UI.

**Classification: B for file format, D for autosave/recovery as product features.** Area aggregate ~80/40.

---

### AREA 7 — Version control and project history

**Confirmed findings**

- **Both VCS kill-switches are false in release:** `state/core.rs:44-46` (`VCS_ENABLED` true only under `cfg(all(test, feature = "vcs-test"))`) and `native-vcs-client.ts:29` (`const VCS_ENABLED = false`). The shell returns "Octavius built-in VCS is disabled in this build."; the TS client returns null for every VCS command.
- **34 VCS commands are registered**, but none is reachable from the shipped UI; a contract test asserts the disabled defaults.
- **The VCS library itself is substantial and fail-closed:** `Repository::open_or_init` refuses to initialize over prior-use evidence or a missing refs manifest; object reads validate 64-hex ids, bounded size and SHA-256; combine fails closed on ambiguous merge base, unrelated histories and stale expected HEAD; switch refuses a dirty tree; restore verifies the materialized hash.
- **No clone or branch-delete operation exists.** The CLI covers status, create/switch branch, save, milestone, combine, diff, revert, restore, GC and verify.
- **Restore/rollback/combine/recover replace the live store without re-checking revision** after the async native operation (edits made meanwhile are silently overwritten).
- **Test evidence:** 580 `#[test]` in 103 integration files plus 40 in source, including subprocess crash boundaries, journal integrity, refs-manifest CAS, merge suites, GC safety and cross-process locking. **Read, not executed in this audit.**

**Classification: B for the library; D for the product surface.**

---

### AREA 8 and AREA 11 — Performance, resources, native integration and lifecycle

**Startup:** probe stages → GStreamer configure/init (mandatory) → decoder-safety marker → assets base → resource-governor thread (500 ms) → opt-in telemetry → `PreviewRenderService::new` synchronously on the setup thread → playback clock thread → render loop (render worker, snapshot rebuilder, decode warmer, delivery worker) → startup watchdog (120 s default) → setup exit; window paint follows setup.

**IPC:** one macro shared by production and headless tests; 275 unique command names, no duplicates. `octavius_ping` marks `IpcReady`.

**Queues/owners:** FrameScheduler → bounded render scheduler (1 active/8 pending, newest-wins) → `PreviewRing` (4, max 8, newest-wins) → delivery with 64 MiB soft / 256 MiB hard inflight budgets and explicit backpressure. Decoder: one provider per source, conflict-coloured cursors, `MAX_LIVE_STREAMS=2`, `MAX_WINDOWS=2`, per-window queue 8 frames, appsink 2, memo 64 MiB. GPU: transient pool, 256 MiB last-good-media cache, device-loss callback → retire slot → CPU fallback. Audio: 5 s prep windows, 96 MiB retained / 128 MiB reuse budgets (halved/cleared under pressure), 48 MiB sync prep.

**Confirmed findings**

- **ShutdownCoordinator is disconnected.** Defined at `process_lifecycle.rs:175`; the only use is its own test at line 235 (**verified directly**). `PreviewRenderHolder::shutdown` has no caller. Chromium `destroy` is only reachable from the explicit host-destroy command. `RunEvent::Exit` only clears the decoder marker. Preview bake/reader workers, Chromium and the coordinator are not stopped on exit.
- **Startup numbers are real instrumentation:** setup-exit 4,467 ms; first ipc-ready 5,303 ms; second ipc-ready 384,101 ms. Across six logs, preview-service-bound − governor-started = 3,173 / 3,697 / 8,076 / 3,699 / 8,539 / 8,430 ms; setup-exit ranged 4,467–11,513 ms. The exact "3.158 s" figure is not in the repository; magnitude confirmed, exact figure unverified.
- **The second ipc-ready is an instrumentation artifact:** each `octavius_ping` appends an `IpcReady` record (**verified**: `commands/system.rs` calls `startup_probe::mark_global`). Not a second startup event.
- **The watchdog has fired in practice:** ipc-ready at 149,686 ms and 114,088 ms against a 120 s default.
- **Preview startup cost is real and variable:** `PreviewRenderService::new` calls `PreviewArtifactStore::open`, which already runs `reconcile()`, then calls `store.reconcile()` again (**verified**: `store.rs:159` and `service.rs:259`). Reconcile SHA-256s every servable artifact (this host: 689 files / 231.6 MB) on the main thread before first paint.
- **Two decoder cursor slots is by design** (`MAX_LIVE_STREAMS=2`, `MAX_WINDOWS=2`). The primer path gets a typed capacity-exhausted deferral; the live `get_frame` path with a full pool kills every stream and respawns. Prior audit docs record six deferrals in ~1.5 s with two live windows on software decode; one recorded run shows zero.
- **Software H.264 policy is active on this host:** the `hw-decode-session.marker` exists ("armed pid=4588") and demotes every H.264 decoder except `avdec_h264`/`openh264dec`; only `RunEvent::Exit` clears it. Any non-clean exit latches software decode until `OCTAVIUS_HW_DECODE=force-hw`.
- **Hardware qualification is tiered, not hardcoded:** measured host 7.84 GiB RAM, GTX 1650 4 GB, i5-10300H. Frame-cache thresholds ≥14 GiB / ≥7 GiB; preview edge 1920/1280/640; pressure thresholds are relative fractions plus commit headroom. The code checks ≥2 GB VRAM; "GTX 1650" appears only in comments.
- **Child-process ownership is incomplete:** only media-extraction FFmpeg is assigned to the job object; decoder, clipping and caption FFmpeg children are not, and clipping/captions are not cancellable during `.status()`.
- **Preview workers have no panic supervision** (only the bake worker catches panics).
- `PreviewRenderQueue::reap` has no production caller → terminal jobs accumulate for the process lifetime.

**Classification: Area 8 C (85/42); Area 11 D/U (72/32).**

---

### AREA 9 and AREA 10 — UI reliability, captions, transcription and AI

**Confirmed findings**

- Caption generation, cancellation, model install and SRT/VTT import are wired end to end in source (whisper-rs, offline after a one-time pinned model download; models are not in the repo).
- **No live UI/E2E evidence:** the editor tests are `node:test` files with zero jsdom/testing-library/Playwright specs; interaction reliability rests on pure-helper unit tests and static `readFileSync` assertions.
- **Caption accuracy unmeasured:** the real-audio eval is `#[ignore]`, fixtures are reference-only, no WAV/model is committed (matches KI-20).
- **Menu shortcut labels are largely false affordances:** 26 shortcut labels in `menu-bar.tsx` and 19 in `catalog.ts` against 9 registered `useShortcut` sites; Ctrl+A, Ctrl+T, Ctrl+D, Ctrl+K, Ctrl+Alt+C, G, S, Ctrl+U, Ctrl+R have no handler.
- **Silent no-op:** caption words regroup dispatches `LAYER_DELETE`/`ADD_ITEMS` through an event bus with no subscribers, while the panel display already updates.
- **Scoring floor:** the semantic score is a constant 1.0 in every mode, so with `semantic_weight=0.6` the dual score can never fall below the 0.6 fallback threshold; chunk acceptance rests on `quality_validate` alone.
- **Pitch-preserving time-stretch throws "not supported"** even though `soundcraft-dsp` has an offline time-stretch implementation (capability not wired).
- **AI voice panel has no generation backend** (always fails). LLM caption refinement is an `IdentityRefiner`.
- Progress listener leak in the caption header (unlisten only on success); whole audio held in RAM plus per-chunk copies; captions hardcode a Google Fonts URL despite a bundled font; several preferences are "not implemented in this build"; `transcribe_media` without `applyToTimeline` returns counts only; cancellation is honoured only between chunks; bare-key tool shortcuts lack dialog/menu guards and `e.repeat` checks.

**Feature status (A integrated · B implemented, verification incomplete · C partial · D experimental · E absent · F broken · U unverified):** offline transcription B; word-level timing B; caption generation B; caption editing B; words-panel regroup **F**; power words B; Hindi/English/Hinglish C; SRT/VTT import A; SRT export C; caption rendering B; model management A; LLM refinement E; AI chat/tools/gateway B; AI voice C; browser agent B.

**Classification: Area 9 C (80/37); Area 10 C (75/42).**

---

### AREA 12 — Installation, updates and distribution

Configuration exists (Tauri packaging, bundled FFmpeg and GStreamer trees, WebView2 dependency, app-data paths, pinned versions), but **no clean-machine install, upgrade, rollback or uninstall test exists anywhere in the evidence**. Runtime dependencies are bundled deliberately, yet distribution correctness, upgrade behaviour and user-data preservation are **unverified**. The bootstrap update path downloads and extracts a ZIP without hash or signature verification (see Area 13). The "Windows Release Gate" workflow triggers on push/PR, never a tag, and builds no installer.

**Classification: U** (implementation ~70 by configuration presence; verification ~15).

---

### AREA 13 — Security, privacy and licensing

**Trust boundaries (source-inspected)**

- Webview→IPC capability is limited to window `main` with `core:default`, window ops, `dialog:default`, `fs:default`; headless IPC boundary tests exercise real Tauri dispatch against the production handler list.
- Project file I/O: the renderer never supplies a path. A native dialog issues a single-use token consumed before I/O. Export writes are job-id scoped and ignore caller paths. Path containment canonicalizes against a server-owned root. Blob uploads use UUID `.part` names.
- Atomic writes use `create_new(true)` temp names, fsync and rename; no symlink-following writes.
- Media fetch: HTTPS-only, userinfo rejected, private/loopback/link-local literal IPs blocked, redirects re-validated per hop. Browser navigation has a scheme fence with documented loopback rationale and RFC1918 blocking. AI provider URLs require HTTPS (HTTP only loopback).
- Process invocation: production FFmpeg/GStreamer/PowerShell calls use Rust `Command` argument arrays, never shell strings.
- Secrets: `Zeroizing`, OS keyring only, no getter, regression-tested redaction.

**Confirmed findings**

- **S2** Bundled FFmpeg is **GPLv3** (verified: `ffmpeg-9.0.2-essentials_build/LICENSE.txt`; bundled via `tauri.conf.json`) and no corresponding-source offer/notice was found.
- **S2/S3** `deny.toml` suppresses zip extraction advisories on a rationale ("ner-runtime only writes zips") contradicted by `bootstrap/src/install.rs`, which downloads and extracts a ZIP with no hash/signature check (verified). Zip-slip is mitigated by `mangled_name()`.
- **S3** SSRF DNS gap: only literal IPs are checked; a public hostname resolving to loopback/private space is not re-checked after resolution.
- **S3** CSP allows `script-src 'unsafe-eval' 'unsafe-inline'`, `connect-src https:`, and asset scopes cover `$HOME/Downloads`, `$HOME/Videos`, `$TEMP/native-export`.
- **S3/S4** FilmCraft-derived vendored code cites donor paths but no MIT/Apache notice text exists outside the untracked donor tree; rnnoise keeps its BSD-3 `COPYING` in-crate but has no app-level third-party notice; Remotion packages remain in `package.json` with commercial terms if shipped.
- **S4** Navigation URL validation does not block 100.64/10 (media fetch does) and permits loopback by design.
- No S0/S1 finding was established.

**Privacy:** telemetry is opt-in instrumentation, but full data-flow tracing of telemetry/AI trace logs was not completed → **U**.

**Classification: C** (implementation ~80, verification ~55).

---

### AREA 14 — Testing, CI and release engineering

**CI workflows:** `bridge-wiring-gate` (negative tests, historical-instruction guard, then the gate requiring every UI `octavius_*` invoke to be allow-listed with a reason and an existing contract test); `engine-workspace-gate` (vendored-deps gate, `cargo metadata --locked`, retired Transit absence, editor **typecheck only**); `canonical-parity` (path-filtered Rust canonical text goldens, transition GPU parity, a 500 ms perf budget that includes cargo overhead); `windows-release-gate` (vendored gate, bridge gate, timeline parity across 8 rates, `octavius-core/media/format/app --lib`, and five shell filter groups).

**What a green gate proves:** only that subset. It does **not** prove the editor suite (29 known-red, never run in CI), the full shell (1,386 tests; ~5 filter groups run), the full engine (2,866; four packages `--lib`), the full export workspace (2,375; only path-filtered parity), any packaged/bundled app run, audio fidelity, playback, VCS crash/recovery suites, or browser tests.

**Test inventory:** ~6,638 Rust attributes (engine 2,866; export 2,199 + 176 integration; shell 1,386; vendor 12; 12 ignored); 384 TS test files (~3,192 declared cases; last recorded full run 4,144 tests / 4,115 pass / 29 fail). The declared-case and executed-test counts are not reconciled.

**Flaky/stale/duplicate:** the 500 ms perf budget includes cargo invocation overhead; the canonical-parity push trigger omits transition paths present in the PR trigger; 63 of 66 `verify/*.mjs` are manual one-off probes; 29 known-red editor tests mask new regressions; 12 ignored Rust tests.

**Missing critical coverage:** export content validation beyond canonical text/transition goldens, audio fidelity, crash recovery in CI, broad timeline parity, and any E2E of the production execution path.

**Classification: D** (implementation ~60, verification ~40).

---

## 4. Cross-subsystem integration map

```
 USER
   │
   ▼
apps/editor-ui  (Next.js 16 / React 19 / TS)
  EngineStore (optimistic mirror) ── reducer.ts (2,144 lines)
  React UI (timeline, panels, player, export)
        bridge/dispatch-facade.ts  ← ONE write path
          ├─ local TS dispatch FIRST (preview only under native authority)
          ├─ native-command-scope → CommandMailbox (priority queue)
          └─ invoke octavius_dispatch_fenced / octavius_dispatch
   │
   ▼  Tauri 2 IPC  (249+ commands, app.rs generate_handler!)
apps/desktop/src-tauri
  ├─ Store (Rust authority: project + undo history + clipboard)
  ├─ octavius-format (atomic write, recovery journal)
  ├─ octavius-vcs (DAG, merge)              ← kill-switch OFF in release
  ├─ octavius-playback (clock, audio session, frame cache, scene)
  ├─ preview pipeline (scheduler → ring → delivery → FrameStream)
  ├─ export manager → ner-runtime
  ├─ browser host (owned Chromium 157) · AI gateway (keyring secrets)
  └─ AppState (54+ fields)
   │
   ▼
rust/engine (15 crates)                    rust/export (21 members)
  octavius-core   model, 118 commands, reducer, history
  octavius-app    Store, timeline ops, persistence, export manager
  octavius-media  hash/probe/registry      snapshot → preflight → evaluation
  octavius-playback audio session, scene  → render-graph → gpu (wgpu) / CPU
  octavius-format envelope, atomic, recovery → encoder → audio → muxer
  octavius-vcs    DAG, merge              → decoder (GStreamer preview / FFmpeg export)
  craft-*, rnnoise, soundcraft-dsp        → color, mask-intel (ORT), effects, curves
```

**Data flows**

- **Media:** picker → `ingest_blob_*` (temp `.part`, hashed) → `project-<id>/assets/<hash16>.<ext>` → ffprobe → `ADD_MEDIA_ASSET` + `ADD_UPLOAD` → clip `details.src`/`nativePath` → GStreamer preview / FFmpeg export.
- **Audio:** clip → decode → rubato → downmix → rack FX → 128-frame ring → cpal; export shares the leg plus a master limiter.
- **Render:** `ProjectState` → evaluation → render graph → GPU (FP16/RGBA8) or CPU → `RenderedFrame` → encoder (explicit RGBA8 boundary).
- **Export:** queue → preflight/blockers → streamed audio + frames → ffmpeg mux → ffprobe validation → backup-swap promotion.
- **Persistence:** bare project JSON + LocalStorage autosave + recovery journal + VCS store + in-memory undo history (five mechanisms).
- **Workers:** playback clock, render loop, delivery, decode warmer, bake workers, Chromium, FFmpeg children.

**Integration risks at boundaries**

1. Timeline→Rust: two reducers with one scripted parity harness; divergence is real (source-time mapping, lock coverage).
2. Media→persistence: three inventories, independent writers, save-time synthesis changes the file relative to memory.
3. Preview→export: no preview oracle remains; golden parity is native-GPU self-comparison.
4. Effects→export: CPU-only routing differs by profile; merged clips blank on GPU.
5. Project→VCS→restore: async restore can overwrite edits made meanwhile.
6. Worker lifecycle→shutdown: no single owner of workers/children.
7. AI→captions→timeline→export: two caption-creation paths, three text surfaces.

---

## 5. Defect register

All entries are source-confirmed unless the evidence column says suspected. P0/P1 entries marked "verified" were independently re-checked by the lead investigator.

| ID | Subsystem | Defect | Root cause | Sev | Evidence |
|---|---|---|---|---|---|
| D-01 | Render/GPU | Merged/compound clips render fully transparent on GPU | `render-graph/builder.rs:1134-1146` emits alpha-0 `SolidColor` for `ClipType::Merged`; CPU has `render_merged_clip`; no routing found | **P0** | verified |
| D-02 | Render/eval | Hidden video tracks still render | `hidden` copied (`snapshot/project_state.rs:229`) but never read by evaluation/renderer | **P0** | verified |
| D-03 | Timeline | Ripple trim moves clips on locked tracks | central guard checks primary + link group only; `compute_trim_edge` moves downstream with no lock check | **P1** | verified |
| D-04 | History | Undo during an open batch corrupts history | `Store::undo` has no `batch_depth` guard; `end_batch` records undone state | **P1** | verified |
| D-05 | Ripple delete | Apply clears track `solo` and `applied_effects` | `ripple_delete/planner.rs:509-517` overrides `..track` | **P1** | verified |
| D-06 | History | Failed undo permanently wedges the stack | `history.rs` returns before popping the failing entry | **P2** | verified |
| D-07 | Timeline | Three different display→source mappings | TS overwrite vs Rust `source_at_ms` vs split/trim `timeRemap% × rate` | **P2** | source |
| D-08 | Shortcuts | Shift+Delete performs normal delete and opens ripple preview | two handlers | **P2** | source |
| D-09 | Dispatch | `EFFECT_PASTE` mutates without revision bump/event | `dispatch.rs:376-400` | **P2** | source |
| D-10 | Dispatch | Fenced path bypasses store-local commands outside a batch | `dispatch_fenced.rs:248-317` | **P2** | source |
| D-11 | Ripple | Stale plan reports success and pushes snapshot undo | `planner.rs:364-378`, `:350-361` | **P2** | source |
| D-12 | Export | Sequence/image export always fails in Tauri path | output has no `%` pattern; `muxer/src/lib.rs:447-459` bails | **P1** | source |
| D-13 | Export | Artifact always `.mp4`-named | `output_for` + save dialog use source extension | **P2** | source |
| D-14 | Export | Encoder registry empty; accel/gpu/overwrite inert | `muxer/capabilities.rs::snapshot`; unread `EncodeOptions` fields | **P2** | source |
| D-15 | Export | Validation accepts wrong/black content and short audio | `runtime/validate.rs` presence-based checks | **P1** | source |
| D-16 | Transitions | 23 unreachable `from_str` arms; allowlist includes broken kinds | duplicate literal arms; `BROKEN_ENTRY_KINDS` | **P2** | verified |
| D-17 | Preview parity | No preview oracle; `PROOF_RECORDED=false` | golden manifest source `native-gpu` | **P1 (verif)** | source |
| D-18 | Audio | Prep 2.4–3.5 s typical, up to 34 s; repeats on structural edits; windowed clips never reuse cache | synchronous prep; key includes display range/effects | **P1** | verified instrumentation |
| D-19 | Audio | Window boundaries restart stateful effect state (preview ≠ export) | fresh rack per window | **P2** | source |
| D-20 | Audio | One-shot rubato: clip-sized buffer, no flush/delay compensation | `lib.rs:2604-2626` | **P2** | source |
| D-21 | Audio | Device-rate fallback shifts pitch/speed | code documents it | **P2** | source |
| D-22 | Media | Extracted-audio dedupe returns seconds as `duration_ms` | `media.rs:1177-1182`; `MediaAsset.duration` is seconds | **P1** | source |
| D-23 | Media | Extracted-audio fingerprint lost after reopen → duplicates per re-extract | probe overwritten then normalized under `extra`; dedupe reads top level | **P2** | source |
| D-24 | Media | Three inventories, no delete, no GC; save synthesis diverges file from memory | `persistence_ops.rs:76-77`; unused `unreferenced_assets` | **P2** | verified |
| D-25 | Media | Adoption creates two records per upload; historic orphans | `media-reconciliation.ts:320-398`, every boot | **P2** | source |
| D-26 | Media | VFR probed but decoded at average fps | `vfr` unread | **P2** | source |
| D-27 | VCS/recovery | VCS and native recovery unreachable in release | both kill-switches false | **P1** | verified |
| D-28 | Shortcuts | Ctrl+S silently does nothing | `navbar.tsx:126` → disabled client, preventDefault | **P2** | verified |
| D-29 | Persistence | Main project file unversioned; unknown fields dropped on re-save | bare JSON; no `deny_unknown_fields`; empty `MIGRATIONS` | **P2** | verified |
| D-30 | VCS restore | Async restore/combine/recover can overwrite newer edits | no post-operation revision re-check | **P2** | source |
| D-31 | Recovery | `RecoverySession` never shut down/reset across projects | no production callers | **P2** | source |
| D-32 | Lifecycle | Shutdown coordinator/workers/Chromium not stopped; some FFmpeg children outside job object | coordinator only used in its test; Exit clears marker only | **P2** | verified |
| D-33 | Decoder | Software-decode marker latches after abnormal exit (active on this host) | cleared only on clean Exit | **P2** | source + marker |
| D-34 | Startup | Preview store reconciles twice on the main thread | `store.rs:159` + `service.rs:259` | **P2** | verified |
| D-35 | Preview | Multi-clip/transition decoder churn on the 2-window pool under software decode | live path kills/respawns streams when full | **P1** | mechanism source; impact from prior audits |
| D-36 | Security | Bootstrap ZIP download/extract unverified; zip advisories suppressed on false rationale | `bootstrap/install.rs:20,29`; `deny.toml` | **S2** | verified |
| D-37 | Licensing | Bundled FFmpeg GPLv3 with no source offer found | `LICENSE.txt` + `tauri.conf.json` | **S2** | verified |
| D-38 | Licensing | No MIT/Apache notice text for FilmCraft-derived code | `renderer/src/vendor/**` | **S3** | source |
| D-39 | Security | SSRF: literal-IP check only, DNS not re-checked | `media_fetch.rs::validate_fetch_url` | **S3** | source reasoning |
| D-40 | Security | CSP allows `unsafe-eval`/`unsafe-inline`; broad asset scopes | `tauri.conf.json` | **S3** | config |
| D-41 | CI | CI runs a minority of suites; release gate builds no artifact | workflows + `windows-release-gate.ps1` | **P1 (process)** | source |
| D-42 | Tests | 29 pre-existing editor failures, never in CI | recorded 4,144 / 4,115 / 29 | **P2** | recorded |
| D-43 | Captions | Accuracy and real whisper inference unmeasured | ignored eval; no model/audio in repo | **P1 (verif)** | source |

**Suspected, not confirmed:** exact composition of 11 uploads vs 41 mediaAssets; deep-colour asymmetry between `RGBA64_LE` negotiation and the GPU tail's `RGBA` cap; exploitability of the DNS SSRF gap; VFR impact magnitude; Hann² noise-reduction gain (math strongly supports it).

---

## 6. Performance assessment

**Measured numbers found in repository logs/reports (not re-run in this audit)**

| Measurement | Value | Source |
|---|---|---|
| Shell setup-exit | 4,467 ms | startup log `octavius-startup-30444.log` |
| First ipc-ready | 5,303 ms | same |
| Preview service bound − governor started | 3,173 / 3,697 / 8,076 / 3,699 / 8,539 / 8,430 ms (six logs) | startup logs |
| Watchdog fired | ipc-ready at 149,686 ms and 114,088 ms (120 s limit) | startup logs |
| `audio.session.inner` prep | 2.37–3.50 s typical (2 clips, 7.68 MB PCM); worst recorded 34.0 s | instrumentation; playback-lag evidence |
| Full playback suite single-process | Cannot complete on the 8 GB host (allocator abort) | KI-01 |
| GPU parity | 0–1 LSB on GTX 1650/Vulkan | EO08 evidence |

**Corrections of carried findings**

- The second `ipc-ready` at ~384 s is an **instrumentation artifact** (each ping appends a record), not a second startup event.
- "Two decoder cursor slots" is **by design** (`MAX_LIVE_STREAMS=2`, `MAX_WINDOWS=2`), with explicit capacity exhaustion.
- The exact "3.158 s" preview-startup figure is **not in the repository**; magnitude confirmed, exact figure unverified.

**Confirmed code-level facts:** bounded render scheduler (1/8, newest-wins) and ring (4, max 8); 64/256 MiB frame-stream budgets with explicit backpressure; GPU transient pool + 256 MiB last-good-media cache; tiered hardware thresholds.

**Not measurable in this audit:** export throughput baseline, long-session memory growth, CPU/GPU utilisation, first-frame latency under load. No trustworthy current numbers exist in the repo, and none were invented.

---

## 7. Media and storage assessment

**Locations (from code)**

| Store | Location | Notes |
|---|---|---|
| Project media, extracted WAVs, Audio Lab previews | `%APPDATA%\studio.octavius.editor\projects\project-<id>\assets\<hash16>.<ext>` | content-addressed, 16-hex stem |
| Blob staging | `%TEMP%\octavius-uploads\<uuid>.part` | never swept after a crash |
| Preview segment cache | `%LOCALAPPDATA%\OctaviusStudio\cache\preview-render\v1` | 689 files / 231.6 MB here; 10 GiB policy |
| Matte staging | `%TEMP%\octavius-matte-staging` | |
| Waveform peaks | RAM-only LRU | |
| Thumbnails | caller-supplied dir | command has no UI caller |

**Inventories and references:** `Project.uploads`, `Project.media_assets`, `Project.assets`, `ui.folderVideos`. No remove-media-asset command exists in either language; no media GC. Save prunes dangling clip refs and synthesizes missing mediaAssets, so the saved file can differ from the live store. Trim/split create no physical copies; extracted audio creates real WAV copies. Adoption re-registers media under a fresh id each boot, historically accumulating orphans. Browser/research imports add mediaAssets without uploads. These mechanisms fully explain how an inventory can show 11 uploads vs 41 mediaAssets; the exact composition of that project is **unverified**.

**Relink/recovery:** the shipped relink is TS and does not verify SHA-256 against the old asset; native `detect_offline`/`relink_from_directory` are test-only. Proxy generation is not implemented end-to-end.

---

## 8. Test coverage assessment

| Suite | Inventory | Recorded result | What it actually proves |
|---|---|---|---|
| Rust | ~6,638 attributes: engine 2,866; export 2,199 + 176 integration; shell 1,386; vendor 12; 12 ignored | Not re-run; historical per-suite results in control docs | Logic-level contracts per crate; one real export e2e fixture |
| TypeScript | 384 test files (~3,192 declared cases) | Last full run: 4,144 tests, 4,115 pass, **29 fail** | Pure helpers, wire contracts, static wiring; no live UI |
| CI | 4 workflows | Not observed running here | Bridge wiring, canonical parity subset, engine workspace metadata, Windows gate (engine `--lib`, 5 shell filter groups, timeline parity) |

**Critical untested workflows:** live WebView2/UI E2E (zero browser-level specs), preview-vs-export parity, audio fidelity/loudness parity, real crash recovery, the VCS product path (disabled), the full export workspace, packaged/bundled application run, clean-machine install, caption accuracy, multi-format media. The 29 known-red editor tests mask new regressions, and the "Windows Release Gate" builds no installer.

---

## 9. Technical debt and elimination inventory

**Scale:** 509 Rust files exceed 400 lines and 100 exceed 1,000 (project standard: 400). `audio_session.rs` alone is 10,773 lines.

Classes: **E1** proven-dead elimination · **E2** duplicate/consolidation · **E3** simplification · **E4** replacement · **E5** keep · **E6** uncertain.

| Candidate | Evidence | Class |
|---|---|---|
| Empty crate dirs `octavius-audio-session`, `octavius-audio-transit` | no manifest, no source (verified) | **E1** |
| Empty crate dirs `bitstream`, `h264-backend`, `h264enc` | report D; not workspace members | **E1** |
| `BatchMemberGuard` production use | only its own test | **E1** |
| Native autosave ring (`octavius-format/autosave.rs`) | no callers outside tests + re-export (verified) | **E1** |
| `RenderGraphCache`, `TransitionCache`, `renderer::parallel`, `ner-capabilities` | no callers/dependents | **E1** |
| Legacy `CpalSink` render-once audio sink | dead in desktop build | **E1** |
| ~63 one-off `verify/integrated-*` probes | only 3 verification scripts run in CI | **E1/E2** |
| Two cpal stream builders; three rubato construction sites; three noise-reduction stacks | report C | **E2** |
| Three media inventories | report B | **E2** |
| Three source-time mappings; two ripple engines; two caption-creation paths | reports A, G | **E2** |
| Fenced vs unfenced dispatch entry points | lead tracing + report A | **E2** |
| Rust + TS VCS kill-switch constants | report E | **E2** |
| Native recovery journal vs LocalStorage recovery key | report E | **E2** |
| Duplicate `reconcile()` at startup | verified | **E2** |
| Zip advisory suppressions | contradicted by bootstrap code (verified) | **E2 (config)** |
| Retired WebGL stubs; dead `ADD_ITEMS`/`LAYER_DELETE` event surface; unwired thumbnail command | reports G, B | **E1/E3** |
| GStreamer (preview), FFmpeg (export), wgpu, Skia, Symphonia, rubato, whisper-rs, ORT | sole real provider in each path; manifest footprint already consolidated (gstreamer 1, wgpu 4, skia-safe 2, whisper-rs 1, ort 1) | **E5 keep** |
| craft-audio full decoder set vs Symphonia/FFmpeg | claims WAV-only in practice | **E6** |
| Remotion / `@ffmpeg/*` / `@mediapipe` npm deps | docs call them vestigial; not proven | **E6** |

**Technology decisions:** retain GStreamer preview (deliberate exclusive path), FFmpeg export, wgpu, Skia text, Symphonia/rubato, whisper-rs and ORT masks; reconsider only the duplicated orchestration around them. No removal is performed or recommended without the regression tests in the roadmap.

**Estimated benefit:** not numerically measured, so none is claimed. Qualitatively the E1/E2 set removes several dead modules, one duplicate startup hash pass, and at least three parallel implementations of the same concepts. The larger maintainability win is consolidating duplicate media/timeline/audio paths, not deleting lines.

---

## 10. Production-readiness gap analysis (P0–P3)

**P0 release blockers**

1. D-01 merged/compound clips render transparent on GPU.
2. D-02 hidden video tracks render in preview and export.
3. D-37 GPLv3 FFmpeg redistribution has no corresponding-source offer (legal release blocker).

**P1 core product completeness**

4. D-03 lock bypass on ripple trim · D-04 batch undo corruption · D-05 ripple wipes track flags.
5. D-12 sequence export broken · D-15 validation cannot prove content/audio.
6. D-18 audio prep latency / no window reuse · D-35 decoder churn.
7. D-22 extracted-audio duration bug · D-27 VCS/recovery unreachable.
8. D-17 no preview parity oracle · D-43 caption accuracy unmeasured · D-41 CI runs a minority of suites.

**P2 professional quality**

D-06, D-07, D-08, D-09, D-10, D-11, D-13, D-14, D-16, D-19, D-20, D-21, D-23, D-24, D-25, D-26, D-28, D-29, D-30, D-31, D-32, D-33, D-34, D-38, D-39, D-40, D-42.

**P3 optional/future**

Double-C frame snap; `empty_range`; lane reorder after multi-delete undo; handle-bound validation for roll/slip/slide; gap-jump drop; HDR delivery; 10-bit final output; proxy workflow; AI voice generation; browser-agent depth.

---

## 11. Final completion calculation

**Weights** (importance to a professional NLE, sum 100): timeline 14 · media 9 · audio 10 · effects 8 · export 12 · persistence 8 · VCS 3 · performance 7 · UI 8 · captions/AI 4 · native integration 7 · distribution 3 · security/licensing 3 · testing/CI 4.

**Formula:** per-area `PR = Impl × Verif / 100`; overall figures are weight-normalised sums (implementation 77.7, verification 43.6, production readiness 34.9).

| Result | Value | Range | Confidence |
|---|---:|---|---|
| Overall implementation completeness | **~78%** | 70–85% | Medium |
| Overall verification completeness | **~44%** | 30–55% | Medium |
| Overall production readiness | **~35%** | 25–45% | Medium |

**Interpretation:** the product is roughly three-quarters built, less than half verified, and about one-third of the way to genuinely production-ready as a professional editor. The scores treat a feature as ready only when both implemented and verified, give zero effective credit to compiled-but-unreachable product surfaces, and weight the weak areas according to their importance. The main uncertainty is true runtime behaviour of export/render/audio paths, which this read-only audit could not execute at scale.

---

## 12. Dependency-aware implementation roadmap

No work here is authorised by this document.

| WP | Objective | Root cause / missing capability | Depends on | Likely files | Acceptance criteria | Tests required | Complexity | Risk | Blocks release |
|---|---|---|---|---|---|---|---|---|---|
| **WP-01 Render truth** | Merged clips and hidden tracks render correctly | GPU builder emits blank; hidden flag unread | — | `render-graph/builder.rs`, `renderer/timeline`, evaluation projection | GPU merged output matches CPU reference; hidden tracks produce no pixels | GPU/CPU goldens for merged compounds; hidden/muted fixtures | M | Medium | **Yes** |
| **WP-02 Timeline integrity** | Fix lock bypass, batch undo, ripple flags, failed-undo wedge | guard scope, missing batch check, track struct override, no pop-on-failure | independent of WP-01 | `reducer/locks.rs`, `trim.rs`, `dispatch.rs`, `history.rs`, `ripple_delete/planner.rs` | Locked downstream clips never move; undo in batch is safe; solo/effects preserved; failed undo recoverable | Rust reducer + TS parity replay + parity harness | M | High | **Yes** |
| **WP-03 Export truth** | Sequence export works or is removed; correct naming; stronger validation | no `%` pattern, extension from source, presence-only checks | WP-01, WP-09 | `commands/export.rs`, `muxer`, `runtime/validate.rs` | Advertised formats work or are not offered; extension matches container; black/wrong/short-audio output rejected | Real fixture per container; negative validation fixtures | L | Medium | **Yes** |
| **WP-04 Media lifecycle** | One inventory authority + delete + GC + extracted-audio fixes | triple inventory, no delete/GC, probe overwrite, unit bug | WP-02 | `persistence_ops.rs`, `media.rs`, `asset_store.rs`, reducer, UI store | One owner per media concept; deletion frees files; re-extract dedupes; companion trim correct | Rust + TS lifecycle tests; reopen round-trip | L | High (data loss) | **Yes** |
| **WP-05 Audio prep** | Cut session-create latency, reuse windows, fix resampler/effect continuity | full rebuild, key invalidation, one-shot rubato, double FX | WP-02 | `audio_session.rs`, `ner-audio` | Prep within an agreed budget on the 8 GB host; window reuse; stateful effects continuous | Prep-time regression; boundary fidelity golden; preview/export parity | L | High (10,773-line file) | **Yes** |
| **WP-06 Lifecycle & shutdown** | One shutdown path; all children owned; worker supervision | coordinator disconnected; children outside job object; no panic supervision | WP-05 | `app.rs`, `process_lifecycle.rs`, `preview_render`, `commands/{media,clipping,captions}.rs` | No orphan processes after normal/forced exit; panics supervised and reported | Process-tree tests; repeated start/stop cycles | M | Medium | **Yes** |
| **WP-07 Recovery & VCS decision** | Enable or remove VCS/recovery; fix Ctrl+S | both kill-switches, TS constant separate, recovery unreachable, session never closed | WP-02, WP-04 | `state/core.rs`, `native-vcs-client.ts`, `navbar.tsx`, `commands/vcs.rs`, `octavius-format` | One switch source; Ctrl+S works or is removed; recovery E2E or deleted; restore re-checks revision | Product-path `vcs-test` tests; crash-recovery E2E | L | High (user data) | **Yes** |
| **WP-08 Startup latency** | Remove double reconcile; consider off-thread/lazy hashing | double `reconcile()` on main thread | WP-06 | `preview_render/service.rs`, `octavius-preview-cache/store.rs` | Single reconcile; measured startup improvement | Startup log assertion; store tests | S | Low | No |
| **WP-09 Transition truth** | Fix 23 duplicate arms; reconcile allowlists; restore a preview oracle | duplicated `from_str`, contradictory allowlists, no oracle | WP-01 | `preflight/capability/transitions.rs`, `evaluation/types/animation.rs`, parity tooling | Round-trip unique for all kinds; one allowlist; oracle exists | Exhaustive round-trip; per-kind parity | M | Medium | **Yes** |
| **WP-10 CI & release** | Run full suites; fix 29 red tests; build a real artifact; clean-machine install test | thin gates, red tests, no artifact, no install test | WP-01…09 | `.github/workflows`, `scripts/ci`, editor tests | CI green on full suites; installable artifact installed on a clean VM | CI config + install smoke | M | Medium | **Yes** |
| **WP-11 Licensing** | FFmpeg GPL source offer; FilmCraft MIT; rnnoise notice | missing notices | WP-10 | packaging/docs/notices | Legal files complete and shipped | Review checklist | S | Medium (legal) | **Yes** |
| **WP-12 Security hardening** | Verify ZIP updates; pin DNS for SSRF; tighten CSP | no hash, literal-IP-only, unsafe-eval | WP-10 | `bootstrap/install.rs`, `media_fetch.rs`, `tauri.conf.json` | Hash/signature required; resolved IP validated; CSP tightened or justified | Unit + adversarial fixtures | S | Low-Medium | No |

**Execution order:** WP-01 and WP-02 start immediately in parallel; WP-03/09 follow WP-01; WP-04 precedes WP-07; WP-05 precedes WP-06; WP-10 follows the correctness work; WP-11/12 close the release. Every WP ends with targeted tests plus the timeline-parity harness and must not regress the working tree it inherits.

---

## 13. Evidence, corrections and limitations

**Corrected carried findings**

- Second `ipc-ready` at ~384 s: instrumentation artifact, not a second startup.
- Two decoder cursor slots: by design, with explicit capacity exhaustion.
- Exact "3.158 s" preview startup: not found in the repository; magnitude supported by logs.
- "Deleted clips reappearing": mechanism real by design (decline → hydrate); specific trigger suspected.
- "Empty gaps filling": the ripple behaviour observed is intentional and tested; the confirmed defect is the track-flag wipe.
- Double-C: the razor/split behaviour exists and is guarded; the confirmed issue is selection precedence/fallback and missing frame snap.
- 11 uploads vs 41 mediaAssets: explained by inventory mechanisms, exact composition unverified.

**Limitations of this audit**

- No build, full test suite, benchmark, media export or live application run was executed; all runtime claims are either historical recorded evidence or code-level mechanisms.
- Some areas depend on unavailable assets (Whisper models, SAM2 checkpoints, browser runtime payload) and are marked accordingly.
- Percentages are judgement-weighted estimates with stated confidence, not measurements.
- The sub-investigations were performed by parallel agents; their central P0/P1 claims were independently re-verified against source before acceptance, but not every one of the hundreds of cited lines was re-read by the lead.

**Audit closure:** all 14 areas were investigated; integration paths, media/audio lifecycles and the known findings were re-checked against current source; every percentage has a stated basis; missing evidence is named rather than guessed. The repository was not modified: branch `production-readiness`, HEAD `e0e39ab8d`, 117 dirty entries before and after.

**Final verdict:** Octavius Studio is a large, architecturally credible editor that is **not** a professional production-ready video editor today. Its core engine and audio pipeline are its strongest assets; silent render defects, timeline data-integrity bugs, unreachable safety/product surfaces, unverified media compatibility and thin release verification are what stand between it and that goal.
