# 18 — Performance Acceptance & Regression Test Plan

## 1. Existing Telemetry & Required Additions
Octavius already has `preview_perf.rs`, `resource_telemetry.rs`, `startup_probe.rs`, and `ner_protocol::perf`. To verify P0-P3 fixes without guesswork, add:
- **GPU Pass & Texture Pool Counters**: `textures_allocated_per_frame`, `texture_pool_hit_rate`, `command_submits_per_frame`.
- **Frontend Long-Task & Render Counters**: `PerformanceObserver` (`longtask` > 50ms) and `React.Profiler` commit counts on `Timeline`, `KeyframePanel`, `CurveTab`, and `VideoScopesPanel`.

## 2. Controlled Workload Matrix (T01–T18)
Every test must be run on **both** `tauri dev` and `tauri build` (release) with identical 1080p30/60 and 4K30/60 H.264/HEVC media:

| Test | Workload | Target Acceptance Budget (Release) |
|---|---|---|
| **T01** | Empty editor, idle (30s) | CPU < 1%, 0 React commits/s, 0 `rAF` loops running |
| **T02** | Clean 1080p30 single clip playback | 0 dropped frames, p95 frame delivery < 16ms, 0 audio underruns |
| **T03** | Clean 4K30 single clip playback | p95 frame delivery < 33ms (with hardware decode/zero-copy) |
| **T04** | High-FPS 1080p60 / 120fps playback | 60fps sustained with < 1% dropped frames |
| **T05** | 200-clip multi-track timeline | Timeline zoom/scroll > 55fps, DOM node count bounded by viewport |
| **T06** | Rapid scrubbing & random seeking | Latest-frame-wins, 0 stale/black frames, settle < 100ms |
| **T08** | Workspace switch (`edit` -> `color` -> `audio` -> `edit`) | Switch < 50ms, 0 WebGPU context destructions |
| **T12** | Keyframe & Curve editing during playback | 0 main-thread long tasks (> 50ms) |
| **T13** | Video Scopes open (paused & playing) | 0% idle CPU when paused; < 5% CPU when playing |
| **T17** | 30-minute editing session | Bounded RAM/VRAM (< 10% drift after warmup), 0 leaked workers/processes |
| **T18** | Dev vs Production comparison | Verify `opt-level = 2/3` in dev and `lto = "thin"` in release |

## 3. Verification Protocol
1. Run `pnpm --dir apps/editor-ui typecheck` and `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml` after every patch.
2. Build release binary via `packaging/scripts/build-release.ps1` and execute T01-T18 with `OCTAVIUS_RESOURCE_TELEMETRY=1`.
3. Compare p50/p95/p99 frame times, CPU%, RAM, and VRAM before and after each stage (Stage A -> B -> C).
