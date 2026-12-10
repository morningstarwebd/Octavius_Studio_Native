# Octavius Studio — Audit Report 2

**Status: the forensic audit remains incomplete. Production approval is not supported.** This report continues the initial investigation; it does not merge that report with the separate OpenCode audit or treat either report’s historical claims as current evidence. I made no source changes.

## 1. Repository and architecture map

The Editing Workspace is a React/TypeScript interface in Tauri. The desktop shell owns the authoritative Rust project store. UI commands normally pass through a [dispatch facade](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/bridge/dispatch-facade.ts:252), while [project projection](D:/Octavius_Studio_Native/rust/engine/crates/octavius-playback/src/scene/projection.rs:314) converts native state for the shared evaluation and rendering crates. Preview and export each construct a `RenderPipeline`; both consume evaluated frames, but use different runtime contexts and can select GPU or CPU execution. [Preview context](D:/Octavius_Studio_Native/rust/engine/crates/octavius-playback/src/scene/context.rs:542) · [Export loop](D:/Octavius_Studio_Native/rust/export/crates/runtime/src/pipeline.rs:809).

The migration to Rust is substantial, but browser processing remains in the Source Monitor: its playback authority is an `HTMLMediaElement`, with browser frame display and waveform UI. That differs from the Program Monitor’s native preview stream. [Source Monitor controller](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/panels/source-monitor-controller.ts:39) · [Native preview delivery](D:/Octavius_Studio_Native/apps/desktop/src-tauri/src/commands/preview_stream.rs:118).

## 2. Panel-by-panel implementation audit

| Editing surface | Source-to-output path established | Verification limit |
| --- | --- | --- |
| Project/media | Import enters the upload store and Tauri media commands; native media paths reach decoder providers and timeline clips. [Project panel](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/panels/project-panel.tsx:753) · [Media command](D:/Octavius_Studio_Native/apps/desktop/src-tauri/src/commands/media.rs:633) | Codec matrix and live import/relink remain unverified. |
| Source Monitor | Browser playback supplies in/out points; insert/overwrite/ripple operations route to editor commands and native hydration. [Controller](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/panels/source-monitor-controller.ts:199) | Browser-versus-native frame accuracy remains unmeasured. |
| Timeline | Split, move, overwrite and related commands reach the Rust reducer and project projection. [Drag commit](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/timeline/timeline-drag-session.ts:95) · [Rust clip reducer](D:/Octavius_Studio_Native/rust/engine/crates/octavius-core/src/reducer/clips.rs:342) | Native refusals during dragging can be missed; see EA-04. |
| Program Monitor | Native evaluation renders frames, streams them to the WebView, then WebGPU or WebGL2 presents them. [Preview context](D:/Octavius_Studio_Native/rust/engine/crates/octavius-playback/src/scene/context.rs:542) · [Canvas](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/player/webgpu-preview-canvas.tsx:213) | Sustained playback and A/V sync were not measured. |
| Effects and transitions | Panel edits update native project state; evaluation resolves effects, transitions and keyframes before the renderer draws pixels. [Effects controls](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/panels/effect-controls/effect-controls-inner.tsx:73) · [Transition evaluator](D:/Octavius_Studio_Native/rust/export/crates/evaluation/src/transition_eval.rs:492) | A cross-dissolve was tested in encoded output; the full catalog was not pixel-checked. |
| Text and subtitles | Facade commands update clip details; evaluation builds typography and render nodes, and native rendering draws text/caption clips. [Subtitle edits](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/panels/subtitle-edit-panel.tsx:48) · [Text graph nodes](D:/Octavius_Studio_Native/rust/export/crates/render-graph/src/builder.rs:640) | All styles, fonts, animations and per-word controls remain unverified in final output. |
| Masks and rotoscope | Mask data reaches native timed evaluation and matte-backed render nodes. [Mask evaluator](D:/Octavius_Studio_Native/rust/export/crates/evaluation/src/clip_eval/masks.rs:37) · [Mask graph](D:/Octavius_Studio_Native/rust/export/crates/render-graph/src/builder.rs:1039) | One staged-matte export passed; complete tracking and UI workflow remain unverified. |
| Recording | The recording tab is present, but its Recordly caption overlays explicitly say they are not rendered in preview or export. [UI notice](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/recordly/ui/caption-section.tsx:128) | This is a declared missing capability, not a claim that ordinary caption clips fail. |

