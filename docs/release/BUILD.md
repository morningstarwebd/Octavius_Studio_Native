# Octavius Studio Native — Reproducible Build Instructions

## Prerequisites (clean Windows machine)

1. **Rust** — `stable-x86_64-pc-windows-msvc` via rustup: https://rustup.rs
   - Requires **Visual Studio Build Tools 2022** — workload "Desktop development with C++" (provides `cl.exe`, `link.exe`)
   - Verify: `rustc --version` → `1.97.1`, `cargo --version`, `rustup toolchain list` shows `stable-x86_64-pc-windows-msvc (default)`
2. **FFmpeg** — any recent build (e.g. https://ffmpeg.org/download.html or `winget install ffmpeg`)
   - Must provide `ffmpeg.exe` and `ffprobe.exe` on PATH at build time, or place them next to the built `OctaviusStudio.exe`
   - No hard-coded `C:\ffmpeg\...` path — resolved via `resolve_ffprobe()` (next to exe → PATH → fallback probe)
3. **WiX Toolset v3.11** (only for MSI) — https://wixtoolset.org/releases/
4. **Git**

No Node.js / pnpm / Python required for the native build. The `video-editor/` web app is the reference oracle only.

## Build

```powershell
# Clone
git clone <repo-url>
cd Octavius_Studio_Native

# Native crates — check (no FFmpeg dev libs needed; ffmpeg-next is feature-gated)
cargo check --manifest-path crates/octavius-core/Cargo.toml
cargo check --manifest-path crates/octavius-project/Cargo.toml
cargo check --manifest-path crates/octavius-media/Cargo.toml
cargo check --manifest-path crates/octavius-playback/Cargo.toml
cargo check --manifest-path crates/octavius-app/Cargo.toml

# Desktop app (includes Slint UI + wgpu)
cargo check --manifest-path apps/desktop/Cargo.toml
cargo build --manifest-path apps/desktop/Cargo.toml --release

# Tests
cargo test --manifest-path crates/octavius-core/Cargo.toml
cargo test --manifest-path crates/octavius-project/Cargo.toml
cargo test --manifest-path crates/octavius-media/Cargo.toml
cargo test --manifest-path native-export-runtime/Cargo.toml  # existing engine suite (optional)

# Full release + packaging
powershell -ExecutionPolicy Bypass -File packaging/scripts/build-release.ps1 -Configuration release -Version 0.2.0
# Artifacts: dist/OctaviusStudio.exe, dist/OctaviusStudio-0.2.0-windows-x64.zip, dist/OctaviusStudio-0.2.0-windows-x64.msi (if WiX), dist/VERSION.txt, dist/SHA256SUMS.txt
```

## Verifying on a clean machine (no dev environment)

1. Copy `dist/OctaviusStudio-0.2.0-windows-x64.zip` to the clean machine
2. Unzip to e.g. `C:\Program Files\OctaviusStudio\`
3. Ensure `ffmpeg.exe` / `ffprobe.exe` are in the same folder (bundled if WiX MSI was used)
4. Double-click `OctaviusStudio.exe` — no installer, no admin required for ZIP
5. For MSI: double-click `OctaviusStudio-0.2.0-windows-x64.msi` → installs to `C:\Program Files\OctaviusStudio\` + Start Menu shortcut

## Environment variables

No required env vars for local editing. Optional:

- `RUST_LOG=info` — tracing verbosity
- `OCTAVIUS_DATA_DIR` — override `%LOCALAPPDATA%\OctaviusStudio` (for testing)
