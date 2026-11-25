# Octavius Studio — Recordly Subsystem Migration Plan

**Status:** Source-code analysis and implementation plan; implementation not started  
**Target repository:** `Octavius_Studio_Native-main`  
**Source repository:** `Recordly-main`  
**Analysis date:** 29 October 2026  
**Migration type:** Selective source migration with behavior parity and native integration  
**Primary rule:** Preserve Recordly's relevant creative capabilities; Octavius remains the single owner of the project, timeline, playhead, playback, render orchestration, and final export.

> **Planning note.** This document distinguishes verified source-code behavior from proposed architecture. A path marked **create** or an interface marked **proposed** does not exist yet. No source files have been changed as part of this analysis other than adding this plan.

## 1. Executive summary

The request is to adopt Recordly's screen-recording and screen-recording-video editing experience as a native Octavius subsystem. The desired result is not a separate Recordly application inside Octavius and not a flattened recording with a handful of baked-in zoom effects. Recording/import, camera movement, cursor visualization, clicks, appearance, annotations, captions, audio, and other supported controls must remain editable and survive saving/reopening. The final composite must be produced by Octavius's renderer/export workflow.

Repository code shows that the two projects have materially different application runtimes:

- **Recordly** is a React/Vite/Electron app. Electron IPC, `window.electronAPI`, platform capture helpers, a standalone project/editor model, its own timeline, Pixi.js preview compositing, and a dedicated export stack are connected throughout the app.
- **Octavius** is a Next.js/React UI in a Tauri desktop shell, with a TypeScript project/command model mirrored into Rust, a single editor timeline and native transport, a shared evaluation model, export snapshots, and Rust-native preview/export paths.

Therefore, the recommended approach is **selective migration, not wholesale folder copying**:

1. Inventory each Recordly behavior, its source implementation, runtime dependencies, assets, and current tests.
2. Resolve licensing before copying Recordly source or bundled assets into Octavius.
3. Reuse or port pure domain algorithms where legally permitted; otherwise reproduce their behavior from observed inputs/outputs under a clean-room implementation process.
4. Create a dedicated `features/editor/recordly/` domain module and controls, but make project clip data and existing Octavius commands the source of truth.
5. Add Tauri-native recording through a typed Rust command/client boundary; do not import Electron's main/preload/IPC layer.
6. Evaluate screen-recording camera/cursor effects in Octavius's shared scene pipeline and implement equivalent semantics in Rust preview/export. Keep parity tests for both paths.
7. Represent webcam, extra audio, captions, and independently placed annotations as native media/timeline objects wherever possible. Represent camera regions and cursor telemetry as versioned metadata attached to the source clip, exposed through controls and a region overlay aligned to the existing timeline.
8. Use Octavius project saving, global playhead, project assets, playback, render orchestration, and export exclusively.

**No feature is considered migrated just because its controls render.** It must persist, respond to timeline edits and seeking, preview correctly, and produce equivalent final-export frames.

## 2. Scope and non-goals

### 2.1 In scope

- Supported screen/window/area capture workflows and source selection.
- Recording countdown/HUD/control UX, capture status, and safe lifecycle/permission handling.
- Imported-recording workflow and metadata/telemetry association.
- Zoom regions and camera framing, automatic/manual focus, cursor-follow behavior, easing/interpolation, and camera motion smoothing.
- Cursor styles/assets, cursor movement, click animations/effects, scale/sway and telemetry playback.
- Screen-recording presentation: canvas/background/wallpaper, blur, shadows, borders, padding, crop, motion blur, and other verified appearance controls.
- Annotations and callouts, image/shape/text overlays, redaction/blur annotations, captions/word timing, supported audio regions, speed/trim regions, and webcam overlays where Recordly actually implements them.
- Existing relevant presets/defaults, bundled assets, settings schemas, and test cases.
- Recording project save/reopen, source relinking/recovery where applicable, timeline editing, native playback, rendering and export parity.

### 2.2 Explicitly not migrated as independent systems

| Recordly responsibility | Decision | Reason |
|---|---|---|
| Standalone `ProjectEditorState` as a second project store | Exclude as authoritative store; adapt fields | Octavius project/clip data is canonical and already serialized. |
| `TimelineEditor` and Recordly timeline model/layout | Do not migrate as a timeline | Would create a competing timebase, playhead, and editing model. Migrate only region-editing semantics/visual concepts. |
| Recordly transport/playback clock | Do not migrate | Octavius owns play, pause, seek, step, rate, loop, and transport state. |
| `VideoPlayback.tsx` as its compositor | Do not transplant wholesale | It is tightly coupled to Pixi filters, Recordly project settings and editor clock. Port behavior into Octavius's scene pipeline. |
| `ModernVideoExporter`, `modernFrameRenderer`, Recordly mux/save orchestration | Do not port as final exporter | Octavius owns its deterministic export snapshot, Rust evaluator, renderer and mux/encoding pipeline. Use these files as behavioral references and parity fixtures only. |
| Electron main/preload/IPC and `window.electronAPI` | Exclude | Tauri command invocation and native modules are the host integration boundary. |
| Recordly app routing, multi-window editor shell and standalone project launch | Exclude or redesign | The subsystem must not launch as a separate app/editor. Add native Octavius panel/workflow entry points. |
| Recordly account/cloud/release/updater code | Exclude unless a product requirement separately authorizes it | Not part of the requested native editing subsystem; unrelated auth/network surface increases migration risk. |
| Vendor/build outputs and platform helper binaries | Do not copy blindly | Rebuild or implement against supported Tauri/Rust toolchain; audit supply chain and platform support first. |

## 3. Repository findings from source

### 3.1 Recordly: responsibilities and execution paths

The top-level `package.json` identifies the application as `recordly` 1.4.0 with Electron as its main runtime. It uses React 19 and Vite, Electron, `capturekit`, `electron-updater`, `ffmpeg-static`/`ffprobe-static`, `uiohook-napi`, plus `pixi.js`/`pixi-filters`, `mediabunny`, `web-demuxer`, and other client/runtime packages. Its build scripts compile platform-specific native capture/GPU helpers, normalize the Electron main artifact, and run `electron-builder`. These scripts are not compatible with a direct import into the Tauri build.

| Concern | Source code to inspect/use as behavior reference | Verified role / migration interpretation |
|---|---|---|
| App/window bootstrap | `src/App.tsx`, `src/components/video-editor/EditorWindow.tsx` | Selects standalone Electron windows by URL/window type and loads the editor shell. Do not import the window dispatcher; integrate feature components inside Octavius. |
| Editor composition | `src/components/video-editor/VideoEditor.tsx`, `layout/EditorShell.tsx`, `layout/EditorPreviewPanel.tsx`, `layout/EditorTimelinePanel.tsx` | Connects the standalone editor panels/state/controllers. This is a composition reference, not an integration root to copy. |
| Domain types/defaults | `src/components/video-editor/types.ts` | Defines `ZoomRegion`, cursor telemetry/settings, visual appearance, annotations, trim/clip/speed/audio regions, captions, webcam and related defaults. Split needed types into Octavius-owned modules. |
| Project persistence | `src/components/video-editor/projectPersistence.ts`, `project/useProjectSnapshotModel.ts`, `project/useProjectLifecycle.ts`, `project/useProjectSaveActions.ts` | Persists Recordly-specific editor state and a Recordly-specific project object (`videoPath` + editor data). Port field semantics; do not introduce this object as a second Octavius project file. |
| Editor/timeline state | `state/useTimelineState.ts`, `state/useProjectState.ts`, `hooks/useTimelineEditingController.ts`, `hooks/useTimelineProjection.ts`, `timeline/model/timelineModel.ts`, `timeline/TimelineEditor.tsx`, `timeline/Item.tsx`, `timeline/Row.tsx` | Maintains its own region arrays, selection and timeline projection/commands. Port command and editing behavior; use Octavius playhead and timeline ruler/geometry. |
| Camera/zoom | `videoPlayback/sceneMotion.ts`, `videoPlayback/zoomTransform.ts`, `videoPlayback/zoomRegionUtils.ts`, `videoPlayback/focusUtils.ts`, `videoPlayback/cursorFollowCamera.ts`, `videoPlayback/motionSmoothing.ts`, `videoPlayback/frameMotionSample.ts`, `videoPlayback/mathUtils.ts` | Contains separable math for region resolution, sampled camera targets, cursor follow, smoothing and transforms. Unit tests exist for several of these algorithms. Port/adapt with deterministic tests. |
| Cursor | `videoPlayback/cursorRenderer.ts`, `cursorPosition.ts`, `cursorScale.ts`, `cursorSway.ts`, `cursorLoopTelemetry.ts`, `uploadedCursorAssets.ts`, `cursorViewport.ts` | Renders cursor visual assets and samples cursor/click telemetry. `cursorRenderer.ts` is large and Pixi/UI-coupled; separate the data/evaluation math from the final renderer/assets. |
| Live preview/compositing | `src/components/video-editor/VideoPlayback.tsx`, `videoPlayback/sceneEffects.ts`, `layoutUtils.ts`, `overlayUtils.ts`, `annotationVisibility.ts` | `VideoPlayback.tsx` is a large Pixi-backed scene/compositor (2,902 lines in this checkout); contains visual appearance and overlays, and owns Recordly-specific update assumptions. Do not transplant it wholesale. |
| Controls/settings | `src/components/video-editor/SettingsPanel.tsx` and subcomponents under `settings/`/`panels/` | The selected file is 3,382 lines; many controls are present, but copying it violates the 400-line file rule and assumes Recordly state hooks. Port the controls in small domain-specific components connected to Octavius commands. |
| Capture flows | `src/components/launch/{SourceSelector,RecordingControls,CountdownOverlay,HudWindow,...}`, `src/components/capture-picker/CapturePicker.tsx`, `src/hooks/useScreenRecorder.ts`, `src/hooks/browserScreenCapture.ts` | Provides user capture controls, browser fallback/hooks and overlays. Browser capture alone is not equivalent to the complete native workflow. Port UX patterns and preserve all selected source/permission states. |
| Capture runtime | `electron/main.ts`, `electron/preload.ts`, `electron/ipc/handlers.ts`, `electron/ipc/state.ts`, `electron/ipc/register/recording.ts`, `electron/ipc/register/sources.ts`, `electron/ipc/register/capturePicker.ts`, `electron/ipc/recording/{mac.ts,windows.ts,ffmpeg.ts,importRecording.ts,sequenceSource.ts,sequenceWebcam.ts}` | Implements Electron-specific OS capture, telemetry, pause/resume/stop, source discovery and helper calls. `register/recording.ts` is 1,997 lines and preload is 1,136 lines; decompose behavior by contract/platform. Do not port `ipcMain`, `contextBridge`, or `window.electronAPI`. |
| Export configuration | `export/useEditorExportController.ts`, `export/useExportRunner.ts`, `export/buildExportRenderOptions.ts`, `export/exportPersistence.ts` | Converts Recordly editor state into its own export options and runner. Use to enumerate visual/audio semantics and build compatibility test cases, not as Octavius's export runner. |
| Recordly renderer/exporter | `src/lib/exporter/{modernVideoExporter,modernFrameRenderer,frameRenderer,videoExporter,audioEncoder,audioTimelineProcessor,audioRoutingEngine,annotationRenderer,captionRenderer,streamingDecodePipeline,...}.ts` | Contains Recordly's own frame renderer, mux/encoding and audio processing. `modernFrameRenderer.ts` and `modernVideoExporter.ts` are each >1,000 lines. Treat as reference for parity, not a parallel final export implementation. |
| Tests | `src/components/video-editor/videoPlayback/*.test.ts`, `src/components/video-editor/*.test.ts`, `src/lib/exporter/*.test.ts`, `src/hooks/*.test.ts` | Includes tests for zoom animation/transform, cursor follow/sway/scale, telemetry, layout, playback and export; port behavior-focused cases where compatible. |
| Assets | `src/assets/cursors/**`, relevant annotation/background/wallpaper/font assets, package resources | Build a complete asset list and per-asset provenance review. Do not assume the package covers every bundled third-party asset. |

