# ACTIVE WORK REGISTER

> Authoritative record of what is running. Maintained by the **coordinator**
> (currently Work Buddy). Agents check this before acting and never edit
> another agent's entry.
>
> Snapshot: 2026-12-19. No new work was launched by this document; entries
> reflect human directives.

## 1. Assignment record template

Every assignment must fill all fields:

```text
ID:                AW-YYYYMMDD-NN
Agent / provider:  (e.g. OpenCode / model, Work Buddy, Gemini Antigravity)
Phase:             EOxx
Role:              coordinator | investigator | implementer | reviewer | verifier
Scope:             exact directories/files the agent may read
Write scope:       exact paths the agent may write (or NONE)
Permissions:       read-only | docs-write | code-write (approved) | commit (human only)
Dependencies:      other assignments or decisions
Acceptance:        measurable criteria
Reporting:         required report path and fields
Status:            ACTIVE | PAUSED | BLOCKED | DONE | ABORTED
Evidence:          paths to reports/logs
```

## 2. Registered assignments

### AW-20261216-01 · EO03-TEPA-A

| Field | Value |
|---|---|
| Agent / provider | **Unspecified in repository evidence** (owner of the active investigation) |
| Phase | EO03 (TEPA-A) |
| Role | Investigator (read-only performance/technology baseline) |
| Scope | `rust/export` profiler harness; read-only measurements |
| Write scope | `docs/architecture-replacement-audit/execution-03/tepa-a/` evidence only |
| Permissions | Read-only source; no source/manifest changes |
| Dependencies | Existing `export_profile` harness; pinned FFmpeg |
| Acceptance | Smoke run valid; 720p baseline runs with stage timings; decision-rule inputs captured |
| Reporting | Evidence under `execution-03/tepa-a/` |
| Status | **DONE (CLOSED 2026-12-18)** — closed on existing evidence; no benchmark re-run |
| Evidence | `tepa-a/EO03_TEPA_A_BASELINE_REPORT.md`, `tepa-a/EO03_TEPA_A_CLOSEOUT_ADDENDUM.md`, `tepa-a/{smoke-640x360,baseline-720p,variance-720p,part-c-720p}/run.log`, `tepa-a/baseline/*` |

The planned commands in `commands.txt` were the authorised measurement plan
(60-frame 640×360 smoke, then 120-frame 720p baseline runs). Part B telemetry
edits were made to three source files under the recorded read-only permission
and later committed as `22620416a`; that permission discrepancy is recorded in
the closeout addendum. The owner remains unnamed in repository records.

### AW-20261218-01 · EO03-CRAFT (resumed)

| Field | Value |
|---|---|
| Agent / provider | Work Buddy (coordinator-delegated, 2026-12-18) |
| Phase | EO03 (CRAFT) |
| Role | Implementer (manifest-only feature narrowing) |
| Scope | `rust/engine/crates/octavius-audio-lab-core/Cargo.toml`, `apps/desktop/src-tauri/Cargo.toml` (craft-audio features only) |
| Write scope | those two manifests plus lockfile resolution changes |
| Permissions | Manifest edit approved by human directive 2026-12-18; no source `cfg` change, no attribution edit, no commits |
| Dependencies | EO03-TEPA-A closed 2026-12-18 (gate satisfied) |
| Acceptance | Feature graph drops `symphonia 0.6.1` and unused encoders; `octavius-audio-lab-core` checks and its 15 unit tests pass; shell check passes |
| Reporting | This register + EO03 phase doc |
| Status | **DONE (2026-12-18)** — manifest narrowing applied and verified |
| Evidence | `execution-03/EO03_CRAFT_NARROWING_REPORT.md`; `cargo check -p octavius-audio-lab-core --all-targets` exit 0; `cargo test -p octavius-audio-lab-core --lib` 15/15; shell `cargo check` exit 0 |

### AW-20261218-02 · EO08 canonical frame contract

