# Final Implementation-Readiness Evidence Check

- **Date:** 2026-12-19
- **Mode:** read-only. No source modified, no dependency changed, no Git operation performed.
- **Scope:** the four open evidence gaps only. The completed rendering-engine rewrite
  investigation is not reopened.

## 1. Repository identity and working-tree state

| Item | Value | Evidence |
|---|---|---|
| Repository | `D:\Octavius_Studio_Native` | working directory |
| Branch | `production-readiness` | `git branch --show-current` |
| HEAD | `55862c6bb97c53a12a995bbd117d3742565d9480` | `git rev-parse HEAD` |
| Working tree | clean except untracked build artifacts / audit media / `packaging/output.msi` | `git status --porcelain=v1` |
| Checkpoint relation | `5bb509712` is an ancestor; 41 commits between | `git merge-base --is-ancestor` |

No uncommitted source modifications exist. All earlier working-tree work (EO08 5b
checkpoint, diagnostic instrumentation) is contained in HEAD.

## 2. Native preview findings

Sources: `rust/engine/crates/octavius-app/src/preview_default.rs:71-106,115-198`,
`apps/desktop/src-tauri/src/preview_surface/mod.rs:23,30`.

1. **Actual production configuration** [CONFIRMED]: `PREVIEW_DEFAULT = PreviewDefault::NativeOnly`
   (`preview_default.rs:86`) and `default_preview_enabled()` returns `true` for
   `NativeOnly | NativeAuthoritative` (`:101-106`). The native renderer is therefore the
   desktop default.
2. **Opt-in or default?** Two separate layers:
   - the native **renderer**: default ON (there is no alternative - Remotion was removed in
     Phase 5, `preview_default.rs:12-17`);
   - the native child-HWND **surface**: opt-in via `OCTAVIUS_NATIVE_PREVIEW_SURFACE`
     (`SURFACE_ENV`, `preview_surface/mod.rs:23`, `opted_in()` `:30`).
3. **What `PROOF_RECORDED` controls** [CONFIRMED]: nothing at runtime. It records whether
   the GATE 2 parity proof run is recorded as passing (`preview_default.rs:88-94`); the
   runtime default is ON regardless. It is guarded by tests so it cannot be flipped without
   evidence (`:115-144`).
4. **Intended release configuration** [CONFIRMED]: native renderer ON, proof still owed
   (`NativeOnly`, `PROOF_RECORDED=false`); reaching `NativeAuthoritative` requires the
   recorded GATE 2 proof (`:60-69`).
5. **Risk of changing the child-surface default** [CONFIRMED at source]: yes. At the EO08 5b
   checkpoint the React monitor gates its fallback canvas on `active`
   (`native-preview-surface.tsx`: `useNativeSurfaceActive()`, `{!nativeActive && <WebGPUPreviewCanvas ...>}`)
   while `status.active` can be true before any native frame has presented. The 07:05 runtime
   session confirmed the resulting black preview (native HWND hidden, canvas unmounted).
   Making the child surface default-on without the presenting-state contract would
   reintroduce that defect.
   Historical decision: native preview was explicitly opt-in; the renderer default changed
   only because the browser fallback was removed.

## 3. VCS findings

Sources: `apps/desktop/src-tauri/src/state/core.rs:36-46,560-564`;
`rust/engine/crates/octavius-vcs/src/` (approx. 120 source files).

1. **Intentional or unfinished?** [CONFIRMED] It is a deliberate development-mode
   kill-switch, documented in source: "Development-mode default: ... disabled ... Set to
   `true` to restore normal VCS behavior" (`core.rs:36-46`). It is not a broken feature.
2. **Implemented capabilities** [CONFIRMED by crate inventory]: content-addressed project
   snapshots, DAG topology and index, branch lines, semantic timeline diffing, three-way
   merge with per-subsystem adapters (clip, track, sequence, effect, mask, text, markers,
   keyframes, colour grading, fonts, media, transitions, captions, audio, library), schema
   and project adapters, transactions with staging/publication/recovery, reflog, milestones,
   GC/integrity/lease maintenance, migration v1->v2, CLI and scale benchmark binaries, plus
   dedicated fault-injection test modules (`operations/m3_*`, `m4_*`, `m5_batch_a_fault_tests.rs`).
