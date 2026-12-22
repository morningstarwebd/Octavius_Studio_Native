# 18 · FILE-LEVEL IMPLEMENTATION INDEX

**Method.** This index aggregates the E2 change inventories and file-ownership notes of the 13 gap
blueprints (`03`–`15`) in this directory. It is **not** a re-audit: every row, path and rationale
comes from those documents (plus `16`/`17`/`20` for ownership, dependency and wave assignment).
Where a blueprint abbreviated a path, the abbreviation is expanded under §0.3 and flagged in §0.4.

- **Date:** 2026-12-22 · **HEAD:** `0402ce46d2cf3ef6f641c8b70e4d2ebdd48852c8` (blueprints cite `0402ce46d`)
- **Sources:** `03` GAP-01 · `04` GAP-02 · `05` GAP-03 · `06` GAP-04 · `07` GAP-05 · `08` GAP-06 ·
  `09` GAP-07 · `10` GAP-08 · `11` GAP-09 · `12` GAP-10 · `13` GAP-11 · `14` GAP-12 · `15` GAP-13 ·
  `16` foundation · `17` dependency graph · `20` sequence/roadmap
- **All actions in this programme are PROPOSED.** Nothing in this index was implemented; no
  application source, test or config was modified to produce it.

## 0. Conventions

### 0.1 Gap labels

| Label | Blueprint | Capability | Wave (17/20) |
|---|---|---|---|
| 01 | 03 | Multicam | 3 |
| 02 | 04 | Text-based editing | 2 |
| 03 | 05 | Proxy workflow | 2 |
| 04 | 06 | HDR delivery | 3 |
| 05 | 07 | Node compositing | 4 |
| 06 | 08 | AI audio | 3 |
| 07 | 09 | Immersive audio | 4 |
| 08 | 10 | Collaboration | 4 (blocked PD-01) |
| 09 | 11 | Plugin & scripting | 4 |
| 10 | 12 | Delivery & DCP | 2 |
| 11 | 13 | Smart bins | 2 |
| 12 | 14 | Control surfaces | 4 |
| 13 | 15 | Cross-platform | 4 (blocked PD-04) |

### 0.2 Action vocabulary

As written by the blueprints: **MODIFY**, **CREATE**, **EXTEND**, **CONNECT**, **ADAPT**,
**TEST ONLY**, **NO CHANGE**, **INVESTIGATE**. `Add`/`Create`/`Modify` in GAP-06/09/11 tables are
mapped to the same words. A row whose target does not exist at HEAD is marked **NEW** in the File
column (the task rule: every new file is a CREATE-class row, even where the blueprint's verb is
`TEST ONLY`).

### 0.3 Path normalisation

Blueprints abbreviate crate prefixes (`octavius-core/src/...`, `color/src/...`,
`commands/export.rs`) and continue long lists with `.../`. This index writes the full repo-relative
path established by the same blueprint's first full citation (e.g. `.../delivery/src/job.rs` under
`rust/export/crates/delivery/src/lib.rs`), and keeps `*`/`...` rows as **area entries** when the
blueprint names no exact file. Directory-level rows (e.g. `apps/editor-ui/src/features/editor/transcript/`)
stay directories.

### 0.4 Path verification (Test-Path, this session)

100 concrete existing-file citations were checked with `Test-Path` against `D:\Octavius_Studio_Native`.
**97 existed, 3 were missing as written:**

| Cited path | Cited by | Test-Path | Nearest existing path |
|---|---|---|---|
| `rust/engine/crates/octavius-core/src/effects_registry.rs` | 09 | MISSING | `rust/engine/crates/octavius-core/src/effects_registry/` (directory) |
| `rust/export/crates/evaluation/src/types/mod.rs` | 05 (row says "types/mod.rs (or compositing.rs)") | MISSING | `rust/export/crates/evaluation/src/types/compositing.rs` (exists) |
| `apps/desktop/src-tauri/src/commands/dispatch_fenced.rs` | task read-only list | MISSING | `rust/engine/crates/octavius-app/src/dispatch_fenced.rs` (exists; 09 cites it correctly) |

`apps/editor-ui/.../preview-blit-renderers.ts` (04, path elided) resolves to
`apps/editor-ui/src/features/editor/player/preview-blit-renderers.ts` (exists).

### 0.5 Order key

`0` = Wave-1 shared contract file, blocked until the Wave-1 ownership handoff (`17 §5`, `20`);
`1` = Wave 2 · `2` = Wave 3 · `3` = Wave 4. `W1→n` means gated by Wave 1 first. For multi-gap rows
the number is the earliest wave; the first owner and serial order are in §2.

---

## 1. MASTER FILE TABLE

### octavius-core (`rust/engine/crates/octavius-core`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/model.rs` | 01,02,03,04,05,07,11 | MODIFY ×6 (02 conditional) | 01 `multicam_groups` map; 03 `MediaAsset.proxy`; 04 colour fields on `StoredMediaProbeV1`; 05 `Project.graphs` + `Clip.details.graphId`; 07 `AudioTrackFormat` 7.1/adaptive/mask-backed; 11 `SavedQuery`/`SmartBin`/`PowerBinRef`/`MediaTags`; 02 typed accessor only if added | 01 E3.1; 03 E3.1; 04 media_probe; 05 TS mirror; 07 TS mirror; 11 serde defaults | 1 (11 first) |
| `src/multicam.rs` NEW | 01 | CREATE | Group/angle/cut/sync types, validation, cut resolution, flatten planner, caption/transition policy helpers | E3.1–E3.5 | 2 |
| `src/lib.rs` | 01,02 | MODIFY ×2 | 01 `pub mod multicam;`; 02 `pub mod transcript;` | new modules | 1 (02 first) |
| `src/commands.rs` | 01,02,03,05,09,11 | EXTEND ×5 (01,02,03,05,11); MODIFY (09) | 01 multicam variants; 02 `SetTranscript`/`RemoveTranscript`/`TranscriptEdit`(/`TranscriptReorder`); 03 `AttachProxy`/`DetachProxy`/`SetProxyActive`; 05 `GRAPH_*`; 09 version serde representation; 11 saved-query/tag/bin commands | registry | 1 (11 first) |
| `src/command_registry.rs` | 01,02,03,05,09 | EXTEND ×4; MODIFY (09) | Every new variant classified once; 09 adds an API-stability flag per wire command | `commands.rs` | 1 (03 first) |
| `src/reducer/reduce.rs` | 01,02,03,11 | EXTEND ×4 | 01 arms (`FLATTEN_MULTICAM` composite); 02 3–4 arms; 03 three arms; 11 reduce + undoability decision | commands | W1→1 (11 first) |
| `src/reducer/multicam.rs` NEW | 01 | CREATE | Reducer arms kept out of the 1,427-line `reduce.rs`; validate before mutate | `reduce.rs` | 2 |
| `src/reducer/mod.rs` | 01,02 | MODIFY ×2 | Register `multicam` / `transcript` | new modules | W1→1 (02 first) |
| `src/history.rs` | 01,02 | MODIFY ×2 | 01 exact inverse for group/cut edits or explicit snapshot fallback; 02 T-04 exact inverse or reduced depth | commands | W1→1 (02 first) |
| `src/reducer/locks.rs` | 01,02 | MODIFY ×2 | 01 `FLATTEN_MULTICAM` guarded, `SET_MULTICAM_ANGLE` not; 02 `TranscriptEdit` guarded on touched tracks | E3.4 | W1→1 (02 first) |
| `src/audio_registry.rs` | 06,09 | MODIFY ×2 | 06 declare neural effect kinds/controls; 09 data-only presets/definitions with provenance | UI registry | 2 (06 first) |
| `src/effects_registry/` (blueprint wrote `.rs`) | 09 | MODIFY | Same Stage-2 row as `audio_registry.rs` | Stage 0 | 3 |
| `src/scopes.rs` | 04 | MODIFY | Descriptor-aware, nits-based HDR scopes (today u8 SDR) | E3.5 | 2 |
| `src/multicam_tests.rs` NEW | 01 | CREATE (tests) | Rust unit tests | E8 | 2 |
| `src/transcript.rs` NEW | 02 | CREATE | `TranscriptDoc`, binding/word-span resolution, intents, compiler, caption reconciliation, errors | E3.1–E3.6 | 1 |
| `src/reducer/transcript.rs` NEW | 02 | CREATE | Reducer arms; apply plan to clone then assign | `reduce.rs` | 1 |
| `src/transcript_tests.rs` NEW | 02 | CREATE (tests) | Rust unit tests | E8 | 1 |
| `src/reducer/graph.rs` NEW | 05 | CREATE | Graph reducer arms with validation and cycle refusal | `commands.rs`, `user_graph.rs` | 3 |