**Line-count warning from this checkout:** See the source inventory's line-count note. New files and files changed by migration must be ≤400 lines after the change. The existing repo-wide set of oversized legacy files is not implicitly refactored wholesale by this feature; any oversized file required as a direct integration point must be split first, with its existing public API preserved and tests added.

### 3.2 Octavius: authoritative integration points

Octavius root/package scripts use pnpm. The editor is in `apps/editor-ui`; the desktop shell and Tauri commands are in `apps/desktop/src-tauri`; the TypeScript project model and native engine are in `rust/engine`; export contracts/evaluation/renderer live in `rust/export`.

| Concern | Existing Octavius source | Implication for migration |
|---|---|---|
| Editor entry/composition | `apps/editor-ui/src/features/editor/editor.tsx`, `layout/editor-areas.tsx`, `layout/sidebar-panels.tsx`, `panel-visibility-context.tsx` | Add a dedicated Recordly workspace/panel entry and components, not a second editor shell. The existing `PanelVisibility` has a finite list; adding a Recordly panel is a deliberate UI contract change, not a silent state side channel. |
| Canonical project/clip model | `apps/editor-ui/src/features/editor/engine/engine-core/types.ts` | `Project` already owns clips/tracks/assets/effects/keyframes. A `Clip` includes timeline `display` and source `trim` in milliseconds, `transform`, open `details`, `appliedEffects`, and keyframe references. Store serializable Recordly metadata in a validated/versioned namespace attached to the screen-recording clip or standard timeline objects. |
| Native project model | `rust/engine/crates/octavius-core/src/model.rs` | Rust mirrors the TS model; `Clip.details` and effect params are JSON values, so a typed subsystem contract can be added without inventing a parallel project type. JSON contract changes still require round-trip fixtures. |
| Command/undo path | `apps/editor-ui/src/features/editor/engine/commands.ts`, `bridge/dispatch-facade.ts`, `rust/engine/crates/octavius-core/src/reducer/**` | Use existing editor commands (`addClip`, `updateDetails`, `updateTransform`, effect/keyframe commands) or a focused additive command if the reducer needs validation. Batch multi-object user actions through the existing batch dispatcher so one action gives one coherent undo entry. |
| Keyframes | `apps/editor-ui/src/features/editor/engine/keyframe-engine.ts`, `rust/engine/crates/octavius-core/src/keyframes/**`, `rust/export/crates/protocol/src/snapshot.rs` | Existing keyframes are canonical timeline/editing data with named properties and interpolation/handles. Map basic transform animation to standard keyframes, but retain high-level camera regions for semantics such as cursor-follow and zoom easing that cannot be represented by simple scalar tracks alone. |
| Media ingestion | `apps/editor-ui/src/features/editor/bridge/native-media-client.ts`, `apps/desktop/src-tauri/src/commands/media.rs`, `apps/desktop/src-tauri/src/app.rs` | `nativeMediaClient` calls Tauri commands such as `octavius_import_media`; use this for recorded-file import and asset registration. It is already injectable/testable and defines the expected bridge style. |
| Timeline | `apps/editor-ui/src/features/editor/timeline/**` | This remains the only timeline/playhead. The Recordly region overlay can draw zoom-region/cursor spans against existing timeline coordinates and dispatch changes to source clip metadata, without its own clock/zoom/scroll state. |
| Shared evaluation | `apps/editor-ui/src/features/editor/render/shared/evaluation-input.ts`, `feature-registry.ts`, `evaluated-scene.ts`, `render-instruction.ts`, `compile-scene.ts` | The `EvaluationInput` already carries clips/details/effects/keyframes; `FeaturePlugin` is registered by clip type. Extend this shared layer with typed Recordly evaluation data rather than relying on UI state or a preview-only React effect. |
| Export snapshot | `apps/editor-ui/src/features/editor/render/export/types.ts`, `snapshot.ts` | `ExportClip.details` is already carried into the frozen export snapshot and passed into canonical rendering. This is a direct persistence-to-export bridge for Recordly metadata; ensure normalization does not strip its namespace. |
| Rust live preview | `apps/desktop/src-tauri/src/commands/{playback,preview,dispatch}.rs`, `rust/engine/crates/octavius-playback/src/scene/projection.rs`, `rust/engine/crates/octavius-playback/**` | Native playback maps the project model into the `ner` evaluation/render system; current type mapping supports video, audio, image, text, captions, shapes, overlays, color mattes, adjustments and motion graphics. Recordly effects must flow through this projection and renderer. |
| Rust export | `rust/export/crates/protocol/src/snapshot.rs`, `rust/export/crates/evaluation/src/**`, `rust/export/crates/renderer/src/**`, `rust/export/crates/gpu/src/**`, `apps/desktop/src-tauri/src/commands/export.rs` | Export consumes a versioned snapshot and renders frames via the existing Rust pipeline. Add the same camera/cursor semantics here; no Recordly exporter should be responsible for final output. |
| Tauri command registration | `apps/desktop/src-tauri/src/commands/mod.rs`, `apps/desktop/src-tauri/src/app.rs` | New recording commands must be declared/re-exported through the command module and explicitly added to `tauri::generate_handler!` in `app.rs`. |
| Existing tests | `apps/editor-ui/tests/*.test.ts`, `apps/editor-ui/src/features/editor/**` tests and Rust crate tests | Add contract/golden tests at TS model/evaluator, TypeScript snapshot, Rust deserialize/evaluator, native preview and export boundaries; keep test coverage focused on parity and native bridge errors. |

**Verified type-contract detail:** TypeScript `Clip.details` is `Record<string, unknown>` and Rust Clip details are JSON-backed. `ExportClip.details` is also included in the snapshot. `AppliedEffect` already carries `{ id, kind, params, enabled }`. Export snapshot version is currently `2`; do not bump it just because a new optional nested `details.recordly` field is added. Bump a version only if the outer serialized contract becomes incompatible, and write fixtures for old projects.

**Dependency difference:** Recordly has Pixi.js/Pixi filters, CaptureKit, `uiohook-napi`, and Electron-specific platform helpers. Octavius's `apps/editor-ui/package.json` does not list Pixi or CaptureKit. Do not add these just to make copied preview code compile; use Octavius's existing renderer, and explicitly evaluate any native capture dependency for Tauri, OS support, licensing, binary packaging and maintenance first.

### 3.3 Source-to-source execution traces

These traces explain why a “copy the editor folder” migration would introduce conflicting state, clocks and renderers.

**Recordly editing path (observed code organization):**

1. `src/components/video-editor/VideoEditor.tsx` composes the editor and wires `useTimelineState`, `useAppearanceState`, project state, preview refs and editing controller.
2. `hooks/useTimelineEditingController.ts` composes the independent command hooks (`useCursorTelemetry`, `useTimelineProjection`, `useAudioRegionCommands`, `useCaptionCommands`, `useClipRegionCommands`, `useZoomRegionCommands`, `useAnnotationRegionCommands`) and connects them to Recordly's own timeline/playback refs.
3. `useTimelineState.ts` stores separate arrays for zoom/trim/clip/speed/annotation/audio/caption regions and selection identifiers. `useProjectState.ts`/`projectPersistence.ts` serialize the Recordly-specific state under `EditorProjectData { version, projectId?, videoPath, editor }`.
4. `VideoPlayback.tsx` reads the project/timeline/appearance state and invokes the `videoPlayback/` camera/cursor/effect logic; its Pixi composition owns Recordly-specific output layout and overlays.
5. `export/buildExportRenderOptions.ts` assembles a second options object including clip/trim/speed regions, wallpaper, zoom motion blur tuning, crop, webcam, annotations, captions, zoom regions, cursor telemetry/style and animation controls. `export/useExportRunner.ts` then drives Recordly's exporter and Electron finalization path.
6. Recording and source choice flow into Electron handlers via `electron/preload.ts` and `electron/ipc/register/**`, including platform-specific handlers and telemetry. Thus editor state, preview, capture and export are coupled through Electron APIs and Recordly's own project model.

**Required Octavius replacement path:**

1. UI uses existing clip selection and `engineStore`/project access to read a canonical `Clip`.
2. Feature controls dispatch through `engine/commands.ts` and `bridge/dispatch-facade.ts`; the canonical clip's `details.recordly` (plus standard native clip/effect/keyframe objects) is the only persisted feature state.
3. Tauri recording commands return a completed capture result. `native-recording-client.ts` passes it into `recording-ingest.ts`, which calls `nativeMediaClient.importMedia` and then normal Octavius clip insertion commands.
4. `render/shared/evaluation-input.ts` already exposes clip `details`, `appliedEffects`, display/trim and keyframes to the common evaluator. The Recordly adapter evaluates those values for the requested source timestamp and adds renderer-neutral state/instructions.
5. Octavius native playback projects the Rust project via `rust/engine/crates/octavius-playback/src/scene/projection.rs`. The same validated feature data must be recognized by the native evaluator, so the live Rust preview does not depend on React preview state.
6. `render/export/snapshot.ts:createExportSnapshot()` freezes the canonical project into an `ExportSnapshot`. `apps/desktop/src-tauri/src/commands/export.rs:octavius_export_start` and the Rust export protocol/evaluation/renderer consume that snapshot. Recordly effects must be in the snapshot and supported in the Rust frame evaluator/renderer before they are considered done.

**Current Recordly data semantics to preserve:**

