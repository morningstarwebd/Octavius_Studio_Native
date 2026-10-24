# Octavius Desktop Shell (`apps/desktop`)

Tauri 2 native desktop application wrapper for Octavius Studio. Hosts the Next.js frontend with low-latency GPU video decoding, hardware-accelerated preview rendering, multi-track audio DSP, and embedded Chromium browser automation.

---

## 🏗️ Architecture

- **Frontend Integration:** Loads `apps/editor-ui` via `http://localhost:3000` in dev mode, or bundles static export assets for production releases.
- **Rust Engine Integration:** Path-depends directly on workspace crates:
  - `rust/engine/crates/octavius-app`: High-level timeline editing & state management.
  - `rust/engine/crates/octavius-playback`: Real-time audio/video playback, pacing, and frame combining.
  - `rust/engine/crates/octavius-core`: Document schema, ripple delete, track operations, and undo/redo history.
  - `rust/export/crates/decoder`: Hardware-accelerated native media decoders and texture uploads.
  - `rust/export/crates/gpu`: WGSL shaders and GPU blit pipelines.
- **Embedded Browser Runtime:** Manages lifecycle of dedicated headless/interactive Chromium for Agent X web research.

---

## ⚡ Native IPC Commands (`src-tauri/src/`)

All frontend-to-Rust communication routes through strongly-typed Tauri commands:

| Command Group | Commands | Purpose |
|---|---|---|
| **System & Life-cycle** | `octavius_ping`, `octavius_versions`, `octavius_runtime_status` | Engine liveness and protocol compatibility checks |
| **Project & State** | `octavius_new_project`, `octavius_project_save`, `octavius_project_load`, `octavius_dispatch` | Project lifecycle and state mutation |
| **Batch Transactions** | `octavius_batch_begin`, `octavius_batch_end`, `octavius_batch_cancel` | Multi-command transactional editing with single-step undo |
| **Playback & Transport** | `octavius_playback_play`, `octavius_playback_pause`, `octavius_playback_seek` | Hardware clock pacing and scrubbing |
| **Media & Decoders** | `octavius_probe_media`, `octavius_pick_media`, `octavius_get_metadata` | Native file picking and video/audio stream probing |
| **Clipboard** | `octavius_clipboard_copy`, `octavius_clipboard_paste`, `octavius_clipboard_cut` | System clipboard integration |

---

## 🛠️ Development & Building

### Prerequisites
- Rust >= 1.80 (with `cargo`)
- Node.js >= 20 & pnpm >= 9
- Visual Studio C++ Build Tools (Windows)

### Commands

```powershell
# Run desktop dev environment (Next.js + Tauri shell)
pnpm tauri dev

# Run Rust unit and integration tests
cargo test -p octavius-desktop-native

# Build desktop release package
pnpm tauri build
```