| Field | Value |
|---|---|
| Agent / provider | Work Buddy (coordinator-delegated, 2026-12-18) |
| Phase | EO08 |
| Role | Implementer (interface contract + boundary bridges) |
| Scope | `rust/export/crates/color` (contract + source metadata), `decoder`, `renderer`, `encoder` (bridges), `gpu` (explicit canonical↔GPU boundary and parity tests; increment 4 read-only effect/transition probes), `docs/engineering-control/phases/EO08.md` |
| Write scope | `color/src/frame.rs`, `frame_tests.rs`, `source.rs`, `source_tests.rs`, `lib.rs`, `Cargo.toml`; `decoder/src/frame.rs`, `lib.rs`, `ffmpeg.rs`, `types.rs`, `video_provider.rs`, `gstreamer_provider.rs`, `image_provider.rs`, `prefetch.rs`, `streaming/{types,provider,process,tests}.rs`, `Cargo.toml`, `tests/color_metadata_test.rs`; `renderer/src/frame.rs`, `renderer/src/lib.rs`, `renderer/src/tests/mod.rs`, `renderer/src/tests/eo08_4_parity_tests.rs`; `encoder/src/lib.rs`, `encoder/Cargo.toml`; `gpu/Cargo.toml`, `gpu/src/lib.rs`, `gpu/src/canonical.rs`, `gpu/src/canonical_tests.rs`, `gpu/src/parity_probe.rs`; `docs/engineering-control/phases/EO08.md`; control-doc status rows |
| Permissions | Code-write approved by human directive 2026-12-18; no commits, no staging, no resets; renderer/encoder pipeline internals unchanged; `VideoFrame` and canonical frame contract unchanged in 2b |
| Dependencies | None blocking; EO07/EO10 accepted and untouched; EO12 downstream (not started) |
| Acceptance | Contract invariants enforced; conversions deterministic and unit-tested; compatibility path byte-exact; bridges compile and pass focused tests; source colour metadata captured and propagated with measured conversion evidence; explicit CPU↔GPU conversion boundary with real-GPU parity measured on GTX 1650; increment 4 parity/precision gates for representative effects/transitions with no kernel migration; EO08 scope/acceptance recorded |
| Reporting | `docs/engineering-control/phases/EO08.md` §3.1, §3.2, §3.3, §4–§6 |
| Status | **ACTIVE (2026-12-18)** — increments 1, 2a, 2b, 3a, 3b, 4, 5a done; 5b, 6, 7 outstanding (increment 4 authorized as parity-gates-only; do not start another increment in the same task) |
| Evidence | `cargo test -p ner-color` 64/64; `ner-decoder --lib` 130 passed / 2 ignored; `ner-decoder --test color_metadata_test` 5/5 with `OCTAVIUS_GSTREAMER_TEST=1` (4/4 + opt-in skip without); `pipeline_test` 5/5; `cargo test -p ner-encoder` 15/15; `ner-renderer --lib frame::` 3/3; `ner-gpu --lib canonical_tests` 12/12 (5 real-GPU tests, GTX 1650/Vulkan, no SKIP); full `ner-gpu` 30/30 + 53/53; `ner-renderer --lib eo08_4_parity_tests` 2/2 (3 effects + 2 transitions, real GPU, 0–1 LSB); full `ner-renderer --lib` 454/454; `cargo check -p ner-gpu -p ner-renderer -p ner-runtime` exit 0 |

### AW-20261219-01 · Rendering Wave 2A (production FP16 integration)

| Field | Value |
|---|---|
| Agent / provider | Work Buddy (human-directed rendering workstream) |
| Phase | Rendering Wave 2A (outside EO numbering) |
| Role | Implementer |
| Scope | `rust/export/crates/{protocol,render-graph,gpu,renderer,decoder,runtime}`, `rust/export/tests`, `rust/engine/crates/octavius-playback`, `apps/desktop/src-tauri/src/commands/export.rs` |
| Write scope | `protocol/src/rendering_profile.rs`, `protocol/src/{lib,messages,export_config}.rs`; `render-graph/src/types.rs`; `gpu/src/executor/{core,fp16}.rs`, `gpu/tests/executor_test/solids_and_effects.rs`; `renderer/src/{types,frame,pipeline,lib,timeline/core}.rs`, `renderer/src/tests/{mod,rendering_profile_tests}.rs`; `decoder/src/{video_provider,streaming/{types,provider,tests}}.rs`, `decoder/tests/color_metadata_test.rs`; `runtime/src/{error,service,pipeline,job,baseline_recovery_tests}.rs`, `runtime/examples/export_profile.rs`; `rust/export/tests/tests/rendering_profile_e2e_test.rs`; `octavius-playback/src/scene/{context,rendering,tests}.rs`; `apps/desktop/src-tauri/src/commands/export.rs`; `rust/engine/Cargo.lock` |
| Permissions | Code-write approved by human directive; no staging, commits, resets or cleans |
| Dependencies | Wave 1 RGBA8 infrastructure (complete); EO08 canonical frame contract (increments 1/2a/2b/3a/3b/4/5a) |
| Acceptance | One authoritative typed profile (`Rgba8Fast` default / `Rgba16FloatQuality`) propagated through settings → runtime → render session → frame evaluation → render graph → GPU execution → `RenderedFrame`; decoder streaming canonical path for high-bit-depth sources; production GPU integration for the existing qualified subset; explicit RGBA8 preview boundary; unsupported components fail explicitly; no silent RGBA8 fallback |
| Reporting | Wave 2A report ending `WAVE 2A COMPLETE`; evidence in `CURRENT_PROJECT_STATE.md` §4 |
| Status | **DONE — ACCEPTED BY HUMAN 2026-12-19** |
| Evidence | `ner-protocol` 3 new profile tests + 61 lib; `ner-renderer --lib` 462 pass; `ner-gpu --test executor_test` 58 pass / 1 load flake (passes alone); `ner-decoder --test color_metadata_test` 2 pass (with bundled GStreamer DLLs on `PATH`); `integration-tests --test rendering_profile_e2e_test` 1 pass on GTX 1650 (10-bit luma step retained: 0.120666504 vs 0.121398926); `ner-runtime --lib` 58 pass |