### octavius-app (`rust/engine/crates/octavius-app`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/changed_slices.rs` | 01,02 | EXTEND ×2 | Every new command needs a project-slice mapping; under-reporting loses mirror data | commands | 1 (02 first) |
| `src/media_ops.rs` | 03 | EXTEND | Attach/detach helpers used by commands; import owns `MediaAsset` construction | model | 1 |
| `src/dispatch.rs` | 11 | MODIFY | Notify index invalidation on asset/folder/query changes | `media_index` | W1→1 |
| `src/media_index.rs` NEW | 11 | CREATE | Derived metadata index (build/update/query) kept out of the store lock | `octavius-core` types | 1 |
| `src/export_manager.rs` | 10 | EXTEND | Delivery-stage fields, attempt count, last error class, idempotency key, persisted record id | serialization types | 1 |
| `src/dispatch_fenced.rs` | 09 | MODIFY | One semantics descriptor shared by ordinary and fenced paths | CMD-01 | W1→3 |

### octavius-format (`rust/engine/crates/octavius-format`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/lib.rs` | 01,02,05 | MODIFY ×3 | 01 group validation/repair reporting; 02 transcript-record validation on load; 05 optional-field load + graph-schema migration hook | E5 / `model.rs` | 1 (02 first) |
| crate round-trip test (no path named) | 11 | TEST ONLY | No source change if fields are `serde(default)`; add round-trip test | model | 1 |

### octavius-media (`rust/engine/crates/octavius-media`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/lib.rs` | 01 | MODIFY | Export `multicam_sync` | `multicam_sync.rs` | 2 |
| `src/registry.rs` | 03,11 | MODIFY ×2 | 03 replace path-only `ProxyBinding`, expose `select_playback_source`; 11 extend `search`/query hook | E3.1 / none | 1 (11 first) |
| `src/blob_registry.rs` (untracked at HEAD, §3) | 03 | CONNECT | Use `DerivationType::Proxy` + `LeasedBlobStore` for proxy blobs | proxy store | 1 |
| `src/media_probe.rs` | 04 | EXTEND | Probe + persist colour metadata at import | E3.2 | 2 |
| `src/multicam_sync.rs` NEW | 01 | CREATE | Pure envelope cross-correlation + confidence, no decode | E3.3 | 2 |
| `src/proxy.rs` NEW | 03 | CREATE | `ProxyProfile`, `ProxyMediaRef`, identity hash, validation | E3.1 | 1 |

### octavius-playback (`rust/engine/crates/octavius-playback`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/audio_session.rs` | 07 | MODIFY | `SESSION_CHANNELS = 2`; balance-only pan; >2-channel fill drops channels | shared bus type | 3 |
| `src/audio_sink.rs` | 07 | MODIFY | `device_channels` capped at 2 | `audio_session` | 3 |

### octavius-preview-cache (`rust/engine/crates/octavius-preview-cache`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/deps.rs` | 03,05 | MODIFY ×2 | 03 proxy identity in `ClipProjection` + canonical write; 05 hash graph content if stored outside `details` | E3.5 / `model.rs` | 1 (03 first) |
| `src/key.rs` | 03 | MODIFY | Bump `PREVIEW_CACHE_SCHEMA_VERSION` 3 → 4 | `deps.rs` | 1 |

### octavius-captions (`rust/engine/crates/octavius-captions`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/models/*` | 06 | MODIFY | Extend the shared model root or add a speech-model root | PD-09 | 2 |

### octavius-clipping

No E2 rows in any of the 13 blueprints; the crate is cited only as an anchor
(`timebase.rs`, `clipping_worker.rs`).

### octavius-audio-lab-core (`rust/engine/crates/octavius-audio-lab-core`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/process.rs` | 06 | MODIFY | Add neural modes behind explicit `nrMode`/new keys | speech-intel | 2 |
| `src/lib.rs` | 06 | MODIFY | Re-export capability descriptors; keep one chain implementation | — | 2 |

### soundcraft-dsp

No E2 rows; cited only as the realtime plugin host contract (`lib.rs:190-194`, `plugins.rs:19-52`).

### craft-audio (`rust/engine/crates/craft-audio`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/layout.rs` | 07 | EXTEND | Promote to shared dependency; add object/ambisonic metadata helpers (18 speakers, 7.1.4 already) | serde feature | 3 |
| `src/read/wav.rs` | 07 | EXTEND | ADM chunk detection/parsing (Phase D, after standards research) | ADM spec, `craft-xml` | 3 |
| `src/write/adm.rs` NEW | 07 | CREATE | ADM BWF writer (Phase D, gated) | standards research | 3 |

### craft-media (`rust/engine/crates/craft-media`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/mxf/write.rs` | 10 | EXTEND | JPEG 2000 picture coding + DCP essence container labels (or a DCP-specific writer) | DCP validation | 1 |

