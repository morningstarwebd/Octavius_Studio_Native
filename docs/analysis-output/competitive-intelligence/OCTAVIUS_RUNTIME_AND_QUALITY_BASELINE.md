# OCTAVIUS RUNTIME AND QUALITY BASELINE

What runs, what is reachable, what is broken, and what has not been verified.
Date 2026-12-22. Source-derived unless marked otherwise. Full evidence in `drafts/01-09`.

## 1. Runtime reachability map

### 1.1 IPC surface

| Metric | Value | Evidence |
|---|---|---|
| Commands registered in the shell macro | **274 unique** (275 raw entries; `octavius_vcs_preview_begin` registered twice) | `apps/desktop/src-tauri/src/app.rs:13-410`; lead count |
| Commands called from frontend source literals | 215 | draft 01 §2.5 |
| Registered commands with no frontend literal caller | 59 (candidate dead surface: legacy audio transport, snap/scopes/cache/effect-clipboard, some VCS verbs) | draft 01 Appendix C |
| Frontend commands missing a native handler | 0 | draft 01 §2.5 |
| Native events listened to by the UI | 17, all emitted by Rust | draft 01 Appendix B |
| Command attributes in source | 279 (all forms) | lead count |

Caveat: the 59-caller figure is a source-text scan; indirect or dynamic callers are not excluded.

### 1.2 Environment reachability

| Capability | Desktop shell | Plain browser |
|---|---|---|
| Editor, timeline, panels | yes | yes |
| Media import | yes (native) | **no** (ingest throws) |
| Save/Open | yes | no (explicit notice) |
| Export | yes (native) | no by default |
| Preview frames | yes (Rust stream) | canvas path only |
| AI agent / browser agent | yes | no |
| VCS / versions | **no** (kill switch `VCS_ENABLED=false`, `state/core.rs:44`) | no |
| Undo authority | Rust | TS store |

The UI source itself documents the browser build as a "degraded fallback, not a product mode"
(`native-authority.ts:12-15`).

### 1.3 Feature reachability highlights
- Panels present by default: Project, Effect Controls, Preview, Source Monitor, Keyframe, Timeline;
  hidden by default: Video Scopes, Rotoscope, Audio Lab, AI Chat (`panel-visibility-context.tsx:21-32`).
- Below 1024 px: only Scene + media toolbar render; no timeline, project panel or effect controls
  (`editor.tsx:431-450`).
- Native HWND preview surface is experimental, env-gated (`OCTAVIUS_NATIVE_PREVIEW_SURFACE`).
- VCS UI remains visible but its actions are no-ops that report "unavailable outside the desktop app"
  even inside the desktop app (`save-version-dialog.tsx:81-83`).

## 2. Quality findings by area

### 2.1 Rendering / compositing (highest-severity cluster)
- **Merged-clip CPU/GPU divergence**: CPU filters entries by display window and applies entry effects
  and transform opacity; GPU emits every entry at `trim.from`, no entry effects, Normal blend
  (`renderer/src/timeline/clips.rs:1246-1425` vs `render-graph/src/builder.rs:1135-1243`).
- **Mask space divergence**: CPU masks in source space, GPU after transform; differs under
  rotation/flip; untested.
- **54 GPU effect kinds are 7 generic family shaders** while CPU uses dedicated kernels.
- **FP16 quality profile**: only 6 transition kinds qualified, no CPU fallback; any other transition
  fails the frame.
- **3 transitions advertised as GPU-supported have no GPU arm** (`ocx-pinwheel`, `ocx-spiral-boxes`,
  `ocx-wedge-wipe`).
- **Additive blend is not the same operation** CPU vs GPU.
- **Colour**: renderer output SDR Rec.709 only; two PQ normalisations coexist; global grading and
  Lumetri disagree on exposure/contrast/white-balance units; user LUT has no render-graph stage.
- **Test integrity**: GPU/parity tests silently pass without an adapter; parity covers 3 effects and
  2 transitions.

### 2.2 Playback / preview
- Delivery chain is well-instrumented in Rust (clock, scheduler, ring fences, deadline decisions),
  but final WebView paint latency is explicitly unmeasured.