Wave 2A limitations preserved (not regressions): at the time of 2A acceptance
FP16 effects, grading, text, transitions, masks and other unsupported
operations were out of scope, and GStreamer/image providers were unqualified.
Wave 2B resolved those items (see AW-20261219-02). Still open: high-bit-depth
streaming uses one-shot FFmpeg decoding per request, not a continuous 16-bit
stream; preview cache and complete FP16 export integration remain outstanding;
the shell has no profile selector; the pre-existing text-glyph golden failure
and missing `pixel_aspect` fixture are unresolved.

### AW-20261219-02 · Rendering Wave 2B (full FP16 rendering subsystem support)

| Field | Value |
|---|---|
| Agent / provider | Work Buddy (human-directed rendering workstream) |
| Phase | Rendering Wave 2B (outside EO numbering) |
| Role | Implementer |
| Scope | `rust/export/crates/{evaluation,gpu,renderer,decoder,runtime,protocol,render-graph}`, `rust/export/tests` |
| Write scope | Assigned per increment by the coordinator; no commits, staging, resets or cleans |
| Permissions | Code-write approved by human directive 2026-12-19; RGBA8 stays the default fast profile; unsupported operations must fail explicitly in FP16 quality mode, never silently downgrade |
| Dependencies | Wave 2A accepted 2026-12-19 |
| Acceptance | Effects and colour grading; typography and text compositing; transitions and blend modes; masks and compositing; temporal operations and interpolation; media-provider compatibility including GStreamer where technically feasible; correct precision, colour and alpha handling across intermediate resources |
| Reporting | Wave 2B implementation report per increment |
| Status | **IMPLEMENTATION COMPLETE — substantial completion accepted by human 2026-12-19; formal acceptance pending integration/qualification gaps** |
| Evidence | `ner-renderer --lib` 467 pass (FP16 effects/grading/text/masks/transitions/temporal + explicit rejection); `ner-gpu --test executor_test` 68 tests, all FP16 tests pass (2 pre-existing load-sensitive `media_streaming::cold_start_*` timing flakes fail only under full parallel load, pass 2/2 in isolation); `ner-decoder --test color_metadata_test` 9/9 with `OCTAVIUS_GSTREAMER_TEST=1` (8-bit still/GStreamer qualify, 16-bit still and 10-bit GStreamer reject); `ner-protocol --lib` 61 pass; `ner-runtime --lib` 58 pass; FP16 E2E 1 pass; render-graph builder/validation 12/3/34 pass with known text-glyph golden drift. See `CURRENT_PROJECT_STATE.md` §4 |

### AW-20261219-03 · Rendering Wave 2C (end-to-end delivery and qualification)