### octavius-vcs (`rust/engine/crates/octavius-vcs`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/adapter/mod.rs` | 01 | MODIFY | Register the new adapter in `create_core_subsystem_registry` | multicam adapter | 2 |
| `src/adapter/multicam.rs` NEW | 01 | CREATE | Own `project.multicamGroups` in the publication gate | E3.8 | 2 |
| `src/adapter/graph.rs` NEW | 05 | CREATE | Graph merge adapter or explicit unsupported declaration | `adapter/mod.rs` | 3 |
| `src/adapter/media.rs` + `src/schema/media_schema.rs` + `src/merge/media.rs` | 03 | MODIFY | Own `MediaAsset.proxy` field | model | 1 |
| `octavius-vcs/*` (crate-wide) | 08 | NO CHANGE | Merge/canonical/objects reused as a library dependency | `octavius-core` | 3 |

### ner-color (`rust/export/crates/color`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/lib.rs` | 04 | MODIFY | One nits convention; `to_linear`/`from_linear` delegate to `decode_channel`/`encode_channel` | HDR-01 | 2 |
| `src/context.rs` NEW | 04 | CREATE | `ColorContext`, `OutputColor`, `MasteringDisplay`, `ContentLight`, conversion helpers | E3.1 | 2 |
| `src/spaces.rs` | 04 | MODIFY | Document/encode working-space reference-white semantics | HDR-01/02 | 2 |
| `src/frame.rs` | 04 | EXTEND | `HdrMetadata` validation; single-convention `to_working`; add `to_output(ColorContext)` | `context.rs` | 2 |
| `src/grade.rs` | 04 | CONNECT | Wire `GradeSpace` into the grading signal (exists unwired) | renderer | 2 |

### render-graph (`rust/export/crates/render-graph`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/types.rs` | 04,05 | EXTEND ×2 | 04 working format carries primaries/transfer or a third HDR variant; 05 stable-id-aware emission, optional `Deserialize` for diagnostics | HDR-02 / `user_graph.rs` | 2 (04 first) |
| `src/builder.rs` | 05 | EXTEND | New `build_clip_graph_chain` called from `build_clip_source`; no second compositor | `user_graph.rs`, `types.rs` | 3 |
| `src/user_graph.rs` NEW | 05 | CREATE | User graph document types, validation, migration, topological compile | `types.rs` | 3 |
| `tests/user_graph_compile.rs` NEW | 05 | TEST ONLY | Compile/round-trip/cycle/limit tests | E8 | 3 |

### evaluation (`rust/export/crates/evaluation`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/types/compositing.rs` (blueprint: "types/mod.rs (or compositing.rs)"; `mod.rs` absent) | 05 | EXTEND | `EvaluatedClip.composite_graph: Option<EvaluatedCompositeGraph>` | `clip_eval.rs` | 3 |
| `src/clip_eval.rs` | 05 | MODIFY | Evaluate the graph attached to a clip (static params in v1) | `keyframe_eval.rs` | 3 |

### renderer (`rust/export/crates/renderer`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/frame.rs` | 04 | MODIFY | Working/output `ColorInfo` from context, not constants; stop discarding HDR | `context.rs` | 2 |
| `src/pipeline.rs` | 04,05 | MODIFY ×2 | 04 boundaries consume `ColorContext`; 05 CPU policy for graph frames (refuse or interpret) | `frame.rs` / render-graph | 2 (04 first) |

### gpu (`rust/export/crates/gpu`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/...` (area: FP16 executor) | 04 | EXTEND | Handle HDR working values + output conversion pass | render-graph | 2 |
| `src/surface.rs` | 13 | MODIFY | Gate Win32 handle behind a platform type; compile on non-Windows | `raw-window-handle` | 3 |

### runtime (`rust/export/crates/runtime`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/pipeline.rs` | 03,04,07 | MODIFY ×3 | 03 assert export never opens a registered proxy blob; 04 build `OutputTransform`, convert every frame, validate descriptor vs profile; 07 export config → mixer channels | E3.6 / E3.4 / `export_config` | 1 (03 first) |
| `src/validate.rs` | 04 | EXTEND | Probe + assert colour tags, bit depth, mastering metadata; optional luminance check | E8 | 2 |
| `src/provider_map.rs` | 03 | MODIFY | Export a test seam that records the opened path | export test | 1 |

### encoder

No E2 row names `ner-encoder`; encoding changes are carried by the muxer rows (04, 07, 10).

### muxer (`rust/export/crates/muxer`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/rate_control.rs` | 04 | EXTEND | Emit mastering display / MaxCLL / MaxFALL; set tags from the contract | E3.4 | 2 |
| `src/profiles.rs` | 04,10 | EXTEND ×2 | 04 HDR codec/bit-depth/format compatibility; 10 DCP-specific JPEG 2000 parameters and correct `intra_frame` | `export_config` / DCP spec | 1 (10 first) |
| `src/lib.rs` | 07 | MODIFY | Container channel count (1 or 2 today) | `export_config` | 3 |

### preflight (`rust/export/crates/preflight`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/...` (area) | 04 | EXTEND | New colour/HDR preflight stage (source vs output, unsupported rejection); no colour checks today | `export_config` | 2 |

### protocol (`rust/export/crates/protocol`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/rendering_profile.rs` | 04 | MODIFY | HDR-aware profile or separate `OutputColor`; do not overload the two SDR profiles | HDR-02 | 2 |
| `src/export_config.rs` | 04,07 | MODIFY ×2 | 04 typed `OutputColorSettings`, capability checks replacing blanket refusals; 07 export channel-layout enum | E3.3 / craft-audio layout | 2 (04) |
| `src/messages.rs` | 04 | EXTEND | `ExportSettings` carries typed output colour (additive) | `export_config` | 2 |

### snapshot

No E2 rows; `snapshot/src/project_state.rs` is cited only as the evaluated-input anchor.

### ner-audio (`rust/export/crates/audio`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/rack/builder.rs` | 06 | MODIFY | Map new kinds (`ai-denoise`, `ai-dereverb`, `ai-voice-isolate`) to stages | new stages | 2 |
| `src/rack/ai_speech.rs` NEW | 06 | CREATE | Streaming `Stage` wrappers over `speech-intel` with bounded state | `AUDIO_EXPORT_WINDOW_FRAMES` | 2 |
| `src/downmix.rs` | 07 | MODIFY | Generalise source→bus conversion via `channel_map` | craft-audio | 3 |
| `src/lib.rs` | 07 | MODIFY | Planar bus accumulators, interleave, limiter; remove stereo-only stride assumptions | `downmix.rs` | 3 |
| `src/bus.rs` NEW | 07 | CREATE | Multichannel bus/object types and gain staging | craft-audio | 3 |
| `src/objects.rs` NEW | 07 | CREATE (Phase C) | Object audio model, panner interface | `bus.rs` | 3 |
| `tests/parity_playback_export.rs` NEW | 07 | TEST ONLY | Preview/export parity fixtures | both mixers | 3 |

