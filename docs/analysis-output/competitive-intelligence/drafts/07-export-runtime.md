# 07 · Export / Encoding Runtime

- **Repository:** `D:\Octavius_Studio_Native` (Windows, PowerShell), branch state as found on 2026-12-22.
- **Mission:** evidence-first reverse engineering of the export/encoding runtime.
- **Method:** source only. No builds, no test runs, no repo modification. Every claim below cites an exact path and line range. Recorded test results are cited from the repo's own forensic baseline file, not re-run.
- **Confidence labels:** `PROVEN` = read directly in source; `RECORDED` = a repo artifact reports it (not re-run here); `UNMEASURED` = no evidence in scope; `UNKNOWN` = not established.

---

## 1. Scope & coverage ledger

### 1.1 Read in full

| File | Lines | What it is |
|---|---|---|
| `rust/export/crates/encoder/src/lib.rs` | 254 | Legacy in-memory RGBA "encoder" |
| `rust/export/crates/encoder/src/backend.rs` | 301 | Backend-neutral encoder trait (seam) |
| `rust/export/crates/encoder/src/capability.rs` | 256 | Encoder capability model + registry |
| `rust/export/crates/muxer/src/lib.rs` | 1188 | FFmpeg-CLI muxer, stream handle, ProRes path |
| `rust/export/crates/muxer/src/profiles.rs` | 1750 | Codec × container × pixel-format rulebook |
| `rust/export/crates/muxer/src/rate_control.rs` | 325 | CRF/CBR/VBR mapping, advanced options |
| `rust/export/crates/muxer/src/capabilities.rs` | 311 | Runtime capability snapshot from FFmpeg build |
| `rust/export/crates/muxer/src/capabilities/tests.rs` | 26 | Capability unit tests |
| `rust/export/crates/protocol/src/messages.rs` | 660 | Wire messages, codec/container enums, rate math |
| `rust/export/crates/protocol/src/export_config.rs` | 458 | Canonical export configuration + validation |
| `rust/export/crates/protocol/src/rendering_profile.rs` | 128 | RGBA8-fast vs RGBA16F-quality profile |
| `rust/export/crates/protocol/src/snapshot.rs` | 457 | Snapshot v2 wire contract |
| `rust/export/crates/protocol/src/handshake.rs` | 40 | Handshake request/response |
| `rust/export/crates/protocol/src/capabilities.rs` | 49 | Capability enum |
| `rust/export/crates/runtime/src/pipeline.rs` | 2244 | Canonical in-process export pipeline |
| `rust/export/crates/runtime/src/validate.rs` | 395 | Post-mux validation + atomic promotion |
| `rust/export/crates/runtime/src/events.rs` | 124 | Transport-independent progress/log/outcome sink |
| `rust/export/crates/runtime/src/config.rs` | 101 | Token policy, origins |
| `rust/export/crates/runtime/src/native_config.rs` | 94 | Rust-owned output dirs / container kinds |
| `rust/export/crates/runtime/src/assets.rs` | 123 | Content-addressed asset staging |
| `rust/export/crates/runtime/src/error.rs` | 109 | Export error domain |
| `rust/export/crates/runtime/src/state.rs` | 86 | Advertised runtime capabilities |
| `rust/export/crates/runtime/src/registration.rs` | 111 | `service.json` registration |
| `rust/export/crates/runtime/src/lifecycle.rs` | 49 | Idle shutdown |
| `rust/export/crates/runtime/src/main.rs` | 196 | Legacy runtime binary entry |
| `rust/export/crates/runtime/src/bake_job.rs` | 446 | Connector bake (ProRes 4444) |
| `apps/desktop/src-tauri/src/commands/export.rs` | 1407 | Tauri export commands, queue, worker |
| `apps/desktop/src-tauri/src/commands/export_watchdog.rs` | 160 | Stall watchdog |
| `rust/engine/crates/octavius-app/src/export_manager.rs` | 386 | Engine-side FIFO export queue |

### 1.2 Read in part

- `rust/export/crates/runtime/src/job.rs` (≈1,620+ lines): read 1–200, 200–700, 700–1150, 1150–1620.
- `rust/export/crates/runtime/src/service.rs` 1–200; `session.rs` 1–220; `server.rs` 1–140; `http_server.rs` 1–160; `profile.rs` 1–120; `transport_parity.rs` 1–120; `provider_map.rs` 120–219; `export_diag/context.rs` 1–60; `export_diag/pipeline_logging.rs` 1–130; `baseline_recovery_tests.rs` 1–90; `export_lifecycle_tests.rs` 1–80.
- `rust/export/crates/encoder/src/convert.rs` 1–120 (of 217).
- `rust/export/crates/protocol/src/perf.rs` 1–100 (of 1945); `resource_pressure.rs` 1–80 (of 994).
- `rust/export/crates/snapshot/src/project_state.rs` 1–120 and 200–339; `validate.rs` 1–200.
- `rust/export/crates/preflight/src/lib.rs` 1–150; `analyzer.rs` 1–120; `manifest.rs` 1–120.
- Integration tests: headers only for `e2e_export_test.rs` (664–793 read), `canonical_parity_test.rs`, `golden_parity_test.rs`, `w1_parity_harness.rs`, `manifest_parity_test.rs`, `typography_e2e_test.rs`, `interaction_test.rs`, `transition_export_matrix.rs`, `transition_parity_18.rs`, `phase0_export_gate_guard.rs`, `minimal_export_verify.rs`, `executor_error_test.rs`, `rendering_profile_e2e_test.rs`, `hybrid_backend_routing.rs`.
- `rust/export/crates/muxer/tests/export_formats.rs` (1–543) and `export_catalogue.rs`/`muxer_test.rs` headers.
- `analysis-output/forensic-2026-12-21/BENCHMARK_BASELINE.json` (full) and `rust/export/tests/coverage-report.json` (first 60 lines).