| Field | Value |
|---|---|
| Agent / provider | Work Buddy (human-directed rendering workstream) |
| Phase | Rendering Wave 2C (outside EO numbering) |
| Role | Implementer |
| Scope | Historical Wave 2C-1..4 implementation in `rust/export/crates/{protocol,render-graph,gpu,renderer,decoder,runtime}`, `rust/export/tests`, `rust/engine/crates/octavius-playback`, `apps/desktop/src-tauri`, and `apps/editor-ui`; KI-28 and GTX 1650 end-to-end qualification remain open programme work |
| Write scope | **Reassigned for future work:** no further write claim under AW-20261219-03. In particular, the six `apps/desktop/src-tauri/src/monitor_presentation/` files are assigned exclusively to AW-20261220-01. Preserve all existing work; no commits, staging, resets or cleans. Any new KI-28/E2E implementation needs a new disjoint assignment before editing. |
| Permissions | Code-write approved by human directive 2026-12-19; RGBA8 stays the default fast profile; unsupported operations must fail explicitly in quality mode, never silently downgrade; do not reopen Wave 2A/2B for broad investigation |
| Dependencies | Wave 2B implementation complete with substantial completion accepted 2026-12-19; carry unresolved items forward |
| Acceptance | (1) FP16 frames through real playback/presentation with explicit RGBA8 conversion only at boundaries; (2) precision-aware preview cache formats/metadata/compatibility/invalidation, never serving RGBA8 artifacts as FP16; (3) FP16 through production export with documented preservation/conversion points; (4) application-visible rendering profile propagated through export and preview config; (5) KI-28 high-bit-depth streaming one-shot decode replaced or qualified; (6) end-to-end qualification of playback, seeking, cache reuse, export, colour/alpha, memory/performance on GTX 1650 |
| Reporting | Wave 2C implementation/qualification report ending `WAVE 2C COMPLETE` or `WAVE 2C INCOMPLETE`; evidence in `CURRENT_PROJECT_STATE.md` §4 |
| Status | **SUPERSEDED FOR FUTURE WRITES (2026-12-20, human-directed ownership decision)**; 2C-1, 2C-2, 2C-3 and 2C-4 remain implemented; KI-28/E2E qualification pending and unassigned |
| Evidence | 2C-1: `GpuCanonicalFrame::for_working`, native FP16→display blit, shell RGBA8 boundary conversion, `cargo check -p ner-gpu -p ner-renderer --all-targets` clean, `ner-gpu --lib` 36/36, `ner-renderer --lib` 467/467, `octavius-playback` targeted checks pass (full `--lib` still aborts under host memory pressure). 2C-2: precision-aware `FrameCache` key/entry metadata (`RenderingProfile` + `CachePixelFormat`), profile-change invalidation, incompatible-insert refusal, shell profile-keyed cache probes; `octavius-playback --lib frame_cache` 23/23 pass. 2C-3: `ExportConfiguration`/`BakeSettings` carry the rendering profile, shell export queue propagates it, bake path uses `with_backend_profile`, encoder conversion boundary asserted; `ner-protocol --lib export_config` 9/9, `ner-encoder --lib canonical_frame_tests` 4/4, `ner-runtime --all-targets` check clean. 2C-4: typed profile in shell `PreviewConfig` and `octavius_preview_config` (invalid spellings rejected), persisted in app preferences and selectable in Playback preferences plus the export workspace; applied to live/paused/historical/baked contexts and the precision-aware cache; canonical export config TS mirror updated; targeted editor tests 25/25 + 21/21 + 30/30 pass and the broader related UI suite 133/133 pass, `git diff --check` clean; shell crate check still blocked by `whisper-rs-sys` missing `libclang`, and `npm run typecheck` has one pre-existing unrelated `agent-harness.test.ts` cast error. |

The human explicitly distinguished FP16 working precision from high-bit-depth
source preservation: 8-bit GStreamer streams and stills participating in FP16
rendering does not recover original source precision.

### AW-20261220-01 · Release 0.3 O3 presentation correction