### Tauri shell (`apps/desktop/src-tauri`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/app.rs` (§3: uncommitted) | 01,02,03,06,09,10,12 | MODIFY ×7 | Command registration; 03 also owns `ProxyJobs` + startup GC; 12 starts/stops manager | commands | 1 (03 first) |
| `src/commands/mod.rs` | 01,02 | MODIFY ×2 | Register multicam / transcript modules | modules | 1 (02 first) |
| `src/commands/multicam.rs` NEW | 01 | CREATE | `octavius_multicam_sync/_cancel/_status`; decode via `ner_audio`, progress, cancel, no project writes | E3.6 | 2 |
| `src/commands/transcript.rs` NEW | 02 | CREATE | `octavius_transcript_plan` (read-only) + optional `_captionize` | E3.7 | 1 |
| `src/commands/media.rs` (§3) | 03 | EXTEND | Proxy generate/cancel/status/relink/delete; `SlotOp::Proxy` lane | E3.4 | 1 |
| `src/media_slot_metrics.rs` | 03 | EXTEND | `SlotOp::Proxy` | commands | 1 |
| `src/proxy/` NEW | 03 | CREATE | Job queue, single-flight, cancel tokens, encode+validate+commit, progress events | E3.4 | 1 |
| `src/media_providers/resolution.rs` | 03 | MODIFY | `select_playback_source` in `resolve_slot_source` | E3.3 | 1 |
| `src/media_providers/cache.rs` | 03 | MODIFY | Record resolved path per cursor; KEEP requires path equality | E3.3 | 1 |
| `src/media_providers/slots.rs` | 03 | MODIFY | Optional proxy-aware opener seam | resolution | 1 |
| `src/preview_render/isolate.rs` | 03 | MODIFY | Feed proxy identity/fingerprint into the projection | `deps.rs` | 1 |
| `src/commands/export.rs` (§3) | 04,10 | MODIFY (04); EXTEND (10) | 04 pass output colour contract instead of hardcoded Full; 10 queue journal, boot recovery, delivery enqueue, retry/cancel | protocol / queue journal | 1 (10 first) |
| `src/commands/export_watchdog.rs` | 10 | EXTEND | Per-stage deadlines (render vs upload); keep exactly-once terminal event | stage events | 1 |
| `src/preview_pipeline/render.rs` | 04 | MODIFY | Monitor transform (HDR→SDR) before RGBA8 + diagnostics | color | 2 |
| `src/commands/scopes.rs` | 04 | MODIFY | Pass frame colour metadata | `scopes.rs` | 2 |
| `src/commands/graph.rs` NEW | 05 | CREATE | Read/write graph through the Store | `octavius-app` | 3 |
| `src/commands/audio_lab.rs` (§3) | 06 | MODIFY | New typed commands for enhance/separate/diarize/stems | E3 commands | 2 |
| `src/commands/audio.rs` | 07 | EXTEND | Layout/monitor commands (none exist) | `audio_session` | 3 |
| `src/error_envelope.rs` | 09 | MODIFY | Public error taxonomy | CMD-01 | 3 |
| `src/state/core.rs` (§3) | 01,06,08,09,12 | MODIFY ×4; NO CHANGE (08) | 01 multicam job map; 06 `SpeechRuntime` + job registry; 09 plugin-host registry; 12 `control_surface: Mutex<ControlSurfaceManager>`; 08 VCS switch unchanged | modules | W1→2 (06 first) |
| `src/state/collab.rs` NEW | 08 | CREATE | Session state, connection state, pending-op queue | `commands/collab.rs` | 3 |
| `src/commands/collab.rs` NEW | 08 | CREATE | Join/leave/presence/lock/submit ops/sync status | `octavius-collab` | 3 |
| `src/commands/script.rs` NEW | 09 | CREATE | List/run/cancel scripts | script host | 3 |
| `src/extension_manifest.rs` NEW | 09 | CREATE | Parse/validate manifests, fail-closed | media/path policy | 3 |
| `src/plugin_host/` NEW | 09 | CREATE | Process lifecycle, JSON-RPC, job-object limits, quarantine (`manifest/discovery/supervisor/rpc/permissions/limits`) | `process_lifecycle` | 3 |
| `src/plugin_host/rpc.rs` NEW | 09 | CREATE | Versioned request/response over stdio or named pipe | envelope contract | 3 |
| `src/commands/plugin.rs` NEW | 09 | CREATE | Install/enable/list/disable/remove/permissions | manifest | 3 |
| `src/ai/credentials.rs` | 08,10 | ADAPT ×2 | 10 delivery credential namespace (never return secrets to JS); 08 server-token vault reuse | keyring | 1 (10 first) |
| `src/control_surface/mod.rs` NEW | 12 | CREATE | Module root, manager | none | 3 |
| `src/control_surface/device.rs` NEW | 12 | CREATE | Discovery + port open/close | MIDI backend crate | 3 |
| `src/control_surface/protocol/mod.rs` NEW | 12 | CREATE | Wire codecs | none | 3 |
| `src/control_surface/protocol/mackie.rs` NEW | 12 | CREATE | Mackie Control encode/decode | codec | 3 |
| `src/control_surface/protocol/hui.rs` NEW | 12 | CREATE | HUI encode/decode (later) | codec | 3 |
| `src/control_surface/mapping.rs` NEW | 12 | CREATE | Element→action table | action registry | 3 |
| `src/control_surface/feedback.rs` NEW | 12 | CREATE | LED/display/motor frame builder + diff | mapping | 3 |
| `src/commands/control_surface.rs` NEW | 12 | CREATE | Tauri commands for config/status | manager | 3 |
| `src/control_surface/tests.rs` NEW | 12 | TEST ONLY | Verification | all | 3 |
| `Cargo.toml` | 12,13 | MODIFY ×2 | 12 add MIDI backend crate (PROPOSED `midir`); 13 keep `windows` under cfg(windows), conditional `webview2-com`/`keyring` features | crate choice | 3 (13 first) |
| `src/platform/mod.rs` NEW | 13 | CREATE | Platform trait exports + `cfg` selection | none | 3 |
| `src/platform/paths.rs` NEW | 13 | CREATE | Data/cache/config/log/temp roots; migrate E1.5 sites | Tauri dirs | 3 |
| `src/platform/resource_sampler.rs` NEW | 13 | CREATE | `ResourceSampler` trait + Windows impl; move `resource_telemetry_platform.rs` behind it | existing module | 3 |
| `src/platform/process_supervisor.rs` NEW | 13 | CREATE | `assign_kill_on_close` + child flags; move `process_lifecycle.rs:108-171` | none | 3 |
| `src/platform/preview_presenter.rs` NEW | 13 | CREATE | Surface lifecycle trait + Win32 impl; wrap `preview_surface` | `ner-gpu` change | 3 |
| `src/platform/browser_embedder.rs` NEW | 13 | CREATE | Attach/detach/bounds/show/hide; wrap `chromium_host` | browser host | 3 |
| `src/preview_render/commands.rs` | 13 | MODIFY | Replace `GetDiskFreeSpaceExW` with a platform fn | platform fs | 3 |
| `build.rs` | 13 | MODIFY | Gate `embed_test_manifest` and runtime checks on `cfg(windows)` | none | 3 |
| `tauri.conf.json` (§3) | 13 | MODIFY | Keep Windows block; add per-OS bundle targets later | Tauri | 3 |
| `packaging/` | 13 | MODIFY | Per-OS installers after compile parity | CI runners | 3 |
| Tests: compile matrix | 13 | TEST ONLY | Add `cargo check --target` jobs (Linux/macOS) in CI | CI | 3 |