- Speculative prime compiled out; paused-variant warm is a stub.
- Thumbnail extraction and the proxy/relink registry have no Rust callers.
- Source monitor uses a dt clock with blocking decode.

### 2.3 Audio
- Real DSP: 31 SoundCraft plugins and ~50 rack effect kinds mapped to concrete stages; master
  true-peak limiter (−1 dBTP, 4× oversampled).
- Two render paths use different resamplers → cross-path bit parity unproven.
- RNNoise wired only into Audio Lab; export-rack noise reduction is a different algorithm.
- Forced alignment reserved/not linked; LLM caption refiner is an identity stub.

### 2.4 Export
- Encoding is entirely FFmpeg subprocess; the in-house encoder trait has zero implementations.
- Two pipelines coexist (streaming desktop vs buffered legacy WS) with three job-state owners.
- Output extension collapse for MXF/AVI/FLV/TS/Ogg/EXR/DPX/Targa; sequence exports cannot pass the
  save dialog; bake job may substitute a `lavfi` placeholder and report success.
- `AccelMode` accepted but never read; presets and `ExportPause` advertised with no implementation.

### 2.5 Persistence / recovery / VCS
- Strong: atomic writes, capability-token paths, schema gating, content-addressed assets, VCS
  hash verification, fsync, refs CAS, OS lock, fail-closed crash classification.
- Gaps: boot hydrate skips the publication gate and leaves `saved_revision=0` vs revision 1 (boots
  dirty); no Rust autosave timer (UI-driven); recovery session start failure silently discarded on
  File Open; `clean_exit` never persisted true; VCS production path kill-switched; `verify_integrity`
  does not check commit→snapshot edges, summaries, refs hash or transaction journals (draft 08).

### 2.5a Editing core
- Undo: exact inverses for 7 command variants; everything else whole-project snapshots; depth
  collapses on large projects (64 MiB budget).
- No-op roll/slip/slide create empty undo entries; undo classification disagrees between dispatch
  paths; trim drops transitions below 100 ms though the transition minimum is 0.5 ms; `SPLIT_CLIP`
  temporary ids are validated then ignored; three speed models coexist.

### 2.6 Shell / browser / lifecycle
- Embedded Chromium (not CEF/WebView2); stale CEF/WebView2 comments (147 mentions), mojibake in 39
  files, no explicit browser-child teardown at exit, no single-instance guard, test-only duplicate
  host implementation (~120 KB), constant `"chromium-cdp"` runtime-version report.

### 2.7 UI
- VCS misleading messages; browser build degraded; <1024 px layout drops core panels; shortcut
  surface split (12 registered vs 29 ad-hoc + 34 JSX handlers); 4 context menus; 3 drag mechanisms;
  panel sizes not persisted; 5/10 preference categories placeholders; 378 UI test files not run by CI.

## 3. Known-defect register (consolidated, severity-ranked)

IDs are this programme's; source details in the drafts. Severity: S1 blocks correctness/quality,
S2 serious but scoped, S3 hygiene.