- `ZoomRegion` is `{ id, startMs, endMs, depth: 1 | 2 | 3 | 4 | 5 | 6, focus: { cx, cy }, mode?: "auto" | "manual" }`.
- `CursorTelemetryPoint` uses `timeMs`, normalized `cx`/`cy`, optional pressure, interaction types (`move`, `click`, `double-click`, `right-click`, `middle-click`, `mouseup`) and a cursor type (arrow, text, pointer, crosshair, hand/resize/etc.). Do not rename/drop the source schema until a well-tested adapter exists.
- `CursorVisualSettings` includes style/size/smoothing/motion blur/click bounce/duration/click effect/color/scale/opacity/duration/sway. Defaults are part of behavior parity, not incidental styling.
- Zoom defaults include depth, in/out/connected-zoom durations and overlap/gap, easing (`recordly`, `glide`, `smooth`, `snappy`, `linear`), motion blur tuning and spring/smoothing settings. The default values in `types.ts` must be inventoried and tested rather than guessed.
- `WebcamOverlaySettings` includes source path, time offset, mirroring, crop, corner/preset/custom position, dimensions/size, zoom reaction, roundness, shadow, margin and optional source-time visible ranges. A new integration should usually materialize the webcam as a separate standard Octavius clip, using these fields to initialize its transform/crop rather than keeping an uneditable hidden overlay path.
- `ClipRegion` includes timeline start/end, `sourceStartMs`, source min/max, speed and mute state. It explicitly documents that source time differs from timeline start after speed/splitting/trimming. This is a high-priority test case for the new time map.
- `AnnotationRegion` includes its time range, type/content, position/size/style, z-order/track index and optional figure/blur data. `CaptionCue` and `CaptionCueWord` carry per-word time ranges; preserve word timing if converting to native caption clips.
- `ProjectEditorState` is wider than just zoom settings: it includes trim/clip/speed/audio/annotation/caption regions; wallpaper, blur/shadow, crop/padding/aspect ratio, audio-source-track settings; cursor/camera springs; connected zoom controls; webcam and caption settings. Migration inventory must map every field to a canonical native structure or document a reason for exclusion.

## 4. Behavior reference and scope gate

The migration is driven by observed Recordly behavior and its published settings, presets and defaults. Octavius's own architecture, naming, components and assets are used throughout; the reference application is never embedded, launched or imported.

Before migrating a feature:

1. Identify the observable behavior, defaults and edge cases it must reproduce.
2. Map every field to an Octavius-native structure or record why it is excluded.
3. Keep Octavius's project, timeline, playhead, render snapshot and export as the only authorities.

## 5. Feature migration matrix

The following matrix is based on code paths and types observed in the repositories. “Verify during inventory” means the exact controls/edge cases must be reconciled against source behavior and tests before implementation. Feature parity means behavior, persistence, preview and export parity—not necessarily identical internal implementation.

| Feature group | Recordly sources / dependencies | Octavius destination | Strategy | Required verification / acceptance |
|---|---|---|---|---|
| Screen/source selection | `src/components/launch/SourceSelector*`, `src/components/capture-picker/**`, `electron/ipc/register/sources.ts`, `electron/ipc/register/capturePicker.ts` | `recordly/ui/source-picker.tsx`; Tauri `commands/recording.rs`; native recording client | **Adapt** UI and source model; rebuild source enumeration on Tauri APIs/platform helpers | Display/window/area sources are selectable where OS allows; cancel/denial returns a typed outcome, not an unhandled rejection; selected source ID remains valid at start time. |
| Start/countdown/HUD/pause/resume/stop | `src/components/launch/{CountdownOverlay,RecordingControls,HudWindow,...}`, `electron/ipc/register/recording.ts`, `electron/ipc/state.ts` | `recordly/ui/recording-controls.tsx`, `recordly/capture/recording-controller.ts`; Rust recording command + events | **Adapt/reimplement platform shell** | Correct finite-state transitions; idempotent stop/cancel; hot-unplug/window-close cleanup; no dangling streams/processes/event listeners. |
| macOS recording | `electron/ipc/recording/mac.ts`, related native helpers, `scripts/build-*` | Tauri/Rust platform adapter `apps/desktop/src-tauri/src/recording/platform/macos.rs` (proposed) | **Reimplement/adapt after dependency + permission audit** | Permission flow, capture start/stop, source dimensions/frame rate, output closure, telemetry timestamps; package signing/entitlements checked on a real Mac. |
| Windows recording | `electron/ipc/recording/windows.ts`, native capture helpers/GPU helper builds | `apps/desktop/src-tauri/src/recording/platform/windows.rs` (proposed) | **Reimplement/adapt** | Window/display/area capture; correct DPI/monitor coordinate mapping; release resources; test mixed DPI and multiple monitors. |
| Linux/browser fallback | `src/hooks/browserScreenCapture.ts`, `src/hooks/useScreenRecorder.ts`, capture helpers | `recordly/capture/browser-capture.ts` and Tauri/browser fallback only if supported by product matrix | **Adapt; feature detect** | Explicit fallback capability matrix; permissions/cancel/error semantics; no claiming native parity on unsupported platforms. |
| Cursor telemetry collection | `electron/ipc/register/recording.ts`, `electron/ipc/recording/*`, `videoPlayback/cursorLoopTelemetry.ts` | Rust capture telemetry events + `recordly/model/cursor-telemetry.ts` | **Adapt** | Sample timestamps share capture media clock; event gaps are handled; normalize coordinates against actual captured region and DPI; serialize stably. |
| Recording media import | `electron/ipc/recording/importRecording.ts`, project lifecycle/save actions | `nativeMediaClient.importMedia`, `recordly/adapters/recording-ingest.ts` | **Reuse Octavius media ingest; adapt metadata association** | Output is registered in Octavius asset store and a native video clip can be created; no extra Recordly project/asset directory is required. |
| Project/session persistence | `projectPersistence.ts`, `useProjectSnapshotModel.ts`, lifecycle/save actions | versioned `details.recordly` on source clip; Octavius `Project` save/load | **Adapt** | Save/reopen round-trip preserves zoom regions, telemetry, appearance, annotations/settings, cursor asset references; older projects with no namespace work unchanged. |
| Zoom region create/edit/delete | `types.ts`, `useZoomRegionCommands.ts`, `zoomRegionUtils.ts`, timeline model | `recordly/camera/zoom-regions.ts`, clip `details.recordly.camera.regions`, synchronized timeline overlay | **Port/adapt algorithm + controls** | Stable IDs; valid ordered non-negative ranges; trims/moves/ripple/time remapping are correct; selected playhead previews the right region. |
| Camera focus and zoom target | `sceneMotion.ts`, `focusUtils.ts`, `zoomTransform.ts` | `recordly/camera/camera-evaluator.ts`; shared scene evaluator; Rust evaluation module | **Adapt algorithm; parity implementation required** | Deterministic output for a time sample; same viewport/focus/scale in TS test harness and Rust frame renderer; safe output outside region boundaries. |
| Auto camera / cursor-follow | `cursorFollowCamera.ts`, `motionSmoothing.ts`, cursor telemetry | shared Recordly camera evaluator and Rust equivalent | **Port/adapt** | Stable smoothing independent of frame sampling; no dependence on React render cadence; seeking backwards/forward gives same result. |
| Easing/interpolation | `types.ts`, `zoomTransform.ts`, `zoomAnimation.test.ts` | `recordly/model/easing.ts`; map supported standard tracks to Octavius keyframes | **Reuse/adapt pure math** | Cover each easing mode/endpoints, invalid values, zero-duration regions, and frame-rate-independent samples. |
| Cursor display/style/assets | `cursorRenderer.ts`, `cursorScale.ts`, `cursorSway.ts`, `uploadedCursorAssets.ts`, `src/assets/cursors/**` | `recordly/cursor/cursor-evaluator.ts`, renderer asset registry and Octavius render instructions | **Split/reimplement renderer** | All supported cursor states/assets exist or have explicitly documented replacements; correct hotspot, normalized location, scale, opacity, rotation, visibility; no asset path breaks in export. |
| Click/ripple/spotlight/echo | cursor telemetry and `cursorRenderer.ts`; `types.ts` defines click effects | `recordly/cursor/click-effects.ts`; canonical effect/render instruction | **Adapt** | Click animation is time deterministic and seekable; click position and lifetime persist; preview/export parity at event start, peak and end. |
| Background/wallpaper/blur/shadow | `VideoPlayback.tsx`, `SettingsPanel.tsx`, appearance state/types, export option builder | `details.recordly.appearance` + shared scene/evaluation/render pipeline | **Adapt into typed renderer-neutral properties** | Canvas layout/blur/shadow is evaluated identically in preview and export; supported source dimensions and output sizes are respected. |
| Border/padding/crop/rounded frame | Recordly types/settings/`VideoPlayback.tsx`/export options | map native crop/transform where semantics match; retain typed presentation params when needed | **Adapt** | Correct content bounds/alpha/clipping; transforms compose in a documented order; no double crop or overflow at edges. |
| Motion blur / zoom blur | Recordly `VideoPlayback.tsx`, Pixi filters and export renderer | Octavius effect registry + renderer-native implementation; evaluate native/GPU support | **Reimplement selectively** | Exact visual parity or documented accepted tolerance; filter disabled path has no cost; deterministic frame export and cancellation. Do not copy Pixi filters into the native renderer without a renderer decision. |
| Annotations: text/shape/image/callout | Recordly annotation types, annotation commands/renderers, panel controls | standard Octavius text/shape/image/overlay clips where possible; native blur annotation modeled as mask/effect if supported | **Map to native objects; adapt specialized controls** | Annotation positioning follows screen-recording source coordinate system; clip timing/editing behaves like standard timeline clips; any unsupported annotation type called out in UI and matrix. |
| Blur/redaction annotation | Recordly annotation renderer/types | shared crop/mask/effect contract and native renderer | **Requires verification; adapt/reimplement** | Redacted pixels are hidden in exported frames, not merely in UI overlay; transform/seek/frame edges tested; source never accidentally appears uncovered during transitions. |
| Captions/word-level emphasis | `types.ts`, auto-caption logic and caption renderer/export config | Octavius caption clips + existing caption evaluation/rendering; import generated cues as native data | **Reuse Octavius caption pipeline; adapt editor controls** | Word timestamps, emphasis/style/font/layout and cue timing persist; no duplicated caption exporter; export frame matches preview. |
| Audio capture / microphone / system audio | native recording IPC, platform adapters, audio/sequence helpers | Tauri capture pipeline and canonical audio clips/assets | **Adapt/reimplement by OS** | Correct source/track selection; timestamps/clock drift, sample rate/channel handling; cancellation cleans native resources; sync verified after long recording. |
| Audio-region editing / fades / volume | `useAudioRegionCommands.ts`, Recordly audio timeline processors | standard Octavius audio clips and keyframes/effects | **Map to native timeline model** | Move/trim/fade/volume/mute use existing editing commands and are encoded in standard export snapshot. No parallel audio region timeline. |
| Webcam overlay/sequence | `sequenceWebcam.ts`, webcam settings/types, preview code | separate synchronized native video overlay clip plus capture session linkage | **Adapt** | Webcam start offset, source size, crop, position and stop state persist; clip can be edited independently on Octavius timeline; audio routing explicit. |
| Speed/trim/cut/clip regions | Recordly types and region commands | Octavius `display`/`trim`, speed/time-remap support, standard clip operations | **Map where possible; verify time-remap limitations** | Source time = trim + timeline time mapping under speed, reverse if supported, nested trims and ripple operations. Retain semantics when native mapping exists; never silently drop. |
| Transitions between screen-recorded content/overlays | Recordly transition/zoom motion concepts | Octavius transition registry and native transition evaluator | **Map/extend existing transition model** | Boundary order and animation range match preview/export; no Recordly transition timeline. |
| Presets and defaults | Recordly types/default exports, settings state, preset files/assets | `recordly/presets/**` with schema and version | **Adapt after asset inventory** | Every supported preset is enumerated, versioned, validated and usable; unknown preset version yields a safe warning/product error, not invalid renderer input. |
| Undo/redo | Recordly editor history/controllers | Octavius batch dispatch and command history | **Integrate into Octavius history** | One logical UI action = one undo entry; undo/redo restores region/camera/cursor and timeline state atomically. |
| Independent Recordly timeline | `timeline/**` | no destination | **Exclude** | Only Octavius timeline/playhead/scroll geometry remains authoritative. Region overlay is a visualization/edit interaction over the Octavius timeline, not a new timeline engine. |
| Recordly exporter/muxer/project output | `lib/exporter/**`, `export/useExportRunner.ts`, `electron/ipc/register/export.ts` | no destination | **Exclude as pipeline; use as parity reference** | Every migrated effect is visible in Octavius's export snapshot and rendered by the Octavius export path. |

