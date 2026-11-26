# Master plan — 11 phases

Each phase has an entry gate, actions, and an exit artifact. A phase that fails its
gate is recorded as `Blocked` and the next phase proceeds only if it does not depend
on the failed one. No phase is silently skipped.

| Phase | Name | Entry gate | Exit artifact |
|---|---|---|---|
| P0 | Freeze & baseline | Clean working tree, backup path writable | `01_PLAN/ENVIRONMENT.md` filled, `snapshots/pre_test/` |
| P1 | Build & launch | P0 snapshot done | `logs/P1/*.log`, CDP target list, WS 9876 status |
| P2 | Media generation | ffmpeg verified | `02_FIXTURE/INVENTORY.md`, `07_RAW/media/` |
| P3 | Import stress | Editor ready, media inventory complete | `steps/P03-*`, import timings |
| P4 | Timeline construction | ≥1 clip imported | `steps/P04-*`, full-timeline screenshot |
| P5 | Effects / transitions / keyframes / masks | Timeline loaded | `steps/P05-*`, effect census results |
| P6 | Transport & panel geometry | Timeline loaded | `steps/P06-*`, long-task & expansion traces |
| P7 | Source monitor & render in/out | Timeline + media | `steps/P07-*`, render cache snapshots |
| P8 | VCS / history / save / crash / reopen | Native shell confirmed | `steps/P08-*`, hash chain |
| P9 | Export (native + connector) | Candidate project valid | `steps/P09-*`, `07_RAW/exports/` |
| P10 | Analysis, remediation, report | All steps have results | `08_ANALYSIS/`, `09_REMEDIATION/`, `10_REPORTS/FINAL_REPORT.md` |

## P0 — Freeze & baseline

- Record `git rev-parse HEAD`, `git status --porcelain`, branch, remote.
- Snapshot the existing project state (localStorage `acs_project_v1`, on-disk project files).
- Capture machine facts: OS build, CPU model/cores, RAM, GPU, WebView2 `pv`, Node,
  pnpm, Rust, ffmpeg `-version`, Defender state, free disk.
- Kill stray editor/runtime processes only if they belong to this test; record PIDs.
- Write `01_PLAN/ENVIRONMENT.md` actual values (replace "TBD").

**Exit check:** backup hashes recorded; no user data modified.

## P1 — Build & launch

- Build web artifact if needed: `pnpm --dir apps/editor-ui build:tauri`.
- Build Tauri shell: `cargo build --manifest-path apps/desktop/src-tauri/Cargo.toml`
  (debug first; release only if time permits and label it).
- Launch with CDP enabled on the real WebView2:
  `$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=9222"`
  then start the shell. Verify `http://127.0.0.1:9222/json` lists the editor page.
- Start native export runtime on 9876 with `--diag`, stdout/stderr tee'd.
- Record which native commands actually resolve (`isNativeShell()` must be true).
- If WebView2 refuses remote debugging, fall back to `pnpm --dir apps/editor-ui dev`
  on :3000 **and label every subsequent result `web-fallback`**. Never mix lanes in one claim.

**Exit check:** CDP target reachable; native shell flag observed in page; runtime hello responds.

## P2 — Media generation

- Generate the 48-file matrix in `02_FIXTURE/MEDIA_MATRIX_SPEC.md` using
  `02_FIXTURE/GENERATION_RECIPE.md`; fixed seeds; target 12–18 GB (cap 20 GB).
- Verify each file: `ffprobe -v error -show_format -show_streams -of json`.
- Write `02_FIXTURE/INVENTORY.md` with path, SHA-256, bytes, codec, resolution, FPS,
  duration, audio layout, and "decodable: yes/no".
- Any file that fails verification is replaced, not ignored; both attempts are logged.

**Exit check:** ≥40 files, total bytes recorded, 0 unverified files.

## P3 — Import stress

Three sub-runs, each timed from intent to usable media panel:

- P3-A: single-file import through the native picker path (or labelled fallback).
- P3-B: 48-file batch import in one action.
- P3-C: repeated drop/drag import of 10 files while timeline already loaded.

Capture: time-to-first-thumbnail, time-to-ready, DOM nodes, heap, console errors,
waveform/thumbnail presence, worker count, native ingest command log, failures.

**Exit check:** ≥1 file present in media panel with real metadata; timings recorded.

## P4 — Timeline construction

- Create 50–60 tracks via the Add Track modal (video/audio/submix/text/subtitle,
  stereo/5.1/adaptive/mono). Record actual count from `[data-track-id]`.