### editor-ui (`apps/editor-ui`)

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `src/features/editor/engine/engine-core/types/part_01.ts` | 01,02,11 | MODIFY ×3 | 01 multicam TS mirror; 02 typed accessor (conditional); 11 new smart-bin types | Rust model | 1 (11 first) |
| `src/features/editor/engine/engine-core/types/multicam.ts` NEW | 01 | CREATE | TS mirror of every Rust serde shape | E3.7 | 2 |
| `src/features/editor/engine/engine-core/types/transcript.ts` NEW | 02 | CREATE | TS mirror of the Rust JSON | E3.5 | 1 |
| `src/features/editor/engine/engine-core/commands.ts` (§3) | 01,02,11 | EXTEND ×3 | Same variants as Rust; scope contract test derives both sides | Rust commands | W1→1 (11 first) |
| `src/features/editor/engine/engine-core/reducer.ts` (§3) | 01,02,11 | EXTEND ×3 | 01 mirror arms (flatten: mirror or native-authority no-op, M-07); 02 native-authoritative no-op + hydrate (T-05); 11 mirror reduction | TS commands | W1→1 (11 first) |
| `src/features/editor/engine/commands/part_0X.ts` | 01,02 | EXTEND ×2 | Factories for new variants | `commands.ts` | 1 (02 first) |
| `src/features/editor/bridge/native-multicam-client.ts` NEW | 01 | CREATE | Typed IPC; literal command names visible to the bridge-wiring gate | E3.6 | 2 |
| `src/features/editor/bridge/native-transcript-client.ts` NEW | 02 | CREATE | Typed IPC for plan/captionize | E3.7 | 1 |
| `src/features/editor/multicam/` NEW | 01 | CREATE | Group panel, angle list, sync dialog, cut list editor, flatten dialog | E3.7 | 2 |
| `src/features/editor/transcript/` NEW | 02 | CREATE | Transcript panel, selection, intent builder, preview, confirmation | E3.5 | 1 |
| `src/features/editor/layout/sidebar-panels.tsx` | 01,02 | MODIFY ×2 | Mount multicam / transcript tabs | UI | 1 (02 first) |
| `src/features/editor/panel-visibility-context.tsx` | 02 | MODIFY | Add visibility entry if first-class panel | UI | 1 |
| `src/features/editor/panels/subtitle-edit-panel.tsx` | 02 | EXTEND | Link selected caption → transcript; "edit from text" affordance | UI | 1 |
| `tests/multicam-*.test.ts` NEW | 01 | CREATE (tests) | TS unit + parity | E8 | 2 |
| `tests/transcript-*.test.ts` NEW | 02 | CREATE (tests) | TS unit/parity | E8 | 1 |
| `src/features/editor/bridge/...` + project panel | 03 | CREATE | Proxy status/toggle/generate UI (exact file names not specified by 03) | commands | 1 |
| `src/features/editor/player/preview-blit-renderers.ts` | 04 | EXTEND | HDR canvas path (deferred) or explicit SDR badge | HDR-03 | 2 |
| export dialog + media inspector (paths not specified) | 04 | CREATE | Colour-space selector, HDR badge, mastering fields | protocol | 2 |
| `src/features/editor/panels/composite-graph/*` NEW | 05 | CREATE | Graph editor panel | Tauri command surface | 3 |
| `src/features/editor/data/audio-effects/*` | 06 | MODIFY | Effect definitions for new neural kinds | design approval | 2 |
| `src/features/editor/panels/audio-workspace/*` | 07 | EXTEND | Mixer/bus/monitor UI | command surface | 3 |
| `src/features/editor/collaboration/*` NEW | 08 | CREATE | Presence avatars, lock indicators, conflict review UI | IPC | 3 |
| `src/features/editor/...` (script panel) NEW | 09 | CREATE | Script panel discoverability | UI design | 3 |
| `src/features/editor/delivery/*` NEW | 10 | CREATE | Presets, queue, retry, destination picker | IPC | 1 |
| `src/features/editor/media/media-query.ts` NEW | 11 | CREATE | Query AST + evaluator; one definition of a smart bin | TS types | 1 |
| `src/features/editor/panels/project-panel.tsx` | 11 | MODIFY | Replace ephemeral bins with project-backed smart bins; query editor | all above | 1 |
| `src/features/editor/panels/project-panel-menu-model.ts` | 11 | MODIFY | Delegate filtering to `media-query.ts` | new module | 1 |
| `tests/*` (GAP-11) | 11 | TEST ONLY | Parity and semantics tests | all | 1 |
| `src/features/editor/settings/control-surface-panel.tsx` NEW | 12 | CREATE | Choose device, edit bindings | IPC | 3 |
| `src/features/editor/bridge/native-control-surface.ts` NEW | 12 | CREATE | Typed invoke/listen | native events | 3 |
| `src/features/editor/settings/app-preferences.ts` | 12 | MODIFY | Binding persistence (app-level) | storage | 3 |
| TS unit tests (GAP-12) NEW | 12 | TEST ONLY | Verification | all | 3 |
| tests / CI (GAP-13) | 13 | TEST ONLY | Compile matrix in CI | CI | 3 |

### New crates and modules