## 6. Proposed target architecture

### 6.1 High-level flow

```text
Record / Import
    │
    ├── Tauri Recording Commands ── capture file + telemetry + audio/webcam metadata
    │
    └── Octavius Native Media Ingest ── asset registration / probe / hash
                         │
                         ▼
              Canonical Octavius Video Clip
              + versioned details.recordly
              + normal Octavius audio/caption/overlay clips as applicable
                         │
                         ├── Octavius timeline and existing command/undo layer
                         │       └── Recordly region overlay reads/writes clip metadata
                         │
                         ▼
             Shared TypeScript scene evaluation
                         │
              renderer-neutral camera/cursor/appearance instructions
                         │
             ┌───────────┴────────────┐
             ▼                        ▼
     Octavius live preview      ExportSnapshot v2 → Rust export evaluator/renderer
             │                        │
             └───────────┬────────────┘
                         ▼
              Same project/time semantics
              and parity acceptance suite
```

### 6.2 Ownership boundaries

| Concern | Owner after integration |
|---|---|
| Project save/load/versioning | Octavius project persistence and Rust mirror |
| Asset storage, content identity, probes/thumbnails | Octavius native media system |
| Timeline, global playhead, clip selection, snapping, trimming, ripple, transport | Octavius |
| Recordly-specific recording lifecycle | New Tauri capture domain under Octavius |
| Screen-recording-specific camera/cursor/appearance settings | Versioned per-source-clip metadata and standard Octavius effects/keyframes where appropriate |
| Timeline interaction/undo | Octavius timeline command/undo layer |
| Live evaluation/preview | Octavius existing evaluation and native preview/render pipeline |
| Final render/export/mux | Octavius existing export workflow |
| Reusable cursor/annotation media | Octavius asset references, with original provenance tracked |

### 6.3 Data contract: proposed versioned clip metadata

Use a namespaced object on the canonical source video clip's existing `details` field. This is a proposed typed contract; it must be normalized, runtime-validated and tested before use. Do not store duplicated clip-level state in a React store, a separate JSON project file, or a private Recordly `ProjectEditorState`.

```ts
// Proposed: features/editor/recordly/model/recordly-clip-data.ts
export interface RecordlyClipDataV1 {
  schemaVersion: 1;
  capture?: {
    sourceKind: "display" | "window" | "area" | "imported";
    captureWidth: number;
    captureHeight: number;
    captureFps?: number;
    coordinateSpace: "captured-frame-normalized";
    cursorTelemetryAssetId?: string;
    captureClockOriginMs?: number;
  };
  camera: {
    enabled: boolean;
    regions: Array<{
      id: string;
      startMs: number;       // clip-local/source presentation time, ms
      endMs: number;
      focus: { cx: number; cy: number }; // normalized 0..1
      depth: number;         // validated to the migrated supported range
      mode: "auto" | "manual";
      easing: string;        // resolved against a versioned allowlist
    }>;
    followCursor: boolean;
    motionSmoothing: Record<string, number | boolean>;
  };
  cursor: {
    enabled: boolean;
    styleId: string;
    scale: number;
    swayEnabled: boolean;
    clickEffect: "none" | "spotlight" | "ripple" | "echo";
    telemetry: Array<{
      timeMs: number;
      cx: number;           // source contract uses normalized center x
      cy: number;           // source contract uses normalized center y
      interactionType?: "move" | "click" | "double-click" | "right-click" | "middle-click" | "mouseup";
      cursorType?: "arrow" | "text" | "pointer" | "crosshair" | "open-hand" | "closed-hand" | "resize-ew" | "resize-ns" | "not-allowed";
    }>;
  };
  appearance?: Record<string, unknown>; // phase-1 concrete schema must replace this loose placeholder
  annotations?: Array<Record<string, unknown>>; // migrate to native clips when independently timed/placed
  presetIds?: string[];
}
```

This sketch intentionally illustrates the namespace/version boundary, **not** the final schema. The implementation must replace loose `Record<string, unknown>` sections with explicit domain types and Zod/Rust validation before merging. It must preserve all actually supported Recordly fields, not only the examples above. Consider large telemetry volume: if inline JSON makes project/save/export snapshots too large, store an immutable telemetry payload as a project asset and reference its asset ID from the clip, with deterministic loading and integrity checks. Do not use absolute file paths as the only identity for telemetry/assets.

### 6.4 Time, coordinate and edit rules

- All Octavius `Clip.display`/`Clip.trim` times are milliseconds. Recordly regions are currently represented in millisecond-like ranges (`startMs`/`endMs`); verify every source time unit rather than assuming all telemetry is in ms.
- Define one authoritative mapping from Octavius timeline time to the source media clock. At minimum, use the canonical clip display offset and trim offset. If speed/time-remap applies, camera and cursor sampling must use the same remap as the source video decoder. A region is not allowed to drift merely because the clip was moved, trimmed or sped up.
- Keep source capture coordinates normalized to the actual captured frame, not the whole desktop display, then transform to the frame/viewport at render time. Document crop, rotation, scaling, device-pixel-ratio and multi-monitor handling.
- Timeline regions are local to the source screen-recording clip. The region editor should display them aligned to the current Octavius timeline ruler and selection. It derives pixel positions from existing timeline geometry and reads playhead from Octavius—no secondary timeline clock.
- Editing region times and changing `display`/`trim` must be atomic where the operation affects both. For ripple/move/trim, define explicit semantics and unit tests; don't hand-wave that all region offsets “will just follow.”
- Standard transform properties should use Octavius's canonical keyframe system when the exact semantics match. High-level camera regions/cursor-follow remain source metadata that the evaluator samples, because they encode intent and depend on telemetry rather than only scalar transform values.
- Use deterministic frame-index/time sampling, not `requestAnimationFrame` deltas or React render frequency, for both live scene evaluation and export. Seeking must reproduce the same result as rendering continuously to the same timestamp.

### 6.5 Rendering/evaluation contract

1. The editor command layer writes validated state to the canonical clip.
2. `LiveEvaluationInput` and the export snapshot input expose that same clip `details`/`appliedEffects` to the common evaluator.
3. A focused Recordly evaluator converts high-level camera regions, cursor telemetry, click effects and appearance settings into renderer-neutral evaluated output.
4. The scene evaluator returns per-frame camera transform/crop, overlays and effect parameters. The TS/browser preview can consume these in the existing renderer abstraction.
5. The native preview/evaluation path in Rust mirrors the same semantics. Do not require the Rust preview to read React component state or an in-memory browser object.
6. `ExportSnapshot` carries all required metadata/asset references. Rust native preview already projects `Clip.details` through `canonical_details()` into the `ner` snapshot, and native preview imports `ner_evaluation::EvaluationEngine`. The preferred proposal is one deterministic `ner-evaluation` Recordly post-processing/evaluation module used by both live native preview and export, not separate Rust implementations in `octavius-playback` and export.
7. If existing `EvaluatedClip` transform/shape/image/effect contracts can express camera transforms and cursor/click overlays, use them. If they cannot, add an explicit renderer-neutral Recordly overlay contract to the small `rust/export/crates/evaluation/src/types/frame.rs` file and implement drawing in a separated renderer submodule. Do not force a cursor into an unrelated media type just to avoid a renderer change.
8. Unsupported fields fail validation at project load/command boundaries with a controlled error/result; they must not silently disappear in export.

The insertion point for the shared Rust evaluator should be verified with a one-frame baseline test before changes. `rust/export/crates/evaluation/src/lib.rs` is 260 lines and orchestrates clip evaluation, transitions and sorting; it is a suitable candidate for a small Recordly hook without making it an oversized module. The TypeScript feature registry is also a useful extension point, but a new `FeaturePlugin` alone will **not** guarantee Rust-native parity.

## 7. Proposed folder and file structure

Use the current `features/editor` and Tauri/Rust domain layout. Keep modules domain-focused and keep every new or materially modified source file at **400 lines or fewer**. The plan deliberately does not propose copying Recordly's oversized files into Octavius.

