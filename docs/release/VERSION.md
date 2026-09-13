# Octavius Studio Native — Version Information

| Field | Value |
|-------|-------|
| Product | Octavius Studio Native |
| Version | 0.2.0 (M0 — Native Bootstrap) |
| Channel | Preview / Developer |
| Target | Windows 10 22H2 + Windows 11 (x64) |
| Binary | `OctaviusStudio.exe` |
| Installer | `OctaviusStudio-0.2.0-windows-x64.msi` (WiX) + `OctaviusStudio-0.2.0-windows-x64.zip` (portable) |
| Rust toolchain | stable-x86_64-pc-windows-msvc (1.97) |
| Slint | 1.10 (backend-winit) |
| wgpu | 0.19 (shared with `ner-gpu`) |
| FFmpeg | Bundled `ffmpeg.exe` / `ffprobe.exe` next to exe — no `C:\ffmpeg` assumption |
| Project format | `.octproj` v2 (`SNAPSHOT_VERSION = 2`) |
| App data | `%LOCALAPPDATA%\OctaviusStudio\` |
| Build date | 2026-09-14 |
| Git | see `VERSION.txt` in dist/ |

## Version history

- 0.2.0 — M0 native bootstrap: workspace consolidation, durable app-data layout, content-addressed media, playback clock/scheduler, Slint shell, in-process export pipeline, file import via native dialogs. Reference: `Readme.md` deep-dive.
- 0.1.0 — `native-export-runtime` sidecar (browser bridge, WS 9876 / HTTP 9877) — retained for future web/mobile clients; local editing no longer uses it.

## Reproducible build

See `docs/release/BUILD.md`.
