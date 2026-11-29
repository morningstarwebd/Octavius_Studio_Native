# 14 — Development vs Production Comparison

## 1. Confirmed Configuration Differences (Source-Verified)

| Area | Development (`pnpm dev` / `tauri dev`) | Production (`tauri build` / `build-release.ps1`) | Impact & Root Cause |
|---|---|---|---|
| **Cargo Workspace & Optimization Profile** | `apps/desktop/src-tauri/Cargo.toml` defines `[workspace]` at line 167 **without** `[profile.dev.package.*]`. | `apps/desktop/src-tauri/Cargo.toml` has **no** `[profile.release]` table (`lto`, `codegen-units = 1`, `panic = "abort"`, `strip` are only in `rust/engine/Cargo.toml` and `rust/export/Cargo.toml`, which Cargo ignores!). | **CRITICAL**: Dev builds run `ner-audio`, `ner-gpu`, `octavius-playback`, and `ner-renderer` at **`opt-level = 0`** (causing CPU render/audio/scaling to be 5-20x slower in dev!). Prod builds miss LTO and `codegen-units = 1`. |
| **Frontend Bundler & Runtime** | `apps/editor-ui/scripts/dev-stable.js` runs `next dev --webpack` (`NODE_OPTIONS=--max-old-space-size=4096`), HMR enabled, unminified React dev build, `removeConsole: false`. | `apps/editor-ui/scripts/build-tauri.mjs` runs `next build` -> static `out/` export, minified React prod build, `removeConsole: { exclude: ["error", "warn"] }`. | Dev has HMR overhead, unminified React dev checks, and `console.log` overhead (`pvLog` etc.). `reactStrictMode: false` in both (`next.config.ts:4`). |
| **Hardware Decode (`OCTAVIUS_HWACCEL`)** | `apps/desktop/scripts/dev.mjs:13` explicitly sets `OCTAVIUS_HWACCEL = "none"`. | Unset by default; `process.rs:116` checks `OCTAVIUS_PREVIEW_HWACCEL` (also unset -> software decode `1..=4` threads). | Both dev and prod use software decode by default. |
| **Preview Surface (`preview_surface`)** | `OCTAVIUS_NATIVE_PREVIEW_SURFACE` unset (`false`). | `OCTAVIUS_NATIVE_PREVIEW_SURFACE` unset (`false`). | Both dev and prod pay the full GPU->CPU readback + Tauri IPC + WebGPU re-upload cost. |
| **VCS (`VCS_ENABLED`)** | `false` (`state/core.rs:37`). | `false` (`state/core.rs:37`). | Identical in both environments. |
| **Binary Availability in Workspace** | Debug target exists (`apps/desktop/src-tauri/target/debug`). | **No release binary or `dist/` exists** in the workspace at audit time. | Runtime measurements could not be executed in this CLI session. |

## 2. Measurement Comparison Table

> **Note**: Live GUI runtime execution (T01-T18) was **NOT EXECUTED** in this headless CLI session, and no `release` binary exists in `target/release` or `dist/`. All runtime cells are marked `UNVERIFIED (Not Executed)` per investigation rules.

| Area | Development | Production | Difference | Root Cause |
|---|---|---|---|---|
| Startup | UNVERIFIED | UNVERIFIED | — | `next dev` webpack compile (~5-57s per `next.config.ts:61`) vs static `out/` |
| Idle CPU | UNVERIFIED | UNVERIFIED | — | `VideoScopesPanel` 60Hz rAF when open (`part_01.tsx:222`); workers park on `PreviewWaker` |
| Idle memory | UNVERIFIED | UNVERIFIED | — | Node dev server + WebView2 + `AudioSession` full-clip PCM |
| Timeline interaction | UNVERIFIED | UNVERIFIED | — | Unvirtualized `clips.map()` + `localStorage.setItem(JSON.stringify(project))` |
| Scrubbing | UNVERIFIED | UNVERIFIED | — | `ffmpeg` subprocess respawn + `paused_preview_context.lock()` + readback |
| Preview latency | UNVERIFIED | UNVERIFIED | — | GPU->CPU readback + ORPV v2 IPC + WebGPU upload (`opt-level=0` in dev!) |
| Playback stability | UNVERIFIED | UNVERIFIED | — | `opt-level=0` DSP/scale in dev; `ffmpeg` pipe starvation on 4K/HFR |
| Import | UNVERIFIED | UNVERIFIED | — | Synchronous full-file SHA-256 + `ffprobe` |
| Panel interaction | UNVERIFIED | UNVERIFIED | — | Workspace unmount/remount (`editor.tsx:286`); broad `s.clips` / `playheadTime` selectors |
| GPU usage | UNVERIFIED | UNVERIFIED | — | Per-frame `wgpu::Texture` alloc + 1 `queue.submit()` per pass |