```text
apps/editor-ui/src/features/editor/
  recordly/
    index.ts
    model/
      recordly-clip-data.ts
      recordly-schema.ts
      recording-session.ts
      cursor-telemetry.ts
      zoom-region.ts
      appearance-settings.ts
      preset-schema.ts
    adapters/
      recording-ingest.ts
      recordly-time-map.ts
      recordly-project-normalizer.ts
      native-recording-events.ts
    commands/
      recordly-clip-commands.ts
      zoom-region-commands.ts
      recordly-appearance-commands.ts
      cursor-commands.ts
      annotation-commands.ts
    camera/
      easing.ts
      zoom-region-sampler.ts
      camera-evaluator.ts
      cursor-follow.ts
      motion-smoothing.ts
    cursor/
      cursor-evaluator.ts
      click-effects.ts
      cursor-asset-registry.ts
    render/
      recordly-evaluated-data.ts
      recordly-scene-feature.ts
      recordly-render-instructions.ts
    capture/
      recording-controller.ts
      recording-capabilities.ts
      recording-state-machine.ts
    ui/
      recordly-panel.tsx
      recording-controls.tsx
      source-picker.tsx
      camera-controls.tsx
      cursor-controls.tsx
      appearance-controls.tsx
      annotation-controls.tsx
      recordly-region-overlay.tsx
      recordly-preset-picker.tsx
    __tests__/
      recordly-schema.test.ts
      recordly-time-map.test.ts
      camera-evaluator.test.ts
      cursor-evaluator.test.ts
      recordly-commands.test.ts

apps/editor-ui/src/features/editor/bridge/
  native-recording-client.ts

apps/desktop/src-tauri/src/
  commands/
    recording.rs
    mod.rs                         # minimal registration only
  recording/
    mod.rs
    session.rs
    source_discovery.rs
    telemetry.rs
    platform/
      mod.rs
      macos.rs
      windows.rs
      linux.rs                      # only if supported

rust/engine/crates/octavius-core/src/
  recordly.rs                      # typed schema validation/helpers if engine crate owns it
  lib.rs / module declaration       # minimal registration only

rust/engine/crates/octavius-playback/src/
  scene/projection.rs              # likely no change: canonical_details already carries details

rust/export/crates/evaluation/src/
  recordly.rs                       # shared native preview + export evaluation hook
  recordly/
    camera.rs
    cursor.rs
    appearance.rs
  lib.rs                            # small module registration/hook (currently 260 lines)
rust/export/crates/evaluation/src/types/
  frame.rs                          # add a typed overlay output only if standard evaluated clips cannot express it
rust/export/crates/renderer/src/
  recordly.rs                       # optional specialized renderer path
  pipeline/                         # refactor from oversized pipeline.rs first if a new renderer hook is required
rust/export/crates/protocol/src/
  snapshot.rs                       # only if existing JSON details cannot carry the contract

apps/editor-ui/tests/
  recordly-project-roundtrip.test.ts
  recordly-preview-export-parity.test.ts
  recordly-recording-bridge.test.ts

rust/.../tests or #[cfg(test)] modules
  recordly_schema_tests.rs
  recordly_scene_parity_tests.rs
```

**Naming note:** The internal code module may be named `recordly` for migration traceability; the shipped UI uses neutral labels such as "Screen Recording".

**Do not create** `recordly/timeline/`, `recordly/player/`, `recordly/exporter/`, `recordly/project/` as authoritative subsystems. The only timeline UI addition is a region overlay; the only project storage is Octavius project state; the only final export is Octavius export.

## 8. File-by-file implementation plan

Every path below is a proposed change. New source files must stay at or below 400 lines. For existing oversized integration files, keep edits surgical and do not add feature implementation logic there. If a required integration edit targets a source file already over 400 lines, split/refactor that module to ≤400 lines per resulting source file before adding feature logic. Do not leave an oversized file as a touched exception.

### 8.1 TypeScript domain and persistence

| Path | Action | Responsibility and implementation |
|---|---|---|
| `recordly/model/recordly-clip-data.ts` | **Create** | Explicit interfaces for capture metadata, zoom regions, cursor events, appearance values, presets, annotations and schema version. Use branded/validated milliseconds if project conventions permit. No UI or renderer code. |
| `recordly/model/recordly-schema.ts` | **Create** | Parse/validate/normalize `details.recordly`. Reject non-finite timestamps/coordinates, sort or reject unordered regions per chosen behavior, clamp supported numeric ranges, and preserve unknown future version only through a deliberate compatibility policy. Export safe defaults for old clips with no namespace. Use existing installed validation library if compatible; avoid another dependency unless needed. |
| `recordly/model/recording-session.ts` | **Create** | Discriminated capture lifecycle (`idle`, `requesting`, `capturing`, `paused`, `stopping`, `completed`, `cancelled`, `failed`). Keep runtime-only process handles/streams out of serialized project data. |
| `recordly/model/cursor-telemetry.ts` | **Create** | Typed telemetry source and event format; validates normalized x/y, timestamps, event types and stable ordering. If telemetry is an asset, define asset metadata/reference here. |
| `recordly/model/zoom-region.ts` | **Create** | Stable region contract, validation constraints, region ordering and immutable update helpers. No React dependencies. |
| `recordly/model/appearance-settings.ts` | **Create** | Concrete fields for background, wallpaper, blur, shadow, border, crop, padding, zoom/motion-blur settings and cursor style. Replace vague values with enums/unions after source inventory. |
| `recordly/model/preset-schema.ts` | **Create** | Versioned preset definitions/defaults. Store IDs/parameters, not hidden mutable references to editor state. Asset references go through Octavius asset identity. |
| `recordly/adapters/recordly-project-normalizer.ts` | **Create** | Normalize old/missing metadata to schema v1 and migrate old values only at import/load boundaries. Must be pure and idempotent. It does not introduce a standalone project file. |
| `recordly/adapters/recordly-time-map.ts` | **Create** | Map timeline time ↔ source time using clip display, trim, speed/time-remap and frame rate. Read actual native time-remap contract before coding. Include boundary handling and inverse mapping only where mathematically valid. |
| `recordly/adapters/recording-ingest.ts` | **Create** | Takes the completed Tauri recording result, imports media with `nativeMediaClient.importMedia`, links telemetry/capture metadata and creates a normal Octavius video clip via the existing command/dispatch path. Must not write assets directly to an alternate Recordly library. |
| `recordly/commands/recordly-clip-commands.ts` | **Create** | Focused commands for initializing/updating the versioned clip namespace. Prefer existing `updateDetails` or current clip commands and route through `dispatchEditorCommand`/batch facade; add no private Zustand/React source of truth. |
| `recordly/commands/zoom-region-commands.ts` | **Create** | Create/update/delete regions atomically, with validation and timeline semantics. A range edit must not mutate selected unrelated clip data. Each complete user gesture should result in one undo operation. |
| `recordly/commands/recordly-appearance-commands.ts` | **Create** | Typed appearance changes; map standard transform/crop/effect fields to existing Octavius structures when semantics match. Use the custom namespace only for fields that are genuinely Recordly-specific. |
| `recordly/commands/cursor-commands.ts` | **Create** | Cursor display/style/click-effect settings and telemetry asset references. Do not duplicate event samples in both a project asset and clip details. |
| `recordly/commands/annotation-commands.ts` | **Create** | Converts independently timed/placed annotations into native text/image/shape/overlay clips wherever possible; only specialized blur/redaction stays in typed Recordly effect data if native masks cannot express it. |
| `bridge/native-recording-client.ts` | **Create** | Injected typed Tauri client following `native-media-client.ts`: command strings, result union, nullable/off-shell behavior and propagated rejection contract. It wraps commands only; no view state or capture algorithm. |

### 8.2 Camera, cursor and shared evaluation

| Path | Action | Responsibility and implementation |
|---|---|---|
| `recordly/camera/easing.ts` | **Create** | Pure easing functions for every source-supported interpolation mode. Verify legal reuse. Explicitly test endpoints, time=0, end boundary, invalid values and numeric finiteness. |
| `recordly/camera/zoom-region-sampler.ts` | **Create** | Select active/overlapping regions, resolve region precedence and sample normalized progress using absolute source/clip-local time. Handle adjacent/zero-duration/overlapping regions by an explicit policy verified against Recordly. |
| `recordly/camera/cursor-follow.ts` | **Create** | Pure function for camera target derived from cursor telemetry and supported margins/focus bounds. Inputs include frame size and time; output has normalized coordinates/scale. |
| `recordly/camera/motion-smoothing.ts` | **Create** | Deterministic time-based smoothing independent of render call frequency. Do not implement stateful “last frame” behavior that yields different results when seeking. |
| `recordly/camera/camera-evaluator.ts` | **Create** | Produces a camera frame state (viewport transform/crop/focus) for a selected source clip and source time. Unit-test it without React, Pixi or GPU. |
| `recordly/cursor/cursor-evaluator.ts` | **Create** | Samples cursor location/type/visibility from telemetry and computes scale/sway/hotspot data. Pure evaluated data, not draw calls. |
| `recordly/cursor/click-effects.ts` | **Create** | Calculates ripple/spotlight/echo progress at a requested timestamp so seek and export are reproducible. |
| `recordly/cursor/cursor-asset-registry.ts` | **Create** | Resolves approved cursor asset IDs to packaged resources. It must have deterministic fallback behavior and must not fetch arbitrary network URLs during export. |
| `recordly/render/recordly-evaluated-data.ts` | **Create** | Renderer-neutral interfaces shared by preview/snapshot output: camera state, cursor overlay and presentation overlays. Avoid Pixi objects/DOM references here. |
| `recordly/render/recordly-scene-feature.ts` | **Create** | Adapts validated Recordly clip details into the existing shared evaluation layer. Register only after tests prove registry initialization is stable and no circular import is introduced. |
| `recordly/render/recordly-render-instructions.ts` | **Create** | Produces renderer-neutral instructions or evaluated scene extensions. Use existing render-instruction conventions. This module must not own a separate playback clock or render loop. |
| `render/shared/evaluation-input.ts` | **Modify minimally** | Only if an explicit Recordly field is needed in `EvaluableClip`; `details` already flows through this interface, so likely no contract change is needed. |
| `render/shared/feature-registry.ts` | **Modify minimally** | Register feature after ensuring feature initialization is deterministic and no duplicate registration occurs. Keep implementation in the new subsystem module. |
| `render/shared/evaluated-scene.ts` / `render-instruction.ts` | **Modify only if needed** | Add the smallest renderer-neutral camera/overlay field or instruction union only if it cannot be modeled through existing effect/media instructions. Keep types under focused modules where possible. |
| `render/export/snapshot.ts` | **Prefer no modification** | At present `createExportSnapshot()` copies/canonicalizes clip `details` into `ExportClip`, and `ExportClip.details` is declared in `render/export/types.ts`. Verify the new namespace survives fixtures first. This file is 485 lines, so if a change is genuinely required, split snapshot construction into focused modules and bring each touched source file to ≤400 lines before adding Recordly logic. |

### 8.3 UI, timeline and editor integration