### 1.3 Not read

`protocol/src/{effect_backends,typed_value,error,perf_decoder,perf_import,perf_decoder_attribution}.rs`; `snapshot/src/{lib,normalize}.rs`; most of `snapshot/validate.rs` after line 200; `preflight/src/validator.rs` and most of `preflight/src/capability/*`; `runtime/src/package_job.rs`; `runtime/src/export_diag/{preflight_logging,typography_trace,typography_trace_tests}.rs`; the rest of `session.rs`, `server.rs`, `http_server.rs`, `job.rs`; bodies of ~38 integration test files (counts collected instead); decoder/audio/renderer/evaluation internals (outside scope, touched only where the export path calls them).

Correctness of anything in 1.3 is not asserted here.

---

## 2. Architecture & data flow

### 2.1 Three execution surfaces

1. **Desktop in-process export (production):** `apps/desktop/src-tauri/src/commands/export.rs` → `ner_runtime::run_export_job` (`rust/export/crates/runtime/src/pipeline.rs:173`) → `ner_muxer` → FFmpeg.
2. **Legacy WebSocket runtime binary (dev/CI shim):** `rust/export/crates/runtime/src/main.rs` + `server.rs`/`session.rs`/`job.rs`. The crate manifest describes it as "in-process library (canonical) + legacy standalone binary (dev/CI shim)" (`analysis-output/forensic-2026-12-21/cargo_metadata_export.json`, ner-runtime entry). `job.rs::run_export_pipeline` (`job.rs:206`) is a parallel implementation of the same stages.
3. **Connector jobs:** package (`package_job.rs`) and bake (`bake_job.rs`) over the same WS protocol.

A third job-state model lives in the engine: `ExportManager` FIFO (`export_manager.rs:76–249`), used by the Tauri shell. `ExportService` (`service.rs:55`) is the runtime's own lifecycle owner but is referenced in production nowhere outside tests/parity (`transport_parity.rs:1104–1192`; no `ExportService` references in `apps/desktop`). So there are effectively **three queue/state owners** for one concept.

### 2.2 Desktop export end-to-end (PROVEN)

1. **Submit.** `octavius_export_start` (`export.rs:819–858`) → `queue_native_export` (`export.rs:860–1122`). The target is parsed from strings into `Container`/`VideoCodec`/`AudioCodec`/`Quality` (`887–961`). An unknown name is refused, not defaulted (`907`, `937`, `953`, `960`).
2. **Config precedence.** A canonical `ExportConfiguration` overrides flat fields (`986–1002`); it is validated first (`987`). Rate precedence: explicit `fps_num/fps_den` > config `frame_rate` > legacy integer `fps` (`974–999`).
3. **Boundary validation.** `MuxProfile::new(...)` is called *before* queueing so an illegal codec/container pairing is refused before any render (`1045–1052`).
4. **Freeze.** The project is cloned at submission (`freeze_submission_project`, `export.rs:599–607`, called at `1063`) so later edits cannot change a queued job (EA-01).
5. **Queue.** One lock inserts into `ExportQueue { manager, requests, cancel_tokens }` (`583–590`, `1107–1113`). A worker thread is spawned only if none is running (`1114–1120`).
6. **Claim.** `claim_next_export` returns job + request + frozen project (`671–683`); `ExportManager::start_next` enforces single-flight FIFO (`export_manager.rs:114–129`).
7. **Derive job inputs.** `project_to_state` (scene) and `project_to_audio_snapshot` (audio) from the frozen project (`export.rs:1163–1164`); frame window from the frozen project (`resolve_export_window`, `619–665`, called `1185–1192`); exact rational fps (`1158–1162`).
8. **Matte provider** is built from the same snapshot (`1224–1228`); missing staging aborts before render.
9. **Watchdog + sink.** Watchdog spawn (`1235–1242`), `WorkerSink` (`743–811`).
10. **Run.** `tauri::async_runtime::block_on(run_export_job(...))` (`1265–1267`).
11. **Settle once.** `ExportDone` emitted only if `done_emitted.swap(true)` was false (`1317–1322`).
12. **Deliver.** The artifact stays in `%TEMP%/native-export`; `octavius_export_save` opens a native dialog and `promote_export_file` copies to a sibling temp then renames in the destination directory (`export.rs:51–75`, `1375–1406`).

### 2.3 Inside `run_export_job` (`pipeline.rs:173–1064`)

Order of stages with exact anchors:

- Diagnostic mode set per job: `192`.
- Matte staging validated before any output: `198–210`.
- Output parent created: `212–214`.
- Exact rational rate: `218`; window start: `222`.
- **Preflight:** registry `CapabilityRegistry::with_currently_supported()` (`247`), structural `check_snapshot` + `check_project` (`248–249`), blocking issues abort (`272–274`), warnings logged (`275–277`).
- **Transition gate (fail closed, PRA-03):** `export_transition_blockers` (`287–296`); any blocker aborts (`297–313`).
- **Asset preload + audit:** `326–328`.
- **Audio:** rendered in bounded windows to a temp `f32le` file (`346–482`); audio-only clip failures abort (`415–434`), video-embedded audio gaps are warnings (`435–445`), zero frames with audio clips present aborts (`451–461`).
- **Eval engine + fonts:** `496–538`.
- **Backend selection:** `analyze_project_requirements` against GPU/CPU registries (`541–543`); hybrid policy (`544–580`); renderer construction (`583–595`); hard GPU-required transition check (`601–614`).
- **Diagnostics:** session, capability report, text coverage, project state (`621–637`).
- **Provider map:** one decoder per cursor slot (`647–680`); in-range missing sources block the job (`682–712`).
- **Muxer construction:** `Mp4Muxer::new_with_frame_rate` (`719–720`), pixel aspect only when output dims equal snapshot dims (`725–729`), `try_with_config` or `try_with_settings` (`730–737`).
- **Temp output:** `.{name}.part-{job_id}.tmp.{ext}` (`744–749`; `validate.rs:54–62`).
- **Streaming vs buffered:** container exports stream into FFmpeg (`754–772`); picture sequences keep the buffered encoder (`753–754`, `912–914`).
- **Frame loop:** `782–921`; eval (`815–818`), render (`835–843`), window-offset time (`803`), canonical frame (`877–885`), write (`887–920`).
- **Finish/mux:** `923–996`; `StreamHandle::finish` or buffered `mux`/`mux_with_audio_file`.
- **Artifact checks:** size > 1000 bytes (`998–1004`), ffprobe/decode validation (`1007–1024`), backup-swap promotion (`1025–1028`).
- **Summary + forensic report:** `1050–1063`.

