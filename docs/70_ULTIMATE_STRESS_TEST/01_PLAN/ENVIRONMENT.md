# Environment — exact launch paths and observed facts

Reconnaissance values recorded 2026-11-25. **TBD** values must be replaced with
measured values during P0 before any result is published.

## Machine (fill during P0)

| Item | Value | Source |
|---|---|---|
| OS build | Microsoft Windows 11 Home Single Language (10.0.26300 build 26300) | `Get-ComputerInfo` / WMI |
| CPU / cores | Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz (4 cores, 8 logical) | `Get-CimInstance Win32_Processor` |
| RAM | 7.84 GB | `Get-CimInstance Win32_ComputerSystem` |
| GPU | NVIDIA GeForce GTX 1650 (32.0.16.1091) / Intel(R) UHD Graphics (30.0.100.9805) | `Get-CimInstance Win32_VideoController` |
| WebView2 runtime | 158.0.4370.33 | HKLM/HKCU EdgeUpdate `pv` |
| Free disk D: | 60.75 GB | `Get-PSDrive D` |
| Defender | RealTimeProtectionEnabled: true, AntivirusEnabled: true | `Get-MpComputerStatus` |
| Git HEAD | 8e384f78f828908450b3d1e4ba1522684ad63483 | `git rev-parse HEAD` |
| Node / pnpm | v24.12.0 / 10.30.2 | `node --version`, `pnpm --version` |
| Rust / cargo | 1.97.1 / 1.97.1 | `rustc --version`, `cargo --version` |
| ffmpeg | 9.0.2-essentials_build-www.gyan.dev | bundled binary `-version` |

## Primary lane — real Tauri desktop shell

Entry: `apps/desktop/src-tauri/Cargo.toml`, package `octavius-tauri-shell`,
`default-run = "octavius-tauri-shell"`, lib `octavius_tauri_shell`.

```powershell
# Build (debug first; record build duration and warnings)
cargo build --manifest-path apps/desktop/src-tauri/Cargo.toml `
  *> "docs/70_ULTIMATE_STRESS_TEST/07_RAW/<RUN>/logs/01_tauri_build.log"

# Launch with CDP attached to the real WebView2
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9222'
pnpm --dir apps/desktop tauri dev `
  *> "docs/70_ULTIMATE_STRESS_TEST/07_RAW/<RUN>/logs/01_tauri.both.log"
```

`tauri.conf.json`: `devUrl http://localhost:3000`, `frontendDist ../../editor-ui/out`,
window 1600×900, `beforeDevCommand pnpm --dir ../editor-ui dev`. Web artifact built by
`apps/editor-ui/scripts/build-tauri.mjs` (runs `pnpm build`, copies `_next/static`,
`index.html`, `edit/index.html`, `public/` into `out/`).

Native proof: in the page, `window.__TAURI_INTERNALS__` must expose `invoke`,
`transformCallback`, `unregisterCallback` (`bridge/native-event-bridge.ts:62-81`).
Record boolean; if false, this lane is invalid.

CDP proof: `Invoke-RestMethod http://127.0.0.1:9222/json` must list the editor target.

## Native export runtime — port 9876

```powershell
cargo run --manifest-path rust/export/Cargo.toml --bin native-export-runtime -- `
  --port 9876 --diag *> "docs/70_ULTIMATE_STRESS_TEST/07_RAW/<RUN>/logs/01_runtime.both.log"
```

`rust/export/crates/runtime/src/main.rs:37` `--port` default 9876; also `--daemon`,
`--idle-timeout`, `--stop`, `--diag`. `README.md:31` shows `--token`, which the
current CLI does not list — do not pass it. `DEFAULT_PORT` at `config.rs:2`.
Frontend override: `?runtime_port=` (`hooks/use-native-runtime.ts:37-49`).

## Media tools

Bundled ffmpeg at:
- `apps/desktop/src-tauri/ffmpeg-9.0.2-essentials_build/bin/ffmpeg.exe`
- `rust/export/crates/decoder/ffmpeg-9.0.2-essentials_build/bin/ffmpeg.exe`

Use one and record which. Verification: `ffprobe -v error -show_format -show_streams -of json <file>`.

## Secondary lane — web static/dev fallback (labelled only)

```powershell
pnpm --dir apps/editor-ui dev          # :3000, webpack via dev-stable.js
# or serve the built out/ directory on 127.0.0.1:3000 as prior runs did
```

Known dead ends in this lane (already measured, do not re-discover as new defects):
native blob ingest unavailable, no WS 9876, frozen transport timecode, no `<video>`
mounted, no native preview frames, VCS UI hidden. See
`docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/behavioral/runs/FULL-REAL-20261125-02/BEHAVIOR_REPORT.md`.

## Instrumentation available in-app

- `window.__octaviusPerf = true` + `takePerfProbeSnapshot()` (`render/perf-probe.ts:25-27`).
- `window.__compositionRenderMs`, `window.__storePerf`, `window.__mediaPerf` (`utils/debug-logger.ts`).
- `window.__octaviusPresentationTrace.dump()` (`bridge/presentation-trace.ts:79`).
- `pvLog` / `pvWarn` (`bridge/preview-diag.ts`) and Preview Performance panel
  (`panels/preview-performance-panel.tsx`, `data-preview-performance-panel`).
- `?perf=quiet` / `?perf=1` **must NOT be used** during this run: perf mode suppresses
  console into a 500-entry ring and disarms the perf probe (`utils/perf-mode.ts:31-44,107-137`).

## Prior harness (reuse, do not fork)

`docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/behavioral/tools/`: `cdp-client.mjs`,
`actions.mjs`, `run-session-full.mjs`, `fixture-30min-real.mjs`, `probe-*.mjs`,
`compare_behavioral.py`. Known caveat: `actions.mjs` samples the wrong selector for
panel expansion; use `[data-panel-id] #panel-expansion-layer [data-expand-flight="active"]`.