| Path | Action | Responsibility and implementation |
|---|---|---|
| `recordly/ui/recordly-panel.tsx` | **Create** | Main dedicated screen-recording edit panel/workspace. Composes small settings groups. It receives selected canonical clip and issues Octavius commands; no own project, timeline or transport state. |
| `recordly/ui/recording-controls.tsx` | **Create** | Start/pause/resume/stop/cancel controls from the recording state machine; expose errors/permissions as user-facing states, not console logs. |
| `recordly/ui/source-picker.tsx` | **Create** | Displays capabilities returned by Tauri; maintains only ephemeral picker interaction state. Handle empty list/permission denial/cancel and revalidate source before recording. |
| `recordly/ui/camera-controls.tsx` | **Create** | Edit zoom regions, focus, zoom depth/easing and follow behavior using typed commands. Controls read values from selected clip. |
| `recordly/ui/cursor-controls.tsx` | **Create** | Select cursor style, scale, click effect and sway. Asset availability is filtered by the packaging manifest. |
| `recordly/ui/appearance-controls.tsx` | **Create** | Background/wallpaper/frame/shadow/blur/padding/crop controls. Split subpanels if any file approaches 350 lines. |
| `recordly/ui/annotation-controls.tsx` | **Create** | Add/edit selected annotation as a native clip or specialized effect according to the matrix. Do not copy a second annotation timeline. |
| `recordly/ui/recordly-region-overlay.tsx` | **Create** | Draw zoom/camera region controls over the existing Octavius timeline coordinates. It reads existing scroll, zoom scale, ruler and playhead; pointer interactions dispatch normal commands. No independent timeline editor model, playback clock, zoom scale, or undo store. |
| `recordly/ui/recordly-preset-picker.tsx` | **Create** | Applies validated preset values using the same command/batch path. The selected preset is an operation, not a runtime dependency. |
| `layout/editor-areas.tsx` | **Modify minimally** | Insert the existing timeline-connected region overlay or expose the dedicated workspace via existing editor composition. Do not import all Recordly controls here. |
| `layout/sidebar-panels.tsx` | **Modify minimally** | Add a small panel entry/component host if that is the current product UX. Keep effect controls separate unless design decision intentionally uses them as one tab. |
| `panel-visibility-context.tsx` | **Modify only if needed** | If a new panel must be toggleable, extend `PanelVisibility` and its defaults/types in this one place; make corresponding nav/toggle changes explicit. Do not create another visibility context. |
| Existing `editor.tsx` | **Avoid or minimal wiring only** | It is 364 lines in this checkout, close to the cap; import a small panel integration entry rather than embedding logic. Keep it ≤400 lines. |
| `timeline/**` | **Minimal integration only** | Reuse native timeline drag/selection/time-scale and clip commands. Do not bring in Recordly timeline hooks/model/row layouts. If the region overlay needs a hook, create it under `recordly/ui/` or a small existing timeline extension module. |

### 8.4 Tauri capture and native runtime

| Path | Action | Responsibility and implementation |
|---|---|---|
| `apps/desktop/src-tauri/src/commands/recording.rs` | **Create** | Tauri command entry points: capability query, source list, start, pause, resume, stop, cancel, and state query as required by product behavior. Keep each handler thin; call `crate::recording` service and return typed serializable results. |
| `apps/desktop/src-tauri/src/commands/mod.rs` | **Modify minimally** | Declare/re-export the recording commands following the existing module pattern. No platform capture logic here. |
| `apps/desktop/src-tauri/src/app.rs` | **Modify minimally** | Add command names to `tauri::generate_handler!`; no capture functionality here. |
| `apps/desktop/src-tauri/src/recording/mod.rs` | **Create** | Recording service façade and module declarations. Owns a guarded session state and dispatches platform implementation. |
| `recording/session.rs` | **Create** | Idempotent lifecycle, session identifiers, cancellation, output temp path management and resource cleanup. Ensure failed stop does not leave a “capturing” session. |
| `recording/source_discovery.rs` | **Create** | Normalized display/window/area source identity and metadata, with platform-specific differences hidden behind an enum. Do not use unstable display names as sole identity. |
| `recording/telemetry.rs` | **Create** | Captures timestamped cursor/click coordinates with the source media clock and normalized captured-frame coordinate contract. Write telemetry atomically or via project asset ingestion. |
| `recording/platform/mod.rs` | **Create** | Common platform trait/capability types; no OS-specific code in common module. |
| `recording/platform/macos.rs` | **Create if supported** | Tauri-compatible ScreenCaptureKit/native implementation; permission/entitlement contracts, stream cleanup and output-finalization semantics. |
| `recording/platform/windows.rs` | **Create if supported** | Tauri-compatible screen/window capture implementation, per-monitor DPI and cursor conversion; validate external native binaries before packaging. |
| `recording/platform/linux.rs` | **Create only if supported** | Explicit implementation or explicit unsupported capability result; do not claim parity by falling through to a browser recorder. |
| `bridge/native-recording-client.ts` | **Create** | Uses `invokeNative` in the same style as `native-media-client.ts`; maps nullable off-shell values and propagates command errors. Use typed command names/args and test injection. |
| `recordly/capture/recording-controller.ts` | **Create** | UI-facing controller coordinating source selection → recording state → completed file import; calls client and ingestor, not low-level Tauri commands from components. |
| `recordly/capture/recording-capabilities.ts` | **Create** | Normalized capabilities for sources/platform/audio/webcam/pause/resume; feature-gate controls. |
| `recordly/capture/recording-state-machine.ts` | **Create** | Pure transition rules and user-visible failure mapping; test illegal transitions and double clicks. |

### 8.5 Rust playback/export contracts and tests

| Path | Action | Responsibility and implementation |
|---|---|---|
| `rust/engine/crates/octavius-core/src/recordly.rs` | **Create if core needs native validation helpers** | Define mirror typed serde structs/enums for the namespaced JSON contract or validated conversion helpers. Avoid expanding the already-large `model.rs` with all feature fields. |
| `rust/engine/crates/octavius-core/src/lib.rs` | **Modify minimally** | Register the module if needed; keep JSON model compatibility fixtures. Existing `Clip.details` JSON shape may allow extension without changing the canonical `Clip` struct. |
| `rust/engine/crates/octavius-playback/src/scene/projection.rs` | **Prefer no modification** | Its `canonical_details()` already copies clip JSON details into the snapshot consumed by `ner_evaluation`; prove that in a fixture. This file is 682 lines. If later changes are needed, refactor its projection helpers into focused submodules and get all changed source files to ≤400 lines before adding new behavior. |
| `rust/export/crates/protocol/src/recordly.rs` | **Create only if needed** | Shared typed serialization helpers for the metadata namespace. Existing snapshot clip details are already JSON-backed; do not alter outer snapshot schema unless code/tests prove it necessary. |
| `rust/export/crates/protocol/src/snapshot.rs` | **Prefer no modification** | `ExportClip.details` is already JSON-backed. Preserve snapshot version 2 unless a true breaking wire contract change is unavoidable; if changed, define defaults/compatibility and fixtures first. |
| `rust/export/crates/evaluation/src/recordly.rs` and `src/recordly/{camera,cursor,appearance}.rs` | **Create** | Single deterministic Rust evaluation module shared by native preview and final export; keep each file ≤400 lines, ideally much smaller. Call it from the existing evaluation orchestration after the base clips are evaluated and at the correct stage relative to transitions/z-order. |
| `rust/export/crates/evaluation/src/lib.rs` | **Modify minimally** | Current file is 260 lines; add only a small hook and module registration, with the implementation in the new module. Do not add all Recordly math here. |
| `rust/export/crates/evaluation/src/types/frame.rs` | **Modify only if needed** | Current file is 179 lines. Add a typed per-frame Recordly overlay output only if the existing `EvaluatedClip`/shape/image/effect instructions cannot express the behavior. |
| `rust/export/crates/renderer/src/recordly.rs` | **Create if needed** | Draw/composite specialized cursor or motion effects using the existing renderer abstraction. No separate render loop, player, GPU context, or export orchestration. |
| `rust/export/crates/renderer/src/pipeline.rs` | **Refactor before touching, only if necessary** | Current file is 1,310 lines. If the new overlay cannot be routed through an existing ≤400-line renderer extension point, decompose the pipeline into `pipeline/` modules, keep each source module ≤400 lines and preserve its public API via re-exports before adding Recordly drawing logic. This prerequisite deserves its own small, parity-tested change. |
| `apps/editor-ui/tests/recordly-project-roundtrip.test.ts` | **Create** | Save/load schema, absent namespace, v1 values, telemetry asset refs, unknown-field/version policy and old-project fixture coverage. |
| `apps/editor-ui/tests/recordly-preview-export-parity.test.ts` | **Create** | Golden frames at region boundaries, clicks, overlapping regions, trims and speed changes; check TypeScript evaluated output and export snapshot. |
| `apps/editor-ui/tests/recordly-recording-bridge.test.ts` | **Create** | Injected native client tests for off-shell/null, source cancel, OS permission denial, start failure, stop failure and idempotent cleanup. |
| Rust playback/export tests | **Create** | Deserialize same golden fixtures and compare camera/cursor samples and resulting renderer instruction parameters; add an end-to-end tiny fixture rendered at boundary frames. |

### 8.6 Files explicitly not to transplant

- `Recordly-main/src/components/video-editor/TimelineEditor.tsx` or `timeline/**` as a second timeline.
- `Recordly-main/src/components/video-editor/VideoPlayback.tsx` as a separate player/compositor.
- `Recordly-main/src/components/video-editor/SettingsPanel.tsx` as one giant UI component.
- `Recordly-main/src/components/video-editor/projectPersistence.ts` as the project persistence owner.
- `Recordly-main/src/lib/exporter/**` as an export pipeline.
- `Recordly-main/electron/main.ts`, `electron/preload.ts`, `electron/ipc/**` as an IPC layer.
- Recordly's `package.json`, `vite.config.ts`, electron-builder config, release scripts and platform build scripts as Octavius build configuration.
- Any Recordly generated binary, CUDA/NVIDIA helper, bundled runtime model, icon, font or cursor asset until its origin, platform support and necessity are audited.

## 9. Representative code contracts

These are **illustrative proposed interfaces**, not claims that these APIs already exist. Final naming must conform to the exact engine public exports after tracing them during implementation.

### 9.1 Typed metadata access

```ts
// Proposed helper; the only storage remains the canonical Clip.details.
export function readRecordlyClipData(
  details: Record<string, unknown>,
): RecordlyClipDataV1 | null {
  const raw = details.recordly;
  if (raw === undefined) return null; // normal non-Recordly clip
  return recordlyClipDataSchema.parse(raw);
}

export function writeRecordlyClipData(
  details: Record<string, unknown>,
  next: RecordlyClipDataV1,
): Record<string, unknown> {
  const valid = recordlyClipDataSchema.parse(next);
  return { ...details, recordly: valid };
}
```

The command handler obtains the canonical clip via the existing editor selection/store access pattern, calculates a new immutable `details` object, then dispatches the existing `updateDetails` command. It must not silently overwrite unrelated `details` fields. Multi-clip annotation or audio insertion should use the existing batch dispatch API so one user operation is reversible.

### 9.2 Deterministic evaluator boundary

```ts
// Proposed pure contract shared by preview and export adapters.
export interface RecordlyFrameInput {
  readonly data: RecordlyClipDataV1;
  readonly sourceTimeMs: number;
  readonly frameWidth: number;
  readonly frameHeight: number;
  readonly fps: number;
}

export interface RecordlyFrameState {
  readonly camera: {
    readonly centerX: number;
    readonly centerY: number;
    readonly scale: number;
    readonly crop?: { top: number; right: number; bottom: number; left: number };
  };
  readonly cursor: null | {
    readonly cx: number;
    readonly cy: number;
    readonly styleId: string;
    readonly scale: number;
    readonly rotation: number;
  };
  readonly clickEffects: readonly {
    readonly kind: string;
    readonly x: number;
    readonly y: number;
    readonly progress: number;
  }[];
}

export function evaluateRecordlyFrame(input: RecordlyFrameInput): RecordlyFrameState;
```