| Field | Value |
|---|---|
| Agent / provider | O3, assigned by the human-directed Release 0.3 integration coordinator |
| Phase | Release 0.3 contract-defect remediation; **not** Release 1 runtime migration |
| Role | Implementer, pending gate |
| Scope | `apps/desktop/src-tauri/src/monitor_presentation/{deadline,identity,mod,sidecar,state,tests}.rs` (O3 domain and state); `apps/desktop/src-tauri/src/commands/preview_stream.rs` (attach/detach and acknowledgement boundary); `apps/desktop/src-tauri/src/state/core.rs` (generation, revision, cancellation and accepted-state fences); `apps/desktop/src-tauri/src/state/transport.rs` (atomic profile-change fence); `apps/desktop/src-tauri/src/tests/monitor_presentation_integration_tests.rs` (wired AppState regressions); `apps/editor-ui/src/features/editor/player/webgpu-preview-canvas.tsx` (reject stale asynchronous ack verdicts); `apps/editor-ui/tests/webgpu-preview-contract.test.ts` (canvas ack contract regression) |
| Write scope | These twelve files only. AW-20261219-03 has no future write claim on any of them. `frame_stream.rs` and the ORPV wire remain read-only dependencies; cross-directory changes beyond the listed files require a separate assignment. No commits, staging, resets or cleans; preserve the working tree. |
| Dependencies | R0.1 frozen contract at SHA-256 `3FDD171C509830F6F42A76783C39FB2710525BC10C58B6D720128C3F6E5BCFD5`; O1 frame identity and O2 `RenderedFrame` boundaries; Release 0.3 gate conditions and disjoint ownership record |
| Acceptance | Old-generation acknowledgements rejected after reset, seek, reattach and profile change; current-generation acknowledgements remain valid; focused lifecycle and cross-contract checks pass |
| Reporting | O3 evidence and blocker state in `RENDERING_PROGRAMME_STATUS.md` |
| Status | **ACTIVE, Release 0.3 remediation only** (human-directed shared-interface expansion 2026-12-20); Release 1 remains blocked. O3 domain fence implemented and focused-test verified 2026-12-20 (see `RENDERING_PROGRAMME_STATUS.md` resumed-session section); live-editor end-to-end verification remains outstanding |
| Evidence | Human-directed ownership decision and shared-interface expansion 2026-12-20; production call-site trace recorded in `RENDERING_PROGRAMME_STATUS.md` |

### AW-20261220-02 · Release 0.3 integration coordination

| Field | Value |
|---|---|
| Agent / provider | Current Codex session, human-directed integration coordinator (IC) |
| Phase | Release 0.3 only |
| Role | Coordinator and contract verifier; no O1/O2/O3 contract ownership |
| Scope | Arbitrate disjoint Release 0.3 assignments, record the R0.1 hash and blocker evidence, run the cross-contract gate; no Release 1 launch |
| Write scope | `docs/engineering-control/ACTIVE_WORK_REGISTER.md` and `docs/engineering-control/RENDERING_PROGRAMME_STATUS.md` for Release 0.3 coordination only; no source changes under this assignment |
| Dependencies | Frozen R0.1 contract; O1/O2/O3 producer and consumer evidence |
| Acceptance | Ownership records agree, blockers have exact evidence, Release 1 remains blocked until Release 0.3 exit criteria pass |
| Status | **ACTIVE (2026-12-20, human-directed)** |
| Evidence | Human ownership instruction and the paired register/status handoff entries |

### AW-20261223-01 · OAMR Phase 3C.1B-4.2 adaptive warmer, lifecycle and decoder sessions

