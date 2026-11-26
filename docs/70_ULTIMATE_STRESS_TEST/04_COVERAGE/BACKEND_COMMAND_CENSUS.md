# Native command census

Every native command the editor can reach is listed here. During the run, fill
`Reached` (yes/no), `Lane` (TAURI/WEBFALLBACK), `Result`, and `Evidence`. Commands that
cannot be reached must state the gate. Do not assume a command works because it exists
in source.

| Area | Commands | Gate | Reached | Result | Evidence |
|---|---|---|---|---|---|
| Dispatch / authority | `octavius_dispatch`, `octavius_batch_begin/end/cancel` | native shell | | | |
| Media | `octavius_pick_media`, `octavius_probe_media`, `octavius_import_media`, `octavius_extract_audio`, `octavius_ingest_blob_start/chunk/finish` | native shell | | | |
| Transport | `octavius_playback_play/pause/seek/step_frame/stop/set_rate/set_loop/get_transport/sync_from_store` | native shell | | | |
| Audio | `octavius_audio_session_*`, `octavius_audio_waveform_bytes`, `octavius_audio_analyze`, `octavius_audio_diagnose` | native shell | | | |
| Preview | `octavius_preview_config`, `octavius_render_frame`, `octavius_preview_surface_status/attach/set_bounds/set_visible/geometry_proof/detach`, `octavius_preview_attach_stream` | native shell | | | |
| Preview perf | `octavius_preview_perf_snapshot/export/reset`, `octavius_system_telemetry`, `octavius_preview_render_set_enabled/generate/cancel/status/clear` | native shell | | | |
| Cache | `octavius_cache_stats/clear/set_capacity/invalidate/tier` | native shell | | | |
| Content | `octavius_clipboard_copy/paste`, `octavius_keyframe_add/update/remove/move`, `octavius_mask_add/update/remove`, `octavius_undo/redo` | native shell | | | |
| Masks | `octavius_track_mask`, `octavius_mask_track_sequence`, `octavius_mask_segment_frame`, `octavius_matte_stage_begin/append/finish/abort`, `octavius_matte_preview_sync` | native shell | | | |
| VCS | `octavius_vcs_*` (save/load/branch/merge/restore/history/graph/compare/export) | native shell **and** `VCS_ENABLED=false` | | | |
| Recording | `octavius_recording_capabilities/sources/audio_devices/start/pause/resume/stop/cancel/status/diagnostics` | native shell | | | |
| Project I/O | `octavius_pick_project_file`, `octavius_project_save/load/new/get/hydrate` | native shell | | | |
| Export | `octavius_export_start/cancel/save` | native shell | | | |
| WS runtime | hello, `connector_package_submit`, `connector_bake_submit` | WS 9876 | | | |
| Browser agent | `octavius_browser_*`, `octavius_web_search`, `octavius_research_extract` | native shell | | | |

## Recording format

For each reached command, the step record must include the exact command name,
request summary (no secrets), response or error, and elapsed ms. For native calls that
return `null` off-shell, record `not reached` with the `isNativeShell()` value — never
`Pass`.

## Source anchors

- `bridge/native-event-bridge.ts:62-81` — shell detection.
- `bridge/native-invoke.ts`, `bridge/dispatch-facade.ts:15,196-204` — dispatch.
- `bridge/native-content-driver.ts:186-299` — content/keyframe/mask commands.
- `bridge/native-vcs-client.ts:29,250-469` — VCS kill-switch and commands.
- `player/native-transport-driver.ts:143-210,585` — transport and off-shell no-op installer.
- `bridge/presentation-trace.ts:79`, `render/perf-probe.ts:25-27` — observability.