The [workspace layout](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/layout/sidebar-panels.tsx:29) also exposes floating scopes and rotoscope controls. I have not verified every individual control against final pixels.

## 3. Source-code dependency map

The principal path is:

`panel action → editor command/facade → Tauri IPC → Rust reducer/store → project_to_state → evaluation → render graph/renderer → preview stream or export encoder/muxer`.

The export path adds a queue and a separate audio snapshot/mixer: [queue claim](D:/Octavius_Studio_Native/apps/desktop/src-tauri/src/commands/export.rs:601), [audio mix](D:/Octavius_Studio_Native/rust/export/crates/runtime/src/pipeline.rs:371), [frame render](D:/Octavius_Studio_Native/rust/export/crates/runtime/src/pipeline.rs:809), and [mux](D:/Octavius_Studio_Native/rust/export/crates/runtime/src/pipeline.rs:945). This shared evaluator and renderer is evidence of architectural convergence, but does not alone prove preview/export parity for every operation.

## 4. Mathematical correctness report

**EA-02 — confirmed frame-rate contract defect.** The project can retain an exact rational sequence rate, while the Tauri export adapter rounds its FPS to an integer and the native export request accepts `u32`. [Sequence timebase](D:/Octavius_Studio_Native/rust/engine/crates/octavius-core/src/model.rs:330) · [Export adapter](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/render/tauri-export-adapter.ts:123) · [Export frame clock](D:/Octavius_Studio_Native/rust/export/crates/runtime/src/pipeline.rs:117). For 24000/1001 FPS, the adapter sends 24 FPS. Over one hour, those rates differ by approximately **86.31 frame intervals**. Actual exported timestamps for a fractional-rate project have not been inspected.

Transition overlap, easing, keyframe sampling, mask time domains and audio-window calculations have dedicated native implementations and tests. Their existence establishes the path, not correctness across all inputs. [Transition overlap](D:/Octavius_Studio_Native/rust/export/crates/evaluation/src/transition_eval.rs:195) · [Keyframe sampling](D:/Octavius_Studio_Native/rust/export/crates/evaluation/src/keyframe_eval.rs:50) · [Audio window](D:/Octavius_Studio_Native/rust/export/crates/runtime/src/pipeline.rs:128).

## 5. Media and playback pipeline report

The native decoder has FFmpeg-based frame providers, streaming support and GStreamer integration. The renderer requests source frames through provider interfaces; preview delivers rendered buffers over a Tauri channel with acknowledgements and an in-flight bound. [Decoder provider](D:/Octavius_Studio_Native/rust/export/crates/decoder/src/video_provider.rs:186) · [Renderer frame fetch](D:/Octavius_Studio_Native/rust/export/crates/renderer/src/timeline/core.rs:286) · [Preview acknowledgements](D:/Octavius_Studio_Native/apps/desktop/src-tauri/src/commands/preview_stream.rs:118).

A native test produced and decoded an MP4 containing both source picture and sound. It does **not** establish uninterrupted playback, long-duration synchronization, or broad codec support.

## 6. Effects and compositing report

Effects, transitions, text and masks have concrete native evaluation and pixel paths. The GPU render graph builds source → transform/crop → mask → effect → composite chains; the CPU renderer also handles timeline clips. [Graph builder](D:/Octavius_Studio_Native/rust/export/crates/render-graph/src/builder.rs:57) · [CPU effect application](D:/Octavius_Studio_Native/rust/export/crates/renderer/src/timeline/effects.rs:185).

Current transition catalog checks passed for native render coverage. Export has a parity-verified transition registry and a preflight validation path. That supports a fail-closed design for unsupported kinds, but I did not test every transition’s rendered pixels. [Registry and validation](D:/Octavius_Studio_Native/rust/export/crates/evaluation/src/types/transitions.rs:87).

## 7. Export pipeline report

**EA-01 — source-confirmed queue consistency risk; reproduction pending.** The UI computes its export range and stages mattes before submission. The queued worker claims a live native project later. Because that queued request does not carry the same captured project state, edits made while a job waits can pair newer clips with older range and matte preparation. [UI preparation](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/store/use-download-state.ts:169) · [Queued worker](D:/Octavius_Studio_Native/apps/desktop/src-tauri/src/commands/export.rs:613). The queue’s single-flight/cancel test passed, but it does not reproduce this state race.