### 2.4 Two pipelines and the parity harness

`pipeline.rs` (canonical) and `job.rs` (legacy WS) implement the same stages twice. `transport_parity.rs:1–27` documents the gate: same snapshot/settings on both sides, same render-state constructor, no transport concepts, exact comparison unless a documented decoder tolerance. It is a test-only module (`runtime/src/lib.rs:33–38`, `45–50`). Notable behavioural differences found:

| Aspect | `pipeline.rs` (desktop) | `job.rs` (WS) |
|---|---|---|
| Frame storage | streams to FFmpeg for containers (`754–772`) | buffers every RGBA frame in `VideoEncoder` (`678–679`, `1071–1215`, `1321`) |
| Post-mux validation | ffprobe + decode + duration/frames/audio (Section 4.5) | only file size warning (`1375–1453`) |
| Cancellation check | every frame (`783–785`) | every 10 frames (`1079–1081`) |
| Output path | container-derived (partially, see D6) | hardcoded `{job_id}.mp4` and `...mp4` URL (`103–109`, `124–127`) |
| Audio sample rate | config or 48 kHz (`346–358`) | fixed 48 kHz stereo (`587`) |
| Watchdog | Tauri-level (Section 4.3) | none |

### 2.5 Protocol messages (`protocol/src/messages.rs`)

- Client → server: `Hello { token }`, `ExportSubmit`, `ExportCancel`, `ConnectorPackageSubmit`, `ConnectorBakeSubmit` (`25–37`).
- Server → client: `HelloOk`, `HelloFailed`, `ExportAccepted`, `ExportRejected`, `ExportProgress`, `ExportLog`, `ExportCompleted`, `ExportFailed`, connector counterparts (`55–69`).
- `ExportSettings` is the legacy flat contract (`113–142`): dims, integer fps + rational pair, codec, container, quality, color range, audio, rendering profile. Defaults are H.264/MP4/AAC/High (`150–166`).
- Exact rate handling: `canonical_frame_rate` (`180–186`), `rational_from_f64` with broadcast presets (`197–225`), `frame_rate_rational` (`231–237`).
- Progress payload `ExportProgress { job_id, state, percent, frame_index, total_frames, message }` (`431–438`); `JobState` `Queued…Completed` (`401–412`).
- Handshake: protocol version 1.0, schema versions, required/preferred capabilities (`handshake.rs:5–40`); runtime `HelloOk` adds build id/timestamp (`messages.rs:73–90`).
- Capability enum includes `ExportPause` (`capabilities.rs:5–18`) but **no pause message or implementation exists** anywhere in the runtime (grep over `rust/export` finds only the enum and its `as_str`).
- Auth: optional shared token, constant-time compare (`session.rs:21–28`, `84–94`); release builds refuse to serve without a token (`config.rs:52–65`, `server.rs:28–40`); Origin allow-list enforced server-side (`server.rs:66–100`, `102–128`).

### 2.6 Snapshot format (`protocol/src/snapshot.rs`)

- `SNAPSHOT_VERSION = 2` (`snapshot.rs:13`), a frozen contract: canonical keyframe names (`24–50`), audio keys (`53–59`), mask keys (`62–66`), crop keys (`69–74`).
- `ExportSnapshot` fields (`113–149`): version, evaluator version, scene revision, id/name, fps, dims, duration, start/end/total frames, background, tracks, clips, transitions, keyframes-by-clip, fonts, global grading, master volume, optional pixel aspect.
- `ExportClip` (`195–223`): type string, track, name, display/trim ranges, transform, free-form `details` map, effects, keyframe ids, source fps/duration, merged data.
- Keyframes (`318–386`) carry legacy bezier handles, per-segment interpolation, preset id/params, typed payload (authoritative over `value`), and a flattened `extra` map so unknown newer fields are preserved.
- Transition (`285–313`) carries kind/family/shader, resolved controls, placement and reverse.
- `ProjectState::from_snapshot` validates first and **refuses unknown clip types** rather than coercing to Video (`snapshot/src/project_state.rs:211–264`, merged types `275–303`).
- Structural validation (`snapshot/src/validate.rs:111` onwards): version mismatch, invalid fps/dims, empty project, duplicate ids, orphaned keyframes, unknown keyframe property, non-numeric typed payloads, invalid transition refs, un-migrated legacy crop, typography/mask/shape errors. Non-renderable clip types (`motion-graphic`, `illustration`, `overlay`) are blocking when in the export range (`59–61`, `297–355`); `adjustment` is a warning (`62–64`).
- Pixel aspect is additive-optional and skipped when square (`80–102`, `146–148`).

---

## 3. Codec / container support evidence

### 3.1 The key fact

