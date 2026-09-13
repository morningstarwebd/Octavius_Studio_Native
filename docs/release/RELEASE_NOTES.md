# Octavius Studio Native 0.2.0 — Release Notes

**Date:** 2026-09-14  
**Type:** Preview / Developer (M0 — Native Bootstrap)  
**Target:** Windows 10 22H2 / Windows 11 x64 (clean machine, no dev env required)

## What is this?

Octavius Studio Native is the **Windows-first native Rust port** of the web-based Octavius Studio editor. This 0.2.0 build is the first native bootstrap: the app is a **single integrated Rust binary** (`OctaviusStudio.exe`) with Slint UI + wgpu surfaces, reusing the existing `native-export-runtime` engine crates in-process.

Preview and export share the same `ner-evaluation` / `ner-renderer` / `ner-gpu` pipeline — no browser, no Next.js, no WebGL/WebCodecs/WebAudio, no localhost HTTP/WebSocket for local work.

## New in 0.2.0 (M0)

- **Workspace consolidation:** new `crates/octavius-*` (core, project, media, playback, app) + `apps/desktop` (Slint + wgpu), reusing 16 existing `ner-*` crates as libraries
- **Durable app data:** `%LOCALAPPDATA%\OctaviusStudio\` (projects, assets, proxies, thumbnails, waveforms, render cache, logs, settings) — never `%TEMP%`
- **Content-addressed media:** `asset://sha256:<hex>` identity, deduped `assets/<hex>` store, `registry.json` library, native file dialogs + drag-drop import
- **Native probing:** `ffprobe` JSON (bundled ffmpeg next to exe → PATH → pure-Rust fallback), no `C:\ffmpeg` hardcode
- **Editor core:** project model, commands, reducer, 120-step undo/redo, selectors, timeline math — port of `engine/`
- **Playback clock:** audio-master clock, loop marks, seek/frame-step, scheduler/scrub pipeline scaffolding
- **Slint shell:** native window, toolbar, project/media browser, program monitor + timeline placeholders (wgpu surfaces wiring in M3/M4), inspector tabs
- **In-process export:** `ExportManager` — project → snapshot → preflight → renderer → encoder path with no HTTP (MS: placeholder file touched; M7 produces real MP4)
- **Autosave & recovery:** 60s autosave to `projects/autosave.octproj`, recovery on next launch
- **Packaging:** `packaging/wix/Product.wxs` + `packaging/scripts/build-release.ps1` → MSI + portable ZIP + VERSION.txt + SHA256SUMS

## Not in this build

See `docs/release/KNOWN_LIMITATIONS.md` (motion presets, scopes, color workspace, rotoscope, AI, stock media, captions, HW decode, signing).

## Installation

See `docs/release/BUILD.md` — "Verifying on a clean machine".

- ZIP: unzip anywhere, run `OctaviusStudio.exe` (no admin)
- MSI (if WiX built): double-click, installs to Program Files + Start Menu

SmartScreen will warn "Unknown publisher" (unsigned preview). Click **More info → Run anyway** — see help page. Azure Trusted Signing will replace this when budget allows.

## Project files

- Save/load `.octproj` (v2) via native dialogs. The web app's localStorage projects can be exported (add "Export .octproj" in web app — pending ~2 days) and opened natively.
- Autosave: `projects/autosave.octproj` in app data; recovery prompt on next launch.
- File-path handling: Unicode paths, long paths, spaces — handled via `PathBuf` (no browser blob URLs).

## Known issues

- Timeline drag/trim/ripple/razor are scaffolding (full input + snap engines land in M4)
- Preview is a placeholder surface (real wgpu compositing lands in M3)
- Effect inspector is registry-driven scaffolding (full controls land in M5)

## Tests / qualification

- `cargo test -p octavius-core / octavius-project / octavius-media` green
- `cargo test` of existing `native-export-runtime` engine suite green (parity, forensic)
- Production-readiness gate: `docs/release/QUALIFICATION_REPORT.md` tracks 44 checks — M0 passes structural/placement checks; functional gates open as milestones land

## Upgrade

Future builds are MSI-major-upgrade capable (`MajorUpgrade` in Product.wxs). Portable ZIP is side-by-side.
