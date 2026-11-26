# R11 — Export (native, WS runtime, connector)

**Phase:** P9. **Duration honesty:** bounded 2-minute work-area export, not a full 4–5 h render.

## Native Tauri export

- `apps/editor-ui/src/features/editor/render/tauri-export-adapter.ts:118`
  `octavius_export_start`, `:188` `octavius_export_cancel`; router states no WS/handshake
  in Tauri (`:8`).
- Progress: `download-progress-modal.tsx:53` `octavius_export_save`; store
  `store/use-download-state.ts`.
- Navbar `Export` trigger, `Export settings`, MP4/JSON toggle, `Export` action
  (`navbar.tsx:565-657`). Off-shell → `NativeExportSetupModal`
  (`hooks/use-native-runtime.ts:167-189`).

Actions: export work area 03:58:00–04:00:00 (worst case density) via Tauri IPC; capture
progress events, native log, output file path, bytes, SHA-256, ffprobe of result; measure
throughput and peak memory. A second short export from a simpler region is the control.

## WS 9876 runtime path

- `hooks/use-native-runtime.ts:37-49` `?runtime_port` override else `ws://127.0.0.1:9876`;
  hello handshake `:56-96`; `DEFAULT_PORT` `render/shared/protocol.ts:167`; timeouts
  connect 3 s, handshake 5 s, package 120 s (`interchange/runtime-client.ts:33-35`).
- Dev command from modal: `cargo run -- --port 9876` (`native-export-setup-modal.tsx:268-271`).

Actions: hello handshake, `connector_package_submit`, `connector_bake_submit`, progress
frames; capture raw frames into `logs/09_ws_frames.log` with timestamps; record refusal
if absent (in Tauri lane a refusal is a finding, in web lane `Env`).

## Connector export (Premiere / DaVinci)

- File→Export menu: `Media… (Ctrl+M)`, disabled `Send to Adobe Media Encoder`,
  `Captions`, `EDL`, `OMF`, `AAF`, `Final Cut Pro XML`, enabled
  `Octavius → Premiere Pro…`, `Octavius → DaVinci Resolve…` (`menu-bar.tsx:344-355`).
- Modal `connector-export-modal.tsx:87-153`: `Export for {Premiere Pro|DaVinci Resolve}`,
  `Package ready`, `Export failed`, `Download ZIP`, `Close`, `Retry`; runtime path
  `connector_package_submit` / bake over WS.

Actions: both connectors; save ZIP to `07_RAW/<RUN>/exports/`; list contents and hash.
Do not claim Premiere/DaVinci import compatibility unless a real import is performed.

## Cancel / restart

Cancel mid-export; verify no partial invalid artifact is published; restart and complete.
Record native cancel logs and output hash chain at CK7.

## Not measured

Full 4–5 h export, 4K master render, and any competitor export benchmark are
**not measured** unless explicitly run; write that in the report.

## Evidence

`steps/P09-*.json`, `logs/09_renderer.console.log`, `logs/09_runtime.both.log`,
`logs/09_ws_frames.log`, `07_RAW/<RUN>/exports/*` + `.sha256`, `captures/P09-*.png`.