| Field | Value |
|---|---|
| Agent / provider | SubQ Savant 1.4 (OpenCode) |
| Phase | OAMR Phase 3C.1B, 3E.1-3E.2, 4.1, 4.2, Phase 5 and Phase 6; not Release 1 |
| Role | Implementer |
| Scope | Phase 3C.1B: the five previously authorised playback/preview paths. Phase 3E.1: the five production preview workers and the existing `WorkerSupervisor` integration. Phase 3E.2: explicit shutdown and joining of the existing owned pools (`StillExecutor`, `RenderScheduler`, `PreviewRenderService`) and integration into the same application shutdown sequence. Phase 4.1: persistent decoder sessions, adaptive decoder concurrency, seek/recovery, cancellation, subprocess lifecycle and resource-accounting integration, on the non-overlapping paths below only. Phase 4.2: Windows kill-on-job-close containment for streaming FFmpeg children via a decoder-side registration hook (reusing the existing shell job mechanism; no new Windows dependency in the decoder crate), aggregate live-window admission across simultaneous providers reconciled with the existing `resource_pressure` authority, codec-aware GStreamer concurrency from existing probe/pipeline information, and integrated lifecycle regression coverage, on the paths below only. Phase 5: GPU execution — command-submission batching inside the existing executor, texture-pool admission consolidation, uniform-buffer ring reuse at existing callsites, and GPU regression tests, extending the existing wgpu subsystem with no second renderer, GPU manager, resource manager or render-graph authority. Read-only inspection of existing generation, snapshot, provider and lifecycle APIs where needed. No other writes. |
| Write scope | `rust/engine/crates/octavius-playback/src/scene/warming.rs`; `rust/engine/crates/octavius-playback/src/scene/context.rs`; `apps/desktop/src-tauri/src/preview_pipeline/render.rs`; `apps/desktop/src-tauri/src/preview_loop/render.rs`; `apps/desktop/src-tauri/src/preview_loop/warmer_and_rebuilder.rs`; `apps/desktop/src-tauri/src/preview_loop.rs`; `apps/desktop/src-tauri/src/preview_loop/delivery.rs`; `apps/desktop/src-tauri/src/playback_clock.rs`; `apps/desktop/src-tauri/src/app.rs`; `apps/desktop/src-tauri/src/process_lifecycle.rs`; `apps/desktop/src-tauri/src/state/still_acquisition.rs`; `apps/desktop/src-tauri/src/state/render_scheduler.rs`; `apps/desktop/src-tauri/src/preview_render/service.rs`; `apps/desktop/src-tauri/src/preview_render/status.rs`; Phase 4.1 adds `rust/export/crates/decoder/src/streaming/windows.rs`; `rust/export/crates/decoder/src/streaming/tail.rs`; `rust/export/crates/decoder/src/streaming/lag.rs`; `rust/export/crates/decoder/src/decoder_policy.rs`; `rust/export/crates/decoder/src/ffmpeg/capabilities.rs`; `rust/export/crates/decoder/src/ffmpeg/diagnostics.rs`; `apps/desktop/src-tauri/src/media_providers/cache.rs`; `rust/export/crates/protocol/src/resource_pressure.rs`; `rust/engine/crates/octavius-playback/src/scene/warming.rs`; Phase 4.2 adds `rust/export/crates/decoder/src/streaming/process.rs`; `rust/export/crates/decoder/src/streaming/types.rs`; `rust/export/crates/decoder/src/streaming/tests.rs`; `rust/export/crates/decoder/src/gstreamer_provider.rs`; `apps/desktop/src-tauri/src/app.rs` (already listed, registration call only); Phase 5 adds `rust/export/crates/gpu/src/executor/{core,passes,fp16,types,transform,transitions}.rs`; `rust/export/crates/gpu/src/executor/effects/mod.rs`; Phase 5.1 adds `rust/export/crates/gpu/src/executor/composite.rs` (uniform sites only); Phase 6 adds `rust/export/crates/muxer/src/lib.rs`; `rust/export/crates/encoder/src/lib.rs`; `rust/export/crates/runtime/src/{pipeline,validate,bake_job,job}.rs` (job = WS transport path, same streaming conversion); Phase 6.1 adds `rust/export/crates/audio/src/lib.rs` (bounded ffmpeg-pipe audio fallback; whole-file fallback removed); Phase 7 adds `apps/desktop/src-tauri/src/resource_governor.rs`; `rust/export/crates/decoder/src/video_provider.rs` (EO08-listed; decode-thread default policy only); `rust/export/crates/protocol/src/resource_pressure.rs` (already listed; machine class + scaled ceilings + profile); `rust/export/crates/gpu/src/executor/tests.rs`; `rust/export/crates/gpu/src/executor/matte_tests.rs` (tests only if needed) |
| Permissions | Code-write approved by Release 0.3 coordinator directives 2026-12-23. Phase 3E.1 accepted; Phase 3E.2 is approved; `preview_render/status.rs` is authorised only for status-flusher JoinHandle exposure and bounded join; Phase 3E.3 is not. Phase 4.1 is approved only for the listed non-overlapping paths. EO08-owned decoder paths `decoder/src/ffmpeg.rs`, `decoder/src/streaming/{types,provider,process}.rs`, `decoder/src/gstreamer_provider.rs`, `decoder/src/video_provider.rs` and `decoder/src/prefetch.rs` are approved for Phase 4.1 by explicit human/coordinator directive on 2026-12-23, limited to persistent-session, concurrency, seek/cancellation, process-lifecycle and resource-integration work; canonical frame contracts in `decoder/src/frame.rs`, `types.rs` (`FrameProvider` trait surface) and `color` remain protected and unchanged. No AW-20261220-01-owned files; no EO08 frame contracts; no FrameProvider contract change; no Store or history authority changes; no new scheduler, worker manager, resource manager or generation authority. No staging, commits, pushes, resets, cleans, stashes or branch switching. Preserve every existing working-tree change. Phase 4.2 is approved by explicit directive on 2026-12-23 for decoder process containment, aggregate admission and codec-aware GStreamer concurrency on the paths above only; the Phase 4.1 EO08 limitation (session/concurrency/lifecycle work on the named decoder session files) applies unchanged, and canonical contracts in `decoder/src/frame.rs`, `types.rs` (`FrameProvider` trait surface) and `color` remain protected and unchanged. Phase 5 is approved by explicit directive on 2026-12-23 for GPU execution work on the paths above only; Wave 2A (AW-20261219-01) is DONE, Wave 2B (AW-20261219-02) implementation-complete, and AW-20261219-03 holds no future write claim, so the named executor files have no other active owner. EO08 GPU paths `gpu/src/{lib,canonical,canonical_tests,parity_probe}.rs`, all `gpu/src/shaders/**`, `decoder/src/frame.rs`, `types.rs` (`FrameProvider` surface) and `color` remain protected and unchanged; AW-20261220-01's twelve presentation files remain untouched. Phase 6 is approved by explicit directive on 2026-12-23 for bounded/deterministic export on the paths above only, including `encoder/src/lib.rs` (EO08-listed) limited to exact-length frame admission; canonical frame contracts remain protected and unchanged. |
| Dependencies | 3C.1A accepted with limitations; 3D accepted with limitations; 3E.0 accepted; 3E.1 accepted with limitations; 3E.2 accepted with limitations; existing uncommitted changes in the authorised files preserved; AW-20261220-02 registration (this entry); Phase 4.1 core-session paths named in Permissions are approved by the 2026-12-23 directive; canonical contract files named there remain protected. AW-20261220-01 presentation ownership and EO08 contracts remain unchanged. |
| Acceptance | **3C.1B:** warm requests carry both `SnapshotCache.revision` and `AppState.preview_generation`; production producers pass both; seeks and snapshot publication invalidate obsolete queued requests; both identities are validated before provider lookup and preparation; obsolete in-flight work cannot publish into a newer generation or is documented as non-cancellable with stale output rejected; `current_pressure_tier` controls optional warming; normal frame evaluation and decoder contracts remain unchanged when warming is unavailable; bounded diagnostics. **3E.1:** all five production preview workers (playback clock, render worker, snapshot rebuilder, decode warmer, delivery worker) are registered with the existing `WorkerSupervisor`; all receive and observe its cancellation mechanism; workers blocked on `PreviewWaker` or ring condition variables can be woken during shutdown; no worker can register after admission closes; shutdown joins workers within a bounded timeout; surviving workers are reported with their labels; existing thread names and single-worker semantics are preserved; existing generation fencing and preview correctness remain unchanged. **3E.2:** `StillExecutor`, `RenderScheduler` and `PreviewRenderService` expose explicit bounded shutdown/join paths; their workers, including `PreviewRenderService`'s status flusher, are joined from the one application shutdown sequence; survivors are reported; no unjoined worker can access destroyed resources; their internal scheduling semantics are otherwise unchanged. **4.1:** no unnecessary decoder-process respawning during normal forward playback; bounded decoder concurrency under memory/CPU pressure; reliable seek and cancellation; correct frame ordering/timestamps; no orphan decoder processes; no silent software/hardware fallback claims; no high-bit-depth regression; measured results where runtime qualification is feasible. **4.2:** streaming FFmpeg children assigned to the existing kill-on-job-close job where the host registers the hook; graceful kill/reap/thread-join preserved on every path; aggregate live-window ceiling enforced at actual spawn/build admission across simultaneous providers and shrinking under Elevated/Critical pressure; GStreamer window cap informed by the existing probe codec; no new scheduler or resource manager; no canonical-contract or `FrameProvider` change; runtime qualification only where measured. **5:** one submission per batched execute (flushed before CPU readback) with pass ordering and results unchanged; texture-pool admission shared by both refill paths under the existing pressure accounting; uniform data written into a bounded aligned ring (oversize falls back to a dedicated buffer) with no in-flight overwrite; no silent quality, format or fallback change; GPU tests and pixel-parity suites green; runtime counts reported only when measured. **6:** export memory bounded independent of duration on container AND picture-sequence paths (no whole-timeline frame Vec; audio already windowed to a temp file); exact-length frame admission at encoder/muxer boundaries (no prefix-truncation geometry hazard); sequence completion validated by exact file count with cleanup on failure; failed exports never replace a previous valid destination; 1440-wide geometry pinned by a real export test; four-hour runtime qualification only where safely measurable. |
| Reporting | 3C.1B, 3E.1 and 3E.2 implementation reports: files/symbols, generation sources, call graph, pressure admission, in-flight handling, instrumentation, fairness, worker registration and shutdown evidence, tests and exit codes, performance blockers, ownership and Git safety |
| Status | **ACTIVE (2026-12-23)** — Phase 3C.1B accepted with limitations; Phase 3E.1 accepted with limitations; Phase 3E.2 accepted with limitations; Phase 4.1 accepted with limitations; Phase 4.2 accepted with limitations; Phase 5 accepted with limitations; Phase 6 registered by explicit directive on 2026-12-23; EO08 core session paths approved 2026-12-23 by human/coordinator directive |
| Evidence | Release 0.3 coordination directives 2026-12-23; Phase 3E.0 investigation accepted; Phase 3E.1 verification accepted; Phase 3E.2 closure accepted; this entry and the matching `RENDERING_PROGRAMME_STATUS.md` section. Phase 4.1 implementation completed and accepted with limitations (consolidated report, 2026-12-23); Phase 4.2 implementation completed and accepted with limitations (consolidated report, 2026-12-23); Phase 5 registered by explicit directive on 2026-12-23. |

