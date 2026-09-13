# Native Export Runtime

Rust-based export engine for the video editor. Handles media decoding, frame rendering, and MP4 muxing outside the browser.

## Prerequisites

### Windows

- **Rust** (stable) — https://rustup.rs
- **Visual Studio Build Tools 2022** — "Desktop development with C++" workload
  - Download: https://visualstudio.microsoft.com/visual-cpp-build-tools/
- **FFmpeg** — https://ffmpeg.org (add to PATH)
- **Node.js** — https://nodejs.org

### Linux / macOS

- **Rust** (stable)
- **FFmpeg**
- **Node.js**

## Quick Start

```powershell
# Check all prerequisites
.\scripts\setup.ps1

# Build
cargo build

# Run
.\target\debug\native-export-runtime.exe --port 9876 --token mytoken
```

## Project Structure

```
native-export-runtime/
├── crates/
│   ├── protocol/      # Wire protocol types (messages, snapshot, errors)
│   ├── runtime/       # WebSocket server, session, job orchestration
│   ├── decoder/       # Image/video/audio providers (ffmpeg CLI + symphonia)
│   ├── renderer/      # Timeline frame compositor
│   ├── encoder/       # Frame storage (RGBA buffer)
│   ├── muxer/         # MP4 muxing (ffmpeg CLI)
│   ├── audio/         # Audio mixing (symphonia + rubato)
│   ├── snapshot/      # Snapshot normalization and validation
│   ├── evaluation/    # Clip/effect/transition evaluation
│   ├── commands/      # Render command types
│   ├── effects/       # Effect definitions
│   ├── capabilities/  # GPU detection
│   └── gpu/           # GPU compute (wgpu)
├── scripts/
│   └── setup.ps1      # Prerequisite checker
├── rust-toolchain.toml
└── README.md
```

## Troubleshooting

### `error: error calling dlltool 'dlltool.exe': program not found`

Your Rust toolchain is set to GNU instead of MSVC.

```powershell
rustup default stable-x86_64-pc-windows-msvc
```

This project includes a `rust-toolchain.toml` that pins to MSVC. If you're still seeing this error, make sure you're building inside the `native-export-runtime/` directory.

### `error: linker 'link.exe' not found`

Visual Studio Build Tools are not installed.

1. Download "Build Tools for Visual Studio 2022" from:
   https://visualstudio.microsoft.com/visual-cpp-build-tools/
2. Select "Desktop development with C++"
3. Complete installation
4. Restart your terminal

### `fatal error LNK1181: cannot open input file`

Missing Windows SDK or library. Ensure "Desktop development with C++" workload is fully installed including the Windows 10/11 SDK component.

### `error[E0463]: can't find crate for ...`

Wrong toolchain or architecture.

```powershell
rustup default stable-x86_64-pc-windows-msvc
rustup show  # Should show x86_64-pc-windows-msvc
```

### Build succeeds but export produces black video

Check browser console (F12) for `[VERIFY-*]` diagnostic messages. The pipeline logs pass/fail at each stage:

- `[VERIFY-1]` — Snapshot has no `blob:` URLs
- `[VERIFY-2]` — All assets decoded successfully
- `[VERIFY-3]` — Frame rendering succeeded
- `[VERIFY-4]` — MP4 file created

For automated testing, run:

```powershell
.\verify-export.ps1
```