**There is no in-house encoder.** All video and audio encoding is performed by an external FFmpeg executable driven over stdin/stdout (`muxer/src/lib.rs:625–686`, `793–869`; ffmpeg resolved through `ner_decoder::find_ffmpeg`, `lib.rs:22–28`). The `ner_encoder` crate is an RGBA frame store plus an *unimplemented* backend seam:

- `VideoEncoder` stores `Vec<EncodedChunk>` of raw RGBA in memory (`encoder/src/lib.rs:24–35`, `60–103`). No compression.
- `VideoEncoderBackend` trait (`encoder/src/backend.rs:208–246`) has **no implementation anywhere in the repository** (grep `impl VideoEncoderBackend|VideoEncoderBackend for` → no matches).
- The encoder capability registry (`encoder/src/capability.rs:114–171`) is **never populated in production**; `register` is called only in its own tests.
- `ExportConfiguration` refuses `backend: "native-h264"` (`export_config.rs:251–254`), and a test states "The clean-room native H.264 backend was removed (dead-code Phase 2)" (`export_lifecycle_tests.rs:18–29`).

So codec support is exactly "what the local FFmpeg build has", filtered at runtime.

### 3.2 Video codecs (rulebook, `muxer/src/profiles.rs`)

Encoder preference per codec (`518–549`), pixel format/alpha (`121–292`). Software encoders are preferred; hardware names are fallbacks only.

| Wire codec | Preferred encoders (first = used if present) | Pixel format | Keeps alpha | Notes |
|---|---|---|---|---|
| h264 | libx264, h264_nvenc, h264_qsv, h264_amf | yuv420p | no | MP4/MOV/MKV/MXF/TS/AVI/MPEG2/FLV/Ogg (`313–325`) |
| h265 | libx265, hevc_nvenc, hevc_qsv, hevc_amf | yuv420p10le | no | MP4/MOV/MKV/MXF/TS (`326–335`) |
| av1 | libsvtav1, libaom-av1, av1_nvenc, av1_qsv, av1_amf | yuv420p10le | no | MP4/MKV/WebM (`336–339`) |
| vp9 | libvpx-vp9, vp9_qsv, vp9_vaapi | yuv420p | no | WebM/MKV/MP4 (`340–343`) |
| vp8 | libvpx, vp8_vaapi | yuv420p | no | WebM/MKV (`344`) |
| prores422 / lt / hq / 4444 / 4444xq / raw | prores_ks, prores_aw | yuv422p10le / yuva444p10le / rgba | 4444+ yes | MOV only (`345–350`) |
| dnxhd / dnxhr / dnxhr_lb | dnxhd | yuv422p | no | MOV/MXF (`351–353`) |
| mpeg2 | mpeg2video | yuv420p | no | MPEG2/TS/MKV/MOV (`354–362`) |
| mpeg4 | mpeg4 | yuv420p | no | AVI/MOV/MKV (MP4 deliberately excluded, `363–370`) |
| jpeg2000 | mjpeg2000, jpeg2000 | yuv422p | no | MXF/MOV/MKV (`371–374`) |
| cineform | cfhd | yuv422p | no | MOV/MXF/AVI |
| huffyuv | huffyuv | yuv422p | no | AVI/MOV |
| utvideo | utvideo | yuv422p | no | MOV/MKV/AVI |
| uncompressed | rawvideo | yuv422p | no | AVI/MOV/MKV |
| png / exr / dpx / jpeg / targa | png / exr / dpx / mjpeg / targa | rgba / rgba / rgba / yuvj420p / rgba | png/exr/dpx/targa yes | image sequences only (`388–392`) |

- `Unknown` has no traits, no containers, no encoders (`290–291`, `547`, tests `1641–1682`).
- Container traits and extensions: `406–508`. MP4, MOV, MXF, MKV, AVI, WebM, FLV, MPEG-TS, Ogg, MPEG-PS + 5 image-sequence kinds.

### 3.3 Audio codecs (`profiles.rs:615–671`)

| Wire audio | FFmpeg encoder | Fixed bitrate (`1384–1395`) |
|---|---|---|
| aac | aac | 192k |
| mp3 | libmp3lame | 192k |
| pcm | pcm_s16le | n/a |
| flac | flac | n/a |
| opus | libopus | 128k |
| vorbis | libvorbis | 192k |
| ac3 | ac3 | 384k |
| eac3 | eac3 | 384k |
| alac | alac | n/a |

Container restrictions include WebM = Opus/Vorbis only, MXF = PCM only, sequences = none (`639–671`). `None` is legal everywhere. Audio arrives as a 16-bit WAV temp (`write_wav`, `lib.rs:1121–1154`) or a caller-owned f32le raw file (`97–134`, `774–791`).

### 3.4 What is actually proven by a real encode

`muxer/tests/export_formats.rs:145–163` runs 17 representative pairings through the real muxer, including MP4 H.264/H.265/AV1, MOV ProRes 422/4444/DNxHR, MXF DNxHR, MKV H.264/VP9, WebM VP9, AVI MPEG-4, FLV/TS H.264, and PNG/EXR/JPEG sequences. It probes the output, checks codec family, dimensions, audio presence and alpha (`266–373`), requires ≥10 proven formats (`398–403`), and separately proves ProRes 4444 and PNG alpha on real bytes (`406–481`).

Caveats (PROVEN in the test code):
- A mux error is recorded in `skipped`, not `failures` (`237–240`), so a genuinely broken pairing can be skipped rather than fail.
- If ffmpeg/ffprobe are absent the whole test returns early as "SKIPPED" (`167–170`) instead of failing.

`muxer/src/capabilities.rs:208–300` builds the UI-facing snapshot from the real binary: encoders present, codecs-by-container intersection, quality scales, and hardware encoders only after a real 1-frame trial encode (`181–204`, `291–297`).