| ID | Sev | Defect | Subsystem | Evidence |
|---|---|---|---|---|
| KI-01 | S1 | Merged-clip GPU path diverges from CPU (content, effects, opacity) | Render | draft 05 P1 |
| KI-02 | S1 | FP16 quality profile fails on most transitions; no fallback | Render | draft 05 P4 |
| KI-03 | S1 | 3 transitions advertised GPU-supported but absent from GPU code | Render | draft 05 P5 |
| KI-04 | S1 | 54 GPU effect kinds are 7 generic family bodies vs dedicated CPU kernels | Render | draft 05 P3 |
| KI-05 | S1 | GPU/parity tests silently pass without an adapter | Test integrity | draft 05 D16 |
| KI-06 | S1 | Mask coordinate-space divergence CPU vs GPU | Render | draft 05 P2 |
| KI-07 | S1 | No in-house encoder; encoder trait unimplemented | Export | draft 07 |
| KI-08 | S1 | Export extension collapse; sequence exports cannot pass save dialog | Export | draft 07 |
| KI-09 | S1 | Bake job may substitute lavfi placeholder and report success | Export | draft 07 |
| KI-10 | S1 | VCS kill switch disables History/Save Version/recovery with misleading UI | Shell/UI | draft 01 D-01 |
| KI-11 | S1 | Boot hydrate skips publication gate; saved_revision=0 → boots dirty, may snapshot unmodified project | Persistence | draft 03 D2/D3 |
| KI-12 | S1 | Fenced clipboard commands become NoOp receipts (clipboard not filled) | Dispatch | draft 03 D1 |
| KI-13 | S1 | Renderer output SDR Rec.709 only while HDR colour science exists | Colour | draft 05 §5.2 |
| KI-14 | S2 | Two PQ normalisations in `ner-color` | Colour | draft 05 D5 |
| KI-15 | S2 | Grading vs Lumetri parameter semantics mismatch | Colour | draft 05 D6 |
| KI-16 | S2 | 22 duplicate entries in `VERIFIED_TRANSITION_KINDS` | Data hygiene | draft 05 D1 |
| KI-17 | S2 | `CORE_WIPE_KINDS` guard likely unreachable | Dead code | draft 05 D3 |
| KI-18 | S2 | Transition params cannot be keyframed | Feature gap | draft 05 D14 |
| KI-19 | S2 | Undo classification mismatch (`is_undoable` vs `OperationClass`) | Editing | draft 02 #4, 03 D12 |
| KI-20 | S2 | Most undo entries are whole-project snapshots; depth collapse | Editing | draft 02 §5 |
| KI-21 | S2 | No-op commands create undo entries | Editing | draft 02 #3 |
| KI-22 | S2 | Three speed models for display→source mapping | Editing | draft 02 #2 |
| KI-23 | S2 | Trim drops transitions below 100 ms vs 0.5 ms minimum | Editing | draft 02 #5 |
| KI-24 | S2 | Reducer accepts unknown transition kinds | Editing | draft 02 #7 |
| KI-25 | S2 | Default easing mismatch (apply EaseInOut vs model Linear) | Editing | draft 02 #8 |
| KI-26 | S2 | `SPLIT_CLIP.temporaryIds` validated then ignored | Editing | draft 02 #1 |
| KI-27 | S2 | No Rust autosave timer; recovery UI-driven | Persistence | draft 03 D4 |
| KI-28 | S2 | Recovery session start failure silently discarded (File Open) | Persistence | draft 03 D8 |
| KI-29 | S2 | `clean_exit` never persisted; failed delete offers clean session as crash candidate | Persistence | draft 03 D6 |
| KI-30 | S2 | `verify_integrity` misses commit→snapshot edges, summaries, refs hash, journals | VCS | draft 08 |
| KI-31 | S2 | Zstd codec silently aliases gzip | VCS | draft 08 |
| KI-32 | S2 | Two export pipelines / three job-state owners; WS path hardcodes `.mp4` | Export | draft 07 |
| KI-33 | S2 | `AccelMode` accepted and never read; hardware fallback still gets `-crf`/`ultrafast` | Export | draft 07 |
| KI-34 | S2 | Two audio render paths with different resamplers | Audio | draft 06 |
| KI-35 | S2 | RNNoise only in Audio Lab; different denoiser in export rack | Audio | draft 06 |
| KI-36 | S2 | <1024 px layout drops timeline/project/effect panels | UI | draft 01 D-03 |
| KI-37 | S2 | Shortcut surface split; dialog under-reports bindings | UI | draft 01 D-07 |
| KI-38 | S2 | 378 UI test files not run by CI | Process | draft 01 D-04 |
| KI-39 | S2 | `octavius_new_project` never called; New Project doesn't reset native identity | UI/Shell | draft 01 D-05 |
| KI-40 | S2 | Stale CEF/WebView2 comments; mojibake in 39 files | Shell hygiene | draft 09 |
| KI-41 | S2 | No explicit browser-child teardown at exit; no single-instance guard | Shell | draft 09 |
| KI-42 | S3 | `RecoverySession::active` dead field; `should_snapshot` production-dead | Persistence | draft 03 D5/D7 |
| KI-43 | S3 | `clipboard_keyframes` not cleared on project swap | Dispatch | draft 03 D13 |
| KI-44 | S3 | Duplicate `#[cfg(not(test))]` attributes; `vcs_preview_begin` registered twice | Shell | draft 03 D19; lead |
| KI-45 | S3 | NaN unwraps on user data in timeline/marker view | Shell | draft 03 D25 |
| KI-46 | S3 | Stale persistence header (bare project vs envelope) | Docs | draft 03 D21 |
| KI-47 | S3 | Duplicate track `order` values possible | Editing | draft 02 #27 |
| KI-48 | S3 | `Clone_clip_into_lane`/display-trim ordering not validated | Editing | draft 02 #30 |