The TypeScript and Rust implementations need shared input fixtures and agreed numeric tolerance. The function must not query the browser clock, run an animation frame, mutate previous-frame state, or depend on a currently mounted component.

### 9.3 Recording bridge result contract

```ts
// Proposed wire result: concrete fields finalized after platform audit.
export type RecordingCommandResult<T> =
  | { status: "ok"; value: T }
  | { status: "cancelled" }
  | { status: "unsupported"; reasonCode: string }
  | { status: "permission-denied"; platformCode?: string }
  | { status: "error"; code: string; message: string };
```

The actual client should fit the existing `NativeInvoke`/`invokeNative` conventions and Tauri's serialized return shape. It should avoid `console.log` for normal lifecycle/diagnostics. Errors should propagate to a typed controller and be displayed once through the existing user-facing error/toast pattern; native errors may be recorded in structured diagnostics only if the existing telemetry policy requires it.

## 10. Compatibility and project-data contracts

### 10.1 Persistence

- The canonical source clip is still an Octavius `Clip` with `assetId`, `display`, `trim`, `transform`, `details`, `appliedEffects`, and keyframe links.
- The nested custom object must have `schemaVersion` and an explicit normalizer. On old projects with no `details.recordly`, render ordinary video behavior with zero Recordly effects.
- New project data is saved through existing Octavius project save/load and native mirror; do not create `.recordly` sidecar project files. External telemetry bytes may be stored as an Octavius asset, then referenced by stable asset ID and included or resolved consistently by preview/export.
- Every relative or absolute asset/path reference must have a defined relink policy. Don't serialize transient webview object URLs or temporary recording paths as durable identity.
- Unknown future schema versions must follow one policy: either read-only-with-visible-warning or explicitly migrate if safe. Do not silently reset the user's custom settings to defaults.
- Validate with exact JSON fixtures that TypeScript → native Rust → TypeScript round-trips preserve supported fields; Rust `serde` field naming is camelCase at the model boundary where configured.

### 10.2 Native timeline semantics

- Screen recording video is an ordinary canonical video clip, not a special Recordly-only timeline item.
- Independent audio, webcam, caption and annotation elements should be native clips on existing tracks if that accurately preserves their independent edit semantics.
- Camera regions and cursor telemetry are metadata/effect instructions associated with the video clip, rendered at the source time mapped from Octavius playhead.
- A custom region overlay can represent editable zoom regions on the main timeline. It is not a second timeline: the Octavius ruler, zoom scale, scroll offsets, selected clip, playhead, snapping and edit commands are authoritative.
- Use native command validation/undo. Avoid direct state mutation and avoid a Recordly-only history stack.

### 10.3 Rendering and export parity

- Same project state and same timeline time must produce the same camera/cursor positions in live preview and exported frames.
- The same evaluator version and easing semantics should run for both TS and Rust paths. Where exact pixel equality cannot be guaranteed across different rasterizers, compare numeric scene outputs and document a small visual tolerance with golden-frame tests.
- Cursor/annotation assets must be available to offline export. No dependence on a dev server URL or temporary object URL.
- Captions and audio must use the existing Octavius audio/caption timeline and export handling; avoid double-rendering a feature once in a baked overlay and again in the native timeline.
- Export should use immutable snapshot data. Edits that occur after export starts must not mutate the running snapshot. Cancellation/retry semantics remain owned by the existing Octavius exporter.

## 11. Implementation phases and gates

### Phase 0 — Source inventory and parity baselines

1. Complete Recordly feature inventory including all settings controls, preset files, cursor/annotation assets, native helpers, and third-party notices.
2. Build a feature → source file → dependency → test inventory; record actual supported features rather than assuming every mentioned option is active.
3. In Octavius, identify the exact active live preview path and exact native export data path for a normal video clip; produce a baseline scene/snapshot test before modifying anything.
4. Choose a small set of representative Recordly baseline cases: no zoom, zoom-in, zoom-out, cursor follow, three click effects, background/frame effects, annotation, captions, audio and webcam where supported.

**Gate:** Baseline Octavius playback/export fixture passes.

### Phase 1 — Domain contract and round-trip persistence

1. Create versioned TypeScript schema/types, normalizer and asset-reference policy.
2. Define exact source/timeline clock and normalized coordinate contracts.
3. Confirm `details` survives TS project persistence, Rust project serialization, export snapshot write and Rust snapshot read.
4. Add fixture tests for old projects and new metadata.

**Gate:** Existing project fixtures remain unchanged; new metadata round-trips; no renderer yet depends on raw unvalidated objects.

### Phase 2 — Pure algorithms and TS tests

1. Extract/author easing, region sampling, camera evaluation, cursor telemetry sampling and click-effect progress as pure functions.
2. Port/adapt tests for zoom interpolation, cursor follow and motion smoothing.
3. Avoid importing Pixi, React, Electron or native modules in model/evaluator files.
4. Resolve overlaps, zero-length regions, missing cursor samples, out-of-bounds coordinates, time remap and seek-backward semantics.

**Gate:** Pure functions pass unit/property tests and produce deterministic outputs for fixed timestamps.

### Phase 3 — Octavius commands and UI

1. Add commands for updating the source clip's Recordly namespace using existing editor dispatch and undo.
2. Add the dedicated panel with small controls and a region overlay anchored to Octavius timeline geometry.
3. Map ordinary annotation/audio/webcam/caption objects to native clip types and track operations.
4. Add approved presets/assets and implement missing assets only after licensing approval.

**Gate:** All edits are reflected in canonical project state, survive save/reopen and undo/redo, and require no private playhead/timeline state.

### Phase 4 — Native capture and ingest

1. Implement capability/source discovery and permissions on target platforms.
2. Add a typed Tauri session state machine for start/pause/resume/stop/cancel.
3. Capture to a temporary session path; finalization closes mux/streams before reporting completion.
4. Persist telemetry and other sidecar metadata atomically or ingest them as Octavius assets; clean up temp files on failure/cancel.
5. Import the result through Octavius media ingestion, attach metadata, add a native video clip and optional audio/webcam clips.
6. Test OS permission denial, source disappearing, disk full, application close, double stop, failed mux/finalization, zero-byte output and cancel.

**Gate:** Supported platform capture works without Electron; resources are closed on all paths; recording appears as a normal Octavius project asset/clip.

### Phase 5 — TypeScript preview integration

1. Integrate the Recordly evaluator into shared scene evaluation at the correct video-frame/sample point.
2. Apply camera transform before composing cursor/click overlays; document the exact transform order with crop/rotation/background/border effects.
3. Route all appearance properties through existing renderer-neutral scene/effect instructions.
4. Verify cursor/overlay ordering, annotations, captions, audio and webcam composition. Keep output independent of React redraw frequency.

**Gate:** Timeline seek and live playback use the same evaluated state; no preview-only effects are accepted as done.

### Phase 6 — Rust native preview and export parity

1. Define a Rust serde type/reader for the same metadata contract.
2. Implement equivalent pure camera/cursor evaluation with fixtures shared from TypeScript.
3. Add output to the Rust playback projection/native evaluated frame path and the Rust export evaluator/renderer.
4. Ensure the ExportSnapshot passes metadata and assets to native export; keep version 2 if the outer contract remains backward-compatible.
5. Test frame boundary, trim, speed, overlaps, click effects, backgrounds, masks/redaction, captions, audio synchronization and cancellation.

**Gate:** Same frozen snapshot/time results in equivalent camera/cursor scene outputs; exported MP4 includes every applicable effect. No alternative Recordly exporter is used.

### Phase 7 — Feature parity and performance pass

1. Compare all controls/defaults/presets against the source inventory.
2. Measure capture overhead, UI update cost, evaluator cost per frame, cursor asset texture overhead and export performance on a representative 30–60 second recording.
3. Cache immutable/decoded assets; do not cache dynamic frame results without a full invalidation key (clip revision, time/source clock, settings, asset revision).
4. Test high-density telemetry, long recordings, multi-monitor/high-DPI captures, variable frame rate and missing telemetry segments.
5. Remove temporary scaffolding and any unused dependency; prohibit debug logs in hot paths.

**Gate:** Feature matrix either passes or has a consciously approved exception; no regression in unrelated Octavius editing/export tests.

### Phase 8 — Final acceptance and release preparation

1. Perform manual acceptance scenarios from Section 13 and end-to-end save/reopen/export checks.
2. Run TypeScript typecheck/tests, Biome checks in the touched scope, Rust formatting/tests/clippy and supported Tauri builds.
3. Re-run asset inventory and package verification for each supported OS.
4. Verify every new/modified source file is ≤400 lines and all registration points are documented.
5. Publish a final parity matrix: complete, adapted, unsupported by platform, or intentionally excluded (with reason).

## 12. Risk and conflict register

| Risk | Severity | Prevention/detection | Resolution path |
|---|---|---|---|
| Electron IPC/native helpers are copied into Tauri | High | Prohibit `window.electronAPI`, `ipcMain`, `contextBridge`, Electron imports in new subsystem lint/review | Replace with Tauri commands plus a typed client; implement platform capture separately. |
| Separate timeline/clock is accidentally introduced | High | Architecture test/review: no own `playhead`, tick loop or project store; region UI must use Octavius ruler geometry | Remove independent model and route region edits to canonical clip commands. |
| Preview-only migration; export ignores camera/cursor | High | Require same metadata in `ExportSnapshot` and Rust golden frames before acceptance | Implement evaluation and native renderer path; block feature release until export test passes. |
| Source/timeline time mapping drifts after trim/speed/ripple | High | Central `recordly-time-map.ts`; property tests for forward/inverse mapping and boundary points | Fix mapping and region edit semantics; do not manually offset times in UI components. |
| Camera transform applied in wrong order vs crop/rotation | High | Scene-contract test cases for combinations; specify coordinate spaces | Adjust shared evaluator/renderer composition order and update golden fixtures. |
| Capture cursor coordinates wrong under high DPI/multi-monitor | High | Test normalized capture-frame coordinates, monitor origins, rotation and display scale | Use OS source geometry to normalize on capture, before persistence. |
| Camera output differs under seeking vs real-time playback | High | Pure deterministic sampler; golden tests seek in random order | Remove frame-history-dependent evaluation; derive state from absolute source time. |
| Duplicate state: metadata vs keyframes vs appearance UI | High | Field ownership table; only command layer writes canonical objects | Consolidate source of truth and migrate any duplicate values with explicit precedence. |
| Very large telemetry object inflates project snapshots/export | Medium/High | Benchmark telemetry volume; store immutable telemetry as canonical project asset if appropriate | Reference asset ID with deterministic loading and cleanup. |
| Pixi filter port adds unsupported dependency/visual divergence | High | Do not add Pixi by default; test renderer-neutral behavior and target GPU support | Reimplement selectively in Octavius renderer or approve a dependency only after parity/perf review. |
| Unsupported native capture API/platform | High | Explicit capability matrix and compile/package checks per OS | Implement a platform adapter or visibly disable feature on that platform. No false parity claims. |
| Media/capture lifecycle leaks temp files, streams or processes | High | Session state tests and cleanup-on-every-exit-path tests | Central session owner with idempotent stop/cancel and startup recovery cleanup. |
| Existing Octavius files already exceed 400 lines | Medium | Count changed/new files in CI; keep integration changes tiny | New source files ≤400; split touched modules only when necessary. Plan a separate legacy size-reduction effort for untouched existing over-limit files. |
| Unknown asset provenance | High | Asset manifest with origin/hash | Replace asset or remove it from migration until provenance is resolved. |
| Recordly preset references a renderer-only feature not implemented natively | Medium/High | Preset validation against supported evaluator versions | Mark unavailable with an explicit message or implement both preview/export before enabling the preset. |
| Tauri command errors become console spam or swallowed failures | Medium | Typed result contract, injected bridge tests and structured user-facing error mapping | Report once at UI boundary; no per-frame or normal-path console logs. |
| Existing projects regress due to parsing nested metadata | High | Old-project fixtures; absent namespace maps to “feature disabled” | Guard all parsing at boundary; never make ordinary clips require Recordly metadata. |