### 3.5 Hardware acceleration

- **Encode:** hardware encoders (NVENC/QSV/AMF/VAAPI) appear only as fallback entries after software encoders (`profiles.rs:518–549`). `AccelMode` (`Auto|Hardware|Software`, `export_config.rs:38–43`) is carried into `EncodeOptions.accel` (`rate_control.rs:86`; set at `muxer/src/lib.rs:257`) and is **never read anywhere** (grep `options.accel|\.accel\b` finds only the definition and the assignment). Requesting "Hardware" therefore does nothing.
- If FFmpeg lacks the software encoder, `resolve_encoder` can select a hardware one (`profiles.rs:598–608`), but `video_args` still emits software-encoder arguments (e.g. `-crf`, `-preset ultrafast` for H.264/H.265, `1238–1244`, `1294–1365`). The module's own comment (`588–597`) says NVENC rejects `-preset ultrafast`, so this path is expected to fail; it is a latent defect, not a working fallback.
- **Decode:** hardware decode exists in the decoder (outside this scope) via `optimal_hwaccel` (`decoder/src/types.rs:291`), FFmpeg `-hwaccels` probing (`decoder/src/ffmpeg/capabilities.rs:40–41`, `102`), and `-hwaccel` on the streaming child (`decoder/src/streaming/process.rs:170–172`; `decoder/src/video_provider.rs:659–665`). Export uses those providers through `provider_map` (`runtime/src/provider_map.rs:129–168`).

### 3.4 Resolution / fps / bitrate / quality

- Resolution and fps: any non-zero values are accepted; the only validation is `> 0` (`export_config.rs:194–199`) and non-zero rate in the backend request (`backend.rs:119–137`). There are no maxima (software `EncoderCapability` uses `u32::MAX`, `capability.rs:66–70`), no even-dimension check, and no per-codec geometry validation before FFmpeg (DNx/ProRes legal geometry is a real constraint documented at `muxer/tests/export_formats.rs:37–45`).
- Quality: the legacy enum maps to CRF/q values Low 30 / Medium 24 / High 18 / Ultra 14 (`profiles.rs:1216–1229`). A 0–100 config quality maps inversely onto each codec's scale (`rate_control.rs:113–126`; scales at `25–47`: H.264/H.265 0–51, AV1/VP9 0–63, VP8/MPEG-4/MPEG-2 1–31 `q:v`). For MPEG-2/MPEG-4/VP8 the legacy 18 is emitted as `-q:v 18`, i.e. "medium" on a 1–31 scale despite `Quality::High` (`1294–1365`).
- Rate control: CQ (CRF, default), CBR (target/min/max/buffer), VBR (target/max/buffer) (`rate_control.rs:130–184`). Intra-frame codecs (ProRes, DNx, uncompressed) refuse bitrate modes (`139–153`).
- Presets: `quality_scales` and a preset *name list* ("youtube", "instagram", …) are exposed (`capabilities.rs:228–236`) but no code maps those names to any settings (grep finds only that list).
- GOP: `-g` only when requested (`187–196`).

---

## 4. Reliability

### 4.1 Progress reporting

- Canonical `Stage` enum: Queued, Preflighting, Preparing, Decoding, Rendering, Readback, Encoding, Muxing, Finalizing (`events.rs:10–21`).
- Percent scale in `pipeline.rs`: preflight 1, preparing 3, decoding 5, rendering 10→80, readback 80, encoding 82, muxing 85, finalizing 100 (`237–245`, `317–325`, `335–343`, `485–493`, `786–797`, `925–955`, `1040–1048`).
- Frame progress is emitted every 10 frames and on the last frame (`786`), plus stage boundaries.
- Tauri events: `octavius://export-progress` and `octavius://export-done` (`export.rs:783–794`, `1321`); 0–1 progress is frame-derived and clamped (`export_manager.rs:141–151`).
- WS protocol carries `ExportProgress`/`ExportLog`/`ExportCompleted`/`ExportFailed` (`messages.rs:55–69`).

### 4.2 Cancellation

- Cooperative `CancellationToken`; checked every frame in `pipeline.rs` (`783–785`) and at stage boundaries (`330–332`, `480–482`, `943–946`, `993–996`).
- Tauri cancel (`export.rs:1338–1350`) flips the manager flag and cancels the token directly (so a job stuck in audio mix/mux stops).
- Queued jobs are cancelled immediately; running jobs stay `Running` until the worker acknowledges (`export_manager.rs:156–174`, `209–216`).
- A cancelled export is never promoted: on error after cancel the temp is discarded (`pipeline.rs:989–996`), and `StreamHandle::Drop` kills FFmpeg and removes the temp + audio WAV (`muxer/src/lib.rs:957–974`). Test: `export_lifecycle_tests.rs:31–80`.
- Limits: a cancel arriving after `StreamHandle::finish()` starts is only honoured after FFmpeg exits; the buffered `mux` path checks the token only before spawning FFmpeg (`muxer/src/lib.rs:357–369`). There is no mid-FFmpeg cancellation other than dropping the handle.

### 4.3 Watchdog (`apps/desktop/src-tauri/src/commands/export_watchdog.rs`)

- Constants: heartbeat after 60 s of silence, hard stall after 15 min, poll every 5 s (`29–33`).
- Shared atomics: last progress, last frame/total, `done_emitted` (`43–53`); `note_progress` on every pipeline progress event (`62–67`).
- On stall: claim `done_emitted`, cancel the token, mark the job failed, emit one `export-done` (`93–121`). On silence: emit a heartbeat with the manager's progress and a "still working" message (`123–156`).
- Exactly-once terminal event is guaranteed by `done_emitted.swap` on both the watchdog and worker paths (`export_watchdog.rs:14–16`; `export.rs:1314–1322`).
- Only the desktop path has a watchdog; the WS runtime does not.