### AW-20261217-03 · Engineering Productivity / Build Performance

| Field | Value |
|---|---|
| Agent / provider | Unspecified (another workstream) |
| Phase | Cross-cutting track |
| Role | Investigator |
| Scope | Rust / Next.js / Tauri build and test timing |
| Write scope | `docs/build-performance-audit/` |
| Permissions | Read-only source |
| Dependencies | Must not run competing heavy builds while EO03-TEPA-A measures |
| Acceptance | Defined in `BUILD_PERFORMANCE_AUDIT_SCOPE.md`; measurements not yet complete |
| Reporting | `BUILD_PERFORMANCE_AUDIT_SCOPE.md`; measurement logs |
| Status | **IN PROGRESS / UNKNOWN** |
| Evidence | Scope file exists; `measurements/frontend-typecheck-warm.log` is empty |

### AW-20261216-04 · Coordinator (control system)

| Field | Value |
|---|---|
| Agent / provider | Work Buddy (per user brief) |
| Phase | Programme-wide |
| Role | Coordinator |
| Scope | Roadmap, dependency map, decision register, active work, state, except Release 0.3 coordination reassigned to AW-20261220-02 |
| Write scope | `docs/engineering-control/` except Release 0.3 updates to `ACTIVE_WORK_REGISTER.md` and `RENDERING_PROGRAMME_STATUS.md`, which belong to AW-20261220-02 |
| Permissions | Documentation only; no source, no commits |
| Dependencies | Human review of the proposed control system |
| Acceptance | Control package approved and kept current |
| Reporting | This package |
| Status | **ACTIVE (proposal under review)** |
| Evidence | `docs/engineering-control/` |

