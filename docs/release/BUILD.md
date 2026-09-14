# Octavius Studio Native — Reproducible Build Instructions

## Prerequisites (clean Windows machine — build only, not runtime)

1. **Rust** — `stable-x86_64-pc-windows-msvc` via rustup: https://rustup.rs
   - Requires **Visual Studio Build Tools 2022** — workload "Desktop development with C++" (provides `cl.exe`, `link.exe`, and `mt.exe` for manifest verification).
   - Verified: `rustc --version` → **1.97.1**, `cargo --version` → 1.97.1.
2. **FFmpeg** — any recent build (e.g. https://ffmpeg.org/download.html or `winget install ffmpeg`).
   - Must provide `ffmpeg.exe` and `ffprobe.exe` on PATH **at package time** so `build-release.ps1` can stage them into the ZIP + MSI. Runtime does **not** require PATH: the resolver scans `env var → next-to-exe (exe_dir/ and exe_dir/ffmpeg/) → filesystem PATH scan → unix paths → where`. No `C:\ffmpeg` hardcode.
3. **WiX v3** (only for MSI). Two options:
   - **Portable zip (no admin):** download `wix314-binaries.zip` from https://github.com/wixtoolset/wix3/releases/download/wix3141rtm/wix314-binaries.zip, extract to a local folder, add that folder to `PATH` for the build session. `candle.exe` and `light.exe` from WiX 3.14 have been verified working against this repo.
   - **System install (admin):** `winget install WiXToolset.WiXToolset` — requires elevation + .NET Framework 3.5 Windows Feature.
   - WiX v4+ (`dotnet wix`) is **not** compatible with `Product.wxs`'s v3 schema — stick to WiX v3.
4. **Git** — for `rev-parse --short HEAD` in `VERSION.txt`.

**No Node.js / pnpm / Python required for the native build.** The `video-editor/` web app is the reference oracle only.

## Build (developer iteration)

```powershell
# Native crates — check without full compile
cargo check --manifest-path crates/octavius-core/Cargo.toml
cargo check --manifest-path crates/octavius-project/Cargo.toml
cargo check --manifest-path crates/octavius-media/Cargo.toml
cargo check --manifest-path crates/octavius-playback/Cargo.toml
cargo check --manifest-path crates/octavius-app/Cargo.toml
cargo check --manifest-path apps/desktop/Cargo.toml

# Reuse the engine crate workspace (this repo's `native-export-runtime/`)
cargo check --manifest-path native-export-runtime/Cargo.toml --workspace
```

The five `crates/octavius-*` and `apps/desktop` are **standalone packages** (not workspace members). If you iterate across multiple crates and want a single shared build cache, set `CARGO_TARGET_DIR` — but note the release exe still builds into `apps/desktop/target/release/OctaviusStudio.exe` unless you keep the env var set.

## Test (regression gate)

Run each crate suite separately; the whole engine workspace too:

```powershell
cargo test --workspace --release --manifest-path native-export-runtime/Cargo.toml   # 65 test binaries
cargo test --manifest-path crates/octavius-core/Cargo.toml      --release            # 16 tests
cargo test --manifest-path crates/octavius-project/Cargo.toml   --release            # 14
cargo test --manifest-path crates/octavius-media/Cargo.toml     --release            # 11 (uses bundled ffmpeg)
cargo test --manifest-path crates/octavius-playback/Cargo.toml  --release            # 13
cargo test --manifest-path crates/octavius-app/Cargo.toml       --release            # 9
cargo test --manifest-path apps/desktop/Cargo.toml              --release            # exit 0
```

**Expected: 0 failed.** Any failure is a release blocker — see `QUALIFICATION_REPORT.md`.

The `typography_certification_fixture` test verifies a **golden** (10 SHA-256 artifacts: snapshot, canonical-eval, forensic-trace, capability-report, 3 native PNGs, final MP4, manifest). If it fails on a clean checkout, verify both `Cargo.lock` files are tracked and unchanged; a floating `ab_glyph` version is the historical failure mode and caused the golden to drift in Aug 2026.

To regenerate intentionally: `$env:CERTIFICATION_WRITE="1"; cargo test --release -p integration-tests --test certification_export_test typography_certification_fixture`. Do this **only** when a rasterizer version change is intended.

## Full release build + packaging

```powershell
# Add WiX to PATH if you use the portable zip form:
# $env:PATH = "$PWD\path\to\wix314-tool;$env:PATH"

powershell -ExecutionPolicy Bypass -File packaging/scripts/build-release.ps1 -Configuration release -Version 0.2.0
```

Produces under `dist/`:

- `OctaviusStudio.exe` — the release binary with PerMonitorV2 manifest embedded
- `OctaviusStudio-<ver>-windows-x64.zip` — portable ZIP with exe + `ffmpeg.exe` + `ffprobe.exe`
- `OctaviusStudio-<ver>-windows-x64.msi` — WiX v3 installer (requires WiX on PATH + ffmpeg on PATH)
- `VERSION.txt` — Product, version, build config, date, git short-SHA, all SHA-256s
- `SHA256SUMS.txt` — standard two-space hash-per-line for every shipped binary

`build-release.ps1` reports `SKIP: WiX v3 (candle/light) not on PATH` explicitly when the toolchain isn't present rather than silently emitting a partial package. Verify `dist/` contains all five files after the run.

## Verifying the manifest is really embedded

```powershell
# mt.exe ships with the Windows SDK (installed alongside VS Build Tools)
& mt.exe -inputresource:dist\OctaviusStudio.exe;#1 -out:extracted.manifest
type extracted.manifest   # must show dpiAwareness = PerMonitorV2 + supportedOS GUIDs
```

## Verifying the MSI contents

```powershell
# Administrative extract — no elevation, writes files only, verifies payload layout
msiexec /a dist\OctaviusStudio-0.2.0-windows-x64.msi /qn TARGETDIR="%TEMP%\octavius_msi_test"
dir "%TEMP%\octavius_msi_test\OctaviusStudio"     # must show OctaviusStudio.exe + ffmpeg.exe + ffprobe.exe

# Inspect table contents via WiX's bundled managed assembly (no admin):
#   Registry rows for .octproj file association
#   Shortcut row for Start Menu
#   Upgrade rows for MajorUpgrade
#   LaunchCondition NOT WIX_DOWNGRADE_DETECTED
```

## Verifying on a clean machine (no dev environment)

1. Copy `dist/OctaviusStudio-0.2.0-windows-x64.zip` to a fresh Windows 10 22H2 or Windows 11 x64 VM.
2. Unzip to any folder — `OctaviusStudio.exe` + `ffmpeg.exe` + `ffprobe.exe` next to each other is sufficient.
3. Double-click `OctaviusStudio.exe`. No Rust, no Cargo, no Node, no Python, no global FFmpeg, no `C:\ffmpeg`, no env variables required. `resolve_tool` scans the exe's directory first.
4. For MSI (requires admin): `msiexec /i dist/OctaviusStudio-0.2.0-windows-x64.msi` — installs to `C:\Program Files\OctaviusStudio\`, adds Start Menu shortcut, registers `.octproj`.

## Environment variables

No required env vars for local editing. Optional:

- `OCTAVIUS_LOG=info` (or `debug`, `trace`) — `tracing-subscriber` `EnvFilter` verbosity. Falls back to `info,native=info,octavius=info`.
- `OCTAVIUS_DATA_DIR` — override `%LOCALAPPDATA%\OctaviusStudio` (mainly for tests).
- `OCTAVIUS_FFMPEG` / `OCTAVIUS_FFPROBE` — absolute path override, checked before next-to-exe resolution.

## Reproducibility

`Cargo.lock` is **committed** (see `.gitignore` — negations `!native-export-runtime/Cargo.lock` and `!apps/desktop/Cargo.lock`). Do not delete these files. A clean build from the same commit must produce byte-identical artifacts, and this is what the `typography_certification_fixture` and `transition_parity_native` goldens depend on. If you update any dependency intentionally, re-verify the goldens (`cargo test --workspace`) and regenerate the certification fixture only if the change was intended.
