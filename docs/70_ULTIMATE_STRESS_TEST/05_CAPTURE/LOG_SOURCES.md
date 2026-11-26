# Log sources

Every source is tee'd from process start into `07_RAW/<RUN>/logs/`. Off-process logs are
copied before teardown. A source that produced no file is a gap in the manifest, not "clean".

| Source | Capture method | File | Notes |
|---|---|---|---|
| PowerShell session | `Start-Transcript` | `00_preflight.transcript.txt`, `13_teardown.transcript.txt` | all driver commands |
| Tauri build | `*>` redirect | `01_tauri_build.log` | warnings, duration |
| Tauri shell stdout+stderr | `*>` redirect from `pnpm --dir apps/desktop tauri dev` | `01_tauri.both.log` | Rust `tracing_subscriber`; set `RUST_LOG` if useful |
| Native export runtime | `*>` redirect from `cargo run … --port 9876 --diag` | `01_runtime.both.log` | job progress, errors |
| Next dev server | `*>` redirect | `01_web.both.log` | only in web-fallback lane; includes API routes |
| Renderer console | CDP `Runtime.consoleAPICalled`, `Log.entryAdded` | `NN_renderer.console.log` | includes `pvLog`, `[AUDIO EFFECT APPLY]`, `[media-debug]` |
| Page exceptions | CDP `Runtime.exceptionThrown`, `unhandledrejection` | `NN_renderer.errors.log` | never swallowed |
| Native WS frames | runtime `--diag` + optional frame capture | `09_ws_frames.log` | timestamps + direction, redact tokens |
| CDP tracing | `Tracing.start/end` | `traces/NN-*.json` | phase-level |
| In-app perf probe | `takePerfProbeSnapshot()` | `snapshots/CK*/perf_probe.json` | probe must be armed |
| Presentation trace | `window.__octaviusPresentationTrace.dump()` | `snapshots/CK*/presentation_trace.json` | frame delivery |
| Store snapshot | CDP `Runtime.evaluate` on editor stores | `snapshots/CK*/store.json` | clip/effect/keyframe counts |
| Project snapshots | localStorage / native project dump | `snapshots/CK*/project.json` + `.sha256` | CK0–CK7 |
| Media generation | per-command append | `02_generation.log` | command + exit code per file |
| ffprobe | `-show_format -show_streams -of json` | `media/probe/<id>.json` | per file |
| Native temp staging | copy before teardown | `exports/native_tmp/` | record original paths |
| Screenshots | `Page.captureScreenshot` | `captures/NN-*.png` | full-timeline beyond viewport |

## Rotation

Logs are append-only within a run. A second run gets a new run id; never overwrite an
earlier run's logs. If a log grows beyond ~200 MB, start a `-part2` file and record the
hand-off byte offset in both files.