### 4.3b Error handling / recovery

- Typed error domain `ExportError` with `InvalidSnapshot`, `PreflightBlocked`, `UnsupportedBackend`, `UnsupportedRenderingProfile`, `GpuRequired`, `MissingMatteStaging`, `Asset`, `Render {frame}`, `Mux`, `AudioMix`, `Cancelled`, `Busy`, `UnknownJob`, `Io` (`runtime/src/error.rs:11–74`).
- Fail-closed policies: preflight blocking (`pipeline.rs:272–274`), unverified transitions (`279–313`), missing in-range media (`688–712`), audio-only render failures (`415–434`), matte staging (`198–210`).
- Fallbacks: streaming mux failure → PNG re-encode fallback (`muxer/src/lib.rs:371–389`); sequence raw pipe failure → PNG fallback (`467–476`, `582–622`). No retry of an export job anywhere in the runtime.
- Connector bake has a **placeholder fallback**: if the real render fails, it generates a black/transparent ProRes via `lavfi` and still returns success (`bake_job.rs:95–149`). Only a warning is logged; verification failures are warnings too (`90–92`, `145–147`).

### 4.4 Atomicity and post-mux validation (desktop path)

- Render to a job-unique sibling temp (`validate.rs:54–62`); size sanity (`pipeline.rs:998–1004`).
- Validation (`validate.rs:77–178`): reopen with ffprobe, require a decodable video stream, exact dimensions, codec name, finite duration within `max(2 frames, 1%)`, frame count within ±1, decode a mid-timeline frame through the same provider stack as preview, optional oracle MAE compare (default tolerance 12, `181–207`), audio presence and duration when mixed.
- Promotion is a backup-swap rename: previous output moved aside, temp renamed in, previous restored on failure, backup deleted only after success (`361–395`).
- The WS path does **not** do this: it writes `{job_id}.mp4` directly and only checks existence/size (`job.rs:1375–1453`).

### 4.5 Memory

- Desktop container export: constant memory by construction. Frames are piped one at a time to FFmpeg (`pipeline.rs:887–920`; `muxer/src/lib.rs:885–901`), with backpressure from the pipe; audio is disk-backed f32le (`346–482`).
- Desktop **sequence** export is buffered: all frames stay in `VideoEncoder` until the end (`pipeline.rs:753–754`, `912–914`, `964–982`), so memory scales with frames × resolution. The PNG fallback additionally writes every frame as a PNG to a temp dir (`muxer/src/lib.rs:689–738`).
- WS runtime path is buffered for every container: all RGBA frames in RAM before FFmpeg starts (`job.rs:678–679`, `1071–1215`, `1321`). At 1080p RGBA (≈8.3 MB/frame) even one minute at 30 fps is ≈15 GB. This is the single largest memory risk found.
- ProRes/bake path is also buffered (`bake_job.rs:205–238`; `muxer/src/lib.rs:1035–1081`).

### 4.6 Throughput

`UNMEASURED`. No export throughput benchmark exists in scope; `BENCHMARK_BASELINE.json:93–98` explicitly lists "export throughput … memory growth" as not measured. Structural observations: one frame at a time in a single loop (no frame-level parallelism, `pipeline.rs:782–921`); GPU render and FFmpeg encode overlap through the pipe; FFmpeg is multi-threaded by default because `deterministic` is passed `false` at both production call sites (`pipeline.rs:759–766`; the only `begin_stream*` calls in the repo) so `-threads 1` is never added (`muxer/src/lib.rs:829–833`).

### 4.7 Preview/export parity

- Both use the same evaluator and renderer crates. Export: `EvaluationEngine` + `RenderPipeline` directly (`pipeline.rs:496–497`, `815–843`). Preview: `octavius_playback::scene` calls `EvaluationEngine::new().evaluate(...)` (`rust/engine/crates/octavius-playback/src/scene/rendering.rs:59`, `projection.rs:706`, `context.rs:684`) and renders through the same `RenderPipeline` (`apps/desktop/src-tauri/src/preview_pipeline/render.rs:112–251`).
- The live playback fast path **bypasses** `EvaluationEngine` (`preview_pipeline/render.rs:370–437`, comment at `410–414`); scrub/stills do not. Export always evaluates.
- Frame identity is exact-rational on both sides (`pipeline.rs:119–123`; `preview_pipeline/render.rs:127–129`), but export overwrites the snapshot fps with the requested export rate (`export.rs:1195`), while preview evaluates at the project's scene fps (`preview_pipeline/render.rs:144–161`). When the export rate differs from the project rate, animation sampling can differ; parity is only guaranteed at matching rates (`UNKNOWN` whether this is tested).
- Delivery boundary differs: preview converts FP16→RGBA8 in the shell (`preview_pipeline/render.rs:14–35`), export converts at the encoder boundary (`pipeline.rs:871–910`). Both are explicit.
- Colour: export passes only `-color_range pc|tv` to FFmpeg (`profiles.rs:1353–1361`) and refuses explicit matrix/primaries/transfer tags (`export_config.rs:244–250`). The RGB→YUV matrix therefore comes from FFmpeg's defaults, while the renderer's own colour math is separate. Whether preview and the encoded file agree numerically is **not established** (see Open Questions).
- Tests that pin parity at the renderer/evaluator level: `canonical_parity_test.rs`, `golden_parity_test.rs`, `w1_parity_harness.rs`, `transition_parity_18.rs`, `transition_param_parity.rs`, `transition_panel_parity.rs`, `manifest_parity_test.rs`, `certification_export_test.rs` (`typography_certification_fixture`, `546–547`), and `e2e_export_test.rs` (`e2e_cpu_renders_to_mp4`, `671–729`, compares decoded MP4 frame to rendered frame with MSE < 10).