- Place ≥1,000 clips from the 48 sources across a 4h30m sequence. Use real drag/drop
  and context-menu actions for a representative subset; bulk-place the rest via
  fixture injection and label that precisely.
- Add 30+ markers, set in/out points, apply all timeline tools (V/C/B/A/Y/P/R/H/T),
  split, cut, ripple delete preview, duplicate, group/ungroup, merge, nest attempt,
  label colours, speed/duration, scale/fit.
- Toggle snap on/off, zoom to both extremes and Fit; capture full-timeline screenshot
  via CDP `Page.captureScreenshot` with `captureBeyondViewport: true`.

**Exit check:** track count ≥50, sequence duration ≥4h, full screenshot in `07_RAW/captures/`.

## P5 — Effects / transitions / keyframes / masks

- Enumerate the live catalogs from the UI; write actual counts into
  `04_COVERAGE/UI_OPTION_CENSUS.md` (never guess counts).
- Apply **every** video effect, **every** audio effect, **every** available transition
  to representative clips; record `Applied N` / rejected reason per item.
- Stress: 100+ simultaneous effect instances; bypass/enable all; per-row context menu;
  effect parameter drags with coalescing; remove-all.
- Transitions: cut alignment Start/Center/End, duration extremes, easing, reverse,
  advanced controls, insufficient-handle warning.
- Keyframes: add/delete/navigate on multiple properties; open strip editor; curve editor
  with Value/Velocity/Acceleration/All, bezier copy/paste, apply-to-each-pair.
- Masks: rotoscope panel, Auto Mask Frame / All Frames, native matte staging vs browser
  MediaPipe fallback; record which path ran.

**Exit check:** census has no blank row; every rejection captured.

## P6 — Transport & panel geometry

- 60 s of play/pause cycles at 1x and rate changes if available; 100 frame steps;
  ruler scrubs with snap on/off at min/max zoom.
- Measure per-seek cost, long tasks, dropped frames, native transport acks, timecode
  progression. Contrast with prior frozen-timecode finding (web fallback only).
- Panel expand/collapse: all floating panel ids, repeated at the 400 ms grace boundary,
  Escape close, scrim/blur, WAAPI timing via `Animation.getTiming()` (not wall clock).
- Switch all workspaces (color/audio/agenting/edit/compact) while timeline is loaded.

**Exit check:** measured seek distribution; no timecode freeze claim without lane label.

## P7 — Source monitor & render in/out

- Source monitor: set in/out, previous/next frame, play/pause, extract audio/video,
  drop media directly onto `[data-media-drop-zone="source"]`, console `[media-debug]` events.
- Render Previews In-to-Out: invoke, observe `preview-render-bar` states, cancel, clear;
  native cache stats/tier/capacity if reachable.
- Auto Cut Silence: Less/More cuts, Keep/Remove/Transition; native leg vs fallback.

**Exit check:** cache state transitions recorded; cancel verified.

## P8 — VCS / history / crash / fresh-process reopen

- Verify `VCS_ENABLED`; if false, record kill-switch finding and test only reachable UI.
- Candidate-project cycle: clone → apply edit → validate → publish (or reject).
- Save version, history graph, branch, compare, milestone, restore, historical preview banner.
- Real process crash: kill renderer (and separately the runtime) mid-operation, then
  reopen in a **fresh process** and verify project hash and clip count.
- Negative tests: invalid temporal value, duplicate identity, missing media reference,
  conflicting edits, interrupted publish.

**Exit check:** hash chain complete; no silent edit loss unrecorded.

## P9 — Export

- Bounded real export (e.g. 2 minutes of the complex sequence) via Tauri IPC; capture
  `octavius_export_*` logs, progress, output file hash and ffprobe result.
- WS 9876 path if available: hello handshake, package/bake submit, progress frames.
- Connector ZIP export (Premiere / DaVinci) with runtime fallback path.
- Cancel mid-export, then restart; verify no partial invalid artifact is published.
- A full 4–5 h export is **not** implied by a short export; label duration explicitly.

**Exit check:** at least one real output file or one fully captured failure.

## P10 — Analysis & report

- Consolidate step records into findings with severity and evidence.
- Write performance analysis from measured distributions, not anecdotes.
- Produce the silent-data-loss audit (repo rule §16 asks "what silent edit-loss is still possible?").
- Prioritise remediation; write final report with eight states and explicit limits.

**Exit check:** DoD in `../00_CHARTER/DEFINITION_OF_DONE.md` satisfied.
