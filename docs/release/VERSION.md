# Octavius Studio Native — Version Information

| Field | Value |
|-------|-------|
| Product | Octavius Studio Native |
| Version | **0.2.0** (Native Foundation — Release Candidate 1) |
| Channel | **Developer Preview / RC1** — *not* GA |
| Target | Windows 10 22H2 + Windows 11 (x64) |
| Binary | `OctaviusStudio.exe` |
| Installer | `OctaviusStudio-0.2.0-windows-x64.msi` (WiX v3) + `OctaviusStudio-0.2.0-windows-x64.zip` (portable) |
| Rust toolchain | stable-x86_64-pc-windows-msvc **1.97.1** |
| Slint | **1.17.1** (backend-winit) — pinned in `apps/desktop/Cargo.lock` |
| wgpu | 0.19 (shared with `ner-gpu`) — pinned |
| ab_glyph | 0.2.32 — pinned (rasterizer version is forensic-golden-significant) |
| FFmpeg | 8.1.2 essentials build bundled next to exe — no `C:\ffmpeg` assumption |
| Project format | `.octproj` v2 (`SNAPSHOT_VERSION = 2`) |
| App data | `%LOCALAPPDATA%\OctaviusStudio\` (durable, never `%TEMP%`) |
| DPI awareness | `PerMonitorV2` + `PerMonitor` (embedded Windows application manifest) |
| Build date | 2026-09-14 (rev 2, RC1 qualification pass) |
| Git | `e861a32` + release-qualification fixes (see `VERSION.txt` in dist/) |

## Reproducibility policy

`Cargo.lock` **is committed** for both the `native-export-runtime` workspace and `apps/desktop`. This is a binary distribution with byte-for-byte forensic/parity goldens (`typography_certification_fixture`, `transition_parity_native`, `preview/export parity`); the dependency resolution must not float between machines. Ignoring the lockfile is what originally broke the certification golden (ab_glyph drift) — see `QUALIFICATION_REPORT.md` §"What this session actually fixed" #1.

## Version history

- **0.2.0** (RC1, 2026-09-14) — Native Foundation. M0–M3 complete. Workspace consolidation, durable app-data layout, content-addressed media, playback clock/scheduler, Slint shell + wgpu preview, in-process export pipeline, native file dialogs, Windows PerMonitorV2 manifest, MSI with working `.octproj` association, forensic goldens regenerated against pinned lockfiles, reproducibility defect fixed. **Not GA** — five operator-required gates remain (clean Win10/Win11 VMs, admin MSI install/upgrade, physical multi-monitor, human-eye DPI at 125–200 %, GUI-driven end-user workflow requires M4 timeline + M5 inspector UI wiring).
- **0.1.0** — `native-export-runtime` sidecar (browser bridge, WS 9876 / HTTP 9877) — retained for future web/mobile clients; local editing no longer uses it.

## What turns RC1 into GA

1. `docs/release/QUALIFICATION_REPORT.md` shows **0 NOT YET** (only PASS + N/A-deferred).
2. Version bump to **1.0.0** on GA (semantic "ready for real users" boundary — see §12 of the release-qualification instruction).
3. `RELEASE_NOTES.md` promoted from `Type: Preview / Developer` to `Type: General Availability`.

Do not bump the version to GA just because the implementation is done — the gates are what unlock the label, not the code.
