# R01 — Environment, launch, instrumentation

**Phase:** P0 + P1. **Lane:** primary = Tauri desktop.

## Steps

1. Fill `../01_PLAN/ENVIRONMENT.md` with measured values. Run every command with output tee'd to `07_RAW/<RUN>/logs/`.
2. Snapshot user state: in the page, `localStorage.getItem('acs_project_v1')` → `snapshots/pre_test/acs_project_v1.json`, hash it. Also list any `.octavius`/pretty-JSON project files near the workspace and hash them.
3. Build shell: `cargo build --manifest-path apps/desktop/src-tauri/Cargo.toml`. Record duration, warnings, errors. If it fails, record exact error and switch to web-fallback lane with label.
4. Launch runtime on 9876 with `--diag`; verify port listening.
5. Launch Tauri shell with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`.
6. Verify three gates:
   - `http://127.0.0.1:9222/json` lists the editor target.
   - `window.__TAURI_INTERNALS__` has `invoke`, `transformCallback`, `unregisterCallback`.
   - runtime hello responds on 9876 (or record exact refusal).
7. Start CDP tracing and in-page observers (console, long tasks, unhandled rejections, perf probes, `pvLog`).
8. Arm probes: set `window.__octaviusPerf = true`; call `takePerfProbeSnapshot()` baseline. Confirm `?perf=quiet` is not in URL.

## Failures to record

- Build error → `FAILED_P1_BUILD.txt`.
- WebView2 CDP refusal → `FAILED_P1_CDP.txt` + fallback lane marker.
- Native gate false → `FAILED_P1_NATIVE.txt`; all later native rows become `Blocked`.

## Evidence

`logs/01_tauri_build.log`, `logs/01_tauri.both.log`, `logs/01_runtime.both.log`,
`snapshots/pre_test/*`, `steps/P01-gates.json`, `captures/P01-editor-ready.png`.