| File | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `rust/engine/crates/octavius-speech-intel/Cargo.toml` NEW | 06 | CREATE | Inference crate: manifests, runtime context, chunking, capability traits | `ort` as `mask-intel`; PD-09 | 2 |
| `rust/engine/crates/octavius-speech-intel/src/manifest.rs` NEW | 06 | CREATE | `SpeechModelManifest` (id, licence, sha256, role, rate, channels, caps) | model licences (PD-09) | 2 |
| `.../src/runtime.rs` NEW | 06 | CREATE | `SpeechRuntime`, one session, device selection, thread caps | `ort_sys.rs` pattern | 2 |
| `.../src/backend.rs` NEW | 06 | CREATE | Capability traits `Denoise`/`Dereverb`/`IsolateVoice`/`SeparateStems`/`Diarize` | E3 | 2 |
| `.../src/chunker.rs` NEW | 06 | CREATE | Overlap-add windowing with bounded buffers | AUDIO-01 | 2 |
| `.../src/cache.rs` NEW | 06 | CREATE | Bounded result cache keyed by fingerprint + settings | MEDIA-01 | 2 |
| `rust/engine/crates/octavius-collab/src/lib.rs` NEW | 08 | CREATE | Collaboration domain types and invariants | `octavius-core` model, `octavius-vcs` merge | 3 |
| `.../src/authority.rs` NEW | 08 | CREATE | Server-authoritative revision, epoch fencing | authority types | 3 |
| `.../src/oplog.rs` NEW | 08 | CREATE | Ordered operation log, idempotency keys | command model | 3 |
| `.../src/presence.rs` NEW | 08 | CREATE | Ephemeral presence, TTL | transport | 3 |
| `.../src/leases.rs` NEW | 08 | CREATE | Edit leases with fencing tokens and expiry | authority | 3 |
| `.../src/merge_review.rs` NEW | 08 | CREATE | `three_way_merge` on checkpoint divergence; typed conflicts | `octavius-vcs` | 3 |
| `.../src/assets.rs` NEW | 08 | CREATE | Asset manifest exchange + content-addressed transfer | asset store | 3 |
| `rust/engine/crates/octavius-collab-server/` NEW | 08 | CREATE | Authoritative project session service | `octavius-collab`, TLS, storage | 3 |
| `rust/engine/crates/octavius-sdk/` NEW | 09 | CREATE | Public, semver'd facade over the engine | Stage 0 | 3 |
| `rust/engine/crates/octavius-script-host/` NEW | 09 | CREATE | Embedded script runtime + sandbox | PD-07 | 3 |
| `sdk/` (repo dir) NEW | 09 | CREATE | JSON schema, TS/Rust/Python stubs, example plugin | RPC frozen | 3 |
| `rust/export/crates/delivery/src/lib.rs` NEW | 10 | CREATE | Delivery domain | `ner_protocol`, serde | 1 |
| `.../delivery/src/presets.rs` NEW | 10 | CREATE | Preset → concrete settings mapping | codec rulebook (`profiles.rs`) | 1 |
| `.../delivery/src/job.rs` NEW | 10 | CREATE | Durable job record and state machine | serde | 1 |
| `.../delivery/src/retry.rs` NEW | 10 | CREATE | Error classification, backoff, idempotency | `job.rs` | 1 |
| `.../delivery/src/adapters/mod.rs` NEW | 10 | CREATE | `UploadAdapter` trait | `job.rs` | 1 |
| `.../delivery/src/adapters/local_folder.rs` NEW | 10 | CREATE | Watch/copy folder delivery | `adapters/mod.rs` | 1 |
| `.../delivery/src/adapters/s3.rs, sftp.rs, http.rs` NEW | 10 | CREATE | Authenticated delivery targets | credentials | 1 |
| `.../delivery/src/verify.rs` NEW | 10 | CREATE | Remote checksum/size verification | adapter read-back | 1 |
| `rust/export/crates/dcp/src/lib.rs` NEW | 10 | CREATE | DCP package orchestration | `dcp-xml`, muxer, craft-media | 1 |
| `.../dcp/src/xml.rs` NEW | 10 | CREATE | CPL/PKL/ASSETMAP/VOLINDEX generation | craft-xml | 1 |
| `.../dcp/src/validate.rs` NEW | 10 | CREATE | Structural + essence validation | `dcp-xml`, MXF probe | 1 |
| `rust/export/crates/audio/src/plugin_host_vst/` NEW | 09 | INVESTIGATE | VST3/CLAP adapter spike (no compatibility promise) | feasibility report first | 3 |
| `rust/export/crates/render-graph/` / renderer (OFX) | 09 | INVESTIGATE | OFX adapter spike | C++ bridge decision | 3 |

### Documentation and runtime directories

| Entry | Gap(s) | Action(s) | Why | Dependencies | Order |
|---|---|---|---|---|---|
| `docs/` + SDK docs | 06 | CREATE | Model card, licences, capability matrix (neural vs classical) | legal review | 2 |
| `%APPDATA%/Octavius/extensions/` (runtime dir, not a repo path) | 09 | CREATE at runtime | Extension discovery root | installer | 3 |

---

## 2. EXCLUSIVE-OWNERSHIP CONFLICTS

Rule (`17 §6`): two gaps may not edit the same file concurrently. 29 files are named by 2+ gaps.
Serial order below follows: wave order first (`17 §3`), then additive-model edits before behavioural
edits, and contract producers before consumers. This ordering is a recommendation of this index, not
a statement of any single blueprint.

| # | File | Gaps | Recommended serial order | First owner |
|---|---|---|---|---|
| 1 | `octavius-core/src/model.rs` | 01,02,03,04,05,07,11 | 11 → 03 → 02 → 01 → 04 → 07 | 11 |
| 2 | `octavius-core/src/commands.rs` | 01,02,03,05,09,11 | 11 → 03 → 02 → 01 → 05 → 09 | 11 |
| 3 | `octavius-core/src/command_registry.rs` | 01,02,03,05,09 | 03 → 02 → 01 → 05 → 09 | 03 |
| 4 | `octavius-core/src/reducer/reduce.rs` | 01,02,03,11 | 11 → 03 → 02 → 01 | 11 |
| 5 | `octavius-core/src/reducer/mod.rs` | 01,02 | 02 → 01 | 02 |
| 6 | `octavius-core/src/reducer/locks.rs` | 01,02 | 02 → 01 | 02 |
| 7 | `octavius-core/src/history.rs` | 01,02 | 02 → 01 | 02 |
| 8 | `octavius-core/src/audio_registry.rs` | 06,09 | 06 → 09 | 06 |
| 9 | `octavius-core/src/lib.rs` | 01,02 | 02 → 01 | 02 |
| 10 | `octavius-app/src/changed_slices.rs` | 01,02 | 02 → 01 | 02 |
| 11 | `octavius-format/src/lib.rs` | 01,02,05 | 02 → 01 → 05 | 02 |
| 12 | `octavius-media/src/registry.rs` | 03,11 | 11 → 03 | 11 |
| 13 | `octavius-preview-cache/src/deps.rs` | 03,05 | 03 → 05 | 03 |
| 14 | `src/commands/mod.rs` (shell) | 01,02 | 02 → 01 | 02 |
| 15 | `src/app.rs` (shell) | 01,02,03,06,09,10,12 | 03 → 10 → 02 → 06 → 01 → 09 → 12 | 03 |
| 16 | `src/state/core.rs` (shell) | 01,06,08,09,12 | 06 → 01 → 09 → 12 (08 = NO CHANGE) | 06 |
| 17 | `engine-core/types/part_01.ts` | 01,02,11 | 11 → 02 → 01 | 11 |
| 18 | `engine-core/commands.ts` | 01,02,11 | 11 → 02 → 01 | 11 |
| 19 | `engine-core/reducer.ts` | 01,02,11 | 11 → 02 → 01 | 11 |
| 20 | `engine/commands/part_0X.ts` | 01,02 | 02 → 01 | 02 |
| 21 | `layout/sidebar-panels.tsx` | 01,02 | 02 → 01 | 02 |
| 22 | `render-graph/src/types.rs` | 04,05 | 04 → 05 | 04 |
| 23 | `renderer/src/pipeline.rs` | 04,05 | 04 → 05 | 04 |
| 24 | `runtime/src/pipeline.rs` | 03,04,07 | 03 → 04 → 07 | 03 |
| 25 | `protocol/src/export_config.rs` | 04,07 | 04 → 07 | 04 |
| 26 | `muxer/src/profiles.rs` | 04,10 | 10 → 04 | 10 |
| 27 | `src/commands/export.rs` (shell) | 04,10 | 10 → 04 | 10 |
| 28 | `src/ai/credentials.rs` (shell) | 08,10 | 10 → 08 | 10 |
| 29 | `apps/desktop/src-tauri/Cargo.toml` | 12,13 | 13 → 12 | 13 |