## 3. Delivered, not active

| Work | Evidence | State |
|---|---|---|
| EO01 simplification | `EXECUTION_01_COMPLETION_REPORT.md`, `EXECUTION_01_CLOSURE_ADDENDUM.md` | Accepted/closed |
| EO02 Craft audit | `EXECUTION_02_CRAFT_ECOSYSTEM_AUDIT.md` | Delivered (untracked) |
| EO03B technology/performance audit | `EXECUTION_03B_TECHNOLOGY_EXPLORATION_PERFORMANCE_AUDIT.md` | Delivered (untracked) |
| Professional quality audit (12 domains) | `docs/quality-audit/` (6 files) | Delivered (untracked) |
| EO16 · KI-19 combine stale-head fix | `docs/engineering-control/phases/EO16.md`; `apps/editor-ui/tests/ki19-combine-stale-head.test.ts`; `apps/desktop/src-tauri/src/tests/vcs_command_path_tests.rs` | Accepted 2026-12-17 (code + tests); live WebView2 E2E not run (KI-02) |
| Rendering Wave 1 · RGBA8 infrastructure | `CURRENT_PROJECT_STATE.md` §3.1 | Complete |
| Rendering Wave 2A · production FP16 integration | `CURRENT_PROJECT_STATE.md` §3.1, §4; AW-20261219-01 | Accepted 2026-12-19 (limitations preserved) |
| Rendering Wave 2B · full FP16 subsystem support | `CURRENT_PROJECT_STATE.md` §3.1, §4; AW-20261219-02 | Implementation complete 2026-12-19; substantial completion accepted, formal acceptance pending |

## 4. Rules

1. One writer per worktree. Parallel implementation requires separate
   worktrees and separate target directories.
2. No agent starts a build while another assignment owns the performance
   measurement window.
3. Active evidence directories are read-only to everyone except their owner.
4. A status change is written by the coordinator, not by the agent it
   describes, unless the coordinator delegates that duty.
5. Every "DONE" entry needs its report path; "done" without evidence is not
   done.
