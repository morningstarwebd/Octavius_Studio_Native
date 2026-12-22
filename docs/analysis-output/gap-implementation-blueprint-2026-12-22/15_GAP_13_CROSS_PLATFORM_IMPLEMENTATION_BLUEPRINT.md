# GAP-13 · macOS / Linux Cross-Platform Implementation Blueprint

- **Repository:** `D:\Octavius_Studio_Native` (Windows/PowerShell)
- **Date:** 2026-12-22
- **Mode:** read-only inspection. No build, no test run, no source modification. The only write is this document.
- **Evidence drafts read first:** `analysis-output/competitive-intelligence/drafts/09-shell-browser-ai-lifecycle.md`, `04-media-playback-preview.md`, `01-frontend-editor-ui.md`, `03-app-dispatch-persistence.md`, `GAP_ANALYSIS_CODE_LEVEL.md`.
- **Verification rule applied:** every anchor below was re-checked against source in this session before being cited.
- **Classification vocabulary:** `VERIFIED`, `PARTIALLY VERIFIED`, `INFERRED`, `NOT FOUND`, `NOT TESTED`, `BLOCKED`.

## 0. Verdict

| Question | Answer | Classification |
|---|---|---|
| Is the product Windows-only at the host layer? | Yes. The Tauri shell, preview surface, browser host, telemetry, packaging and build scripts are Windows-specific. | `VERIFIED` |
| Is the core editing engine platform-neutral? | Yes, as far as source inspection shows: store, reducer, playback clock, render pipeline, preview ring and ORPV delivery contain no platform code. | `PARTIALLY VERIFIED` (no platform code found; never compiled on another OS) |
| Are there abstractions already? | Partially: wgpu, cpal, rfd and Tauri are cross-platform libraries; the browser host has a façade; process management and telemetry have non-Windows fallbacks. | `VERIFIED` |
| Can it build on macOS/Linux today? | No. At least `preview_surface/win32.rs`, `preview_render/commands.rs` and `ner-gpu`'s `SurfacePresenter` import Windows-only APIs with no `cfg` gate. | `VERIFIED` (source); `NOT TESTED` (no cross-target check run) |
| What is the smallest viable first step? | Make the shell *compile* on a non-Windows target with explicit `HOST_UNAVAILABLE` stubs, without changing Windows behaviour. | `INFERRED` from the coupling map |

This blueprint deliberately separates **portability of the codebase** from **feature parity per OS**. Step 1 is a compile-time boundary; feature parity is a later, much larger program.

---

## E1 · Existing implementation map (exact-line excerpts)

### E1.1 Shell entry, window and plugins

```rust
// apps/desktop/src-tauri/src/main.rs:1-6
//! octavius-tauri-shell binary — loads the EXACT React UI, no rebuild.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    octavius_tauri_shell::run()
}
```

```rust
// apps/desktop/src-tauri/src/app.rs:444-448
let builder = tauri::Builder::default();
let builder = builder.plugin(tauri_plugin_dialog::init());
let builder = builder.plugin(tauri_plugin_fs::init());
```

Only two Tauri plugins exist. Tauri itself selects the OS webview (WebView2 on Windows, WKWebView on macOS, WebKitGTK on Linux) — that last sentence is general framework knowledge, `INFERRED`, not repository evidence.

```json
// apps/desktop/src-tauri/tauri.conf.json:48-52
"windows": {
  "webviewInstallMode": {
    "type": "offlineInstaller"
  }
}
```

CI is Windows-only: `runs-on: windows-latest` (`.github/workflows/windows-release-gate.yml:14`).

### E1.2 Browser host (the most coupled subsystem)

Production hosting reparents a packaged Chromium window into the Tauri window with Win32 calls. The platform split is partial:

- `browser/chromium_host/win32_window.rs` has many `#[cfg(windows)]` sections (`:8,15,43,136,186,326,375-378,389-415,470-528`), with non-Windows fallbacks at `:378` and `:518`.
- `browser/chromium_host/process.rs` uses `CreateProcessW` under `#[cfg(windows)]` (`:205-226`); non-Windows spawn path at `:517`.
- `browser/chromium_host/lifecycle.rs` has `#[cfg(windows)]` spawn/attach (`:32,210-312,399-425,675`) and non-Windows fallbacks (`:224-225,466-494`).
- The host façade answers a real Windows question and an honest non-Windows error:

```rust
// apps/desktop/src-tauri/src/browser/host/facade.rs:34-48
#[cfg(windows)]
pub fn webview2_runtime_version() -> Result<String, String> { ... }
/// Non-Windows: there is no WebView2 to version.
#[cfg(not(windows))]
pub fn webview2_runtime_version() -> Result<String, String> {
    Err(format!("{}: the embedded browser is Windows-only", HOST_UNAVAILABLE))
}
```

- The `browser/host/imp` tree is **test-only**:

```rust
// apps/desktop/src-tauri/src/browser/host/imp/mod.rs:1-9
#[cfg(all(windows, test))]
mod windows_imp;
#[cfg(all(windows, test))]
pub use windows_imp::*;

#[cfg(all(not(windows), test))]
mod stub;
#[cfg(all(not(windows), test))]
pub use stub::*;
```

  The `windows_imp` implementation is WebView2-based (`windows_imp/mod.rs:15-40` imports `tauri::webview::PlatformWebview` and `webview2_com::...`), i.e. a second Windows host used by tests, not the shipping Chromium host. Also `cfg(windows)`: `browser/native_input.rs:33` (low-level hooks).

### E1.2 (continued) Preview surface and GPU presentation

```rust
// apps/desktop/src-tauri/src/preview_surface/win32.rs:9-16
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowRect, MoveWindow,
    RegisterClassW, ShowWindow, WINDOW_STYLE, WNDCLASSW, SW_HIDE, SW_SHOW, WS_CHILD,
    WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
};
```

`preview_surface/mod.rs:18-19` declares `mod commands; mod win32;` unconditionally; the only `cfg` in that directory is `#[cfg(test)]` (`mod.rs:497`). The surface is opt-in via an environment variable (`mod.rs:23-32`), so the default ORPV/WebView path does not need it.

```rust
// apps/desktop/src-tauri/src/preview_render/commands.rs:8-14
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::Arc;

use tauri::State;
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
```

And the GPU crate's presentation surface is Win32 without a gate:

```rust
// rust/export/crates/gpu/src/surface.rs:92-107 (abridged)
pub unsafe fn new(hwnd: isize, device: GpuDevice, width: u32, height: u32) -> Result<Self, SurfacePresentError> {
    let raw = NonZeroIsize::new(hwnd).ok_or(SurfacePresentError::InvalidHandle)?;
    let surface = unsafe {
        device.instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: RawDisplayHandle::Windows(WindowsDisplayHandle::new()),
            raw_window_handle: RawWindowHandle::Win32(Win32WindowHandle::new(raw)),
        })
    }...
}
```

By contrast, GPU **device** creation is backend-neutral:

```rust
// rust/export/crates/gpu/src/device.rs:94-100
let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
    backends: wgpu::Backends::all(),
    ...
});
```

`wgpu = "0.19"` (`apps/desktop/src-tauri/Cargo.toml:74`). wgpu maps to DX12/Vulkan/Metal per OS (general knowledge, `INFERRED`).

### E1.3 Audio

The app opens the default cpal host/device only:

```rust
// rust/engine/crates/octavius-playback/src/audio_session.rs:4524-4528
pub fn build_output_stream(shared: &Arc<SharedIo>) -> anyhow::Result<cpal::Stream> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| anyhow!("no default audio output device"))?;
```

cpal is a vendored fork (`apps/desktop/src-tauri/Cargo.toml:160-164`, ADR 0046) that already implements WASAPI/ASIO on Windows, CoreAudio on macOS and ALSA/JACK on Linux (`rust/vendor/cpal/src/platform/mod.rs:592-692`). The `!Send` stream constraint is documented as a Windows fact (`audio_sink.rs:20`; `audio_session.rs:4521-4523`).

### E1.4 Process management

```rust
// apps/desktop/src-tauri/src/process_lifecycle.rs:108-171 (abridged)
/// Assign `pid` to the process-lifetime job so Windows terminates it when this
/// process exits. ...
#[cfg(windows)]
pub(crate) fn assign_kill_on_close(pid: u32) -> bool { /* JobObjects */ }

#[cfg(not(windows))]
pub(crate) fn assign_kill_on_close(_pid: u32) -> bool { false }
```

Windows-only child flags are already gated:

```rust
// apps/desktop/src-tauri/src/commands/media.rs:1160-1165
let mut cmd = std::process::Command::new(&ffmpeg);
#[cfg(windows)]
{
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
}
```

### E1.5 Filesystem paths

There is no path abstraction module. App-data roots are read from Windows environment variables at multiple sites:

| Site | Variable |
|---|---|
| `state/core.rs:493` | `APPDATA` |
| `ai/trace.rs:56` | `LOCALAPPDATA` (falls back to temp) |
| `browser/downloads.rs:13` | `APPDATA` |
| `preview_render/commands.rs:164` | `LOCALAPPDATA` |
| `browser/chromium_host/process.rs:292-294` | `USERPROFILE`, `LOCALAPPDATA`, `APPDATA` |
| `browser/chromium_host/diagnostics.rs:57-59` | `USERPROFILE`, `APPDATA`, `LOCALAPPDATA` |

Tauri's `app_data_dir()` is also used (`commands/media.rs:273-276`). `tauri.conf.json:26-35` scopes the asset protocol to `$APPDATA/...`, `$TEMP/native-export/**` and `$HOME/{Videos,Pictures,Music,Downloads}/**`. Path containment has a Windows-specific branch for junctions (`commands/recovery_paths.rs:142`).

### E1.6 Resource telemetry

```rust
// apps/desktop/src-tauri/src/resource_telemetry_platform.rs:1-2
// Phase 0 Windows resource capture: CPU, RAM, child processes, GPU VRAM.
// PDH engine/per-core counters live in resource_telemetry_pdh.rs.
```

PDH is linked directly (`resource_telemetry_pdh.rs:17-37`, `#[link(name = "pdh")]`). The caller is gated, and a `None`/default fallback exists:

```rust
// apps/desktop/src-tauri/src/resource_telemetry.rs:113-115, 171-186
#[cfg(windows)] pdh: Option<platform::PdhReader>,
...
pub fn system_headroom() -> Option<...> {
    #[cfg(windows)] { platform::memory_headroom() }
    #[cfg(not(windows))] { None }
}
```

`preview_perf.rs` follows the same pattern: non-Windows defaults at `:337-344`, `win_sys` only under `#[cfg(windows)]` (`:346-358`).

### E1.7 Packaging, signing, build scripts

- Installer: WiX v3 MSI, x64, per-machine, Program Files (`packaging/wix/Product.wxs:5-12`). The MSI is mandatory unless `-SkipMsi` (`packaging/scripts/build-release.ps1:219-251`). `packaging/output.msi` is a committed artifact.
- Bundle: `"targets": "all"` (`tauri.conf.json:39-41`) with Windows-specific resources (`:43-47`).
- Signing: **NOT FOUND**. Grep of `packaging/**/*.{ps1,json,wxs,xsl}` for `signtool|codesign|code.?sign|certificate|authenticode|notariz` = 0; no signing keys in `tauri.conf.json`/`tauri.prod.conf.json`.
- Build script: `build.rs:13-19` runs `tauri_build::build()`, verifies browser/FFmpeg/GStreamer runtimes, and embeds a test manifest using the Windows SDK `rc.exe` (`build.rs:30-32,67-80`).
- GStreamer runtime is a bundled Windows DLL layout (`gstreamer_runtime.rs:14-18`).
- Platform dependency set: `windows = "=0.61.3"` under `[target.'cfg(windows)'.dependencies]` (`Cargo.toml:138-144`); `webview2-com = "=0.38.2"` (`:139`); `keyring` requires the `windows-native` feature (`:56-58`).

### E1.8 Measured platform footprint

Measured in this session with ripgrep/PowerShell over `apps/desktop/src-tauri/src`:

- **13** source files import the `windows` crate.
- **113** `#[cfg(...windows...)]` attribute matches.

Files importing the `windows` crate: `preview_perf.rs`, `process_lifecycle.rs`, `resource_telemetry_platform.rs`, `browser/native_input.rs`, `browser/chromium_host/{diagnostics,process,tabs_cdp,types,win32_window}.rs`, `browser/host/imp/windows_imp/{mod,tests}.rs`, `preview_render/commands.rs`, `preview_surface/win32.rs`.

---

## Platform readiness matrix

Class legend: **N** platform-neutral · **A** already abstracted · **WI** Windows-specific but isolated · **WC** Windows-specific and coupled · **RD** requires redesign.

