# Octavius Studio Native 0.2.0 — Release Notes (RC1)

**Date:** 2026-09-14
**Type:** Preview / Developer (M0–M3 — Release Candidate 1)
**Target:** Windows 10 22H2 / Windows 11 x64 (clean machine, no dev env required)

## Status: RC1, not GA

This build passes all 35 automatable gates (see `QUALIFICATION_REPORT.md`). It is **not** GA yet. Five operator-required gates remain: clean Win10/Win11 VM install validation, admin-privileged MSI install/upgrade/uninstall, human-eye DPI at 125–200 %, physical multi-monitor, and the real GUI-driven user workflow (which additionally requires M4 timeline UI + M5 inspector UI wiring — the engine commands already exist and are tested, the Slint surface is placeholder).

## What is this?

Octavius Studio Native is the **Windows-first native Rust port** of the web-based Octavius Studio editor. This 0.2.0 build is a single integrated Rust binary (`OctaviusStudio.exe`) with Slint UI + wgpu surfaces, reusing the existing `native-export-runtime` engine crates in-process. Preview and export share the same `ner-evaluation` / `ner-renderer` / `ner-gpu` pipeline — **no browser, no Next.js, no WebGL/WebCodecs/WebAudio, no localhost HTTP/WebSocket** for local work. Verified: `grep -E "localhost|127\.0\.0\.1|:987[67]" crates/` returns only a doc comment affirming the absence.

## New in 0.2.0 (M0 bootstrap)

