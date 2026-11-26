# R07 — Keyframes, curves, masks

**Phase:** P5.

## Keyframes

- Property rows `data-kf-row={path}`, `aria-pressed`, `title="<label> — N keyframe(s)"` (`panels/keyframe-panel.tsx:313-338`).
- Nav: `aria-label="Previous keyframe"`, `"Add keyframe at playhead"`, `"Next keyframe"`, `"Delete keyframe"`, `"Open Keyframe Editor"` (`:365-412`); header `N animated` (`:420`).
- Strip editor toggled by `CustomEvent("timeline-keyframe-editor-toggle")`; controls `Zoom out`, `Zoom in`, `Fit clip animation`, `Close Keyframe Editor`, `Resize Keyframe Editor` (`keyframe-editor-strip.tsx:206-259`).
- Selected-keyframe detail `aria-label="Reset to default"|"Interpolation"|"Keyframe value"`, `data-keyframes-version` (`selected-keyframe-detail.tsx:208-264`).

Actions: create ≥400 keyframes across transform/opacity/volume/effect params; add/delete/navigate; open strip; change interpolation; measure store growth and render cost at 100/200/400 keys.

## Curves

- `role=tab` `Curve`; property `Select` placeholder `Select property` (`curves/graph/curve-tab.tsx:256-259`).
- Modes `Value|Velocity|Acceleration|All` (`:347-374`); handles `aria-label="Interior keyframe at Xms"`, `"Out handle for <prop> at Xms"`, `"In handle for …"` (`curve-graph.tsx:488-535`).
- `aria-label="Copy bezier"`, `"Paste bezier"`, checkbox `Apply to each pair`, footer `Reset/Revert/Apply` (`curve-tab.tsx:412-452`).
- Staging/batch: `curves/use-curve-staging.ts:78-290` calls `nativeContentRouter.batchBegin/End/Cancel(true)`.

Actions: ≥20 animated properties with ≥6 interior handles; all 4 modes; copy/paste bezier; apply-to-each-pair; reset/revert/apply. Record batch command logs and timing.

## Masks / rotoscope

- Panel: `.rotoscope-panel-handle`, title `Rotoscope`, `engine ready|engine unavailable`,
  close `aria-label="Close rotoscope panel"`, offline warning
  `Rotoscope engine unavailable in this browser.`, no-source text
  `Select a video clip on the timeline`, buttons `Auto Mask Frame`, `Auto Mask All Frames`,
  `Running on-device segmentation… no upload.`, overlay labels `Mask overlay|Cutout|Composite`,
  `frame N / total`, `Refine mask|Auto-mask` (`panels/rotoscope/rotoscope-panel.tsx:557-689`).
- Native matte staging: `octavius_matte_stage_begin/append/finish/abort`,
  `octavius_track_mask`, `octavius_mask_track_sequence`, `octavius_mask_segment_frame`
  (`rotoscope/bridge/matte-stage-client.ts:228-299`).
- Browser fallback worker: `rotoscope/browser/rotoscope.worker.ts` (MediaPipe).
- Preview hooks: `data-mask-overlay="true"`, `data-preview-drawing="true"`.

Actions: 12 masked clips; Auto Mask Frame and All Frames on 4 of them; attempt native
matte staging in Tauri lane, record fallback usage in web lane; track mask/matte commands;
measure per-frame cost and UI freeze.

## Evidence

`steps/P05-KF-*.json`, `steps/P05-CURVE-*.json`, `steps/P05-MASK-*.json`,
`traces/P05-keyframes.json`, `captures/P05-*.png`, `logs/06_renderer.console.log`,
`logs/06_runtime.both.log`.