### 4.8 Validation / forensic output

- Post-mux validation as in §4.4.
- `EXPORT_DIAG=1` or per-job `diagnostic=true` enables: session log, capability report, snapshot summary, asset validation, per-frame evaluation/render-graph/GPU-node/effect-uniform dumps, typography property trace, final report (`export_diag/context.rs:6–19`; `pipeline_logging.rs` and `preflight_logging.rs` exports listed at their call sites in `job.rs:978–1523`).
- Always-on property trace artifact `{job_id}.properties.json` plus a structured log (`job.rs:1536–1562`); `ner_forensic` report when enabled (`pipeline.rs:1050–1052`, `job.rs:1567–1573`).
- Test-side forensic assets: `rust/export/tests/coverage-report.json`, `transition-coverage-report.json`, `fixtures/certification/typography/{canonical-eval,capability-report,forensic-trace,gallery-golden}.json`.

---

## 5. Defects, stubs and dead code

Severity: **H** high (wrong result / unbounded resource), **M** medium (feature lies or breaks in a common case), **L** low (hygiene/dead code).

| # | Sev | Finding | Evidence |
|---|---|---|---|
| D1 | H | No native encoder exists; the whole `ner_encoder` backend seam is unimplemented and all encoding is FFmpeg CLI | `encoder/src/backend.rs:208–246` (no impl), `encoder/src/lib.rs:24–103`, `muxer/src/lib.rs:625–686` |
| D2 | H | WS/legacy export buffers every RGBA frame in RAM before muxing (O(frames)) | `job.rs:678–679`, `1071–1215`, `1321` |
| D3 | H | Bake silently substitutes a black/transparent `lavfi` placeholder and reports success when the real render fails | `bake_job.rs:95–149` |
| D4 | M | `AccelMode` (hardware/software) is accepted, stored, and never used | `export_config.rs:38–43`, `rate_control.rs:86`, `muxer/src/lib.rs:257` (no reader) |
| D5 | M | Hardware encoder fallback receives software-encoder args (`-crf`, `-preset ultrafast`), expected to fail on NVENC | `profiles.rs:588–597`, `598–608`, `1238–1244`, `1294–1365` |
| D6 | M | Output extension is lossy: Tauri `export_work_output` maps only mp4/mov/webm/mkv/png/jpg; MXF/AVI/FLV/TS/Ogg/MPEG2/EXR/DPX/Targa collapse to `.mp4`; save dialog requires a single file so sequence exports cannot be delivered | `export.rs:11–18`, `native_config.rs:44–77`, `export.rs:1382–1385` |
| D7 | M | The "configured output destination" is parsed but the worker always renders to `%TEMP%/native-export`; config `output.directory/filename` only influences the suggested name | `export.rs:1004–1040` vs `1148–1150` |
| D8 | M | WS path hardcodes `.mp4` output and download URL for every container; picture sequences cannot work there (pattern has no `%`) | `job.rs:103–109`, `124–127`; `muxer/src/lib.rs:453–459` |
| D9 | M | ProRes RAW is mapped to `prores_ks` profile 4, which is ProRes 4444, not RAW | `profiles.rs:532`, `1191–1208` |
| D10 | M | No resolution/fps/geometry validation: any non-zero size/rate is accepted; odd dimensions and codec-specific geometry constraints surface only as FFmpeg errors | `export_config.rs:194–199`, `backend.rs:119–137`, `muxer/tests/export_formats.rs:37–45` |
| D11 | M | RGB→YUV matrix is not specified to FFmpeg; only range is tagged. Explicit colour tags are refused by config validation, so conversion uses FFmpeg defaults | `profiles.rs:1346–1361`, `export_config.rs:244–250` |
| D12 | M | Quality semantics are inconsistent across codec scales: legacy High→18 is emitted as `-q:v 18` for MPEG-2/MPEG-4/VP8 (a 1–31 scale) | `profiles.rs:1216–1229`, `1294–1365`, `rate_control.rs:25–47` |
| D13 | M | Preset names ("youtube", "instagram", …) are advertised with no implementation behind them | `capabilities.rs:228–236` (only references in repo) |
| D14 | M | `ExportPause` capability exists with no pause message or implementation | `protocol/src/capabilities.rs:8`, `25`; `messages.rs:25–37` |
| D15 | L | `Capability::all_supported()` advertises `HwEncoding`/`GpuAcceleration`, but `RuntimeState` never advertises `HwEncoding` and uses `AlphaRender` for GPU | `capabilities.rs:37–44`; `state.rs:42–74` |
| D16 | L | Three job-state owners for one concept (`ExportManager`, `ExportService`, WS `JobManager`); `ExportService` is production-dead | `export_manager.rs:76`, `service.rs:55`, `job.rs:23`, `transport_parity.rs:1192` |
| D17 | L | Two 1,500+ line pipeline implementations must be kept in sync by hand; only a test harness guards it | `pipeline.rs:173`, `job.rs:206`, `transport_parity.rs:1–27` |
| D18 | L | Stale test contract: `transition_export_matrix.rs:11` says the Phase 0b gate is warning-only, but both pipelines now fail closed | `pipeline.rs:279–313`, `job.rs:367–421` |
| D19 | L | `registration.rs` `chrono_now` approximates the date (ignores leap years) | `registration.rs:99–111` |
| D20 | L | `slice_audio_to_window` (public) and `ner_encoder::convert::rgba_to_yuv420` are used only by tests; production uses the streaming mixer and FFmpeg's converter | `pipeline.rs:132–169` (callers at `2208–2233` only), `convert.rs:97` (callers at `193–230` only) |
| D21 | L | `StreamHandle::abort` is an empty method relying on `Drop`; temp-WAV naming in `begin_stream` uses only the PID (collision across concurrent jobs in one process) | `muxer/src/lib.rs:933–936`, `757–765` |
| D22 | L | 16-bit WAV intermediate means PCM/FLAC "24-bit" is not actually delivered at 24 bits (`AudioBitDepth::S24` is only a label) | `muxer/src/lib.rs:1121–1154`, `profiles.rs:1373–1381` |

