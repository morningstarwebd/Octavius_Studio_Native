# R03 — Import into media panel

**Phase:** P3. **Question:** does the media panel handle 48 real large files seamlessly?

## Selectors (verified in source)

- Project panel search: `input[placeholder="Search assets..."]` (`panels/project-panel.tsx:997`).
- Import media button: `button[title="Import media"]` (`:1004`).
- Hidden file inputs: `#file-input` (`components/uploads/uploads.tsx:108-129`),
  `#media-toolbar-file-input` (`media-toolbar.tsx:498-506`).
- List/grid: `button[title="List view"]`, `button[title="Grid view"]` (`:1018,:1021`).
- Media drop onto timeline: `[data-pointer-media-drag="active"]` overlay; drop handler
  `timeline.tsx:463-489` → `prepareMediaDrop` → `placeMediaDrop`.
- Native ingest failure string: `Native blob ingest is unavailable outside the desktop app.`

## Sub-runs

| ID | Action | Measure |
|---|---|---|
| P3-A | native picker import of one file (M04) | intent→thumbnail, intent→ready, native command log |
| P3-B | 48-file one-shot import (M01–M48) | total time, per-file ready, heap peak, DOM nodes, errors |
| P3-C | 10 repeated drops into already-loaded timeline | growth per drop, GC noise, lag spikes |
| P3-D | search + list/grid toggle after 48 assets | filter latency, DOM churn |

For each: capture `Performance.getMetrics` before/after, console events, long tasks,
native ingest command log lines, screenshots at t=0/t=ready/t=+60 s.

## Native vs fallback

- In Tauri lane, expect `octavius_pick_media`, `octavius_probe_media`,
  `octavius_import_media`, `octavius_ingest_blob_start/chunk/finish`
  (`bridge/native-media-client.ts:163-215`, `store/upload-store.ts:1100-1261`).
- If the failure string appears in the **Tauri** lane, that is a P1 defect.
- If it appears in web-fallback lane, it is `Env`, not a defect.

## Never

Do not bypass the UI by calling the store directly and then claim import works.
Do not treat a thumbnail from a detached `<video>` as proof of native ingest.

## Evidence

`steps/P03-*.json`, `captures/P03-*.png`, `traces/P03-import.json`,
`logs/03_renderer.console.log`, `logs/03_runtime.both.log`.