3. **Accessible in the production application** [CONFIRMED]: none -
   `ensure_vcs_engine` returns `Err("Octavius built-in VCS is disabled in this build.")`
   when `VCS_ENABLED` is false (`core.rs:560-564`), and the UI bridge mirrors the switch as
   silent no-ops.
4. **What prevents activation**: the compile-time constant only. The engine is present and
   compiled; no missing dependency was found in this inspection.
5. **Minimum remaining work** [INFERRED]: (a) a product decision on shipping VCS;
   (b) flip the switch under a release configuration; (c) enable the VCS UI surface;
   (d) run the end-to-end save/restore/branch/merge workflow for evidence. Runtime
   qualification is missing; the library is mature.

## 4. Professional media support matrix

Sources: `decoder/src/formats.rs:1-45`; `decoder/src/ffmpeg/capabilities.rs`; FFmpeg 8.1.2
capability probe on this machine; `decoder/src/frame.rs:36-92`;
`decoder/src/image_provider.rs:14-90`; `decoder/src/audio_provider.rs:14-46`;
`color/src/frame.rs:1-29`; `color/src/source.rs:1-44`; `muxer/src/lib.rs:444-456`.

| Category | Classification | Evidence / exact loss point |
|---|---|---|
| Standard compressed video (H.264/HEVC/AV1) | **SUPPORTED** | ffmpeg decoders present; GStreamer live windows; RGBA8 transport |
| Professional mezzanine (ProRes, DNxHD/HR, CineForm, XAVC) | **PARTIALLY SUPPORTED** | decoders present (`prores`, `dnxhd`, `cfhd`, `speedhq`); container via ffmpeg; no end-to-end qualification |
| 10-bit+ video | **PARTIALLY SUPPORTED** | probed and reported (`types.rs:433`), metadata carried, but **pixels reduced to 8-bit at decoder transport** (`frame.rs:73-91`) |
| RAW video (R3D/BRAW/ARRIRAW/CinemaDNG) | **NOT SUPPORTED** | R3D: demuxer yes, decoder no in this FFmpeg build; BRAW absent (`formats.rs:30-45`); ARRIRAW none; no RAW development stage in Rust |
| Image sequences | **NOT SUPPORTED (import)** | single stills decode via image crate/ffmpeg (`image_provider.rs:14-90`); `%06d` patterns exist only in the export muxer (`muxer/src/lib.rs:444-456`) |
| Alpha-channel media | **PARTIALLY SUPPORTED** | stills decode to RGBA8 (`image_provider.rs:45`) but the transport declares `AlphaMode::Opaque` (`frame.rs:36-38`) - stored alpha is not honoured as a matte |
| Variable-frame-rate | **UNVERIFIED** | source PTS carried as `pts_ms: f64`; no explicit VFR handling or test found |
| Mixed-frame-rate timelines | **UNVERIFIED** | sequence fps is authoritative (`projection.rs:103-107`); per-clip source time exists; no end-to-end test |
| Rational timestamps/timebase | **PARTIALLY SUPPORTED** | `TimeBase`/`FrameTimestamp` exist at canonical boundaries (`color/src/frame.rs:111-150`); the pipeline itself is f64 ms |
| Colour primaries/transfer/matrix/range metadata | **PARTIALLY SUPPORTED** | captured, carried and assumption-flagged (`source.rs:1-44`); backend conversion is described, not controlled; HDR metadata not probed (`frame.rs:80`) |
| Bit-depth preservation | **NOT SUPPORTED** | exact loss point: decoder transport RGBA8 (`frame.rs:73-91`) and GPU working format `Rgba8UnormSrgb` (`gpu/src/canonical.rs:156`) |

## 5. Audio startup and synchronization findings

Sources: `playback_clock.rs:428-507`; `audio_session.rs:551-557,2629-2644`;
`commands/audio.rs:195-281`. Runtime: 16:29 instrumented session.