Stubs confirmed (declared but not production-wired): `VideoEncoderBackend`, `PassStatsBlob`/multipass lifecycle, `EncoderCapability` registry, `AccelMode`, export presets, `ExportPause`, `ExportService` in production.

---

## 6. Test evidence

All counts below are `#[test]`/`#[tokio::test]` attribute counts in source, or recorded suite results. None were re-run for this report.

### 6.1 Recorded suite results

From `analysis-output/forensic-2026-12-21/BENCHMARK_BASELINE.json` (captured 2026-12-21, HEAD `e0e39ab`, FFmpeg 8.1.2, i5-10300H/GTX 1650):

- `ner-runtime --lib`: **58 passed, 0 failed** (includes real FFmpeg end-to-end exports, cancellation/lifecycle) — lines 78.
- small export crates `--lib`: **157 passed** collectively (`ner-preflight 2`, `ner-snapshot 28`, `ner-muxer 27`, `ner-encoder 16`, plus color/curves) — line 76.
- `ner-renderer --lib`: 473 passed (line 67).
- `octavius-tauri-shell --lib`: 1358 tests, 1348 passed, 8 failed, 2 ignored (line 77). Five failures are in preview/media-provider areas, three in worker-clock; the report says the worker-clock ones reproduce deterministically.

### 6.2 Source-level test counts in scope

- **encoder:** 16 (backend 3, capability 3, convert 6, lib 4).
- **muxer:** 27 unit (lib 3, profiles 18, rate_control 4, capabilities 2) + 10 integration (catalogue 2, formats 4, muxer 4).
- **protocol:** 62 (export_config 9, messages 4, perf 24, perf_decoder 4, perf attribution 1, perf_import 2, rendering_profile 3, resource_pressure 14, snapshot 2).
- **snapshot:** 28 (project_state 7, validate 21).
- **preflight:** 2 unit + 69 integration (`preflight_test` 60, `export_capability_parity` 9).
- **runtime:** 58 recorded lib tests (source: pipeline 16, transport parity 12, baseline recovery 6, lifecycle 4, service 2, session 7, server 3, provider_map 5, profile 4, native_config 1, config 3, bake 3, package 2, assets 2, validate 1, diagnostic trace 6).
- **integration test crate** (`rust/export/tests`): ~170 tests across 38 targets, including e2e export (8), end-to-end (11), golden parity (10), manifest parity (10), transition parity/param/panel/matrix/geometry (~19), feature coverage (22), parity modules (24), certification (1), typography e2e (1), minimal export (2), executor errors (6), rendering profile (1), hybrid routing (3), input LUT (2), representation audit (8), phase0 gate guard (7).

### 6.3 Test-quality caveats

- Many integration tests soft-skip when FFmpeg or a GPU adapter is unavailable (e.g. `e2e_export_test.rs:671–676`, `733–756`; `muxer/tests/export_formats.rs:167–170`, `412–415`). A green run on a machine without those is not evidence.
- The muxer format matrix records mux errors as "skipped" (`export_formats.rs:237–240`).
- The `--lib` preflight count (2) looks small because 69 tests live in the integration test target.
- No test exercises a hardware encoder selection path, a picture-sequence export through the Tauri save flow, or the bake placeholder fallback as a failure.

---

## 7. Open questions

1. **Colour**: what matrix does FFmpeg apply RGB→YUV here, and does the encoded file visually match preview? No explicit matrix is passed; no test compares encoded colour to preview colour numerically. Needs a measured round-trip (e.g. known RGB patch → decode → ΔE).
2. **Sequence delivery**: are EXR/DPX/Targa (or any sequence) exports reachable from the desktop UI at all, given `export_work_output` and the single-file save dialog? Is the UI hiding them?
3. **Hardware encoders**: is there a machine in CI without libx264 but with NVENC? If yes, D5 is a real failure; if no, it is untested risk.
4. **Long-form memory**: what is the practical frame/resolution ceiling before the buffered paths (WS container, desktop sequence, bake) exhaust memory? Not measured.
5. **Quality mapping**: is `-q:v 18` for MPEG-2/MPEG-4/VP8 when the user chose "High" intended, or should each codec map through its own scale?
6. **Export vs preview fps**: when the requested export rate differs from the project sequence rate, do animations sample identically? The two paths derive fps differently (`export.rs:1195` vs `preview_pipeline/render.rs:144–161`); no test found.
–7. **ProRes RAW**: is `VideoCodec::ProresRaw` meant to be ProRes 4444, or is the label wrong (D9)?
8. **Legacy WS pipeline**: is it still used anywhere (the crate metadata calls it a dev/CI shim)? If not, D2/D6/D8 are dead-code defects rather than product defects.
9. **`ExportService`**: is the Tauri shell supposed to migrate onto it (single owner), or is it a test-only boundary?
10. **Transition gate policy**: which is current, warning-only (`transition_export_matrix.rs:11`) or fail-closed (`pipeline.rs:279–313`)? The source says fail-closed; the test doc says otherwise.
11. **Bake placeholder**: is the placeholder fallback an accepted M3a strategy or a defect? The code comment calls it temporary (`bake_job.rs:16–21`), the behavior reports success.

---

*End of report. No repository files were modified; this file is the only write.*