### 2.1 Conflict notes (aggregation findings)

- **N1 · `17 §4` group A is contradicted at file level.** Group A says GAP-03 Proxy + GAP-11 Smart
  bins have no shared files, but both E2 tables name `octavius-media/src/registry.rs`. They cannot
  run fully in parallel; serialise per row 12.
- **N2 · Project panel.** GAP-03's UI row names "project panel" without a path; GAP-11 owns
  `panels/project-panel.tsx`. Treat as a potential conflict if GAP-03 lands there.
- **N3 · GAP-11 registry omission.** GAP-11 adds command variants but its E2 table has no
  `command_registry.rs` (or `changed_slices.rs`) row, although every variant must be classified
  (compile error, `command_registry.rs:10-11` per 03/04). Aggregated consequence: GAP-11 will also
  contend for `command_registry.rs` and `changed_slices.rs` with 01/02/03/05/09.
- **N4 · gpu crate.** GAP-04 names `gpu/src/...` as an area (no file) and GAP-13 names
  `gpu/src/surface.rs`; no file-level conflict is counted, but they share a crate.
- **N5 · Area-level overlaps not counted as file conflicts:** GAP-01/GAP-02/GAP-09 all create UI dirs
  under `apps/editor-ui/src/features/editor/`; GAP-06/GAP-07/GAP-09 all touch the audio command
  surface; GAP-04/GAP-07 share the muxer crate (row 26 covers `profiles.rs` only).

### 2.2 Ownership notes carried from the blueprints

| Note | Blueprint |
|---|---|
| `MulticamAdapter` owns exactly `project.multicamGroups`; without it the group is outside the publication gate | 01 E3.8 |
| `Project.captions` is owned by VCS `CaptionAdapter`; transcript records live inside it (no new project field) | 02 E3.1 |
| `AssetRegistry` is not persisted; the project document is the durable truth | 03 E1.1 |
| Stage owners: authoring reducer, persistence format, evaluation, compilation render-graph, execution gpu, invalidation preview cache, undo octavius-app, deletion reducer | 05 E5 |
| `craft_audio::layout::ChannelLayout` becomes the single layout type across document, snapshot, playback, export, muxer | 07 E3.1 |
| VCS is reused as a library dependency only; `VCS_ENABLED` stays `false` (given product constraint) | 08 §0, E2 |
| Plugin host registry is owned by `state/core.rs`; permissions are host-owned, never plugin-supplied | 09 E3.5 |
| Delivery credentials stay in the OS vault; never returned to JS | 12 E2 |
| Metadata index lives in `octavius-app` and is never queried under the store lock | 13 E6 |
| Control-surface bindings are app-level preferences, not project state; manager behind one `AppState` mutex | 14 E3.6 |
| `octavius-core`/`octavius-app`/`octavius-playback` may not depend on platform traits | 15 E3 |
| One model root `<app-data>/models`; no second hidden directory | 08 E4 |

---

## 3. CONCURRENT-PROGRAMME READ-ONLY LIST

The Wave-1 ownership handoff is **NOT ESTABLISHED** (`17 §5`, `20`). These files must not be edited
by any gap implementation until the handoff is released. The second table adds files that at
HEAD `0402ce4` carry uncommitted modifications (`git status --short`, this session) and therefore
are active work.

### 3.1 Wave-1 shared contract files (declared read-only)

| File | Evidence | Why read-only | Gaps that would otherwise edit it |
|---|---|---|---|
| `apps/desktop/src-tauri/src/commands/dispatch.rs` | exists; task-declared | CMD-01 shared contract | none in E2 (cited by every gap) |
| `rust/engine/crates/octavius-app/src/dispatch_fenced.rs` | exists; modified; `17 §5` | W1 handoff not released | 09 |
| `rust/engine/crates/octavius-core/src/history.rs` | exists; modified; `17 §5` | W1 | 01,02 |
| `rust/engine/crates/octavius-core/src/keyframes.rs` | exists; modified; `17 §5` | W1 | none in E2 (cited) |
| `rust/engine/crates/octavius-core/src/reducer/**` | exists; modified; `17 §5` | W1 | 01,02,03,11 |
| `rust/engine/crates/octavius-core/src/time_convert.rs` | exists (untracked); `17 §5` | W1 | none in E2 (cited) |
| `apps/editor-ui/src/features/editor/engine/engine-core/reducer.ts` | exists; modified; `17 §5` | W1 | 01,02,11 |
| `apps/desktop/src-tauri/src/state/core.rs` | exists; modified; `17 §5` | W1 | 01,06,08,09,12 |

### 3.2 Additional files with uncommitted work at HEAD (must not be edited)