Focused native tests passed for encoded picture and sound, a cross-dissolve, and staged matte output. One color fixture compared a decoded exported frame with the native preview renderer and measured a mean RGB difference of **1.621** levels. [Parity test](D:/Octavius_Studio_Native/rust/export/crates/runtime/src/baseline_recovery_tests.rs:461). This is useful parity evidence for that fixture only.

## 8. Cross-subsystem compatibility matrix

| Boundary | Finding |
| --- | --- |
| UI command → native reducer | **EA-03:** a rejected IPC promise is reported but does not trigger the reconciliation used for a native `false` result; an optimistic edit can remain visible. [Facade](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/bridge/dispatch-facade.ts:281) |
| Timeline drag → native batch | **EA-04:** the drag mirror ignores `false`/`null` from native dispatch, then ends the batch; its recovery runs only on an exception. [Drag mirror](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/timeline/timeline-drag-session.ts:95) · [Router return contract](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/bridge/native-content-driver.ts:310) |
| Keyframe UI → native per-key endpoint | **EA-05:** the local track updates immediately; the fire-and-forget native leg logs rejection but does not check a returned `false` or rehydrate on failure. [Keyframe mirror](D:/Octavius_Studio_Native/apps/editor-ui/src/features/editor/store/use-keyframe-store.ts:238) · [Native endpoints](D:/Octavius_Studio_Native/apps/desktop/src-tauri/src/commands/dispatch.rs:561) |
| Project → preview/export | Both use the native projection and evaluator, but different clocks, render contexts and output formats still require broader parity tests. |
| Export → saved project | A native JSON save/load round-trip passed. The complete save, close, reopen and re-export workflow was not exercised in the live app. [Persistence](D:/Octavius_Studio_Native/rust/engine/crates/octavius-app/src/persistence_ops.rs:55) |

EA-03 through EA-05 are **conditional integration defects established from control flow**. They do not prove that every edit fails.

## 9. Industry capability comparison

Current professional editors document queued export while editing and explicit delivery settings, including frame rate; Final Cut Pro also documents embedded or separate caption export. These are comparison points, not performance benchmarks. [Adobe Premiere export queue](https://helpx.adobe.com/premiere/desktop/render-and-export/export-files/export-directly-to-adobe-media-encoder.html) · [Adobe export settings](https://helpx.adobe.com/premiere/desktop/render-and-export/export-files/export-video-and-audio-files.html) · [Apple caption delivery](https://support.apple.com/en-ie/guide/final-cut-pro/ver13664388c/12.4/mac/26.6). Octavius has much of the corresponding pipeline, but EA-01 and EA-02 prevent treating its queue and frame-rate contracts as verified equivalents. No comparable hardware/media performance run was made.

## 10. Production readiness findings

The current checkout built successfully. Focused checks passed: **29** dispatch tests, **33** native authority/export/caption tests, **15** timeline gesture tests, **15** integration/history tests, **16** transition/caption catalog tests, and the focused Rust queue, export, parity, matte and persistence tests. These are targeted checks, not a full test-suite result.

I reached the current editor at `localhost:3000` and started the current Tauri shell. **Automatic Windows computer-use approval then rejected inspection of `octavius-tauri-shell`; it supplied no further reason.** Consequently, I could not verify the live import → edit → preview → export → inspect → save/reopen sequence, reproduce EA-01 with a genuinely waiting job, inject rejected dispatches for EA-03–EA-05, measure sustained playback, or establish general pixel and audio parity. The shell and server I started were stopped. The worktree retained its pre-existing 205 status entries.

**Readiness decision: not approved.** The confirmed fractional-rate defect, the source-confirmed state-consistency risks, and the unverified live workflow are material blockers. This is an expanded audit deliverable, **not the completed forensic audit**.

## 11. Remediation dependency plan

1. Establish one immutable project, range and matte identity when an export is queued; then reproduce EA-01 under a waiting job.
2. Carry rational FPS through the export request, frame scheduler, encoder and muxer; verify 24000/1001 preview and exported timestamps.
3. Make all optimistic edit paths handle native `false`, `null` and thrown failures consistently; test EA-03, EA-04 and EA-05 with forced refusals and readback.
4. Run a controlled fixture matrix through each editing panel, comparing selected preview frames, decoded export frames, audio, and saved/reopened state.
5. Measure sustained playback, decode stalls, memory use and export performance on declared media and hardware before making performance claims.

These are audit conclusions and verification dependencies. No fix was implemented.