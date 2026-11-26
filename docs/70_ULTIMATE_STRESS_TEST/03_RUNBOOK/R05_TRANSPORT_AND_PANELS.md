# R05 — Transport, zoom, expansion, workspaces

**Phase:** P6.

## Transport

- Header: `Play (Space)`, `Pause (Space)`, `Previous Frame (Left Arrow)`,
  `Next Frame (Right Arrow)`, `.studio-timecode` (`timeline/header.tsx:734-795`).
- Program strip: `title="Step back 1 frame"`, `Play|Pause`, `Step forward 1 frame`,
  mute, `Slider min=0 max=200 step=1`, `formatTimecode` (`scene/preview-transport.tsx:226-349`).
- Preview quality: `role="group" aria-label="Preview quality"` with Perf 960 px,
  Balanced 1280 px (default), Quality 1920 px, Full 3840 px (`scene/preview-quality-control.tsx:28-31`, `player/preview-quality.ts:47-78`).
- Native transport commands expected in Tauri lane: `octavius_playback_play|pause|seek|step_frame|stop|set_rate|set_loop|get_transport|sync_from_store` (`player/native-transport-driver.ts:143-210`).

Actions: 60 s play/pause cycles; 100 frame steps; 40 ruler scrubs; rate changes;
quality changes at all four caps. Record timecode progression (must advance in Tauri
lane), ms per seek, long tasks, dropped frames, native ack latency.

**Prior finding to re-check, not assume:** web static lane froze timecode at
`00:00:10:00` with no `<video>`; if that reproduces in Tauri lane, file a P0.

## Panel expansion / compression

- Wrapper: `.studio-panel`, `data-expand-flight="active"`, portal `#panel-expansion-layer`,
  scrim `z-[9998] bg-black/40 backdrop-blur-[6px]`, close button
  `aria-label="Close expanded panel"` (`layout/resizable-panel-wrapper.tsx:68-167`).
- Floating ids: `sidepanel`, `timeline`, `scene`, `source`, `project` (`layout/editor-context.tsx:47-53`).
- Gate: reentrancy, `[data-no-panel-toggle]`, 400 ms grace, 8×8 min, reduced motion
  (`layout/use-panel-fullscreen-animation.ts:96-112`).
- Geometry: normal timeline `(404,568.8,871.2,331.2)`, expanded `(80,100,1440,700)` at 1600×900; 420 ms `cubic-bezier(0.16,1,0.3,1)`; close button `(1487,109,24,24)`; Escape collapses.

Actions: expand/collapse each of the 5 panels 3×; repeat at 100 ms / 390 ms / 410 ms
after previous collapse to probe the grace boundary; Escape close; measure rect flight
with `Animation.getTiming()` and CDP tracing, **not** wall-clock. Verify scrim opacity
and blur, `.panel-expand-group` reveal, staggered `LI` timing.

## Workspaces

Switch `color`, `audio`, `agenting`, large-screen edit, compact (`editor.tsx:267-395`)
with the 56-track timeline loaded. Capture mount/unmount cost and any errors.

## Evidence

`steps/P06-*.json`, `traces/P06-transport.json`, `traces/P06-expansion.json`,
`captures/P06-*.png`, `logs/06_renderer.console.log`.