| File | Git status | Gaps that would otherwise edit it |
|---|---|---|
| `apps/desktop/src-tauri/src/app.rs` | modified | 01,02,03,06,09,10,12 |
| `apps/desktop/src-tauri/src/commands/audio_lab.rs` | modified | 06 |
| `apps/desktop/src-tauri/src/commands/export.rs` | modified | 04,10 |
| `apps/desktop/src-tauri/src/commands/media.rs` | modified | 03 |
| `apps/desktop/src-tauri/tauri.conf.json` | modified | 13 |
| `apps/editor-ui/src/features/editor/engine/engine-core/commands.ts` | modified | 01,02,11 |
| `rust/engine/crates/octavius-app/src/dispatch.rs` | modified | 11 |
| `rust/engine/crates/octavius-core/src/command_registry.rs` | modified | 01,02,03,05,09 |
| `rust/engine/crates/octavius-core/src/commands.rs` | modified | 01,02,03,05,09,11 |
| `rust/engine/crates/octavius-core/src/lib.rs` | modified | 01,02 |
| `rust/engine/crates/octavius-core/src/reducer/locks.rs` | modified | 01,02 |
| `rust/engine/crates/octavius-core/src/reducer/reduce.rs` | modified | 01,02,03,11 |
| `rust/engine/crates/octavius-core/src/ripple_delete/planner.rs` | modified | 02 (ripple compiler) |
| `rust/engine/crates/octavius-core/src/timeline_ops.rs` | modified | 01,02 (overwrite primitives) |
| `rust/engine/crates/octavius-format/src/lib.rs` | modified | 01,02,05 |
| `rust/engine/crates/octavius-media/src/lib.rs` | modified | 01 |
| `rust/engine/crates/octavius-media/src/blob_registry.rs` | untracked | 03 |
| `rust/engine/crates/octavius-playback/src/audio_session.rs` | modified | 07 |
| `rust/export/crates/evaluation/src/clip_eval.rs` | modified | 05 |
| `rust/export/crates/render-graph/src/builder.rs` | modified | 05 |
| `rust/export/crates/runtime/src/pipeline.rs` | modified | 03,04,07 |
| `rust/export/crates/runtime/src/validate.rs` | modified | 04 |
| `rust/export/crates/gpu/src/executor/core.rs`, `fp16.rs` | modified | 04 (gpu area) |
| `rust/export/crates/preflight/src/**` | modified | 04 (preflight area) |
| `rust/engine/crates/octavius-vcs/src/canonical.rs` | modified | 08 (dependency) |

(`git status --short` reports 68 modified tracked files plus untracked files; the rows above are the
intersection with the gap file set. `rust/engine/crates/octavius-media/src/time_convert.rs` and
`wire_time.rs` are also untracked concurrent-programme files.)

---

## 4. SUGGESTED IMPLEMENTATION ORDER (from `17` and `20`)

| Rank | Stage | Entry condition | Work | Gaps it unlocks |
|---|---|---|---|---|
| 0 | Wave 0 | release-capable Windows host | PERF-01 harness, RENDER-03 parity harness, UI tests in CI, QUAL-01 smoke | measurement for every later claim |
| 1 | Wave 1 | Wave 0 harness | CMD-01→02, TIME-01, HIST-01, KEYFRAME-01, RENDER-01→04, COLOR-01, EXPORT-01, LIFE-01→03, AUDIO-01→02, MEDIA-01→02, UI-01, AGENT-01 | 02 (CMD/TIME), 03 (MEDIA), 04 (COLOR/RENDER/EXPORT), 06/07 (AUDIO), 01 (TIME/CMD/UI), 05 (RENDER/CMD), 08 (LIFE), 10 (MEDIA/EXPORT), 11 (MEDIA), 12 (UI) |
| 2 | Wave 2 | Wave 1 contracts released + ownership handoff | GAP-03 Proxy, GAP-11 Smart bins, GAP-10 Delivery queue, GAP-02 Text-based editing | starts the file clusters `octavius-media/registry.rs`, `octavius-format`, shell `app.rs` |
| 3 | Wave 3 | Wave 2 integration + render/audio parity | GAP-04 HDR (COLOR+RENDER+EXPORT), GAP-06 AI audio (AUDIO+inference), GAP-01 Multicam (TIME+CMD+UI) | doc 17 chain: 04 → 06 → 07 |
| 4 | Wave 4 | Wave 3 contracts + product decisions | GAP-05 Node compositing, GAP-09 Plugin SDK, GAP-07 Immersive, GAP-12 Control surfaces, GAP-08 Collaboration (PD-01), GAP-13 Cross-platform (PD-04) | 08 server → 13; 12 device → 13 |

Critical-path notes (`17 §2–§5`): GAP-04 → GAP-06 → GAP-07; GAP-06 → GAP-07; GAP-08 server →
GAP-13; GAP-12 device → GAP-13. GAP-05 and GAP-01 must not run together (both touch model/render
graph). GAP-08/09/12/13 are design-only until their product decisions, so they add documents, not
code, in the near term. No gap starts before Wave 1's shared contracts are released.

---

## 5. COUNTS

| Measure | Value |
|---|---|
| E2 rows aggregated (13 blueprints) | 249 |
| Unique file/area entries after normalisation (§1 row count) | 194 |
| Rows marked NEW (path absent at HEAD) | 91 |
| E2 rows editing existing paths | 158 (incl. NO CHANGE, ADAPT, INVESTIGATE, TEST ONLY rows) |
| File-level ownership conflicts (2+ gaps) | 29 |
| Paths checked with Test-Path | 100 (97 existed, 3 missing as written; §0.4) |
| Crates with zero E2 rows | octavius-clipping, soundcraft-dsp, encoder, snapshot |

Per-gap detail (NEW counts are the rows marked NEW in §1):

| Gap | E2 rows | NEW rows | Files shared with another gap |
|---|---|---|---|
| 01 | 30 | 10 | model, lib, commands, registry, reduce, reducer/mod, locks, history, changed_slices, format/lib, commands/mod, app.rs, state/core, part_01, commands.ts, reducer.ts, part_0X, sidebar-panels |
| 02 | 26 | 8 | model, lib, commands, registry, reduce, reducer/mod, locks, history, changed_slices, format/lib, commands/mod, app.rs, part_01, commands.ts, reducer.ts, part_0X, sidebar-panels |
| 03 | 22 | 2 | model, commands, registry, reduce, media/registry, deps, app.rs, runtime/pipeline |
| 04 | 28 | 1 | model, render-graph/types, renderer/pipeline, runtime/pipeline, protocol/export_config, muxer/profiles, commands/export |
| 05 | 16 | 6 | model, commands, registry, format/lib, deps, render-graph/types, renderer/pipeline |
| 06 | 17 | 7 | audio_registry, app.rs, state/core |
| 07 | 16 | 4 | model, runtime/pipeline, protocol/export_config |
| 08 | 14 | 11 | state/core (NO CHANGE), ai/credentials |
| 09 | 19 | 10 | commands, registry, audio_registry, app.rs, state/core |
| 10 | 19 | 12 | app.rs, muxer/profiles, commands/export, ai/credentials |
| 11 | 14 | 2 | model, commands, reduce, media/registry, part_01, commands.ts, reducer.ts |
| 12 | 15 | 12 | app.rs, state/core, Cargo.toml |
| 13 | 13 | 6 | Cargo.toml |

(`Files shared with another gap` lists the multi-gap rows of §1; see §2 for serial order.)