## 13. Test and manual acceptance plan

### 13.1 Automated tests required

**Model / persistence**
- Missing `details.recordly` behaves as ordinary video and never throws.
- Valid schema v1 parses/normalizes; invalid timestamps, NaN/Infinity, negative ranges, missing IDs, invalid enum values and out-of-range coordinates are rejected/normalized deliberately.
- TS project serialize → Rust project deserialize → reserialize preserves every supported field and asset ID.
- Export snapshot includes the metadata required by the evaluator and does not retain transient `File`, DOM, URL or native process objects.
- Older project fixtures and export snapshot v2 fixtures remain compatible.

**Time/region/camera**
- Region before/at/inside/at-end/after boundary; adjacent/overlapping/zero-duration regions.
- All source-supported easing modes at endpoints and fractional points.
- Forward and backward seeks to same time produce identical evaluated camera state.
- Clip move, trim-in, trim-out, ripple delete, speed/time-remap and source replacement keep region semantics consistent.
- Cursor-follow with no cursor sample, a long gap, edge-of-frame position, and a click near a region boundary.

**Cursor/appearance/annotations**
- Each cursor style/size/hotspot is resolved from a packaged asset; missing asset fallback is deterministic.
- Click effect sampled at event time, peak, and completion; disabled style does not emit overlay instructions.
- Background, blur, shadow, border, crop, transform and motion-blur combos have scene-evaluator fixtures.
- Redaction/blur annotations are tested as pixels in export, not only as data flags.

**Capture/bridge**
- Off-shell command returns the documented nullable/outcome value without issuing invalid IPC.
- User cancels source picker or permission prompt; UI returns to idle and does not show a false success.
- Start/start, stop/stop, cancel/stop, pause/pause, stop while paused and app-close during capture have deterministic outcomes.
- Native capture process failures, missing output, corrupt output, disk-full, lost source and mux failure return typed errors and clean temporary resources.
- Long capture checks clock drift for microphone/system audio/webcam and cursor telemetry.

**Rendering/export**
- Create golden fixtures for: base recording; zoom in/out; automatic cursor-follow; cursor hidden/visible; each click effect; background + border + crop; annotation/redaction; captions; audio; webcam; trim/speed; overlapping regions.
- Compare TypeScript evaluator output to Rust evaluator output at the same source time; compare final native export frames to approved golden images with documented tolerance.
- Cancel/retry export and save while an export is in progress; frozen snapshot remains immutable.
- All touched tests must pass, and existing native preview/export/timeline/transition tests remain green.

### 13.2 Manual end-to-end scenarios

1. Start a display/window/area recording on a supported OS, cancel once, then record, pause/resume and stop; confirm final recording can be imported.
2. Record cursor movement and multiple clicks; place the resulting video on the Octavius timeline, add zoom regions, choose a cursor style and click effect, and inspect at several seek positions.
3. Move/trim the recording, ripple-delete an earlier clip, alter playback speed if supported, save/reopen, and verify the focus/cursor animation remains aligned to the intended source events.
4. Add a separate caption, annotation, audio track and webcam overlay where supported. Trim and move each using the Octavius timeline, and confirm one shared playhead and coherent undo/redo.
5. Preview then export at least one case with overlapping camera regions, cursor effects, border/background and annotations. Compare representative frames at the same times; ensure no missing overlay/black frame/audio drift.
6. Open an ordinary non-Recordly video project and confirm no extra panel or render change unless the user opens the subsystem; old project data must remain editable.
7. Export after saving and then reopen the project; confirm the project remains editable, not flattened into a single rendered replacement clip.

## 14. Acceptance criteria / Definition of Done

The migration may be marked complete only when all criteria below are met:

- [ ] Phase 0 licensing and asset decisions are approved and recorded.
- [ ] Every relevant Recordly feature/control/preset/asset is inventoried and assigned: reuse, adapt, reimplement, exclude or blocked with a reason.
- [ ] Screen recording is available through Octavius's native workflow on each explicitly supported platform; capture capabilities are truthfully gated elsewhere.
- [ ] Recorded media is registered through Octavius asset ingestion and appears as a native video clip with stable metadata.
- [ ] Zoom/camera, cursor telemetry/styles/click effects, appearance settings and relevant presets persist through save/reopen.
- [ ] Annotations/captions/audio/webcam are native Octavius timeline content whenever their edit semantics are independent; no standalone Recordly timeline remains.
- [ ] All operations use one Octavius playhead, timeline, project state, undo/redo and command path.
- [ ] Existing Octavius preview and Rust-native preview evaluate the effects from canonical project/snapshot data.
- [ ] Octavius export reproduces the applicable effects, overlays, audio and timing. Preview-only success does not qualify.
- [ ] Same time samples are deterministic across seeking and export; source/timeline time and coordinates are documented and tested.
- [ ] Old Octavius projects open normally; missing or old Recordly metadata is safely handled.
- [ ] Recording sessions clean up streams/processes/listeners/temp artifacts on success, cancellation and failure.
- [ ] No unneeded duplicate dependency/exporter/project model has been added.
- [ ] All new and materially modified source files stay at or below 400 lines; existing giant files are not made into new feature monoliths.
- [ ] No new noisy `console.log`/debug output; errors are surfaced at the correct user-facing boundary and expected cancellation is not a stack trace.
- [ ] TypeScript, Rust, targeted Tauri build and manual end-to-end tests pass; unrelated Octavius timeline/render/export behavior is not regressed.
- [ ] A final migration matrix documents full parity, accepted differences and platform limitations.

## 15. Recommended first implementation PR sequence

Keep pull requests reviewable. Do not combine capture, schema, UI and renderer parity into one large change.

1. **PR 1 — Inventory + schema fixtures:** asset manifest, selected feature inventory, typed metadata contract, old/new JSON round-trip tests. No UI/capture code.
2. **PR 2 — Pure evaluators:** camera regions/easing/cursor/click-effect pure modules and parity fixtures. No native rendering changes yet.
3. **PR 3 — Canonical timeline commands + panel:** update clip metadata, native annotation/overlay mapping, undo/redo, region overlay, save/reopen.
4. **PR 4 — Tauri capture backend:** source discovery, session state machine, OS adapters, telemetry/audio output and typed client; test each supported OS.
5. **PR 5 — Shared TypeScript scene integration:** feature/scene instructions and preview behavior against existing transport.
6. **PR 6 — Rust native preview/export integration:** shared test fixtures, evaluation/renderer hooks, exported-frame parity. No release before this passes.
7. **PR 7 — Presets/assets/feature parity:** remaining appearance options, webcam/audio/captions and verified assets, with tests per feature group.
8. **PR 8 — Performance/acceptance/release:** benchmark, regression suite, line-count audit, package review and final matrix.

## 16. Open questions that must be resolved from code/platform testing (not guessed)

- Exact parity target for each screen-capture platform and whether Linux is in scope for the first release.
- Which Recordly capture outputs are separate streams (screen, system audio, microphone, webcam) versus already-muxed output on each OS.
- Exact coordinate/time units and sampling cadence for cursor telemetry and all region types.
- Whether all Recordly appearance options are active in current code, and which are preview-only today versus already implemented in Recordly export.
- Native export support and pixel-equivalent implementation route for motion blur/zoom blur and specialized redaction masks.
- Which cursor/background/font/annotation assets are original or third-party.
- Whether cursor telemetry is small enough for inline clip details or should be a content-addressed Octavius asset.
- Whether record/reopen should restore a dedicated editing workspace as well as metadata; this must be a UI preference, not a second project model.

These are investigation items, not blockers to producing the architecture plan; they are blockers to claiming feature parity for the affected functionality.

## 16A. Mandatory Scope-Preservation Rule

This rule overrides any later convenience, schedule pressure or partial-delivery instinct.

1. **Complete inventory first.** Every Recordly feature, option, algorithm, keyframe behaviour, preset, default value and bundled asset must be inventoried in `docs/20_SUBSYSTEM_SPECS/integration/recordly-feature-parity-matrix.md` before implementation work is declared done.
2. **No silent omission.** A feature may not be dropped, simplified, deferred or labelled "unsupported" without a row in the matrix naming the reason, the owner and the remaining work.
3. **Reuse → adapt → reimplement.** In that order. A mechanism that does not fit Octavius is adapted to a native equivalent, not deleted.
4. **Every feature is implemented, not excluded.** A capability is adapted to Octavius's architecture, never dropped.
5. **Completion definition.** A capability is complete only when it is editable, persists through save/reopen, stays synchronised with the Octavius timeline and playhead, previews correctly, and produces equivalent export frames.
6. **Acceptance taxonomy.** Every matrix row must be one of: **Implementation complete**, **Temporary blocker**, **Approved exception**, **Incomplete migration**. The migration may not be reported as complete while any in-scope row is a blocker or incomplete.
7. **No parallel authorities.** Recordly's project store, timeline, playback clock, compositor, exporter and Electron IPC must never be introduced. Octavius owns all of them.

## 17. Final recommendation

Build this as a **screen-recording domain module inside Octavius**, not as a migrated application. Start with a versioned per-clip data contract, then migrate pure camera/cursor logic, connect controls through native Octavius commands, add Tauri capture, and finally wire both the preview and Rust export evaluator. Let the existing Octavius project, timeline, playhead, render snapshot, and export pipeline remain the only authorities throughout.

The most important safeguard is the preview/export parity gate: every setting should be traceable from its UI command into canonical project data, from that data into a deterministic evaluation result, and from that result into both the live preview and the final export. Anything that does not complete that chain is not a finished migration.