| Component | Evidence | Class | Why |
|---|---|---|---|
| Store / reducer / dispatch / persistence | `octavius-app`, `commands/dispatch.rs`; no platform code found | **N** | Pure Rust state machine |
| Playback clock + transport | `playback_clock.rs`, `state/transport.rs`, `octavius-playback/src/engine.rs` | **N** | No OS APIs |
| Preview pipeline (render/ring/delivery/ORPV) | `preview_pipeline/*`, `frame_stream.rs`, `preview_identity.rs` | **N** | No OS APIs found in scope |
| GPU device creation | `rust/export/crates/gpu/src/device.rs:94-100` | **A** | wgpu `Backends::all()` |
| GPU presentation surface | `rust/export/crates/gpu/src/surface.rs:92-107` | **RD** | Hard-coded `RawWindowHandle::Win32`, no gate |
| Audio output | `audio_session.rs:4524-4528`; vendored cpal | **A** (library) / gap at app level | cpal handles OS backends; no device selection |
| File dialogs | `rfd` at `commands/project.rs:57`, `media.rs:216`, `export.rs:1396` | **A** | rfd is cross-platform |
| Tauri window/webview | `tauri.conf.json:13-21,48-52`; `app.rs:444-448` | **WI** | Framework is portable; config and `webview2-com` are Windows |
| `main.rs` subsystem attribute | `main.rs:2` | **WI** | One attribute, ignorable elsewhere |
| Browser host (Chromium embed) | `chromium_host/*`, `facade.rs:36-48` | **WC** | Win32 reparenting, spawn, hooks; non-Windows only errors/fallbacks |
| `browser/host/imp/windows_imp` | `imp/mod.rs:1-9`; WebView2 imports | **WI** | Test-only alternate host |
| Preview surface (HWND) | `preview_surface/*` | **WC** | Unconditional Win32; env-opt-in only |
| Preview render disk-space command | `preview_render/commands.rs:8-14` | **WC** | `GetDiskFreeSpaceExW` + `OsStrExt` ungated |
| Resource telemetry | `resource_telemetry*.rs` | **WI** | `cfg`-gated; needs a per-OS sampler only |
| Process supervision | `process_lifecycle.rs:108-171` | **WI** | Job objects with a stub; needs per-OS equivalent |
| Paths | APPDATA sites (E1.5) | **RD** | Scattered env reads, no module |
| Packaging / installer | `packaging/wix`, `build-release.ps1` | **WC** | WiX MSI only |
| Signing | none found | **RD (absent)** | Must be designed per OS |
| Build script | `build.rs:13-19,67-80` | **WC** | `rc.exe` manifest, bundled Windows runtimes |
| Keyring | `Cargo.toml:56-58` | **WI** | Feature selection per OS |
| GStreamer runtime | `gstreamer_runtime.rs:14-18` | **WC** | Windows DLL bundle; GStreamer itself is portable |
| FFmpeg/ffprobe bundling | `tauri.conf.json:43-47`; `commands/media.rs:1160` | **WC** | Windows binaries and spawn flags |

---

## E2 · Change inventory

| File | Responsibility | Action | Why | Dependencies |
|---|---|---|---|---|
| `apps/desktop/src-tauri/src/platform/mod.rs` (new) | Platform trait exports and `cfg` selection | Create | One boundary instead of scattered `cfg` | none |
| `.../platform/paths.rs` (new) | Data/cache/config/log/temp roots | Create, migrate E1.5 sites | Kill scattered `APPDATA` reads | Tauri dirs |
| `.../platform/resource_sampler.rs` (new) | `ResourceSampler` trait + Windows impl | Create, move `resource_telemetry_platform.rs` behind it | Isolate PDH | existing module |
| `.../platform/process_supervisor.rs` (new) | `assign_kill_on_close` + child flags | Create, move `process_lifecycle.rs:108-171` | Per-OS process groups | none |
| `.../platform/preview_presenter.rs` (new) | Surface lifecycle trait + Win32 impl | Create, wrap `preview_surface` | Remove direct Win32 from call sites | `ner-gpu` change |
| `rust/export/crates/gpu/src/surface.rs` | Surface presenter | Gate Win32 handle behind a platform type | Compile on non-Windows | `raw-window-handle` |
| `.../platform/browser_embedder.rs` (new) | Attach/detach/bounds/show/hide trait | Create, wrap `chromium_host` window calls | Largest coupling gets one seam | browser host |
| `apps/desktop/src-tauri/src/preview_render/commands.rs` | Disk-space command | Replace `GetDiskFreeSpaceExW` with a platform fn | Ungated Windows import | platform fs |
| `apps/desktop/src-tauri/build.rs` | Build script | Gate `embed_test_manifest` and runtime checks on `cfg(windows)` | Compile on other hosts | none |
| `apps/desktop/src-tauri/Cargo.toml` | Dependencies | Keep `windows` under `cfg(windows)`; make `webview2-com`/`keyring` features conditional | No Windows crates elsewhere | none |
| `apps/desktop/src-tauri/tauri.conf.json` | Bundle config | Keep Windows block; add per-OS bundle targets later | No behaviour change now | Tauri |
| `packaging/` | Per-OS installers | Add macOS/Linux targets after compile parity | Distribution | CI runners |
| Tests | Compile matrix | Add `cargo check --target` jobs (Linux/macOS) in CI | Prove the boundary | CI |

