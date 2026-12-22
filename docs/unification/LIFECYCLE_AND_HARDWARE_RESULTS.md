# Lifecycle, Stability & Hardware Qualification (Workstream D)

**Date:** 2026-12-22

---

## 1. Host Hardware Verification (Minimum Spec Target)

Measured via `Get-CimInstance`:
- **OS:** Microsoft Windows 11 Home Single Language `10.0.26300`
- **CPU:** Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz (4 cores, 8 logical processors)
- **RAM:** `8,221,704 KB` (~7.84 GB total; `2,637,560 KB` / ~2.52 GB free at idle)
- **GPU 0:** NVIDIA GeForce GTX 1650 (`AdapterRAM`: `4,293,918,720` bytes / 4 GB, Driver `32.0.16.1091`)
- **GPU 1:** Intel(R) UHD Graphics (`AdapterRAM`: `1,073,741,824` bytes / 1 GB, Driver `30.0.100.9805`)

**Assessment:** Matches the declared minimum hardware profile (Windows, 8 GB RAM, GTX 1650, i5).

---

## 2. Complete Shutdown Path Audit (`apps/desktop/src-tauri/src/`)

| Resource / Worker | Shutdown / Cleanup Hook | Status | Evidence |
|---|---|---|---|
| **wgpu Preview Surface** | `preview_surface::detach_for_shutdown(&_window.app_handle())` | **WIRED** | `app.rs:670` (`WindowEvent::CloseRequested`) |
| **GPU Executor** | `ner_gpu::mark_shutdown()` | **WIRED** | `app.rs:672` (`CloseRequested`), `app.rs:709` (`RunEvent::Exit`) |
| **Historical Preview** | `historical_preview::end(&app)` | **WIRED** | `app.rs:677` (`CloseRequested`) |
| **Frame Stream Channel** | `app.frame_stream.detach()` | **WIRED** | `app.rs:680` (`CloseRequested`) |
| **Playback Clock / AudioSession** | `state.playback.lock().stop()` | **WIRED** | `app.rs:711` (`RunEvent::Exit`) |
| **HW Decoder Crash Marker** | `ner_decoder::clear_decoder_marker(&marker)` | **WIRED** | `app.rs:716` (`RunEvent::Exit` when `hw_decode_armed`) |
| **Chromium Browser Subprocesses** | `BrowserProc::drop()` -> `kill()` | **WIRED** | `browser/chromium_host/types.rs:44,93` |
| **Preview Render Worker (`PreviewRenderService`)** | `PreviewRenderService::shutdown(&self)` exists at `preview_render/service.rs:189,567` | **MISSING IN EXIT PATH (`QUAL-09`)** | Only called at `service.rs:191` when replacing a service; never called in `app.rs` `CloseRequested` or `RunEvent::Exit`. |
| **Active Export Job** | No explicit `RunEvent::Exit` cancellation/join | **UNWIRED (`QUAL-09`)** | Closing during an active export relies on process teardown rather than graceful export cancellation. |

---

## 3. Lifecycle Tests & Live Process Probe

- **Shell Lifecycle Unit Gates (`windows-release-gate.ps1`):** `process_lifecycle` (1/1), `source_monitor` (9/9), `error_envelope` (1/1), `media_fetch` (4/4), `path_guard` (4/4) passed.
- **Shell Transport/Clock Failures:** `worker_clock_tests::preview_diagnostics_explain_an_empty_native_timeline`, `transport_play_checked_refuses_empty_timeline_pra06fu11`, and `transport_play_refuses_an_empty_timeline` failed (`octavius-tauri-shell --lib`).
- **Live Debug Shell Launch Probe (`D:\octavius-tauri-target\debug\octavius-tauri-shell.exe`):**
  - Process remained at `4.8 MB` WS (`3.4 MB` private, 4 threads, `HWND=0`, `msedgewebview2` 6 processes / `33.1 MB` WS) after 8s, did not respond to `CloseMainWindow()` (`False`), and timed out waiting 10s for exit (`TIMEOUT`).
- **Untested Runtime Scenarios (Blocked by Live GUI):** Playback start/stop under 8 GB RAM pressure, repeated seeking, closing during active playback/export, and GPU/decoder fault recovery in the live window.
