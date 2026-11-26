# Execution sequence — exact ordered driver

This is the operational checklist. Every command is run from
`D:\Octavius_Studio_Native` unless stated, with output tee'd to a log under
`07_RAW/<run_id>/logs/`. `<RUN>` below is the chosen run id.

## 0. Preflight (no edits)

```powershell
$RUN = 'ULT-20261126-093000-TAURI'
git rev-parse HEAD; git status --porcelain=v1 -uall
New-Item -ItemType Directory -Force -Path "docs/70_ULTIMATE_STRESS_TEST/07_RAW/$RUN/logs" | Out-Null
Start-Transcript -Path "docs/70_ULTIMATE_STRESS_TEST/07_RAW/$RUN/logs/00_preflight.transcript.txt"
```

Record environment values into `ENVIRONMENT.md`. Dump existing localStorage project
from the running app (CDP `Runtime.evaluate`: `localStorage.getItem('acs_project_v1')`)
into `07_RAW/$RUN/snapshots/pre_test/acs_project_v1.json` and hash it.

## 1. Launch processes (each tee'd)

```powershell
# Native export runtime — real backend, diagnostic mode
cargo run --manifest-path rust/export/Cargo.toml --bin native-export-runtime -- `
  --port 9876 --diag *> "docs/70_ULTIMATE_STRESS_TEST/07_RAW/$RUN/logs/01_runtime.both.log"

# Real Tauri shell with CDP on the actual WebView2
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9222'
pnpm --dir apps/desktop tauri dev *> "docs/70_ULTIMATE_STRESS_TEST/07_RAW/$RUN/logs/01_tauri.both.log"
```

Verify: `Invoke-RestMethod http://127.0.0.1:9222/json` shows the editor page;
`Test-NetConnection 127.0.0.1 -Port 9876` succeeds; page reports native shell true.

Fallback only if the above fails: `pnpm --dir apps/editor-ui dev` on :3000, with a
`LANE=web-fallback` marker written to every affected step record.

## 2. Attach the harness

Reuse `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/behavioral/tools/cdp-client.mjs`.
Do not start Playwright (repo rule forbids it). Start tracing categories:

```
devtools.timeline,disabled-by-default-devtools.timeline,v8.execute,blink.user_timing,toplevel
```

Install in-page observers for console, long tasks (`PerformanceObserver`), unhandled
rejections, and the app's own probes:
`window.__octaviusPerf`, `takePerfProbeSnapshot()`, `window.__compositionRenderMs`,
`__storePerf`, `__mediaPerf`, `window.__octaviusPresentationTrace.dump()`, `pvLog` lines.

## 3. Run phases in order

For each phase, the driver writes one JSON per step to `07_RAW/$RUN/steps/` and one
screenshot per checkpoint to `07_RAW/$RUN/captures/`. Naming:
`<PHASE>-<STEP>-<ACTION>.<ext>`.

| Order | Phase | Runbook |
|---|---|---|
| 1 | P0 baseline | `../03_RUNBOOK/R01_ENVIRONMENT.md` |
| 2 | P2 media generation (before import) | `../03_RUNBOOK/R02_MEDIA_GENERATION.md` |
| 3 | P1 launch | `../03_RUNBOOK/R01_ENVIRONMENT.md` |
| 4 | P3 import | `../03_RUNBOOK/R03_IMPORT.md` |
| 5 | P4 timeline | `../03_RUNBOOK/R04_TIMELINE.md` |
| 6 | P5 effects/transitions/keyframes/masks | `../03_RUNBOOK/R06_EFFECTS_TRANSITIONS.md`, `R07_KEYFRAMES_CURVES_MASKS.md` |
| 7 | P6 transport/panels | `../03_RUNBOOK/R05_TRANSPORT_AND_PANELS.md` |
| 8 | P7 source/render | `../03_RUNBOOK/R09_SOURCE_AND_RENDER.md` |
| 9 | P8 VCS/crash/reopen | `../03_RUNBOOK/R10_VCS_AND_HISTORY.md`, `R12_NEGATIVE_CRASH.md` |
| 10 | P9 export | `../03_RUNBOOK/R11_EXPORT.md` |
| 11 | P10 analysis | `../08_ANALYSIS/`, `../10_REPORTS/` |

Text/subtitle work (`R08_TEXT_SUBTITLES.md`) runs inside phase 5 at the point where
caption density is increased. Teardown (`R13_TEARDOWN.md`) is last.

## 4. Checkpoint hashes

At these points, dump the canonical project and hash it:

```
CK0 pre-test (existing project backup)
CK1 after fixture injection
CK2 after timeline construction
CK3 after effect/keyframe/subtitle pass
CK4 after save version
CK5 after crash
CK6 after fresh-process reopen
CK7 after export
```

Store at `07_RAW/$RUN/snapshots/CK*/project.json` with a `.sha256` sidecar.

## 5. Stop / resume

- If a process dies, do not restart silently: write `FAILED_<phase>.txt` with PID,
  time, last log offset, and screenshot.
- Resume from the last completed step; the manifest must show the gap.
- A resume creates a new run id suffix `-R2` and is linked in `10_REPORTS/RUN_INDEX.md`.

## 6. Finish

```powershell
Stop-Transcript
# hash every artifact, build evidence manifest
# restore pre-test project state and verify CK0 hash
```