No change to the editor UI, the store, the preview pipeline or the Windows runtime behaviour in phase 1.

---

## E3 · Proposed contracts (PROPOSED — none of these exists today)

```rust
// PROPOSED: apps/desktop/src-tauri/src/platform/paths.rs
pub struct AppPaths {
    pub data: PathBuf,      // %APPDATA%/Octavius | ~/Library/Application Support/... | $XDG_DATA_HOME/...
    pub cache: PathBuf,     // %LOCALAPPDATA%/... | ~/Library/Caches/... | $XDG_CACHE_HOME/...
    pub logs: PathBuf,
    pub temp: PathBuf,
}
pub fn app_paths() -> Result<AppPaths, PlatformError>;

// PROPOSED: resource sampler
pub trait ResourceSampler: Send + Sync {
    fn sample(&self) -> ResourceSample;
    fn headroom(&self) -> Option<SystemHeadroom>;
}
pub fn resource_sampler() -> Box<dyn ResourceSampler>;

// PROPOSED: preview presentation
pub trait PreviewPresenter: Send {
    fn create(&mut self, parent: SurfaceParent, width: u32, height: u32) -> Result<(), PlatformError>;
    fn present(&mut self, frame: &GpuCanonicalFrame) -> Result<PresentResult, PlatformError>;
    fn resize(&mut self, width: u32, height: u32);
    fn set_visible(&mut self, visible: bool);
    fn destroy(&mut self);
}

// PROPOSED: browser embedding
pub trait BrowserWindowEmbedder: Send {
    fn attach(&mut self, child: ChildWindowId, parent: SurfaceParent) -> Result<(), PlatformError>;
    fn set_bounds(&mut self, rect: PhysicalRect) -> Result<(), PlatformError>;
    fn show(&mut self, visible: bool) -> Result<(), PlatformError>;
    fn detach(&mut self);
}

// PROPOSED: process supervision
pub trait ProcessSupervisor {
    fn assign_kill_on_close(&self, pid: u32) -> bool;
    fn child_creation_flags(&self) -> u32; // 0 off Windows
}

// PROPOSED: disk space (replaces GetDiskFreeSpaceExW)
pub fn free_disk_space(path: &std::path::Path) -> std::io::Result<u64>;
```

Contract rules:
- Every trait has exactly one production implementation per OS and an explicit `Unsupported` implementation that returns a typed `PlatformError::Unsupported { feature }` rather than panicking.
- `SurfaceParent` is an opaque platform handle (`isize` wrapper), not `HWND` in shared signatures.
- Nothing in `octavius-core`, `octavius-app` or `octavius-playback` may depend on these traits.
- Windows implementations must delegate to the existing functions so behaviour is preserved (phase 1 is a refactor, not a rewrite).

---

## E4 · Integration path

### E4.1 Target boundary

```mermaid
flowchart TB
    subgraph Neutral[Platform-neutral core]
        CORE[octavius-core / octavius-app<br/>store, reducer, persistence]
        PB[octavius-playback<br/>transport, audio session]
        PP[preview pipeline<br/>ring, delivery, ORPV]
    end
    subgraph Shell[Shell boundary]
        PLAT[platform module<br/>cfg-selected traits]
        WIN[windows impl<br/>existing code delegated]
        MAC[macOS impl<br/>later]
        LIN[Linux impl<br/>later]
    end
    subgraph Libs[Cross-platform libraries already in use]
        WGPU[wgpu]
        CPAL[cpal]
        RFD[rfd]
        TAURI[Tauri webview + window]
    end
    CORE --> PLAT
    PB --> CPAL
    PP --> PLAT
    PLAT --> WIN
    PLAT --> MAC
    PLAT --> LIN
    WIN --> WGPU
    WIN --> TAURI
```