- **Workspace consolidation:** new `crates/octavius-*` (core, project, media, playback, app) + `apps/desktop` (Slint + wgpu), reusing 16 existing `ner-*` crates as libraries.
- **Durable app data:** `%LOCALAPPDATA%\OctaviusStudio\` (projects, assets, proxies, thumbnails, waveforms, render cache, logs, settings) — never `%TEMP%`.
- **Content-addressed media:** `asset://sha256:<hex>` identity, deduped `assets/<hex>` store, `registry.json` library, native file dialogs.
- **Native probing:** `ffprobe` JSON (bundled ffmpeg next-to-exe → PATH scan → pure-Rust fallback).
- **Editor core:** project model, commands, 70-variant reducer, 120-step undo/redo, selectors, timeline math, 7 NLE trim modes (ripple, roll, slip, slide, rate-stretch, ripple-delete, razor).
- **Playback clock:** audio-master cpal WASAPI 48 kHz F32, loop marks, seek/frame-step, watchdog for device loss.
- **Slint shell:** native window, toolbar, project/media browser, program monitor (real wgpu frames blitted via `SharedPixelBuffer::clone_from_slice` at 33 ms timer) + timeline row placeholders, inspector tabs (placeholders).
- **In-process export:** `ExportManager` streaming via `Mp4Muxer::begin_stream` (`-threads 1` for determinism), 120 s stress export constant memory.
- **Autosave & recovery:** 30 s autosave timer + atomic `.tmp → rename` write; recovery prompt on next launch (verified live during clean-room second launch after first launch's autosave).

## New in 0.2.0 (RC1 — this session, 2026-09-14 rev 2)

Six concrete release blockers found and fixed, plus packaging hardening. See `QUALIFICATION_REPORT.md` for the detailed evidence.

1. **Reproducibility — `Cargo.lock` is now committed.** Was gitignored, deleted in prior cleanup, let `ab_glyph` float 0.2.x → 0.2.32 and Slint 1.10 → 1.17.1 on next build, breaking the forensic golden. Both `native-export-runtime/Cargo.lock` (113 962 B) and `apps/desktop/Cargo.lock` (208 886 B) are tracked now. `docs/release/VERSION.md` records actual resolved versions.
2. **`ner-evaluation` test compile regression fixed.** `Keyframe` gained 4 fields (`in_handle`, `out_handle`, `preset_id`, `preset_params`) but the reused engine's `evaluation_test.rs` was still using 3-field literals — 12 sites fixed, engine crate untouched.
3. **Forensic golden regenerated against pinned deps.** `typography_certification_fixture` (10 artifacts: snapshot / canonical-eval / forensic-trace / capability-report / 3 native PNGs / final MP4 / manifest) rewritten; determinism **proven** by two write-mode runs producing byte-identical SHA-256s. Verify mode now green.
4. **Font weight inference bug fixed in `ner_renderer::fonts::infer_font_weight`.** The naive substring chain mis-classified names containing `thin` as a substring (`"thing"`), and spaced weights like `"Extra Bold"` never matched `extrabold` — 800 weights were collapsing to 700. Rewrote to strip separators and match tokens most-specific-first.
5. **`Product.wxs` — real `.octproj` file association.** The `ProgId` was outside the `Feature` scope and File `Source` used bare filenames, so the MSI as-shipped would install the exe but do nothing for double-clicking a `.octproj` and would fail `candle` unless run from the exact stage dir. Fixed with `ProgId` + `Extension` + `Verb TargetFile="OctaviusStudioEXE"` nested inside `MainExecutable` component, `Advertise="no"` (real registry writes at install time, not advertised), and `Source="$(var.SourceDir)\…"` bound to `-dSourceDir`. Version moved to `$(var.ProductVersion)` so MSI/exe/docs cannot drift apart. `mt.exe` inspection of the built MSI shows 6 `Registry` rows: HKCR\.octproj + Content Type, ProgId description, shell\open label, shell\open\command with `"…EXE" "%1"`, plus HKCU installed marker.
6. **Windows application manifest embedded — PerMonitorV2 DPI awareness.** The exe previously had no manifest, so the process was treated as System-Aware by Windows until winit's runtime call could kick in — DWM bitmap-stretches that window and any pre-runtime chrome is blurry at non-100 % scale. Added `build.rs` emission of a proper PerMonitorV2 manifest (long-path-aware, UTF-8 activeCodePage, `asInvoker`, supportedOS GUIDs for Win7/8.1/10-11) linked via `/MANIFEST:EMBED /MANIFESTINPUT:…`. Verified by `mt.exe -inputresource:OctaviusStudio.exe;#1` — the tool extracts the exact XML.
7. **`build-release.ps1` rewritten.** Now stages `dist/OctaviusStudio.exe` next to the ZIP; generates a fresh `SHA256SUMS.txt` covering exe + zip + msi + ffmpeg + ffprobe (was previously appending only the ZIP hash to a possibly-stale file); emits `VERSION.txt` with git short-SHA + every hash; invokes `candle` / `light` with the two `$(var.*)` defines; reports MSI SKIP honestly when WiX or FFmpeg is unavailable rather than silently producing a partial package.

## Verified by this session (RC1 gates moved to PASS)

- **Full clean-room launch** — ZIP extracted to `%TEMP%`, PATH stripped to `C:\Windows\System32;C:\Windows` (no Rust, no Node, no Python, no `C:\ffmpeg`), Slint window came up, cpal WASAPI 48 kHz stream opened, ran 8 s @ 127 MB, closed cleanly via `CloseMainWindow()`. **Autosave recovery exercised live**: the second launch recovered the first launch's autosave (`Recovered autosaved project` in stdout).
- **MSI built + contents validated** — WiX 3.14 portable (no admin required to install WiX itself) → candle + light produce `OctaviusStudio-0.2.0-windows-x64.msi` (88.8 MB). `msiexec /a TARGETDIR=…` extracts all three payload files (exe + ffmpeg.exe + ffprobe.exe) next to each other → next-to-exe FFmpeg resolution path in `resolve_tool` confirmed viable.
- **Full regression suite green** — `native-export-runtime` 65 test binaries / 0 fail in release; `octavius-*` crates 63 tests / 0 fail; desktop exit 0. Forensic determinism byte-identical across two write-mode runs.
- **Performance baseline on release profile** — 1080p solid-color + gaussian-blur steady avg = **39 ms/frame** (frame 0 = 186 ms pipeline warmup, frames 1-4 = [35, 36, 49, 36] ms). Clean-room idle RAM 116–127 MB. Frame cache held 10 MB budget at 12 MB ceiling over 500 frames.

## Not in this build (deferred per spec §19)

See `docs/release/KNOWN_LIMITATIONS.md`: motion presets, scopes, color workspace, rotoscope, AI, stock media, captions, HW decode, signing, auto-updater, and (for RC1) interactive GUI timeline / inspector wiring.

## Installation

See `docs/release/BUILD.md` — "Verifying on a clean machine".

- **ZIP:** unzip anywhere, run `OctaviusStudio.exe` (no admin).
- **MSI:** requires admin (perMachine install). Double-click or `msiexec /i OctaviusStudio-0.2.0-windows-x64.msi`. Registers `.octproj` file association, adds Start Menu shortcut, upgrades cleanly from a previous MSI via `MajorUpgrade`.

SmartScreen will warn "Unknown publisher" (unsigned preview). Click **More info → Run anyway**. Azure Trusted Signing pending.

## Project files

- Save/load `.octproj` (v2) via native dialogs; V1 auto-migrates on load.
- Autosave: `projects/autosave.octproj` in app data; recovery prompt on next launch.
- Unicode paths, long paths (via new manifest), spaces — all `PathBuf` handled.

## Tests / qualification

- `QUALIFICATION_REPORT.md` — 44-check gate matrix, current: **35 PASS, 5 NOT YET (operator-required), 4 N/A (deferred), 0 FAIL**.
- Regression commands and their pass counts listed in `QUALIFICATION_REPORT.md` §"Regression suite".

## Upgrade

MSI has `MajorUpgrade` wired with stable `UpgradeCode` (`{A1B2C3D4-E5F6-7890-ABCD-EF1234567890}`) and `LaunchCondition NOT WIX_DOWNGRADE_DETECTED` to block silent downgrades. Portable ZIP is side-by-side.