1. **What the negative realigns represent** [CONFIRMED mechanism, INFERRED cause]:
   `clock_drift_ms = audio_clock_playhead_ms - video_playhead_ms` (`playback_clock.rs:439-440`).
   `audio_clock_playhead_ms` is the device-callback **consumed source position**
   (`audio_session.rs:2629-2644`), gated on device-ready + playing + a recent device clock.
   The video playhead is the anchor/wall-clock position. A negative value therefore means
   audio has consumed less timeline than the video clock has advanced.
2. **Cause** [INFERRED from timing]: the transport began playing at 01:36:04.47 while the
   audio session was only created at 01:36:08.41 - **playback does not wait for audio
   readiness**. Once audio starts, its consumed position begins at the seek target but the
   device ring/prefill and output latency put it seconds behind the already-advancing video
   clock (-2.5 s at 6 s, -3.4 s at 17 s). Rapid playhead dragging later produces the same
   transient (-1.75 s, -1.35 s) because video jumps while audio seeks.
3. **Expected or defect?** [PARTIALLY CONFIRMED]: the self-correction is by design
   (`DriftAction::Reseek` -> `session.play_at(video_ms)`, `playback_clock.rs:474-484`), but a
   multi-second audible lag at startup is a synchronization **defect in origin**, not a
   benign value: it is corrected, not prevented. Between corrections drift stays within ~±16 ms.
4. **Does the session wait for PCM prep?** [CONFIRMED]: `create_at` performs the priority
   window PCM preparation synchronously before the session installs (prep 2.37-3.50 s of
   the 2.38-3.53 s create; instrumented). The **transport** does not wait for the session.
5. **Does audio export use the intended pipeline?** [UNVERIFIED]: playback mixes through
   `octavius-playback::audio_session` (its own `render_clip` at `audio_session.rs:4277`),
   while export mixes through `ner_audio::AudioMixer::render_audio`
   (`rust/export/crates/audio/src/lib.rs:1314`) and streaming variant (`:1800`). They are
   distinct drivers over shared DSP primitives; sample-level equivalence is not demonstrated.
6. **Evidence still required for exported A/V sync**: one export of a project with audio and
   video; measure the audio/video start offsets and end alignment in the output against
   timeline positions; compare the exported audio samples with the playback mix for the same
   range (tolerance to be defined); repeat at 1x and at a changed rate.

## 6. Confirmed defects vs missing evidence

**Confirmed defects**
- 8-bit precision ceiling at decoder transport and GPU working format.
- Native child-surface default risk: canvas gated on `active` while HWND hidden.
- Startup A/V lag corrected by reseek (multi-second, self-correcting).
- Still-decode 5 s deadline failing with `source_ms=0` vs buffered frames 40-320 ms.
- Waveform generation 11.2 s for a 27-min window.

**Missing evidence**
- GATE 2 native parity proof (`PROOF_RECORDED=false`).
- VCS production qualification.
- Warm-cache playback qualification.
- Preview/export pixel equivalence and GPU determinism.
- VFR, image-sequence import, RAW development, proxy workflows.
- Audio export A/V sync.
- ProRes/10-bit end-to-end workflow.

## 7. Decisions that can now be made

- Native renderer stays default ON; child surface stays opt-in until the presenting-state contract is restored and qualified.
- Do **not** flip `PROOF_RECORDED`; GATE 2 must run first.
- VCS: keep disabled until a release decision and end-to-end qualification; the engine is mature enough to plan that work.
- Media: treat the pipeline as format-independent at the container/codec layer and precision-limited at the frame layer; RAW development, image sequences and proxies are new subsystems, not decoder tweaks.
- Audio: treat startup A/V lag as a defect to bound (e.g. gate play on session readiness or start video from audio readiness), with the constraint that no arbitrary delay is added; decide after measuring.

## 8. Remaining implementation blockers

1. GATE 2 parity proof (blocks claiming native-preview authority).
2. Warm-cache playback and In/Out runtime qualification (blocks performance acceptance criteria).
3. Preview/export equivalence + determinism harness (blocks precision-profile acceptance).
4. Audio export A/V sync qualification.
5. VCS release decision.
6. High-bit-depth decoder transport (blocks professional RAW/high-bit-depth support).

VERDICT: PASS - four investigations complete; all conclusions labeled confirmed vs inferred, no source modified, no Git operations.