### E4.2 Migration sequence (Windows stays green at every step)

```mermaid
flowchart LR
    S0[0. Baseline<br/>record Windows build + tests] --> S1[1. Platform skeleton<br/>traits + Windows delegating impls]
    S1 --> S2[2. Paths<br/>one module, no env reads elsewhere]
    S2 --> S3[3. Telemetry + process supervisor<br/>already cfg-gated]
    S3 --> S4[4. Preview presenter<br/>wrap HWND surface, gate ner-gpu]
    S4 --> S5[5. Disk-space + build.rs gating<br/>first non-Windows cargo check]
    S5 --> S6[6. Browser embedder<br/>largest seam]
    S6 --> S7[7. Non-Windows stubs<br/>HOST_UNAVAILABLE, app runs headless-ish]
    S7 --> S8[8. First real port<br/>choose macOS or Linux]
```

Justification for the order: steps 1-3 are low-risk because the code is already `cfg`-gated (E1.6, E1.4). Step 4 changes one opt-in feature. Step 5 is the first point where a non-Windows compile is even attempted. Step 6 is the largest coupling and should be attempted only after the compile boundary exists.

### E4.3 What "compile parity" means (phase 1 acceptance)

`cargo check --target x86_64-unknown-linux-gnu` (and an Apple target) completes with:
- zero `windows` crate usage outside `#[cfg(windows)]`;
- `preview_surface` and the browser host compiling to stubs;
- the app binary building (it may refuse to start features at runtime, but it links);
- all existing Windows tests unchanged.

This cross-target check was **NOT TESTED** here (no build allowed).

---

## E5 · Lifecycle

```mermaid
stateDiagram-v2
    [*] --> CompileTime
    CompileTime --> Windows: cfg(windows)
    CompileTime --> MacOS: cfg(target_os = macos)
    CompileTime --> Linux: cfg(target_os = linux)
    Windows --> BootWin: existing boot path
    MacOS --> BootMac: tauri boot + platform stubs
    Linux --> BootLin: tauri boot + platform stubs
    BootMac --> Degraded: browser/preview surface Unsupported
    BootLin --> Degraded: browser/preview surface Unsupported
    Degraded --> FeatureAvailable: platform impl added
    Windows --> Shutdown: existing shutdown path
    MacOS --> Shutdown
    Linux --> Shutdown
```

- Boot on Windows must remain byte-for-byte the same sequence (`app.rs:458-654`).
- On non-Windows, features whose platform impl is `Unsupported` must fail at the command boundary with a typed error (same shape as `facade.rs:42-48`), not at startup.
- Shutdown must release platform resources in the same order as `app.rs:658-764`: presenter before surface handle, then GPU shutdown.

---

## E6 · Concurrency and performance

- **No new locks in the hot path.** The platform traits are called from existing threads (UI thread for window ops, sampler thread every 500 ms, export/import workers). Windows implementations must not introduce a lock that the current code does not hold.
- **UI-thread affinity:** Win32 window operations run on the Tauri UI thread (`preview_surface/win32.rs:25-40` dispatches via `with_webview`). The trait contract must state thread affinity per method so a macOS `NSView` implementation (main thread) fits the same shape.
- **No polling added:** device/window state is event-driven; the resource sampler keeps its existing 500 ms cadence (`resource_governor.rs`, draft 09 §6.4).
- **Performance budget:** phase 1 must show no regression on Windows preview latency or startup time; the platform indirection is a function call, and any measurable regression (>2 %) rejects the refactor.
- **Cross-target check cost:** a Linux/macOS `cargo check` job adds CI minutes but no runtime cost.

---

## E7 · Failure handling