Full per-draft defect lists (with line anchors) remain in the drafts; this register consolidates
the distinct issues and does not repeat each minor item.

## 4. Performance baseline

**No benchmark was executed in this investigation.** What exists:
- Instrumentation in source: preview diagnostics/perf (`preview_diag.rs`, `preview_perf.rs`),
  playback timing (`preview_pipeline/timing.rs`), resource telemetry (PDH/platform),
  `octavius_perf_snapshot`, export watchdog timing, forensic stage recorder.
- Architectural facts bearing on performance: single render worker; newest-wins scheduling;
  bounded rings and caches (frame cache, 10 GiB preview cache LRU, 64/256 MiB ORPV retention,
  64 MiB history budget); constant-memory streaming export vs buffered WS export; synchronous
  project load on the IPC thread; snapshot-based undo at O(project).
- Historical performance claims in repo documents were not re-run and are not used here.

Direct benchmark comparisons with Premiere Pro / DaVinci Resolve are **not possible** in this
environment: neither product is installed, the host is 8 GB-class, and no identical project,
media, or hardware conditions can be established. Performance comparison in this programme is
therefore architecture-based and explicitly labelled as estimate (see
`PERFORMANCE_AND_QUALITY_COMPARISON.md`).

## 5. Test evidence register

| Suite | Declared | Executed in this investigation |
|---|---:|---|
| rust/engine | 2,886 | 0 |
| rust/export | 2,098 | 0 |
| Tauri shell | 1,381 | 0 |
| Editor UI tests | 3,099 | 2 contract tests (12/12 assertions passed) |
| Connector | 56 | 0 |
| Power-word-detection | 19 | 0 |

CI workflows present: bridge-wiring-gate, canonical-parity, engine-workspace-gate,
windows-release-gate. The UI test suite is not among what CI runs (only typecheck) per
draft 01. No GitHub run was observed. Passing tests are not claimed anywhere in this programme.

## 6. Unverified-claims register

Claims encountered in repository documents that this investigation could not confirm:

| Claim | Source | Status |
|---|---|---|
| "249 commands" IPC surface | Readme | Superseded: 274 registered today (lead count) |
| Registry counts 52 effects / 39 transitions / 51 audio | `verify/N0_HARNESS.md` | Not current: source now shows 120 effects / 70 transition defs / 29 audio defs |
| `capabilities/effects.json` reflects all capabilities | generated manifest | Contains 10 transitions only; generation input not established |
| HDR / Rec.2100 delivery | docs / colour library | Not wired to renderer output (SDR Rec.709) |
| All transitions "verified" | `VERIFIED_TRANSITION_KINDS` | List has 22 duplicates; verified means contract-listed, not proven |
| VCS available in product | UI dialogs | Kill-switched off |
| Preview/export parity | architecture docs | Not proven; divergent kernels found |
| Test suites green | project state docs | Not re-run; CI does not run UI tests |
| Performance figures | docs | Not re-measured |

## 7. Bottom line

- **Verified strengths**: editing core semantics and fail-closed persistence; rational time model;
  transactional dispatch design; broad effect/transition catalogue with real CPU kernels; real
  audio DSP; deep VCS integrity library; extensive test declarations.
- **Verified weaknesses**: CPU/GPU semantic divergence; FP16 quality profile narrowness; export
  path inconsistencies; colour delivery SDR-only; undo scalability; recovery/boot state gaps;
  VCS disabled while UI pretends otherwise; duplicated authorities across the stack.
- **Unverified**: all runtime performance, most end-to-end flows, and any direct comparison with
  Premiere Pro or DaVinci Resolve.
