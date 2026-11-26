# R09 — Source monitor, in/out, render in/out, auto cut

**Phase:** P7.

## Source monitor (NOT version control)

`panels/source-control-panel.tsx` is the Source monitor. Hooks:
- drop zone `data-media-drop-zone="source"` (`:634`), selector constant
  `SOURCE_DROP_SELECTOR` in `drag/pointer-media-drag.ts:10`.
- buttons `title="Set In Point (I)"`, `"Previous Frame (Left)"`,
  `"Play/Pause (Space)"`, `"Next Frame (Right)"`, `"Set Out Point (O)"`,
  `"Extract audio only"`, `"Extract video only"` (`:829-898`).
- console signals `[media-debug] source-video|source-audio <event>` (`:57-88`).
- independent `<video>`/`<audio>` with rAF In/Out loop (`:155-171,204-216`);
  keyboard i/o/Space/←/→ (`:574-608`).

Actions: drop M04 into source monitor; set in/out; frame step 20×; play/pause 10 cycles;
extract audio only and video only (capture output artifacts); verify loop stays inside
in/out; record `[media-debug]` events. Prior web-lane finding: double-click on a clip
did not mount `<video>` — re-check in Tauri lane before calling it a defect.

## Render Previews In-to-Out

- Menu rows `Render Previews In-to-Out` (shortcut `Enter`) and `Cancel Preview Render`
  dispatch `preview-render-in-to-out` / `preview-render-cancel` (`menu-bar.tsx:527-534`);
  same row in clip context menu.
- Status strip `timeline/preview-render-bar.tsx:40-49`: `ready #10b981`, `rendering #f59e0b`,
  canvas `title="Preview cache: X/Y frames ready"` / `"Preview cache disabled"` (`:141-145`);
  off-shell the strip draws zero height (`:16-17,:104`).
- Native commands `octavius_preview_render_set_enabled|generate|cancel|status|clear`
  (`bridge/native-preview-render-client.ts:112-128`); cache
  `octavius_cache_stats|clear|set_capacity|invalidate|tier` (`native-cache-client.ts:63-74`).
- Preview Performance panel `data-preview-performance-panel`, `role="alert"` on error,
  stage/resource tables, `octavius_preview_perf_snapshot|export|reset`,
  `octavius_system_telemetry` (`panels/preview-performance-panel.tsx:240-372`,
  `bridge/preview-perf-transport.ts:397-425`).

Actions: set work area 03:58:00–04:00:00 (worst case); render; capture cache state at
25/50/75/100%; cancel mid-render and verify no partial publication; clear; change
tier/capacity; export telemetry snapshot.

## Auto Cut Silence

- Panel buttons `Less Cuts`, `More Cuts`, `Keep`, `Remove`, `Transition`
  (`timeline/auto-cut-silence-panel.tsx:448-474`); native leg `engine/silence-native.ts`.
Run on A1 dialogue (M04/M25) with both settings; record cut counts and native vs fallback path.

## Evidence

`steps/P07-*.json`, `captures/P07-*.png`, `traces/P07-render.json`,
`logs/07_renderer.console.log`, `logs/07_runtime.both.log`,
`07_RAW/<RUN>/exports/source_audio_only.wav` etc.