| Failure | Behaviour | Basis |
|---|---|---|
| Platform feature unsupported (browser host on macOS) | Typed `PlatformError::Unsupported`, surfaced once like `HOST_UNAVAILABLE` (`facade.rs:42-48`) | Existing pattern |
| Preview surface unavailable | Fall back to ORPV/WebView path (already the default) | `preview_surface/mod.rs:4-8` |
| Resource counters unavailable | Report `None`/default rather than inventing values | `resource_telemetry.rs:169-180`; `preview_perf.rs:337-344` |
| Job object unavailable | Return false; caller keeps working (cancel/timeout still kill) | `process_lifecycle.rs:108-110` |
| Keyring backend missing | The `windows-native` feature exists specifically to avoid an in-memory mock (`Cargo.toml:56-58`); non-Windows needs an equivalent real backend | doc comment |
| Path root missing | Create it or fail with a named error; never silently use CWD | new module (PROPOSED) |
| Cross-target build breaks | CI fails on the non-Windows check target, not at release time | new CI job |
| Installer missing | Release build fails unless explicitly skipped | `build-release.ps1:219-251` |

---

## E8 · Measurable tests and acceptance

1. **Windows regression gate:** the existing `windows-release-gate.yml` job stays green after every migration step (`NOT TESTED` in this inspection).
2. **Non-Windows compile gate:** `cargo check --target x86_64-unknown-linux-gnu` and an Apple target succeed (added CI jobs). Acceptance: no `windows` crate resolution outside `cfg(windows)`; use `cargo tree --target` to assert.
3. **Trait coverage:** a test enumerates every platform trait and asserts each has a production impl and an `Unsupported` impl.
4. **Behavioural equivalence on Windows:** the existing shell tests pass unchanged; preview surface smoke test still presents.
5. **Path tests:** one test asserts every path root comes from `platform::paths` (grep-based test or a `deny` lint).
6. **No ungated Windows imports:** a CI grep over `src/**/*.rs` fails if `use windows::`/`std::os::windows` appears outside files or blocks marked `cfg(windows)`. Today it would fail on `preview_surface/win32.rs:9-16` and `preview_render/commands.rs:8-14`; after phase 1 it must pass.
7. **Stub behaviour:** on a non-Windows build, invoking the browser-host command returns the typed unsupported error and the app does not panic.
8. **Performance:** startup time and preview p95 latency on Windows within 2 % of the recorded baseline.
9. **Packaging (per OS, later):** MSI still builds; macOS/Linux artifacts are a separate acceptance once the first port lands.
10. **Signing:** a release is only accepted when every artifact is signed for its OS (`NOT FOUND` today; design required).

---

## Unresolved decisions

1. **First port target:** macOS (closer to a consumer NLE audience, CoreAudio/AVFoundation available) vs Linux (CI cost lower, WebKitGTK differences). Evidence in the repo favours neither.
2. **Webview strategy:** rely on Tauri's per-OS webview, or ship a bundled webview (e.g. WebView2-equivalent) per OS? The Windows product deliberately uses the offline WebView2 installer (`tauri.conf.json:48-52`).
3. **Chromium embedding on other OSes:** the browser host reparents a Win32 child. macOS would need `NSView` embedding; Linux would need X11/Wayland embedding. This is a major design decision and may be deferred entirely (browser agent unavailable on other OSes).
4. **GStreamer on macOS/Linux:** use system GStreamer or bundle a runtime? The Windows product bundles (`gstreamer_runtime.rs:14-18`).
5. **FFmpeg binaries per OS:** bundle, or require system install? Windows bundles (`tauri.conf.json:43-47`).
6. **Native preview surface:** keep it Windows-only (ORPV is the default and portable), or implement per-OS presenters?
7. **Packaging formats:** MSI (Windows) + DMG (macOS) + AppImage/deb/rpm (Linux)? Tauri supports them, but signing/notarization differs.
8. **Signing:** no code exists. Windows Authenticode, Apple notarization and Linux signing are three separate designs.
9. **Keyring feature:** `windows-native` is hard-coded (`Cargo.toml:56-58`); per-OS features need a target-specific dependency table.
10. **Where does the platform module live:** in `octavius-tauri-shell` (proposed) or a new `octavius-platform` crate shared by `ner-gpu` and the shell? `ner-gpu`'s surface is the argument for a shared crate.
11. **CI budget:** running macOS and Linux check jobs on every PR vs nightly.
12. **Scope honesty:** is GAP-13 a "compiles everywhere" goal or a "ships on macOS/Linux" goal? They differ by an order of magnitude.
